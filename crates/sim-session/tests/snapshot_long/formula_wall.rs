//! Independent fixture for a real venue-wall resolution in Formula.
//! The product presets do not enable venue walls.

use super::{compare_endpoint, formula_fixture, hex, sha256, Result, WINDOW};
use sim_core::{VehicleId, World, WorldCheckpointCodec};
use sim_snapshot::{Decoder, Encoder, OwnerCodec};
use sim_vehicle::WheelIndex;
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

fn store(world: &World, buffer: &mut Vec<u8>) -> Result<()> {
    buffer.clear();
    Ok(WorldCheckpointCodec::write(
        world,
        &mut Encoder::new(buffer),
    )?)
}

fn load(bytes: &[u8]) -> Result<World> {
    let mut decoder = Decoder::new(bytes);
    let world = WorldCheckpointCodec::read(&mut decoder)?;
    decoder.finish()?;
    Ok(world)
}

fn observation(world: &World) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut add = |word: u64| {
        for byte in word.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    let entry = &world.vehicles()[0];
    let car = &entry.vehicle;
    let state = car.state();
    let rejoin = world
        .driver(VehicleId(0))
        .expect("fixture driver")
        .rejoin_status();
    add(world.sim_tick());
    add(u64::from(car.snapshot_applied_chassis_constraint()));
    add(u64::from(rejoin.0));
    add(u64::from(rejoin.1));
    let mut add_float = |x: f64| add(x.to_bits());
    let pos = state.position;
    let rot = state.orientation;
    for x in [
        pos.x,
        pos.y,
        pos.z,
        rot.x,
        rot.y,
        rot.z,
        rot.w,
        entry.coord.s,
        entry.coord.t,
        state.forward_speed(),
        state.engine_rpm,
        f64::from(state.gear),
        state.last_input.steer,
        state.last_input.throttle,
        state.last_input.brake,
    ] {
        add_float(x);
    }
    for index in WheelIndex::ALL {
        let (pos, rot) = car.wheel_world_transform(index);
        for x in [pos.x, pos.y, pos.z, rot.x, rot.y, rot.z, rot.w] {
            add_float(x);
        }
    }
    hash
}

fn compare(
    a: &World,
    b: &World,
    aa: &[u8],
    bb: &mut Vec<u8>,
    out: &Path,
    log: &mut impl Write,
) -> Result<()> {
    store(b, bb)?;
    let tick = a.sim_tick();
    assert_eq!(b.sim_tick(), tick);
    let (oa, ob) = (observation(a), observation(b));
    let ia = sha256(aa);
    let ib = if aa == bb { ia } else { sha256(bb) };
    writeln!(log, "{tick},{oa:016x},{ob:016x},{},{}", hex(&ia), hex(&ib))?;
    if oa != ob || ia != ib {
        log.flush()?;
        let label = format!("formula-wall-first-difference-{tick}");
        std::fs::write(out.join(format!("{label}-A.state")), aa)?;
        std::fs::write(out.join(format!("{label}-B.state")), &*bb)?;
        let diff = super::history::first_world_difference(aa, bb);
        return Err(format!("first Formula wall divergence at tick {tick}: {diff}; external A={oa:016x}, B={ob:016x}").into());
    }
    Ok(())
}

/// Separate venue-enabled, one-car World witness, sequenced by the Stage 2
/// gate so a failure cannot launch later case runs.
#[allow(dead_code)]
pub(super) fn prove_once(out: &Path, control: &super::GateControl) -> Result<()> {
    let mut report = BufWriter::new(File::create(out.join("report.txt"))?);
    writeln!(
        report,
        "world fixture, AX-26, Aoyama venue, seed=909, s=3296.632, t=9.928, v=0.01, heading=2.255"
    )?;
    let mut trace = BufWriter::new(File::create(out.join("continuation.csv"))?);
    writeln!(
        trace,
        "tick,world_fnv_A,world_fnv_B,world_sha256_A,world_sha256_B"
    )?;
    let mut a = formula_fixture::build(0.0, 0.0, true);
    assert_eq!(a.vehicles()[0].vehicle.params().name, "AX-26");
    const LIMIT: u64 = 110 * super::HZ;
    let mut before = Vec::new();
    let mut current = Vec::new();
    let mut b_body = Vec::new();
    // Retain the exact tick before the first actual wall application.
    // An outward pose alone or a rejoin flag without a wall is not evidence.
    let mut b = None;
    let mut start = 0;
    let mut contact = None;
    let mut rejoin = None;
    let mut recovered = None;
    store(&a, &mut current)?;
    for _ in 0..LIMIT {
        control.check()?;
        let before_observation = observation(&a);
        std::mem::swap(&mut before, &mut current);
        a.step_sim_tick();
        let tick = a.sim_tick();
        store(&a, &mut current)?;
        if contact.is_none()
            && a.vehicles()[0]
                .vehicle
                .snapshot_applied_chassis_constraint()
        {
            contact = Some(tick);
            start = tick.checked_sub(1).ok_or("wall before tick zero")?;
            let mut restored = load(&before)?;
            assert_eq!(restored.sim_tick(), start);
            store(&restored, &mut b_body)?;
            compare_endpoint("formula-wall-T", start, &before, &b_body, out)?;
            let restored_observation = observation(&restored);
            assert_eq!(
                restored_observation, before_observation,
                "Formula wall T observation"
            );
            let digest = hex(&sha256(&before));
            writeln!(
                trace,
                "{start},{before_observation:016x},{restored_observation:016x},{digest},{digest}"
            )?;
            restored.step_sim_tick();
            b = Some(restored);
        } else if let Some(restored) = &mut b {
            restored.step_sim_tick();
        }
        if let Some(restored) = &b {
            compare(&a, restored, &current, &mut b_body, out, &mut trace)?;
            if a.driver(VehicleId(0))
                .expect("fixture driver")
                .rejoin_status()
                .0
            {
                rejoin.get_or_insert(tick);
            }
            if rejoin.is_some() && formula_fixture::recovered(&a) {
                recovered.get_or_insert(tick);
            }
            if let (Some(contact), Some(rejoin), Some(recovery)) = (contact, rejoin, recovered) {
                if tick >= start + WINDOW {
                    compare_endpoint("formula-wall-end", tick, &current, &b_body, out)?;
                    writeln!(report, "pass start={start} applied_wall={contact} rejoin={rejoin} recovered={recovery} end={tick}")?;
                    report.flush()?;
                    trace.flush()?;
                    return Ok(());
                }
            }
        }
    }
    let error = format!("incomplete Formula wall proof: wall={contact:?}, rejoin={rejoin:?}, recovered={recovered:?}, limit={LIMIT}");
    writeln!(report, "FAIL {error}")?;
    report.flush()?;
    trace.flush()?;
    Err(error.into())
}

/// Re-qualify the prior completed World proof without replaying its long
/// continuation. The construction wrapper changes only proof representation;
/// the actual raw initial World and the retained full proof must be identical.
const REUSE_SOURCE_MANIFEST: &str =
    include_str!("../../../../docs/snapshot/2026-12-28/formula-wall-reuse-manifest.txt");
const OLD_EXE_SHA: &str = "b2a3e44fe79d32e9ea990090267e441bbc3ab66363947e5eb82af692a6420e1b";

fn verify_reuse_source_manifest() -> Result<usize> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut count = 0;
    for line in REUSE_SOURCE_MANIFEST.lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let (hash, relative) = line
            .split_once(' ')
            .ok_or("invalid wall reuse source manifest")?;
        let path = Path::new(relative);
        if path.is_absolute()
            || path
                .components()
                .any(|part| matches!(part, std::path::Component::ParentDir))
        {
            return Err("invalid wall reuse source path".into());
        }
        let bytes = std::fs::read(root.join(path))?;
        if hex(&sha256(&bytes)) != hash {
            return Err(format!("wall reuse not qualified for changed source {relative}").into());
        }
        count += 1;
    }
    if count < 100 {
        return Err("wall reuse manifest unexpectedly incomplete".into());
    }
    Ok(count)
}

pub(super) fn reuse_retained(out: &Path) -> Result<()> {
    let prior = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../target/snapshot-20261228/runs/focused-20261228-155524/formula-wall-world-fixture",
    );
    let source_count = verify_reuse_source_manifest()?;
    let prior_gate = std::fs::read_to_string(prior.join("../gate.txt"))?;
    if !prior_gate
        .lines()
        .any(|line| line == format!("exe_sha256={OLD_EXE_SHA}"))
    {
        return Err("prior wall proof executable receipt does not match the approved proof".into());
    }
    let report = std::fs::read_to_string(prior.join("report.txt"))?;
    if !report.contains("pass start=0 applied_wall=1 rejoin=1 recovered=1816 end=1816") {
        return Err("retained Formula wall witness is not a completed proof".into());
    }
    let start = std::fs::read(prior.join("formula-wall-T-A.state"))?;
    let start_b = std::fs::read(prior.join("formula-wall-T-B.state"))?;
    let end = std::fs::read(prior.join("formula-wall-end-A.state"))?;
    let end_b = std::fs::read(prior.join("formula-wall-end-B.state"))?;
    if start != start_b || end != end_b {
        return Err("retained wall endpoint pair differs".into());
    }
    let world = formula_fixture::build(0.0, 0.0, true);
    let mut actual = Vec::new();
    store(&world, &mut actual)?;
    if actual != start {
        return Err(
            "current Formula World initial canonical body differs from retained proof".into(),
        );
    }
    let start_sha = hex(&sha256(&start));
    let end_sha = hex(&sha256(&end));
    let trace = std::fs::read_to_string(prior.join("continuation.csv"))?;
    let mut n = 0;
    for (expected_tick, line) in trace.lines().skip(1).enumerate() {
        let values: Vec<_> = line.split(',').collect();
        if values.len() != 5
            || values[0].parse::<usize>()? != expected_tick
            || values[1] != values[2]
            || values[3] != values[4]
            || (expected_tick == 0 && values[3] != start_sha)
            || (expected_tick == 1816 && values[3] != end_sha)
        {
            return Err("retained Formula wall trace is incomplete or differs".into());
        }
        n += 1;
    }
    if n != 1817 {
        return Err("retained Formula wall trace has incorrect tick count".into());
    }
    let mut receipt = File::create(out.join("retained-proof-receipt.txt"))?;
    writeln!(receipt, "prior_proof_exe_sha256={OLD_EXE_SHA}\nreviewed_current_source_count={source_count}\nreviewed_current_source_manifest_sha256={}\nqualification=one specific prior proof, audited no-physics-change wrapper diff and identical T=0 raw; not a general old-source byte equality claim", hex(&sha256(REUSE_SOURCE_MANIFEST.as_bytes())))?;
    writeln!(receipt, "prior={}\nrows={n}\ninitial_full_body_verified=true\nstart_sha256={start_sha}\nend_sha256={end_sha}\nreused=true; no new long wall simulation\n{}", prior.display(), report)?;
    Ok(())
}

#[test]
fn retained_formula_wall_witness_requalifies_current_full_wire() -> Result<()> {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/snapshot-20261228/retained-wall-smoke-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&out)?;
    reuse_retained(&out)
}
