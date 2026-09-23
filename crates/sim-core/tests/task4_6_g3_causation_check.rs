//! TASK-4-6 G3 — ウェイクが車 6 の恒久停止の原因かどうかを切り分ける（診断のみ）。
//!
//! `grid_spawn.rs::t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report`
//! と同一の構成（seed 7・`varied_models(0xB2,24)`・`d_lat<=2.117m`）を、
//! `World::set_aero_wake_enabled(false)` だけ変えて再実行し、B2-1（600 tick 以上
//! の恒久停止）の発生有無を比較する。`crates/**/src/**` は無変更・
//! `docs/phase-4-aero-wake.md` §1 の定数・`sim-driver` は一切触らない
//! （`TODO.md`「TASK-4-6 G3 不成立の報告」の切り分け診断）。

use std::path::PathBuf;

use sim_core::{DriverModel, RacingLine, Track, VehicleId, World};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::load_track;
use sim_vehicle::VehicleParams;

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

fn varied_models(seed: u64, n: usize) -> Vec<DriverModel> {
    let mut rng = Rng::from_seed(seed).derive("varied_models");
    (0..n)
        .map(|_| DriverModel {
            pace: rng.range_f64(0.4, 0.9),
            braking_skill: rng.range_f64(0.4, 0.9),
            cornering_skill: rng.range_f64(0.4, 0.9),
            racecraft: rng.range_f64(0.1, 0.9),
            aggression: rng.range_f64(0.1, 0.9),
            consistency: rng.range_f64(0.5, 1.0),
            overtaking_skill: rng.range_f64(0.3, 0.8),
            defending_skill: rng.range_f64(0.3, 0.8),
            wet_skill: rng.range_f64(0.3, 0.8),
            tyre_management: rng.range_f64(0.3, 0.8),
            risk_tolerance: rng.range_f64(0.1, 0.9),
            reaction_time: rng.range_f64(0.15, 0.35),
            spatial_awareness: rng.range_f64(0.6, 1.0),
            error_rate: rng.range_f64(0.0, 0.2),
        })
        .collect()
}

fn spawn_grid_varied(
    world: &mut World,
    coords: &[sim_track::TrackCoord],
    race_seed: u64,
    models: &[DriverModel],
) {
    let race = Rng::from_seed(race_seed);
    let sf = world.track().start_finish_s();
    for (i, coord) in coords.iter().enumerate() {
        let id = VehicleId(i);
        assert!(
            world.track().signed_delta_s(sf, coord.s) < 0.0,
            "N4: slot {i} at s={} is not strictly behind start_finish_s={sf}",
            coord.s
        );
        let rng = sim_core::rng::driver_rng(&race, id);
        let got = world
            .spawn_with_driver(params(), coord.s, coord.t, models[i], rng)
            .unwrap();
        assert_eq!(got, id);
    }
}

/// `wake_enabled` を切り替えて 10 周走らせ、`(車ごとの最大 stall_ticks,
/// 600 tick 以上恒久停止した車の一覧)` を返す（`grid_spawn.rs` の
/// `STALL_TICKS_GATE`/`SETTLE_TICKS` と同一の定義）。
fn run_and_check_stalls(wake_enabled: bool) -> (Vec<u32>, Vec<usize>) {
    const LAPS: f64 = 10.0;
    const MAX_TICKS: u64 = 90_000;
    const SETTLE_TICKS: u64 = 1_200;
    const STALL_TICKS_GATE: u32 = 600;

    let mut world = world_with_line();
    world.set_aero_wake_enabled(wake_enabled);
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    let track_length = world.track().length();
    let mut prev_s: Vec<f64> = world.vehicles().iter().map(|e| e.coord.s).collect();
    let mut traveled = [0.0_f64; N_CARS];
    let mut done = [false; N_CARS];
    let mut stall_ticks = [0u32; N_CARS];
    let mut max_stall_ticks = [0u32; N_CARS];

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        if done.iter().all(|&d| d) {
            break;
        }
        let vehicles = world.vehicles();
        for (i, e) in vehicles.iter().enumerate() {
            traveled[i] += world.track().signed_delta_s(prev_s[i], e.coord.s);
            prev_s[i] = e.coord.s;
            if traveled[i] >= track_length * LAPS {
                done[i] = true;
            }
            if tick < SETTLE_TICKS {
                continue;
            }
            let speed = e.vehicle.state().forward_speed();
            if speed.abs() < 0.5 {
                stall_ticks[i] += 1;
            } else {
                stall_ticks[i] = 0;
            }
            if stall_ticks[i] > max_stall_ticks[i] {
                max_stall_ticks[i] = stall_ticks[i];
            }
        }
    }

    let stalled: Vec<usize> = (0..N_CARS)
        .filter(|&i| max_stall_ticks[i] >= STALL_TICKS_GATE)
        .collect();
    (max_stall_ticks.to_vec(), stalled)
}

#[test]
#[ignore = "TASK-4-6 G3 切り分け診断: ウェイク無効での再実行（約 5 分）。\
            `TODO.md`「TASK-4-6 G3 不成立の報告」参照。"]
fn t_core_task4_6_g3_wake_disabled_causation_check() {
    let (max_stall_off, stalled_off) = run_and_check_stalls(false);
    println!(
        "wake OFF: stalled_ids={stalled_off:?} car6_max_stall_ticks={}",
        max_stall_off[6]
    );
    assert!(
        stalled_off.is_empty(),
        "wake OFF still stalls {stalled_off:?} — B2-1 failure is NOT solely caused by wake \
         (max_stall_ticks[6]={})",
        max_stall_off[6]
    );
}
