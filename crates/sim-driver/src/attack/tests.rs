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
fn gate_g_holds_a_pull_out_on_a_straight_and_refuses_one_off_the_track() {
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
    let path = |offset: f64| OffsetPath {
        start_s: s,
        start_offset: 0.0,
        target: offset,
        l_trans: 100.0,
    };
    assert!(attack_geometry_ok(&ctx, 60.0, &path(2.5), s, 200.0));
    assert!(!attack_geometry_ok(&ctx, 60.0, &path(40.0), s, 200.0));
    assert!(!attack_geometry_ok(&ctx, f64::NAN, &path(2.5), s, 200.0));
}
