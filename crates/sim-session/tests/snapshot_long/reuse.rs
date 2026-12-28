//! Qualify only the specific prior focused run explicitly approved by KJ.
//! No previous completed case is launched again.

use super::{cases, hex, projection::Registry, required, sha256, Case, Fingerprint, Result};
use sim_snapshot::{Decoder, Encoder, Error, FrozenBinding, Kind};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

const PRIOR_TAG: &str = "focused-projected-20261228-162341";
const PRIOR_EXE: &str = "c99024b4a77a2f32472cbb2085f8e4b6a8cbd6741e1692a24b3865983a8cec94";
const PRIOR_SOURCE: &str = include_str!(
    "../../../../docs/snapshot/2026-12-28/formula-wall-reuse-manifest-focused-162341.txt"
);
const CONSTRUCTION_IDS: [u16; 5] = [2, 9, 10, 65, 67];

#[derive(Clone)]
pub(super) struct WindowReceipt {
    pub name: String,
    pub event_tick: u64,
    pub source: u64,
    pub start: u64,
    pub end: u64,
}

pub(super) struct Prior {
    pub completed: Vec<&'static str>,
    pub scenarios: BTreeSet<String>,
    pub representative: Vec<WindowReceipt>,
    pub prefix: Vec<Fingerprint>,
    pub representative_t0: Vec<u8>,
    pub receipt: String,
}

fn prior_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/snapshot-20261228/runs")
        .join(PRIOR_TAG)
}

fn prior_source(root: &Path) -> Result<usize> {
    let gate = fs::read_to_string(root.join("gate.txt"))?;
    if !gate
        .lines()
        .any(|line| line == format!("exe_sha256={PRIOR_EXE}"))
        || !gate.lines().any(|line| line == "seed=6c0a0051")
        || !gate.lines().any(|line| line == "long_window_ticks=600")
        || !gate.lines().any(|line| line == "completed=gt3_5")
    {
        return Err("prior focused gate receipt differs from explicitly approved run".into());
    }
    let wall =
        fs::read_to_string(root.join("formula-wall-world-fixture/retained-proof-receipt.txt"))?;
    let manifest_hash = hex(&sha256(PRIOR_SOURCE.as_bytes()));
    if !wall
        .lines()
        .any(|line| line == format!("reviewed_current_source_manifest_sha256={manifest_hash}"))
    {
        return Err("prior focused proof manifest is not its recorded source manifest".into());
    }
    let source_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut count = 0;
    for line in PRIOR_SOURCE.lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let (expected, relative) = line.split_once(' ').ok_or("invalid prior source pin")?;
        // This one test coordinator changes under the new user decision.
        // Runtime state owners, proof format/registry/history/hash, and
        // relevant assets must remain exactly those used in the prior run.
        if relative == "crates/sim-session/tests/snapshot_long_resume.rs" {
            continue;
        }
        let bytes = fs::read(source_root.join(relative))?;
        if hex(&sha256(&bytes)) != expected {
            return Err(format!("prior gate reuse source changed: {relative}").into());
        }
        count += 1;
    }
    if count < 100 {
        return Err("prior source manifest incomplete".into());
    }
    Ok(count)
}

fn parse_fingerprint(fields: &[&str]) -> Result<Fingerprint> {
    if fields.len() != 6
        || fields[2] != fields[4]
        || fields[3] != fields[5]
        || fields[2].len() != 16
        || fields[3].len() != 64
    {
        return Err("prior continuation trace does not have two equal fingerprints".into());
    }
    let external = u64::from_str_radix(fields[2], 16)?;
    let mut internal = [0; 32];
    for (index, slot) in internal.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&fields[3][2 * index..2 * index + 2], 16)?;
    }
    Ok(Fingerprint { external, internal })
}

/// Read existing saved full canonical bytes into the already-defined proof
/// projection without constructing/stepping a race. Recompute the endpoint's
/// archived proof SHA from its actual archived full body, not just the CSV.
fn project_world(
    data: &[u8],
    out: &mut Encoder<'_>,
    bindings: &mut Vec<FrozenBinding>,
) -> std::result::Result<(), Error> {
    let mut outer = Decoder::new(data);
    let length = usize::try_from(outer.u32()?).map_err(|_| Error::LengthOutOfRange)?;
    let mut source = Decoder::new(outer.bytes(length)?);
    outer.finish()?;
    out.sized(|world| {
        let mut reader = source.record();
        let mut writer = world.record();
        while let Some(field) = reader.next_field()? {
            let id = field.id;
            let kind = field.kind;
            let value = field.decode(kind, |input| input.bytes(input.remaining()))?;
            writer.field(id, kind, |output| {
                if CONSTRUCTION_IDS.contains(&id) {
                    bindings.push(FrozenBinding {
                        id,
                        kind,
                        bytes: Arc::from(value),
                    });
                    output.u8(0);
                } else {
                    output.bytes(value);
                }
                Ok(())
            })?;
        }
        Ok(())
    })?;
    Ok(())
}

fn archived_proof_sha(full: &[u8], registry: &mut Registry) -> Result<[u8; 32]> {
    let pool = match full.first() {
        Some(0) => 1,
        Some(1) => 13,
        _ => return Err("invalid archived pool".into()),
    };
    let mut projected = full.get(..pool).ok_or("truncated archived pool")?.to_vec();
    let mut outer = Decoder::new(&full[pool..]);
    let length = usize::try_from(outer.u32()?)?;
    let mut source = Decoder::new(outer.bytes(length)?);
    outer.finish()?;
    let mut bindings = Vec::new();
    Encoder::new(&mut projected).sized(|session| {
        let mut reader = source.record();
        let mut writer = session.record();
        while let Some(field) = reader.next_field()? {
            let id = field.id;
            let kind = field.kind;
            let value = field.decode(kind, |input| input.bytes(input.remaining()))?;
            writer.field(id, kind, |output| {
                if id == 1 {
                    project_world(value, output, &mut bindings)
                } else {
                    output.bytes(value);
                    Ok(())
                }
            })?;
        }
        Ok(())
    })?;
    let meta = registry.bind(bindings)?;
    if meta.reconstruct(&projected)? != full {
        return Err("archived canonical body cannot be reconstructed exactly".into());
    }
    Ok(meta.digest(&projected))
}

fn endpoint(dir: &Path, name: &str, registry: &mut Registry) -> Result<(Vec<u8>, [u8; 32])> {
    let a = fs::read(dir.join(format!("{name}-A.state")))?;
    let b = fs::read(dir.join(format!("{name}-B.state")))?;
    if a != b {
        return Err(format!("archived endpoint {name} differs").into());
    }
    let proof = archived_proof_sha(&a, registry)?;
    Ok((a, proof))
}

fn check_window(
    dir: &Path,
    receipt: &WindowReceipt,
    end_full_sha: &str,
    registry: &mut Registry,
) -> Result<()> {
    if receipt.end != receipt.start + super::WINDOW || receipt.source > receipt.start {
        return Err("archived targeted window length differs".into());
    }
    let trace = fs::read_to_string(dir.join(format!("{}-continuation.csv", receipt.name)))?;
    let mut anchor = receipt.source;
    let mut resumed = receipt.start;
    let mut first = None;
    let mut last = None;
    for line in trace.lines().skip(1) {
        let f: Vec<_> = line.split(',').collect();
        let fingerprint = parse_fingerprint(&f)?;
        let tick: u64 = f[1].parse()?;
        match f[0] {
            "anchor-to-T" if first.is_none() && tick == anchor && tick <= receipt.start => {
                anchor += 1;
            }
            "resumed" if anchor == receipt.start + 1 && tick == resumed && tick <= receipt.end => {
                if first.is_none() {
                    first = Some(fingerprint.internal);
                }
                last = Some(fingerprint.internal);
                resumed += 1;
            }
            _ => {
                return Err(format!("archived window {} trace gap at {tick}", receipt.name).into())
            }
        }
    }
    if resumed != receipt.end + 1 {
        return Err(format!("archived window {} trace ends early", receipt.name).into());
    }
    let (_, start_proof) = endpoint(dir, &format!("{}-T", receipt.name), registry)?;
    let (end, end_proof) = endpoint(dir, &format!("{}-end", receipt.name), registry)?;
    if first != Some(start_proof) || last != Some(end_proof) || hex(&sha256(&end)) != end_full_sha {
        return Err(format!(
            "archived window {} endpoint proof/hash differs",
            receipt.name
        )
        .into());
    }
    Ok(())
}

fn archived_windows(
    root: &Path,
    case: Case,
    absent: &[&str],
    continued: bool,
) -> Result<Vec<WindowReceipt>> {
    let dir = root.join(case.name);
    let report = fs::read_to_string(dir.join("report.csv"))?;
    let mut receipts = Vec::new();
    let mut endpoints = BTreeMap::new();
    let mut product = None;
    let mut failures = Vec::new();
    let mut actual_missing = None;
    let mut finish = None;
    for line in report.lines() {
        let f: Vec<_> = line.split(',').collect();
        match f.first().copied() {
            Some("pass") if f.len() == 7 && f[1] == case.name => receipts.push(WindowReceipt {
                name: f[2].to_owned(),
                event_tick: f[3].parse()?,
                source: f[4].parse()?,
                start: f[5].parse()?,
                end: f[6].parse()?,
            }),
            Some("full_endpoint_sha256") if f.len() == 4 => {
                endpoints.insert(f[1].to_owned(), (f[2].parse::<u64>()?, f[3]));
            }
            Some("product") if f.len() == 4 => {
                product = Some((
                    f[1].parse::<u64>()?,
                    u64::from_str_radix(f[2], 16)?,
                    u64::from_str_radix(f[3], 16)?,
                ));
            }
            Some("missing-events") if f.len() == 3 => {
                actual_missing = Some((f[1].parse::<u64>()?, f[2]));
            }
            Some("baseline") if f.len() == 4 => {
                finish = Some(f[2].parse::<u64>()?);
            }
            Some("FAIL") => failures.push(line),
            _ => {}
        }
    }
    let expected_names: BTreeSet<_> = required(case)
        .into_iter()
        .filter(|name| !absent.contains(name))
        .collect();
    let actual_names: BTreeSet<_> = receipts.iter().map(|r| r.name.as_str()).collect();
    if actual_names != expected_names || actual_names.len() != receipts.len() {
        return Err(format!("{} prior completed window set differs", case.name).into());
    }
    if continued {
        if product.is_some()
            || finish.is_some()
            || failures != ["FAIL,peer case failed; proof cancelled"]
        {
            return Err(
                "representative prior run wasn't the expected interrupted continuation".into(),
            );
        }
    } else {
        let (tick, digest) = case.baseline()?;
        if product != Some((tick, digest, digest)) {
            return Err(format!("{} prior product digest did not pass", case.name).into());
        }
        if absent.is_empty() {
            if finish != Some(27904) || !failures.is_empty() { return Err("dry prior result not completed".into()); }
        } else if actual_missing != Some((30964, "rejoin"))
            || failures != ["FAIL,gt3_5_rain: mandatory event(s) absent by endpoint 30964: rejoin; not a pass"] {
            return Err("rain prior run did not solely lack the approved actual rejoin event".into());
        }
    }
    let mut registry = Registry::new();
    for window in &receipts {
        let (tick, digest) = endpoints
            .get(&window.name)
            .ok_or("missing archived full endpoint SHA")?;
        if *tick != window.end {
            return Err("archived endpoint tick differs".into());
        }
        check_window(&dir, window, digest, &mut registry)?;
    }
    Ok(receipts)
}

impl Prior {
    pub(super) fn read() -> Result<Self> {
        let root = prior_root();
        let source_count = prior_source(&root)?;
        let set = cases();
        let dry = archived_windows(&root, set[1], &[], false)?;
        let rain = archived_windows(&root, set[2], &["rejoin"], false)?;
        let representative = archived_windows(
            &root,
            set[3],
            &["pre-green", "last-lap", "post-checker"],
            true,
        )?;
        let scenarios = dry
            .iter()
            .chain(rain.iter())
            .chain(representative.iter())
            .map(|w| w.name.clone())
            .collect();
        let dir = root.join("gt3_8");
        let trace = fs::read_to_string(dir.join("pre-green-continuation.csv"))?;
        let mut prefix = Vec::new();
        for line in trace.lines().skip(1) {
            let f: Vec<_> = line.split(',').collect();
            let fingerprint = parse_fingerprint(&f)?;
            if f[0] == "anchor-to-T" && f[1] == "0" && prefix.is_empty() {
                continue;
            }
            if f[0] != "resumed" || f[1].parse::<usize>()? != prefix.len() {
                return Err("representative prior prefix is not contiguous".into());
            }
            prefix.push(fingerprint);
        }
        if prefix.len() != 26178 {
            return Err("representative prior prefix doesn't end at recorded stop tick".into());
        }
        let (t0, sha) = endpoint(&dir, "pre-green-T", &mut Registry::new())?;
        if sha != prefix[0].internal {
            return Err("representative prior start proof doesn't match prefix".into());
        }
        let receipt = format!(
            "prior={PRIOR_TAG}\nprior_exe_sha={PRIOR_EXE}\nunchanged_pinned_sources={source_count}\nreused_case=gt3_5,digest={:016x},finish=27904,windows={}\nreused_case=gt3_5_rain,digest={:016x},finish=30964,windows={},rejoin=not-applicable(observed zero)\nreused_gt3_8_windows={}\nprior_gt3_8_prefix_last_tick={}\nrepresentative requires a new continuous A/B; no typed state was retained at its interrupted tick. Its 5 prior short windows are not replayed.\n",
            set[1].baseline()?.1, dry.len(), set[2].baseline()?.1, rain.len(), representative.len(), prefix.len()-1
        );
        Ok(Self {
            completed: vec!["gt3_5", "gt3_5_rain"],
            scenarios,
            representative,
            prefix,
            representative_t0: t0,
            receipt,
        })
    }
}

#[test]
fn prior_completed_cases_and_prefix_requalify_without_resimulation() -> Result<()> {
    let prior = Prior::read()?;
    assert_eq!(prior.completed, ["gt3_5", "gt3_5_rain"]);
    assert_eq!(prior.representative.len(), 5);
    assert_eq!(prior.prefix.len(), 26178);
    assert!(
        prior.scenarios.contains("rejoin")
            && prior.scenarios.contains("overtake")
            && prior.scenarios.contains("first-contact")
    );
    eprintln!("{}", prior.receipt);
    Ok(())
}
