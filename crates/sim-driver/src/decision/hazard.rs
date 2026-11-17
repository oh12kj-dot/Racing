//! Track hazards (`docs/stopped-car-on-track.md`): a car that race control has retired on the
//! track.
//!
//! Everything here is gated by the per-car hazard flag of the observation
//! ([`crate::DriverObservation::track_hazards`]). With no flag set no function of this module is
//! reached by the Driver or the Decision with a result that changes anything, no random number
//! is drawn, and the output is bitwise what it was before.
//!
//! - [`RetireStop`]: the retiring car brakes moderately and pulls to the nearer track edge
//!   (contract 4.2).
//! - The flagged Avoidance variant of the other cars: entry, hold and the path-shaped lateral
//!   target check (contract 4.3).
//! - The speed near a hazard: the stand-off and the yellow cap (contract 4.4).

use super::{
    candidate_geom, lateral_overlap, w_obj, CandidateGeom, HazardContext,
    LAT_FEAS_STEP_M, OTHER_CARS_REAR_M, W_CLEAR_MARGIN_M,
};
use crate::interaction::{bumper_gap, look_ahead, PathCtx};
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::planner::offset_transition_length;
use crate::traffic_view::TrafficView;
use sim_line::{Corridor, Trajectory};
use sim_track::Track;

/// Deceleration of the retiring car and the stop point it plans for [m/s^2].
pub(crate) const A_RETIRE: f64 = 4.0;
/// The retiring car parks with its body this far inside the track limit [m].
const PARK_MARGIN_M: f64 = 0.3;
/// How far ahead a flagged car is a hazard to avoid, at least [m].
pub(crate) const HAZARD_RANGE_M: f64 = 200.0;
/// Deceleration the stand-off cap plans for [m/s^2].
const A_STAND: f64 = 4.0;
/// Margin added to the transition length in the stand-off distance [m].
const S_STAND_EXTRA_M: f64 = 5.0;
/// The stand-off distance when neither side passes [m].
const S_STAND_NO_SIDE_M: f64 = 8.0;
/// The yellow zone starts this far behind a flagged car [m].
const YELLOW_BEHIND_M: f64 = 50.0;
/// The yellow zone ends this far ahead of a flagged car [m].
const YELLOW_AHEAD_M: f64 = HAZARD_RANGE_M;
/// The yellow cap: this fraction of the reference speed profile.
pub(crate) const YELLOW_FACTOR: f64 = 0.85;
/// No lateral target is chosen while the flagged car still moves sideways faster than this
/// [m/s].
const T_DOT_SETTLED_MPS: f64 = 0.3;

/// Whether car `id` carries a hazard flag (an empty slice or a missing index is not flagged).
pub(crate) fn flagged(hazards: &[bool], id: u32) -> bool {
    hazards.get(id as usize).copied().unwrap_or(false)
}

/// The retiring car's own plan, fixed on the first flagged tick (contract 4.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RetireStop {
    /// The station where it plans to stop [m].
    s_stop: f64,
    /// Whether it parks at the left limit (the limit nearer to its `t` when it began).
    park_left: bool,
}

impl RetireStop {
    /// Fixes the stop point `s + v^2 / (2 A_RETIRE)` and the park side from the true state.
    pub(crate) fn begin(track: &Track, corridor: &Corridor, s: f64, t: f64, v: f64) -> RetireStop {
        let v = v.max(0.0);
        let (right, left) = corridor.limit_bounds(track.wrap_s(s));
        RetireStop {
            s_stop: track.wrap_s(s + v * v / (2.0 * A_RETIRE)),
            park_left: (left - t) < (t - right),
        }
    }

    /// The speed cap `sqrt(2 A_RETIRE max(0, s_stop - s))` [m/s].
    pub(crate) fn speed_cap(&self, track: &Track, s: f64) -> f64 {
        let to_go = track.signed_delta_s(s, self.s_stop).max(0.0);
        (2.0 * A_RETIRE * to_go).sqrt()
    }

    /// The scenario offset toward the park side: the car's body `PARK_MARGIN_M` inside the
    /// limit at the stop point, relative to the reference line there [m].
    pub(crate) fn offset(
        &self,
        corridor: &Corridor,
        trajectory: &Trajectory,
        half_width: f64,
    ) -> f64 {
        let (right, left) = corridor.limit_bounds(self.s_stop);
        let t_park = if self.park_left {
            left - (half_width + PARK_MARGIN_M)
        } else {
            right + half_width + PARK_MARGIN_M
        };
        t_park - trajectory.t_at(self.s_stop)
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
/// limit check (i), other cars checked only from [`OTHER_CARS_REAR_M`] behind up to alongside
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
        // (ii) other cars from behind up to alongside do not overlap the target. A car ahead
        // on the same target is the in-path speed law's business.
        for other in view.relative_cars(ctx.track) {
            if other.id == c.id
                || !(-OTHER_CARS_REAR_M..=ctx.ego_half_length + other.half_length)
                    .contains(&other.ds)
            {
                continue;
            }
            let og = candidate_geom(&other, perceived_s, v_self, ctx);
            if lateral_overlap(&other, &og, ctx.ego_half_width, target_t, 0.0) {
                return None;
            }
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

/// The stand-off distance behind a flagged car [m]: the transition length of the smaller
/// lateral move among the sides that pass the limit check at the car's station alone, from
/// standstill, plus 5 m; 8 m when neither side passes (contract 4.4).
pub(crate) fn stand_off_distance(
    c: &PerceivedCar,
    perceived_s: f64,
    v_self: f64,
    reaction_time: f64,
    ctx: &HazardContext<'_>,
) -> f64 {
    let g = candidate_geom(c, perceived_s, v_self, ctx);
    let cur = ctx.committed_offset.map_or(0.0, |p| p.target());
    let (r, l) = ctx.corridor.limit_bounds(g.s_obj);
    let m = ctx.ego_half_width + W_CLEAR_MARGIN_M;
    let mut d_geo = f64::INFINITY;
    for target_t in side_targets(c, &g, ctx) {
        if r + m <= target_t && target_t <= l - m {
            d_geo = d_geo.min((side_offset(target_t, ctx, &g) - cur).abs());
        }
    }
    if d_geo.is_finite() {
        offset_transition_length(d_geo, 0.0, reaction_time, ctx.envelope) + S_STAND_EXTRA_M
    } else {
        S_STAND_NO_SIDE_M
    }
}

/// The stand-off speed cap [m/s] (contract 4.4): while a flagged car ahead within the hazard
/// range is in path or overlapping on the committed path, `v <= max(0, v_c) + sqrt(2 A_STAND
/// max(0, bumper gap - S_STAND))`, the minimum over such cars. A car that cannot pass at speed
/// stays far enough back to pass from low speed instead of stopping at the minimum gap. `None`
/// when no flagged car qualifies.
pub(crate) fn stand_off_cap(
    view: &TrafficView,
    perceived: &PerceivedSelf,
    v_self: f64,
    reaction_time: f64,
    entry_path: &PathCtx<'_>,
    ctx: &HazardContext<'_>,
) -> Option<f64> {
    let range = hazard_range(v_self);
    let mut cap: Option<f64> = None;
    for c in view.relative_cars(ctx.track) {
        if !flagged(ctx.hazards, c.id) || !(0.0..=range).contains(&c.ds) {
            continue;
        }
        let (in_path, overlapping) = entry_path.relation(&c);
        if !(in_path || overlapping) {
            continue;
        }
        let s_stand = stand_off_distance(&c, perceived.s, v_self, reaction_time, ctx);
        let room = (bumper_gap(&c, ctx.ego_half_length) - s_stand).max(0.0);
        let v = c.s_dot.max(0.0) + (2.0 * A_STAND * room).sqrt();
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

/// What the flagged cars near the ego do to its speed and its racing (contract 4.4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NearHazard {
    /// The speed cap [m/s]: the stand-off cap and the yellow cap, whichever applies (the
    /// minimum when both do).
    pub cap: Option<f64>,
    /// A flagged car is in the yellow zone: Engagement is suppressed.
    pub yellow: bool,
}

/// The stand-off cap and the yellow zone of the flagged cars in `view`. `v_profile` is the
/// reference speed profile at the ego's station [m/s].
pub(crate) fn near_hazard(
    view: &TrafficView,
    perceived: &PerceivedSelf,
    v_self: f64,
    reaction_time: f64,
    v_profile: f64,
    entry_path: &PathCtx<'_>,
    ctx: &HazardContext<'_>,
) -> NearHazard {
    let stand_off = stand_off_cap(view, perceived, v_self, reaction_time, entry_path, ctx);
    let yellow = in_yellow_zone(view, ctx);
    let cap = match (stand_off, yellow) {
        (Some(a), true) => Some(a.min(YELLOW_FACTOR * v_profile)),
        (Some(a), false) => Some(a),
        (None, true) => Some(YELLOW_FACTOR * v_profile),
        (None, false) => None,
    };
    NearHazard { cap, yellow }
}

#[cfg(all(test, feature = "serde"))]
mod tests;
