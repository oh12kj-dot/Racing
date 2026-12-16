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
//! * **Conflict station `s_x`** (redesign §2.2 item 5, the abort station of every attack): the
//!   first station of `[s_brake(C), s_exit(C) + HOLD_PROBE_M]`, scanned every [`SCAN_STEP_M`],
//!   where the realised attack line and the lead's expected line are closer than the
//!   required lateral distance ([`conflict_station`]); `s_exit + HOLD_PROBE_M` when they never are.
//! * **Two wide.** Over `[s_x, s_exit]` the track-limit width holds both cars side by side
//!   ([`two_wide_ok`]).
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

pub(crate) fn decreasing(track: &Track, profile: &SpeedProfile, x: f64) -> bool {
    profile.v_at(track.wrap_s(x + SCAN_STEP_M)) < profile.v_at(track.wrap_s(x)) - BRAKE_DROP_EPS_MPS
}

/// The next braking zone whose start lies ahead of `s`, scanning one lap.
/// Whether the station `s` is inside a braking zone of the reference profile (overtaking v2
/// step 4: the entry of a zone is the first such station).
pub(crate) fn in_braking_zone(track: &Track, profile: &SpeedProfile, s: f64) -> bool {
    decreasing(track, profile, s)
}

/// Stable key for the braking onset seen by a relative scan. The absolute grid wraps at the
/// track seam, whose last interval can be shorter than the other intervals.
pub(crate) fn braking_zone_key(track: &Track, profile: &SpeedProfile, estimated_s: f64) -> i64 {
    let count = (track.length() / SCAN_STEP_M).ceil() as i64;
    let s = track.wrap_s(estimated_s);
    let cell = (s / SCAN_STEP_M).floor() as i64;
    (cell - 2..=cell + 1)
        .map(|k| k.rem_euclid(count))
        .filter(|&k| {
            decreasing(track, profile, k as f64 * SCAN_STEP_M)
                && !decreasing(
                    track,
                    profile,
                    (k - 1).rem_euclid(count) as f64 * SCAN_STEP_M,
                )
        })
        .min_by(|a, b| {
            let distance = |&k: &i64| track.signed_delta_s(s, k as f64 * SCAN_STEP_M).abs();
            distance(a).total_cmp(&distance(b))
        })
        .unwrap_or(cell)
}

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

/// Whether `s` is a power-limited station of the reference (Phase 5 A+B, A1/A2): the reference
/// line is straight there (`|kappa| < KAPPA_STRAIGHT`), the profile does not decrease (no braking
/// zone). The felt slipstream raises the physical speed limit only at such stations.
pub(crate) fn power_limited(
    track: &Track,
    trajectory: &Trajectory,
    profile: &SpeedProfile,
    s: f64,
) -> bool {
    trajectory.curvature_at(track.wrap_s(s)).abs() < KAPPA_STRAIGHT
        && !decreasing(track, profile, s)
}

/// Contract PL1 (`docs/overtaking-inventory.md` N): the profile sits this far below the station's
/// lateral-grip speed where the speed is set by the power, not the grip.
const PL_GRIP_MARGIN: f64 = 0.98;

/// Contract PL1: power-limited by the grip instead of the curvature. As [`power_limited`] where the
/// curvature is below [`KAPPA_STRAIGHT`]; above it, also where the reference speed is below
/// `PL_GRIP_MARGIN` times the lateral-grip speed `sqrt(a_lat_max / |kappa|)` (a flat-out kink).
pub(crate) fn power_limited_by_grip(
    track: &Track,
    trajectory: &Trajectory,
    profile: &SpeedProfile,
    envelope: &sim_line::PerformanceEnvelope,
    s: f64,
) -> bool {
    let s = track.wrap_s(s);
    if decreasing(track, profile, s) {
        return false;
    }
    let k = trajectory.curvature_at(s);
    if k.abs() < KAPPA_STRAIGHT {
        return true;
    }
    let v = profile.v_at(s);
    let a_lat = envelope.max_lat_accel(v, 0.0, 1.0, k.signum());
    v < PL_GRIP_MARGIN * (a_lat / k.abs()).sqrt()
}

/// The dive window's reach before the braking point, in seconds of travel (GT Amendment 1).
pub(crate) const T_DIVE_PRE_S: f64 = 1.0;
/// The dive window's reach into the braking zone, as a fraction of the zone's length.
pub(crate) const DIVE_FRAC: f64 = 0.3;

/// The braking zone of the dive window (GT Amendment 1): `(d_start, d_end)` as distances from `s`
/// (`d_start` is negative once the braking point is passed) when `s` lies in
/// `[s_brake - v T_DIVE_PRE_S, s_brake + DIVE_FRAC L_brake]`, `L_brake` the length of the zone's
/// decreasing run of the profile; `None` outside the window. Before the zone the next zone counts;
/// inside it the zone the car is in.
pub(crate) fn dive_window(
    track: &Track,
    profile: &SpeedProfile,
    s: f64,
    v: f64,
) -> Option<(f64, f64)> {
    let limit = (track.length() / SCAN_STEP_M).ceil() as usize;
    if decreasing(track, profile, s) {
        let mut back = 0usize;
        while back < limit && decreasing(track, profile, s - (back + 1) as f64 * SCAN_STEP_M) {
            back += 1;
        }
        let mut fwd = 1usize;
        while fwd < 2 * limit && decreasing(track, profile, s + fwd as f64 * SCAN_STEP_M) {
            fwd += 1;
        }
        let behind = back as f64 * SCAN_STEP_M;
        let ahead = fwd as f64 * SCAN_STEP_M;
        (behind <= DIVE_FRAC * (behind + ahead)).then_some((-behind, ahead))
    } else {
        let a = braking_ahead(track, profile, s);
        let (d0, d1) = (a.start?, a.end?);
        (d0 <= v.max(0.0) * T_DIVE_PRE_S).then_some((d0, d1))
    }
}

/// Distance from `s` to the exit of the corner the car is in or approaches (the room obligation's
/// end, B2): inside a braking zone the corner of that zone, otherwise the corner of the next one.
/// `None` without a braking zone in a lap.
pub(crate) fn next_corner_exit(
    track: &Track,
    trajectory: &Trajectory,
    profile: &SpeedProfile,
    s: f64,
) -> Option<f64> {
    let ahead = braking_ahead(track, profile, s);
    if ahead.in_zone {
        let limit = 2 * (track.length() / SCAN_STEP_M).ceil() as usize;
        let mut e = 1usize;
        while e < limit && decreasing(track, profile, s + e as f64 * SCAN_STEP_M) {
            e += 1;
        }
        return Some(corner_ahead(track, trajectory, s, 0.0, e as f64 * SCAN_STEP_M).exit);
    }
    let (d0, d1) = (ahead.start?, ahead.end?);
    Some(corner_ahead(track, trajectory, s, d0, d1).exit)
}

/// Whether the reference line at `s` is straight and the ego is outside a braking zone. Test
/// fixtures only: the committed pass has no straight/braking trigger (redesign §3).
#[cfg(test)]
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
    if snapshot.ego_id() == 20 && (2948.0..2965.0).contains(&s)
        && std::env::var_os("RACING_GT3_SETTLED_ATTACK_SHADOW").is_some()
    {
        let cases = [0_u64, 1, 2, 3, 5, 8].map(|ticks| {
            let extra = snapshot.audit_with_extra_age(ticks);
            let age = extra.age_ticks().unwrap_or(0) as f64 * SIM_DT;
            let r = check_traffic(ctx, &TrafficQuery {
                snapshot: &extra, path: &lateral, start_s: ctx.track.wrap_s(s + v * age),
                length, speed: v, reaction_time, passer: None,
            });
            (ticks, r.reason, r.conflict_time)
        });
        eprintln!("gtaudit_t s={:.6} gapage={:?} length={:.5} cases={:?}", s, snapshot.age_ticks(), length, cases);
    }
    report.reason == TrafficReason::Ok
}

/// Extra width over the two car bodies and the side clearance that a corner needs for two cars
/// to run side by side [m]: 2 x (0.5 m body-aware engagement margin + 0.2 m corridor safety).
pub(crate) const W_TWO_EXTRA_M: f64 = 1.4;

/// The conflict station `s_x` of an attack as a distance from the ego station `s` [m]: the
/// first distance `d` in `[d_from, d_to]`, stepping [`SCAN_STEP_M`] from `d_from`, at which the
/// realised attack line `t_attack(x)` and the lead's expected line `t_lead(x)` (both functions of
/// the wrapped station `x = wrap_s(s + d)`) are closer than `required`; `d_to` when they never
/// are. Station math goes through `track.wrap_s`, so a scan across the lap boundary is the same
/// scan.
pub(crate) fn conflict_station(
    track: &Track,
    s: f64,
    d_from: f64,
    d_to: f64,
    required: f64,
    t_attack: &dyn Fn(f64) -> f64,
    t_lead: &dyn Fn(f64) -> f64,
) -> f64 {
    let mut k = 0usize;
    loop {
        let d = d_from + k as f64 * SCAN_STEP_M;
        if d > d_to {
            return d_to;
        }
        let x = track.wrap_s(s + d);
        if (t_attack(x) - t_lead(x)).abs() < required {
            return d;
        }
        k += 1;
    }
}

/// Track-limit width that two cars need side by side [m]: both bodies, the side clearance
/// and `extra` ([`W_TWO_EXTRA_M`] at risk 0, scaled by the attacker's risk, Amendment R1).
pub(crate) fn two_wide_width(
    ego_half_width: f64,
    opp_half_width: f64,
    clearance: f64,
    extra: f64,
) -> f64 {
    2.0 * (ego_half_width + opp_half_width) + clearance + extra
}

/// Two-wide check: over the distances `[d_x, d_exit]` from the ego station `s` (stepping
/// [`SCAN_STEP_M`] from `d_x`, both ends sampled) the track-limit width `width_at(x)` (the
/// limits, not the racing corridor; `x` is the wrapped station) is at least `needed`. An empty
/// range (`d_x > d_exit`: the lines never converge) passes.
pub(crate) fn two_wide_ok(
    track: &Track,
    s: f64,
    d_x: f64,
    d_exit: f64,
    needed: f64,
    width_at: &dyn Fn(f64) -> f64,
) -> bool {
    if d_x > d_exit {
        return true;
    }
    let mut k = 0usize;
    loop {
        let d = d_x + k as f64 * SCAN_STEP_M;
        if d >= d_exit {
            break;
        }
        if width_at(track.wrap_s(s + d)) < needed {
            return false;
        }
        k += 1;
    }
    width_at(track.wrap_s(s + d_exit)) >= needed
}

/// Hold probe appended to the attack transition when gate T and gate G look ahead [m].
pub(crate) const HOLD_PROBE_M: f64 = PROBE_M;

#[cfg(test)]
mod tests;
