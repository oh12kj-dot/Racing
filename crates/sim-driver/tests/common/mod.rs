//! `sim-driver` 単体テスト共通ヘルパ。
//!
//! **運動学プラント（`Plant`）は TASK-2-7 で廃止した。** `sim-driver` は `sim-core`
//! に依存できない（依存グラフの循環禁止）ため、実車両・実路面の閉ループ検証は
//! `crates/sim-core/tests/world_ai.rs` 側の `*R` テストが担う。ここに残すのは
//! 時間積分を含まない単体テスト（T-DRV-01/02/03/05/06）が使う、トラック・車両・
//! レーシングラインの構築ヘルパのみ。

#![allow(dead_code)]

use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_math::Rng;
use sim_track::{load_track, Track};
use sim_vehicle::VehicleParams;

pub const SPEC_JSON: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");
/// レーシングラインのサンプリング間隔 [m]。
pub const LINE_STEP_M: f64 = 2.0;

/// 束ねた Aoyama Ring。
pub fn track() -> Track {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("tracks")
        .join("aoyama_ring.track.json");
    load_track(path).expect("bundled circuit loads and validates")
}

/// gt_proto_a の車両パラメータ。
pub fn params() -> VehicleParams {
    VehicleParams::from_json_str(SPEC_JSON).expect("gt_proto_a.spec.json loads and validates")
}

/// レーシングライン一式（起動時 1 回だけ生成する想定。テストでも 1 回で足りる）。
pub struct Line {
    pub corridor: Corridor,
    pub trajectory: Trajectory,
    pub speed: SpeedProfile,
    pub envelope: PerformanceEnvelope,
}

impl Line {
    pub fn build(track: &Track, params: &VehicleParams) -> Line {
        let half_w = 0.5 * params.dimensions.width;
        let corridor = Corridor::from_track(track, LINE_STEP_M, half_w, 0.20);
        let trajectory = Trajectory::reference(&corridor, track, LINE_STEP_M);
        let envelope = PerformanceEnvelope::from_params(params);
        let speed = SpeedProfile::generate(&trajectory, track, &envelope, LINE_STEP_M);
        Line {
            corridor,
            trajectory,
            speed,
            envelope,
        }
    }
}

/// `race_seed` から個体系列を作る。異なる `driver_ix` は異なる系列になる。
pub fn driver_rng(race_seed: u64, driver_ix: u32) -> Rng {
    Rng::from_seed(race_seed).derive(&format!("driver:{driver_ix:02}"))
}
