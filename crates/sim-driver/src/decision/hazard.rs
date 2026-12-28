//! Track hazards (`docs/stopped-car-on-track.md`, with Amendment 1): a car that race control
//! has retired on the track.
//!
//! Everything here is gated by the per-car hazard flag of the observation
//! ([`crate::DriverObservation::track_hazards`]). With no flag set no function of this module is
//! reached by the Driver or the Decision with a result that changes anything, no random number
//! is drawn, and the output is bitwise what it was before.
//!
//! - [`RetireStop`]: the retiring car brakes moderately and pulls to the nearer track edge
//!   (contract 4.2, A1.4).
//! - The flagged Avoidance variant of the other cars: entry, hold and the path-shaped lateral
//!   target check (contract 4.3, A1.1).
//! - The speed near a hazard: the approach cap behind it and the yellow cap (4.4, A1.2).
//! - The low-speed pass by eye (A1.3, [`eye`]).

use super::{
    candidate_geom, w_obj, CandidateGeom, HazardContext, LAT_FEAS_STEP_M, W_CLEAR_MARGIN_M,
};
use crate::interaction::{bumper_gap, look_ahead, PathCtx, D0_M};
use crate::perception::PerceivedCar;
use crate::planner::offset_transition_length;
use crate::traffic_view::TrafficView;
use sim_line::{Corridor, Trajectory};
use sim_math::DetMath;
use sim_track::Track;

pub(crate) mod eye;
pub(crate) use eye::{EyePass, EyeSteer, CRAWL_MPS};

/// Deceleration of the retiring car and the stop point it plans for [m/s^2].
pub(crate) const A_RETIRE: f64 = 4.0;
/// The retiring car parks with its body this far inside the track limit [m].
const PARK_MARGIN_M: f64 = 0.3;
/// How far ahead a flagged car is a hazard to avoid, at least [m].
pub(crate) const HAZARD_RANGE_M: f64 = 200.0;
/// Deceleration the approach cap plans for [m/s^2] (A1.2).
const A_STAND: f64 = 4.0;
/// A car arrives at [`D_EYE`] behind a hazard at no more than this speed [m/s] (A1.2); it is also
/// the speed of the pass by eye (A1.3).
pub(crate) const V_EYE: f64 = 10.0;
use eye::D_EYE;
/// A car that finds no side to pass stops this far behind the hazard [m] (A1.2).
const D_WAIT: f64 = 12.0;
/// The yellow zone starts this far behind a flagged car [m].
const YELLOW_BEHIND_M: f64 = 50.0;
/// The yellow zone ends this far ahead of a flagged car [m].
const YELLOW_AHEAD_M: f64 = HAZARD_RANGE_M;
/// Deceleration the yellow limit over the zone's stations plans for [m/s^2] (A2.2).
const A_YELLOW: f64 = 4.0;
/// Step of the zone stations the yellow limit is taken over [m] (A2.2).
const YELLOW_STATION_STEP_M: f64 = 5.0;
/// Deceleration of the worst-case following law in a yellow zone [m/s^2] (A2.3).
const A_QUEUE: f64 = 4.0;
/// A car overlapping the ego in station whose centre is ahead is followed at its speed less this
/// [m/s] (A3.3).
const V_DROP: f64 = 1.0;
/// A slow car this far upstream of a flagged car is the tail of a long queue [m] (A2.3).
const QUEUE_TAIL_M: f64 = 400.0;
/// The yellow cap: this fraction of the reference speed profile.
pub(crate) const YELLOW_FACTOR: f64 = 0.85;
/// No lateral target is chosen while the flagged car still moves sideways faster than this
/// [m/s].
const T_DOT_SETTLED_MPS: f64 = 0.3;
/// The retiring car steers by eye below this speed [m/s] (A1.4).
pub(crate) const V_RETIRE_EYE: f64 = 16.0;
/// The least deceleration of a reachability extension of the stop point [m/s^2] (A1.4).
const A_RETIRE_MIN: f64 = 3.2;
/// Reachability: the heading change the move to the park side is planned with [rad] ...
const REACH_HEADING_RAD: f64 = 0.15;
/// ... plus this distance [m].
const REACH_EXTRA_M: f64 = 5.0;
/// Step of the stations the retiring car's window offset is taken over [m].
const WINDOW_STEP_M: f64 = 5.0;

/// Whether car `id` carries a hazard flag (an empty slice or a missing index is not flagged).
pub(crate) fn flagged(hazards: &[bool], id: u32) -> bool {
    hazards.get(id as usize).copied().unwrap_or(false)
}

/// The retiring car's own plan, fixed on the first flagged tick (contract 4.2, A1.4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RetireStop {
    /// The station where it plans to stop [m].
    s_stop: f64,
    /// Whether it parks at the left limit (the limit nearer to its `t` when it began).
    park_left: bool,
    /// Below [`V_RETIRE_EYE`]: the pass-by-eye tracker steers to the park side.
    by_eye: bool,
    /// The deceleration fixed when the stop point was extended (reachability), if it was.
    a_plan: Option<f64>,
    /// The scenario offset held from the Planner phase [m].
    offset: f64,
}

/// What the retiring car asks of the Driver this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RetireCmd {
    /// The scenario offset for the Planner [m] (the most park-ward constant offset that keeps
    /// the body inside the park-side limit over the stations still to be driven).
    pub offset: f64,
    /// The speed cap [m/s].
    pub cap: f64,
    /// The lateral position the by-eye tracker pursues, below [`V_RETIRE_EYE`].
    pub aim_t: Option<f64>,
}

impl RetireStop {
    /// Fixes the stop point `s + v^2 / (2 A_RETIRE)` and the park side from the true state.
    pub(crate) fn begin(track: &Track, corridor: &Corridor, s: f64, t: f64, v: f64) -> RetireStop {
        let v = v.max(0.0);
        let (right, left) = corridor.limit_bounds(track.wrap_s(s));
        RetireStop {
            s_stop: track.wrap_s(s + v * v / (2.0 * A_RETIRE)),
            park_left: (left - t) < (t - right),
            by_eye: false,
            a_plan: None,
            offset: 0.0,
        }
    }

    /// The park-side position of the body centre at station `s` [m]: the limit moved
    /// `half_width + PARK_MARGIN_M` toward the track.
    fn t_park(&self, corridor: &Corridor, track: &Track, s: f64, half_width: f64) -> f64 {
        let (right, left) = corridor.limit_bounds(track.wrap_s(s));
        if self.park_left {
            left - (half_width + PARK_MARGIN_M)
        } else {
            right + half_width + PARK_MARGIN_M
        }
    }

    /// The speed cap at station `s` [m/s]: `sqrt(2 A max(0, s_stop - s))` with `A_RETIRE`, or
    /// the deceleration fixed by a reachability extension.
    fn speed_cap(&self, track: &Track, s: f64) -> f64 {
        let to_go = track.signed_delta_s(s, self.s_stop).max(0.0);
        (2.0 * self.a_plan.unwrap_or(A_RETIRE) * to_go).sqrt()
    }

    /// The most park-ward constant offset that keeps the body `half_width + PARK_MARGIN_M`
    /// inside the park-side limit at every station still to be driven, `s` to the stop point in
    /// [`WINDOW_STEP_M`] steps (A1.4). Park left `max(0, min(l - hw - 0.3 - t_ref))`, park right
    /// `min(0, max(r + hw + 0.3 - t_ref))`. The window only shrinks, so it moves park-ward only.
    fn window_offset(
        &self,
        track: &Track,
        corridor: &Corridor,
        trajectory: &Trajectory,
        s: f64,
        half_width: f64,
    ) -> f64 {
        let to_go = track.signed_delta_s(s, self.s_stop).max(0.0);
        let n = (to_go / WINDOW_STEP_M).ceil() as usize;
        let mut o = if self.park_left {
            f64::INFINITY
        } else {
            f64::NEG_INFINITY
        };
        for k in 0..=n {
            let s_k = track.wrap_s(s + (k as f64 * WINDOW_STEP_M).min(to_go));
            let room = self.t_park(corridor, track, s_k, half_width) - trajectory.t_at(s_k);
            o = if self.park_left {
                o.min(room)
            } else {
                o.max(room)
            };
        }
        if self.park_left {
            o.max(0.0)
        } else {
            o.min(0.0)
        }
    }

    /// One tick (true state `s`, `t`, `v`). Planner phase above [`V_RETIRE_EYE`]; below it the
    /// by-eye tracker steers to the park side and the stop point is extended once if the move
    /// to the park side cannot be made in the distance left (A1.4).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step(
        &mut self,
        track: &Track,
        corridor: &Corridor,
        trajectory: &Trajectory,
        s: f64,
        t: f64,
        v: f64,
        half_width: f64,
        others: impl Iterator<Item = PerceivedCar>,
        ego_half_length: f64,
    ) -> RetireCmd {
        let v = v.max(0.0);
        if !self.by_eye && v < V_RETIRE_EYE {
            self.by_eye = true;
            let t_stop = self.t_park(corridor, track, self.s_stop, half_width);
            let d_reach = REACH_EXTRA_M + (t_stop - t).abs() / REACH_HEADING_RAD.dtan();
            let to_go = track.signed_delta_s(s, self.s_stop).max(0.0);
            if d_reach > to_go {
                let new_to_go = d_reach.min(v * v / (2.0 * A_RETIRE_MIN));
                if new_to_go > 1e-6 {
                    self.s_stop = track.wrap_s(s + new_to_go);
                    self.a_plan = Some(v * v / (2.0 * new_to_go));
                }
            }
        }
        let cap = self.speed_cap(track, s);
        if !self.by_eye {
            self.offset = self.window_offset(track, corridor, trajectory, s, half_width);
            return RetireCmd {
                offset: self.offset,
                cap,
                aim_t: None,
            };
        }
        let mut aim = self.t_park(corridor, track, s, half_width);
        // The aim never closes laterally on a car alongside on the park side.
        for o in others {
            if o.ds.abs() > ego_half_length + o.half_length {
                continue;
            }
            let keep = half_width + o.half_width + PARK_MARGIN_M;
            if self.park_left && o.t > t {
                aim = aim.min(o.t - keep);
            } else if !self.park_left && o.t < t {
                aim = aim.max(o.t + keep);
            }
        }
        RetireCmd {
            offset: self.offset,
            cap,
            aim_t: Some(aim),
        }
    }

    /// The planned stop station (telemetry and tests).
    #[cfg(test)]
    pub(crate) fn s_stop(&self) -> f64 {
        self.s_stop
    }

    /// Whether it parks at the left limit (telemetry and tests).
    #[cfg(test)]
    pub(crate) fn park_left(&self) -> bool {
        self.park_left
    }
}

/// The range in which a flagged car enters Avoidance and caps the speed [m].
pub(crate) fn hazard_range(v_self: f64) -> f64 {
    look_ahead(v_self).max(HAZARD_RANGE_M)
}

/// Flagged hold: not (entirely behind, checked by the caller) and in path, overlapping or
/// alongside on the return path with the hold margin. No range or emergency term.
pub(crate) fn hold_qualifies(
    c: &PerceivedCar,
    return_path: &PathCtx<'_>,
    ego_half_length: f64,
) -> bool {
    let alongside = bumper_gap(c, ego_half_length) <= 0.0;
    let (in_path, overlapping) = return_path.relation_with_margin(
        c,
        crate::interaction::IN_PATH_MARGIN_M + crate::interaction::HOLD_EXTRA_MARGIN_M,
    );
    in_path || overlapping || alongside
}

/// The quintic ease `10 u^3 - 15 u^4 + 6 u^5` of the planner's offset path.
fn quintic(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    10.0 * u.powi(3) - 15.0 * u.powi(4) + 6.0 * u.powi(5)
}

/// The two candidate lateral positions beside the flagged car `c`: `c.t +- w_clear`
/// (left first).
fn side_targets(c: &PerceivedCar, g: &CandidateGeom, ctx: &HazardContext<'_>) -> [f64; 2] {
    let w_clear = ctx.ego_half_width + w_obj(c, g) + W_CLEAR_MARGIN_M;
    [c.t + w_clear, c.t - w_clear]
}

/// The lateral offset the ego holds beside the flagged car, `lt` for the candidate position
/// `target_t` (the offset from the reference line at the car's station).
fn side_offset(target_t: f64, ctx: &HazardContext<'_>, g: &CandidateGeom) -> f64 {
    target_t - ctx.trajectory.t_at(g.s_obj)
}

/// The path-shaped limit check of the flagged lateral target (contract 4.3 (i)): the offset
/// path the Planner will drive. The approach transition from the current offset `cur` to `lt`
/// over `l_app`, `lt` held until the car's station plus the summed half lengths (where the
/// latch releases), then the quintic return to the scenario offset over `l_ret`. Every 5 m the
/// position `t_ref(s) + offset(s)` keeps `ego_hw + W_CLEAR_MARGIN_M` to the limits.
fn path_fits_limits(
    lt: f64,
    cur: f64,
    g: &CandidateGeom,
    perceived_s: f64,
    v_self: f64,
    reaction_time: f64,
    ctx: &HazardContext<'_>,
) -> bool {
    let l_app = offset_transition_length(lt - cur, v_self, reaction_time, ctx.envelope);
    let l_ret = offset_transition_length(
        ctx.scenario_offset - lt,
        v_self,
        reaction_time,
        ctx.envelope,
    );
    let hold_end = (g.gap + g.hl_sum).max(l_app);
    let span = hold_end + l_ret;
    let n = (span / LAT_FEAS_STEP_M).ceil() as usize;
    let m = ctx.ego_half_width + W_CLEAR_MARGIN_M;
    for k in 0..=n {
        let d = (k as f64 * LAT_FEAS_STEP_M).min(span);
        let offset = if d < l_app {
            cur + (lt - cur) * quintic(d / l_app)
        } else if d <= hold_end {
            lt
        } else {
            lt + (ctx.scenario_offset - lt) * quintic((d - hold_end) / l_ret)
        };
        let s_check = ctx.track.wrap_s(perceived_s + d);
        let (r, l) = ctx.corridor.limit_bounds(s_check);
        let t_car = ctx.trajectory.t_at(s_check) + offset;
        if !(r + m <= t_car && t_car <= l - m) {
            return false;
        }
    }
    true
}

/// The lateral target beside the flagged car `c` (contract 4.3): the same two candidates
/// `c.t +- w_clear` and the same choice rule as the emergency Avoidance, with the path-shaped
/// limit check (i), other cars checked only from 20 m behind up to alongside
/// (ii), and no target while the car still moves sideways. `None` while no side is feasible.
pub(crate) fn evaluate_lateral_target(
    c: &PerceivedCar,
    perceived_s: f64,
    v_self: f64,
    reaction_time: f64,
    ctx: &HazardContext<'_>,
    view: &TrafficView,
) -> Option<f64> {
    if c.t_dot.abs() > T_DOT_SETTLED_MPS {
        return None;
    }
    let g = candidate_geom(c, perceived_s, v_self, ctx);
    let cur = ctx.committed_offset.map_or(0.0, |p| p.target());

    let try_side = |target_t: f64| -> Option<f64> {
        let lt = side_offset(target_t, ctx, &g);
        // (i) the path the Planner will drive stays inside the limits.
        if !path_fits_limits(lt, cur, &g, perceived_s, v_self, reaction_time, ctx) {
            return None;
        }
        // (ii) other cars from behind up to alongside do not overlap the target; a car behind
        // that does not close on the ego does not count (A1.1). A car ahead on the same target
        // is the in-path speed law's business.
        if eye::rear_blocked(target_t, c.id, perceived_s, v_self, ctx, view) {
            return None;
        }
        // (iii) the approach transition fits the gap (unchanged).
        let l_trans = offset_transition_length(lt - cur, v_self, reaction_time, ctx.envelope);
        if g.gap - g.hl_sum - v_self * ctx.preview_delay_s < l_trans {
            return None;
        }
        Some(lt)
    };

    let [tl, tr] = side_targets(c, &g, ctx);
    match (try_side(tl), try_side(tr)) {
        (Some(l), Some(r)) => {
            if (l - cur).abs() <= (r - cur).abs() {
                Some(l)
            } else {
                Some(r)
            }
        }
        (Some(l), None) => Some(l),
        (None, Some(r)) => Some(r),
        (None, None) => None,
    }
}

/// The approach cap behind a flagged car (A1.2): for a flagged car `c` ahead
/// (`0 <= ds <= hazard_range`), in path or overlapping on the committed path, that the ego is not
/// passing by eye (`passing`), with `g` its bumper gap,
/// `v <= max(0, v_c) + min(sqrt(V_EYE^2 + 2 A_STAND max(0, g - D_EYE)), sqrt(2 A_STAND max(0, g - D_WAIT)))`,
/// the minimum over such cars. A car arrives at `D_EYE` at no more than `V_EYE` and starts the
/// pass by eye there; if that finds no side it stops at `D_WAIT`. `None` when no flagged car
/// qualifies.
pub(crate) fn approach_cap(
    view: &TrafficView,
    v_self: f64,
    entry_path: &PathCtx<'_>,
    ctx: &HazardContext<'_>,
    passing: Option<u32>,
) -> Option<f64> {
    let range = hazard_range(v_self);
    let mut cap: Option<f64> = None;
    for c in view.relative_cars(ctx.track) {
        if !flagged(ctx.hazards, c.id) || passing == Some(c.id) || !(0.0..=range).contains(&c.ds) {
            continue;
        }
        let (in_path, overlapping) = entry_path.relation(&c);
        if !(in_path || overlapping) {
            continue;
        }
        let g = bumper_gap(&c, ctx.ego_half_length);
        let creep = (V_EYE * V_EYE + 2.0 * A_STAND * (g - D_EYE).max(0.0)).sqrt();
        let wait = (2.0 * A_STAND * (g - D_WAIT).max(0.0)).sqrt();
        let v = c.s_dot.max(0.0) + creep.min(wait);
        cap = Some(cap.map_or(v, |x: f64| x.min(v)));
    }
    cap
}

/// Whether a flagged car is in the yellow zone of the ego: `ds` in `[-50 m, +200 m]`
/// (contract 4.4). Then the speed is capped at [`YELLOW_FACTOR`] of the profile and
/// Engagement is suppressed.
pub(crate) fn in_yellow_zone(view: &TrafficView, ctx: &HazardContext<'_>) -> bool {
    view.relative_cars(ctx.track)
        .any(|c| flagged(ctx.hazards, c.id) && (-YELLOW_BEHIND_M..=YELLOW_AHEAD_M).contains(&c.ds))
}

/// Whether a flagged car is within `ds` in `[-50 m, hazard_range(v)]` of the ego (A1.5): the
/// unflagged emergency Avoidance then chooses no lateral target for a car that has not spun.
/// False at once, without touching the view, when no car is flagged.
pub(crate) fn in_hazard_zone(view: &TrafficView, v_self: f64, ctx: &HazardContext<'_>) -> bool {
    if !ctx.hazards.iter().any(|&h| h) {
        return false;
    }
    let range = hazard_range(v_self);
    view.relative_cars(ctx.track)
        .any(|c| flagged(ctx.hazards, c.id) && (-YELLOW_BEHIND_M..=range).contains(&c.ds))
}

/// What the flagged cars near the ego do to its speed and its racing (contract 4.4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NearHazard {
    /// The speed cap [m/s]: the approach cap and the yellow limit, whichever applies (the
    /// minimum when both do).
    pub cap: Option<f64>,
    /// A flagged car is in the yellow zone: Engagement is suppressed.
    pub yellow: bool,
}

/// The yellow limit over the zone of the flagged cars (A2.2). For each flagged car H with
/// `ds_H` in `[-50 m, look_ahead(v) + 200 m]`, the zone stations are H's own station (if ahead)
/// and the stations in 5 m steps from `max(ego, s_H - 200 m)` to `s_H + 50 m`; the cap is
/// `min over stations of sqrt((0.85 v_profile(s'))^2 + 2 A_Y max(0, d - v tau))` with `d` the
/// distance from the ego to the station, taken over every such H. A real yellow is a limit on the
/// zone met on entry: the car has slowed before it reaches the zone's stations. `s_ego` is the
/// ego's station [m], `tau` its reaction lag [s]. `None` when no flagged car qualifies.
pub(crate) fn yellow_cap(
    view: &TrafficView,
    s_ego: f64,
    v_self: f64,
    tau: f64,
    ctx: &HazardContext<'_>,
) -> Option<f64> {
    let reach = look_ahead(v_self) + HAZARD_RANGE_M;
    let lag = v_self.max(0.0) * tau;
    let mut cap: Option<f64> = None;
    for h in view.relative_cars(ctx.track) {
        if !flagged(ctx.hazards, h.id) || !(-YELLOW_BEHIND_M..=reach).contains(&h.ds) {
            continue;
        }
        let mut station = |d: f64| {
            let v_p = YELLOW_FACTOR * ctx.speed_profile.v_at(ctx.track.wrap_s(s_ego + d));
            let v = (v_p * v_p + 2.0 * A_YELLOW * (d - lag).max(0.0)).sqrt();
            cap = Some(cap.map_or(v, |x: f64| x.min(v)));
        };
        if h.ds >= 0.0 {
            station(h.ds);
        }
        let start = (h.ds - HAZARD_RANGE_M).max(0.0);
        let end = h.ds + YELLOW_BEHIND_M;
        let n = ((end - start) / YELLOW_STATION_STEP_M).ceil() as usize;
        for k in 0..=n {
            station((start + k as f64 * YELLOW_STATION_STEP_M).min(end));
        }
    }
    cap
}

/// The approach cap and the yellow zone of the flagged cars in `view`. `s_ego` is the ego's
/// station [m], `tau` its reaction lag [s]; `passing` the car being passed by eye.
pub(crate) fn near_hazard(
    view: &TrafficView,
    s_ego: f64,
    v_self: f64,
    tau: f64,
    entry_path: &PathCtx<'_>,
    ctx: &HazardContext<'_>,
    passing: Option<u32>,
) -> NearHazard {
    let approach = approach_cap(view, v_self, entry_path, ctx, passing);
    let yellow = in_yellow_zone(view, ctx);
    let limit = yellow_cap(view, s_ego, v_self, tau, ctx);
    let cap = match (approach, limit) {
        (Some(a), Some(y)) => Some(a.min(y)),
        (a, y) => a.or(y),
    };
    NearHazard { cap, yellow }
}

/// No passing in a yellow zone (A2.3, in the station frame by A3.2, no overlap by A3.3; the ego
/// is not the retiring car). A running car `c` ahead within `look_ahead(v)`, at any lateral
/// position, whose centre is inside the track limits at its station, is a car to follow when the ego
/// is in a yellow zone (`ds_H` in `[-50, +200]`) or `c` is: `ds_H - c.ds` in `[-50, +200]`, or in
/// `(+200, +400]` with `c.s_dot < 0.5 v_profile(s_c)` (the tail of a long queue). With
/// `f = clamp(1 - kappa_c(s_ego) t_ego, 0.5, 1)` (the ego's station rate is `v / f`):
/// - bumper gap `g > 0`: `v <= f sqrt(max(0, v_c)^2 + 2 A_Q max(0, g - D0 - (v / f) tau))` (A3.2);
/// - `g <= 0` and `c`'s centre ahead of the ego's (`c.ds > 0`, or `c.ds == 0` and `c.id < ego_id`):
///   `v <= f max(0, v_c - V_DROP)` (A3.3): the car behind drops back until `g > 0`. Of two
///   overlapping cars exactly one is bound.
///
/// The minimum over such cars. A flagged car and a car off the track (or in the pit lane) are not
/// counted. `None` when no car qualifies, and at once without a flagged car.
pub(crate) fn queue_cap(
    view: &TrafficView,
    s_ego: f64,
    v_self: f64,
    tau: f64,
    ego_t: f64,
    ego_id: u32,
    ctx: &HazardContext<'_>,
) -> Option<f64> {
    let hz: Vec<f64> = view
        .relative_cars(ctx.track)
        .filter(|c| flagged(ctx.hazards, c.id))
        .map(|c| c.ds)
        .collect();
    if hz.is_empty() {
        return None;
    }
    let ego_in_zone = hz
        .iter()
        .any(|d| (-YELLOW_BEHIND_M..=YELLOW_AHEAD_M).contains(d));
    let reach = look_ahead(v_self);
    let f = (1.0 - eye::centreline_curvature(ctx.track, s_ego) * ego_t).clamp(0.5, 1.0);
    let mut cap: Option<f64> = None;
    for c in view.relative_cars(ctx.track) {
        if flagged(ctx.hazards, c.id) || c.ds > reach {
            continue;
        }
        let g = bumper_gap(&c, ctx.ego_half_length);
        // An overlapping car binds the ego only when its centre is the one ahead.
        if g <= 0.0 && !(c.ds > 0.0 || (c.ds == 0.0 && c.id < ego_id)) {
            continue;
        }
        let s_c = ctx.track.wrap_s(s_ego + c.ds);
        let (r, l) = ctx.corridor.limit_bounds(s_c);
        if !(r <= c.t && c.t <= l) {
            continue;
        }
        let counts = ego_in_zone
            || hz.iter().any(|&dh| {
                let rel = dh - c.ds;
                (-YELLOW_BEHIND_M..=YELLOW_AHEAD_M).contains(&rel)
                    || (rel > YELLOW_AHEAD_M
                        && rel <= QUEUE_TAIL_M
                        && c.s_dot < 0.5 * ctx.speed_profile.v_at(s_c))
            });
        if !counts {
            continue;
        }
        let v = if g > 0.0 {
            let v_c = c.s_dot.max(0.0);
            let room = (g - D0_M - (v_self.max(0.0) / f) * tau).max(0.0);
            f * (v_c * v_c + 2.0 * A_QUEUE * room).sqrt()
        } else {
            f * (c.s_dot - V_DROP).max(0.0)
        };
        cap = Some(cap.map_or(v, |x: f64| x.min(v)));
    }
    cap
}

/// Flagged caps at the pedals (A3.6): the speed above its cap at which the brake starts [m/s] ...
const PEDAL_DEADBAND_MPS: f64 = 0.3;
/// ... the brake per m/s above that ...
const PEDAL_GAIN: f64 = 0.3;
/// ... and its largest value.
const PEDAL_BRAKE_MAX: f64 = 0.5;

/// The pedals after a flagged cap `v_hz` (A3.6): above the cap the throttle is 0; more than
/// [`PEDAL_DEADBAND_MPS`] above it the brake is at least `min(0.5, 0.3 (speed - v_hz - 0.3))`. A
/// car at its cap is untouched. Returns `(throttle, brake)`.
pub(crate) fn pedal_cut(speed: f64, v_hz: f64, throttle: f64, brake: f64) -> (f64, f64) {
    let over = speed - v_hz;
    let throttle = if over > 0.0 { 0.0 } else { throttle };
    let brake = if over > PEDAL_DEADBAND_MPS {
        brake.max((PEDAL_GAIN * (over - PEDAL_DEADBAND_MPS)).min(PEDAL_BRAKE_MAX))
    } else {
        brake
    };
    (throttle, brake)
}

/// Contract OV1: the deadband of the hard-bound pedal response [m/s].
pub(crate) const OV_DEADBAND_MPS: f64 = 0.3;
/// Contract OV1: brake per m/s above the hard bound beyond the deadband.
pub(crate) const OV_GAIN: f64 = 0.4;
/// Contract OV1: the largest brake the hard-bound response asks for (the lock release covers the rest).
pub(crate) const OV_BRAKE_MAX: f64 = 0.8;

/// Contract OV1 P1: the pedal response to a speed `over` [m/s] above the hard bound. Above it the
/// throttle is cut; beyond the deadband the brake is at least `min(OV_BRAKE_MAX, OV_GAIN (over -
/// OV_DEADBAND_MPS))`. Only lowers the throttle and only raises the brake; at or below the bound
/// (and for an infinite bound, `over = -inf`) both pedals are returned unchanged.
pub(crate) fn bound_pedal(over: f64, throttle: f64, brake: f64) -> (f64, f64) {
    let throttle = if over > 0.0 { 0.0 } else { throttle };
    let brake = if over > OV_DEADBAND_MPS {
        brake.max((OV_GAIN * (over - OV_DEADBAND_MPS)).min(OV_BRAKE_MAX))
    } else {
        brake
    };
    (throttle, brake)
}

#[cfg(test)]
mod ov1_tests {
    use super::*;

    #[test]
    fn bound_pedal_only_lowers_the_throttle_and_raises_the_brake() {
        // At or below the bound (and an infinite bound): untouched, bitwise.
        for over in [f64::NEG_INFINITY, -2.0, 0.0] {
            let (t, b) = bound_pedal(over, 0.7, 0.1);
            assert_eq!(
                (t.to_bits(), b.to_bits()),
                (0.7_f64.to_bits(), 0.1_f64.to_bits())
            );
        }
        // Inside the deadband: only the throttle is cut.
        assert_eq!(bound_pedal(0.2, 0.7, 0.1), (0.0, 0.1));
        // Beyond: the brake rises with the overshoot, capped, never lowered.
        let (_, b1) = bound_pedal(1.3, 0.7, 0.0);
        assert!((b1 - 0.4).abs() < 1e-12, "{b1}");
        let (_, b2) = bound_pedal(2.3, 0.7, 0.0);
        assert!(b2 > b1 && (b2 - 0.8).abs() < 1e-12, "{b2}");
        assert_eq!(bound_pedal(10.0, 0.7, 0.0).1, OV_BRAKE_MAX);
        assert_eq!(bound_pedal(1.3, 0.0, 0.9).1, 0.9);
        let mut last = 0.0;
        for k in 0..100 {
            let (t, b) = bound_pedal(0.05 * k as f64, 0.5, 0.0);
            assert!(b >= last && t <= 0.5);
            last = b;
        }
    }
}

#[cfg(all(test, feature = "serde"))]
mod tests;

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
