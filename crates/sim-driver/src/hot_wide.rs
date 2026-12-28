//! Contract HW1 (`docs/overtaking-inventory.md` L): a car entering a corner too fast runs wide.
//!
//! At `x` times the line's speed the same lateral acceleration holds a radius `x²` times the
//! line's. The driver takes part of the excess off with the scrub (LB1); the rest, `x_r`, makes
//! the arc wider. An arc of radius `R x_r²`, tangent to the line at the turn-in, lies outside the
//! line at the tightest point by `R (x_r² − 1)(1 − cos φ)`, `φ` the line's heading change from the
//! turn-in to there (capped at a right angle: past it the car is beside the apex, not further out).
//! The driver keeps the car on the road: the offset is at most the room to the outside limit.
//! Pure geometry of the reference line; nothing here draws a random number or keeps state.

use crate::planner::clamp_target;
use sim_line::{Corridor, Trajectory};
use sim_math::DetMath;
use sim_track::Track;

/// Curvature from which the line counts as turning [1/m] (the turn-in of `driver::TURN_IN_KAPPA`).
const KAPPA_TURN: f64 = 0.004;
/// The tightest point is searched this far before and after the given apex [m].
const APEX_SEARCH_BACK_M: f64 = 150.0;
const APEX_SEARCH_ON_M: f64 = 100.0;
/// Longest scan back from the tightest point to the turn-in [m].
const SCAN_BACK_M: f64 = 300.0;
/// Longest scan on from the tightest point to the corner's end [m].
const SCAN_ON_M: f64 = 200.0;
/// Scan step [m].
const STEP_M: f64 = 1.0;
/// The share of the excess speed the scrub takes off (LB1 `CM_HOT_K`).
pub(crate) const SCRUB_SHARE: f64 = 0.5;
/// Distance kept from the outside limit [m].
const EDGE_MARGIN_M: f64 = 1.0;
/// After the tightest point the wide line ends once the road leaves less than this outside the
/// line [m] (the line itself is at the outside: the car is back on it).
pub(crate) const END_OFFSET_M: f64 = 0.1;
/// Step and longest reach of the look ahead for the room [m].
const LOOK_STEP_M: f64 = 5.0;
const LOOK_MAX_M: f64 = 200.0;

/// How far wide a hot entry runs at one corner, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HotWide {
    /// Offset of the target toward the outside, signed in `t` (`+t` left) [m].
    pub offset: f64,
    /// The turn-in station (wrapped).
    pub s_turn_in: f64,
    /// The tightest point (wrapped).
    pub s_apex: f64,
    /// The station after the tightest point at which the line stops turning (wrapped).
    pub s_end: f64,
}

/// The wide line of an entry `x` times the line speed at the corner around `s_apex`, for a car of
/// half width `half_width`. `None` without a turning corner there or for `x <= 1`.
pub(crate) fn hot_wide(
    track: &Track,
    traj: &Trajectory,
    corridor: &Corridor,
    half_width: f64,
    s_apex: f64,
    x: f64,
) -> Option<HotWide> {
    if !(x > 1.0) {
        return None;
    }
    // The tightest point near the apex.
    let mut s_k = s_apex;
    let mut k_max = 0.0f64;
    let mut d = -APEX_SEARCH_BACK_M;
    while d <= APEX_SEARCH_ON_M {
        let k = traj.curvature_at(track.wrap_s(s_apex + d));
        if k.abs() > k_max.abs() {
            k_max = k;
            s_k = s_apex + d;
        }
        d += STEP_M;
    }
    if k_max.abs() < KAPPA_TURN {
        return None;
    }
    let same = |k: f64| k.abs() >= KAPPA_TURN && k.signum() == k_max.signum();
    let mut back = 0.0;
    let mut phi = 0.0;
    while back < SCAN_BACK_M {
        let k = traj.curvature_at(track.wrap_s(s_k - back - STEP_M));
        if !same(k) {
            break;
        }
        phi += k.abs() * STEP_M;
        back += STEP_M;
    }
    let mut on = 0.0;
    while on < SCAN_ON_M && same(traj.curvature_at(track.wrap_s(s_k + on + STEP_M))) {
        on += STEP_M;
    }
    let x_r = 1.0 + (1.0 - SCRUB_SHARE) * (x - 1.0);
    let r = 1.0 / k_max.abs();
    let wide = r * (x_r * x_r - 1.0) * (1.0 - phi.min(std::f64::consts::FRAC_PI_2).dcos());
    // The room to the outside limit at the tightest point.
    let s_kw = track.wrap_s(s_k);
    let t_line = traj.t_at(s_kw);
    let outward = -k_max.signum();
    let t_edge = clamp_target(corridor, Some(half_width), s_kw, t_line + outward * 1.0e3);
    let room = ((t_edge - t_line) * outward - EDGE_MARGIN_M).max(0.0);
    let wide = wide.min(room);
    (wide > 0.0).then_some(HotWide {
        offset: outward * wide,
        s_turn_in: track.wrap_s(s_k - back),
        s_apex: track.wrap_s(s_k),
        s_end: track.wrap_s(s_k + on),
    })
}

impl HotWide {
    /// The outward offset at `s`, kept `EDGE_MARGIN_M` inside the limit for a car of half width
    /// `half_width` (0 where the line itself is that close to the outside).
    /// The driver looks `look_m` ahead (the length it needs to come back across): the offset
    /// is the smallest room over that stretch.
    pub(crate) fn offset_at(
        &self,
        track: &Track,
        traj: &Trajectory,
        corridor: &Corridor,
        half_width: f64,
        s: f64,
        look_m: f64,
    ) -> f64 {
        let side = self.offset.signum();
        let room_at = |x: f64| {
            let x = track.wrap_s(x);
            let t_line = traj.t_at(x);
            let t_edge = clamp_target(corridor, Some(half_width), x, t_line + side * 1.0e3);
            ((t_edge - t_line) * side - EDGE_MARGIN_M).max(0.0)
        };
        let mut room = room_at(s);
        let mut d = LOOK_STEP_M;
        while d <= look_m.min(LOOK_MAX_M) {
            room = room.min(room_at(s + d));
            d += LOOK_STEP_M;
        }
        side * self.offset.abs().min(room)
    }

    /// The car at `s` is at or past the turn-in (within the corner's reach).
    pub(crate) fn started(&self, track: &Track, s: f64) -> bool {
        let d = track.signed_delta_s(self.s_turn_in, s);
        d >= 0.0 && d <= SCAN_BACK_M + SCAN_ON_M
    }

    /// The car at `s` is past the tightest point.
    pub(crate) fn after_apex(&self, track: &Track, s: f64) -> bool {
        track.signed_delta_s(self.s_apex, s) > 0.0
    }

    /// The car at `s` is past the corner's end (the line no longer turns): the wide line is over.
    pub(crate) fn past(&self, track: &Track, s: f64) -> bool {
        let d = track.signed_delta_s(self.s_end, s);
        d > 0.0 && d < SCAN_BACK_M + SCAN_ON_M
    }

    /// Whether the station `s` is between the turn-in and the corner's end.
    pub(crate) fn covers(&self, track: &Track, s: f64) -> bool {
        track.signed_delta_s(self.s_turn_in, s) >= 0.0 && track.signed_delta_s(s, self.s_end) >= 0.0
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
