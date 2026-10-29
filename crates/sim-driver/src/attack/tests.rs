//! Unit tests of the attack geometry.

use super::*;
use sim_line::{Corridor, PerformanceEnvelope};
use sim_track::load_track;
use sim_vehicle::VehicleParams;

struct Fx {
    track: Track,
    corridor: Corridor,
    trajectory: Trajectory,
    envelope: PerformanceEnvelope,
    profile: SpeedProfile,
}

fn fx() -> Fx {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("tracks")
        .join("aoyama_ring.track.json");
    let track = load_track(path).expect("bundled circuit loads");
    let params = VehicleParams::from_json_str(include_str!(
        "../../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("spec loads");
    let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
    let trajectory = Trajectory::reference(&corridor, &track, 2.0);
    let envelope = PerformanceEnvelope::from_params(&params);
    let profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
    Fx {
        track,
        corridor,
        trajectory,
        envelope,
        profile,
    }
}

#[test]
fn the_next_braking_zone_is_a_decreasing_run_that_starts_ahead() {
    let fx = fx();
    let mut zones = 0;
    for k in 0..(fx.track.length() / 5.0) as usize {
        let s = k as f64 * 5.0;
        let a = braking_ahead(&fx.track, &fx.profile, s);
        let (Some(d0), Some(d1)) = (a.start, a.end) else {
            continue;
        };
        zones += 1;
        assert!(d0 > 0.0 && d1 > d0, "s {s}: {d0} {d1}");
        // The profile decreases at the start and across the run, and stops decreasing at
        // the end.
        assert!(decreasing(&fx.track, &fx.profile, s + d0));
        assert!(decreasing(&fx.track, &fx.profile, s + d1 - SCAN_STEP_M));
        assert!(!decreasing(&fx.track, &fx.profile, s + d1));
        // The station before the start is not in the run.
        assert!(!decreasing(&fx.track, &fx.profile, s + d0 - SCAN_STEP_M));
        assert_eq!(a.in_zone, decreasing(&fx.track, &fx.profile, s));
    }
    assert!(zones > 0, "the circuit has braking zones");
}

#[test]
fn inside_a_zone_the_next_zone_is_the_following_one() {
    let fx = fx();
    let s = (0..(fx.track.length() / 5.0) as usize)
        .map(|k| k as f64 * 5.0)
        .find(|&s| braking_ahead(&fx.track, &fx.profile, s).in_zone)
        .expect("a station in a braking zone");
    let a = braking_ahead(&fx.track, &fx.profile, s);
    assert!(a.in_zone);
    let d0 = a.start.expect("a later zone");
    // The zone the ego is in is skipped: its own end lies before the next start.
    let mut x = s;
    while decreasing(&fx.track, &fx.profile, x) {
        x += SCAN_STEP_M;
    }
    assert!(
        d0 >= x - s,
        "start {d0} is after the current zone end {}",
        x - s
    );
}

#[test]
fn the_inside_of_a_corner_is_the_side_of_its_curvature() {
    let fx = fx();
    let mut left = 0;
    let mut right = 0;
    for k in 0..(fx.track.length() / 5.0) as usize {
        let s = k as f64 * 5.0;
        let a = braking_ahead(&fx.track, &fx.profile, s);
        let (Some(d0), Some(d1)) = (a.start, a.end) else {
            continue;
        };
        let c = corner_ahead(&fx.track, &fx.trajectory, s, d0, d1);
        assert!(c.exit >= d1, "exit {} after the zone end {d1}", c.exit);
        assert!(c.exit <= d1 + SPAN_MAX_M);
        // The exit station is straight, and the curvature stays low from there.
        if c.exit < d1 + SPAN_MAX_M {
            for j in 0..(CORNER_EXIT_STRAIGHT_M / SCAN_STEP_M) as usize {
                let kappa = fx
                    .trajectory
                    .curvature_at(fx.track.wrap_s(s + c.exit + j as f64 * SCAN_STEP_M));
                assert!(kappa.abs() < KAPPA_STRAIGHT, "exit {}: {kappa}", c.exit);
            }
        }
        match c.inside_sign {
            x if x > 0.0 => left += 1,
            x if x < 0.0 => right += 1,
            _ => {}
        }
        if c.inside_sign != 0.0 {
            // Some station of the corner has that curvature sign beyond the threshold.
            let mut found = false;
            let mut d = d0;
            while d <= c.exit {
                let kappa = fx.trajectory.curvature_at(fx.track.wrap_s(s + d));
                if kappa.abs() >= KAPPA_STRAIGHT && kappa.signum() == c.inside_sign {
                    found = true;
                }
                d += SCAN_STEP_M;
            }
            assert!(found);
        }
    }
    assert!(left > 0 && right > 0, "left {left}, right {right} corners");
}

#[test]
fn a_straight_is_outside_a_zone_with_low_curvature() {
    let fx = fx();
    let mut straights = 0;
    for k in 0..(fx.track.length() / 5.0) as usize {
        let s = k as f64 * 5.0;
        let a = braking_ahead(&fx.track, &fx.profile, s);
        let straight = on_straight(&fx.track, &fx.trajectory, &a, s);
        if straight {
            straights += 1;
            assert!(!a.in_zone);
            assert!(fx.trajectory.curvature_at(s).abs() < KAPPA_STRAIGHT);
        }
        if a.in_zone {
            assert!(!straight);
        }
    }
    assert!(straights > 0);
}

#[test]
fn the_attack_offset_is_a_clearance_beside_the_lead_from_the_reference_line() {
    let fx = fx();
    let s_lead = 700.0;
    let t_ref = fx.trajectory.t_at(s_lead);
    for sign in [1.0, -1.0] {
        let q = attack_offset(&fx.trajectory, &fx.track, s_lead, 0.4, sign, 2.5);
        assert!((q + t_ref - (0.4 + sign * 2.5)).abs() < 1e-12);
    }
}

#[test]
fn gate_g_judges_the_realised_path_so_a_target_beyond_the_limit_is_contained_by_the_clamp() {
    let fx = fx();
    // Any straight station well before a zone.
    let s = (0..(fx.track.length() / 5.0) as usize)
        .map(|k| k as f64 * 5.0)
        .find(|&s| {
            let a = braking_ahead(&fx.track, &fx.profile, s);
            on_straight(&fx.track, &fx.trajectory, &a, s) && a.start.is_some_and(|d| d >= 300.0)
        })
        .expect("a straight");
    let table = crate::lateral::KnotTable::for_corridor(&fx.track, &fx.corridor);
    let ctx = GeometryCtx::from_table(
        &fx.track,
        &fx.corridor,
        &fx.trajectory,
        &fx.envelope,
        4.8,
        1.9,
        &table,
    );
    let speed = |x: f64| fx.profile.v_at(fx.track.wrap_s(x));
    let path = |offset: f64, l_trans: f64| OffsetPath {
        start_s: s,
        start_offset: 0.0,
        target: offset,
        l_trans,
    };
    let ok =
        |v: f64, p: &OffsetPath, len: f64| attack_geometry_ok(&ctx, v, &speed, p, s, len, 105.0);
    assert!(ok(60.0, &path(2.5, 100.0), 200.0));
    // A target 1 m beyond the left limit is realised at the limit: containment is the clamp, so
    // the gate no longer refuses it (the old body-clearance test did).
    let (_, left) = fx.corridor.limit_bounds(s + 300.0);
    let beyond = left - fx.trajectory.t_at(fx.track.wrap_s(s + 300.0)) + 1.0;
    assert!(
        attack_geometry_ok(&ctx, 60.0, &speed, &path(beyond, 500.0), s, 600.0, 0.0),
        "offset {beyond}"
    );
    // A target 40 m away is a violent realised move (the clamp engages with the path already
    // steep): refused by the heading gate.
    assert!(!ok(60.0, &path(40.0, 100.0), 200.0));
    // The realised line must still be gentle: a 2.5 m move in 10 m is a heading change over
    // 0.15 rad.
    assert!(!ok(60.0, &path(2.5, 10.0), 200.0));
    // A non-finite speed fails closed.
    assert!(!ok(f64::NAN, &path(2.5, 100.0), 200.0));
}

#[test]
fn the_realised_path_equals_the_offset_path_where_the_clamp_is_inactive() {
    use crate::lateral::check_geometry_realised;
    let fx = fx();
    let table = crate::lateral::KnotTable::for_corridor(&fx.track, &fx.corridor);
    let ctx = GeometryCtx::from_table(
        &fx.track,
        &fx.corridor,
        &fx.trajectory,
        &fx.envelope,
        4.8,
        1.9,
        &table,
    );
    let speed = |x: f64| fx.profile.v_at(fx.track.wrap_s(x));
    // A small offset from a reference line that is well inside the limits is never clamped:
    // the report's heading and denominator equal the plain gate's.
    let mut compared = 0;
    for k in 0..(fx.track.length() / 50.0) as usize {
        let s = k as f64 * 50.0;
        let path = LateralPath::Offset(OffsetPath {
            start_s: s,
            start_offset: 0.0,
            target: 0.2,
            l_trans: 80.0,
        });
        let plain = crate::lateral::check_geometry(&ctx, 40.0, &path, s, 120.0);
        let real = check_geometry_realised(&ctx, 40.0, &speed, &path, s, 120.0, 0.0);
        if plain.body_ok {
            compared += 1;
            assert_eq!(plain.max_heading_add, real.max_heading_add, "s {s}");
            assert_eq!(plain.min_denominator, real.min_denominator, "s {s}");
        }
    }
    assert!(compared > 10);
}

#[test]
fn the_realised_line_on_the_inside_of_a_corner_is_the_inside_limit() {
    // A deep inside target through a corner is clamped to the limit; gate G holds it as long as
    // the clamped line is gentle (heading, denominator), where the constant-offset body test
    // refused every such corner.
    let fx = fx();
    let table = crate::lateral::KnotTable::for_corridor(&fx.track, &fx.corridor);
    let ctx = GeometryCtx::from_table(
        &fx.track,
        &fx.corridor,
        &fx.trajectory,
        &fx.envelope,
        4.8,
        1.9,
        &table,
    );
    let speed = |x: f64| fx.profile.v_at(fx.track.wrap_s(x));
    let mut passed = 0;
    let mut total = 0;
    for k in 0..(fx.track.length() / 5.0) as usize {
        let s = k as f64 * 5.0;
        let a = braking_ahead(&fx.track, &fx.profile, s);
        let (Some(d0), Some(d1)) = (a.start, a.end) else {
            continue;
        };
        if a.in_zone || d0 > 200.0 || !on_straight(&fx.track, &fx.trajectory, &a, s) {
            continue;
        }
        let c = corner_ahead(&fx.track, &fx.trajectory, s, d0, d1);
        if c.inside_sign == 0.0 {
            continue;
        }
        total += 1;
        let path = OffsetPath {
            start_s: s,
            start_offset: 0.0,
            target: c.inside_sign * 2.5,
            l_trans: 80.0,
        };
        if attack_geometry_ok(&ctx, 60.0, &speed, &path, s, c.exit + HOLD_PROBE_M, 85.0) {
            passed += 1;
        }
    }
    assert!(total > 20, "{total} straight stations before a corner");
    assert!(
        passed * 2 > total,
        "the realised inside line passes at most stations: {passed} of {total}"
    );
}

#[test]
fn engagement_targets_keep_the_body_half_a_metre_inside_the_limits_and_others_are_not() {
    // Phase 5 Amendment 4 §1: the car centre is clamped to the limits pulled in by its static
    // half width plus 0.5 m, so no engagement-owned target puts a wheel beyond the limits.
    use crate::lateral::{engagement_bounds, ENGAGEMENT_LIMIT_MARGIN_M};
    use crate::planner::clamp_target;
    let fx = fx();
    assert_eq!(ENGAGEMENT_LIMIT_MARGIN_M, 0.5);
    let hw = 0.95;
    for k in 0..(fx.track.length() / 25.0) as usize {
        let s = k as f64 * 25.0;
        let (right, left) = fx.corridor.limit_bounds(s);
        let (er, el) = engagement_bounds(&fx.corridor, s, hw);
        assert!(
            left - right > 2.0 * (hw + 0.5),
            "fixture corridor wide enough at s {s}"
        );
        assert!((er - (right + hw + 0.5)).abs() < 1e-12 && (el - (left - hw - 0.5)).abs() < 1e-12);
        // Beyond the limit on either side: the engagement target keeps the body 0.5 m inside
        // it, any other owner's centre stops at the limit.
        for raw in [left + 3.0, right - 3.0, left, right, left - hw, right + hw] {
            let t = clamp_target(&fx.corridor, Some(hw), s, raw);
            assert!(t + hw <= left - 0.5 + 1e-12 && t - hw >= right + 0.5 - 1e-12);
        }
        assert_eq!(clamp_target(&fx.corridor, None, s, left + 3.0), left);
        assert_eq!(clamp_target(&fx.corridor, None, s, right - 3.0), right);
        // Inside the bounds nothing changes.
        let mid = 0.5 * (right + left);
        assert_eq!(clamp_target(&fx.corridor, Some(hw), s, mid), mid);
    }
}

#[test]
fn a_side_clamped_target_stops_at_the_limit_bound_and_tags_only_scenario() {
    // Phase 5 Amendment 5 §2(ii)/§3: a side bound beyond the body-aware limit bound loses
    // to it; inside the bounds the clamped target is kept. Only a Scenario owner is retagged.
    use crate::driver::side_clamped;
    use crate::lateral::PathOwner;
    let fx = fx();
    let hw = 0.95;
    for k in 0..(fx.track.length() / 50.0) as usize {
        let s = k as f64 * 50.0;
        let (right, left) = fx.corridor.limit_bounds(s);
        // Squeezed against (and past) the right limit: stops with the body 0.5 m inside it.
        let (t, o) = side_clamped(&fx.corridor, s, hw, right - 2.4, PathOwner::Scenario);
        assert!((t - (right + hw + 0.5)).abs() < 1e-12, "s {s}: {t}");
        assert_eq!(o, PathOwner::SideClearance);
        let (t, _) = side_clamped(&fx.corridor, s, hw, left + 0.3, PathOwner::Engagement);
        assert!((t - (left - hw - 0.5)).abs() < 1e-12, "s {s}: {t}");
        // Inside the bounds: unchanged; other owners keep their tag.
        let mid = 0.5 * (right + left);
        for owner in [
            PathOwner::Avoidance,
            PathOwner::BlueFlag,
            PathOwner::Engagement,
        ] {
            assert_eq!(side_clamped(&fx.corridor, s, hw, mid, owner), (mid, owner));
        }
    }
}

// ---------------------------------------------------- conflict station and two-wide (U3, U4)

/// U3: lines that cross give the first scanned station below `required`; parallel lines give
/// the end of the scan; the result is the same scan across the lap boundary.
#[test]
fn the_conflict_station_is_the_first_scanned_station_below_the_required_distance() {
    let fx = fx();
    let track = &fx.track;
    let l = track.length();
    // The attack line starts 4.0 m from the lead's and closes at 0.02 m per metre; the lead
    // keeps its line (t = 0). Distance `d` from the ego is read back from the station.
    let crossing = |s0: f64| {
        let d_of = move |x: f64| Track::signed_delta_s(track, s0, x);
        let t_attack = move |x: f64| 4.0 - 0.02 * d_of(x);
        let t_lead = |_x: f64| 0.0;
        conflict_station(track, s0, 100.0, 600.0, 2.5, &t_attack, &t_lead)
    };
    // |4 - 0.02 d| < 2.5 first at d > 75 m: the scan starts at 100 m and finds it at once.
    assert_eq!(crossing(1000.0), 100.0);
    // From the other side: the lines only meet below 2.5 m after d = 175 m, scanned every 5 m
    // from 100 m: 175 m is exactly 2.5 m (not below), 180 m is the first.
    let late = |s0: f64| {
        let d_of = move |x: f64| Track::signed_delta_s(track, s0, x);
        let t_attack = move |x: f64| 6.0 - 0.02 * d_of(x);
        let t_lead = |_x: f64| 0.0;
        conflict_station(track, s0, 100.0, 600.0, 2.5, &t_attack, &t_lead)
    };
    let d = late(1000.0);
    assert!((d - 180.0).abs() < 1e-9, "{d}");
    // Parallel lines (3.0 m apart, 2.5 m required) never conflict: the end of the scan.
    let parallel = |_x: f64| 3.0;
    let flat = |_x: f64| 0.0;
    assert_eq!(
        conflict_station(track, 1000.0, 100.0, 600.0, 2.5, &parallel, &flat),
        600.0
    );
    // The same function of distance across the lap boundary: an ego 60 m before the end of the
    // lap sees the identical scan (the stations wrap through `wrap_s`).
    for s0 in [l - 60.0, l - 0.5, 0.0, 17.0] {
        assert_eq!(late(s0), d, "s0 {s0}");
        assert_eq!(crossing(s0), 100.0, "s0 {s0}");
    }
    // The station found is a wrapped station: s0 + d wraps.
    let s0 = l - 60.0;
    assert!(track.wrap_s(s0 + d) < l && track.wrap_s(s0 + d) >= 0.0);
}

/// U4: two wide. The needed width is the two bodies, the side clearance and 1.4 m.
#[test]
fn a_corner_that_cannot_hold_two_cars_is_not_two_wide() {
    let fx = fx();
    let track = &fx.track;
    let needed = two_wide_width(0.95, 0.95, 0.6, W_TWO_EXTRA_M);
    assert!((needed - (2.0 * 1.9 + 0.6 + W_TWO_EXTRA_M)).abs() < 1e-12);
    // A 14 m corner passes.
    assert!(two_wide_ok(track, 500.0, 50.0, 300.0, needed, &|_| 14.0));
    // A corner 0.1 m below the threshold fails, wherever in the range it is narrow.
    assert!(!two_wide_ok(track, 500.0, 50.0, 300.0, needed, &|_| needed - 0.1));
    assert!(two_wide_ok(track, 500.0, 50.0, 300.0, needed, &|_| needed));
    let narrow_at = |d: f64| {
        move |x: f64| {
            if (Track::signed_delta_s(track, 500.0, x) - d).abs() < 0.5 {
                needed - 0.1
            } else {
                14.0
            }
        }
    };
    assert!(
        !two_wide_ok(track, 500.0, 50.0, 300.0, needed, &narrow_at(50.0)),
        "first station"
    );
    assert!(
        !two_wide_ok(track, 500.0, 50.0, 300.0, needed, &narrow_at(175.0)),
        "middle"
    );
    assert!(
        !two_wide_ok(track, 500.0, 50.0, 300.0, needed, &narrow_at(300.0)),
        "exit"
    );
    // Outside [s_x, s_exit] it does not matter.
    assert!(two_wide_ok(
        track,
        500.0,
        50.0,
        300.0,
        needed,
        &narrow_at(45.0)
    ));
    assert!(two_wide_ok(
        track,
        500.0,
        50.0,
        300.0,
        needed,
        &narrow_at(305.0)
    ));
    // Lines that never converge (s_x beyond the exit): nothing to check.
    assert!(two_wide_ok(track, 500.0, 310.0, 300.0, needed, &|_| 1.0));
    // Across the lap boundary.
    let l = track.length();
    assert!(!two_wide_ok(
        track,
        l - 100.0,
        50.0,
        300.0,
        needed,
        &|_| needed - 0.1
    ));
    assert!(two_wide_ok(track, l - 100.0, 50.0, 300.0, needed, &|_| {
        14.0
    }));
    // The bundled circuit holds two cars through every corner of the braking zones, with the
    // limits (not the racing corridor) as the width.
    let mut checked = 0;
    for k in 0..(l / 5.0) as usize {
        let s = k as f64 * 5.0;
        let a = braking_ahead(track, &fx.profile, s);
        let (Some(d0), Some(d1)) = (a.start, a.end) else {
            continue;
        };
        let c = corner_ahead(track, &fx.trajectory, s, d0, d1);
        let width = |x: f64| {
            let (right, left) = fx.corridor.limit_bounds(x);
            left - right
        };
        assert!(two_wide_ok(track, s, d0, c.exit, needed, &width), "s {s}");
        checked += 1;
    }
    assert!(checked > 0);
}

/// The dive window `[s_brake - v T_DIVE_PRE, s_brake + DIVE_FRAC L_brake]`: its edges.
#[test]
fn the_dive_window_reaches_one_second_before_and_a_third_into_the_zone() {
    let fx = fx();
    let v = 40.0;
    let mut checked = 0;
    for k in 0..(fx.track.length() / 5.0) as usize {
        let z0 = k as f64 * 5.0;
        // The start of a decreasing run.
        if !(decreasing(&fx.track, &fx.profile, z0)
            && !decreasing(&fx.track, &fx.profile, fx.track.wrap_s(z0 - 5.0)))
        {
            continue;
        }
        // A clear approach (no other zone within 50 m before it).
        if (1..=10)
            .any(|j| decreasing(&fx.track, &fx.profile, fx.track.wrap_s(z0 - 5.0 * j as f64)))
        {
            continue;
        }
        let a = braking_ahead(&fx.track, &fx.profile, fx.track.wrap_s(z0 - 5.0));
        let len = a.end.unwrap() - a.start.unwrap();
        let at = |d: f64| dive_window(&fx.track, &fx.profile, fx.track.wrap_s(z0 + d), v);
        // Before the zone: inside at v T_DIVE_PRE (40 m), outside 5 m further.
        assert_eq!(at(-40.0).map(|w| w.0), Some(40.0), "z0 {z0}");
        assert_eq!(at(-45.0), None, "z0 {z0}");
        // At the braking point the zone starts at distance 0.
        assert_eq!(at(0.0).map(|w| w.0), Some(0.0));
        // Into the zone: inside up to 0.3 L (on the 5 m grid), outside beyond.
        let inside = (DIVE_FRAC * len / 5.0).floor() * 5.0;
        let w = at(inside).expect("inside 0.3 L");
        assert_eq!(w.0, -inside);
        assert!(
            (w.1 - (len - inside)).abs() < 1e-9,
            "z0 {z0}: {w:?} len {len}"
        );
        assert_eq!(at(inside + 5.0), None, "z0 {z0} len {len}");
        checked += 1;
    }
    assert!(checked > 0);
}
