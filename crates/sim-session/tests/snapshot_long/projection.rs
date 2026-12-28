//! Case-local exact bindings for the five audited World construction fields.
//! The reduced record is a proof format only. It can reproduce the original
//! full canonical body, but is never used to resume a race.

use super::{sha256, Result};
use sim_snapshot::{Decoder, Encoder, Error, FrozenBinding, Kind};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Weak,
};

const IDS: [u16; 5] = [2, 9, 10, 65, 67];
const UNIQUE_LIMIT: usize = 128 * 1024 * 1024;
pub(super) const META_HEAP_BYTES: usize = 8 * std::mem::size_of::<Binding>();
static NEXT_REGISTRY: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
struct Binding {
    id: u16,
    kind: Kind,
    token: usize,
    bytes: Arc<[u8]>,
    digest: [u8; 32],
}

struct Entry {
    binding: Binding,
    aliases: Vec<Weak<[u8]>>,
}

pub(super) struct Registry {
    id: u64,
    entries: Vec<Entry>,
    unique_bytes: usize,
}

impl Registry {
    pub(super) fn new() -> Self {
        Self {
            id: NEXT_REGISTRY.fetch_add(1, Ordering::Relaxed),
            entries: Vec::new(),
            unique_bytes: 0,
        }
    }

    /// New owner values are hashed and compared by actual byte slices. Only
    /// an exact comparison issues a common token. Weak aliases are consulted
    /// later only while the identical immutable Arc allocation still exists.
    pub(super) fn bind(&mut self, values: Vec<FrozenBinding>) -> Result<Meta> {
        if values.iter().map(|v| v.id).ne(IDS) {
            return Err("proof construction binding field set differs".into());
        }
        let mut bound = Vec::with_capacity(IDS.len());
        assert!(bound.capacity() <= 8);
        for v in values {
            let found = self.entries.iter().position(|entry| {
                entry.binding.id == v.id
                    && entry.binding.kind == v.kind
                    && (Arc::ptr_eq(&entry.binding.bytes, &v.bytes)
                        || entry.aliases.iter().any(|alias| {
                            alias
                                .upgrade()
                                .is_some_and(|old| Arc::ptr_eq(&old, &v.bytes))
                        }))
            });
            if let Some(i) = found {
                bound.push(self.entries[i].binding.clone());
                continue;
            }
            let digest = sha256(&v.bytes);
            if let Some(entry) = self.entries.iter_mut().find(|entry| {
                entry.binding.id == v.id
                    && entry.binding.kind == v.kind
                    && entry.binding.digest == digest
                    && entry.binding.bytes.as_ref() == v.bytes.as_ref()
            }) {
                entry.aliases.retain(|alias| alias.strong_count() != 0);
                entry.aliases.push(Arc::downgrade(&v.bytes));
                bound.push(entry.binding.clone());
                continue;
            }
            let total = self
                .unique_bytes
                .checked_add(v.bytes.len())
                .ok_or("binding byte count overflow")?;
            if total > UNIQUE_LIMIT {
                return Err(
                    "unique construction binding budget exceeded (128 MiB per case)".into(),
                );
            }
            let binding = Binding {
                id: v.id,
                kind: v.kind,
                token: self.entries.len(),
                bytes: v.bytes,
                digest,
            };
            self.entries.push(Entry {
                binding: binding.clone(),
                aliases: Vec::new(),
            });
            self.unique_bytes = total;
            bound.push(binding);
        }
        Ok(Meta {
            registry: self.id,
            values: bound,
        })
    }

    pub(super) fn receipts(&self) -> impl Iterator<Item = (u16, usize, usize, [u8; 32])> + '_ {
        self.entries.iter().map(|entry| {
            let b = &entry.binding;
            (b.id, b.token, b.bytes.len(), b.digest)
        })
    }

    pub(super) fn bytes_retained(&self) -> usize {
        self.unique_bytes
    }
}

#[derive(Clone)]
pub(super) struct Meta {
    registry: u64,
    values: Vec<Binding>,
}

impl Meta {
    pub(super) fn equivalent(&self, other: &Self) -> bool {
        self.registry == other.registry
            && self.values.len() == other.values.len()
            && self
                .values
                .iter()
                .zip(&other.values)
                .all(|(a, b)| a.id == b.id && a.kind == b.kind && a.token == b.token)
    }

    /// Domain-separated proof input: every verbatim dynamic byte, and the
    /// ID, kind, original length and SHA of every actual immutable payload
    /// already checked by Registry's exact comparison. Token allocation and
    /// process identity are deliberately not part of the digest.
    pub(super) fn stream(&self, projected: &[u8]) -> Vec<u8> {
        let mut stream = Vec::with_capacity(projected.len() + 256);
        stream.extend_from_slice(b"RACING-FOCUSED-PROOF-v1\0");
        stream.extend_from_slice(&(projected.len() as u64).to_le_bytes());
        stream.extend_from_slice(projected);
        stream.extend_from_slice(&(self.values.len() as u64).to_le_bytes());
        for entry in &self.values {
            stream.extend_from_slice(&entry.id.to_le_bytes());
            stream.push(entry.kind as u8);
            stream.extend_from_slice(&(entry.bytes.len() as u64).to_le_bytes());
            stream.extend_from_slice(&entry.digest);
        }
        stream
    }

    pub(super) fn digest(&self, projected: &[u8]) -> [u8; 32] {
        sha256(&self.stream(projected))
    }

    /// Expand the normal saved wire from the proof record at T/end or on
    /// failure. Every field not explicitly in IDS is copied verbatim; original
    /// record/field lengths are recomputed by the unchanged normal Encoder.
    pub(super) fn reconstruct(&self, projected: &[u8]) -> Result<Vec<u8>> {
        let pool = match projected.first() {
            Some(0) => 1,
            Some(1) => 13,
            _ => return Err("invalid projected native pool marker".into()),
        };
        let mut out = projected
            .get(..pool)
            .ok_or("truncated native pool marker")?
            .to_vec();
        let mut input = Decoder::new(&projected[pool..]);
        let length = usize::try_from(input.u32()?)?;
        let mut record = Decoder::new(input.bytes(length)?);
        input.finish()?;
        let mut seen_world = false;
        Encoder::new(&mut out).sized(|session| {
            let mut source = record.record();
            let mut target = session.record();
            while let Some(field) = source.next_field()? {
                let id = field.id;
                let kind = field.kind;
                let payload = field.decode(kind, |input| input.bytes(input.remaining()))?;
                target.field(id, kind, |output| {
                    if id == 1 {
                        seen_world = true;
                        self.expand_world(payload, output)
                    } else {
                        output.bytes(payload);
                        Ok(())
                    }
                })?;
            }
            Ok(())
        })?;
        if !seen_world {
            return Err("projected body missing World".into());
        }
        Ok(out)
    }

    fn expand_world(&self, data: &[u8], out: &mut Encoder<'_>) -> std::result::Result<(), Error> {
        let mut outer = Decoder::new(data);
        let length = usize::try_from(outer.u32()?).map_err(|_| Error::LengthOutOfRange)?;
        let mut record = Decoder::new(outer.bytes(length)?);
        outer.finish()?;
        let mut seen = Vec::new();
        out.sized(|world| {
            let mut source = record.record();
            let mut target = world.record();
            while let Some(field) = source.next_field()? {
                let id = field.id;
                let kind = field.kind;
                let payload = field.decode(kind, |input| input.bytes(input.remaining()))?;
                target.field(id, kind, |output| {
                    if let Some(binding) = self.values.iter().find(|b| b.id == id) {
                        if binding.kind != kind || payload != [0] {
                            return Err(Error::InvalidText);
                        }
                        output.bytes(&binding.bytes);
                        seen.push(id);
                    } else {
                        output.bytes(payload);
                    }
                    Ok(())
                })?;
            }
            Ok(())
        })?;
        if seen != IDS {
            return Err(Error::InvalidText);
        }
        Ok(())
    }
}

#[test]
fn registry_requires_real_bytes_and_separates_cases() -> Result<()> {
    fn values(marker: u8) -> Vec<FrozenBinding> {
        IDS.into_iter()
            .map(|id| FrozenBinding {
                id,
                kind: Kind::Bytes,
                bytes: Arc::from(vec![marker, id as u8, 123]),
            })
            .collect()
    }
    let mut registry = Registry::new();
    let a = registry.bind(values(0))?;
    let b = registry.bind(values(0))?; // independently allocated, byte-equal
    let c = registry.bind(values(1))?;
    let other = Registry::new().bind(values(0))?;
    assert!(a.equivalent(&b));
    assert!(!a.equivalent(&c));
    assert!(!a.equivalent(&other));
    assert_eq!(a.digest(b"same dynamic"), b.digest(b"same dynamic"));
    assert_ne!(a.digest(b"same dynamic"), c.digest(b"same dynamic"));
    assert_ne!(a.digest(b"same dynamic"), a.digest(b"diff dynamic"));
    assert_eq!(registry.bytes_retained(), IDS.len() * 3 * 2);
    Ok(())
}
