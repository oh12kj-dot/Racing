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
//!   at the zone's baked limit factor times the deliverable decel (Amendment 2: the Planner's
//!   `mistake_brake_scale` path, no cap).
//!
//! `m_meet` is `M` at the first step at which the two paths, at their own stations, are closer than
//! the bodies and the side clearance while the cars are longitudinally near; `m_apex` is `M` when
//! the first car reaches `s_a`. Nothing here keeps state, draws a random number or writes a vehicle
//! state; the decisions that use it live in [`crate::engagement`].

use crate::attack::{braking_ahead, braking_zone_key, corner_ahead, decreasing, in_braking_zone, SCAN_STEP_M};
use crate::controller::deliverable_brake_decel;
use crate::dive_limits::DiveLimits;
use crate::engagement::{
    COMPLETE_MARGIN_M, HEAVY_DROP_MPS, MIRROR_MINUS_AXLE_M, SETUP_CENTRE_GAP_MAX_M, T_SETUP_S,
};
use crate::interaction::SIDE_CLEARANCE_M;
use crate::lateral::LateralPath;
use crate::perception::PerceivedCar;
use crate::planner::{braking_horizon, clamp_target, OffsetPath, A_BRAKE_FLOOR};
use crate::predictive::{mirror_trajectory_long, mirror_trajectory_long_terms, MirrorTerms, PredictCtx, OWN_SCAN_STEP_M, PREDICT_STEP_S};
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
pub(crate) const OWN_STEPS: usize = (OWN_HORIZON_S / PREDICT_STEP_S + 0.5) as usize;
/// [`OWN_STEPS`] for the cover's window-time comparison.
pub(crate) const OWN_STEPS_PUB: usize = OWN_STEPS;
/// Apex speed [m/s] above which the prediction needs no correction (Amendment 1 of
/// `docs/overtaking-v3-g2.md`).
pub const OWN_CORR_V_REF_MPS: f64 = 30.0;
/// Bias of the predicted `M` per m/s of apex speed below [`OWN_CORR_V_REF_MPS`], Normal plan [m per m/s]
/// (the P row, `docs/overtaking-v3-g2-result.md`: the attacker drives faster than its plan in the
/// slowest part of a corner; the foundation's tracking defect, removed by S5).
pub const OWN_BIAS_NORMAL: f64 = 0.34;
/// The same for the Dive plan (0.54 with the Dive at the deliverable; refitted to 0.47 with the Dive at the
/// zone's baked limit, Amendment 2: the hairpin median was +1.11 m).
pub const OWN_BIAS_DIVE: f64 = 0.47;
/// Standard deviation of the corrected prediction at a fast apex [m].
pub const OWN_SIGMA_BASE_M: f64 = 2.1;
/// Growth of that standard deviation per m/s of apex speed below [`OWN_CORR_V_REF_MPS`] [m per m/s].
pub const OWN_SIGMA_SLOPE: f64 = 0.24;

/// Correction added to the predicted `M` (`m_meet` and `m_apex`) for the apex speed `v_a`:
/// `b_plan max(0, 30 - v_a)`. `Full` (braking as hard as it can) takes the Normal slope (not
/// fitted separately; the smaller of the two).
pub fn own_correction_m(plan: OwnPlan, v_a: f64) -> f64 {
    let b = match plan {
        OwnPlan::Dive => OWN_BIAS_DIVE,
        OwnPlan::Normal | OwnPlan::Full => OWN_BIAS_NORMAL,
    };
    b * (OWN_CORR_V_REF_MPS - v_a).max(0.0)
}

/// Amendment 4b: the slow part of a zone (the reference speed below [`OWN_CORR_V_REF_MPS`]),
/// contiguous before the apex and at most [`SLOW_PART_MAX_M`] long, measured from the ego.
struct SlowPart {
    /// Distance from the ego to the start of the slow part (negative: already in it) [m].
    start: f64,
    /// Distance from the ego to the apex [m].
    apex: f64,
}

/// The longest slow part counted before an apex [m].
const SLOW_PART_MAX_M: f64 = 400.0;

impl SlowPart {
    fn new(track: &Track, profile: &sim_line::SpeedProfile, ego_s: f64, d_apex: f64) -> Self {
        let mut back = 0.0;
        while back < SLOW_PART_MAX_M
            && profile.v_at(track.wrap_s(ego_s + d_apex - back - 1.0)) < OWN_CORR_V_REF_MPS
        {
            back += 1.0;
        }
        Self { start: d_apex - back, apex: d_apex }
    }

    /// The share of the slow part between the ego now and `x` metres ahead (0 to 1; 1 with no slow part).
    fn fraction(&self, x: f64) -> f64 {
        let total = self.apex - self.start;
        if total <= 0.0 {
            return 1.0;
        }
        let covered = x.min(self.apex) - self.start.max(0.0);
        clamp(covered / total, 0.0, 1.0)
    }
}

/// The standard deviation of the corrected prediction at an apex of speed `v_a` [m]
/// (`2.1 + 0.24 max(0, 30 - v_a)`); the Go threshold is `(1 - r) sigma`.
pub fn own_sigma_m(v_a: f64) -> f64 {
    OWN_SIGMA_BASE_M + OWN_SIGMA_SLOPE * (OWN_CORR_V_REF_MPS - v_a).max(0.0)
}
/// Amendment 3 of `docs/overtaking-v3-g2.md`: the set-up offset leaves this much more than `reach`
/// (the half widths and the side clearance) between the attacker's path and the lead's [m].
pub const OFFSET_CLEAR_EXTRA_M: f64 = 0.3;
/// Ego evaluations are repeated at most every this many ticks; in between the last is held.
pub const OWN_EVAL_TICKS: u64 = 6;
/// Contract MM1 (`docs/overtaking-inventory.md` Z): with the switch on, the attacker's meet needs
/// the two paths this much closer than `reach`; a graze of `reach` is not a conflict.
pub const MEET_MARGIN_M: f64 = 0.4;
/// Point of no return: the attacker braking as hard as it can from now still has the meet at or
/// above this `M` [m] (it can no longer be behind).
#[allow(dead_code)]
pub const PNR_M: f64 = -1.0;
/// Utilisation of the lateral budget on the offset path (the planner's `A_LAT_PATH_UTIL`).
const A_LAT_PATH_UTIL: f64 = 0.95;

/// The result of one prediction [m]: `M` at the meet and at the apex.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ownership {
    /// `M` at the first step at which the paths meet (`m_apex` when they never do before `s_a`).
    pub m_meet: f64,
    /// `M` when the first car reaches the apex.
    pub m_apex: f64,
    /// The standard deviation of the prediction at this apex [m] ([`own_sigma_m`]).
    pub sigma: f64,
    /// Amendment 3: the paths were already closer than `reach` at the first step inside the window
    /// (`offset_insufficient`): the attacker is in the opponent's path when it closes in, so the
    /// corner is not owned by its offset whatever `M` says. `m_meet` is `M` at that step.
    pub entry_in_path: bool,
    /// Telemetry only (no decision reads it): where the meet was found.
    /// Telemetry of the meet search.
    pub dbg: MeetDbg,
}

/// Telemetry of the meet search of one prediction (`docs/overtaking-inventory.md` Y). Contract MJ1
/// (Z2, switch off by default) reads `k_meet` and `k_apex` for its jump guard.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeetDbg {
    /// First step inside the longitudinal window (`-1`: never before the apex).
    pub k_entry: i32,
    /// The meet step (`-1`: none, `m_meet` is `m_apex`).
    pub k_meet: i32,
    /// The apex step.
    pub k_apex: i32,
    /// Separation of the two paths at the meet step and `reach` [m].
    pub sep: f64,
    /// `reach` [m].
    pub reach: f64,
    /// Ego and opponent travel to the meet step [m].
    pub x_ego: f64,
    /// Opponent travel to the meet step [m].
    pub x_opp: f64,
    /// Predicted lateral positions at the meet step [m] and whether the ego's was moved by the
    /// corridor clamp (more than 1 cm).
    pub t_e: f64,
    /// Opponent lateral position at the meet step [m].
    pub t_o: f64,
    /// Whether the corridor clamp moved the ego's position.
    pub clamped: bool,
    /// The ego's planned travel over the first step [m] (`PREDICT_STEP_S`).
    pub x1: f64,
    /// Contract DI1-B: the ego's (wrapped) station at `k_entry` [m] (`-1.0` without an entry).
    pub s_entry: f64,
    /// Telemetry only (T3 review): the predicted travel of the ego and the opponent at the steps
    /// [`DBG_STEPS`] [m] (`NaN` beyond the horizon).
    pub xe_k: [f64; 5],
    /// See [`MeetDbg::xe_k`].
    pub xo_k: [f64; 5],
    /// Telemetry only: the opponent prediction's terms per step ([`MirrorTerms`]).
    pub terms: MirrorTerms,
    /// Telemetry only (contract OK2'): [`MeetDbg::xo_k`] from the raw perceived state: off, (a'),
    /// (b), both.
    pub xo_fix: [[f64; 5]; 4],
    /// Telemetry only (contract OK2'): the (a') shift of the opponent's station [m].
    pub ext_dds: f64,
    /// Telemetry only (contract OK2'): the raw perceived `ds` of the opponent [m].
    pub ds_raw: f64,
}

/// The steps of [`MeetDbg::xe_k`] (0.1 s each).
pub const DBG_STEPS: [usize; 5] = [3, 6, 10, 15, 20];

impl Ownership {
    /// Both at least `threshold`, and the paths not already in conflict at the window's entry.
    pub fn at_least(&self, threshold: f64) -> bool {
        !self.entry_in_path && self.m_meet >= threshold && self.m_apex >= threshold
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
    /// Telemetry only (give-up counterfactual, [`OwnInput::cf_telemetry`]): the Normal and Dive
    /// predictions with (b) pace 1.0, then with (v) the speed-only extrapolation, then with the
    /// hindsight travel ([`OwnInput::hindsight`]; `None` without it).
    pub cf: [Option<Ownership>; 6],
}

/// The ego's plan in the prediction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnPlan {
    /// Braking at the planning decel (skill factor and the late-braking factor of the attack).
    Normal,
    /// Braking at the zone's baked limit: `dive_f` times the deliverable decel.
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
    /// The Dive plan's braking skill: the baked limit of the zone (Amendment 2 of
    /// `docs/overtaking-v3-g2.md`, [`crate::dive_limits`]); `1.0` is the deliverable decel.
    pub dive_f: f64,
    /// Contract HW1: a lead seen above the reference profile before its apex is predicted to
    /// run wide ([`crate::hot_wide`]). `false` is bitwise as before.
    pub read_hot: bool,
}

/// HW1: the lead's perceived speed must exceed the reference profile by this much to be read as
/// a hot entry [m/s] (above the perception noise of a car braking on its limit).
pub const HOT_READ_MARGIN_MPS: f64 = 0.5;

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
    /// Contract MM1: how far below `reach` the separation must fall to meet (0 = as before).
    pub meet_margin: f64,
    /// Contract OK1: the mirror braking factor of the opponent's predicted braking ([`K_C`] as
    /// before).
    pub lead_kb: f64,
    /// Contract OK2': the opponent's perception delay [s] (the ego's preview delay; used by
    /// [`OwnInput::fix_extrap`] and by the telemetry only).
    pub opp_delay_s: f64,
    /// Contract OK2' (a'): extrapolate the perceived opponent over [`OwnInput::opp_delay_s`] with
    /// its perceived speed and modelled deceleration (default off).
    pub fix_extrap: bool,
    /// Contract OK2' (b): the opponent prediction's pace is 1.0 (default off).
    pub fix_pace_one: bool,
    /// Telemetry only (give-up counterfactual): with [`OwnInput::fix_extrap`], extrapolate the
    /// speed only, not the station.
    pub extrap_speed_only: bool,
    /// Telemetry only: [`evaluate`] also fills [`OwnTelemetry::cf`] (default off).
    pub cf_telemetry: bool,
    /// Telemetry only: the opponent's travel replacing its prediction (`OWN_STEPS + 1` steps).
    pub opp_x: Option<&'a [f64]>,
    /// Telemetry only (Go inventory): the opponent's actual travel from this tick, for
    /// [`OwnTelemetry::cf`]'s hindsight entries. Diagnosis only: it is the true future.
    pub hindsight: Option<&'a [f64]>,
}

/// Contract OK2' (a'): the perceived opponent `(ds, s_dot)` moved forward by `d` seconds with the
/// deceleration `a` (braking positive), never below zero speed.
pub(crate) fn extrapolate_opp(ds: f64, s_dot: f64, a: f64, d: f64) -> (f64, f64) {
    let v0 = s_dot.max(0.0);
    let t = if a > 0.0 { d.min(v0 / a) } else { d };
    (ds + v0 * t - 0.5 * a * t * t, (v0 - a * d).max(0.0))
}

/// Window after a candidate apex in which no lower reference speed may follow [m]: the profile of a
/// hairpin wobbles by a few m/s over 20 m after the first fall, which is not the apex.
pub const APEX_WINDOW_M: f64 = 40.0;
/// Tolerance of "the profile falls" on the absolute grid [m/s per 5 m].
const APEX_FALL_EPS_MPS: f64 = 1.0e-6;

/// The apex station (wrapped) of the braking zone the car is in or approaches: the first station
/// of the **absolute** 5 m grid (not one relative to `s`: the relative scan of
/// [`braking_ahead`] moves the end of a wobbling zone by 20 m with the phase of `s`) after the
/// zone start at which no lower reference speed follows within [`APEX_WINDOW_M`]. `None` without
/// a braking zone in a lap.
pub fn apex_station(track: &Track, profile: &sim_line::SpeedProfile, s: f64) -> Option<f64> {
    let step = SCAN_STEP_M;
    let falls = |g: f64| {
        profile.v_at(track.wrap_s(g + step)) < profile.v_at(track.wrap_s(g)) - APEX_FALL_EPS_MPS
    };
    let lap_cells = (track.length() / step).ceil() as usize;
    let mut g = (track.wrap_s(s) / step).floor() * step;
    // Find a station on a falling run (the zone the car is in, or the next one).
    let mut n = 0usize;
    while !falls(g) {
        g += step;
        n += 1;
        if n > lap_cells {
            return None;
        }
    }
    // Follow it to the first station from which the speed does not go lower.
    let window = (APEX_WINDOW_M / step).round() as usize;
    for _ in 0..2 * lap_cells {
        let v0 = profile.v_at(track.wrap_s(g));
        let lower_ahead = (1..=window).any(|k| profile.v_at(track.wrap_s(g + k as f64 * step)) < v0);
        if !lower_ahead {
            return Some(track.wrap_s(g));
        }
        g += step;
    }
    None
}

/// Distance from `s` to the apex ([`apex_station`]), `0..lap`.
pub(crate) fn apex_distance(
    track: &Track,
    profile: &sim_line::SpeedProfile,
    s: f64,
) -> Option<f64> {
    let a = apex_station(track, profile, s)?;
    Some(track.signed_delta_s(track.wrap_s(s), a).rem_euclid(track.length()))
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
/// ego's own path, at the speed `v` after `x` metres. The look-ahead is scanned every
/// [`OWN_SCAN_STEP_M`] (the Planner's own scan is 5 m: its phase moves the braking onset by metres
/// from one tick to the next, which a prediction taken at one tick must not inherit); the per-station
/// terms are tabulated once per prediction.
struct EgoLong<'a> {
    inp: &'a OwnInput<'a>,
    plan: OwnPlan,
    /// `(v_i, a_i)` at `s0 + j step`: the reference speed on the path (lateral cap applied) and the
    /// planning decel `deliverable(v_i, kappa_i) skill` there.
    table: Vec<(f64, f64)>,
    s0: f64,
}

impl<'a> EgoLong<'a> {
    fn new(inp: &'a OwnInput<'a>, plan: OwnPlan) -> Self {
        EgoLong {
            inp,
            plan,
            table: Vec::new(),
            s0: inp.track.wrap_s(inp.ego_s),
        }
    }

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

    /// The plan's braking skill: the Planner's own, or the baked limit of the zone for the Dive (the
    /// Planner's `mistake_brake_scale` path).
    fn skill(&self) -> f64 {
        match self.plan {
            OwnPlan::Dive => self.inp.ego.dive_f,
            _ => self.inp.ego.skill_plan,
        }
    }

    fn sample(&mut self, j: usize) -> (f64, f64) {
        let i = self.inp;
        while self.table.len() <= j {
            let s_i = i.track.wrap_s(self.s0 + self.table.len() as f64 * OWN_SCAN_STEP_M);
            let (env, traj, profile) = (i.pred.envelope, i.pred.trajectory, i.pred.profile);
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
            let a_i = (deliverable_brake_decel(env, v_i, kappa_i, i.ego.braking_skill, 1.0)
                * self.skill())
                .max(A_BRAKE_FLOOR);
            self.table.push((v_i, a_i));
        }
        self.table[j]
    }

    /// The table at the (fractional) index `u`, linearly interpolated.
    fn at(&mut self, u: f64) -> (f64, f64) {
        let j = u.floor().max(0.0) as usize;
        let f = u - j as f64;
        let (v0, a0) = self.sample(j);
        if f <= 0.0 {
            return (v0, a0);
        }
        let (v1, a1) = self.sample(j + 1);
        (v0 + f * (v1 - v0), a0 + f * (a1 - a0))
    }

    /// The Planner's target speed after travelling `x` metres, at the speed `v`: the free target
    /// `v_cap scale` and the braking look-ahead `v_horizon`.
    fn target(&mut self, x: f64, v: f64) -> f64 {
        let i = self.inp;
        let s = i.track.wrap_s(self.s0 + x);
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
        let skill = self.skill();
        let a_ref = (deliverable_brake_decel(env, v, 0.0, i.ego.braking_skill, 1.0) * skill)
            .max(A_BRAKE_FLOOR);
        let horizon = braking_horizon(v, a_ref);
        // Late braking: `Some(f)` scales the planning decel and caps it at the deliverable now. The
        // Dive plans at its skill (the baked limit) with no cap, as the Planner does with a scale set.
        let late = match self.plan {
            OwnPlan::Normal => (i.ego.late_factor != 1.0).then_some(i.ego.late_factor),
            OwnPlan::Dive | OwnPlan::Full => None,
        };
        let a_deliv = late.map(|_| self.a_cap(v, s));
        let mut v_horizon = v_cap;
        let mut a_min = a_ref;
        let u0 = x / OWN_SCAN_STEP_M;
        let n = (horizon / OWN_SCAN_STEP_M) as usize;
        for k in 1..=n {
            let d = k as f64 * OWN_SCAN_STEP_M;
            let (v_i, a_i) = self.at(u0 + k as f64);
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
        }
        v_free.min(v_horizon)
    }

    /// The trajectory `x[k]` over `steps` steps from the station `s0` at the speed `v0`.
    fn trajectory(&mut self, v0: f64, steps: usize) -> Vec<f64> {
        let i = self.inp;
        let mut x = vec![0.0; steps + 1];
        let mut v = v0.max(0.0);
        for k in 0..steps {
            let s = i.track.wrap_s(self.s0 + x[k]);
            // The Dive brakes at what it plans (the limit factor times the deliverable).
            let a_brake = match self.plan {
                OwnPlan::Dive => self.a_cap(v, s) * i.ego.dive_f.max(1.0),
                _ => self.a_cap(v, s),
            };
            let v_t = match self.plan {
                OwnPlan::Full => 0.0,
                _ => self.target(x[k], v),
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
    ownership_prediction_steps(inp, plan, OWN_STEPS)
}

/// [`ownership_prediction`] over `steps` steps of [`PREDICT_STEP_S`] (D1, contract amendment 1: the cover looks
/// further ahead than [`OWN_HORIZON_S`]). With `steps == OWN_STEPS` it is the same function, bitwise. `None`
/// for another `steps` when `opp_x` or `hindsight` is given (their arrays have the default length).
pub(crate) fn ownership_prediction_steps(inp: &OwnInput<'_>, plan: OwnPlan, steps: usize) -> Option<Ownership> {
    if steps != steps && (inp.opp_x.is_some() || inp.hindsight.is_some()) {
        return None;
    }
    let (track, pred) = (inp.track, inp.pred);
    let opp = inp.opp;
    if pred.model.is_anomalous(opp.id) || !(opp.ds > 0.0) {
        return None;
    }
    let ego_s = track.wrap_s(inp.ego_s);
    let d_apex_ego = apex_distance(track, pred.profile, ego_s)?;
    let v_a = pred.profile.v_at(track.wrap_s(ego_s + d_apex_ego));
    let decel_opp = pred.model.decel(opp.id);
    let ext = extrapolate_opp(opp.ds, opp.s_dot, decel_opp, inp.opp_delay_s);
    let (opp_ds, opp_v) = match (inp.fix_extrap, inp.extrap_speed_only) {
        (true, false) => ext,
        (true, true) => (opp.ds, ext.1),
        (false, _) => (opp.ds, opp.s_dot),
    };
    let opp_pace = if inp.fix_pace_one { 1.0 } else { pred.model.pace(opp.id) };
    let d_apex_opp = d_apex_ego - opp_ds;
    let s_opp = track.wrap_s(ego_s + opp_ds);

    let x_ego = EgoLong::new(inp, plan).trajectory(inp.ego_v, steps);
    let x_opp = match inp.opp_x {
        Some(x) => x.to_vec(),
        None => mirror_trajectory_long(
            pred,
            track,
            s_opp,
            opp_v,
            opp_pace,
            inp.lead_kb,
            decel_opp,
            steps,
        ),
    };

    let (opp_hl, opp_hw) = projected_half_extents(opp.half_length, opp.half_width, opp.yaw_rel);
    let sum_hl = inp.ego_half_length + opp_hl;
    let thr = inp.ego_half_length - opp_hl + MIRROR_MINUS_AXLE_M;
    let t_shift = opp.t - pred.trajectory.t_at(s_opp);
    // HW1: a lead seen above the limit-braking line before its apex runs wide at this corner.
    let hot = if inp.ego.read_hot && d_apex_opp > 0.0 {
        let v_p = pred.profile.v_at(s_opp);
        let v_apex = v_a.max(1.0);
        let v_l = opp.s_dot;
        if v_l > v_p + HOT_READ_MARGIN_MPS {
            let x = (1.0 + (v_l * v_l - v_p * v_p) / (v_apex * v_apex)).sqrt();
            crate::hot_wide::hot_wide(track, pred.trajectory, inp.corridor, opp.half_width, ego_s + d_apex_ego, x)
        } else {
            None
        }
    } else {
        None
    };
    let reach = inp.ego_half_width + opp_hw + SIDE_CLEARANCE_M;
    let m_at = |k: usize| thr - (opp_ds + x_opp[k] - x_ego[k]);
    // Whether the cars are longitudinally inside the window at step `k`, and the separation of
    // the two paths at their own stations there.
    let probe = |k: usize| {
        let ds = opp_ds + x_opp[k] - x_ego[k];
        if ds.abs() >= sum_hl + COMPLETE_MARGIN_M {
            return (false, f64::INFINITY);
        }
        let s_e = track.wrap_s(ego_s + x_ego[k]);
        let s_o = track.wrap_s(s_opp + x_opp[k]);
        let reference=pred.trajectory.t_at(s_e);
        let t_e=inp.path.map_or_else(
            ||clamp_target(inp.corridor,Some(inp.ego_half_width),s_e,reference),
            |p|reference+crate::lateral::realised_engagement_point(
                track,pred.trajectory,inp.corridor,inp.ego_half_width,p,s_e).0);

        let wide = hot.filter(|h| h.covers(track, s_o)).map_or(0.0, |h| h.offset);
        let t_o = inp
            .corridor
            .clamp_limits(s_o, pred.trajectory.t_at(s_o) + t_shift + wide);
        (true, (t_e - t_o).abs())
    };
    // Telemetry only: the same lateral terms, with the clamp flag.
    let probe_dbg = |k: usize| {
        let s_e = track.wrap_s(ego_s + x_ego[k]);
        let s_o = track.wrap_s(s_opp + x_opp[k]);
        let dt = inp.path.map_or(0.0, |p| p.dt(track, s_e));
        let raw = pred.trajectory.t_at(s_e) + dt;
        let t_e=inp.path.map_or_else(
            ||clamp_target(inp.corridor,Some(inp.ego_half_width),s_e,raw),
            |p|pred.trajectory.t_at(s_e)+crate::lateral::realised_engagement_point(
                track,pred.trajectory,inp.corridor,inp.ego_half_width,p,s_e).0);
        let wide = hot.filter(|h| h.covers(track, s_o)).map_or(0.0, |h| h.offset);
        let t_o = inp
            .corridor
            .clamp_limits(s_o, pred.trajectory.t_at(s_o) + t_shift + wide);
        (t_e, t_o, (t_e - raw).abs() > 0.01)
    };
    let mut k_entry: i32 = -1;

    // The meet (Amendment 3): the first step inside the window at which the separation **falls**
    // below `reach`. A separation already below `reach` at the entry is in-path: no meet to be
    // won by an offset (`entry_in_path`), `m_meet` is `M` at that step.
    let mut m_meet: Option<f64> = None;
    let mut k_meet: Option<usize> = None;
    let mut entry_in_path = false;
    let (mut was_inside, mut was_sep) = (false, f64::INFINITY);
    for k in 0..=steps {
        let (inside, sep) = probe(k);
        if inside && k_entry < 0 {
            k_entry = k as i32;
        }
        let cut = reach - inp.meet_margin;
        if m_meet.is_none() && inside {
            if !was_inside {
                if sep < cut {
                    entry_in_path = true;
                    m_meet = Some(m_at(k));
                    k_meet = Some(k);
                }
            } else if was_sep >= cut && sep < cut {
                m_meet = Some(m_at(k));
                k_meet = Some(k);
            }
        }
        (was_inside, was_sep) = (inside, sep);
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
            // Amendment 1: the correction for the attacker's speed above its plan in the slow part.
            // Amendment 4b: only the part of the slow section still ahead of the ego up to the
            // evaluated step carries it (none for an `M` observed now).
            let corr = own_correction_m(plan, v_a);
            let slow = SlowPart::new(track, pred.profile, ego_s, d_apex_ego);
            let corr_apex = corr * slow.fraction(d_apex_ego);
            let corr_meet = match k_meet {
                Some(km) => corr * slow.fraction(x_ego[km]),
                None => corr_apex,
            };
            let s_entry = if k_entry >= 0 {
                track.wrap_s(ego_s + x_ego[k_entry as usize])
            } else {
                -1.0
            };
            let at = |x: &[f64]| DBG_STEPS.map(|j| x.get(j).copied().unwrap_or(f64::NAN));
            let (xe_k, xo_k) = (at(&x_ego), at(&x_opp));
            // Telemetry only (contract OK2' precheck): the opponent's travel from the raw perceived
            // state with (a') extrapolation, (b) pace 1.0, and both; `ext_dds` is the (a') shift.
            let alt = |a: bool, b: bool| {
                let (ds, v) = if a { ext } else { (opp.ds, opp.s_dot) };
                at(&mirror_trajectory_long(
                    pred,
                    track,
                    track.wrap_s(ego_s + ds),
                    v,
                    if b { 1.0 } else { pred.model.pace(opp.id) },
                    inp.lead_kb,
                    decel_opp,
                    steps,
                ))
            };
            let xo_fix = [alt(false, false), alt(true, false), alt(false, true), alt(true, true)];
            let ext_dds = ext.0 - opp.ds;
            let mut terms: MirrorTerms = [[f64::NAN; 8]; crate::predictive::MIRROR_TERM_STEPS];
            mirror_trajectory_long_terms(
                pred,
                track,
                s_opp,
                opp_v,
                opp_pace,
                inp.lead_kb,
                decel_opp,
                steps,
                Some(&mut terms),
            );

            let dbg = match k_meet {
                Some(km) => {
                    let (t_e, t_o, clamped) = probe_dbg(km);
                    MeetDbg {
                        k_entry,
                        k_meet: km as i32,
                        k_apex: k as i32,
                        sep: probe(km).1,
                        reach,
                        x_ego: x_ego[km],
                        x_opp: x_opp[km],
                        t_e,
                        t_o,
                        clamped,
                        x1: x_ego[1],
                        s_entry,
                        xe_k,
                        xo_k,
                        terms,
                        xo_fix,
                        ext_dds,
                        ds_raw: opp.ds,
                    }
                }
                None => MeetDbg {
                    k_entry,
                    k_meet: -1,
                    k_apex: k as i32,
                    reach,
                    x1: x_ego[1],
                    s_entry,
                    xe_k,
                    xo_k,
                    terms,
                    xo_fix,
                    ext_dds,
                    ds_raw: opp.ds,
                    ..MeetDbg::default()
                },
            };
            return Some(Ownership {
                m_meet: m_meet.unwrap_or(m_apex) + corr_meet,
                m_apex: m_apex + corr_apex,
                sigma: own_sigma_m(v_a),
                entry_in_path,
                dbg,
            });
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
        cf: if inp.cf_telemetry {
            let b = OwnInput { fix_pace_one: true, cf_telemetry: false, ..*inp };
            let v = OwnInput { fix_extrap: true, extrap_speed_only: true, cf_telemetry: false, ..*inp };
            let h = OwnInput { opp_x: inp.hindsight, cf_telemetry: false, ..*inp };
            let hs = |plan| inp.hindsight.and_then(|_| ownership_prediction(&h, plan));
            [
                ownership_prediction(&b, OwnPlan::Normal),
                ownership_prediction(&b, OwnPlan::Dive),
                ownership_prediction(&v, OwnPlan::Normal),
                ownership_prediction(&v, OwnPlan::Dive),
                hs(OwnPlan::Normal),
                hs(OwnPlan::Dive),
            ]
        } else {
            [None; 6]
        },
    }
}

/// G1 (`docs/overtaking-v3-g1.md`): what the defender makes of one follower.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct G1Eval {
    /// The follower is a candidate: behind, its body clear of the defender's on the inside of the corner
    /// ahead, within the set-up window of a heavy braking zone.
    pub candidate: bool,
    /// The follower is predicted to own the corner (at the Dive): `m_hat >= -z_d sigma` and not in the
    /// defender's path at the window's entry.
    pub give: bool,
    /// Before the meet, the concession is released: no prediction, the follower in the path at the entry,
    /// or predicted behind by more than `2 sigma` at the meet.
    pub release: bool,
}

impl G1Eval {
    /// Not a candidate.
    pub(crate) const NONE: G1Eval = G1Eval { candidate: false, give: false, release: false };
}

/// The defender's frame for [`defender_eval`] (its own perceived state; nothing is shared).
pub(crate) struct DefenderCtx<'a> {
    pub track: &'a Track,
    pub corridor: &'a Corridor,
    pub pred: &'a PredictCtx<'a>,
    /// The follower's plan numbers: the defender cannot know them, it uses its own (the late factor is
    /// not used, the Dive's factor is the zone's baked limit).
    pub ego: OwnEgo,
    pub dive_limits: &'a DiveLimits,
    /// The defender's perceived station, speed, lateral position and heading error.
    pub own_s: f64,
    pub own_v: f64,
    pub own_t: f64,
    pub own_yaw_rel: f64,
    pub own_half_length: f64,
    pub own_half_width: f64,
    /// The defender's risk appetite `r`: the give threshold is `-(1 - r) sigma`.
    pub risk: f64,
    /// Contract F1: the drop of a zone is measured to its apex ([`heavy_measure_end`]).
    pub apex_end: bool,
}

/// Contract F1 (`SETUP_APEX_END`): the end of the range over which the drop of a braking zone is
/// measured: the zone's end, or the apex of the zone when that lies further (a small rise in the
/// profile inside a zone cuts the falling run but not the zone, as `dive_limits::heavy_braking_zones`
/// already measures it). `d0`/`d1` are offsets from `s`; `d1` when no apex lies beyond it.
pub fn heavy_measure_end(
    track: &Track,
    profile: &sim_line::SpeedProfile,
    s: f64,
    d0: f64,
    d1: f64,
) -> f64 {
    match apex_station(track, profile, track.wrap_s(s + d0)) {
        Some(a) => {
            let da = d0 + track.signed_delta_s(track.wrap_s(s + d0), a).rem_euclid(track.length());
            if da >= d0 { d1.max(da) } else { d1 }
        }
        None => d1,
    }
}

/// Contract F2-T3': how far further to the inside (`sign` the inside side, `>= 0`) the reference line
/// is at the lead's station than at the ego's, taking the largest over the ego stations in
/// `[s, s + reach]` (the lead `ds` ahead of each). A constant pull-out from the line lands on the
/// lead when this is positive at the point where the paths meet.
pub fn line_drift_inside(
    trajectory: &sim_line::Trajectory,
    track: &Track,
    s: f64,
    ds: f64,
    sign: f64,
    reach: f64,
) -> f64 {
    let mut drift = 0.0_f64;
    let mut x = 0.0;
    while x <= reach {
        let e = track.wrap_s(s + x);
        let o = track.wrap_s(s + x + ds);
        drift = drift.max(sign * (trajectory.t_at(o) - trajectory.t_at(e)));
        x += SCAN_STEP_M;
    }
    drift
}

/// The heavy braking zone of the station `s`, if the car is in one or is within `3.5 v` of its start:
/// `(start offset, end offset)` from `s` (the start is negative inside the zone), or `None`.
fn zone_window(
    track: &Track,
    profile: &sim_line::SpeedProfile,
    s: f64,
    v: f64,
    apex_end: bool,
) -> Option<(f64, f64)> {
    let ahead = braking_ahead(track, profile, s);
    let (d0, d1) = if ahead.in_zone {
        let mut back = 0.0;
        while back < 600.0 && decreasing(track, profile, s - back - SCAN_STEP_M) {
            back += SCAN_STEP_M;
        }
        let mut e = SCAN_STEP_M;
        while e < 1200.0 && decreasing(track, profile, s + e) {
            e += SCAN_STEP_M;
        }
        (-back, e)
    } else {
        let (d0, d1) = (ahead.start?, ahead.end?);
        if d0 > v.max(0.0) * T_SETUP_S {
            return None;
        }
        (d0, d1)
    };
    // Heavy: the profile falls by at least `HEAVY_DROP_MPS` over the zone (the set-up attack's test).
    let v_in = profile.v_at(track.wrap_s(s + d0));
    let mut v_min = v_in;
    let mut x = d0;
    let d_measure = if apex_end { heavy_measure_end(track, profile, s, d0, d1) } else { d1 };
    while x <= d_measure {
        v_min = v_min.min(profile.v_at(track.wrap_s(s + x)));
        x += SCAN_STEP_M;
    }
    (v_in - v_min >= HEAVY_DROP_MPS).then_some((d0, d1))
}

/// G1: the defender's view of the follower `c` (`c.ds` is the follower relative to the defender, negative
/// behind). Candidate: behind within [`SETUP_CENTRE_GAP_MAX_M`], laterally clear of the defender by the two
/// half widths, on the inside of the corner of a heavy braking zone it is in or within the set-up window of.
/// The prediction is [`ownership_prediction`] with the roles swapped: the follower (its present offset
/// held, planning the Dive at the zone's baked limit) against the defender (held on its present line).
pub(crate) fn defender_eval(ctx: &DefenderCtx<'_>, c: &PerceivedCar) -> G1Eval {
    if !(c.ds < 0.0) || -c.ds > SETUP_CENTRE_GAP_MAX_M {
        return G1Eval::NONE;
    }
    let (_, own_hw) = projected_half_extents(ctx.own_half_length, ctx.own_half_width, ctx.own_yaw_rel);
    let (_, c_hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
    let lateral = c.t - ctx.own_t;
    if lateral.abs() < own_hw + c_hw {
        return G1Eval::NONE;
    }
    let (track, pred) = (ctx.track, ctx.pred);
    let s_f = track.wrap_s(ctx.own_s + c.ds);
    let v_f = c.s_dot.max(0.0);
    let Some((d0, d1)) = zone_window(track, pred.profile, s_f, v_f, ctx.apex_end) else {
        return G1Eval::NONE;
    };
    let corner = corner_ahead(track, pred.trajectory, s_f, d0.max(0.0), d1);
    if lateral * corner.inside_sign <= 0.0 {
        return G1Eval::NONE;
    }
    // The follower holds its present offset to the exit.
    let q_f = c.t - pred.trajectory.t_at(s_f);
    let held = LateralPath::Offset(OffsetPath { start_s: s_f, start_offset: q_f, target: q_f, l_trans: 1.0 });
    let me = PerceivedCar {
        id: u32::MAX,
        ds: -c.ds,
        t: ctx.own_t,
        t_dot: 0.0,
        s_dot: ctx.own_v,
        yaw_rel: ctx.own_yaw_rel,
        half_length: ctx.own_half_length,
        half_width: ctx.own_half_width,
    };
    let key = braking_zone_key(track, pred.profile, s_f + d0);
    let o = ownership_prediction(
        &OwnInput {
            track,
            corridor: ctx.corridor,
            pred,
            ego: OwnEgo { dive_f: ctx.dive_limits.factor(key), late_factor: 1.0, ..ctx.ego },
            ego_s: s_f,
            ego_v: v_f,
            ego_half_length: c.half_length,
            ego_half_width: c.half_width,
            path: Some(&held),
            opp: &me,
            meet_margin: 0.0,
            lead_kb: K_C,
            opp_delay_s: 0.0,
            fix_extrap: false,
            fix_pace_one: false,
            extrap_speed_only: false,
            cf_telemetry: false,
            opp_x: None,
            hindsight: None,
        },
        OwnPlan::Dive,
    );
    match o {
        None => G1Eval { candidate: true, give: false, release: true },
        Some(o) => G1Eval {
            candidate: true,
            give: o.at_least(-(1.0 - ctx.risk) * o.sigma),
            release: o.entry_in_path || o.m_meet < -2.0 * o.sigma,
        },
    }
}

/// D1 (`docs/attack-defence-contract.md` 2.1): the heavy braking zone ahead of the station `s` on a straight,
/// `(start offset, end offset)` from `s`, or `None` inside a zone / without a heavy one. Unlike [`zone_window`]
/// there is no distance cut (the caller decides the window).
pub(crate) fn heavy_zone_ahead(track: &Track, profile: &sim_line::SpeedProfile, s: f64, apex_end: bool) -> Option<(f64, f64)> {
    let ahead = braking_ahead(track, profile, s);
    if ahead.in_zone {
        return None;
    }
    let (d0, d1) = (ahead.start?, ahead.end?);
    let v_in = profile.v_at(track.wrap_s(s + d0));
    let mut v_min = v_in;
    let mut x = d0;
    let d_measure = if apex_end { heavy_measure_end(track, profile, s, d0, d1) } else { d1 };
    while x <= d_measure {
        v_min = v_min.min(profile.v_at(track.wrap_s(s + x)));
        x += SCAN_STEP_M;
    }
    (v_in - v_min >= HEAVY_DROP_MPS).then_some((d0, d1))
}

/// D1: the defender's frame for [`cover_eval`] (the follower's prediction needs the pull-out length).
pub(crate) struct CoverCtx<'a> {
    pub def: DefenderCtx<'a>,
    pub reaction_time: f64,
    pub envelope: &'a sim_line::PerformanceEnvelope,
}

/// D1: what the defender makes of an in-path follower `c` that pulls out to the inside (`sign`) at the
/// defender's station and dives at the zone starting `d0` ahead of the defender: the ownership prediction
/// of [`defender_eval`] with the follower's own path being that pull-out (not a held offset), against the
/// defender held on its present line. `None`: no prediction.
/// D1 (contract amendment 1): the cover's prediction horizon [s] and steps.
pub(crate) const COVER_HORIZON_S: f64 = 15.0;
/// Steps over [`COVER_HORIZON_S`].
pub(crate) const COVER_STEPS: usize = (COVER_HORIZON_S / PREDICT_STEP_S + 0.5) as usize;

pub(crate) fn cover_eval(ctx: &CoverCtx<'_>, c: &PerceivedCar, sign: f64, d0: f64, steps: usize) -> Option<Ownership> {
    let d = &ctx.def;
    let (track, pred) = (d.track, d.pred);
    let (_, own_hw) = projected_half_extents(d.own_half_length, d.own_half_width, d.own_yaw_rel);
    let (_, c_hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
    let s_l = track.wrap_s(d.own_s);
    let s_f = track.wrap_s(d.own_s + c.ds);
    let v_f = c.s_dot.max(0.0);
    let q_f = c.t - pred.trajectory.t_at(s_f);
    let required = own_hw + c_hw + SIDE_CLEARANCE_M + OFFSET_CLEAR_EXTRA_M;
    let t_ref = pred.trajectory.t_at(s_l);
    let off = d.own_t + sign * required - t_ref;
    let off = clamp_target(d.corridor, Some(c.half_width), s_l, t_ref + off) - t_ref;
    let l = crate::planner::offset_transition_length(off - q_f, v_f, ctx.reaction_time, ctx.envelope);
    let path = LateralPath::Offset(OffsetPath { start_s: s_f, start_offset: q_f, target: off, l_trans: l });
    let me = PerceivedCar {
        id: u32::MAX,
        ds: -c.ds,
        t: d.own_t,
        t_dot: 0.0,
        s_dot: d.own_v,
        yaw_rel: d.own_yaw_rel,
        half_length: d.own_half_length,
        half_width: d.own_half_width,
    };
    let key = braking_zone_key(track, pred.profile, s_l + d0);
    ownership_prediction_steps(
        &OwnInput {
            track,
            corridor: d.corridor,
            pred,
            ego: OwnEgo { dive_f: d.dive_limits.factor(key), late_factor: 1.0, ..d.ego },
            ego_s: s_f,
            ego_v: v_f,
            ego_half_length: c.half_length,
            ego_half_width: c.half_width,
            path: Some(&path),
            opp: &me,
            meet_margin: 0.0,
            lead_kb: K_C,
            opp_delay_s: 0.0,
            fix_extrap: false,
            fix_pace_one: false,
            extrap_speed_only: false,
            cf_telemetry: false,
            opp_x: None,
            hindsight: None,
        },
        OwnPlan::Dive,
        steps,
    )
}

#[cfg(test)]
mod tests;
