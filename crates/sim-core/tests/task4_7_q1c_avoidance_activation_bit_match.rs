//! TASK-4-7b Q1(c) — シナリオ (b)（24 台・`task4_4_inactivity.rs` と同一構成）を
//! traffic avoidance 有効/無効で並走させ、`Driver::gap()` 列と `ControlInput` 列が、
//! 有効側で最初に `Avoiding` へ入る tick の直前まで一致することを確認する。
//! `crates/**/src/**` は無変更（測定・検証専用）。

use sim_core::{DriverMode, DriverModel, RacingLine, Track, VehicleId, World};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const D_LAT_M: f64 = 2.117;
const N_CARS: usize = 24;

fn track() -> Track {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("tracks")
        .join("aoyama_ring.track.json");
    load_track(path).expect("bundled circuit loads and validates")
}

fn params() -> VehicleParams {
    VehicleParams::from_json_str(SPEC_JSON).expect("gt_proto_a.spec.json loads and validates")
}

fn world_with_line() -> World {
    let track = track();
    let mut world = World::new(track);
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    world.attach_racing_line(line);
    world
}

fn build_real_grid(world: &World, n: usize) -> Vec<sim_track::TrackCoord> {
    let track = world.track();
    let line = world.racing_line().expect("racing line attached");
    let corridor = line.corridor();
    let trajectory = line.trajectory();
    let p = params();
    let spec = GridSpec {
        n,
        car_length: p.dimensions.length,
        car_width: p.dimensions.width,
        d_lat: D_LAT_M,
        start_finish_s: track.start_finish_s(),
    };
    build_grid(
        track,
        spec,
        |s| trajectory.t_at(s),
        |s| corridor.white_bounds(s),
    )
    .expect("24-car grid fits the real S/F straight under d_lat=2.117m")
}

/// `task4_4_inactivity.rs::scenario_b_hash` と同一構成（seed 7・全車 `balanced()`）。
/// `avoidance` だけを切り替える。
fn scenario_b_world(avoidance: bool) -> World {
    let mut world = world_with_line();
    world.set_aero_wake_enabled(false);
    world.set_traffic_avoidance_enabled(avoidance);
    let coords = build_real_grid(&world, N_CARS);
    let race = Rng::from_seed(7);
    for (i, coord) in coords.iter().enumerate() {
        let id = VehicleId(i);
        let rng = sim_core::rng::driver_rng(&race, id);
        let got = world
            .spawn_with_driver(params(), coord.s, coord.t, DriverModel::balanced(), rng)
            .unwrap();
        assert_eq!(got, id);
    }
    world
}

/// TASK-4-7b Q1(c). release で 60 s 以内に収まらなければ `#[ignore]` にする契約——
/// 24 台・12,000 tick（1 周ぶん・`scenario_b_hash` と同じ）で実測したところ数秒で
/// 終わるため `#[ignore]` なしで登録する。
#[test]
fn t_core_task4_7_q1c_avoidance_activation_bit_match() {
    const TICKS: u64 = 12_000;

    let mut world_off = scenario_b_world(false);
    let mut world_on = scenario_b_world(true);

    let mut first_avoiding_tick: Option<u64> = None;
    let mut first_divergence_tick: Option<u64> = None;

    for tick in 0..TICKS {
        world_off.step_sim_tick();
        world_on.step_sim_tick();

        // 有効側で最初に Avoiding へ入った tick を記録する。
        if first_avoiding_tick.is_none() {
            for i in 0..N_CARS {
                let d = world_on.driver(VehicleId(i)).unwrap();
                if d.intent().mode == DriverMode::Avoiding {
                    first_avoiding_tick = Some(tick);
                    let traffic = d.traffic();
                    let entry = &world_on.vehicles()[i];
                    eprintln!(
                        "TASK-4-7b Q1(c) diag: first Avoiding at tick={tick} car={i} s={:.2} t={:.2} avoid={:?} traffic=[{}]",
                        entry.coord.s,
                        entry.coord.t,
                        d.intent().avoidance,
                        traffic
                            .cars
                            .iter()
                            .flatten()
                            .map(|c| format!(
                                "id={} ds={:.2} t={:.2} sdot={:.2} tdot={:.2}",
                                c.id, c.ds, c.t, c.s_dot, c.t_dot
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    break;
                }
            }
        }

        // gap() と ControlInput の列を比較する。
        if first_divergence_tick.is_none() {
            let mut diverged = false;
            for i in 0..N_CARS {
                let d_off = world_off.driver(VehicleId(i)).unwrap();
                let d_on = world_on.driver(VehicleId(i)).unwrap();

                let gap_off = d_off.gap();
                let gap_on = d_on.gap();
                let gap_match = match (gap_off, gap_on) {
                    (None, None) => true,
                    (Some(a), Some(b)) => {
                        a.gap_s.to_bits() == b.gap_s.to_bits()
                            && a.relative_speed.to_bits() == b.relative_speed.to_bits()
                    }
                    _ => false,
                };
                if !gap_match {
                    diverged = true;
                    break;
                }

                let in_off = d_off.last_input();
                let in_on = d_on.last_input();
                let input_match = in_off.steer.to_bits() == in_on.steer.to_bits()
                    && in_off.throttle.to_bits() == in_on.throttle.to_bits()
                    && in_off.brake.to_bits() == in_on.brake.to_bits()
                    && in_off.clutch.to_bits() == in_on.clutch.to_bits()
                    && in_off.gear == in_on.gear
                    && in_off.drs == in_on.drs;
                if !input_match {
                    diverged = true;
                    break;
                }
            }
            if diverged {
                first_divergence_tick = Some(tick);
            }
        }

        if first_avoiding_tick.is_some() && first_divergence_tick.is_some() {
            break;
        }
    }

    match (first_avoiding_tick, first_divergence_tick) {
        (Some(a), Some(d)) => {
            eprintln!("TASK-4-7b Q1(c): first Avoiding tick = {a}, first divergence tick = {d}");
            assert!(
                d >= a,
                "TASK-4-7b Q1(c): gap()/ControlInput diverged at tick {d}, before the first \
                 Avoiding activation at tick {a} — the inactive path is not bit-identical up to \
                 activation"
            );
        }
        (None, Some(d)) => {
            panic!(
                "TASK-4-7b Q1(c): gap()/ControlInput diverged at tick {d} but no car ever \
                 entered Avoiding — divergence with no hazard cause is a bug"
            );
        }
        (Some(a), None) => {
            eprintln!(
                "TASK-4-7b Q1(c): first Avoiding tick = {a}, no divergence observed within \
                 {TICKS} ticks (avoidance activated but never changed gap()/ControlInput \
                 relative to the disabled run within the window — reported, not a failure)"
            );
        }
        (None, None) => {
            eprintln!(
                "TASK-4-7b Q1(c): no car ever entered Avoiding within {TICKS} ticks (B2-style \
                 balanced-model scenario (b) never hits a hazard) — reported."
            );
        }
    }
}
