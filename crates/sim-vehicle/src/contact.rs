//! 車車間接触の外力。
//!
//! `sim-vehicle` は他車の存在を知らない（`Vehicle::step` は自車の入力しか受け取らない）。
//! 接触判定（ブロードフェーズ・ナローフェーズ・貫通回避）は `sim-core` の責務であり、
//! `sim-core` はその結果をこの型に詰めて [`Vehicle::step`](crate::vehicle::Vehicle::step)
//! へ渡す（`docs/phase-3-contact.md` §3）。
//!
//! `VehicleState` を書き換えるのは依然 [`Vehicle::step`](crate::vehicle::Vehicle::step)
//! の内部のみであり、[`ContactWrench`] はその**引数**（入力）であって、状態への
//! 直接書き込み経路ではない（`CLAUDE.md` 原則 8）。

use sim_math::Vec3;

/// 1 件の接触が車体に及ぼす外力。
///
/// 力＋作用点（重心からの相対ではなくワールド座標の絶対位置）で表す。
/// `integrate_body` は既にタイヤ力をこの形（力 + 接触点 → トルク）で合算しており、
/// 接触外力も同じ経路・同じ演算で加算できる。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactWrench {
    /// ワールド系の力 [N]。水平面成分のみを想定する（`y = 0` は呼び出し側が保証する）。
    pub force: Vec3,
    /// 作用点のワールド座標。
    pub point: Vec3,
}

/// Free chassis motion after all ordinary forces for one fixed tick.
#[derive(Clone, Copy, Debug)]
pub struct ChassisMotion {
    /// World-space position of the center of mass at tick start.
    pub position: Vec3,
    /// Chassis orientation at tick start.
    pub orientation: sim_math::Quat,
    /// Linear velocity after the ordinary force update.
    pub velocity: Vec3,
    /// Angular velocity after the ordinary torque update, in world axes.
    pub angular_velocity: Vec3,
    /// Current mass in kilograms.
    pub mass: f64,
    /// Principal inverse inertias in chassis coordinates.
    pub inverse_inertia: Vec3,
    /// Collision box half extents in chassis coordinates.
    pub half_extents: Vec3,
    /// Collision box center relative to the center of mass, in chassis coordinates.
    pub box_offset: Vec3,
    /// Fixed physics step duration.
    pub dt: f64,
}

/// End-of-tick chassis state from an optional static-environment resolver.
#[derive(Clone, Copy, Debug)]
pub struct ChassisResolution {
    /// End-of-tick center of mass.
    pub position: Vec3,
    /// End-of-tick chassis orientation.
    pub orientation: sim_math::Quat,
    /// End-of-tick world-space linear velocity.
    pub velocity: Vec3,
    /// End-of-tick world-space angular velocity.
    pub angular_velocity: Vec3,
}

/// Optional deterministic static-environment constraint. Returning None retains the
/// exact normal integration path. The vehicle still owns the actual state update.
pub trait ChassisConstraint: Sync {
    /// Resolve at most one fixed physics tick after the existing force calculation.
    fn resolve(&self, motion: ChassisMotion) -> Option<ChassisResolution>;
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
