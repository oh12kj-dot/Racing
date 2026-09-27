//! TASK-4-7b Q7 — traffic avoidance の before/after 性能比較。
//!
//! `traffic_avoidance_enabled` の既定値（回避既定有効化の裁定・2026-09-27で `true`）に
//! 依存させず、`perf_budget.rs::t_perf_tick_budget_24_cars` は `avoidance=true`
//! （重い側・製品既定のゲート）と `avoidance=false`（回帰比較用の参考値）の両方を明示して測る。
//! 本ファイルは新規テストとして、**同一構成**（B2・24 台・`varied_models`）を
//! traffic avoidance 有効/無効の両方で測り、before/after を一つのレポートにまとめる。
//! `crates/**/src/**` は無変更（測定専用）。

use sim_core::{DriverModel, RacingLine, Track, VehicleId, World};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;
use std::time::Instant;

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
    for (i, coord) in coords.iter().enumerate() {
        let id = VehicleId(i);
        let rng = sim_core::rng::driver_rng(&race, id);
        let got = world
            .spawn_with_driver(params(), coord.s, coord.t, models[i], rng)
            .unwrap();
        assert_eq!(got, id);
    }
}

fn build_race_world(seed_models: u64, seed_race: u64, avoidance: bool) -> World {
    let mut world = world_with_line();
    world.set_traffic_avoidance_enabled(avoidance);
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(seed_models, N_CARS);
    spawn_grid_varied(&mut world, &coords, seed_race, &models);
    world
}

fn stats(samples: &mut [f64]) -> (f64, f64, f64, f64) {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = samples.len();
    let min = samples[0];
    let max = samples[n - 1];
    let median = samples[n / 2];
    let p95 = samples[(((n - 1) as f64) * 0.95) as usize];
    (min, median, p95, max)
}

fn measure(avoidance: bool) -> (f64, f64, f64, f64) {
    const WARMUP: usize = 300;
    const SAMPLES: usize = 500;
    let mut world = build_race_world(0xB2, 7, avoidance);
    for _ in 0..WARMUP {
        world.step_sim_tick();
    }
    let mut ms = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let t0 = Instant::now();
        world.step_sim_tick();
        ms.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    stats(&mut ms)
}

/// TASK-4-7b Q7 — traffic avoidance 有効(after)/無効(before) の 1 Simulation Tick
/// コストを同一構成（B2・24 台）で比較する。`perf_budget.rs::t_perf_tick_budget_24_cars`
/// と同じ予算（4.0 ms 中央値）を after 側にも要求する。
#[test]
#[ignore = "perf 実測ゲート。release ビルドで明示実行すること（TASK-4-7b Q7）"]
fn t_perf_tick_budget_before_after_traffic_avoidance() {
    let (b_min, b_med, b_p95, b_max) = measure(false);
    let (a_min, a_med, a_p95, a_max) = measure(true);

    eprintln!(
        "TASK-4-7b Q7 before(avoidance=false) min={b_min:.4} median={b_med:.4} p95={b_p95:.4} max={b_max:.4} ms"
    );
    eprintln!(
        "TASK-4-7b Q7 after (avoidance=true)  min={a_min:.4} median={a_med:.4} p95={a_p95:.4} max={a_max:.4} ms"
    );
    eprintln!("TASK-4-7b Q7 delta (median) = {:.4} ms", a_med - b_med);

    assert!(
        a_med <= 4.0,
        "TASK-4-7b Q7: after 側の中央値 {a_med:.4} ms が 4.0 ms 予算を超過"
    );
    assert!(
        a_p95 <= 4.0,
        "TASK-4-7b Q7: after 側の p95 {a_p95:.4} ms が 4.0 ms 予算を超過"
    );
}
