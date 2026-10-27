//! Pure geometry of the Phase 5 attack (`docs/phase-5-overtaking.md`, P5-B): where the next
//! braking zone and corner are, which sides are available for a pull-out, and whether a
//! lateral path passes gates G and T. Nothing here keeps state, draws a random number or
//! writes a vehicle state; the phases themselves live in [`crate::engagement`].
//!
//! # Definitions (fixed; none chosen from outcomes)
//!
//! * **Braking zone.** A run of the reference speed profile that decreases over the 5 m scan
//!   step (the same test as the Pressure corner time). `brake_start` is its first station,
//!   `brake_end` the station where it stops decreasing (`s_brake_exit`).
//! * **Straight.** The ego is not inside a braking zone and the reference line's curvature at
//!   its station is below [`KAPPA_STRAIGHT`] (`R > 500 m`).
//! * **Corner exit.** The first station after `brake_end` from which the reference line's
//!   curvature stays below [`KAPPA_STRAIGHT`] for [`CORNER_EXIT_STRAIGHT_M`]. The **inside** of
//!   the corner is the side of the curvature at its largest magnitude between `brake_start`
//!   and the exit (a left corner, positive curvature, has its inside on the left, `+t`).
//! * **Attack target.** `t_att = t_lead +- (sum of the projected half widths + 0.6 m)`,
//!   expressed as an offset from the ego's reference trajectory at the lead's station, so the
//!   [`crate::planner::OffsetPath`] holds a constant offset from the racing line.
//! * **Attack line (Amendment 1).** The realised path: `t_att(s) = clamp_limits(t_ref(s) +
//!   offset(s))`, exactly what the Planner drives. On the inside of a corner it runs up to the
//!   corridor's inside limit.
//! * **Gate G (attack).** The sampled geometry gate on that realised path over the transition
//!   and the hold to the corner exit: containment is the corridor clamp itself (there is no
//!   body-clearance test), the offset denominator `1 - kappa q >= 0.5` and
//!   `|heading_add| <= 0.15 rad` hold over the span, and the curvature/envelope ratio holds over
//!   the transition and its probe at `min(v, reference speed)`; beyond it the Planner's
//!   offset-path lateral cap sets the corner speed.
//! * **Abort station.** Trigger (a): `s_brake_exit - L_ret - 5 m`. Trigger (b): the braking
//!   point (the clamped attack line meets the lead's racing line at the apex, so the pass
//!   needs a half-car overlap by then).
//! * **Gate T (attack).** Gate T over the transition plus the hold probe against every car
//!   except the latched lead (side clearance governs that one).

use crate::lateral::{check_geometry_realised, GeometryCtx, LateralPath, PROBE_M};
use crate::planner::OffsetPath;
use crate::snapshot::TrafficSnapshot;
use crate::traffic_gate::{check_traffic, TrafficQuery, TrafficReason};
use crate::SIM_DT;
use sim_line::{SpeedProfile, Trajectory};
use sim_track::Track;

/// Curvature below which the reference line counts as straight [1/m] (`R > 500 m`).
pub(crate) const KAPPA_STRAIGHT: f64 = 0.002;
/// Length over which the curvature must stay below [`KAPPA_STRAIGHT`] to end a corner [m].
pub(crate) const CORNER_EXIT_STRAIGHT_M: f64 = 30.0;
/// Longest span (to the corner exit) the attack plans over [m].
pub(crate) const SPAN_MAX_M: f64 = 2500.0;
/// Scan step of the braking zone and corner [m] (the Planner's horizon step).
pub(crate) const SCAN_STEP_M: f64 = 5.0;
/// Numerical tolerance of the "profile decreases" test [m/s].
const BRAKE_DROP_EPS_MPS: f64 = 1.0e-6;

/// The braking zone ahead of a station and where the ego is relative to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BrakingAhead {
    /// The ego is inside a braking zone (the profile decreases at its station).
    pub in_zone: bool,
    /// Distance to the start of the next braking zone [m] (`None` without one in a lap).
    pub start: Option<f64>,
    /// Distance to the end of that zone, `s_brake_exit` [m].
    pub end: Option<f64>,
}

fn decreasing(track: &Track, profile: &SpeedProfile, x: f64) -> bool {
    profile.v_at(track.wrap_s(x + SCAN_STEP_M)) < profile.v_at(track.wrap_s(x)) - BRAKE_DROP_EPS_MPS
}

/// The next braking zone whose start lies ahead of `s`, scanning one lap.
pub(crate) fn braking_ahead(track: &Track, profile: &SpeedProfile, s: f64) -> BrakingAhead {
    let steps = (track.length() / SCAN_STEP_M).ceil() as usize;
    let in_zone = decreasing(track, profile, s);
    let mut prev = in_zone;
    for k in 1..=steps {
        let d = k as f64 * SCAN_STEP_M;
        let cur = decreasing(track, profile, s + d);
        if cur && !prev {
            let mut e = k;
            while e < 2 * steps && decreasing(track, profile, s + e as f64 * SCAN_STEP_M) {
                e += 1;
            }
            return BrakingAhead {
                in_zone,
                start: Some(d),
                end: Some(e as f64 * SCAN_STEP_M),
            };
        }
        prev = cur;
    }
    BrakingAhead {
        in_zone,
        start: None,
        end: None,
    }
}

/// The corner that follows a braking zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CornerAhead {
    /// Distance from the ego to the corner exit [m].
    pub exit: f64,
    /// Sign of the curvature at its largest magnitude (`+1` left, `-1` right, `0` none): the
    /// side of the inside of the corner.
    pub inside_sign: f64,
}

/// The exit and inside side of the corner of the braking zone `[brake_start, brake_end]`
/// (distances from `s`).
pub(crate) fn corner_ahead(
    track: &Track,
    trajectory: &Trajectory,
    s: f64,
    brake_start: f64,
    brake_end: f64,
) -> CornerAhead {
    let kappa = |d: f64| trajectory.curvature_at(track.wrap_s(s + d));
    let mut best = 0.0_f64;
    let mut d = brake_start;
    while d <= brake_end {
        let k = kappa(d);
        if k.abs() > best.abs() {
            best = k;
        }
        d += SCAN_STEP_M;
    }
    // From the zone end, until the curvature has stayed low for the straight length.
    let need = (CORNER_EXIT_STRAIGHT_M / SCAN_STEP_M).ceil() as usize;
    let mut run = 0usize;
    let mut run_start = brake_end;
    let mut d = brake_end;
    let limit = brake_end + SPAN_MAX_M;
    let mut exit = limit;
    while d <= limit {
        let k = kappa(d);
        if k.abs() < KAPPA_STRAIGHT {
            if run == 0 {
                run_start = d;
            }
            run += 1;
            if run >= need {
                exit = run_start;
                break;
            }
        } else {
            run = 0;
            if k.abs() > best.abs() {
                best = k;
            }
        }
        d += SCAN_STEP_M;
    }
    let inside_sign = if best.abs() < KAPPA_STRAIGHT {
        0.0
    } else {
        best.signum()
    };
    CornerAhead { exit, inside_sign }
}

/// Whether the reference line at `s` is straight and the ego is outside a braking zone.
pub(crate) fn on_straight(
    track: &Track,
    trajectory: &Trajectory,
    ahead: &BrakingAhead,
    s: f64,
) -> bool {
    !ahead.in_zone && trajectory.curvature_at(track.wrap_s(s)).abs() < KAPPA_STRAIGHT
}

/// The target offset on `sign` side of the lead: `t_lead + sign (sum of projected half widths
/// + clearance)` less the reference trajectory at the lead's station.
pub(crate) fn attack_offset(
    trajectory: &Trajectory,
    track: &Track,
    s_lead: f64,
    t_lead: f64,
    sign: f64,
    required: f64,
) -> f64 {
    t_lead + sign * required - trajectory.t_at(track.wrap_s(s_lead))
}

/// Gate G for the attack path `path` from `s` over `length` metres, evaluated on the path the
/// Planner realises (the corridor clamp applied, [`check_geometry_realised`]): offset
/// denominator and heading change over `length`, and the curvature/envelope ratio over the first
/// `envelope_length` metres. `speed_at(s)` is the reference speed profile.
pub(crate) fn attack_geometry_ok(
    ctx: &GeometryCtx<'_>,
    v: f64,
    speed_at: &dyn Fn(f64) -> f64,
    path: &OffsetPath,
    s: f64,
    length: f64,
    envelope_length: f64,
) -> bool {
    check_geometry_realised(
        ctx,
        v,
        speed_at,
        &LateralPath::Offset(*path),
        s,
        length,
        envelope_length,
    )
    .pass
}

/// Gate T for `path` over `length` metres against the snapshot (already without any car
/// that the caller exempts). `Ok` only on [`TrafficReason::Ok`]: a conflict and an
/// incomplete answer both block.
pub(crate) fn traffic_ok(
    ctx: &GeometryCtx<'_>,
    snapshot: &TrafficSnapshot,
    path: &OffsetPath,
    s: f64,
    v: f64,
    length: f64,
    reaction_time: f64,
) -> bool {
    let age = snapshot.age_ticks().unwrap_or(0) as f64 * SIM_DT;
    let lateral = LateralPath::Offset(*path);
    let report = check_traffic(
        ctx,
        &TrafficQuery {
            snapshot,
            path: &lateral,
            start_s: ctx.track.wrap_s(s + v * age),
            length,
            speed: v,
            reaction_time,
            passer: None,
        },
    );
    report.reason == TrafficReason::Ok
}

/// Hold probe appended to the attack transition when gate T and gate G look ahead [m].
pub(crate) const HOLD_PROBE_M: f64 = PROBE_M;

#[cfg(test)]
mod tests;
