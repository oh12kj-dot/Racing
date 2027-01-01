//! Versioned checked native snapshots. The envelope is not authentication.
use crate::{RaceSession, ResumeInputs, SessionState, SnapshotError};
use sim_snapshot::{sha256, Encoder, State};
use std::{
    fmt, fs,
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

const MAGIC: &[u8; 8] = b"RACESNAP";
const VERSION: u32 = 4;
// Schema 3 adds complete incident/stewards history, observation buffers and
// effective incident mode identity. Schema 4 keeps the pit teams of every slower class of a mixed
// race. Schema 5 keeps the distance to the first corner's end on the track. Schema 6 keeps the
// driver-ability switches. Schema 7 keeps those and the course asphalt grip on the track (a
// circuit-branch build also wrote 6, with the grip only).
// Earlier bodies stay with their old executable.
const BODY_SCHEMA: u32 = 7;
const MAX_INFO: usize = 256 * 1024;
const MAX_BODY: usize = 128 * 1024 * 1024;
// Entire retained incident history is required. Keep the old OFF cap and
// bound the explicitly ON identity separately (long races may still exceed it).
const MAX_INCIDENT_BODY: usize = 256 * 1024 * 1024;

fn check_body_length(identity: &SnapshotIdentity, length: usize) -> Result<(), FileError> {
    if length == 0 || length > MAX_INCIDENT_BODY {
        return Err(FileError::Format("snapshot body length exceeds hard limit"));
    }
    if length <= MAX_BODY {
        return Ok(());
    }
    // Only a canonical settings record with incident logging explicitly ON
    // can admit an extended body; never infer the mode from a case name.
    let mode = (|| -> Result<(bool, bool), sim_snapshot::Error> {
        let mut d = sim_snapshot::Decoder::new(&identity.settings);
        let inputs = ResumeInputs::read(&mut d)?;
        d.finish()?;
        Ok(inputs.incident_mode())
    })()
    .map_err(|_| FileError::Format("invalid snapshot settings for extended body"))?;
    if !mode.0 {
        return Err(FileError::Format(
            "snapshot body length exceeds 128 MiB OFF limit",
        ));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Expected construction and build identity; only constructed from a real race.
pub struct SnapshotIdentity {
    revision: String,
    dirty: bool,
    executable: [u8; 32],
    code: [u8; 32],
    assets: [u8; 32],
    build_config: [u8; 32],
    settings: Vec<u8>,
    construction: [u8; 32],
    case: String,
    seed: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// File header metadata; inspection alone does not validate the body.
pub struct SnapshotInfo {
    identity: SnapshotIdentity,
    pub tick: u64,
    pub carry_over: bool,
    pub body_sha256: [u8; 32],
}

#[derive(Debug)]
pub enum FileError {
    Io(io::Error),
    Wire(sim_snapshot::Error),
    Snapshot(SnapshotError),
    Format(&'static str),
    Integrity,
    Incompatible(Vec<&'static str>),
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => e.fmt(f),
            Self::Wire(e) => e.fmt(f),
            Self::Snapshot(e) => e.fmt(f),
            Self::Format(reason) => f.write_str(reason),
            Self::Integrity => f.write_str("snapshot checksum does not match"),
            Self::Incompatible(fields) => {
                write!(f, "snapshot identity differs: {}", fields.join(", "))
            }
        }
    }
}
impl std::error::Error for FileError {}
impl From<io::Error> for FileError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<sim_snapshot::Error> for FileError {
    fn from(e: sim_snapshot::Error) -> Self {
        Self::Wire(e)
    }
}
impl From<SnapshotError> for FileError {
    fn from(e: SnapshotError) -> Self {
        Self::Snapshot(e)
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for b in bytes {
        write!(out, "{b:02x}").expect("writing to String");
    }
    out
}
fn unhex(value: &str) -> Result<Vec<u8>, FileError> {
    if value.len() % 2 != 0 {
        return Err(FileError::Format("odd hex length"));
    }
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|p| {
            let digit = |b| match b {
                b'0'..=b'9' => Ok(b - b'0'),
                b'a'..=b'f' => Ok(b - b'a' + 10),
                _ => Err(FileError::Format("invalid hex digit")),
            };
            Ok(digit(p[0])? << 4 | digit(p[1])?)
        })
        .collect()
}
fn array(value: &str) -> Result<[u8; 32], FileError> {
    unhex(value)?
        .try_into()
        .map_err(|_| FileError::Format("invalid digest length"))
}
fn valid_case(case: &str) -> bool {
    !case.is_empty()
        && case
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn actual_settings(inputs: &ResumeInputs) -> Result<Vec<u8>, FileError> {
    let mut bytes = Vec::new();
    inputs.write(&mut Encoder::new(&mut bytes))?;
    Ok(bytes)
}

fn construction_digest(bindings: Vec<sim_snapshot::FrozenBinding>) -> [u8; 32] {
    let mut bytes = b"RACING-FILE-CONSTRUCTION-v1\0".to_vec();
    for b in bindings {
        bytes.extend_from_slice(&b.id.to_le_bytes());
        bytes.push(b.kind as u8);
        bytes.extend_from_slice(&(b.bytes.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&sha256(&b.bytes));
    }
    sha256(&bytes)
}

impl SnapshotIdentity {
    /// Build revision recorded by the native build.
    pub fn revision(&self) -> &str {
        &self.revision
    }
    /// Embedded provenance and actual identity captured by race construction.
    pub fn from_race(case: &str, race: &RaceSession) -> Result<Self, FileError> {
        Self::from_inputs(
            case,
            &race.resume_inputs()?,
            construction_digest(race.world().snapshot_construction_bindings()?),
        )
    }
    fn from_inputs(
        case: &str,
        inputs: &ResumeInputs,
        construction: [u8; 32],
    ) -> Result<Self, FileError> {
        if !valid_case(case) {
            return Err(FileError::Format("invalid case name"));
        }
        Ok(Self {
            revision: env!("SNAPSHOT_BUILD_REVISION").to_owned(),
            dirty: env!("SNAPSHOT_BUILD_DIRTY") == "true",
            executable: sha256(&fs::read(std::env::current_exe()?)?),
            code: array(env!("SNAPSHOT_BUILD_CODE"))?,
            assets: array(env!("SNAPSHOT_BUILD_ASSETS"))?,
            build_config: array(env!("SNAPSHOT_BUILD_CONFIG"))?,
            settings: actual_settings(inputs)?,
            construction,
            case: case.to_owned(),
            seed: inputs.file_seed(),
        })
    }
    fn check_body(&self, state: &SessionState) -> Result<(), FileError> {
        let actual = state.file_inputs()?;
        let mut reasons = Vec::new();
        if self.seed != actual.file_seed() {
            reasons.push("body seed");
        }
        if self.settings != actual_settings(&actual)? {
            reasons.push("body settings");
        }
        if self.construction != construction_digest(state.file_construction()?) {
            reasons.push("body construction");
        }
        if reasons.is_empty() {
            Ok(())
        } else {
            Err(FileError::Incompatible(reasons))
        }
    }
    fn differences(&self, expected: &Self) -> Vec<&'static str> {
        [
            (self.revision == expected.revision, "revision"),
            (self.dirty == expected.dirty, "dirty"),
            (self.executable == expected.executable, "executable"),
            (self.code == expected.code, "code"),
            (self.assets == expected.assets, "assets"),
            (self.build_config == expected.build_config, "build_config"),
            (self.settings == expected.settings, "settings"),
            (self.construction == expected.construction, "construction"),
            (self.case == expected.case, "case"),
            (self.seed == expected.seed, "seed"),
        ]
        .into_iter()
        .filter_map(|(same, name)| (!same).then_some(name))
        .collect()
    }
}

impl SnapshotInfo {
    /// Human-readable preset label.
    pub fn case(&self) -> &str {
        &self.identity.case
    }
    /// The seed recorded in the file.
    pub fn seed(&self) -> u64 {
        self.identity.seed
    }
    /// Header-only display. Neither this view nor its length check proves body integrity.
    pub fn json(&self) -> String {
        let id = &self.identity;
        format!(
            concat!(
                "{{\n",
                "\"schema\":{},\n",
                "\"revision\":\"{}\",\n",
                "\"dirty\":{},\n",
                "\"executable\":\"{}\",\n",
                "\"code\":\"{}\",\n",
                "\"assets\":\"{}\",\n",
                "\"build_config\":\"{}\",\n",
                "\"settings\":\"{}\",\n",
                "\"construction\":\"{}\",\n",
                "\"case\":\"{}\",\n",
                "\"seed\":{},\n",
                "\"tick\":{},\n",
                "\"carry_over\":{},\n",
                "\"body_sha256\":\"{}\"\n",
                "}}\n"
            ),
            BODY_SCHEMA,
            id.revision,
            id.dirty,
            hex(&id.executable),
            hex(&id.code),
            hex(&id.assets),
            hex(&id.build_config),
            hex(&id.settings),
            hex(&id.construction),
            id.case,
            id.seed,
            self.tick,
            self.carry_over,
            hex(&self.body_sha256)
        )
    }
    fn parse(bytes: &[u8]) -> Result<Self, FileError> {
        let text =
            std::str::from_utf8(bytes).map_err(|_| FileError::Format("invalid header UTF-8"))?;
        let mut lines = text.lines();
        if lines.next() != Some("{") {
            return Err(FileError::Format("invalid header start"));
        }
        let mut read = |prefix| {
            lines
                .next()
                .and_then(|l| l.strip_prefix(prefix))
                .ok_or(FileError::Format("missing or invalid header field"))
        };
        fn quoted(line: &str) -> Result<&str, FileError> {
            line.strip_suffix("\",")
                .ok_or(FileError::Format("invalid header string"))
        }
        let boolean = |s| match s {
            "true," => Ok(true),
            "false," => Ok(false),
            _ => Err(FileError::Format("invalid boolean")),
        };
        let number = |s: &str| {
            s.strip_suffix(',')
                .and_then(|v| v.parse::<u64>().ok())
                .ok_or(FileError::Format("invalid number"))
        };
        if number(read("\"schema\":")?)? != u64::from(BODY_SCHEMA) {
            return Err(FileError::Format("unsupported body schema version"));
        }
        let revision = quoted(read("\"revision\":\"")?)?.to_owned();
        if revision.len() != 40 || !revision.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(FileError::Format("invalid revision"));
        }
        let info = Self {
            identity: SnapshotIdentity {
                revision,
                dirty: boolean(read("\"dirty\":")?)?,
                executable: array(quoted(read("\"executable\":\"")?)?)?,
                code: array(quoted(read("\"code\":\"")?)?)?,
                assets: array(quoted(read("\"assets\":\"")?)?)?,
                build_config: array(quoted(read("\"build_config\":\"")?)?)?,
                settings: unhex(quoted(read("\"settings\":\"")?)?)?,
                construction: array(quoted(read("\"construction\":\"")?)?)?,
                case: quoted(read("\"case\":\"")?)?.to_owned(),
                seed: number(read("\"seed\":")?)?,
            },
            tick: number(read("\"tick\":")?)?,
            carry_over: boolean(read("\"carry_over\":")?)?,
            body_sha256: array(
                read("\"body_sha256\":\"")?
                    .strip_suffix('"')
                    .ok_or(FileError::Format("invalid body digest"))?,
            )?,
        };
        if !valid_case(&info.identity.case) || info.json().as_bytes() != bytes {
            return Err(FileError::Format("noncanonical header"));
        }
        Ok(info)
    }
}

fn take_array<const N: usize>(file: &mut impl Read) -> Result<[u8; N], FileError> {
    let mut result = [0; N];
    file.read_exact(&mut result)?;
    Ok(result)
}
fn lengths(file: &mut fs::File) -> Result<(usize, usize), FileError> {
    if &take_array::<8>(file)? != MAGIC {
        return Err(FileError::Format("invalid snapshot magic"));
    }
    if u32::from_le_bytes(take_array(file)?) != VERSION {
        return Err(FileError::Format("unsupported snapshot envelope version"));
    }
    let info = u32::from_le_bytes(take_array(file)?) as usize;
    let body = u32::from_le_bytes(take_array(file)?) as usize;
    if info == 0 || info > MAX_INFO || body == 0 || body > MAX_INCIDENT_BODY {
        return Err(FileError::Format("snapshot length exceeds limit"));
    }
    if file.metadata()?.len() != (20 + info + body + 32) as u64 {
        return Err(FileError::Format("incorrect snapshot file length"));
    }
    Ok((info, body))
}

pub fn snapshot_file_info(path: &Path) -> Result<SnapshotInfo, FileError> {
    let mut file = fs::File::open(path)?;
    let (length, body_length) = lengths(&mut file)?;
    let mut header = vec![0; length];
    file.read_exact(&mut header)?;
    let info = SnapshotInfo::parse(&header)?;
    check_body_length(&info.identity, body_length)?;
    Ok(info)
}

pub fn load_snapshot_file(
    path: &Path,
    expected: &SnapshotIdentity,
    carry_over: bool,
) -> Result<(SessionState, SnapshotInfo, Vec<&'static str>), FileError> {
    let mut file = fs::File::open(path)?;
    let (info_length, body_length) = lengths(&mut file)?;
    // Read the bounded header first. An incompatible or non-ON identity can
    // never force a 256 MiB allocation merely by declaring a large length.
    let mut contents = vec![0; info_length];
    file.read_exact(&mut contents)?;
    let mut info = SnapshotInfo::parse(&contents)?;
    let differences = info.identity.differences(expected);
    if !carry_over && (info.carry_over || !differences.is_empty()) {
        let mut reasons = differences;
        if info.carry_over {
            reasons.push("carry_over");
        }
        return Err(FileError::Incompatible(reasons));
    }
    // Only provenance-only differences are presently known safe. No schema
    // migrations or changes in actual settings/assets/code are approved.
    if carry_over
        && differences
            .iter()
            .any(|d| !matches!(*d, "revision" | "dirty" | "executable"))
    {
        return Err(FileError::Incompatible(differences));
    }
    check_body_length(expected, body_length)?;
    contents
        .try_reserve_exact(body_length)
        .map_err(|_| FileError::Format("snapshot body allocation failed"))?;
    contents.resize(info_length + body_length, 0);
    file.read_exact(&mut contents[info_length..])?;
    let digest: [u8; 32] = take_array(&mut file)?;
    if sha256(&contents) != digest {
        return Err(FileError::Integrity);
    }
    let body = &contents[info_length..];
    if sha256(body) != info.body_sha256 {
        return Err(FileError::Integrity);
    }
    let mut state = SessionState::from_canonical_bytes(body)?;
    state.validate_file_structure().map_err(FileError::Format)?;
    if state.canonical_bytes()? != body {
        return Err(FileError::Format("noncanonical body"));
    }
    info.identity.check_body(&state)?;
    expected.check_body(&state)?;
    if state.tick() != info.tick {
        return Err(FileError::Format("snapshot tick differs from header"));
    }
    if state.is_carry_over() != info.carry_over {
        return Err(FileError::Format("snapshot origin differs from header"));
    }
    info.carry_over |= carry_over;
    state.mark_carry_over(info.carry_over);
    Ok((state, info, differences))
}

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
pub fn save_snapshot_file(
    path: &Path,
    state: &SessionState,
    identity: SnapshotIdentity,
) -> Result<(), FileError> {
    state.validate_file_structure().map_err(FileError::Format)?;
    identity.check_body(state)?;
    let current = SnapshotIdentity::from_inputs(
        &identity.case,
        &state.file_inputs()?,
        construction_digest(state.file_construction()?),
    )?;
    let differences = identity.differences(&current);
    if !differences.is_empty() {
        return Err(FileError::Incompatible(differences));
    }
    let body = state.canonical_bytes()?;
    let info = SnapshotInfo {
        identity,
        tick: state.tick(),
        carry_over: state.is_carry_over(),
        body_sha256: sha256(&body),
    };
    write_envelope(path, &info, &body)
}

fn write_envelope(path: &Path, info: &SnapshotInfo, body: &[u8]) -> Result<(), FileError> {
    let mut bytes = info.json().into_bytes();
    let info_length = bytes.len();
    let body_length = body.len();
    if info_length == 0 || info_length > MAX_INFO {
        return Err(FileError::Format("snapshot header length exceeds limit"));
    }
    check_body_length(&info.identity, body_length)?;
    bytes
        .try_reserve_exact(body_length)
        .map_err(|_| FileError::Format("snapshot body allocation failed"))?;
    bytes.extend_from_slice(body);
    let digest = sha256(&bytes);
    let suffix = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let temporary = path.with_extension(format!("tmp-{}-{suffix}", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| -> Result<(), FileError> {
        file.write_all(MAGIC)?;
        file.write_all(&VERSION.to_le_bytes())?;
        file.write_all(&(info_length as u32).to_le_bytes())?;
        file.write_all(&(body_length as u32).to_le_bytes())?;
        file.write_all(&bytes)?;
        file.write_all(&digest)?;
        file.sync_all()?;
        drop(file);
        // Publish atomically without overwriting an existing target.
        fs::hard_link(&temporary, path)?;
        Ok(())
    })();
    let cleanup = fs::remove_file(&temporary);
    result?;
    cleanup?;
    Ok(())
}

#[cfg(test)]
mod tests;
