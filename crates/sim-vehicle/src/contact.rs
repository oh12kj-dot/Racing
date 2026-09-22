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
