//! Driver AI — `ARCHITECTURE.md` §6 の 4 層パイプライン
//! （Perception → Decision → Planner → Controller）+ Driver Model。
//!
//! # 不可侵の原則（`HANDOFF.md` §3）
//!
//! - AI は Transform / Position / Velocity を書き換えない。**出力は [`ControlInput`] ただ 1 つ**。
//! - Lap Time を乱数生成しない。乱数は **原因**（reaction / decision / confidence /
//!   risk / mistake / precision / consistency）にのみ作用させる。
//! - グローバル乱数・時刻依存乱数の禁止。[`sim_math::Rng::derive`] の明示派生のみ。
//!   [`Driver::update`] の中で `derive` を呼ばない（tick ごとに派生を作らない）。
//! - 位置は連続量 `s`（弧長 [m]）。**Waypoint index を保持も公開もしない**。
//! - 固定タイムステップ。[`Driver::update`] は `dt` 引数を取らない（[`SIM_DT`] 定数）。
//! - この crate は `sim-core` / Rendering / UI / Camera を知らない（依存方向は一方向）。
//!
//! # テスト戦略
//!
//! `sim-driver` は `sim-core` に依存できない（依存グラフの循環禁止・dev-dep も不可）。
//! 実物理の閉ループ（`World` + `TrackGround` + `Vehicle`）の検証は **TASK-2-3** が行う。
//! 本 crate のテストは (1) 実トラック幾何 + 運動学プラント（自転車モデル）と
//! (2) 手組みの [`VehicleState`] に対する単体テストで制御ループを構造的に検証する。

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod blue_flag;
#[cfg(all(test, feature = "serde"))]
mod blue_flag_feasibility;
#[cfg(all(test, feature = "observation"))]
mod blue_flag_r5b;
#[cfg(all(test, feature = "observation"))]
mod blue_flag_scalar;
#[cfg(all(test, feature = "observation"))]
mod blue_flag_settling;
mod controller;
mod decision;
mod driver;
mod engagement;
mod lateral;
mod lateral_control;
mod lock_release;
mod model;
mod perception;
mod planner;
mod r5b;
mod snapshot;
mod traffic_gate;
mod yielding;

pub use blue_flag::{BlueFlagReason, BlueFlagSignal, BlueFlagStatus};
pub use controller::Controller;
pub use decision::{AvoidanceRequest, Decision, DriverIntent, DriverMode, HazardContext};
pub use driver::{Driver, DriverObservation};
pub use engagement::{
    abort_cap_next, abort_drop_distance, abort_drop_time, close_gap, close_gap_time,
    corner_inside_side, corner_run, d_complete, d_setup, estimate_gain, find_lead, gain_reachable,
    held_up_deficit, in_tow, margin_commit, next_straight, pass_straight, predicted_gain,
    required_gain, s_min, slipstream_cd_mult, slipstream_speed_benefit, slipstream_wake_factor,
    target_straight, track_opponent_any, CornerRun, EngagementBelief, EngagementCounters,
    EngagementPhase, EngagementRole, EngagementSide, EngagementStatus, GainEstimate, GainInputs,
    HeldUpWindow, PassAttempt, PassInfo, PassOutcome, PassStraight, SampleRing, Straight,
    TargetStraight, ABORT_DROP_RATE_MPS, ABORT_DWELL_TICKS, ABORT_LIFT_MPS, ABORT_RAMP_MPS2,
    ABORT_STATION_MARGIN_M, ASSESS_MIN_DWELL_TICKS, BRAKE_DROP_EPS_MPS, CLOSING_1S_TICKS,
    CLOSING_WINDOW_TICKS, CORNER_WINDOW_TICKS, D_COMPLETE_MARGIN_M, D_SETUP_BASE_M, D_SETUP_SPAN_M,
    FOLLOW_MIN_TICKS, LATERAL_CLEAR_MARGIN_M, LINE_TOL_M, MARGIN_COMMIT_BASE_M,
    MARGIN_COMMIT_SPAN_M, PRESSURE_CALM_TICKS, PRESSURE_ENTER_FRACTION, PRESSURE_EXIT_FRACTION,
    PRESSURE_GAP_TIME_BASE_S, PRESSURE_GAP_TIME_SPAN_S, REISSUE_M, RESOLVE_AHEAD_MARGIN_M,
    SLIPSTREAM_DRAG_REDUCTION_MAX, SLIPSTREAM_FAR_M, SLIPSTREAM_HALF_WIDTH_M0, SLIPSTREAM_MULT_MAX,
    SLIPSTREAM_MULT_MIN, SLIPSTREAM_NEAR_M, SLIPSTREAM_SPREAD_RATE, SLIPSTREAM_V_MIN_MPS,
    STRAIGHT_STEP_M, S_MIN_BASE_M, S_MIN_SPAN_M, TOW_MARGIN_M,
};
pub use lateral::{LateralPath, PathOwner, SettlingPath};
pub use model::{DriverModel, DriverModelError, DriverState};
pub use perception::{
    NeighbourTruth, PerceivedCar, PerceivedGap, PerceivedSelf, PerceivedTraffic, Perception,
    TrafficPerception, TRAFFIC_K,
};
pub use planner::{OffsetPath, Plan, PlanOffset, Planner};
pub use snapshot::{SnapshotIssue, TrafficSnapshot};
pub use yielding::{YieldCounters, YieldReason, YieldSide, YieldState, YieldStatus};

pub use sim_vehicle::ControlInput;

/// Simulation Tick の固定ステップ [s]。`ARCHITECTURE.md` §11 の 60 Hz。
pub const SIM_DT: f64 = 1.0 / 60.0;

/// Simulation Tick 1 回に対応する Physics Tick 数（240 Hz / 60 Hz）。
///
/// `sim_vehicle::PHYSICS_DT * PHYSICS_TICKS_PER_SIM_TICK as f64 == SIM_DT` が
/// 成り立つことを [`sim_dt_matches_physics_dt`] が検証する。
pub const PHYSICS_TICKS_PER_SIM_TICK: usize = 4;

#[cfg(test)]
#[test]
fn sim_dt_matches_physics_dt() {
    let composed = sim_vehicle::PHYSICS_DT * PHYSICS_TICKS_PER_SIM_TICK as f64;
    assert!((composed - SIM_DT).abs() < 1e-15, "{composed} != {SIM_DT}");
}
mod braking;
