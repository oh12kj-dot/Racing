//! The path-relative car relation and the one longitudinal interaction law
//! (ADR-0011 §2 and §3).
//!
//! A car `c` ahead (`0 < ds <= horizon`) is **in path** when the two cars' *predicted*
//! lateral positions where the ego reaches the car come within the half-width sum plus
//! 0.3 m. Both cars are predicted the same way: each follows a line, and its deviation
//! from that line extrapolates from its measured rate (Phase 6C strategy section 17):
//!
//! * `dt = ds / max(v_ego - v_c, 1)` capped at 2 s, and the meeting distance
//!   `ds_m = ds + max(v_c, 0) dt` (a stopped car is met at its station);
//! * the ego: `t_e(s_m) = t_plan(s_m) + e (1 - ds_m / L_conv(|e|))+` with the tracking
//!   error `e = t_ego - t_plan(s_ego)` (the plan is the offset path if one is active,
//!   otherwise the followed line; `L_conv` is the production offset transition length);
//! * the car: `t_c' = t_c + clamp(D + e_dot dt, min(D, 0) - 1, max(D, 0) + 1)`, where
//!   `D = t_L(s_m) - t_L(s_c)` is the racing line's movement to the meeting station and
//!   `e_dot = t_dot_c - t_L'(s_c) max(v_c, 0)` the car's rate away from the line. A car
//!   keeping its offset from the line is predicted at that offset, a car holding its `t`
//!   near `t_c`. On a straight line this is the old `t_c + clamp(t_dot_c dt, +-1 m)`.
//!
//! The **lead** is the nearest in-path car. The safety bound also covers a car whose
//! *current* lateral interval overlaps the ego's (with the same margin): physical overlap
//! always counts. A car that is not in path never limits the ego's speed, so a pull-out,
//! an evasive move or a yield releases every car-following constraint structurally.
//!
//! The law has two bounds:
//!
//! * the **safety bound** of every in-path car: for a normal car the expected-behaviour
//!   bound `v_P` of [`crate::predictive`] (ADR-0012), for an anomalous one the
//!   responsibility-sensitive safe distance
//!   `v_S = sqrt(v_c^2 + 2 a_b max(0, g - d0 - v tau))`;
//! * the **gap regulation** `v_G = v_c + k (g - g_des)` of the lead only, active in
//!   the Following region ([`crate::Decision`] keeps the hysteresis).
//!
//! `g` is the bumper gap, `d0 = 2 m`, `a_b` the ego's deliverable braking and
//! `tau` the perception delay plus the pedal lag.

use crate::perception::PerceivedCar;
use crate::predictive::{conflict_bound, LeadMode, PairExpect, PredictCtx};
use crate::risk::PairClearance;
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
/// Lateral clearance of the in-path test [m] (the Avoidance entry clearance).
pub(crate) const IN_PATH_MARGIN_M: f64 = 0.3;
/// Extra lateral clearance of the Avoidance hold test (hysteresis over the entry) [m].
pub(crate) const HOLD_EXTRA_MARGIN_M: f64 = 0.2;
/// The most a car's lateral drift is extrapolated [m].
const PREDICT_DRIFT_MAX_M: f64 = 1.0;
/// The longest horizon of the lateral extrapolation [s].
const PREDICT_TIME_MAX_S: f64 = 2.0;
/// The current-overlap term counts for a car the ego reaches within this time [s]
/// (Phase 6C strategy section 17.1; at least the perception delay plus the pedal lag).
const T_OVERLAP_NOW_S: f64 = 0.5;
/// Half span of the central difference giving the racing line's slope [m].
const LINE_SLOPE_HALF_SPAN_M: f64 = 1.0;
/// The smallest closing speed used to turn a gap into a time [m/s].
const PREDICT_CLOSURE_MIN_MPS: f64 = 1.0;
/// Pressure time gap `h = 0.20 s + 0.20 s (1 - aggression)`. The floor `tau + 0.1 s` of the
/// worst-case design is removed (ADR-0012 §4): it existed only for `v_S`.
pub(crate) const PRESSURE_H_BASE_S: f64 = 0.20;
/// Aggression span of the Pressure time gap [s].
pub(crate) const PRESSURE_H_SPAN_S: f64 = 0.20;
/// Reference deceleration of the look-ahead [m/s^2].
pub(crate) const LOOK_REF_DECEL_MPS2: f64 = 4.0;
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

/// How far ahead the law considers cars [m]: the look-ahead, or the straight-line
/// stopping distance `d0 + v tau + v^2 / (2 a_b,straight)` if that is longer, at most
/// 750 m (ADR-0011 audit N2). A closing car outside the stopping distance cannot violate
/// the bound yet, but one inside it must already be seen.
pub(crate) fn assess_horizon(v: f64, tau: f64, a_brake_straight: f64) -> f64 {
    let v = v.max(0.0);
    let stop = D0_M + v * tau + v * v / (2.0 * a_brake_straight.max(A_BRAKE_FLOOR_MPS2));
    look_ahead(v).max(stop).min(LOOK_MAX_M)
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
    /// Fail-open cap [m/s]: set while the TrafficView has been incomplete for longer than
    /// the hold time (ADR-0011 audit N3). The speed target then stays at or below it.
    pub stale_cap: Option<f64>,
    /// The cars whose worst-case bound `v_S` covers this tick (anomalous cars, ADR-0012 §3).
    /// The Avoidance emergency trigger evaluates the worst-case closing test for them only.
    pub(crate) worst_case: WorstCase,
    /// The conflict bound `v_X` of the committed pass in force this tick (`+inf` without one;
    /// Phase 5 redesign §2.3). Already part of `v_safe`.
    pub(crate) v_x: f64,
    /// The car whose bound is the minimum of `v_safe` (`None` without a bound).
    pub(crate) v_safe_car: Option<u32>,
    /// The pair opponent was bounded with the mirror braking model this tick (G1).
    pub(crate) mirror_pair: bool,
    /// Racecraft v2: the cars (bit per id) that race normally however slow they are; the
    /// stopped-car test of the Avoidance does not apply to them. 0 with the switch off.
    pub(crate) racing: u64,
    /// Racecraft v2: the limit of [`Interaction::v_safe_car`] as it will be 0.6 s from now if the ego
    /// keeps its speed (`+inf` with the switch off): above it the driver lifts.
    pub(crate) v_ahead: f64,
    /// Racecraft v2: the car of [`Interaction::v_safe_car`] races normally; this constant braking
    /// [m/s^2] is enough for it (`None`: the limit itself is braked for).
    pub(crate) need: Option<f64>,
    /// Racecraft v2: a car is caught up with so quickly that the braking starts early.
    pub(crate) need_soon: bool,
    pub(crate) fear: (f64, f64, bool),
}

/// A small set of car ids covered by the worst-case bound: up to [`WorstCase::CAP`] ids, or
/// every car (`all`, also the conservative overflow of the set).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WorstCase {
    ids: [u32; WorstCase::CAP],
    len: u8,
    all: bool,
}

impl WorstCase {
    /// Capacity of the id list.
    pub(crate) const CAP: usize = 4;
    /// No car.
    pub(crate) const NONE: WorstCase = WorstCase {
        ids: [0; WorstCase::CAP],
        len: 0,
        all: false,
    };
    /// Every car (the worst-case design before ADR-0012).
    pub(crate) const ALL: WorstCase = WorstCase {
        ids: [0; WorstCase::CAP],
        len: 0,
        all: true,
    };

    /// Adds `id` (a full list becomes [`WorstCase::ALL`]).
    pub(crate) fn insert(&mut self, id: u32) {
        if self.all || self.contains(id) {
            return;
        }
        if (self.len as usize) < Self::CAP {
            self.ids[self.len as usize] = id;
            self.len += 1;
        } else {
            self.all = true;
        }
    }

    /// Whether the worst-case bound covers `id`.
    pub(crate) fn contains(&self, id: u32) -> bool {
        self.all || self.ids[..self.len as usize].contains(&id)
    }
}

impl Interaction {
    /// Racecraft v2: whether `id` races normally however slow it is.
    pub(crate) fn races(&self, id: u32) -> bool {
        id < 64 && self.racing >> id & 1 == 1
    }

    /// Would another response interval of coasting already violate the
    /// ordinary braking-distance bound? The expected trajectory can rely on
    /// the lead picking up speed again. While its braking is observed and
    /// both bodies are in line, briefly project that braking instead.
    /// Only retain the normal pedal request; this does not alter any limit.
    pub(crate) fn closing_before_response(&self, lead: Lead, speed: f64, decel: f64) -> bool {
        let closing = speed - lead.speed;
        if self.v_safe_car != Some(lead.id)
            || lead.speed <= 0.0
            || lead.gap <= 0.0
            || closing <= PREDICT_CLOSURE_MIN_MPS
            || decel <= LOOK_REF_DECEL_MPS2
        {
            return false;
        }
        let dt = self.tau.min(lead.speed / decel);
        let gap = lead.gap - closing * dt - 0.5 * decel * dt * dt;
        speed > safe_speed(lead.speed - decel * dt, gap, speed, self.a_brake, self.tau)
    }

    /// Is the remaining bumper gap insufficient for a lift? Extrapolate
    /// the observed deceleration no farther than one second or the leader's
    /// stop. Ego braking starts after normal pedal/perception lag. Beyond
    /// this horizon assume steady lead speed and shed remaining closing
    /// speed at the ego's deliverable deceleration. SI units throughout.
    pub(crate) fn coast_exhausts_gap(&self, lead: Lead, speed: f64, decel: f64) -> bool {
        let rel = speed - lead.speed;
        if lead.gap <= 0.0 || rel <= 1.0 || decel <= crate::predictive::OWN_BRAKING_DECEL_MPS2 {
            return false;
        }
        let b = self.a_brake.max(1.0);
        let horizon = crate::predictive::T_KEEP_BRAKING_S.min(lead.speed.max(0.0) / decel);
        let braking = (horizon - self.tau).max(0.0);
        let lost = rel * horizon + 0.5 * (decel * horizon * horizon - b * braking * braking);
        let remaining = (rel + decel * horizon - b * braking).max(0.0);
        // The leader can come to rest before we have reacted.
        let lag_loss = remaining * (self.tau - horizon).max(0.0);
        lead.gap <= D0_M + lost + lag_loss + remaining * remaining / (2.0 * b)
    }

    /// No car in path.
    pub const fn none(a_brake: f64, tau: f64) -> Interaction {
        Interaction {
            lead: None,
            v_safe: f64::INFINITY,
            a_brake,
            tau,
            stale_cap: None,
            worst_case: WorstCase::NONE,
            v_x: f64::INFINITY,
            v_safe_car: None,
            mirror_pair: false,
            racing: 0,
            v_ahead: f64::INFINITY,
            need: None,
            need_soon: false,
            fear: (0.0, 0.0, false),
        }
    }
}

/// The conflict bound requested by the engagement machine while the committed pass is armed
/// (Phase 5 redesign §2.3): the latched opponent and the conflict station `s_x` (wrapped
/// station [m]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ConflictReq {
    /// The latched opponent's car id.
    pub opp_id: u32,
    /// The conflict station (the abort station of the pass) [m].
    pub s_x: f64,
    /// The predicted gap `v_X` keeps in place of `D_PRED_M` (the attacker's risk margin).
    pub d_pred: f64,
    /// The mirror braking factor `k_b` of the attacker's expectation of the opponent (G1).
    pub k_b: f64,
}

/// The engagement pair as the interaction law sees it (Phase 5 GT-style design, G1): the latched
/// opponent, which is expected to brake where the track says it brakes (the mirror braking model)
/// and is kept `d_pair` away in the prediction. Every other car keeps the ADR-0012 expectation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PairReq {
    /// The latched opponent's car id.
    pub opp_id: u32,
    /// `(k_b, d_pair)`.
    pub expect: PairExpect,
}

/// `v_X` against the opponent `c` for the conflict station `req.s_x` [m/s] (`+inf` when it
/// asks for nothing): the predictive conflict bound ([`conflict_bound`]) for a normal opponent,
/// the worst-case `v_S` against its bumper gap for an anomalous one (as if it were in path).
/// It is only ever composed with `min`, so it can only lower a speed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn conflict_speed(
    pred: &PredictCtx<'_>,
    track: &Track,
    ego_s: f64,
    ego_half_length: f64,
    c: &PerceivedCar,
    s_x: f64,
    v: f64,
    a_brake: f64,
    tau: f64,
    d_pred: f64,
    k_b: f64,
) -> f64 {
    let gap = bumper_gap(c, ego_half_length);
    if pred.model.is_anomalous(c.id) {
        safe_speed(c.s_dot, gap, v, a_brake, tau)
    } else {
        let mode = LeadMode::Mirror { k_b };
        conflict_bound(pred, track, ego_s, c, gap, s_x, a_brake, tau, d_pred, mode)
    }
}

/// The ego's frame for the in-path test.
pub(crate) struct PathCtx<'a> {
    /// Track (wrap and signed arc length).
    pub track: &'a Track,
    /// Ego station (perceived) [m].
    pub ego_s: f64,
    /// Ego lateral position (perceived, track-local) [m].
    pub ego_t: f64,
    /// Ego speed along the track [m/s].
    pub ego_speed: f64,
    /// Ego half length [m].
    pub ego_half_length: f64,
    /// Ego half width [m].
    pub ego_half_width: f64,
    /// The ego's planned lateral position `t_plan(s)` at a (wrapped) station [m]
    /// (the followed line including any committed offset path).
    pub planned_t: &'a dyn Fn(f64) -> f64,
    /// The racing line `t_L(s)` the other cars are predicted to follow: the ego's
    /// followed line without any offset (Phase 6C strategy section 17, M3) [m].
    pub line_t: &'a dyn Fn(f64) -> f64,
    /// The production transition length for a lateral change of `|delta|` [m].
    pub transition_len: &'a dyn Fn(f64) -> f64,
    /// Overtaking v2 6.36 P: the latched opponent whose predicted (not current) overlap does
    /// not make it in path while the ego holds a set-up offset before the opponent's turn-in.
    /// `None` everywhere else (bitwise).
    pub release_predicted: Option<u32>,
}

impl PathCtx<'_> {
    /// The ego's predicted lateral position at the station `ds` ahead [m].
    ///
    /// Tracking error (ruling 2026-10-28; Phase 6C strategy section 17 M2 extends it to
    /// the followed line without an offset path): the ego follows its plan, and the error
    /// `e_track = t_ego - t_plan(s_ego)` decays over the production transition length. On
    /// the plan (`e_track = 0`) the result is exactly the plan value, so an ego on a
    /// curving line is predicted on the line, not cutting across it.
    pub(crate) fn predicted_ego_t(&self, ds: f64) -> f64 {
        self.predicted_from(self.tracking_error(), ds)
    }

    /// The tracking error now and the length over which it decays [m].
    pub(crate) fn tracking_error(&self) -> (f64, f64) {
        let e_track = self.ego_t - (self.planned_t)(self.track.wrap_s(self.ego_s));
        let l_conv = if e_track == 0.0 {
            0.0
        } else {
            (self.transition_len)(e_track.abs())
        };
        (e_track, l_conv)
    }

    /// [`Self::predicted_ego_t`] for a [`Self::tracking_error`] worked out before.
    pub(crate) fn predicted_from(&self, (e_track, l_conv): (f64, f64), ds: f64) -> f64 {
        let t_plan = (self.planned_t)(self.track.wrap_s(self.ego_s + ds));
        if e_track == 0.0 {
            return t_plan;
        }
        let remaining = if l_conv > 0.0 {
            (1.0 - ds / l_conv).clamp(0.0, 1.0)
        } else {
            0.0
        };
        t_plan + e_track * remaining
    }

    /// The car's predicted lateral position at the meeting distance `ds_m`, `dt` from now
    /// (Phase 6C strategy section 17 M3): it follows the racing line `t_L`, and its rate
    /// away from the line extrapolates, bounded by the hull of "keeps its offset" and
    /// "holds its `t`" widened by 1 m.
    fn predicted_car_t(&self, c: &PerceivedCar, dt: f64, ds_m: f64) -> f64 {
        let s_c = self.track.wrap_s(self.ego_s + c.ds);
        let s_m = self.track.wrap_s(self.ego_s + ds_m);
        let line_move = (self.line_t)(s_m) - (self.line_t)(s_c);
        let slope = ((self.line_t)(self.track.wrap_s(s_c + LINE_SLOPE_HALF_SPAN_M))
            - (self.line_t)(self.track.wrap_s(s_c - LINE_SLOPE_HALF_SPAN_M)))
            / (2.0 * LINE_SLOPE_HALF_SPAN_M);
        let e_dot = c.t_dot - slope * c.s_dot.max(0.0);
        let drift = (line_move + e_dot * dt).clamp(
            line_move.min(0.0) - PREDICT_DRIFT_MAX_M,
            line_move.max(0.0) + PREDICT_DRIFT_MAX_M,
        );
        c.t + drift
    }

    /// `(in_path, overlapping_now)` for `c` (see the module documentation). The ahead
    /// condition is the caller's.
    pub(crate) fn relation(&self, c: &PerceivedCar) -> (bool, bool) {
        self.relation_with_margin(c, IN_PATH_MARGIN_M)
    }

    /// [`PathCtx::relation`] with the lateral clearance `margin` [m] (the Avoidance hold
    /// uses the entry clearance plus [`HOLD_EXTRA_MARGIN_M`]).
    pub(crate) fn relation_with_margin(&self, c: &PerceivedCar, margin: f64) -> (bool, bool) {
        let (_, hw_c) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        let reach = self.ego_half_width + hw_c + margin;
        let dt = closing_time(c, self.ego_speed);
        let ds_m = c.ds + c.s_dot.max(0.0) * dt;
        let t_e = self.predicted_ego_t(ds_m);
        let predicted = (self.predicted_car_t(c, dt, ds_m) - t_e).abs() < reach
            && self.release_predicted != Some(c.id);
        // Phase 6C strategy section 17.1: the current overlap with the clearance `margin`
        // counts only for a car the ego reaches within `T_OVERLAP_NOW_S` (alongside or behind
        // always). Overtaking v2 section 2 (N1/N2): a car the ego's body overlaps laterally
        // now (the projected half widths, no clearance) counts at any distance: a car directly
        // ahead is never released by the prediction alone.
        let imminent = self.bumper_gap(c)
            <= T_OVERLAP_NOW_S * (self.ego_speed - c.s_dot).max(PREDICT_CLOSURE_MIN_MPS);
        let dt_now = (c.t - self.ego_t).abs();
        let overlapping = (imminent && dt_now < reach) || dt_now < self.ego_half_width + hw_c;
        (predicted, overlapping)
    }

    // A single extrapolated meeting point can miss a braking car on an S bend.
    // Check the swept route at its current station too, for safety only.
    fn braking_on_route(&self, c: &PerceivedCar, decel: f64, tau: f64) -> bool {
        let closing = self.ego_speed - c.s_dot;
        if self.release_predicted == Some(c.id)
            || closing < 3.0
            || decel < 8.0
            || c.s_dot <= 0.0
            || c.ds <= 0.0
            || c.ds > self.ego_speed * tau
        {
            return false;
        }
        let (_, hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        (c.t - self.predicted_ego_t(c.ds)).abs() < self.ego_half_width + hw
    }

    /// Bumper gap to `c` [m]: the arc-length difference less both half lengths (the
    /// car's projected on the track axis).
    pub(crate) fn bumper_gap(&self, c: &PerceivedCar) -> f64 {
        bumper_gap(c, self.ego_half_length)
    }
}

/// The car's lateral drift until the ego reaches it [m]: `t_dot_c dt` with
/// `dt = ds / max(v_ego - v_c, 1 m/s)` capped at 2 s, clamped to +-1 m. The one lateral
/// predictor of the in-path relation, the Avoidance entry and hold, and the lateral-target
/// check.
pub(crate) fn predicted_drift(c: &PerceivedCar, ego_speed: f64) -> f64 {
    (c.t_dot * closing_time(c, ego_speed)).clamp(-PREDICT_DRIFT_MAX_M, PREDICT_DRIFT_MAX_M)
}

/// The predictor's time until the ego reaches `c`: `ds / max(v_ego - v_c, 1 m/s)`,
/// clamped to `[0, 2 s]` [s].
fn closing_time(c: &PerceivedCar, ego_speed: f64) -> f64 {
    (c.ds / (ego_speed - c.s_dot).max(PREDICT_CLOSURE_MIN_MPS)).clamp(0.0, PREDICT_TIME_MAX_S)
}

/// Bumper gap `ds - hl_ego - hl_c(projected)` [m].
pub(crate) fn bumper_gap(c: &PerceivedCar, ego_half_length: f64) -> f64 {
    let (hl_c, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
    c.ds - ego_half_length - hl_c
}

/// The following-gap corrections of the safety bound (safety bound contract C-d1/C-d2, both
/// default off). They change only the gap (and the lead's start station) the safety bound of an
/// in-path or overlapping car is computed from; the in-path relation, the lead and every other
/// consumer keep the perceived gap.
#[derive(Clone, Copy, Default)]
pub(crate) struct GapFix<'a> {
    /// C-d1: the perception delay `d` [s]. `ds' = ds + (v_c - v_ego) d` with the perceived
    /// (equally delayed) speeds: the relative motion over the delay.
    pub(crate) delay_s: Option<f64>,
    /// C-d2: the ego's perceived yaw relative to the track [rad]. The gap is measured along the
    /// mid lateral position, `ds (1 - kappa(s_mid) t_mid)`, less both half lengths projected on
    /// the track axis (the ego's by this yaw).
    pub(crate) geom_ego_yaw: Option<f64>,
    /// A long-braking-road-car field has less reserve against rapid compression.
    pub(crate) road_grid: bool,
    pub(crate) paired_compression: bool,
    /// Racecraft v2 (contract 3.5 C2): look 0.6 s ahead at the limit, and brake no harder than
    /// needed for the worst case of a car that brakes normally (`ease`).
    pub(crate) foresee: bool,
    pub(crate) ease: bool,
    /// Racecraft v2 (contract 3.5 E): `(where a car will be beside the ego's path after a time,
    /// signed, both half widths)` [m].
    #[allow(clippy::type_complexity)]
    pub(crate) lanes: Option<&'a dyn Fn(&PerceivedCar, f64) -> (f64, f64)>,
}

impl GapFix<'_> {
    /// Both corrections off.
    #[cfg(test)]
    pub(crate) const OFF: GapFix<'static> = GapFix {
        delay_s: None,
        geom_ego_yaw: None,
        road_grid: false,
        paired_compression: false,
        foresee: false,
        ease: false,
        lanes: None,
    };

    /// Racecraft v2 (contract 3.5 E): the car's lane stays clear of the ego's for the next
    /// [`APART_S`], on the side it is on now.
    fn lanes_apart(&self, c: &PerceivedCar, margin: f64) -> bool {
        self.lanes.is_some_and(|lanes| {
            let (now, wide) = lanes(c, 0.0);
            let need = wide + margin;
            now.abs() >= need
                && (1..=APART_STEPS).all(|k| {
                    let at = lanes(c, APART_S * k as f64 / APART_STEPS as f64).0;
                    at * now.signum() >= need
                })
        })
    }

    /// Racecraft v2 (contract 3.5 E): the ego catches this car quickly and will not have the room to
    /// go past it when it gets there.
    fn meets(&self, c: &PerceivedCar, closing: f64, gap: f64) -> bool {
        closing > SOON_CLOSING_MPS
            && self.lanes.is_some_and(|lanes| {
                let t = gap.max(0.0) / closing;
                let (at, wide) = lanes(c, t);
                t < APART_S && at.abs() < wide + APART_M + MEET_CLOSING_S * closing
            })
    }

    /// Racecraft v2 (contract 3.5 E): the constant braking [m/s^2] that keeps the ego off this car
    /// while the two are in one lane, and what is expected of the car (telemetry). `None`: a car
    /// that has spun, stopped or left the track is braked for by its limit.
    #[allow(clippy::too_many_arguments)]
    fn need(
        &self,
        pred: Option<&PredictCtx<'_>>,
        c: &PerceivedCar,
        (c_b, gap): (&PerceivedCar, f64),
        seen: Option<&Expected>,
        v: f64,
        a_brake: f64,
        strict: bool,
    ) -> Option<(f64, (f64, f64, bool))> {
        use crate::predictive as p;
        let q = pred?;
        let v_c = c_b.s_dot.max(0.0);
        let decel = q.model.decel(c.id);
        // A normal car has been foreseen for its limit already (`seen`).
        if seen.is_none() && !q.model.is_forward(c.id) {
            return None;
        }
        let xc = if let Some((xc, _)) = seen {
            *xc
        } else {
            // It keeps its braking for a while, then its speed.
            std::array::from_fn(|k| {
                let t = k as f64 * p::PREDICT_STEP_S;
                let b = t.min(p::T_KEEP_BRAKING_S).min(v_c / decel.max(0.01));
                v_c * t - decel * b * (t - 0.5 * b)
            })
        };
        let beside: [bool; APART_STEPS + 1] = std::array::from_fn(|k| {
            self.lanes.is_some_and(|lanes| {
                let (at, wide) = lanes(c, APART_S * k as f64 / APART_STEPS as f64);
                at.abs() >= wide + apart_m(v - v_c)
            })
        });
        let blocked = |t: f64| {
            let k = t / APART_S * APART_STEPS as f64;
            !(beside[(k as usize).min(APART_STEPS)] && beside[(k.ceil() as usize).min(APART_STEPS)])
        };
        // Who brakes this hard may go on until it stands.
        let worst = strict || decel > p::RUNNING_DECEL_MPS2;
        let n = p::needed_decel(
            &xc, v_c, decel, gap, v, NEED_LAG_S, a_brake, worst, &blocked,
        );
        Some((n, (decel, v_c - (xc[6] - xc[5]) / 0.1, worst)))
    }

    /// `(c with the corrected ds, corrected bumper gap)` for the safety bound; `(c, gap)`
    /// unchanged when both are off. `v` is the perceived ego speed.
    pub(crate) fn apply(
        &self,
        ctx: &PathCtx<'_>,
        c: &PerceivedCar,
        v: f64,
        gap: f64,
    ) -> (PerceivedCar, f64) {
        if self.delay_s.is_none() && self.geom_ego_yaw.is_none() {
            return (*c, gap);
        }
        let ds = match self.delay_s {
            Some(d) => c.ds + (c.s_dot - v) * d,
            None => c.ds,
        };
        let (hl_c, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        let gap = match self.geom_ego_yaw {
            Some(psi) => {
                let (hl_e, _) =
                    projected_half_extents(ctx.ego_half_length, ctx.ego_half_width, psi);
                let s_mid = ctx.ego_s + 0.5 * ds;
                let kappa = centreline_curvature(ctx.track, s_mid);
                let t_mid = 0.5 * (ctx.ego_t + c.t);
                ds * (1.0 - kappa * t_mid) - hl_e - hl_c
            }
            None => ds - ctx.ego_half_length - hl_c,
        };
        (PerceivedCar { ds, ..*c }, gap)
    }
}

/// The centreline curvature at `s` [1/m] (left positive): the heading change of the track
/// tangent over `s +- 1 m`, divided by 2 m.
pub(crate) fn centreline_curvature(track: &Track, s: f64) -> f64 {
    use sim_math::DetMath;
    let heading = |x: f64| {
        let f = track.frame_at(track.wrap_s(x));
        (-f.tangent.z).datan2(f.tangent.x)
    };
    let dth = heading(s + 1.0) - heading(s - 1.0);
    let (sn, cs) = dth.dsin_cos();
    sn.datan2(cs) / 2.0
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

/// The ego's gap regulation law: the time gap `h`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GapLaw {
    /// Following time gap [s].
    pub h: f64,
}

impl GapLaw {
    /// `g_des = d0 + h v` [m].
    pub fn desired_gap(&self, v: f64) -> f64 {
        D0_M + self.h * v.max(0.0)
    }

    /// `v_G = v_c + k (g - g_des)` [m/s] (not clamped).
    pub fn speed(&self, lead: &Lead, v: f64) -> f64 {
        lead.speed + GAP_GAIN * (lead.gap - self.desired_gap(v))
    }
}

/// The Pressure time gap `0.20 + 0.20 (1 - aggression)` [s] (ADR-0012 §4: no floor).
pub(crate) fn pressure_time_gap(aggression: f64) -> f64 {
    PRESSURE_H_BASE_S + PRESSURE_H_SPAN_S * (1.0 - aggression.clamp(0.0, 1.0))
}

/// Qualifying overlap (Phase 5 A+B, B1): the nose this far past the other car's tail [m].
pub(crate) const Q_OVERLAP_M: f64 = 1.0;

/// Lateral gap kept to a car alongside, over the sum of the yaw-projected half widths [m]
/// (Phase 5 P5-A1 side clearance).
pub(crate) const SIDE_CLEARANCE_M: f64 = 0.6;
/// Longitudinal margin over the sum of the half lengths inside which a car is a lateral
/// keep-out [m].
pub(crate) const SIDE_KEEP_OUT_LONG_MARGIN_M: f64 = 2.0;
/// Look-ahead time of the side clearance to a car ahead that the ego closes on (Phase 5
/// Amendment 5 §2(i)) [s].
pub(crate) const T_SIDE_LOOK_S: f64 = 2.0;
/// Closing speed above which a car ahead enters the side clearance look-ahead [m/s].
pub(crate) const SIDE_LOOK_CLOSING_MPS: f64 = 0.5;

/// The ego's own body for the side clearance: half dimensions and the yaw relative to the
/// track axes (the width is yaw-projected exactly as the other car's is).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EgoBody {
    /// Half length [m].
    pub half_length: f64,
    /// Half width [m].
    pub half_width: f64,
    /// Body yaw relative to the track tangent [rad].
    pub yaw_rel: f64,
}

/// Side clearance (N6, the space obligation D4): clamps the ego's lateral target `t_target`
/// (track-local, [m]) so that it keeps `|t - t_other| >= Σ yaw-projected half widths +
/// SIDE_CLEARANCE_M` to every car in longitudinal overlap
/// (`|ds| < Σ half lengths + SIDE_KEEP_OUT_LONG_MARGIN_M`), always on the side the ego is
/// currently on (`ego_t >= t_other` is left). Left-side cars give a lower bound, right-side
/// cars an upper bound; if the two cross (squeezed between cars) the target is the
/// midpoint. A target that already satisfies every bound is returned unchanged
/// (bitwise), so it has no effect without overlapping cars.
///
/// The follower carries the obligation (Phase 5 Amendment 5 §2(i)): a car ahead
/// (`ds > 0`) that the ego closes on by more than [`SIDE_LOOK_CLOSING_MPS`] is also a keep-out
/// while `ds < Σ half lengths + SIDE_KEEP_OUT_LONG_MARGIN_M + closing * T_SIDE_LOOK_S`, but
/// only once the ego is laterally clear of it (`|ego_t - t_c| >= Σ projected half widths`);
/// a car directly in path is left to the longitudinal law. `ego_v` is the ego's speed along
/// the track [m/s].
///
/// The clamp only changes the *target*; the Planner starts an `OffsetPath` transition to it,
/// so the ego is never moved by a step.
#[cfg(test)]
pub(crate) fn side_clearance_target(
    cars: impl Iterator<Item = PerceivedCar>,
    ego: &EgoBody,
    ego_t: f64,
    ego_v: f64,
    t_target: f64,
) -> f64 {
    side_clearance_target_with_room(
        cars,
        ego,
        ego_t,
        ego_v,
        t_target,
        (f64::NEG_INFINITY, f64::INFINITY),
        &PairClearance::NONE,
    )
}

/// [`side_clearance_target`] with the room obligation (Phase 5 A+B, B2): `room = (lower, upper)`
/// are the track-local bounds of [`room_bound`] (`(-inf, +inf)` without an obligation, which is
/// bitwise [`side_clearance_target`]), merged with the keep-out bounds before the target is
/// clamped. The body-aware limit bound is applied by the caller afterwards and wins.
pub(crate) fn side_clearance_target_with_room(
    cars: impl Iterator<Item = PerceivedCar>,
    ego: &EgoBody,
    ego_t: f64,
    ego_v: f64,
    t_target: f64,
    room: (f64, f64),
    pair: &PairClearance,
) -> f64 {
    let (lower, upper) = side_clearance_bounds(cars, ego, ego_t, ego_v, room, pair);
    if t_target >= lower && t_target <= upper {
        return t_target;
    }
    if lower > upper {
        return 0.5 * (lower + upper);
    }
    t_target.clamp(lower, upper)
}

/// Keep the interval available to the steering controller. A collapsed
/// feasible interval is distinct from opponents on both sides leaving no room.
pub(crate) fn side_clearance_bounds(
    cars: impl Iterator<Item = PerceivedCar>,
    ego: &EgoBody,
    ego_t: f64,
    ego_v: f64,
    room: (f64, f64),
    pair: &PairClearance,
) -> (f64, f64) {
    let (ego_hl, ego_hw) = projected_half_extents(ego.half_length, ego.half_width, ego.yaw_rel);
    let mut lower = room.0;
    let mut upper = room.1;
    for c in cars {
        let (c_hl, c_hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        let keep_out = ego_hl + c_hl + SIDE_KEEP_OUT_LONG_MARGIN_M;
        let overlapping = c.ds.abs() < keep_out;
        let closing = ego_v - c.s_dot;
        let look_ahead = c.ds > 0.0
            && closing > SIDE_LOOK_CLOSING_MPS
            && c.ds < keep_out + closing * T_SIDE_LOOK_S
            && (ego_t - c.t).abs() >= ego_hw + c_hw;
        if !(overlapping || look_ahead) {
            continue;
        }
        // Inside an engagement pair the risk clearance applies (Amendment R1); every other car
        // keeps the full one.
        let required = ego_hw + c_hw + pair.for_car(c.id);
        if ego_t >= c.t {
            lower = lower.max(c.t + required);
        } else {
            upper = upper.min(c.t - required);
        }
    }
    (lower, upper)
}

/// A side request farther out than the shoulder cannot be fulfilled here.
/// Don't turn the pointwise hard limit into a lasting offset back INTO the
/// neighbouring car. Planner::clamp_target still clips every actual aim point.
pub(crate) fn reversed_by_limit(wanted: f64, side: f64, limited: f64) -> bool {
    (side - wanted) * (limited - wanted) < 0.0
}

/// The room obligation as bounds on the defender's track-local lateral target (B2): a qualified
/// attacker X on side `sigma` (`+1` left, `-1` right) holds the offset `q_x = t_X - t_ref(s_X)`;
/// the defender's offset `q = t - t_ref_ego` must satisfy `sigma (q_x - q) >= required`, so on the
/// left it is `t <= t_ref_ego + q_x - required` and on the right `t >= t_ref_ego + q_x +
/// required`. Returns `(lower, upper)`.
pub(crate) fn room_bound(sigma: f64, q_x: f64, t_ref_ego: f64, required: f64) -> (f64, f64) {
    if sigma > 0.0 {
        (f64::NEG_INFINITY, t_ref_ego + q_x - required)
    } else {
        (t_ref_ego + q_x + required, f64::INFINITY)
    }
}

/// The lead and the worst-case safety bound over the perceived cars (`cars` in any order):
/// every car is covered by `v_S` ([`WorstCase::ALL`]), the design before ADR-0012.
/// `v` is the ego's perceived speed, `a_brake_straight` the straight-line braking that
/// sets the horizon ([`assess_horizon`]).
#[cfg(test)]
pub(crate) fn assess(
    cars: impl Iterator<Item = PerceivedCar>,
    v: f64,
    a_brake: f64,
    a_brake_straight: f64,
    tau: f64,
    ctx: &PathCtx<'_>,
) -> Interaction {
    assess_with(
        cars,
        v,
        a_brake,
        a_brake_straight,
        tau,
        ctx,
        None,
        None,
        None,
    )
}

/// The cars of `cars` without the waived opponent of a Go attack (overtaking v3 G2): its predicted
/// in-path overlap, `v_P` and gap law are waived while no other car is touched.
pub(crate) fn without_waived(
    cars: impl Iterator<Item = PerceivedCar>,
    waived: Option<u32>,
) -> impl Iterator<Item = PerceivedCar> {
    cars.filter(move |c| waived != Some(c.id))
}

/// The engagement pair without the waived opponent (overtaking v3 G2): the pair gap law and the
/// mirror expectation are waived for it only.
pub(crate) fn pair_without_waived(pair: Option<PairReq>, waived: Option<u32>) -> Option<PairReq> {
    pair.filter(|p| waived != Some(p.opp_id))
}

/// [`assess`] with the predictive safety bound (ADR-0012): a normal car is bounded by the
/// expected-behaviour bound `v_P`, an anomalous one (or every car without `pred`) by `v_S`.
/// With a `conflict` request (and `pred`) the conflict bound `v_X` of the latched opponent
/// (which need not be in path: the ego is on the attack line) is also composed into `v_safe`
/// with `min`; without one nothing here differs from the call before the committed pass.
/// With a `pair` the latched opponent is expected to brake by the mirror braking model and kept
/// `d_pair` away (G1); no other car is affected.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn assess_with(
    cars: impl Iterator<Item = PerceivedCar>,
    v: f64,
    a_brake: f64,
    a_brake_straight: f64,
    tau: f64,
    ctx: &PathCtx<'_>,
    pred: Option<&PredictCtx<'_>>,
    conflict: Option<&ConflictReq>,
    pair: Option<&PairReq>,
) -> Interaction {
    assess_with_fix(
        cars,
        v,
        a_brake,
        a_brake_straight,
        tau,
        ctx,
        pred,
        conflict,
        pair,
        GapFix::OFF,
    )
}

/// Forecast the paired car's actual available headway when a third vehicle
/// fills its lane. This only caps the paired forecast, not the occupied-path
/// normal safety bound, and preserves the original pair reserve.
#[allow(clippy::too_many_arguments)]
fn paired_compression_bound(
    ctx: &PathCtx<'_>,
    pred: &PredictCtx<'_>,
    peer: &PerceivedCar,
    corrected: &PerceivedCar,
    gap: f64,
    v: f64,
    a_brake: f64,
    tau: f64,
    pair: PairExpect,
    candidates: &[PerceivedCar],
    ego_yaw: f64,
) -> Option<f64> {
    use crate::predictive::{
        expected_bound_xc, lead_trajectory_braking, D_PRED_M, PREDICT_STEPS, PREDICT_STEP_S,
        T_KEEP_BRAKING_S,
    };
    let response = tau.max(0.45);
    let hl_hw = |c: &PerceivedCar| projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
    let (nl, nw) = hl_hw(peer);
    let (_, ew) = projected_half_extents(ctx.ego_half_length, ctx.ego_half_width, ego_yaw);
    let padding = SIDE_CLEARANCE_M * 0.5;
    if peer.s_dot <= 0.0
        || v <= peer.s_dot
        || !(gap > 0.0 && gap < v * response)
        || ctx.release_predicted == Some(peer.id)
        || (peer.t - ctx.ego_t).abs() >= ew + nw - padding
        || (peer.t + peer.t_dot * response - ctx.predicted_ego_t(v * response)).abs()
            >= ew + nw - padding
    {
        return None;
    }

    // All positions, velocities, and model braking estimates are from
    // this ego's single fresh view. Lateral clearances are independent
    // of the nearest-vehicle name selected for the driver display.
    let upstream_brake = candidates
        .iter()
        .filter_map(|far| {
            if far.ds <= peer.ds
                || !(far.s_dot > 0.0 && far.s_dot < peer.s_dot)
                || pred.model.is_anomalous(far.id)
            {
                return None;
            }
            let (fl, fw) = hl_hw(far);
            let side = far.t - peer.t;
            let later = side + (far.t_dot - peer.t_dot) * response;
            if side.abs().max(later.abs()) >= nw + fw - padding {
                return None;
            }
            let mid = ctx.ego_s + (peer.ds + far.ds) * 0.5;
            let geometry = 1.0 - centreline_curvature(ctx.track, mid) * (peer.t + far.t) * 0.5;
            let headway = (far.ds - peer.ds) * geometry - nl - fl;
            let decel = pred.model.decel(far.id).clamp(0.0, a_brake);
            let end =
                headway - (peer.s_dot - far.s_dot) * response - 0.5 * decel * response * response;
            (headway > 0.0 && end < D_PRED_M).then_some(decel)
        })
        .max_by(f64::total_cmp)?;
    let measured = pred.model.decel(peer.id);
    let actual = measured.clamp(0.0, a_brake);
    let response_decel = actual.max(upstream_brake.min(LOOK_REF_DECEL_MPS2));
    let mode = LeadMode::Mirror { k_b: pair.k_b };
    let start = ctx.track.wrap_s(ctx.ego_s + corrected.ds);
    let stock = lead_trajectory_braking(
        pred,
        ctx.track,
        start,
        peer.s_dot,
        pred.model.pace(peer.id),
        mode,
        measured,
    );
    let mut constrained = stock;
    let mut s = 0.0;
    for k in 0..PREDICT_STEPS {
        let t = k as f64 * PREDICT_STEP_S;
        s += (peer.s_dot - actual * t.min(response) - response_decel * (t - response).max(0.0))
            .max(0.0)
            * PREDICT_STEP_S;
        constrained[k + 1] = if t < T_KEEP_BRAKING_S {
            stock[k + 1].min(s)
        } else {
            constrained[k] + (stock[k + 1] - stock[k]).max(0.0)
        };
    }
    Some(expected_bound_xc(
        pred,
        ctx.track,
        ctx.ego_s,
        &constrained,
        gap,
        a_brake,
        tau,
        pair.d_pair,
    ))
}

/// [`assess_with`] with the following-gap corrections `fix` of the safety bound ([`GapFix`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn assess_with_fix(
    cars: impl Iterator<Item = PerceivedCar>,
    v: f64,
    a_brake: f64,
    a_brake_straight: f64,
    tau: f64,
    ctx: &PathCtx<'_>,
    pred: Option<&PredictCtx<'_>>,
    conflict: Option<&ConflictReq>,
    pair: Option<&PairReq>,
    fix: GapFix<'_>,
) -> Interaction {
    let horizon = assess_horizon(v, tau, a_brake_straight);
    let mut out = Interaction::none(a_brake, tau);
    if pred.is_none() {
        out.worst_case = WorstCase::ALL;
    }
    let mut lead_ds = f64::INFINITY;
    let mut binding: Option<Binding> = None;
    // Racecraft v2: the hardest braking a car needs, and a car that is braked for by its limit.
    let mut need = (0.0, (0.0, 0.0, false));
    let mut by_limit = !fix.ease;
    let mut cars = cars;
    let paired_traffic: Vec<_> = if fix.paired_compression && pair.is_some() {
        cars.by_ref().collect()
    } else {
        Vec::new()
    };
    for c in paired_traffic.iter().copied().chain(cars) {
        if c.id < 64 && pred.is_some_and(|p| p.model.is_racing(c.id)) {
            out.racing |= 1 << c.id;
        }
        if let (Some(req), Some(p)) = (conflict, pred) {
            // The latched opponent of an armed committed pass, in path or not. A car that is
            // no longer ahead has nothing to conflict about (the waiver releases the bound).
            if c.id == req.opp_id && c.ds > 0.0 {
                let v_x = conflict_speed(
                    p,
                    ctx.track,
                    ctx.ego_s,
                    ctx.ego_half_length,
                    &c,
                    req.s_x,
                    v,
                    a_brake,
                    tau,
                    req.d_pred,
                    req.k_b,
                );
                out.v_x = out.v_x.min(v_x);
                by_limit |= v_x < v;
                if v_x < out.v_safe {
                    binding = None;
                    out.v_safe_car = Some(c.id);
                }
                out.v_safe = out.v_safe.min(v_x);
            }
        }
        if !(c.ds > 0.0 && c.ds <= horizon) {
            continue;
        }
        if pred.is_some_and(|p| !p.model.is_anomalous(c.id))
            && fix.lanes_apart(&c, apart_m(v - c.s_dot))
        {
            continue;
        }
        let (in_path, overlapping) = ctx.relation(&c);
        let braking_on_route = !in_path
            && !overlapping
            && fix.geom_ego_yaw.is_some()
            && pred.is_some_and(|p| ctx.braking_on_route(&c, p.model.decel(c.id), tau));
        let gap = ctx.bumper_gap(&c);
        let (c_b, gap_b) = fix.apply(ctx, &c, v, gap);
        // At a large closing speed the notional meeting point may predict a
        // clear lane, although the two occupied envelopes are about to meet
        // while a slower car is still braking. Retain a short safety-only
        // bound; do not turn a genuinely parallel pass into a following lead.
        let road_closure = fix.road_grid
            && fix.geom_ego_yaw.is_some_and(|ego_yaw| {
                let closing = v - c.s_dot;
                let (_, ew) =
                    projected_half_extents(ctx.ego_half_length, ctx.ego_half_width, ego_yaw);
                let (_, cw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let reach = ew + cw + IN_PATH_MARGIN_M;
                let dt = (gap_b.max(0.) / closing.max(1.)).min(0.35);
                let near = c.t - ctx.ego_t;
                let moved = c.t + c.t_dot * dt - ctx.predicted_ego_t(c.ds.min(v * dt));
                closing > 3.0
                    && gap_b < closing * 0.73
                    && near.abs() < reach
                    && moved.abs() < reach + 0.08
            });
        let meets = fix.meets(&c, v - c.s_dot, gap_b);
        if !(in_path || overlapping || braking_on_route || road_closure || meets) {
            continue;
        }
        let mut seen: Option<Expected> = None;
        let bound = match pred {
            Some(p) if !p.model.is_anomalous(c.id) => {
                let paired = pair.filter(|q| q.opp_id == c.id).map(|q| q.expect);
                out.mirror_pair |= paired.is_some();
                let (xc, d_req) =
                    crate::predictive::expected_trajectory(p, ctx.track, ctx.ego_s, &c_b, paired);
                let bound = crate::predictive::expected_bound_xc(
                    p, ctx.track, ctx.ego_s, &xc, gap_b, a_brake, tau, d_req,
                );
                seen = Some((xc, d_req));
                if fix.paired_compression && in_path && overlapping {
                    if let (Some(pair), Some(yaw)) = (paired, fix.geom_ego_yaw) {
                        if let Some(cap) = paired_compression_bound(
                            ctx,
                            p,
                            &c,
                            &c_b,
                            gap_b,
                            v,
                            a_brake,
                            tau,
                            pair,
                            &paired_traffic,
                            yaw,
                        ) {
                            bound.min(cap)
                        } else {
                            bound
                        }
                    } else {
                        bound
                    }
                } else {
                    bound
                }
            }
            _ => {
                out.worst_case.insert(c.id);
                safe_speed(c.s_dot, gap_b, v, a_brake, tau)
            }
        };
        // An in-path leader can brake on the very same swept route.
        // For a production car within one second and actually closing,
        // retain the braking bound too. Never apply it to a parallel pass.
        let compression = fix.road_grid
            && fix.geom_ego_yaw.is_some()
            && in_path
            && ctx.release_predicted != Some(c.id)
            && c.s_dot > 0.0
            && v - c.s_dot > 1.0
            && gap_b > 0.0
            && gap_b < v * crate::predictive::T_KEEP_BRAKING_S
            && (ctx.predicted_ego_t(c.ds) - c.t).abs() < ctx.ego_half_width + c.half_width
            && pred
                .is_some_and(|p| p.model.decel(c.id) > crate::predictive::OWN_BRAKING_DECEL_MPS2);
        let bound = if road_closure {
            let decel = pred.map_or(0., |p| p.model.decel(c.id)).clamp(0.0, 7.0);
            bound.min(safe_speed(
                (c.s_dot - decel * 0.32).max(0.),
                gap_b,
                v,
                a_brake,
                tau,
            ))
        } else if braking_on_route || compression {
            bound.min(safe_speed(c.s_dot, gap_b, v, a_brake, tau))
        } else {
            bound
        };
        let closing = v - c_b.s_dot;
        let soon = closing > SOON_CLOSING_MPS && gap_b * a_brake < closing * SOON_MPS;
        // Looks slow for a reason nobody can see, so it may brake at any moment: enough room is
        // kept for that, though less than by the limit.
        let (slow, queued) = pred.map_or((false, false), |p| p.model.slow_racing(c.id));
        let wary = fix.foresee
            && slow
            && closing > if queued { WARY_QUEUE_MPS } else { 0.0 }
            && v > safe_speed(
                c_b.s_dot * (a_brake / WARY_DECEL_MPS2.min(a_brake)).sqrt(),
                gap_b + D0_M - WARY_GAP_M,
                v,
                a_brake,
                WARY_TAU * tau,
            );
        if fix.foresee && (bound < v + 2.0 || soon || wary) {
            let strict = road_closure || braking_on_route || compression;
            out.need_soon |= soon;
            let got = fix.need(pred, &c, (&c_b, gap_b), seen.as_ref(), v, a_brake, strict);
            let got = got.map(|(n, f)| {
                if wary {
                    out.need_soon = true;
                    (n.max(0.5 * a_brake), f)
                } else {
                    (n, f)
                }
            });
            match got {
                Some(n) if n.0 > need.0 => need = n,
                Some(_) => {}
                None => {
                    by_limit = true;
                    out.fear = (-2.0, f64::from(c.id + 1), false);
                }
            }
        }
        if bound < out.v_safe {
            out.v_safe_car = Some(c.id);
            binding = fix.foresee.then(|| Binding {
                car: c_b,
                gap: gap_b,
                seen,
                strict: road_closure || braking_on_route || compression,
            });
        }
        out.v_safe = out.v_safe.min(bound);
        if in_path && (c.ds < lead_ds || (c.ds == lead_ds && out.lead.is_some_and(|l| c.id < l.id)))
        {
            lead_ds = c.ds;
            out.lead = Some(Lead {
                id: c.id,
                gap,
                ds: c.ds,
                speed: c.s_dot.max(0.0),
            });
        }
    }
    if fix.foresee {
        if !by_limit {
            (out.need, out.fear) = (Some(need.0), need.1);
        } else if !fix.ease {
            out.fear.0 = -1.0;
        }
        if let Some(b) = binding {
            b.look_ahead(&mut out, ctx, pred, v);
        }
    }
    out
}

/// What a normal car is expected to do ([`crate::predictive::expected_trajectory`]): its way, and the
/// gap kept to it.
type Expected = ([f64; crate::predictive::PREDICT_STEPS + 1], f64);

/// The car whose limit is the lowest, as that limit saw it (racecraft v2).
struct Binding {
    car: PerceivedCar,
    gap: f64,
    seen: Option<Expected>,
    /// The worst-case limit applies beside the expected one.
    strict: bool,
}

impl Binding {
    /// Contract 3.5 C2: the same limit 0.6 s from now, with the ego at its present speed and the
    /// other car on the trajectory its limit assumes; and the braking that is enough.
    fn look_ahead(
        &self,
        out: &mut Interaction,
        ctx: &PathCtx<'_>,
        pred: Option<&PredictCtx<'_>>,
        v: f64,
    ) {
        use crate::predictive as p;
        let later = p::LIFT_AHEAD_STEPS as f64 * p::PREDICT_STEP_S;
        let v_c = self.car.s_dot.max(0.0);
        let decel = pred.map_or(0.0, |q| q.model.decel(self.car.id));
        let (a, tau) = (out.a_brake, out.tau);
        out.v_ahead = match pred.zip(self.seen) {
            Some((q, (xc, d_req))) => {
                let (xc_later, x) = p::trajectory_later(&xc);
                let gap = self.gap + x - v * later;
                let ego_s = ctx.track.wrap_s(ctx.ego_s + v * later);
                let bound =
                    p::expected_bound_xc(q, ctx.track, ego_s, &xc_later, gap, a, tau, d_req);
                if self.strict {
                    let v_later = (xc_later[1] / p::PREDICT_STEP_S).min(v_c);
                    bound.min(safe_speed(v_later, gap, v, a, tau))
                } else {
                    bound
                }
            }
            None => {
                let v_later = (v_c - decel * later).max(0.0);
                let gap = self.gap + 0.5 * (v_c + v_later) * later - v * later;
                safe_speed(v_later, gap, v, a, tau)
            }
        };
    }
}

/// How far ahead two lanes are compared [s] (in steps), and the room between the bodies there [m].
const APART_S: f64 = 2.5;
const APART_STEPS: usize = 10;
const APART_M: f64 = 0.2;
const APART_CLOSING_S: f64 = 0.05;
/// A car is caught up with quickly from this closing speed on [m/s] when the time to it is below
/// this speed over the plan's braking [m/s]: 1 to 3.5 s, longer with weak brakes.
const SOON_CLOSING_MPS: f64 = 5.0;
const SOON_MPS: f64 = 30.0;
/// Room asked beside a car the ego is about to go past, for each m/s of closing [s].
const MEET_CLOSING_S: f64 = 0.03;
/// A slow car that races is taken to brake at up to this [m/s^2]; this gap [m] and this share of the
/// reaction are kept for it. In a queue it is slow for a reason, and only one caught up with faster
/// than this counts [m/s].
const WARY_DECEL_MPS2: f64 = 9.0;
const WARY_GAP_M: f64 = 1.0;
const WARY_TAU: f64 = 0.5;
const WARY_QUEUE_MPS: f64 = 4.0;
/// The pedal lag in the braking a car needs [s].
const NEED_LAG_S: f64 = 0.05;

/// The room asked between two lanes [m]: more for a car that is caught up with quickly.
fn apart_m(closing: f64) -> f64 {
    APART_M + APART_CLOSING_S * closing.max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_math::DetMath;
    use sim_track::load_track;
    use std::path::PathBuf;

    #[test]
    fn a_clipped_outward_request_is_not_an_instruction_to_turn_in() {
        for side in [-1., 1.] {
            // Tight exit: reference 6.01, offset 3.02. Hard clamp to
            // 7.05 is not an instruction to cut to offset 1.04.
            assert!(reversed_by_limit(9.03 * side, 9.19 * side, 7.05 * side));
            assert!(reversed_by_limit(8.6 * side, 8.9 * side, 6.9 * side));
            // A real request toward the open lane must still be applied.
            assert!(!reversed_by_limit(9.03 * side, 5.41 * side, 5.41 * side));
            assert!(!reversed_by_limit(9.03 * side, 8.91 * side, 7.05 * side));
            assert!(!reversed_by_limit(5.0 * side, 8.9 * side, 6.9 * side));
            assert!(!reversed_by_limit(5.0 * side, 4.0 * side, 4.0 * side));
            assert!(!reversed_by_limit(5.0 * side, 5.0 * side, 4.0 * side));
        }
    }

    #[test]
    fn already_braking_traffic_can_need_the_requested_brake_before_the_predictive_cap() {
        // Aligned approach, SI units. The selected lead is braking hard
        // while the free profile and expected safe speed still allow pace.
        let mut i = Interaction::none(17.26, 0.35);
        let lead = Lead {
            id: 4,
            gap: 35.66,
            ds: 40.51,
            speed: 61.05,
        };
        i.v_safe_car = Some(lead.id);
        i.v_safe = 71.20;
        let speed = 63.88;
        assert!(speed < i.v_safe);
        assert!(!i.coast_exhausts_gap(lead, speed, 15.55));
        assert!(i.closing_before_response(lead, speed, 15.55));
        // A normal lift still suffices with room or modest closure.
        assert!(!i.closing_before_response(Lead { gap: 90.0, ..lead }, speed, 15.55));
        assert!(!i.closing_before_response(lead, 61.9, 15.55));
        assert!(!i.closing_before_response(lead, 60.0, 15.55));
        assert!(!i.closing_before_response(lead, speed, 0.0));
        assert!(!i.closing_before_response(lead, speed, LOOK_REF_DECEL_MPS2));
        // Overlap and stationary hazards keep their own existing policies.
        assert!(!i.closing_before_response(Lead { gap: 0.0, ..lead }, speed, 15.55));
        assert!(!i.closing_before_response(Lead { speed: 0.0, ..lead }, speed, 15.55));
        i.v_safe_car = Some(lead.id + 1);
        assert!(!i.closing_before_response(lead, speed, 15.55));
        i.v_safe_car = None;
        assert!(!i.closing_before_response(lead, speed, 15.55));
    }

    #[test]
    fn ordinary_lifts_stay_soft_unless_a_braking_lead_uses_up_the_gap() {
        let i = Interaction::none(8.5, 0.35);
        let lead = Lead {
            id: 4,
            gap: 6.0,
            ds: 10.5,
            speed: 28.0,
        };
        assert!(i.coast_exhausts_gap(lead, 34.0, 7.0));
        assert!(!i.coast_exhausts_gap(Lead { gap: 30.0, ..lead }, 34.0, 7.0));
        assert!(!i.coast_exhausts_gap(lead, 27.0, 7.0));
        assert!(!i.coast_exhausts_gap(lead, 34.0, 0.0));
        let stopped = Lead {
            speed: 0.0,
            gap: D0_M + 8.0,
            ..lead
        };
        assert!(i.coast_exhausts_gap(stopped, 10.0, 7.0));
        assert!(!Interaction::none(8.5, 0.0).coast_exhausts_gap(stopped, 10.0, 7.0));
    }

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

    /// Ego at `ego_t` with speed `v`, planning the line `planned`; no offset path.
    fn run_at(
        cars: &[PerceivedCar],
        planned: &dyn Fn(f64) -> f64,
        ego_t: f64,
        v: f64,
    ) -> Interaction {
        let track = track();
        let ctx = PathCtx {
            track: &track,
            ego_s: 1000.0,
            ego_t,
            ego_speed: v,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t: planned,
            line_t: planned,
            transition_len: &|_| 5.0,
            release_predicted: None,
        };
        assess(cars.iter().copied(), v, 8.0, 8.0, 0.4, &ctx)
    }

    #[test]
    fn braking_on_a_bend_checks_the_near_route_without_claiming_an_adjacent_lane() {
        let track = track();
        let path = |s: f64| ((s - 1000.0) * 0.2).clamp(0.0, 7.0);
        let mut ctx = PathCtx {
            track: &track,
            ego_s: 1000.0,
            ego_t: 0.0,
            ego_speed: 65.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t: &path,
            line_t: &|_| 0.0,
            transition_len: &|_| 5.0,
            release_predicted: None,
        };
        let lead = car(19, 19.0, 3.8, 60.0);
        assert_eq!(ctx.relation(&lead), (false, false));
        assert!(ctx.braking_on_route(&lead, 12.0, 0.43));
        assert!(!ctx.braking_on_route(&lead, 0.0, 0.43));
        for other in [
            car(19, 19.0, 6.5, 60.0),
            car(19, 19.0, 3.8, 65.0),
            car(19, -2.0, 0.0, 60.0),
            car(19, 45.0, 4.0, 60.0),
        ] {
            assert!(!ctx.braking_on_route(&other, 12.0, 0.43));
        }
        ctx.release_predicted = Some(19);
        assert!(!ctx.braking_on_route(&lead, 12.0, 0.43));
    }

    fn ego_body() -> EgoBody {
        EgoBody {
            half_length: EGO_HL,
            half_width: EGO_HW,
            yaw_rel: 0.0,
        }
    }

    /// Required lateral distance to a straight, same-size car: 0.95 + 0.95 + 0.6.
    const REQUIRED_M: f64 = 2.5;

    #[test]
    fn side_clearance_stops_a_defender_turning_in_on_a_car_alongside() {
        // The attacker is alongside on the right (t = -3), the defender at t = 0 wants to move
        // to t = -2 (towards it): the target stays on its own side, 2.5 m off the attacker.
        let attacker = car(1, 0.0, -3.0, 50.0);
        let t = side_clearance_target([attacker].into_iter(), &ego_body(), 0.0, 50.0, -2.0);
        assert!((t - (-3.0 + REQUIRED_M)).abs() < 1e-12, "{t}");
        // A target already clear of it is left alone, bitwise.
        let clear = -0.4;
        let t = side_clearance_target([attacker].into_iter(), &ego_body(), 0.0, 50.0, clear);
        assert_eq!(t.to_bits(), clear.to_bits());
    }

    #[test]
    fn side_clearance_stops_an_attacker_squeezing_the_defender() {
        // The attacker (ego, t = -3) is on the right of the defender at t = 0 and wants to
        // move in to t = -1: it stays 2.5 m to the right.
        let defender = car(2, 1.0, 0.0, 50.0);
        let t = side_clearance_target([defender].into_iter(), &ego_body(), -3.0, 50.0, -1.0);
        assert!((t - (0.0 - REQUIRED_M)).abs() < 1e-12, "{t}");
        // On the left of the defender the clamp is the mirror image.
        let t = side_clearance_target([defender].into_iter(), &ego_body(), 3.0, 50.0, 1.0);
        assert!((t - REQUIRED_M).abs() < 1e-12, "{t}");
    }

    #[test]
    fn side_clearance_has_no_effect_without_longitudinal_overlap() {
        // Σ half lengths + 2 m = 6.8 m: a car 6.8 m or more away is no keep-out.
        for ds in [6.8, 30.0, -6.8, -30.0] {
            let other = car(1, ds, -0.5, 50.0);
            for target in [-0.7, 0.0, 1.3] {
                let t = side_clearance_target([other].into_iter(), &ego_body(), 0.0, 50.0, target);
                assert_eq!(t.to_bits(), target.to_bits(), "ds {ds} target {target}");
            }
        }
        // Just inside the keep-out it applies (a car behind counts as well).
        let other = car(1, -6.7, -0.5, 50.0);
        let t = side_clearance_target([other].into_iter(), &ego_body(), 0.0, 50.0, -0.7);
        assert!((t - (-0.5 + REQUIRED_M)).abs() < 1e-12, "{t}");
        // No car at all.
        let t = side_clearance_target(std::iter::empty(), &ego_body(), 0.0, 50.0, 0.123);
        assert_eq!(t.to_bits(), 0.123_f64.to_bits());
    }

    #[test]
    fn side_clearance_looks_ahead_at_a_car_the_ego_closes_on_once_laterally_clear() {
        // Amendment 5 §2(i). A car 12 m ahead at t = -3, the ego at t = 0 closing at 5 m/s:
        // 12 < 6.8 + 5 * 2 = 16.8 and |0 - (-3)| >= 1.9, so the ego may not move onto it.
        let ahead = car(1, 12.0, -3.0, 45.0);
        let t = side_clearance_target([ahead].into_iter(), &ego_body(), 0.0, 50.0, -2.0);
        assert!((t - (-3.0 + REQUIRED_M)).abs() < 1e-12, "{t}");
        // Beyond the look-ahead (closing 2 m/s: 6.8 + 4 = 10.8 < 12): no effect, bitwise.
        let slow = car(1, 12.0, -3.0, 48.0);
        let t = side_clearance_target([slow].into_iter(), &ego_body(), 0.0, 50.0, -2.0);
        assert_eq!(t.to_bits(), (-2.0_f64).to_bits());
        // Closing at or below 0.5 m/s: no look-ahead.
        let level = car(1, 7.0, -3.0, 49.5);
        let t = side_clearance_target([level].into_iter(), &ego_body(), 0.0, 50.0, -2.0);
        assert_eq!(t.to_bits(), (-2.0_f64).to_bits());
        // A car behind is never looked ahead at.
        let behind = car(1, -12.0, -3.0, 40.0);
        let t = side_clearance_target([behind].into_iter(), &ego_body(), 0.0, 50.0, -2.0);
        assert_eq!(t.to_bits(), (-2.0_f64).to_bits());
    }

    #[test]
    fn a_follower_directly_in_path_is_not_pushed_sideways() {
        // Negative case of Amendment 5 §2(i): the lead 10 m ahead overlaps the ego laterally
        // (|0.5 - 0| < 1.9), closing 5 m/s. It is left to the longitudinal law.
        let lead = car(1, 10.0, 0.5, 45.0);
        for target in [-1.0, 0.0, 0.5, 1.0] {
            let t = side_clearance_target([lead].into_iter(), &ego_body(), 0.0, 50.0, target);
            assert_eq!(t.to_bits(), target.to_bits(), "target {target}");
        }
    }

    #[test]
    fn side_clearance_projects_both_widths_by_the_yaw() {
        let mut other = car(1, 0.0, -4.0, 50.0);
        other.yaw_rel = 0.5;
        let ego = EgoBody {
            yaw_rel: -0.3,
            ..ego_body()
        };
        let (_, hw_o) = projected_half_extents(other.half_length, other.half_width, 0.5);
        let (_, hw_e) = projected_half_extents(EGO_HL, EGO_HW, -0.3);
        assert!(hw_o > 0.95 && hw_e > 0.95);
        let t = side_clearance_target([other].into_iter(), &ego, 0.0, 50.0, -3.0);
        assert!(
            (t - (-4.0 + hw_o + hw_e + SIDE_CLEARANCE_M)).abs() < 1e-12,
            "{t}"
        );
    }

    #[test]
    fn side_clearance_between_two_cars_centres_when_the_bounds_cross() {
        // Cars at t = +3 and t = -3 alongside leave the corridor [-0.5, 0.5].
        let left = car(1, 0.0, 3.0, 50.0);
        let right = car(2, 0.0, -3.0, 50.0);
        // Ego at 0.2 is left of the right car (lower bound -0.5) and right of the left car
        // (upper bound 0.5): both satisfied by 0.0, so a target of 0.0 is unchanged.
        let t = side_clearance_target([left, right].into_iter(), &ego_body(), 0.2, 50.0, 0.0);
        assert_eq!(t.to_bits(), 0.0_f64.to_bits());
        // Squeezed (cars at +1.5 and -1.5): lower 1.0 > upper -1.0 -> midpoint.
        let left = car(1, 0.0, 1.5, 50.0);
        let right = car(2, 0.0, -1.5, 50.0);
        let t = side_clearance_target([left, right].into_iter(), &ego_body(), 0.0, 50.0, 0.7);
        assert_eq!(t, 0.0);
    }

    fn run(cars: &[PerceivedCar], planned: &dyn Fn(f64) -> f64, v: f64) -> Interaction {
        // The ego is already on its planned line at the car's station.
        run_at(cars, planned, planned(1000.0), v)
    }

    #[test]
    fn in_path_boundary_is_the_summed_half_widths_plus_the_entry_clearance() {
        let edge = EGO_HW + 0.95 + IN_PATH_MARGIN_M;
        let lead = |t: f64| run(&[car(1, 20.0, t, 0.0)], &|_| 0.0, 30.0).lead.is_some();
        assert!(lead(edge - 1e-9));
        assert!(!lead(edge));
        assert!(lead(-(edge - 1e-9)));
        // The planned lateral position moves the window.
        let planned = |t: f64| run(&[car(1, 20.0, t, 0.0)], &|_| 3.0, 30.0).lead.is_some();
        assert!(planned(3.0));
        assert!(!planned(0.0));
    }

    #[test]
    fn grid_columns_are_not_in_path_of_each_other() {
        // Slots at +-2.117 m, cars 1.9 m wide: 4.23 m apart, the ego on its own column
        // converging to the line (t_plan = 0) over 50 m.
        let track = track();
        for (ego_t, car_t) in [(-2.117, 2.117), (2.117, -2.117)] {
            for ds in [8.0, 16.0, 30.0] {
                let ctx = PathCtx {
                    track: &track,
                    ego_s: 1000.0,
                    ego_t,
                    ego_speed: 0.0,
                    ego_half_length: EGO_HL,
                    ego_half_width: EGO_HW,
                    planned_t: &|_| 0.0,
                    line_t: &|_| 0.0,
                    transition_len: &|_| 50.0,
                    release_predicted: None,
                };
                let out = assess(
                    std::iter::once(car(1, ds, car_t, 0.0)),
                    0.0,
                    8.0,
                    8.0,
                    0.4,
                    &ctx,
                );
                assert_eq!(out.lead, None, "ego_t {ego_t} ds {ds}");
                assert_eq!(out.v_safe, f64::INFINITY);
            }
        }
    }

    #[test]
    fn a_converging_car_with_closure_is_in_path() {
        // The car drifts towards the ego's line at 1 m/s and the ego closes at 20 m/s:
        // after 1 s the car has moved 1 m.
        let mut c = car(1, 20.0, 2.6, 10.0);
        c.t_dot = -1.0;
        assert!(run(&[c], &|_| 0.0, 30.0).lead.is_some());
        // Without the drift it is clear (2.6 > 0.95 + 0.95 + 0.3).
        let mut still = c;
        still.t_dot = 0.0;
        assert_eq!(run(&[still], &|_| 0.0, 30.0).lead, None);
        // The extrapolation is clamped at 1 m.
        let mut far = car(1, 20.0, 3.4, 10.0);
        far.t_dot = -50.0;
        assert_eq!(run(&[far], &|_| 0.0, 30.0).lead, None, "3.4 - 1.0 > 2.2");
    }

    #[test]
    fn physical_overlap_always_bounds_the_speed() {
        // The ego plans a line far to the left and the car drifts away, so the
        // prediction clears it, yet it overlaps the ego's current interval.
        let mut c = car(1, 6.0, 0.0, 0.0);
        c.t_dot = 3.0;
        let out = run_at(&[c], &|_| 6.0, 0.0, 10.0);
        assert!(
            out.v_safe.is_finite(),
            "an overlapping car bounds the speed"
        );
        assert_eq!(out.lead, None, "but it is not the gap-regulation lead");
        // Clear of both the prediction and the current interval: nothing.
        let clear = car(2, 6.0, -4.0, 0.0);
        assert_eq!(run_at(&[clear], &|_| 6.0, 0.0, 10.0).v_safe, f64::INFINITY);
    }

    #[test]
    fn an_active_offset_path_is_exact() {
        let track = track();
        let c = car(1, 30.0, 0.0, 0.0);
        let ctx = PathCtx {
            track: &track,
            ego_s: 1000.0,
            ego_t: 3.0,
            ego_speed: 40.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t: &|_| 3.0,
            line_t: &|_| 0.0,
            transition_len: &|_| 1e9,
            release_predicted: None,
        };
        let out = assess(std::iter::once(c), 40.0, 8.0, 8.0, 0.4, &ctx);
        assert_eq!(out.lead, None);
        // The same plan without the offset flag converges slowly and is not exact:
        // here the ego starts on the car's line and 1e9 m of convergence keeps it there.
        let ctx = PathCtx { ego_t: 0.0, ..ctx };
        let out = assess(std::iter::once(c), 40.0, 8.0, 8.0, 0.4, &ctx);
        assert!(out.lead.is_some());
    }

    fn offset_ctx<'a>(
        track: &'a Track,
        ego_t: f64,
        planned_t: &'a dyn Fn(f64) -> f64,
        transition_len: &'a dyn Fn(f64) -> f64,
    ) -> PathCtx<'a> {
        PathCtx {
            track,
            ego_s: 1000.0,
            ego_t,
            ego_speed: 0.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t,
            line_t: &|_| 0.0,
            transition_len,
            release_predicted: None,
        }
    }

    /// Contract 3.5 E1: only a car whose lane stays clear on its present side, with more room the
    /// faster it is caught up with, sets no limit.
    #[test]
    fn a_car_in_a_lane_of_its_own_is_one_that_stays_there() {
        let c = car(1, 20.0, 3.0, 30.0);
        let apart = |at: &dyn Fn(f64) -> f64, closing: f64| {
            let lanes = |_: &PerceivedCar, t: f64| (at(t), 1.9);
            GapFix {
                lanes: Some(&lanes),
                ..GapFix::OFF
            }
            .lanes_apart(&c, apart_m(closing))
        };
        assert!(apart(&|_| 2.2, 0.0));
        assert!(apart(&|_| -2.2, 0.0), "either side");
        assert!(!apart(&|_| 2.0, 0.0), "too narrow");
        assert!(!apart(&|_| 2.2, 10.0), "too narrow for this closing speed");
        assert!(apart(&|_| 2.7, 10.0));
        assert!(!apart(&|t| 3.0 - 0.5 * t, 0.0), "comes across");
        assert!(
            !apart(&|t| if t < 1.0 { 3.0 } else { -3.0 }, 0.0),
            "crosses the path"
        );
        assert!(
            !GapFix::OFF.lanes_apart(&c, 0.0),
            "without the switch every car counts"
        );
    }

    /// Safety bound contract C-d1/C-d2: off is bitwise the perceived car and gap; the delay
    /// correction moves ds by the relative motion over the delay; the geometry correction is
    /// the mid-line arc less both projected half lengths, and a yawed ego is longer on the axis.
    #[test]
    fn the_following_gap_corrections() {
        let track = track();
        let zero = |_: f64| 0.0;
        let ctx = offset_ctx(&track, 0.0, &zero, &zero);
        let c = car(1, 20.0, 1.5, 30.0);
        let gap = ctx.bumper_gap(&c);
        let (c0, g0) = GapFix::OFF.apply(&ctx, &c, 40.0, gap);
        assert_eq!(
            (c0.ds.to_bits(), g0.to_bits()),
            (c.ds.to_bits(), gap.to_bits())
        );
        // Closing at 10 m/s over 0.2 s: 2 m nearer.
        let dr = GapFix {
            delay_s: Some(0.2),
            ..GapFix::OFF
        };
        let (c1, g1) = dr.apply(&ctx, &c, 40.0, gap);
        assert!(
            (c1.ds - 18.0).abs() < 1e-12 && (g1 - (gap - 2.0)).abs() < 1e-12,
            "{c1:?} {g1}"
        );
        // Geometry: the formula, and a yawed ego takes more of the gap.
        let geom = |psi: f64| {
            GapFix {
                geom_ego_yaw: Some(psi),
                ..GapFix::OFF
            }
            .apply(&ctx, &c, 40.0, gap)
            .1
        };
        let kappa = centreline_curvature(&track, 1000.0 + 10.0);
        let want = 20.0 * (1.0 - kappa * 0.75) - EGO_HL - 2.4;
        assert!((geom(0.0) - want).abs() < 1e-9, "{} {want}", geom(0.0));
        assert!(geom(0.1) < geom(0.0));
        // Both: the delay-corrected ds goes into the geometry.
        let both = GapFix {
            delay_s: Some(0.2),
            geom_ego_yaw: Some(0.0),
            ..GapFix::OFF
        };
        let (c2, g2) = both.apply(&ctx, &c, 40.0, gap);
        let kappa2 = centreline_curvature(&track, 1000.0 + 9.0);
        assert!((c2.ds - 18.0).abs() < 1e-12);
        assert!(
            (g2 - (18.0 * (1.0 - kappa2 * 0.75) - EGO_HL - 2.4)).abs() < 1e-9,
            "{g2}"
        );
    }

    /// The heading-change curvature is left positive like the track's own signed curvature, and
    /// matches it on the bends (where the centreline tangent field is smooth).
    #[test]
    fn centreline_curvature_is_left_positive() {
        let track = track();
        let (mut agree, mut total, mut close) = (0, 0, 0);
        let mut s = 0.0;
        while s < track.length() {
            let k = centreline_curvature(&track, s);
            let r = track.frame_at(track.wrap_s(s)).curvature;
            if r.abs() > 5e-3 {
                total += 1;
                agree += usize::from(k.signum() == r.signum());
                close += usize::from((k - r).abs() < 0.2 * r.abs());
            }
            s += 10.0;
        }
        eprintln!("curvature sign {agree}/{total}, within 20 % {close}/{total}");
        assert!(
            total > 10 && agree == total && close * 10 >= total * 9,
            "{agree} {close}/{total}"
        );
    }

    /// Ruling 2026-10-28: on the path the prediction is the path value, bitwise.
    #[test]
    fn prediction_on_the_path_is_bitwise_the_path_value() {
        let track = track();
        let planned = |s: f64| 0.37 + 0.013 * (s - 1000.0) + 1e-3 * (s * 0.1).dsin();
        let len = |d: f64| 20.0 + 3.0 * d;
        let ego_t = planned(1000.0);
        let ctx = offset_ctx(&track, ego_t, &planned, &len);
        for ds in [-3.0, 0.0, 0.5, 4.72, 17.0, 60.0, 400.0] {
            let want = planned(track.wrap_s(1000.0 + ds));
            assert_eq!(ctx.predicted_ego_t(ds).to_bits(), want.to_bits(), "ds {ds}");
        }
    }

    /// Off the path the tracking error decays linearly over the transition length.
    #[test]
    fn prediction_off_the_path_decays_to_the_path() {
        let track = track();
        let planned = |_s: f64| 0.4;
        let len = |_d: f64| 35.0;
        let ctx = offset_ctx(&track, -2.52, &planned, &len);
        assert!((ctx.predicted_ego_t(0.0) - -2.52).abs() < 1e-12);
        assert!((ctx.predicted_ego_t(17.5) - (0.4 - 2.92 * 0.5)).abs() < 1e-12);
        assert_eq!(ctx.predicted_ego_t(35.0), 0.4);
        assert_eq!(ctx.predicted_ego_t(200.0), 0.4);
        // Monotone toward the path.
        let mut prev = f64::NEG_INFINITY;
        for i in 0..=40 {
            let t = ctx.predicted_ego_t(i as f64);
            assert!(t >= prev);
            prev = t;
        }
        // A zero transition length means no remaining error ahead of the ego.
        let zero = |_d: f64| 0.0;
        let ctx = offset_ctx(&track, -2.52, &planned, &zero);
        assert_eq!(ctx.predicted_ego_t(1.0), 0.4);
    }

    /// Race-start geometry: P2 sits 2.1 m off a fresh side-clearance path and the pole
    /// car is 4.7 m ahead and 2.3 m to the left of the track centre. The ego is not
    /// there yet, so the pole car is not in its path (the path alone would say it is).
    #[test]
    fn a_pole_car_is_not_in_path_while_the_ego_is_still_off_the_new_path() {
        let track = track();
        let planned = |s: f64| -0.40 + 0.13 * (s - 1000.0);
        let len = |_d: f64| 35.5;
        let pole = car(0, 4.72, 2.31, 0.0);
        let ctx = offset_ctx(&track, -2.52, &planned, &len);
        assert!(!ctx.relation(&pole).0);
        // Same geometry with the ego on the path: the old behaviour (in path).
        let on = offset_ctx(&track, -0.40, &planned, &len);
        assert!(on.relation(&pole).0);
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
        assert!(run(&[probe], &|_| 0.0, 30.0).lead.is_some());
        probe.t = edge + 1e-9;
        assert!(run(&[probe], &|_| 0.0, 30.0).lead.is_none());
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
        // A line that moves the ego one car width plus margin to the side, with the ego
        // already there: released.
        let pulled_out = run(&cars, &|_| 3.0, 40.0);
        assert_eq!(pulled_out.lead, None);
        assert_eq!(pulled_out.v_safe, f64::INFINITY);
        // A line that passes through the car's station in transit still counts it.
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
        let law = GapLaw { h: 0.6 };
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
    }

    #[test]
    fn pressure_time_gap_follows_aggression_without_a_reaction_floor() {
        assert!((pressure_time_gap(0.0) - 0.40).abs() < 1e-12);
        assert!((pressure_time_gap(1.0) - 0.20).abs() < 1e-12);
        assert!((pressure_time_gap(0.5) - 0.30).abs() < 1e-12);
        // Clamped to aggression 0..1. The `tau + 0.1` floor is gone (ADR-0012 section 4):
        // the time gap no longer depends on the reaction lag at all.
        assert!((pressure_time_gap(5.0) - 0.20).abs() < 1e-12);
        assert!((pressure_time_gap(-3.0) - 0.40).abs() < 1e-12);
    }

    /// N2: the horizon is the longer of the look-ahead and the straight-line stopping
    /// distance `d0 + v tau + v^2 / (2 a_b,straight)`, at most 750 m.
    #[test]
    fn assess_horizon_covers_the_stopping_distance() {
        let (v, tau) = (60.0, 0.4);
        // Strong brakes: the look-ahead (470 m) is the longer one.
        let strong = 8.0;
        assert!(D0_M + v * tau + v * v / (2.0 * strong) < look_ahead(v));
        assert_eq!(assess_horizon(v, tau, strong), look_ahead(v));
        // Weak brakes: exactly the stopping distance.
        let weak = 3.5;
        let stop = D0_M + v * tau + v * v / (2.0 * weak);
        assert!(stop > look_ahead(v));
        assert_eq!(assess_horizon(v, tau, weak).to_bits(), stop.to_bits());
        // Capped at 750 m.
        assert_eq!(assess_horizon(90.0, tau, weak), 750.0);
        // A standstill keeps the minimum look-ahead.
        assert_eq!(assess_horizon(0.0, tau, weak), 50.0);
    }

    /// N2: a closing car between the look-ahead and the stopping distance is seen only
    /// when the braking is weak enough for the stopping distance to reach it.
    #[test]
    fn assess_sees_a_car_inside_the_stopping_distance_beyond_the_look_ahead() {
        let track = track();
        let ctx = PathCtx {
            track: &track,
            ego_s: 1000.0,
            ego_t: 0.0,
            ego_speed: 60.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t: &|_| 0.0,
            line_t: &|_| 0.0,
            transition_len: &|_| 5.0,
            release_predicted: None,
        };
        let stopped = car(1, 500.0, 0.0, 0.0);
        assert!(500.0 > look_ahead(60.0));
        let weak = assess(std::iter::once(stopped), 60.0, 3.5, 3.5, 0.4, &ctx);
        assert!(weak.lead.is_some() && weak.v_safe.is_finite());
        let strong = assess(std::iter::once(stopped), 60.0, 8.0, 8.0, 0.4, &ctx);
        assert_eq!(strong.lead, None);
    }

    /// N4: one lateral predictor. The drift is clamped to +-1 m and 2 s, and the hold
    /// clearance is the entry clearance plus the hysteresis.
    #[test]
    fn the_drift_is_clamped_and_the_hold_margin_adds_hysteresis() {
        let mut c = car(1, 80.0, 0.0, 0.0);
        c.t_dot = -50.0;
        assert_eq!(predicted_drift(&c, 40.0), -PREDICT_DRIFT_MAX_M);
        c.t_dot = 0.2; // dt = 80 / 40 = 2 s (the cap)
        assert!((predicted_drift(&c, 40.0) - 0.4).abs() < 1e-12);
        c.ds = -5.0; // behind: no extrapolation
        assert_eq!(predicted_drift(&c, 40.0), 0.0);

        let track = track();
        let ctx = PathCtx {
            track: &track,
            ego_s: 1000.0,
            ego_t: 0.0,
            ego_speed: 40.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t: &|_| 0.0,
            line_t: &|_| 0.0,
            transition_len: &|_| 5.0,
            release_predicted: None,
        };
        let edge = EGO_HW + 0.95 + IN_PATH_MARGIN_M;
        let between = car(1, 60.0, edge + 0.5 * HOLD_EXTRA_MARGIN_M, 0.0);
        assert_eq!(ctx.relation(&between), (false, false), "outside the entry");
        assert_eq!(
            ctx.relation_with_margin(&between, IN_PATH_MARGIN_M + HOLD_EXTRA_MARGIN_M),
            // Phase 6C strategy section 17.1: 55 m (bumper) ahead at 40 m/s is not about
            // to be reached, so the current overlap no longer counts; the hysteresis acts
            // on the predicted relation, as before.
            (true, false),
            "inside the hold clearance"
        );
        let outside = car(1, 60.0, edge + 1.5 * HOLD_EXTRA_MARGIN_M, 0.0);
        assert_eq!(
            ctx.relation_with_margin(&outside, IN_PATH_MARGIN_M + HOLD_EXTRA_MARGIN_M),
            (false, false)
        );
    }

    /// The line of the M1 and M3 tests: t = 0 to s = 1020, then 4 m right by s = 1060
    /// (the sixth acceptance's races 4, 6 and 8).
    fn swing(s: f64) -> f64 {
        -4.0 * ((s - 1020.0) / 40.0).clamp(0.0, 1.0)
    }

    /// Phase 6C strategy section 17 (M1): a slower car is judged where the ego reaches it.
    /// The ego is on an offset path that swings 4 m right; the racing line is straight, so
    /// the car's own prediction is the old one. A car 20 m ahead at 30 m/s, 4 m right, is
    /// clear of the path at its current station. The ego, at 50 m/s, reaches it 1 s later
    /// at s = 1050, where the path is 3 m right: 1 m from the car.
    #[test]
    fn a_slower_car_is_judged_where_the_ego_reaches_it() {
        let track = track();
        let ctx = PathCtx {
            track: &track,
            ego_s: 1000.0,
            ego_t: 0.0,
            ego_speed: 50.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t: &swing,
            line_t: &|_| 0.0,
            transition_len: &|_| 5.0,
            release_predicted: None,
        };
        let slower = car(1, 20.0, -4.0, 30.0);
        assert_eq!(
            ctx.relation(&slower),
            (true, false),
            "in path where the ego meets it"
        );
        let out = assess(std::iter::once(slower), 50.0, 8.0, 8.0, 0.4, &ctx);
        assert_eq!(out.lead.map(|l| l.id), Some(1));
        // Negative: a car 4.5 m left is clear there too.
        let parallel = car(2, 20.0, 4.5, 30.0);
        assert_eq!(ctx.relation(&parallel), (false, false));
        // A stopped car is judged at its own station, as before.
        let stopped = car(3, 20.0, -4.0, 0.0);
        assert_eq!(ctx.relation(&stopped), (false, false));
    }

    /// Phase 6C strategy section 17 (M2): without an offset path, an ego on its line is
    /// predicted on the line, bitwise, not cutting the line's curve over a transition
    /// length.
    #[test]
    fn an_ego_on_its_line_is_predicted_on_it_without_an_offset_path() {
        let track = track();
        let planned = |s: f64| 0.37 + 0.013 * (s - 1000.0) + 1e-3 * (s * 0.1).dsin();
        let len = |d: f64| 20.0 + 3.0 * d;
        let ctx = PathCtx {
            ..offset_ctx(&track, planned(1000.0), &planned, &len)
        };
        for ds in [0.0, 0.5, 4.72, 17.0, 60.0, 400.0] {
            let want = planned(track.wrap_s(1000.0 + ds));
            assert_eq!(ctx.predicted_ego_t(ds).to_bits(), want.to_bits(), "ds {ds}");
        }
    }

    /// Phase 6C strategy section 17 (M3): the other car follows the racing line, and its
    /// deviation extrapolates from its own rate. The ego follows the swinging line at
    /// 50 m/s. A car 30 m ahead (s = 1030, line 1 m right) at 30 m/s:
    /// * holding t = -4 (`t_dot = 0`) while the line swings onto it: in path where the ego
    ///   meets it (s = 1075, line 4 m right);
    /// * keeping 4 m left of the line (`t_dot` = the line's rate, fixture 5's yielder):
    ///   predicted 4 m left of the line there, so clear.
    #[test]
    fn a_car_beside_a_moving_line_is_predicted_from_its_rate_away_from_the_line() {
        let track = track();
        let ctx = PathCtx {
            track: &track,
            ego_s: 1000.0,
            ego_t: 0.0,
            ego_speed: 50.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t: &swing,
            line_t: &swing,
            transition_len: &|_| 5.0,
            release_predicted: None,
        };
        let holding = car(1, 30.0, -4.0, 30.0);
        assert_eq!(ctx.relation(&holding), (true, false), "a car holding its t");
        let keeping = PerceivedCar {
            t: swing(1030.0) + 4.0,
            t_dot: -0.1 * 30.0,
            ..car(2, 30.0, 0.0, 30.0)
        };
        assert_eq!(
            ctx.relation(&keeping),
            (false, false),
            "a car keeping its offset"
        );
        // Its prediction is the line 4 m left at the meeting station, to rounding.
        let t_c = ctx.predicted_car_t(&keeping, 1.5, 75.0);
        assert!((t_c - (swing(1075.0) + 4.0)).abs() < 1e-9, "{t_c}");
        // A straight racing line gives the old clamp(t_dot dt, +-1 m), bitwise.
        let straight = PathCtx {
            line_t: &|_| 0.5,
            ..ctx
        };
        let drifting = PerceivedCar {
            t_dot: 0.7,
            ..car(3, 30.0, -2.0, 30.0)
        };
        let old = drifting.t + predicted_drift(&drifting, 50.0);
        assert_eq!(
            straight.predicted_car_t(&drifting, 1.5, 75.0).to_bits(),
            old.to_bits()
        );
    }

    /// Phase 6C strategy section 17.1 (6B T10, tick 102842): a slower car 26 m ahead that
    /// is inside the reach now but clear where the ego meets it is not overlapping: the
    /// ego reaches it in about 0.85 s. The same car 6 m ahead (bumper 1.2 m) still is.
    #[test]
    fn the_current_overlap_counts_only_for_a_car_about_to_be_reached() {
        let track = track();
        let ctx = PathCtx {
            track: &track,
            ego_s: 1000.0,
            ego_t: -0.4,
            ego_speed: 55.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t: &|_| 0.0,
            line_t: &|_| 0.0,
            transition_len: &|_| 5.0,
            release_predicted: None,
        };
        let ahead = car(1, 26.0, -2.5, 30.0);
        assert_eq!(
            ctx.relation(&ahead),
            (false, false),
            "clear where they meet"
        );
        let near = car(2, 6.0, -2.5, 30.0);
        assert_eq!(ctx.relation(&near).1, true, "about to be reached");
    }

    /// Overtaking v2 contract section 2 (N1/N2; 6B T12 tick 102620 of the eighth acceptance):
    /// the ego is 1.7 m right of a line that sweeps 2 m right over the next 40 m, and a slower
    /// car is 13.9 m (centre) ahead, 0.38 m to its left, closing at 8 m/s. The point prediction
    /// sends the ego back to its line and the car along it, so they part; but the bodies
    /// overlap laterally now, so the car is a speed constraint (the lead stays the predicted
    /// in-path car, `physical_overlap_always_bounds_the_speed`).
    #[test]
    fn a_car_physically_overlapping_ahead_always_bounds_the_speed() {
        let track = track();
        let line = |s: f64| 1.7 - 2.0 * ((s - 1000.0) / 40.0).clamp(0.0, 1.0);
        let ctx = PathCtx {
            track: &track,
            ego_s: 1000.0,
            ego_t: -0.07,
            ego_speed: 40.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            planned_t: &line,
            line_t: &line,
            transition_len: &|_| 30.0,
            release_predicted: None,
        };
        let ahead = PerceivedCar {
            t_dot: -0.4,
            ..car(1, 13.9, 0.31, 32.0)
        };
        assert_eq!(ctx.relation(&ahead).1, true, "overlapping laterally now");
        let out = assess(std::iter::once(ahead), 40.0, 8.0, 8.0, 0.4, &ctx);
        assert!(
            out.v_safe.is_finite(),
            "the car directly ahead bounds the speed"
        );
        assert_eq!(out.v_safe_car, Some(1));
        // 6B R2 tick 208100: both cars on a straight line at the hairpin entry, 0.3 m apart,
        // 21 m (centre) ahead, the line turning 4 m left over the next 60 m.
        let hairpin = |s: f64| -6.0 + 4.0 * ((s - 1020.0) / 60.0).clamp(0.0, 1.0);
        let r2 = PathCtx {
            ego_t: -6.32,
            ego_speed: 29.7,
            planned_t: &hairpin,
            line_t: &hairpin,
            ..ctx
        };
        let braking = PerceivedCar {
            t_dot: 0.9,
            ..car(2, 21.2, -6.64, 21.4)
        };
        assert_eq!(
            r2.relation(&braking).1,
            true,
            "the hairpin case overlaps too"
        );
        // The negative (T10's geometry, 2.1 m apart) is the section 17.1 test above.
    }

    #[test]
    fn look_ahead_is_clamped() {
        assert_eq!(look_ahead(0.0), 50.0);
        assert_eq!(look_ahead(1000.0), 750.0);
        assert!((look_ahead(40.0) - (40.0 * 40.0 / 8.0 + 20.0)).abs() < 1e-12);
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
