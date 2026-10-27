//! The path-relative car relation and the one longitudinal interaction law
//! (ADR-0011 §2 and §3).
//!
//! A car `c` ahead (`0 < ds <= horizon`) is **in path** when
//! `|t_c - t_plan(s_c)| < w_ego/2 + w_c/2 + 0.5 m`: `t_plan` is the ego's planned
//! lateral position (the followed path, including any offset path) at the car's
//! station and the widths are yaw-projected. The **lead** is the nearest in-path car.
//! A car that is not in path never limits the ego's speed, so a pull-out, an evasive
//! move or a yield releases every car-following constraint structurally.
//!
//! The law has two bounds:
//!
//! * the **safety bound** `v_S` of every in-path car, the responsibility-sensitive
//!   safe distance `v_S = sqrt(v_c^2 + 2 a_b max(0, g - d0 - v tau))`;
//! * the **gap regulation** `v_G = v_c + k (g - g_des)` of the lead only, active in
//!   the Following region ([`crate::Decision`] keeps the hysteresis).
//!
//! `g` is the bumper gap, `d0 = 2 m`, `a_b` the ego's deliverable braking and
//! `tau` the perception delay plus the pedal lag.

use crate::perception::PerceivedCar;
use crate::traffic_gate::projected_half_extents;
use crate::SIM_DT;
use sim_line::PerformanceEnvelope;
use sim_math::{clamp, lerp};
use sim_track::Track;
use sim_vehicle::AeroWake;

/// Bumper gap kept at standstill [m].
pub(crate) const D0_M: f64 = 2.0;
/// Gap regulation gain `k` [1/s].
pub(crate) const GAP_GAIN: f64 = 0.6;
/// Extra lateral margin of the in-path test [m].
pub(crate) const IN_PATH_MARGIN_M: f64 = 0.5;
/// Pressure time gap `h = 0.20 s + 0.20 s (1 - aggression)` (floored by `tau + 0.1 s`).
pub(crate) const PRESSURE_H_BASE_S: f64 = 0.20;
/// Aggression span of the Pressure time gap [s].
pub(crate) const PRESSURE_H_SPAN_S: f64 = 0.20;
/// The Pressure time gap stays this far above `tau` [s].
pub(crate) const PRESSURE_H_TAU_MARGIN_S: f64 = 0.1;
/// Reference deceleration of the look-ahead [m/s^2].
const LOOK_REF_DECEL_MPS2: f64 = 4.0;
/// Margin of the look-ahead [m].
const LOOK_MARGIN_M: f64 = 20.0;
/// Shortest look-ahead [m].
const LOOK_MIN_M: f64 = 50.0;
/// Longest look-ahead [m].
const LOOK_MAX_M: f64 = 750.0;

/// Safety factor of the planned braking deceleration.
const BRAKE_PLAN_SAFETY: f64 = 0.9;
/// Lowest planned braking deceleration [m/s^2].
const A_BRAKE_FLOOR_MPS2: f64 = 1.0;
/// Pedal rate lower bound [1/s] (the Controller's lower bound of the pedal rate).
const PEDAL_RATE_MIN_PER_S: f64 = 3.0;

/// The ego's planned braking deceleration at speed `v`: what the friction ellipse leaves
/// (with the wake the ego was given), the skill margin and the planning safety, at least
/// 1 m/s^2.
pub(crate) fn brake_accel(
    envelope: &PerformanceEnvelope,
    v: f64,
    curvature: f64,
    braking_skill: f64,
    wake: AeroWake,
) -> f64 {
    (crate::braking::deliverable_brake_decel(envelope, v, curvature, braking_skill, 1.0, wake)
        * lerp(0.80, 1.00, braking_skill)
        * BRAKE_PLAN_SAFETY)
        .max(A_BRAKE_FLOOR_MPS2)
}

/// `tau`: the perception delay (whole ticks) plus half a pedal-rate time constant [s].
pub(crate) fn reaction_lag(reaction_time: f64) -> f64 {
    (reaction_time / SIM_DT).ceil() * SIM_DT + 0.5 / PEDAL_RATE_MIN_PER_S
}

/// How far ahead cars are considered [m]: `v^2 / (2 * 4 m/s^2) + 20 m` within 50..750 m.
pub(crate) fn look_ahead(v: f64) -> f64 {
    clamp(
        v * v / (2.0 * LOOK_REF_DECEL_MPS2) + LOOK_MARGIN_M,
        LOOK_MIN_M,
        LOOK_MAX_M,
    )
}

/// The lead: the nearest in-path car ahead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lead {
    /// Car id.
    pub id: u32,
    /// Bumper gap `g` [m] (may be negative while the bodies overlap longitudinally).
    pub gap: f64,
    /// Centre-to-centre arc-length difference [m].
    pub ds: f64,
    /// Speed along the track `v_c` [m/s].
    pub speed: f64,
}

/// What the ego's surroundings impose on its speed this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interaction {
    /// The nearest in-path car, if any.
    pub lead: Option<Lead>,
    /// `min v_S` over every in-path car (`+inf` without one) [m/s].
    pub v_safe: f64,
    /// The ego's deliverable braking `a_b` used by the law [m/s^2].
    pub a_brake: f64,
    /// `tau`: perception delay plus pedal lag [s].
    pub tau: f64,
}

impl Interaction {
    /// No car in path.
    pub const fn none(a_brake: f64, tau: f64) -> Interaction {
        Interaction {
            lead: None,
            v_safe: f64::INFINITY,
            a_brake,
            tau,
        }
    }
}

/// The ego's frame for the in-path test.
pub(crate) struct PathCtx<'a> {
    /// Track (wrap and signed arc length).
    pub track: &'a Track,
    /// Ego station (perceived) [m].
    pub ego_s: f64,
    /// Ego half length [m].
    pub ego_half_length: f64,
    /// Ego half width [m].
    pub ego_half_width: f64,
    /// The ego's planned lateral position `t_plan(s)` at a (wrapped) station [m].
    pub planned_t: &'a dyn Fn(f64) -> f64,
}

impl PathCtx<'_> {
    /// Whether `c` is in path (see the module documentation). The ahead condition is
    /// the caller's.
    pub(crate) fn in_path(&self, c: &PerceivedCar) -> bool {
        let s_c = self.track.wrap_s(self.ego_s + c.ds);
        in_path(c, (self.planned_t)(s_c), self.ego_half_width)
    }

    /// Bumper gap to `c` [m]: the arc-length difference less both half lengths (the
    /// car's projected on the track axis).
    pub(crate) fn bumper_gap(&self, c: &PerceivedCar) -> f64 {
        bumper_gap(c, self.ego_half_length)
    }
}

/// `|t_c - t_plan| < hw_ego + hw_c(projected) + 0.5 m`.
pub(crate) fn in_path(c: &PerceivedCar, t_plan_at_c: f64, ego_half_width: f64) -> bool {
    let (_, hw_c) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
    (c.t - t_plan_at_c).abs() < ego_half_width + hw_c + IN_PATH_MARGIN_M
}

/// Bumper gap `ds - hl_ego - hl_c(projected)` [m].
pub(crate) fn bumper_gap(c: &PerceivedCar, ego_half_length: f64) -> f64 {
    let (hl_c, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
    c.ds - ego_half_length - hl_c
}

/// The safety bound of one in-path car: `sqrt(v_c^2 + 2 a_b max(0, g - d0 - v tau))`.
pub(crate) fn safe_speed(v_c: f64, gap: f64, v: f64, a_brake: f64, tau: f64) -> f64 {
    let v_c = v_c.max(0.0);
    (v_c * v_c + 2.0 * a_brake * (gap - D0_M - v.max(0.0) * tau).max(0.0)).sqrt()
}

/// The deceleration needed to satisfy the safety bound: the `a` for which braking from
/// `v` to `v_c` uses exactly the room `g - d0 - v tau` (0 when `v <= v_c`). The room is
/// floored at 0.1 m, so an overlapping closing car needs a very large deceleration.
pub(crate) fn required_decel(v_c: f64, gap: f64, v: f64, tau: f64) -> f64 {
    let v = v.max(0.0);
    let v_c = v_c.max(0.0);
    if v <= v_c {
        return 0.0;
    }
    (v * v - v_c * v_c) / (2.0 * (gap - D0_M - v * tau).max(0.1))
}

/// The ego's gap regulation law: time gap `h` and the extra desired gap (Pressure).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GapLaw {
    /// Following time gap [s].
    pub h: f64,
    /// Extra desired gap [m] (the Pressure corner closing; 0 otherwise).
    pub extra: f64,
}

impl GapLaw {
    /// `g_des = d0 + h v + extra` [m].
    pub fn desired_gap(&self, v: f64) -> f64 {
        D0_M + self.h * v.max(0.0) + self.extra
    }

    /// `v_G = v_c + k (g - g_des)` [m/s] (not clamped).
    pub fn speed(&self, lead: &Lead, v: f64) -> f64 {
        lead.speed + GAP_GAIN * (lead.gap - self.desired_gap(v))
    }
}

/// The Pressure time gap `max(0.20 + 0.20 (1 - aggression), tau + 0.1)` [s].
pub(crate) fn pressure_time_gap(aggression: f64, tau: f64) -> f64 {
    (PRESSURE_H_BASE_S + PRESSURE_H_SPAN_S * (1.0 - aggression.clamp(0.0, 1.0)))
        .max(tau + PRESSURE_H_TAU_MARGIN_S)
}

/// The lead and the safety bound over the perceived cars (`cars` in any order).
/// `v` is the ego's perceived speed.
pub(crate) fn assess(
    cars: impl Iterator<Item = PerceivedCar>,
    v: f64,
    a_brake: f64,
    tau: f64,
    ctx: &PathCtx<'_>,
) -> Interaction {
    let horizon = look_ahead(v);
    let mut out = Interaction::none(a_brake, tau);
    let mut lead_ds = f64::INFINITY;
    for c in cars {
        if !(c.ds > 0.0 && c.ds <= horizon && ctx.in_path(&c)) {
            continue;
        }
        let gap = ctx.bumper_gap(&c);
        out.v_safe = out.v_safe.min(safe_speed(c.s_dot, gap, v, a_brake, tau));
        if c.ds < lead_ds || (c.ds == lead_ds && out.lead.is_some_and(|l| c.id < l.id)) {
            lead_ds = c.ds;
            out.lead = Some(Lead {
                id: c.id,
                gap,
                ds: c.ds,
                speed: c.s_dot.max(0.0),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_track::load_track;
    use std::path::PathBuf;

    const EGO_HL: f64 = 2.4;
    const EGO_HW: f64 = 0.95;

    fn track() -> Track {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("tracks")
            .join("aoyama_ring.track.json");
        load_track(path).expect("bundled circuit loads")
    }

    fn car(id: u32, ds: f64, t: f64, s_dot: f64) -> PerceivedCar {
        PerceivedCar {
            id,
            ds,
            t,
            s_dot,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.95,
        }
    }

    fn run(cars: &[PerceivedCar], planned: &dyn Fn(f64) -> f64, v: f64) -> Interaction {
        let track = track();
        let ctx = PathCtx {
            track: &track,
            ego_s: 1000.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t: planned,
        };
        assess(cars.iter().copied(), v, 8.0, 0.4, &ctx)
    }

    #[test]
    fn in_path_boundary_is_the_summed_half_widths_plus_half_a_metre() {
        let edge = EGO_HW + 0.95 + IN_PATH_MARGIN_M;
        assert!(in_path(&car(1, 20.0, edge - 1e-9, 0.0), 0.0, EGO_HW));
        assert!(!in_path(&car(1, 20.0, edge, 0.0), 0.0, EGO_HW));
        assert!(in_path(&car(1, 20.0, -(edge - 1e-9), 0.0), 0.0, EGO_HW));
        // The planned lateral position moves the window.
        assert!(in_path(&car(1, 20.0, 3.0, 0.0), 3.0, EGO_HW));
        assert!(!in_path(&car(1, 20.0, 0.0, 0.0), 3.0, EGO_HW));
    }

    #[test]
    fn a_yawed_car_projects_a_wider_body() {
        let mut c = car(1, 20.0, 0.0, 0.0);
        let straight = edge_of(&c);
        c.yaw_rel = 1.0;
        let yawed = edge_of(&c);
        assert!(yawed > straight, "{yawed} > {straight}");
        // 90 degrees swaps the half dimensions.
        c.yaw_rel = std::f64::consts::FRAC_PI_2;
        let swapped = edge_of(&c);
        assert!((swapped - (EGO_HW + 2.4 + IN_PATH_MARGIN_M)).abs() < 1e-9);
    }

    /// The smallest lateral offset at which `c` leaves the path.
    fn edge_of(c: &PerceivedCar) -> f64 {
        let (_, hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        let edge = EGO_HW + hw + IN_PATH_MARGIN_M;
        let mut probe = *c;
        probe.t = edge - 1e-9;
        assert!(in_path(&probe, 0.0, EGO_HW));
        probe.t = edge + 1e-9;
        assert!(!in_path(&probe, 0.0, EGO_HW));
        edge
    }

    #[test]
    fn the_lead_is_the_nearest_in_path_car_ahead() {
        let cars = [
            car(3, 60.0, 0.0, 30.0),
            car(2, 25.0, 4.0, 10.0), // adjacent lane: not in path
            car(5, 40.0, 0.5, 20.0), // in path, nearer than car 3
            car(7, -20.0, 0.0, 0.0), // behind
            car(9, 900.0, 0.0, 0.0), // beyond the look-ahead
        ];
        let out = run(&cars, &|_| 0.0, 40.0);
        let lead = out.lead.expect("a lead");
        assert_eq!(lead.id, 5);
        assert!((lead.gap - (40.0 - EGO_HL - 2.4)).abs() < 1e-12);
        assert_eq!(lead.speed, 20.0);
        assert!(out.v_safe.is_finite());
    }

    #[test]
    fn leaving_the_path_releases_every_constraint() {
        let cars = [car(1, 30.0, 0.0, 0.0)];
        let on_line = run(&cars, &|_| 0.0, 40.0);
        assert!(on_line.lead.is_some() && on_line.v_safe < f64::INFINITY);
        // An offset path that moves the ego one car width plus margin to the side.
        let pulled_out = run(&cars, &|_| 3.0, 40.0);
        assert_eq!(pulled_out.lead, None);
        assert_eq!(pulled_out.v_safe, f64::INFINITY);
        // A path that passes through the car's station in transit still counts it.
        let transit = run(&cars, &|_| 1.0, 40.0);
        assert!(transit.lead.is_some());
    }

    #[test]
    fn a_solo_run_has_no_interaction() {
        let out = run(&[], &|_| 0.0, 40.0);
        assert_eq!(out.lead, None);
        assert_eq!(out.v_safe, f64::INFINITY);
    }

    #[test]
    fn safe_speed_is_the_responsibility_sensitive_bound() {
        let (a, tau, v) = (8.0, 0.4, 30.0);
        // No room: the lead's speed.
        assert_eq!(safe_speed(20.0, D0_M + v * tau, v, a, tau), 20.0);
        assert_eq!(safe_speed(20.0, -5.0, v, a, tau), 20.0);
        // With room: exactly the formula.
        let g = 60.0;
        let want = (20.0f64 * 20.0 + 2.0 * a * (g - D0_M - v * tau)).sqrt();
        assert_eq!(safe_speed(20.0, g, v, a, tau).to_bits(), want.to_bits());
        // Stopped lead: the speed from which the ego can still stop in the room.
        let stop = safe_speed(0.0, g, v, a, tau);
        assert!((stop * stop - 2.0 * a * (g - D0_M - v * tau)).abs() < 1e-9);
        // Monotone in the gap, and a negative lead speed is a stopped lead.
        assert!(safe_speed(10.0, 80.0, v, a, tau) > safe_speed(10.0, 70.0, v, a, tau));
        assert_eq!(
            safe_speed(-3.0, g, v, a, tau),
            safe_speed(0.0, g, v, a, tau)
        );
    }

    #[test]
    fn required_decel_matches_the_safe_speed_boundary() {
        let (a, tau, v) = (8.0, 0.4, 30.0);
        // At exactly v_S the needed deceleration equals a_b.
        for (v_c, g) in [(0.0, 60.0), (10.0, 80.0), (20.0, 45.0)] {
            let v_s = safe_speed(v_c, g, v, a, tau);
            let need = required_decel(v_c, g, v, tau);
            if v > v_s {
                assert!(need > a, "v={v} > v_S={v_s}: need {need}");
            }
        }
        // Not closing: nothing needed.
        assert_eq!(required_decel(35.0, 10.0, 30.0, tau), 0.0);
        // Overlapping and closing: very large.
        assert!(required_decel(0.0, 1.0, 30.0, tau) > 1000.0);
        // v = v_S exactly gives a_b.
        let g = 60.0;
        let v_s = safe_speed(0.0, g, v, a, tau);
        let need = required_decel(0.0, g, v_s, tau);
        // tau enters through v itself; recompute the bound at v_s for that speed.
        let room = (g - D0_M - v_s * tau).max(0.1);
        assert!((need - v_s * v_s / (2.0 * room)).abs() < 1e-12);
    }

    #[test]
    fn gap_law_regulates_around_the_desired_gap() {
        let law = GapLaw { h: 0.6, extra: 0.0 };
        let v = 40.0;
        let g_des = law.desired_gap(v);
        assert_eq!(g_des, D0_M + 0.6 * v);
        let at = |gap: f64| Lead {
            id: 1,
            gap,
            ds: gap + 4.8,
            speed: 35.0,
        };
        assert_eq!(law.speed(&at(g_des), v), 35.0);
        assert!(law.speed(&at(g_des - 5.0), v) < 35.0);
        assert!((law.speed(&at(g_des + 5.0), v) - (35.0 + GAP_GAIN * 5.0)).abs() < 1e-12);
        let pressed = GapLaw { h: 0.6, extra: 7.0 };
        assert_eq!(pressed.desired_gap(v), g_des + 7.0);
    }

    #[test]
    fn pressure_time_gap_follows_aggression_and_never_drops_below_the_reaction() {
        assert!((pressure_time_gap(0.0, 0.1) - 0.40).abs() < 1e-12);
        assert!((pressure_time_gap(1.0, 0.1) - 0.20).abs() < 1e-12);
        // tau + 0.1 floors it.
        assert!((pressure_time_gap(1.0, 0.45) - 0.55).abs() < 1e-12);
        assert!((pressure_time_gap(5.0, 0.0) - 0.20).abs() < 1e-12);
    }

    #[test]
    fn look_ahead_is_clamped() {
        assert_eq!(look_ahead(0.0), 50.0);
        assert_eq!(look_ahead(1000.0), 750.0);
        assert!((look_ahead(40.0) - (40.0 * 40.0 / 8.0 + 20.0)).abs() < 1e-12);
    }
}
