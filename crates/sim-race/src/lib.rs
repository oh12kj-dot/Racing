//! レース進行の正（Timing / Lap / Sector）。TASK-3-3 契約。
//!
//! [`sim_track::detect_lap_crossing`] は幾何的な S/F 跨ぎ検出だけを提供し、
//! **ラップ *カウント* の意味付けはこの crate の責務**（`sim-track/src/lap.rs` の
//! ドキュメントコメント参照）。この crate は `sim-math` / `sim-track` にのみ依存し、
//! `sim-core` / `sim-driver` / `sim-line` を知らない。
//!
//! [`LapTimer`] は **セクター通過順を状態として持つ**周回確定器で、
//! D-3（Forward-only ラップカウンタが S/F ライン上の振動を毎回 +1 する不正）を
//! 構造的に解決する。詳細は [`LapTimer`] のドキュメント参照。
//!
//! 時間は sim tick 数（`u64`）で保持し、秒への変換は出力時のみ
//! （[`LapTime::seconds`]）行う。浮動小数の累積誤差を避けるため。
//!
//! 乱数・時刻依存・グローバル状態は一切持たない。`World` や `VehicleState` を
//! 書き換える経路も持たない（読み出し専用のスナップショット `(s, tick)` を
//! [`LapTimer::update`] へ渡すだけ）。

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod blue_flag;
mod classification;
mod grid;
mod lap_timer;
mod pit;
mod state;
mod strategy;
mod timing;

pub use blue_flag::{BlueFlag, BlueFlagAuthority, BlueFlagCar, BlueFlagConfig, BlueFlagError};
pub use classification::{CarInput, Classification, ClassificationEntry, GapTime};
pub use grid::{
    build as build_grid, build_with_row_spacing as build_grid_with_row_spacing, GridError,
    GridSpec, HEAD_GAP_FACTOR, LATERAL_SAFETY_M, ROW_SPACING_FACTOR,
};
pub use lap_timer::{LapTime, LapTimer, SectorTime};
pub use pit::{
    PitCallPolicy, PitCarInput, PitControl, PitPlan, PitRules, PitState, PitViolation, StopOutcome,
};
pub use state::{release_tick, CarSnapshot, RaceConfig, RaceControl, RaceState, TransitionError};
pub use strategy::{
    BoxDecision, BoxReason, OwnReading, PaceMode, PublicCar, StrategyAi, StrategyCall,
    StrategyConfig,
};
pub use timing::RaceTiming;

#[cfg(feature = "snapshot-tools")]
#[doc(hidden)]
pub use pit::PitControlCheckpointCodec;
#[cfg(feature = "snapshot-tools")]
#[doc(hidden)]
pub use state::RaceControlCheckpointCodec;
#[cfg(feature = "snapshot-tools")]
#[doc(hidden)]
pub use strategy::StrategyAiCheckpointCodec;
