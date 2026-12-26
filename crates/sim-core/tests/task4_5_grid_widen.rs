//! TASK-4-5（K-1-G）受け入れテスト — グリッド分散幅の拡大。
//!
//! `sim-race::build_grid` の横方向振幅制約を、Phase 3 の恒久制約
//! `d_lat <= 2.117 m`（TASK-3-1f 裁定 #6・案 A）から拡大する
//! （`crates/sim-race/**` は無変更——`GridSpec::d_lat` は既存のまま
//! 「基準線からの横方向振幅」という意味で、呼び出し側が渡す値を変えるだけ）。
//!
//! **拡大幅は TASK-4-2 ゲート裁定の `|e0| <= 5.5 m` そのものではない**
//! （`E0_MAX_M` の doc 参照）——それはオフセット経路の動的安全性の上限で
//! あり、実際に効くのは実 S/F ストレートの静的な白線幅制約（`≈2.767 m`
//! が対称 `d_lat` の限界）。安全マージンを引いた `2.6 m` を採用する。
//!
//! 受け入れ（TASK-3-4 B 群と同じ形式）: 24 台静止発進・1 周・コリドー逸脱
//! 0.000 m・spun 0 件。PASS で Phase 3 の `d_lat` 恒久制約を廃止する。

use sim_core::{DriverModel, RacingLine, Track, World};
use sim_math::DetMath;
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

/// TASK-4-2 ゲート裁定 是正 1・TASK-4-4 P2 は `e0 ∈ [-5.5, +0.7]` で
/// オフセット経路の**動的な**安全性（スピン 0・逸脱 0）を示したが、これは
/// 単一の spawn 点（`world_ai.rs::GRID_S=40`）での非対称な掃引であり、
/// `build_grid` が使う対称な `d_lat`（左右列とも同じ振幅）の上限を直接は
/// 与えない。**実際に効く制約は静的な白線幅**——実 S/F ストレート
/// （`start_finish_s` 付近）の 24 スロット全域を走査した結果、対称
/// `d_lat` が全スロットの `white_bounds`（車半幅込み）に収まる上限は
/// `≈2.767 m`（`t_core_task4_5_debug_geometry_scan` 実測・スロット 10 の
/// 右列が最も厳しい）。ここから `LATERAL_SAFETY_M`（`sim-race::grid` 既存
/// 定数・0.15m）と同オーダーの安全マージンを引いた `2.6 m` を採用する
/// （動的安全性は P2 の `|e0|<=5.5` の範囲内に十分収まる）。
const E0_MAX_M: f64 = 2.6;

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
        d_lat: E0_MAX_M,
        start_finish_s: track.start_finish_s(),
    };
    build_grid(
        track,
        spec,
        |s| trajectory.t_at(s),
        |s| corridor.white_bounds(s),
    )
    .expect("24-car grid fits the real S/F straight under d_lat<=2.6m")
}

fn spawn_grid(
    world: &mut World,
    coords: &[sim_track::TrackCoord],
    race_seed: u64,
    model: DriverModel,
) {
    let race = Rng::from_seed(race_seed);
    let sf = world.track().start_finish_s();
    for (i, coord) in coords.iter().enumerate() {
        let id = sim_core::VehicleId(i);
        assert!(
            world.track().signed_delta_s(sf, coord.s) < 0.0,
            "N4: slot {i} at s={} is not strictly behind start_finish_s={sf}",
            coord.s
        );
        let rng = sim_core::rng::driver_rng(&race, id);
        let got = world
            .spawn_with_driver(params(), coord.s, coord.t, model, rng)
            .unwrap();
        assert_eq!(
            got, id,
            "spawn_with_driver must assign VehicleId in call order"
        );
    }
}

/// `E0_MAX_M` の doc で引用した幾何走査（着手前チェック・転記用）。実 24 スロット
/// （`start_finish_s` 基準）ごとの `t_ref`/`white_bounds` と、対称 `d_lat` が
/// 白線内に収まる片側ごとの上限を出力する。
#[test]
#[ignore = "diagnostic: TASK-4-5 grid geometry scan"]
fn t_core_task4_5_debug_geometry_scan() {
    let world = world_with_line();
    let track = world.track();
    let line = world.racing_line().unwrap();
    let corridor = line.corridor();
    let trajectory = line.trajectory();
    let p = params();
    let car_half_width = 0.5 * p.dimensions.width;
    let row_spacing = 2.0 * p.dimensions.length;
    let head_gap = 1.0 * p.dimensions.length;
    let sf = track.start_finish_s();

    for slot in 0..N_CARS {
        let col_index = (slot / 2) as f64;
        let is_right = slot % 2 == 1;
        let stagger = if is_right { 0.5 * row_spacing } else { 0.0 };
        let s = track.wrap_s(sf - head_gap - col_index * row_spacing - stagger);
        let t_ref = trajectory.t_at(s);
        let (right, left) = corridor.white_bounds(s);
        let max_left_e0 = left - car_half_width - t_ref;
        let max_right_e0 = t_ref - (right + car_half_width);
        println!(
            "slot={slot:2} s={s:8.2} t_ref={t_ref:+7.3} white=[{right:+7.3},{left:+7.3}] \
             max_left_e0={max_left_e0:+.3} max_right_e0={max_right_e0:+.3}"
        );
    }
}

/// A 群相当 — 24 台の全枠が `white_bounds` の内側（車半幅込み）に収まる
/// （`Grid::build` の `InsufficientWidth` 不発生の実アセットでの証明）。
#[test]
fn t_core_task4_5_a1_all_slots_fit_white_bounds_at_e0_max() {
    let world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    assert_eq!(coords.len(), N_CARS);
}

/// B 群相当（本タスクの本体ゲート）— 24 台を `d_lat = 2.6 m` の静止グリッドから
/// 発進させ、1 周走らせて、全車のコリドー逸脱が 0.000 m・スピン 0 件であることを
/// 検証する（`t_core_grid_b1_full_grid_start_one_lap_zero_corridor_deviation` と
/// 同じ形式・`clean_reference_driver` 相当のモデル・スピン判定を追加）。
#[test]
fn t_core_task4_5_b1_full_width_grid_start_one_lap_zero_deviation_zero_spin() {
    const CONTAIN_TOL_M: f64 = 0.0;
    const SPIN_BETA_RAD: f64 = 0.5;
    const MAX_TICKS: u64 = 20_000;

    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let model = DriverModel {
        pace: 0.6,
        braking_skill: 0.6,
        cornering_skill: 0.6,
        racecraft: 0.5,
        aggression: 0.5,
        consistency: 1.0,
        overtaking_skill: 0.5,
        defending_skill: 0.5,
        wet_skill: 0.5,
        tyre_management: 0.5,
        risk_tolerance: 0.5,
        reaction_time: 0.20,
        spatial_awareness: 1.0,
        error_rate: 0.0,
    };
    spawn_grid(&mut world, &coords, 1, model);

    let track_length = world.track().length();
    let mut prev_s: Vec<f64> = world.vehicles().iter().map(|e| e.coord.s).collect();
    let mut traveled = vec![0.0_f64; N_CARS];
    let mut done = [false; N_CARS];
    let mut worst_outside = 0.0_f64;
    let mut worst_beta = 0.0_f64;

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let line = world.racing_line().unwrap();
        let corridor = line.corridor();
        for (i, e) in world.vehicles().iter().enumerate() {
            let track = world.track();
            traveled[i] += track.signed_delta_s(prev_s[i], e.coord.s);
            prev_s[i] = e.coord.s;
            if traveled[i] >= track_length {
                done[i] = true;
            }

            let (t_right, t_left) = corridor.limit_bounds(e.coord.s);
            let outside = (t_right - e.coord.t).max(e.coord.t - t_left).max(0.0);
            worst_outside = worst_outside.max(outside);
            assert!(
                outside <= CONTAIN_TOL_M,
                "car {i} corridor breach at tick={tick} s={:.1}: t={:+.3} not in \
                 [{:+.3}, {:+.3}] (outside by {:.3} m)",
                e.coord.s,
                e.coord.t,
                t_right,
                t_left,
                outside,
            );

            let st = e.vehicle.state();
            let speed = st.forward_speed();
            let beta = if speed.abs() < 0.5 {
                0.0
            } else {
                let v_fwd = st.velocity.dot(st.forward());
                let v_right = st.velocity.dot(st.right());
                v_right.datan2(v_fwd.max(1e-3))
            };
            worst_beta = worst_beta.max(beta.abs());
            assert!(
                beta.abs() <= SPIN_BETA_RAD,
                "car {i} spun at tick={tick} s={:.1}: |beta|={:.4} > {SPIN_BETA_RAD}",
                e.coord.s,
                beta.abs(),
            );
        }
        if done.iter().all(|&d| d) {
            eprintln!(
                "T-CORE-TASK4-5-B1: all {N_CARS} cars completed one lap by tick {tick}. \
                 worst corridor outside = {worst_outside:.4} m, worst |beta| = {worst_beta:.4}"
            );
            return;
        }
    }
    panic!(
        "not all {N_CARS} cars completed one lap within {MAX_TICKS} sim ticks \
         (traveled: {traveled:?})"
    );
}
