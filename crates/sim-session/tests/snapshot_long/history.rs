//! Exact lookback bodies from the single uninterrupted run.
//!
//! The rolling ring shares identical pages within each top-level field.
//! Sharing is byte-equality only, not digest equality. A bounded budget
//! fails the run instead of evicting a required checkpoint early.
use std::{
    cell::Cell,
    collections::{BTreeMap, VecDeque},
    rc::Rc,
};

const PAGE: usize = 4096;
const LIMIT: usize = 512 * 1024 * 1024;
const RECORD_HEADER: usize = 4;
const FIELD_HEADER: usize = 7;
type Section = (u16, u16, u16); // session field, world field, car ordinal + 1
type StorageKey = (u16, u16, u16, u16, u16, Option<u64>);

struct Page {
    bytes: Box<[u8]>,
    usage: Rc<Cell<usize>>,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.usage.set(self.usage.get() - self.bytes.len());
    }
}

type Pages = Vec<Rc<Page>>;

struct Frame {
    tick: u64,
    parts: Vec<Pages>,
}

pub(super) struct History {
    frames: VecDeque<Frame>,
    latest: BTreeMap<StorageKey, Pages>,
    usage: Rc<Cell<usize>>,
    lookback: u64,
    limit: usize,
}

impl History {
    pub(super) fn new(lookback: u64, reserved_observations: usize) -> Self {
        Self {
            frames: VecDeque::new(),
            latest: BTreeMap::new(),
            usage: Rc::new(Cell::new(0)),
            lookback,
            limit: LIMIT
                .checked_sub(reserved_observations)
                .expect("observation reserve exceeds history budget"),
        }
    }

    /// A retrospective requirement can only shrink after its real event has
    /// been captured. Never silently expand across ticks already discarded.
    pub(super) fn shrink_lookback(&mut self, lookback: u64) -> Result<(), String> {
        if lookback > self.lookback {
            return Err("cannot increase a previously trimmed exact history".into());
        }
        self.lookback = lookback;
        if let Some(frame) = self.frames.back() {
            let cutoff = frame.tick.saturating_sub(lookback);
            while self.frames.front().is_some_and(|frame| frame.tick < cutoff) {
                self.frames.pop_front();
            }
        }
        Ok(())
    }

    pub(super) fn keep(&mut self, tick: u64, body: &[u8]) -> Result<(), String> {
        if self.frames.back().is_some_and(|f| f.tick + 1 != tick) {
            return Err("canonical history must receive contiguous ticks".into());
        }
        let cutoff = tick.saturating_sub(self.lookback);
        while self.frames.front().is_some_and(|frame| frame.tick < cutoff) {
            self.frames.pop_front();
        }
        let mut current = BTreeMap::new();
        let mut parts = Vec::new();
        for (key, bytes) in storage_sections(body)? {
            let prior = self.latest.get(&key);
            let mut pages = Vec::new();
            for (i, chunk) in bytes.chunks(PAGE).enumerate() {
                let same = prior
                    .and_then(|p| p.get(i))
                    .filter(|p| p.bytes.as_ref() == chunk);
                if let Some(page) = same {
                    pages.push(Rc::clone(page));
                } else {
                    let used = self.usage.get();
                    if chunk.len() > self.limit.saturating_sub(used) {
                        return Err(format!(
                            "canonical history exceeded its {} byte budget at tick {tick}",
                            self.limit
                        ));
                    }
                    self.usage.set(used + chunk.len());
                    pages.push(Rc::new(Page {
                        bytes: chunk.into(),
                        usage: Rc::clone(&self.usage),
                    }));
                }
            }
            parts.push(pages.clone());
            if current.insert(key, pages).is_some() {
                return Err(format!("duplicate canonical section {key:?}"));
            }
        }
        self.latest = current;
        self.frames.push_back(Frame { tick, parts });
        Ok(())
    }

    pub(super) fn matches(&self, tick: u64, body: &[u8]) -> bool {
        let Some(frame) = self.frames.iter().find(|f| f.tick == tick) else {
            return false;
        };
        let mut remaining = body;
        for page in frame.parts.iter().flatten() {
            let expected = page.bytes.as_ref();
            if !remaining.starts_with(expected) {
                return false;
            }
            remaining = &remaining[expected.len()..];
        }
        remaining.is_empty()
    }

    pub(super) fn exact(&self, tick: u64) -> Option<Vec<u8>> {
        let frame = self.frames.iter().find(|f| f.tick == tick)?;
        Some(
            frame
                .parts
                .iter()
                .flatten()
                .flat_map(|page| page.bytes.iter().copied())
                .collect(),
        )
    }

    pub(super) fn bytes_retained(&self) -> usize {
        self.usage.get()
    }
}

fn number(bytes: &[u8]) -> Result<usize, String> {
    Ok(u32::from_le_bytes(bytes.try_into().map_err(|_| "truncated record length")?) as usize)
}

fn fields(record: &[u8]) -> Result<Vec<(u16, &[u8])>, String> {
    let head = record.get(..RECORD_HEADER).ok_or("truncated record")?;
    let mut payload = &record[RECORD_HEADER..];
    if number(head)? != payload.len() {
        return Err("incorrect record length".into());
    }
    let mut fields = Vec::new();
    while !payload.is_empty() {
        let head = payload.get(..FIELD_HEADER).ok_or("truncated field")?;
        let id = u16::from_le_bytes([head[0], head[1]]);
        let end = FIELD_HEADER
            .checked_add(number(&head[3..])?)
            .ok_or("field length overflow")?;
        let field = payload.get(..end).ok_or("truncated field payload")?;
        fields.push((id, field));
        payload = &payload[end..];
    }
    Ok(fields)
}

const OWNER_SEQUENCE_COUNT: usize = 8; // u64 in the canonical wire format

fn owner_sequence(mut payload: &[u8], optional: bool) -> Result<Vec<&[u8]>, String> {
    let count = u64::from_le_bytes(
        payload
            .get(..OWNER_SEQUENCE_COUNT)
            .ok_or("truncated owner count")?
            .try_into()
            .map_err(|_| "invalid owner count")?,
    );
    if count > 24 {
        return Err("fixture owner sequence exceeds 24 cars".into());
    }
    payload = &payload[OWNER_SEQUENCE_COUNT..];
    let mut owners = Vec::new();
    for _ in 0..count {
        let option = if optional {
            match payload.first() {
                Some(0) => {
                    owners.push(&payload[..1]);
                    payload = &payload[1..];
                    continue;
                }
                Some(1) => 1,
                _ => return Err("invalid owner option".into()),
            }
        } else {
            0
        };
        let record = payload
            .get(option..option + RECORD_HEADER)
            .ok_or("truncated owner record")?;
        let end = (option + RECORD_HEADER)
            .checked_add(number(record)?)
            .ok_or("owner size overflow")?;
        owners.push(payload.get(..end).ok_or("truncated owner payload")?);
        payload = &payload[end..];
    }
    if !payload.is_empty() {
        return Err("trailing owner sequence bytes".into());
    }
    Ok(owners)
}

fn sections(body: &[u8]) -> Result<Vec<(Section, &[u8])>, String> {
    // SessionState writes Option<(usize,u32)> before the sized RaceSession record.
    let pool: usize = match body.first() {
        Some(0) => 1,
        Some(1) => 13,
        _ => return Err("invalid native-pool marker".into()),
    };
    let session = body.get(pool..).ok_or("truncated session record")?;
    let mut out = vec![(
        (0, 0, 0),
        body.get(..pool + RECORD_HEADER)
            .ok_or("truncated session header")?,
    )];
    for (id, field) in fields(session)? {
        if id == 1 {
            // World is itself a sized record. Anchor large immutable fields
            // independently even when preceding driver data grows.
            out.push((
                (id, 0, 0),
                field
                    .get(..FIELD_HEADER + RECORD_HEADER)
                    .ok_or("truncated world header")?,
            ));
            for (world_id, world_field) in fields(&field[FIELD_HEADER..])? {
                if world_id == 7 || world_id == 8 {
                    // World.vehicles / drivers share pages per car instead of
                    // shifting every following car when a queue changes size.
                    let seq = world_field
                        .get(FIELD_HEADER..)
                        .ok_or("owner field header")?;
                    let owners = owner_sequence(seq, world_id == 8)?;
                    out.push((
                        (id, world_id, 0),
                        &world_field[..FIELD_HEADER + OWNER_SEQUENCE_COUNT],
                    ));
                    for (car, owner) in (1u16..).zip(owners) {
                        out.push(((id, world_id, car), owner));
                    }
                } else {
                    out.push(((id, world_id, 0), world_field));
                }
            }
        } else {
            out.push(((id, 0, 0), field));
        }
    }
    Ok(out)
}

/// Preserve the exact wire order but anchor each driver field and every
/// delayed truth Frame independently at its actual sample tick. Inserting a
/// newer Frame at the front no longer moves all old samples to new page keys.
/// Reuse still requires actual page byte equality in History::keep.
fn storage_sections(body: &[u8]) -> Result<Vec<(StorageKey, &[u8])>, String> {
    let mut out = Vec::new();
    for ((root, world, car), raw) in sections(body)? {
        let key = |field, subfield, tick| (root, world, car, field, subfield, tick);
        if root != 1 || world != 8 || car == 0 || raw.first() != Some(&1) {
            out.push((key(0, 0, None), raw));
            continue;
        }
        let prefix = 1 + RECORD_HEADER;
        out.push((
            key(0, 0, None),
            raw.get(..prefix).ok_or("driver owner header")?,
        ));
        for (field_id, field) in fields(&raw[1..])? {
            if field_id != 7 {
                out.push((key(field_id, 0, None), field));
                continue;
            }
            // Driver.snapshots: size-prefixed SnapshotBuffer record.
            let prefix = FIELD_HEADER + RECORD_HEADER;
            out.push((
                key(field_id, 0, None),
                field.get(..prefix).ok_or("snapshot buffer header")?,
            ));
            for (sub_id, sub) in fields(&field[FIELD_HEADER..])? {
                if sub_id != 3 {
                    out.push((key(field_id, sub_id, None), sub));
                    continue;
                }
                // SnapshotBuffer.frames is encoded as a u64 count followed
                // by a sequence of independently sized Frame records.
                let prefix = FIELD_HEADER + OWNER_SEQUENCE_COUNT;
                let header = sub.get(..prefix).ok_or("delayed frame count")?;
                let count = u64::from_le_bytes(
                    header[FIELD_HEADER..]
                        .try_into()
                        .map_err(|_| "delayed frame count length")?,
                );
                let mut rest = &sub[prefix..];
                let count = usize::try_from(count).map_err(|_| "delayed frame count range")?;
                if count > rest.len() / RECORD_HEADER {
                    return Err("delayed frame count exceeds remaining bytes".into());
                }
                out.push((key(field_id, sub_id, None), header));
                for _ in 0..count {
                    let length = RECORD_HEADER
                        .checked_add(number(
                            rest.get(..RECORD_HEADER).ok_or("delayed frame size")?,
                        )?)
                        .ok_or("delayed frame size overflow")?;
                    let frame = rest.get(..length).ok_or("delayed frame truncated")?;
                    rest = &rest[length..];
                    let tick_field = frame
                        .get(RECORD_HEADER..RECORD_HEADER + FIELD_HEADER + 8)
                        .ok_or("delayed frame tick truncated")?;
                    if u16::from_le_bytes([tick_field[0], tick_field[1]]) != 1
                        || tick_field[2] != sim_snapshot::Kind::Unsigned as u8
                        || number(&tick_field[3..FIELD_HEADER])? != 8
                    {
                        return Err("delayed Frame tick field changed schema".into());
                    }
                    let tick = u64::from_le_bytes(
                        tick_field[FIELD_HEADER..]
                            .try_into()
                            .map_err(|_| "delayed tick width")?,
                    );
                    out.push((key(field_id, sub_id, Some(tick)), frame));
                }
                if !rest.is_empty() {
                    return Err("trailing delayed frame payload".into());
                }
            }
        }
    }
    Ok(out)
}

pub(super) fn first_difference(a: &[u8], b: &[u8]) -> String {
    fn difference(a: &[u8], b: &[u8]) -> usize {
        a.iter()
            .zip(b)
            .position(|(a, b)| a != b)
            .unwrap_or(a.len().min(b.len()))
    }

    fn byte(data: &[u8], offset: usize) -> String {
        data.get(offset)
            .map_or_else(|| "EOF".into(), |v| format!("0x{v:02x}"))
    }

    let offset = difference(a, b);
    // Prefer the first changed payload to a containing record's early
    // length word. Keep the physical file offset separately.
    let field = match (sections(a), sections(b)) {
        (Ok(aa), Ok(bb)) => aa.iter().zip(&bb).find_map(|((ak, av), (bk, bv))| {
            if ak != bk {
                return Some(format!("section {ak:?} vs {bk:?}"));
            }
            if av == bv || *ak == (1, 0, 0) {
                return None;
            }
            if ak.2 != 0 {
                let car = ak.2 - 1;
                let name = if ak.1 == 7 { "vehicle" } else { "driver" };
                let path = format!("Session.World(field#{}).{name}[{car}]", ak.1);
                let payload = |x: &[u8]| -> Option<usize> {
                    if ak.1 == 7 {
                        Some(0)
                    } else if x.first() == Some(&1) {
                        Some(1)
                    } else {
                        None
                    }
                };
                if let (Some(oa), Some(ob)) = (payload(av), payload(bv)) {
                    if let Some(detail) = differing_record(&av[oa..], &bv[ob..], &path) {
                        return Some(detail);
                    }
                }
                let at = difference(av, bv);
                return Some(format!(
                    "{path}+{at}: A={}, B={}",
                    byte(av, at),
                    byte(bv, at)
                ));
            }
            let (av, bv) = if *ak == (0, 0, 0) {
                // The pool marker/value precedes the outer length word.
                (
                    &av[..av.len() - RECORD_HEADER],
                    &bv[..bv.len() - RECORD_HEADER],
                )
            } else {
                // Retain ID and kind for structural changes, but use payload
                // values/EOF to explain ordinary field-size changes.
                if av[..3] != bv[..3] {
                    let at = difference(av, bv);
                    return Some(format!(
                        "section {ak:?} header+{at}: A={}, B={}",
                        byte(av, at),
                        byte(bv, at)
                    ));
                }
                (&av[FIELD_HEADER..], &bv[FIELD_HEADER..])
            };
            if av == bv {
                return None;
            }
            let at = difference(av, bv);
            let section = if ak.1 != 0 {
                format!("Session.World(field#{})", ak.1)
            } else if ak.0 != 0 {
                format!("Session(field#{})", ak.0)
            } else {
                "SessionState.native_pool".into()
            };
            Some(format!(
                "{section} payload+{at}: A={}, B={}",
                byte(av, at),
                byte(bv, at)
            ))
        }),
        _ => None,
    };
    format!(
        "byte {offset}: A={}, B={}; {}; lengths {}/{}",
        byte(a, offset),
        byte(b, offset),
        field.as_deref().unwrap_or("record framing"),
        a.len(),
        b.len()
    )
}

fn differing_record(a: &[u8], b: &[u8], path: &str) -> Option<String> {
    let aa = fields(a).ok()?;
    let bb = fields(b).ok()?;
    aa.iter().zip(bb).find_map(|(&(aid, av), (bid, bv))| {
        if av == bv {
            return None;
        }
        if aid != bid {
            return Some(format!("{path}: field#{aid} vs field#{bid}"));
        }
        let path = format!("{path}.field#{aid}");
        let payload_a = &av[FIELD_HEADER..];
        let payload_b = &bv[FIELD_HEADER..];
        if av[2] == sim_snapshot::Kind::Record as u8 && bv[2] == av[2] {
            if let Some(detail) = differing_record(payload_a, payload_b, &path) {
                return Some(detail);
            }
        }
        let at = payload_a
            .iter()
            .zip(payload_b)
            .position(|(a, b)| a != b)
            .unwrap_or(payload_a.len().min(payload_b.len()));
        let value = |payload: &[u8]| {
            let byte = payload
                .get(at)
                .map_or_else(|| "EOF".into(), |v| format!("0x{v:02x}"));
            if av[2] == sim_snapshot::Kind::Float64 as u8 && bv[2] == av[2] {
                if let Ok(bits) = <[u8; 8]>::try_from(payload) {
                    let bits = u64::from_le_bytes(bits);
                    return format!("{byte} ({:?}, bits {bits:016x})", f64::from_bits(bits));
                }
            }
            byte
        };
        Some(format!(
            "{path} payload+{at}: A={}, B={}",
            value(payload_a),
            value(payload_b)
        ))
    })
}

pub(super) fn first_world_difference(a: &[u8], b: &[u8]) -> String {
    if a == b {
        return "canonical World bodies equal".into();
    }
    // Reuse the same reports by embedding the raw World record as field 1
    // in a diagnostic-only envelope. Do not persist or hash the envelope.
    fn wrapped(data: &[u8]) -> Vec<u8> {
        let mut body = vec![0];
        body.extend_from_slice(&((data.len() + FIELD_HEADER) as u32).to_le_bytes());
        body.extend_from_slice(&1u16.to_le_bytes());
        body.push(0);
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(data);
        body
    }
    first_difference(&wrapped(a), &wrapped(b)).replace("Session.World(", "World(")
}

/// Exact same-offset page allocation accounting for a consecutive pair of
/// canonical bodies. With no eviction, adding these costs reproduces the
/// History limit without allocating the live ring.
#[allow(dead_code)]
pub(super) fn diagnostic_churn(
    previous: &[u8],
    current: &[u8],
) -> Result<
    (
        BTreeMap<(u16, u16), (usize, usize)>,
        BTreeMap<(u16, u16), (usize, usize)>,
    ),
    String,
> {
    type OwnerField = (u16, u16);
    type Costs = BTreeMap<OwnerField, (usize, usize)>; // (raw bytes, new pages)

    fn cost(old: &[u8], now: &[u8]) -> (usize, usize) {
        let new = now
            .chunks(PAGE)
            .enumerate()
            .filter_map(|(i, chunk)| {
                let at = i * PAGE;
                (old.get(at..at + chunk.len()) != Some(chunk)
                    || old.len().saturating_sub(at).min(PAGE) != chunk.len())
                .then_some(chunk.len())
            })
            .sum();
        (now.len(), new)
    }
    fn add(out: &mut Costs, k: OwnerField, value: (usize, usize)) {
        let e = out.entry(k).or_default();
        e.0 += value.0;
        e.1 += value.1;
    }

    let old: BTreeMap<Section, &[u8]> = if previous.is_empty() {
        BTreeMap::new()
    } else {
        sections(previous)?.into_iter().collect()
    };
    let mut owners = Costs::new();
    let mut nested = Costs::new();
    for (key, raw) in sections(current)? {
        let before = old.get(&key).copied().unwrap_or_default();
        add(&mut owners, (key.0, key.1), cost(before, raw));
        if key.2 == 0 {
            if key.0 == 1 && (key.1 == 7 || key.1 == 8) {
                add(&mut nested, (key.1, 0), cost(before, raw));
            }
            continue;
        }
        // For the candidate layout, keep each actual owner field separately.
        // This is diagnostic only and does not alter stored bytes.
        let skip = usize::from(key.1 == 8);
        if skip == 1 && raw.first() != Some(&1) {
            add(&mut nested, (key.1, 0), cost(before, raw));
            continue;
        }
        let start = skip + RECORD_HEADER;
        let old_header = before.get(..start).unwrap_or_default();
        add(&mut nested, (key.1, 0), cost(old_header, &raw[..start]));
        let old_fields: BTreeMap<u16, &[u8]> =
            if before.is_empty() || (skip == 1 && before.first() != Some(&1)) {
                BTreeMap::new()
            } else {
                fields(&before[skip..])?.into_iter().collect()
            };
        for (fid, field) in fields(&raw[skip..])? {
            add(
                &mut nested,
                (key.1, fid),
                cost(old_fields.get(&fid).copied().unwrap_or_default(), field),
            );
        }
    }
    Ok((owners, nested))
}

#[test]
fn delayed_frame_reordering_shares_only_exact_frame_bytes() -> Result<(), String> {
    use sim_snapshot::Kind;
    fn field(id: u16, kind: Kind, payload: &[u8]) -> Vec<u8> {
        let mut bytes = id.to_le_bytes().to_vec();
        bytes.push(kind as u8);
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }
    fn record(fields: &[Vec<u8>]) -> Vec<u8> {
        let length: usize = fields.iter().map(Vec::len).sum();
        let mut bytes = (length as u32).to_le_bytes().to_vec();
        for f in fields {
            bytes.extend_from_slice(f);
        }
        bytes
    }
    fn frame(tick: u64, fill: u8) -> Vec<u8> {
        record(&[
            field(1, Kind::Unsigned, &tick.to_le_bytes()),
            field(5, Kind::Bytes, &vec![fill; PAGE * 2]),
        ])
    }
    fn body(frames: &[Vec<u8>]) -> Vec<u8> {
        let mut seq = (frames.len() as u64).to_le_bytes().to_vec();
        for f in frames {
            seq.extend_from_slice(f);
        }
        let buffer = record(&[
            field(1, Kind::Unsigned, &1u64.to_le_bytes()),
            field(2, Kind::Unsigned, &2u64.to_le_bytes()),
            field(3, Kind::Sequence, &seq),
        ]);
        let driver = record(&[field(7, Kind::Record, &buffer)]);
        let mut owners = 1u64.to_le_bytes().to_vec();
        owners.push(1);
        owners.extend_from_slice(&driver);
        let world = record(&[field(8, Kind::Sequence, &owners)]);
        let mut session = vec![0];
        session.extend_from_slice(&record(&[field(1, Kind::Record, &world)]));
        session
    }
    let old = frame(10, 10);
    let shared = frame(11, 11);
    let recent = frame(12, 12);
    let a = body(&[shared.clone(), old]);
    let b = body(&[recent.clone(), shared.clone()]);
    let c = body(&[recent, frame(11, 99)]); // same sample tick, different actual bytes
    let mut ring = History::new(5, 0);
    ring.keep(0, &a)?;
    ring.keep(1, &b)?;
    assert_eq!(ring.exact(0).as_deref(), Some(a.as_slice()));
    assert_eq!(ring.exact(1).as_deref(), Some(b.as_slice()));
    assert!(ring.bytes_retained() <= a.len() + b.len() - shared.len());
    let old_usage = ring.bytes_retained();
    ring.keep(2, &c)?;
    assert!(ring.matches(2, &c));
    assert!(!ring.matches(2, &b));
    assert_eq!(ring.exact(2).as_deref(), Some(c.as_slice()));
    assert!(ring.bytes_retained() > old_usage);
    ring.shrink_lookback(1)?;
    assert!(ring.exact(0).is_none());
    assert!(ring.matches(1, &b));
    assert!(ring.shrink_lookback(2).is_err());
    Ok(())
}
