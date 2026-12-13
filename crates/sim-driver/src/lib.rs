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

mod attack;
mod blue_flag;
mod controller;
mod dash;
mod decision;
mod defence;
mod look;
mod dive_limits;
mod driver;
mod engagement;
mod green_preparation;
mod grip_belief;
mod hot_wide;
#[allow(dead_code)] // Shadow-only until both production callers are qualified.
mod path_reserve;
mod interaction;
mod owned_offset;
mod lateral;
mod lateral_control;
mod lock_release;
mod model;
mod ownership;
mod perception;
mod pit;
mod planner;
mod predictive;
mod tow_permission;
mod r5b;
mod rejoin;
mod risk;
mod room;
mod snapshot;
mod traffic_gate;
mod traffic_view;
mod yielding;

pub use blue_flag::{BlueFlagReason, BlueFlagSignal, BlueFlagStatus};
pub use controller::Controller;
pub use dash::DashReading;
pub use look::{LookCounters, LookEvent, T_LOOK_HOLD_S};
pub use defence::{CoverEvent, CoverSample, DefenceCounters, COVER_DRIFT_BIAS_APEX_M, COVER_DRIFT_BIAS_MEET_M, COVER_DRIFT_SIGMA_APEX_M, COVER_DRIFT_SIGMA_MEET_M, COVER_KEEP_OVERLAP_M, COVER_MAX_M};
pub use decision::{AvoidanceRequest, Decision, DriverIntent, DriverMode, HazardContext};
pub use ownership::heavy_measure_end;
pub use dive_limits::{heavy_braking_zones, DiveLimits, HeavyZone, DIVE_FACTOR_DEFAULT};
pub use driver::{Driver, DriverObservation};
pub use engagement::{
    attack_dwell_ticks, AttackKind, AttackOptions, EngagementBelief, EngagementCounters,
    CommitRefusal, EngagementPhase, EngagementRole, EngagementStatus, HeldUpWindow, OwnPhase, ASSESS_MIN_DWELL_TICKS,
    ASSESS_PERSIST_TICKS, CLOSING_WINDOW_TICKS, CORNER_WINDOW_TICKS, FOLLOW_MIN_TICKS,
    OPPONENT_RANGE_M, PRESSURE_CALM_TICKS, PRESSURE_ENTER_FRACTION, PRESSURE_EXIT_FRACTION,
};
pub use grip_belief::{CompoundBrief, DEG_PER_LAP_NOMINAL};
pub use interaction::{GapLaw, Interaction, Lead};
pub use lateral::{LaneMerge, LanePath, LateralPath, PathOwner, SettlingPath};
pub use model::{DriverModel, DriverModelError, DriverState};
pub use ownership::{apex_station, own_correction_m, own_sigma_m, MeetDbg, OwnPlan, OwnTelemetry, Ownership, DBG_STEPS, K_C};
pub use perception::{NeighbourTruth, PerceivedCar, PerceivedGap, PerceivedSelf, Perception};
pub use pit::{PitInstruction, PitPhase};
pub use planner::{OffsetPath, Plan, PlanOffset, Planner};
pub use predictive::{MirrorTerms, PredictiveStatus, MIRROR_TERM_STEPS};
pub use rejoin::BeachedInfo;
pub use snapshot::{SnapshotIssue, TrafficSnapshot};
pub use traffic_gate::projected_half_extents;
pub use traffic_view::TrafficView;
pub use yielding::{in_init_range, passer_too_slow, MIN_REGIME_SPEED_MPS};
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
