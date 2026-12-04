//! Overtaking v3 G2 (`docs/overtaking-v3-g2.md`): the prediction of who owns the corner.
//!
//! `M` is how far the attacker's front axle is past the opponent's mirror (positive: past it),
//! the quantity of `m_now` in the engagement machine. [`ownership_prediction`] steps both cars
//! along the track in 0.1 s steps ([`PREDICT_STEP_S`]), longitudinally only, until the first of
//! them reaches the apex `s_a` of the braking zone ahead, at most [`OWN_HORIZON_S`]:
//!
//! * the **opponent** from its perceived `s`, `s_dot` and pace `p_c`, braking by the mirror braking
//!   model at the factor [`K_C`] (the middle of the planner's range), or at its measured
//!   deceleration for a second once it is seen braking ([`mirror_trajectory_long`]); laterally on
//!   the reference line plus its present shift;
//! * the **ego** from its perceived `s` and speed, its own pace scale and its own plan on its own
//!   path (the Planner's braking look-ahead, replayed): [`OwnPlan::Normal`] at the planning decel
//!   (skill factor and the attack's late-braking factor, as the Planner has them), [`OwnPlan::Dive`]
//!   at the Planner's late-braking cap (the deliverable decel at skill 1.0).
//!
//! `m_meet` is `M` at the first step at which the two paths, at their own stations, are closer than
//! the bodies and the side clearance while the cars are longitudinally near; `m_apex` is `M` when
//! the first car reaches `s_a`. Nothing here keeps state, draws a random number or writes a vehicle
//! state; the decisions that use it live in [`crate::engagement`].

use crate::attack::{braking_ahead, in_braking_zone, SCAN_STEP_M};
use crate::controller::deliverable_brake_decel;
use crate::engagement::{COMPLETE_MARGIN_M, MIRROR_MINUS_AXLE_M};
use crate::interaction::SIDE_CLEARANCE_M;
use crate::lateral::LateralPath;
use crate::perception::PerceivedCar;
use crate::planner::{braking_horizon, clamp_target, A_BRAKE_FLOOR};
use crate::predictive::{mirror_trajectory_long, PredictCtx, PREDICT_STEP_S};
use crate::traffic_gate::projected_half_extents;
use sim_line::Corridor;
use sim_math::clamp;
use sim_track::Track;

/// The mirror braking factor the attacker expects of the opponent: the middle of the Planner's
/// range (0.8-1.0).
pub const K_C: f64 = 0.9;
/// Longest time the prediction looks ahead [s].
pub const OWN_HORIZON_S: f64 = 10.0;
/// Steps over the horizon.
const OWN_STEPS: usize = (OWN_HORIZON_S / PREDICT_STEP_S + 0.5) as usize;
/// The standard deviation of the prediction error of the Dive plan at the apex [m] (the P row,
/// `docs/overtaking-v3-g2-result.md`); the Go threshold is `(1 - r) OWN_SIGMA_M`.
pub const OWN_SIGMA_M: f64 = 0.8;
/// Ego evaluations are repeated at most every this many ticks; in between the last is held.
pub const OWN_EVAL_TICKS: u64 = 6;
/// Point of no return: the attacker braking as hard as it can from now still has the meet at or
/// above this `M` [m] (it can no longer be behind).
#[allow(dead_code)]
pub const PNR_M: f64 = -1.0;
/// Planner scan step [m] (the planner's `HORIZON_STEP_M`).
const PLAN_STEP_M: f64 = 5.0;
/// Utilisation of the lateral budget on the offset path (the planner's `A_LAT_PATH_UTIL`).
const A_LAT_PATH_UTIL: f64 = 0.95;

/// The result of one prediction [m]: `M` at the meet and at the apex.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ownership {
    /// `M` at the first step at which the paths meet (`m_apex` when they never do before `s_a`).
    pub m_meet: f64,
    /// `M` when the first car reaches the apex.
    pub m_apex: f64,
}

impl Ownership {
    /// Both at least `threshold`.
    pub fn at_least(&self, threshold: f64) -> bool {
        self.m_meet >= threshold && self.m_apex >= threshold
    }
}

/// The latest predictions of an attack (telemetry; the decisions read them too).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnTelemetry {
    /// Decision tick of the evaluation.
    pub tick: u64,
    /// The opponent predicted.
    pub opponent: u32,
    /// `M` at the meet and the apex for the Normal plan.
    pub normal: Option<Ownership>,
    /// The same for the Dive plan.
    pub dive: Option<Ownership>,
    /// The same braking as hard as the car can from now (the point-of-no-return predicate).
    pub full: Option<Ownership>,
}

/// The ego's plan in the prediction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnPlan {
    /// Braking at the planning decel (skill factor and the late-braking factor of the attack).
    Normal,
    /// Braking at the Planner's late-braking cap: the deliverable decel at skill 1.0.
    Dive,
    /// Braking as hard as the car can from now on (the point-of-no-return predicate).
    Full,
}

/// What the ego's plan needs from its driver (numbers the Planner derives from the model).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OwnEgo {
    /// `model.braking_skill` (the trail-brake derate of the deliverable decel).
    pub braking_skill: f64,
    /// The Planner's planning skill factor (`lerp(0.8, 1, braking_skill)` less the tyre saving).
    pub skill_plan: f64,
    /// `min(corner margin, pace scale)`: the free target as a fraction of the profile.
    pub speed_scale: f64,
    /// Flat out where the car is power-limited (the F1 switch): the scale is 1.0 there.
    pub flat_out: bool,
    /// The late-braking factor of the Normal plan inside an attack (`1 + 0.05 r`).
    pub late_factor: f64,
}

/// Everything one prediction reads.
pub(crate) struct OwnInput<'a> {
    pub track: &'a Track,
    pub corridor: &'a Corridor,
    pub pred: &'a PredictCtx<'a>,
    pub ego: OwnEgo,
    /// The ego's perceived station and speed.
    pub ego_s: f64,
    pub ego_v: f64,
    pub ego_half_length: f64,
    pub ego_half_width: f64,
    /// The ego's lateral path (offset from the reference line), if any.
    pub path: Option<&'a LateralPath>,
    pub opp: &'a PerceivedCar,
}

/// Distance from `s` to the apex of the braking zone the car is in or approaches: the first
/// station at which the reference speed stops decreasing (the lowest speed of the zone). `None`
/// without a braking zone in a lap.
pub(crate) fn apex_distance(
    track: &Track,
    profile: &sim_line::SpeedProfile,
    s: f64,
) -> Option<f64> {
    if in_braking_zone(track, profile, s) {
        let limit = 2 * (track.length() / SCAN_STEP_M).ceil() as usize;
        let mut e = 1usize;
        while e < limit && in_braking_zone(track, profile, s + e as f64 * SCAN_STEP_M) {
            e += 1;
        }
        Some(e as f64 * SCAN_STEP_M)
    } else {
        braking_ahead(track, profile, s).end
    }
}

/// The ego's braking onset (G2 step 2): the first tick at which the next braking point is within
/// one reaction time of travel, or the car is in the zone.
pub(crate) fn at_braking_onset(
    track: &Track,
    profile: &sim_line::SpeedProfile,
    s: f64,
    v: f64,
    reaction_time: f64,
) -> bool {
    let a = braking_ahead(track, profile, s);
    a.in_zone || a.start.is_some_and(|d| d <= v.max(0.0) * reaction_time)
}

/// The ego's longitudinal replay: the Planner's free target and braking look-ahead along the
/// ego's own path, at the speed `v` after `x` metres.
struct EgoLong<'a> {
    inp: &'a OwnInput<'a>,
    plan: OwnPlan,
}

impl EgoLong<'_> {
    fn kappa_path(&self, s: f64) -> f64 {
        let i = self.inp;
        match i.path {
            Some(p) => p.kappa_path(i.track, i.pred.trajectory, s),
            None => i.pred.trajectory.curvature_at(s),
        }
    }

    /// The deliverable decel at skill 1.0 now (the brake capacity and the cap of the dive).
    fn a_cap(&self, v: f64, s: f64) -> f64 {
        deliverable_brake_decel(self.inp.pred.envelope, v, self.kappa_path(s), 1.0, 1.0)
    }

    /// The Planner's target speed at the station `s` (wrapped) for the speed `v`: the free
    /// target `min(v_cap, v_cap scale)` and the braking look-ahead `v_horizon`.
    fn target(&self, s: f64, v: f64) -> f64 {
        let i = self.inp;
        let (track, env, traj, profile) = (i.track, i.pred.envelope, i.pred.trajectory, i.pred.profile);
        let v_cap = profile.v_at(s);
        let scale = if i.ego.flat_out
            && traj.curvature_at(s).abs() < crate::attack::KAPPA_STRAIGHT
            && !in_braking_zone(track, profile, s)
        {
            1.0
        } else {
            i.ego.speed_scale
        };
        let v_free = v_cap * scale;
        let skill = i.ego.skill_plan;
        let bs = i.ego.braking_skill;
        let a_ref = (deliverable_brake_decel(env, v, 0.0, bs, 1.0) * skill).max(A_BRAKE_FLOOR);
        let horizon = braking_horizon(v, a_ref);
        // Late braking: `Some(f)` scales the planning decel and caps it at the deliverable now.
        let late = match self.plan {
            OwnPlan::Normal => {
                (i.ego.late_factor != 1.0).then_some(i.ego.late_factor)
            }
            OwnPlan::Dive => Some(1.0 / skill),
            OwnPlan::Full => None,
        };
        let a_deliv = late.map(|_| self.a_cap(v, s));
        let mut v_horizon = v_cap;
        let mut a_min = a_ref;
        let mut d = PLAN_STEP_M;
        while d <= horizon {
            let s_i = track.wrap_s(s + d);
            let v_prof = profile.v_at(s_i);
            let kappa_path_i = self.kappa_path(s_i);
            let kappa_ref_i = traj.curvature_at(s_i);
            let v_i = if i.path.is_some() && kappa_path_i.abs() > kappa_ref_i.abs() {
                v_prof.min(
                    (A_LAT_PATH_UTIL * env.max_lat_accel(v_prof, 0.0, 1.0, 1.0)
                        / kappa_path_i.abs())
                    .sqrt(),
                )
            } else {
                v_prof
            };
            let kappa_i = if i.path.is_some() { kappa_path_i } else { kappa_ref_i };
            let a_i = (deliverable_brake_decel(env, v_i, kappa_i, bs, 1.0) * skill)
                .max(A_BRAKE_FLOOR);
            if a_i < a_min {
                a_min = a_i;
            }
            let a_plan = match (late, a_deliv) {
                (Some(f), Some(cap)) => (a_min * f).min(cap),
                _ => a_min,
            };
            let reachable = (v_i * v_i + 2.0 * a_plan * d).sqrt();
            if reachable < v_horizon {
                v_horizon = reachable;
            }
            d += PLAN_STEP_M;
        }
        v_free.min(v_horizon)
    }

    /// The trajectory `x[k]` over `steps` steps from the station `s0` at the speed `v0`.
    fn trajectory(&self, s0: f64, v0: f64, steps: usize) -> Vec<f64> {
        let i = self.inp;
        let mut x = vec![0.0; steps + 1];
        let mut v = v0.max(0.0);
        for k in 0..steps {
            let s = i.track.wrap_s(s0 + x[k]);
            let a_brake = self.a_cap(v, s);
            let v_t = match self.plan {
                OwnPlan::Full => 0.0,
                _ => self.target(s, v),
            };
            if v_t < v {
                v = v_t.max(v - a_brake * PREDICT_STEP_S).max(0.0);
            } else {
                let a_acc = i
                    .pred
                    .envelope
                    .drive_accel(v, 0.0, 1.0, i.pred.trajectory.curvature_at(s))
                    .max(0.0);
                v = v_t.min(v + a_acc * PREDICT_STEP_S);
            }
            x[k + 1] = x[k] + v * PREDICT_STEP_S;
        }
        x
    }
}

/// `M` at the apex and at the meet for the ego's `plan` (module documentation). `None` when the
/// opponent is anomalous or not ahead, the apex is not found, or the horizon passes first.
pub(crate) fn ownership_prediction(inp: &OwnInput<'_>, plan: OwnPlan) -> Option<Ownership> {
    let (track, pred) = (inp.track, inp.pred);
    let opp = inp.opp;
    if pred.model.is_anomalous(opp.id) || !(opp.ds > 0.0) {
        return None;
    }
    let ego_s = track.wrap_s(inp.ego_s);
    let d_apex_ego = apex_distance(track, pred.profile, ego_s)?;
    let d_apex_opp = d_apex_ego - opp.ds;
    let s_opp = track.wrap_s(ego_s + opp.ds);

    let x_ego = EgoLong { inp, plan }.trajectory(ego_s, inp.ego_v, OWN_STEPS);
    let x_opp = mirror_trajectory_long(
        pred,
        track,
        s_opp,
        opp.s_dot,
        pred.model.pace(opp.id),
        K_C,
        pred.model.decel(opp.id),
        OWN_STEPS,
    );

    let (opp_hl, opp_hw) = projected_half_extents(opp.half_length, opp.half_width, opp.yaw_rel);
    let sum_hl = inp.ego_half_length + opp_hl;
    let thr = inp.ego_half_length - opp_hl + MIRROR_MINUS_AXLE_M;
    let t_shift = opp.t - pred.trajectory.t_at(s_opp);
    let reach = inp.ego_half_width + opp_hw + SIDE_CLEARANCE_M;
    let m_at = |k: usize| thr - (opp.ds + x_opp[k] - x_ego[k]);
    let meets = |k: usize| {
        let ds = opp.ds + x_opp[k] - x_ego[k];
        if ds.abs() >= sum_hl + COMPLETE_MARGIN_M {
            return false;
        }
        let s_e = track.wrap_s(ego_s + x_ego[k]);
        let s_o = track.wrap_s(s_opp + x_opp[k]);
        let dt = inp.path.map_or(0.0, |p| p.dt(track, s_e));
        let t_e = clamp_target(
            inp.corridor,
            Some(inp.ego_half_width),
            s_e,
            pred.trajectory.t_at(s_e) + dt,
        );
        let t_o = inp
            .corridor
            .clamp_limits(s_o, pred.trajectory.t_at(s_o) + t_shift);
        (t_e - t_o).abs() < reach
    };

    let mut m_meet: Option<f64> = None;
    for k in 0..=OWN_STEPS {
        // The first car at the apex: interpolate inside the step.
        let ego_there = x_ego[k] >= d_apex_ego;
        let opp_there = x_opp[k] >= d_apex_opp;
        if ego_there || opp_there {
            let m_apex = if k == 0 {
                m_at(0)
            } else {
                let frac = |x0: f64, x1: f64, d: f64| {
                    if x1 >= d && x1 > x0 {
                        clamp((d - x0) / (x1 - x0), 0.0, 1.0)
                    } else if x1 >= d {
                        0.0
                    } else {
                        f64::INFINITY
                    }
                };
                let f = frac(x_ego[k - 1], x_ego[k], d_apex_ego)
                    .min(frac(x_opp[k - 1], x_opp[k], d_apex_opp));
                let f = if f.is_finite() { f } else { 1.0 };
                m_at(k - 1) + f * (m_at(k) - m_at(k - 1))
            };
            if m_meet.is_none() && meets(k) {
                m_meet = Some(m_at(k));
            }
            return Some(Ownership {
                m_meet: m_meet.unwrap_or(m_apex),
                m_apex,
            });
        }
        if m_meet.is_none() && meets(k) {
            m_meet = Some(m_at(k));
        }
    }
    None
}

/// The three predictions of one state (`tick` and `opponent` for the record).
pub(crate) fn evaluate(inp: &OwnInput<'_>, tick: u64) -> OwnTelemetry {
    OwnTelemetry {
        tick,
        opponent: inp.opp.id,
        normal: ownership_prediction(inp, OwnPlan::Normal),
        dive: ownership_prediction(inp, OwnPlan::Dive),
        full: ownership_prediction(inp, OwnPlan::Full),
    }
}

#[cfg(test)]
mod tests;
