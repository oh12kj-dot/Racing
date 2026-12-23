//! TASK-3-6 follow-up F1（Opus 5 裁定 2026-09-22）——`sim-race::Classification::update`
//! は `World::standings()` と同じ `(laps, s)` 辞書順を**独立に**再実装している
//! （`sim-race -> sim-core` の依存が禁止されているため。`TODO.md`「### TASK-3-6
//! Architect 監査」F1）。この 2 つの実装が実際の `World`（実物理・実 Driver AI）
//! 上で常に一致することを直接突き合わせて検証する。
//!
//! 従来の T-RACE-02（`crates/sim-race/tests/classification.rs`）は合成円周
//! トラック上で `CarInput` を直接構成しており、`Classification::update` の
//! 比較規則そのものは検証済みだが、`World::standings()` との等価性そのものは
//! 一度も直接突き合わされていなかった。

use std::path::PathBuf;

use sim_core::{DriverModel, RacingLine, Track, VehicleId, World, LAP_MAX_DS};
use sim_math::Rng;
use sim_race::{CarInput, Classification, RaceTiming};
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

/// グリッドを置く S/F ストレート上の弧長 [m]（`world_ai.rs` と同じ値）。
const GRID_S: f64 = 40.0;

/// 3 台を互いに十分離してライン上に spawn するための弧長間隔 [m]。
const SPAWN_SPACING_S: f64 = 30.0;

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

fn line_t(world: &World, s: f64) -> f64 {
    world.racing_line().unwrap().trajectory().t_at(s)
}

/// pace を変えた 3 台ぶんの安定ドライバー（`world_ai.rs::clean_reference_driver` と同系統。
/// `reaction_time` を短縮してオフライン合流の残存事象を避け、ライン追従を安定させる）。
fn driver_model(level: f64) -> DriverModel {
    DriverModel {
        pace: level,
        braking_skill: level,
        cornering_skill: level,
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
    }
}

/// `World::standings()` と `Classification::update` が、実物理・実 Driver AI
/// 駆動の複数 tick にわたり常に同じ順序を返すことを突き合わせる（T-RACE-02 の
/// `World` 統合版）。
#[test]
fn t_core_classification_matches_world_standings() {
    let mut world = world_with_line();

    let levels = [0.9, 0.6, 0.3];
    for (i, &level) in levels.iter().enumerate() {
        let s0 = GRID_S + i as f64 * SPAWN_SPACING_S;
        let t0 = line_t(&world, s0);
        let rng = sim_core::rng::driver_rng(&Rng::from_seed(100 + i as u64), VehicleId(i));
        world
            .spawn_with_driver(params(), s0, t0, driver_model(level), rng)
            .expect("spawn on line should not fail");
    }

    let track_length = world.track().length();
    let car_count = world.vehicles().len();
    // 5 分ぶんの履歴（Gap/Interval 自体はこのテストの対象外だが Classification::new
    // が要求する引数なので TASK-3-6 契約の目安値をそのまま使う）。
    let max_history_ticks = (300.0 / sim_core::SIM_DT).ceil() as u64;
    let mut classification = Classification::new(
        track_length,
        world.track().start_finish_s(),
        car_count,
        max_history_ticks,
    );
    let mut timing = RaceTiming::new(world.track(), car_count);

    const TICKS: u64 = 3000;
    for tick in 0..TICKS {
        world.step_sim_tick();

        for (i, entry) in world.vehicles().iter().enumerate() {
            timing.update(i, world.track(), entry.coord.s, tick, LAP_MAX_DS);
        }

        let cars: Vec<CarInput> = world
            .vehicles()
            .iter()
            .map(|entry| CarInput {
                laps: entry.laps_completed,
                s: entry.coord.s,
                retired: false,
            })
            .collect();

        let entries = classification.update(tick, sim_core::SIM_DT, &cars, &timing);
        let classification_order: Vec<usize> = entries.iter().map(|e| e.car).collect();

        let world_order: Vec<usize> = world
            .standings()
            .into_iter()
            .map(|VehicleId(i)| i)
            .collect();

        assert_eq!(
            classification_order,
            world_order,
            "tick {tick}: Classification::update の順位が World::standings() と食い違った \
             (laps={:?}, s={:?})",
            cars.iter().map(|c| c.laps).collect::<Vec<_>>(),
            cars.iter().map(|c| c.s).collect::<Vec<_>>(),
        );
    }
}
