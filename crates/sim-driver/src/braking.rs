//! TASK-4-6b の制動専用ウェイク補正。
//!
//! 横計画やトラクションへ渡さないため、この module は制動計算だけが使う。

use sim_line::PerformanceEnvelope;
use sim_vehicle::{AeroWake, AIR_DENSITY};

use crate::controller::{trail_brake_factor, A_BRAKE_UTIL};

/// 中立値では既存の演算順序を保ち、非中立時だけ制動専用の envelope を作る。
pub(crate) fn adjusted_envelope(env: &PerformanceEnvelope, wake: AeroWake) -> PerformanceEnvelope {
    if wake == AeroWake::NEUTRAL {
        return *env;
    }
    let mut adjusted = *env;
    adjusted.cd_a *= wake.cd_mult;
    adjusted.cl_a_front *= wake.cl_front_mult;
    adjusted.cl_a_rear *= wake.cl_rear_mult;
    adjusted.cl_a_total = adjusted.cl_a_front + adjusted.cl_a_rear;
    adjusted
}

/// 自車が実測したウェイクを考慮した、Controller と Planner 共通の制動能力。
pub(crate) fn deliverable_brake_decel(
    env: &PerformanceEnvelope,
    v: f64,
    kappa_traj: f64,
    braking_skill: f64,
    mu_s: f64,
    wake: AeroWake,
) -> f64 {
    if wake == AeroWake::NEUTRAL {
        return crate::controller::deliverable_brake_decel(env, v, kappa_traj, braking_skill, mu_s);
    }
    let v = v.max(0.0);
    let a_lat = v * v * kappa_traj.abs();
    let adjusted = adjusted_envelope(env, wake);
    let base_tyre = env.tyre_brake_decel(v, 0.0, mu_s, a_lat);
    let wake_tyre = adjusted.tyre_brake_decel(v, 0.0, mu_s, a_lat);
    let a_tyre = base_tyre.min(wake_tyre).min(env.max_brake_decel);
    let drag = 0.5 * AIR_DENSITY * v * v * adjusted.cd_a;
    A_BRAKE_UTIL * a_tyre * trail_brake_factor(kappa_traj, braking_skill.clamp(0.0, 1.0))
        + drag / env.mass_kg
}
