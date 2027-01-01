//! `sim-core` — トラック路面と固定タイムステップのシミュレーション本体。
//!
//! Phase 1A（[`sim_track`]）と Phase 1B（[`sim_vehicle`]）を繋ぐ層。
//! `sim-vehicle` は [`sim_vehicle::GroundProbe`] トレイトしか知らず、
//! `sim-track` は車を知らない。その 2 つをここで結線する。
//!
//! # 責務の境界
//!
//! - [`TrackGround`] が [`sim_track::Track`] を使って [`sim_vehicle::GroundProbe`] を実装する。
//!   `sim-vehicle` へは物理量（グリップ・転がり抵抗・粗さ・法線）だけを渡し、
//!   `SurfaceKind` は渡さない
//! - [`World`] が固定タイムステップでシミュレーションを進める。可変 `dt` は受け取らない
//! - この crate は Rendering / UI / Camera を知らない。乱数も持たない
//!
//! # ラップと順位（不可侵）
//!
//! - ラップ跨ぎの判定は [`sim_track::detect_lap_crossing`] に一本化する。
//!   自前の剰余計算をしない
//! - [`LapCrossing::Suspect`] のときはラップを加算しない
//! - 順位は `(laps_completed, s)` の辞書順のみで決まる（`s` は S/F からの前進距離）。ワールド距離で並べない

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod consumables;
mod contact;
mod engagement;
mod ground;
// The only `unsafe` in sim-core: the lifetime-erased job and the disjoint per-index slots of the
// step pool, behind a safe API (docs/sim-speedup.md section 9).
// Written by tools that also read this text back (tests/bake_lines.rs), so rustfmt leaves it alone.
#[rustfmt::skip]
mod baked_dive_limits;
#[rustfmt::skip]
mod baked_lines;
#[rustfmt::skip]
mod hayakaze_bakes;
mod akarimachi_bakes;
#[allow(unsafe_code)]
pub mod pool;
pub mod prof;
mod racing_line;
pub mod rng;
mod start_turn;
mod tsuzura_bakes;
pub mod variants;
pub mod venue_wall;
mod wake;
mod world;
mod yamabiko_bakes;

pub use baked_dive_limits::{course_dive_spec_hash, dive_limits};
pub use consumables::{
    ConsumablesConfig, COMPOUND_GT_SLICK_MEDIUM, DASH_FUEL_STEP_KG, DASH_PERIOD_TICKS,
    DASH_TEMP_STEP_C,
};
pub use contact::{ContactPair, ContactSubstep, PairObservationError};
pub use engagement::{EngagementLog, EngagementLogEntry};
pub use ground::TrackGround;
pub use racing_line::{line_hash, spec_hash, track_hash, tyre_hash, LocalOffsets, RacingLine};
pub use start_turn::attach_course_values;
pub use world::{
    BlueFlagInputError, VehicleEntry, VehicleId, World, WorldError, LAP_MAX_DS, STATIONARY_HOLD,
};

// 下流が同じ型で会話できるよう、依存 crate の主要型を再エクスポートする。
pub use sim_driver::{
    AttackKind, AttackOptions, BlueFlagReason, BlueFlagSignal, BlueFlagStatus, DashReading, Driver,
    DriverMode, DriverModel, DriverModelError, EngagementBelief, EngagementCounters,
    EngagementPhase, EngagementRole, EngagementStatus, OwnPhase, SnapshotIssue, TrafficSnapshot,
    TrafficView, YieldCounters, YieldReason, YieldSide, YieldState, YieldStatus, SIM_DT,
};
pub use sim_line::{Corridor, ProfileFamily, SpeedProfile, Trajectory};
pub use sim_track::{LapCrossing, LineCounter, PitLaneDef, Track, TrackCoord, TrackFrame};
pub use sim_vehicle::{
    ContactWrench, ControlInput, GroundHit, GroundProbe, Vehicle, VehicleParams, PHYSICS_DT,
};

#[cfg(feature = "snapshot-tools")]
#[doc(hidden)]
pub use world::{WorldCheckpointCodec, WorldProofCodec};
