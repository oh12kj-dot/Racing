//! TASK-3-5 受け入れテスト — `sim-race::RaceControl` を実 `World`（Aoyama Ring・
//! 実 `RacingLine`・TASK-3-4 の `build_grid`）へ配線し、グリッド静止 → シグナル →
//! `Green` のスタート手順を検証する。
//!
//! `sim-race` は `ControlInput` を知らない（TASK-3-3 契約）ので、
//! `RaceControl::is_held` の意味論を `sim_core::STATIONARY_HOLD` へ翻訳する配線は
//! ここに置く（`TODO.md`「### TASK-3-5 Architect 裁定」§4・TASK-3-4 の
//! `build_grid` と同じ形）。

use sim_core::{ControlInput, DriverModel, RacingLine, Track, VehicleId, World, STATIONARY_HOLD};
use sim_math::Rng;
use sim_race::{build_grid, CarSnapshot, GridSpec, RaceConfig, RaceControl, RaceState};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const D_LAT_M: f64 = 2.117;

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
    .expect("grid fits the real S/F straight under d_lat=2.117m")
}

/// `t_core_grid_b1` の基準ドライバー（低ノイズ・決定的）に `reaction_time` だけ差し替える。
fn model_with_reaction_time(reaction_time: f64) -> DriverModel {
    DriverModel {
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
        reaction_time,
        spatial_awareness: 1.0,
        error_rate: 0.0,
    }
}

/// `coords[i]` に車 `i` を `models[i]` で spawn する（`VehicleId` 昇順）。
fn spawn_grid_with_models(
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

fn race_config() -> RaceConfig {
    RaceConfig {
        sim_dt: sim_core::SIM_DT,
        countdown_ticks: 120,
        total_laps: 1,
        retire_stall_ticks: 3600,
        retire_stall_ds: 0.5,
    }
}

/// `world` から `RaceControl` を作り Gridded/Countdown まで進める（Green はまだ）。
fn race_control_gridded(world: &World, cfg: RaceConfig) -> RaceControl {
    let reaction_times: Vec<f64> = (0..world.vehicles().len())
        .map(|i| world.driver(VehicleId(i)).unwrap().model().reaction_time)
        .collect();
    let mut rc = RaceControl::new(&reaction_times, cfg);
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    rc
}

/// `RaceControl::is_held` を `sim_core::STATIONARY_HOLD` へ翻訳して 1 sim tick 進める。
fn step_race(world: &mut World, rc: &mut RaceControl) {
    let snapshots: Vec<CarSnapshot> = world
        .vehicles()
        .iter()
        .map(|e| CarSnapshot {
            laps: e.laps_completed,
            s: e.coord.s,
        })
        .collect();
    rc.update(world.sim_tick(), &snapshots);

    let overrides: Vec<Option<ControlInput>> = (0..world.vehicles().len())
        .map(|i| rc.is_held(i).then_some(STATIONARY_HOLD))
        .collect();
    world.step_sim_tick_with_overrides(&overrides);
}

/// 静止保持回帰 — Architect 裁定の実測（表の行 A: `brake=1, clutch=1, gear=1`）を
/// 恒久テスト化する。600 sim tick（10 s）保持して変位が 5 mm 未満であること。
#[test]
fn t_core_race_start_stationary_hold_regression_under_5mm_in_10s() {
    let mut world = world_with_line();
    let coords = build_real_grid(&world, 1);
    spawn_grid_with_models(&mut world, &coords, 1, &[model_with_reaction_time(0.20)]);

    let start = world.vehicles()[0].vehicle.state().position;
    let overrides = vec![Some(STATIONARY_HOLD)];
    for _ in 0..600 {
        world.step_sim_tick_with_overrides(&overrides);
    }
    let end = world.vehicles()[0].vehicle.state().position;
    let disp = (end - start).length();
    assert!(
        disp < 0.005,
        "STATIONARY_HOLD must keep the car within 5 mm over 10 s, got {disp:.6} m"
    );
    // 静止保持中は速度も厳密にゼロへ収束していること（後退 creep が無いことの直接証拠）。
    let speed = world.vehicles()[0].vehicle.state().velocity.length();
    assert!(
        speed < 0.01,
        "residual speed after hold must be ~0, got {speed:.6} m/s"
    );
}

/// 24 台配線 — 全車保持中は物理的に動かない（グリッドの相互不重複を Green まで保つ）。
#[test]
fn t_core_race_start_all_held_during_formation_gridded_countdown() {
    let mut world = world_with_line();
    let coords = build_real_grid(&world, 24);
    let models: Vec<DriverModel> = (0..24).map(|_| model_with_reaction_time(0.20)).collect();
    spawn_grid_with_models(&mut world, &coords, 7, &models);

    let start: Vec<_> = world
        .vehicles()
        .iter()
        .map(|e| e.vehicle.state().position)
        .collect();

    let mut rc = race_control_gridded(&world, race_config());
    for _ in 0..race_config().countdown_ticks - 1 {
        assert_eq!(rc.state(), RaceState::Countdown);
        step_race(&mut world, &mut rc);
    }

    for (i, e) in world.vehicles().iter().enumerate() {
        let disp = (e.vehicle.state().position - start[i]).length();
        assert!(
            disp < 0.005,
            "car {i} moved {disp:.6} m while held during Countdown"
        );
    }
}

/// 同一 seed → 完全再現（グリッド配線・RaceControl 込みでビット一致）。
#[test]
fn t_core_race_start_same_seed_is_bit_identical() {
    fn run() -> Vec<(f64, f64, f64)> {
        let mut world = world_with_line();
        let coords = build_real_grid(&world, 24);
        let models: Vec<DriverModel> = (0..24)
            .map(|i| model_with_reaction_time(0.10 + 0.02 * i as f64))
            .collect();
        spawn_grid_with_models(&mut world, &coords, 42, &models);
        let mut rc = race_control_gridded(&world, race_config());
        for _ in 0..(race_config().countdown_ticks + 400) {
            step_race(&mut world, &mut rc);
        }
        world
            .vehicles()
            .iter()
            .map(|e| {
                let p = e.vehicle.state().position;
                (p.x, p.y, p.z)
            })
            .collect()
    }
    let a = run();
    let b = run();
    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
        assert_eq!(
            x.0.to_bits(),
            y.0.to_bits(),
            "car {i} pos.x not deterministic"
        );
        assert_eq!(
            x.1.to_bits(),
            y.1.to_bits(),
            "car {i} pos.y not deterministic"
        );
        assert_eq!(
            x.2.to_bits(),
            y.2.to_bits(),
            "car {i} pos.z not deterministic"
        );
    }
}

/// `reaction_time` 差でスタート順位が創発的に入れ替わり、揃えると入れ替わりが消える。
///
/// 2 台をグリッド最前列 2 枠（pole / P2）に spawn する。P2 はグリッド上 pole より
/// わずかに後方（TASK-3-4 の千鳥配置）なので、他の条件が同じなら常に pole が先行する。
/// P2 の `reaction_time` を pole よりはるかに短くすると、P2 が先に解放されて
/// 差を詰め・追い越す（`(laps, s)` の順位が創発的に入れ替わる）ことを実測で確認する。
/// `reaction_time` を揃えた対照区間では入れ替わりが起きないことも同じテストで確認する。
#[test]
fn t_core_race_start_reaction_time_flips_order_and_vanishes_when_equal() {
    fn gap_after(pole_rt: f64, p2_rt: f64, post_green_ticks: u64) -> f64 {
        let mut world = world_with_line();
        // このテストは TASK-3-5 の契約（reaction_time → 発進順位）を検証するもので、
        // traffic avoidance ロジックとは独立である。回避有効時は F-4-7-17（起動直後の
        // 誤検出による過剰な速度キャップ）により P2 が窓内で追い越せなくなるため、
        // ここでは明示的に無効化する（回避既定有効化の裁定・診断・2026-09-28）。
        world.set_traffic_avoidance_enabled(false);
        let coords = build_real_grid(&world, 2);
        let models = [
            model_with_reaction_time(pole_rt),
            model_with_reaction_time(p2_rt),
        ];
        spawn_grid_with_models(&mut world, &coords, 3, &models);
        let mut rc = race_control_gridded(&world, race_config());
        for _ in 0..(race_config().countdown_ticks + post_green_ticks) {
            step_race(&mut world, &mut rc);
        }
        let track = world.track();
        let sf = track.start_finish_s();
        // `signed_delta_s(sf, s)` は S/F 手前で負・線に近づくほど 0 へ増える
        // （まだ跨いでいないので単調な「進捗」として使える）。pole はグリッド上
        // 線に近い（値が大きい＝より 0 に近い）ので、この差は構造的に正から始まる。
        let pole_progress = track.signed_delta_s(sf, world.vehicles()[0].coord.s);
        let p2_progress = track.signed_delta_s(sf, world.vehicles()[1].coord.s);
        // 正: pole が先行。負: P2 が pole を上回った（順位が入れ替わった）。
        pole_progress - p2_progress
    }

    const WINDOW_TICKS: u64 = 420; // 7 s ぶんの post-green 走行

    let equal_gap = gap_after(0.20, 0.20, WINDOW_TICKS);
    assert!(
        equal_gap > 0.0,
        "with equal reaction_time, pole's grid head start must persist (gap={equal_gap:.3})"
    );

    // pole の反応を最大まで遅らせ、P2 を最短にする（範囲は DriverModel::validate の 0.0..=0.60）。
    let flipped_gap = gap_after(0.55, 0.0, WINDOW_TICKS);
    assert!(
        flipped_gap < equal_gap,
        "an unequal reaction_time advantage for P2 must shrink or flip the gap \
         (equal={equal_gap:.3}, flipped={flipped_gap:.3})"
    );
    assert!(
        flipped_gap < 0.0,
        "P2's reaction_time advantage must be large enough to actually overtake pole \
         within the test window (flipped_gap={flipped_gap:.3})"
    );
}

/// F-4-7-17（回避既定有効化の裁定・診断・2026-09-28）: 起動直後、P2 がまだ pole の
/// 反応可能範囲外（横 4.5 m・縦 3.6 m）にいる時点で `Avoiding` に入る誤検出が起きる。
/// `evaluate_lateral_target` の側方判定が pole 位置の基準線 `t_plan` を使い、
/// P2 自身の現在 `t` を使わないため、物理的に到達し得ない重なりを検出してしまう
/// （`decision.rs` の 4-1 ハザード判定・詳細は本裁定の Opus 診断記録を参照）。
/// 結果として P2 は pole の速度へキャップされ続け、7 秒の窓内で追い越せない。
/// 是正には `sim-driver` の設計変更（Opus 承認）が要るため、現状は `#[ignore]` で
/// 欠陥として温存する。修正後に `#[ignore]` を外すこと。
#[test]
#[ignore = "F-4-7-17: launch false-positive avoidance entry; un-ignore with fix"]
fn t_core_race_start_reaction_time_overtake_with_avoidance_f_4_7_17() {
    fn gap_after_avoidance_on(pole_rt: f64, p2_rt: f64, post_green_ticks: u64) -> f64 {
        let mut world = world_with_line();
        world.set_traffic_avoidance_enabled(true);
        let coords = build_real_grid(&world, 2);
        let models = [
            model_with_reaction_time(pole_rt),
            model_with_reaction_time(p2_rt),
        ];
        spawn_grid_with_models(&mut world, &coords, 3, &models);
        let mut rc = race_control_gridded(&world, race_config());
        for _ in 0..(race_config().countdown_ticks + post_green_ticks) {
            step_race(&mut world, &mut rc);
        }
        let track = world.track();
        let sf = track.start_finish_s();
        let pole_progress = track.signed_delta_s(sf, world.vehicles()[0].coord.s);
        let p2_progress = track.signed_delta_s(sf, world.vehicles()[1].coord.s);
        pole_progress - p2_progress
    }

    const WINDOW_TICKS: u64 = 420;
    let flipped_gap = gap_after_avoidance_on(0.55, 0.0, WINDOW_TICKS);
    assert!(
        flipped_gap < 0.0,
        "F-4-7-17 fixed: P2 should overtake pole within the window even with avoidance on \
         (flipped_gap={flipped_gap:.3})"
    );
}
