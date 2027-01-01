//! Stage 3 only: real fresh-process save/load/continuation and envelope negatives.
//! All files remain inside the snapshot worktree target directory.
use super::*;
use crate::{Pb2Config, StrategyArm};
use sim_track::surface::SurfaceCondition;
use std::{
    io::BufWriter,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[path = "../../tests/snapshot_long/projection.rs"]
mod projection;
const SEED: u64 = 0x6C0A_0051;
const TRACK: &str = include_str!("../../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../../assets/tracks/aoyama_ring.pit.json");
const CHILD: &str = "snapshot_file::tests::child";
const WINDOW: u64 = 600;

fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn race(case: &str) -> Result<RaceSession> {
    let config = match case {
        "gt3_5" => Pb2Config::app_gt3(true, 5).with_desktop_pits(),
        "gt3_5_rain" => {
            let mut c = Pb2Config::app_gt3(true, 5).with_desktop_pits();
            c.surface_condition = SurfaceCondition::LightRainWithWets;
            c
        }
        "gt3_8" => Pb2Config::app_gt3(true, 8).with_desktop_pits(),
        "road_rain" => {
            let mut c = Pb2Config::app_road();
            c.surface_condition = SurfaceCondition::LightRainWithWets;
            c
        }
        _ => return Err("unsupported Stage3 proof case".into()),
    };
    Ok(RaceSession::new_with_config(
        TRACK,
        SPEC,
        PIT,
        SEED,
        StrategyArm::All,
        &config,
    )?)
}
fn trace(race: &mut RaceSession, path: &Path, until: u64, end: &Path) -> Result<()> {
    let mut registry = projection::Registry::new();
    let mut bytes = Vec::new();
    let mut out = BufWriter::new(fs::File::create(path)?);
    writeln!(out, "tick,fnv,proof_sha256")?;
    loop {
        let bindings = race.write_proof_continuation(&mut bytes)?;
        let meta = registry.bind(bindings)?;
        writeln!(
            out,
            "{},{:016x},{}",
            race.sim_tick(),
            race.snapshot_observation_digest(),
            hex(&meta.digest(&bytes))
        )?;
        if race.sim_tick() == until {
            let state = race.save_state()?;
            state.validate_file_structure().map_err(FileError::Format)?;
            let full = state.canonical_bytes()?;
            assert!(meta.reconstruct(&bytes)? == full);
            fs::write(end, full)?;
            break;
        }
        race.step(1);
    }
    out.flush()?;
    Ok(())
}
#[test]
fn child() {
    let Ok(role) = std::env::var("RACING_SNAPSHOT_FILE_CHILD") else {
        return;
    };
    run_child(&role).unwrap();
}
fn run_child(role: &str) -> Result<()> {
    let dir =
        PathBuf::from(std::env::var_os("RACING_SNAPSHOT_FILE_DIR").ok_or("missing proof dir")?);
    let case = std::env::var("RACING_SNAPSHOT_FILE_CASE")?;
    let tick: u64 = std::env::var("RACING_SNAPSHOT_FILE_TICK")?.parse()?;
    let mut race = race(&case)?;
    let identity = SnapshotIdentity::from_race(&case, &race)?;
    let path = dir.join("saved.snapshot");
    println!(
        "pid={} role={role} case={case} tick={tick}",
        std::process::id()
    );
    match role {
        "continuous" => {
            race.step(tick as u32);
            fs::write(dir.join("A-T.state"), race.save_state()?.canonical_bytes()?)?;
            trace(
                &mut race,
                &dir.join("A.csv"),
                tick + WINDOW,
                &dir.join("A-end.state"),
            )?;
        }
        "writer" => {
            race.step(tick as u32);
            let state = race.save_state()?;
            let start = Instant::now();
            save_snapshot_file(&path, &state, identity)?;
            println!(
                "write_ms={:.3} file_bytes={}",
                start.elapsed().as_secs_f64() * 1000.0,
                fs::metadata(&path)?.len()
            );
            fs::write(dir.join("producer-T.state"), state.canonical_bytes()?)?;
        }
        "qualified-archive-writer" => {
            let bytes = fs::read(dir.join("qualified-A-T.state"))?;
            let state = SessionState::from_canonical_bytes(&bytes)?;
            assert_eq!(state.tick(), tick);
            assert!(state.canonical_bytes()? == bytes);
            // Check the actual independent construction before publishing a
            // new envelope. This is a conversion of qualified raw evidence,
            // not a claim that the earlier process wrote this file.
            let _ = RaceSession::resume(&race.resume_inputs()?, &state)?;
            let start = Instant::now();
            save_snapshot_file(&path, &state, identity)?;
            println!(
                "archive_write_ms={:.3} file_bytes={}",
                start.elapsed().as_secs_f64() * 1000.0,
                fs::metadata(&path)?.len()
            );
        }
        "reader" => {
            let info = snapshot_file_info(&path)?;
            assert_eq!(info.tick, tick);
            println!("info={}", info.json());
            let start = Instant::now();
            let (state, info, differences) = load_snapshot_file(&path, &identity, false)?;
            let mut resumed = RaceSession::resume(&race.resume_inputs()?, &state)?;
            println!(
                "read_resume_ms={:.3}",
                start.elapsed().as_secs_f64() * 1000.0
            );
            assert!(!info.carry_over && differences.is_empty());
            fs::write(
                dir.join("B-T.state"),
                resumed.save_state()?.canonical_bytes()?,
            )?;
            trace(
                &mut resumed,
                &dir.join("B.csv"),
                tick + WINDOW,
                &dir.join("B-end.state"),
            )?;
        }
        _ => return Err("unknown child role".into()),
    }
    Ok(())
}
fn launch(dir: &Path, case: &str, tick: u64, role: &str, deadline: Instant) -> Result<()> {
    let log = fs::File::create(dir.join(format!("{role}.log")))?;
    let mut child = Command::new(std::env::current_exe()?)
        .args(["--exact", CHILD, "--nocapture", "--test-threads=1"])
        .env("RACING_SNAPSHOT_FILE_CHILD", role)
        .env("RACING_SNAPSHOT_FILE_DIR", dir)
        .env("RACING_SNAPSHOT_FILE_CASE", case)
        .env("RACING_SNAPSHOT_FILE_TICK", tick.to_string())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .spawn()?;
    println!("child={} {case} {role}", child.id());
    loop {
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(());
            }
            return Err(format!("{role} child failed: {status}, see {}", dir.display()).into());
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Err(format!("{role} exceeded shared Stage3 deadline").into());
        }
        thread::sleep(Duration::from_millis(100));
    }
}
fn same(a: &Path, b: &Path) -> Result<()> {
    let a_bytes = fs::read(a)?;
    let b_bytes = fs::read(b)?;
    if a_bytes != b_bytes {
        let first = a_bytes
            .iter()
            .zip(&b_bytes)
            .position(|(a, b)| a != b)
            .unwrap_or(a_bytes.len().min(b_bytes.len()));
        return Err(format!(
            "first distinct byte at {first}; {} vs {}",
            a.display(),
            b.display()
        )
        .into());
    }
    Ok(())
}
fn archive_trace(src: &Path, target: &Path, start: u64) -> Result<()> {
    let input = fs::read_to_string(src)?;
    let mut out = BufWriter::new(fs::File::create(target)?);
    writeln!(out, "tick,fnv,proof_sha256")?;
    let mut expected = start;
    for line in input.lines().skip(1) {
        let f: Vec<_> = line.split(',').collect();
        if f.len() != 6 || f[2] != f[4] || f[3] != f[5] {
            return Err("previous trace unequal or malformed".into());
        }
        if f[0] != "resumed" {
            continue;
        }
        let tick: u64 = f[1].parse()?;
        if tick != expected {
            return Err("previous trace missing tick".into());
        }
        writeln!(out, "{tick},{},{}", f[2], f[3])?;
        expected += 1;
    }
    if expected != start + WINDOW + 1 {
        return Err("previous trace incomplete".into());
    }
    Ok(())
}
fn qualify_sources(out: &Path) -> Result<()> {
    let pinned =
        include_str!("../../../../docs/snapshot/2026-12-28/formula-wall-reuse-manifest.txt");
    let approved =
        include_str!("../../../../docs/snapshot/2026-12-28/stage3-source-qualification.txt");
    let mut receipt = fs::File::create(out.join("source-qualification.txt"))?;
    let mut count = 0;
    for line in pinned
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (old, path) = line.split_once(' ').ok_or("bad prior source manifest")?;
        let current = hex(&sha256(&fs::read(project().join(path))?));
        if current != old {
            // Explicitly scoped to Stage3-only additions and module. The
            // independent audit must confirm the gated additions.
            if !approved
                .lines()
                .any(|l| l == format!("{old} {current} {path}"))
            {
                return Err(format!("prior source changed: {path}").into());
            }
            writeln!(receipt, "stage3-only {path} {old} {current}")?;
        } else {
            count += 1;
        }
    }
    if count < 250 {
        return Err("prior source manifest incomplete".into());
    }
    writeln!(receipt, "unchanged_pins={count}")?;
    Ok(())
}
fn archived(
    root: &Path,
    out: &Path,
    tag: &str,
    case: &str,
    scene: &str,
    tick: u64,
    deadline: Instant,
) -> Result<()> {
    let prior = root.join(tag).join(case);
    let gate = fs::read_to_string(root.join(tag).join("gate.txt"))?;
    let expected_exe = match tag {
        "focused-projected-20261228-162341" => {
            "c99024b4a77a2f32472cbb2085f8e4b6a8cbd6741e1692a24b3865983a8cec94"
        }
        "focused-remaining-20261228-164533" => {
            "32d884384d2e87cc59f43d7eb7d0032f6626320b8e1ee5075c416a4116ad8421"
        }
        _ => return Err("unexpected prior gate".into()),
    };
    if !gate
        .lines()
        .any(|l| l == format!("exe_sha256={expected_exe}"))
    {
        return Err("prior executable receipt mismatch".into());
    }
    let report = fs::read_to_string(prior.join("report.csv"))?;
    let pass_prefix = format!("pass,{case},{scene},");
    let pass = report
        .lines()
        .find(|l| l.starts_with(&pass_prefix))
        .ok_or("prior PASS receipt missing")?;
    let f: Vec<_> = pass.split(',').collect();
    if f.len() != 7 || f[5].parse::<u64>()? != tick || f[6].parse::<u64>()? != tick + WINDOW {
        return Err("prior window does not match".into());
    }
    let a_t = prior.join(format!("{scene}-T-A.state"));
    let a_end = prior.join(format!("{scene}-end-A.state"));
    same(&a_t, &prior.join(format!("{scene}-T-B.state")))?;
    same(&a_end, &prior.join(format!("{scene}-end-B.state")))?;
    let expected_full = format!(
        "full_endpoint_sha256,{scene},{},{}",
        tick + WINDOW,
        hex(&sha256(&fs::read(&a_end)?))
    );
    if !report.lines().any(|l| l == expected_full) {
        return Err("old end full SHA mismatch".into());
    }
    let dir = out.join(format!("{case}-{scene}"));
    fs::create_dir(&dir)?;
    fs::copy(&a_t, dir.join("qualified-A-T.state"))?;
    archive_trace(
        &prior.join(format!("{scene}-continuation.csv")),
        &dir.join("A.csv"),
        tick,
    )?;
    fs::write(
        dir.join("prior-receipt.txt"),
        format!("{tag}\n{expected_exe}\n{pass}\n{expected_full}\n"),
    )?;
    launch(&dir, case, tick, "qualified-archive-writer", deadline)?;
    launch(&dir, case, tick, "reader", deadline)?;
    same(&a_t, &dir.join("B-T.state"))?;
    same(&a_end, &dir.join("B-end.state"))?;
    same(&dir.join("A.csv"), &dir.join("B.csv"))?;
    println!(
        "PASS archived {case} {scene} {tick}..{} (601 fingerprints, exact endpoints)",
        tick + WINDOW
    );
    Ok(())
}

#[test]
#[ignore = "run the focused process gate once"]
fn focused_file_gate() -> Result<()> {
    let root = project().join("target/snapshot-20261228/runs");
    let tag = std::env::var("RACING_SNAPSHOT_FILE_TAG")?;
    if !valid_case(&tag) || !tag.starts_with("stage3-") {
        return Err("bad gate tag".into());
    }
    let out = root.join(tag);
    fs::create_dir(&out)?;
    let deadline = Instant::now() + Duration::from_secs(1200);
    qualify_sources(&out)?;
    let dir = out.join("fresh-gt3");
    fs::create_dir(&dir)?;
    let tick = 240;
    launch(&dir, "gt3_5", tick, "continuous", deadline)?;
    launch(&dir, "gt3_5", tick, "writer", deadline)?;
    launch(&dir, "gt3_5", tick, "reader", deadline)?;
    same(&dir.join("A-T.state"), &dir.join("producer-T.state"))?;
    same(&dir.join("A-T.state"), &dir.join("B-T.state"))?;
    same(&dir.join("A-end.state"), &dir.join("B-end.state"))?;
    same(&dir.join("A.csv"), &dir.join("B.csv"))?;
    println!(
        "PASS fresh three processes GT3 {tick}..{} (601 fingerprints, exact endpoints)",
        tick + WINDOW
    );
    archived(
        &root,
        &out,
        "focused-projected-20261228-162341",
        "gt3_8",
        "pit-service",
        16034,
        deadline,
    )?;
    archived(
        &root,
        &out,
        "focused-projected-20261228-162341",
        "gt3_5_rain",
        "wet-midrace",
        12081,
        deadline,
    )?;
    archived(
        &root,
        &out,
        "focused-remaining-20261228-164533",
        "gt3_8",
        "last-lap",
        39138,
        deadline,
    )?;
    fs::write(
        out.join("PASS.txt"),
        "fresh three-process and 3 qualified archive windows passed; no whole-race rerun\n",
    )?;
    Ok(())
}

#[test]
fn selected_course_checkpoint_identity_and_continuation() -> Result<()> {
    let dir = project()
        .join("target/circuits-20261230")
        .join(format!("selected-course-checkpoint-{}", std::process::id()));
    let mut invalid = race("gt3_5")?;
    let start_finish = invalid.world.track().start_finish_s();
    invalid.incident_layout = crate::IncidentLayout::Selected(Some(start_finish));
    let inputs = invalid.snapshot_inputs.take().unwrap().for_selected_course(
        "selected",
        "{\"rules\": 1}",
        Some(start_finish),
    );
    let invalid = invalid.with_snapshot_inputs(inputs);
    assert!(invalid.save_state().is_err());
    fs::create_dir_all(&dir)?;
    for capture in [false, true] {
        // Reuse the available GT3 construction as a codec fixture. The
        // selected-course construction and pit window are verified separately.
        let configured = |id, rules| -> Result<RaceSession> {
            let mut race = race("gt3_5")?;
            race.incident_layout = crate::IncidentLayout::Selected(Some(392.0));
            let inputs =
                race.snapshot_inputs
                    .take()
                    .unwrap()
                    .for_selected_course(id, rules, Some(392.0));
            let mut race = race.with_snapshot_inputs(inputs);
            if capture {
                race.enable_contact_observation().unwrap();
            }
            Ok(race)
        };
        let case = "selected_course_codec";
        let mut continuous = configured("selected", "{\"rules\": 1}")?;
        let expected = continuous.resume_inputs()?;
        let identity = SnapshotIdentity::from_race(case, &continuous)?;
        continuous.step(140);
        let state = continuous.save_state()?;
        let file = dir.join(if capture {
            "on.snapshot"
        } else {
            "off.snapshot"
        });
        save_snapshot_file(&file, &state, identity.clone())?;
        let (decoded, _, _) = load_snapshot_file(&file, &identity, false)?;
        let mut memory = RaceSession::resume(&expected, &state)?;
        let mut file_race = RaceSession::resume(&expected, &decoded)?;
        assert!(matches!(
            file_race.incident_layout,
            crate::IncidentLayout::Selected(Some(392.0))
        ));
        if capture {
            assert_eq!(
                file_race
                    .incident_capture
                    .as_ref()
                    .unwrap()
                    .first_corner_exit_s,
                392.0
            );
        }
        let mut want = Vec::new();
        let mut got = Vec::new();
        for _ in 0..5 {
            continuous.step(1);
            memory.step(1);
            file_race.step(1);
            continuous.write_continuation(&mut want)?;
            for restored in [&memory, &file_race] {
                restored.write_continuation(&mut got)?;
                assert!(got == want);
            }
            let want_bindings = continuous.write_proof_continuation(&mut want)?;
            let got_bindings = file_race.write_proof_continuation(&mut got)?;
            assert!(got == want);
            assert_eq!(want_bindings.len(), got_bindings.len());
            for (want, got) in want_bindings.iter().zip(&got_bindings) {
                assert_eq!((want.id, want.kind), (got.id, got.kind));
                assert!(want.bytes == got.bytes);
            }
        }
        for (id, rules, field) in [
            ("different", "{\"rules\": 1}", "selected circuit"),
            ("selected", "{\"rules\": 2}", "circuit rules"),
        ] {
            let changed = configured(id, rules)?;
            assert!(matches!(
                RaceSession::resume(&changed.resume_inputs()?, &state),
                Err(SnapshotError::IncompatibleInputs(fields)) if fields == [field]
            ));
            let changed = SnapshotIdentity::from_race(case, &changed)?;
            for carry in [false, true] {
                assert!(matches!(
                    load_snapshot_file(&file, &changed, carry),
                    Err(FileError::Incompatible(fields)) if fields == ["settings"]
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn strict_file_negatives() -> Result<()> {
    let dir = project()
        .join("target/snapshot-20261228")
        .join(format!("file-negatives-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let mut race = race("gt3_5")?;
    race.step(130);
    let state = race.save_state()?;
    let id = SnapshotIdentity::from_race("gt3_5", &race)?;
    let file = dir.join("valid.snapshot");
    let bad = dir.join("negative.snapshot");
    save_snapshot_file(&file, &state, id.clone())?;
    let body = state.canonical_bytes()?;
    let good = fs::read(&file)?;
    let info = snapshot_file_info(&file)?;
    let (loaded, _, _) = load_snapshot_file(&file, &id, false)?;
    assert!(loaded.canonical_bytes()? == body);
    let assert_bad = |reason: &str, carry: bool| {
        let error = load_snapshot_file(&bad, &id, carry)
            .err()
            .expect("negative accepted");
        assert!(error.to_string().contains(reason), "{error}");
        fs::remove_file(&bad).unwrap();
    };
    assert!(save_snapshot_file(&file, &state, id.clone()).is_err());
    assert!(fs::read(&file)? == good);
    assert!(fs::read_dir(&dir)?.all(|e| !e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .contains("tmp-")));
    let mut bytes = good.clone();
    bytes[8] ^= 1;
    fs::write(&bad, &bytes)?;
    assert_bad("version", false);
    let mut bytes = good.clone();
    bytes[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    fs::write(&bad, &bytes)?;
    assert_bad("length", false);
    fs::write(&bad, &good[..good.len() - 1])?;
    assert_bad("length", false);
    let mut bytes = good.clone();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&bad, &bytes)?;
    assert_bad("checksum", false);
    let mut modified = info.clone();
    modified.tick += 1;
    write_envelope(&bad, &modified, &body)?;
    assert_bad("tick", false);
    let mut modified = info.clone();
    modified.body_sha256[0] ^= 1;
    write_envelope(&bad, &modified, &body)?;
    assert_bad("checksum", false);
    let mut modified = info.clone();
    modified.identity.code[0] ^= 1;
    write_envelope(&bad, &modified, &body)?;
    assert_bad("code", false);
    write_envelope(&bad, &modified, &body)?;
    assert_bad("code", true);
    let mut modified = info.clone();
    modified.identity.assets[0] ^= 1;
    write_envelope(&bad, &modified, &body)?;
    assert_bad("assets", false);
    write_envelope(&bad, &modified, &body)?;
    assert_bad("assets", true);
    let mut modified = info.clone();
    modified.identity.settings[0] ^= 1;
    write_envelope(&bad, &modified, &body)?;
    assert_bad("settings", false);
    write_envelope(&bad, &modified, &body)?;
    assert_bad("settings", true);
    let wrong = SnapshotIdentity::from_race("gt3_5", &super::tests::race("gt3_5_rain")?)?;
    assert!(load_snapshot_file(&file, &wrong, false)
        .err()
        .unwrap()
        .to_string()
        .contains("settings"));
    assert!(save_snapshot_file(&bad, &state, wrong).is_err());
    assert!(!bad.exists());
    let mut modified = info.clone();
    modified.identity.revision = "0".repeat(40);
    write_envelope(&bad, &modified, &body)?;
    assert_bad("revision", false);
    write_envelope(&bad, &modified, &body)?;
    let (carried, carried_info, differences) = load_snapshot_file(&bad, &id, true)?;
    assert!(carried.is_carry_over() && carried_info.carry_over && differences == ["revision"]);
    fs::remove_file(&bad)?;
    save_snapshot_file(&bad, &carried, id.clone())?;
    assert_bad("carry_over", false);
    // A correctly rehashed header/body pair with a mismatching claimed input
    // cannot be accepted just because expected metadata matches it.
    let mut false_info = info.clone();
    false_info.identity.seed += 1;
    write_envelope(&bad, &false_info, &body)?;
    assert!(load_snapshot_file(&bad, &false_info.identity, false)
        .err()
        .unwrap()
        .to_string()
        .contains("body seed"));
    fs::remove_file(&bad)?;
    for (index, reason) in [(0, "per-car arrays"), (1, "car/time reference")] {
        let mut invalid = SessionState::from_canonical_bytes(&body)?;
        invalid.test_corrupt_structure(index);
        let raw = invalid.canonical_bytes()?;
        let mut header = info.clone();
        header.body_sha256 = sha256(&raw);
        write_envelope(&bad, &header, &raw)?;
        assert_bad(reason, false);
        assert!(save_snapshot_file(&bad, &invalid, id.clone()).is_err());
        assert!(!bad.exists());
    }
    println!("PASS strict identity, body/header, version, length, truncation, integrity, carry-over persistence, no-overwrite atomic publication");
    fs::remove_file(&file)?;
    fs::remove_dir(&dir)?;
    Ok(())
}

#[test]
fn incident_snapshot_capacity_identity_boundaries() -> Result<()> {
    let mut off = race("gt3_5")?;
    let off_id = SnapshotIdentity::from_race("gt3_5", &off)?;
    assert!(check_body_length(&off_id, MAX_BODY).is_ok());
    assert!(check_body_length(&off_id, MAX_BODY + 1).is_err());
    off.enable_contact_observation().unwrap();
    let observed = SnapshotIdentity::from_race("gt3_5-observed", &off)?;
    assert!(check_body_length(&observed, MAX_BODY + 1).is_ok());
    assert!(check_body_length(&observed, MAX_INCIDENT_BODY).is_ok());
    assert!(check_body_length(&observed, MAX_INCIDENT_BODY + 1).is_err());
    let mut on = race("gt3_5")?;
    on.enable_incident_logging(true).unwrap();
    let stewards = SnapshotIdentity::from_race("gt3_5-stewards", &on)?;
    assert!(check_body_length(&stewards, MAX_INCIDENT_BODY).is_ok());
    assert!(check_body_length(&stewards, 0).is_err());
    let mut wrong = stewards.clone();
    wrong.settings = off_id.settings.clone();
    assert!(check_body_length(&wrong, MAX_BODY + 1).is_err());
    wrong.settings.clear();
    assert!(check_body_length(&wrong, MAX_BODY + 1).is_err());
    Ok(())
}

#[test]
#[ignore = "qualify previously observed actual scene bodies after validator-only changes"]
fn incident_snapshot_prior_body_qualification() -> Result<()> {
    // Old files deliberately do not strict-load under this newer executable.
    // Check original checksummed bodies against the current (same schema)
    // structural validators and exact raw re-encoding without racing again.
    for (name, tick) in [
        ("threshold_pending", 2390),
        ("closed_pending", 2459),
        ("ruling_observed", 2990),
    ] {
        let path = project()
            .join("target/incident-snapshot-20261228")
            .join(format!("{name}.racesnap"));
        let mut f = fs::File::open(&path)?;
        let (header_length, body_length) = lengths(&mut f)?;
        let mut contents = vec![0; header_length + body_length];
        f.read_exact(&mut contents)?;
        let checksum: [u8; 32] = take_array(&mut f)?;
        assert_eq!(sha256(&contents), checksum);
        let info = SnapshotInfo::parse(&contents[..header_length])?;
        let body = &contents[header_length..];
        assert_eq!(sha256(body), info.body_sha256);
        assert_eq!(info.tick, tick);
        let state = SessionState::from_canonical_bytes(body)?;
        state.validate_file_structure().map_err(FileError::Format)?;
        assert_eq!(state.tick(), tick);
        assert!(state.canonical_bytes()? == body);
        println!("qualified retained {name} tick={tick} body_bytes={body_length}; old executable identity retained");
    }
    Ok(())
}

/// A saved state holds none of the strategy's circuit values. A race loaded from a file has to
/// take them from the race it is resumed into, or it silently decides with Aoyama's.
#[test]
fn resumed_race_keeps_the_circuit_values_of_its_strategy() -> Result<()> {
    use crate::race_setup::{PitChoice, RaceSetup};
    const GEOMETRY: &str = include_str!("../../../../assets/tracks/hayakaze_speedway.track.json");
    const RULES: &str = include_str!("../../../../assets/tracks/hayakaze_speedway.rules.json");
    const LANE: &str = include_str!("../../../../assets/tracks/hayakaze_speedway.pit.json");
    let catalog = sim_track::catalog::TrackCatalog::bundled()?;
    let entry = catalog.select("hayakaze_speedway")?;
    let setup = RaceSetup {
        laps: 15,
        pit: PitChoice::Mandatory,
        strategy_v2: true,
        ..RaceSetup::default()
    };
    let fresh = || {
        RaceSession::new_on_course(
            crate::CourseAssets {
                entry,
                geometry_json: GEOMETRY,
                rules_json: Some(RULES),
                pit_json: LANE,
            },
            SPEC,
            SEED,
            &setup,
            None,
        )
    };
    let mut continuous = fresh()?;
    let identity = SnapshotIdentity::from_race("hayakaze_strategy", &continuous)?;
    continuous.step(600);
    let state = continuous.save_state()?;
    let dir = project()
        .join("target")
        .join(format!("strategy-course-checkpoint-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let file = dir.join("race.snapshot");
    save_snapshot_file(&file, &state, identity.clone())?;
    let (decoded, _, _) = load_snapshot_file(&file, &identity, false)?;
    let mut loaded = RaceSession::resume(&fresh()?.resume_inputs()?, &decoded)?;
    fs::remove_dir_all(&dir)?;
    let course = |race: &RaceSession| race.pit.strategy_v2.as_ref().map(|s| s.course);
    let own = course(&continuous).expect("strategy on");
    assert_ne!(own, crate::strategy_course::CourseStrategy::default());
    assert_eq!(course(&loaded), Some(own));
    // Saved again, it still carries them.
    let again = loaded.save_state()?;
    let second = RaceSession::resume(&loaded.resume_inputs()?, &again)?;
    assert_eq!(course(&second), Some(own));
    continuous.step(600);
    loaded.step(600);
    let (mut want, mut got) = (Vec::new(), Vec::new());
    continuous.write_continuation(&mut want)?;
    loaded.write_continuation(&mut got)?;
    assert!(got == want);
    Ok(())
}
