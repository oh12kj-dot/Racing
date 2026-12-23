//! Tests of the `world_to_track` damped Newton fallback (Phase 5 Amendment 7).
//!
//! `old_world_to_track` is a verbatim copy of the projection before the fallback existed
//! (closest point plus 8 fixed-point steps). Whenever it had converged, the production
//! result must be bitwise identical; the fallback may only act where it had not.

use super::*;
use std::path::PathBuf;

fn aoyama() -> Track {
    crate::load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads")
}

/// The projection before the fallback: `(coord, |g| at the final s)`.
fn old_world_to_track(track: &Track, p: Vec3, hint: Option<f64>) -> (TrackCoord, f64) {
    let mut s = track.centerline.closest_s(p, hint);
    let max_step = Track::FRAME_SPACING_M * 8.0;
    for _ in 0..8 {
        let f = track.frame_at(s);
        let g = (f.position - p).dot(f.tangent);
        if g.abs() <= 1.0e-9 {
            break;
        }
        s = track.wrap_s(s + clamp(-g, -max_step, max_step));
    }
    let f = track.frame_at(s);
    let g = (f.position - p).dot(f.tangent);
    let t = (p - f.position).dot(f.lateral);
    (TrackCoord::new(s, t), g.abs())
}

fn bits(c: TrackCoord) -> (u64, u64) {
    (c.s.to_bits(), c.t.to_bits())
}

#[test]
fn converged_projections_are_bitwise_unchanged_and_the_checked_variant_agrees() {
    let track = aoyama();
    let length = track.length();
    let (mut converged, mut fallback_cases, mut fallback_converged) = (0usize, 0usize, 0usize);
    let mut s0 = 0.37;
    while s0 < length {
        for k in -24..=24 {
            // Offsets from the centreline out to 60 m on both sides, plus a small sideways
            // and longitudinal displacement so the points are not exactly on a normal.
            let t = f64::from(k) * 2.5;
            for &(dh, ds) in &[(0.0, 0.0), (-0.5, 0.31), (-2.0, -1.7), (0.7, 0.0)] {
                let p = track.track_to_world(TrackCoord::new(track.wrap_s(s0 + ds), t));
                for hint in [Some(track.wrap_s(s0 + dh)), None] {
                    let (old, old_g) = old_world_to_track(&track, p, hint);
                    let new = track.world_to_track(p, hint);
                    let (checked, ok, iters) = track.world_to_track_checked(p, hint);
                    assert_eq!(bits(new), bits(checked), "s0 {s0} t {t}");
                    if old_g <= 1.0e-9 {
                        converged += 1;
                        assert_eq!(
                            bits(new),
                            bits(old),
                            "converged case changed: s0 {s0} t {t}"
                        );
                        assert!(ok, "s0 {s0} t {t}");
                        assert!(iters <= 8, "s0 {s0} t {t}");
                    } else if old_g.is_finite() {
                        fallback_cases += 1;
                        if ok {
                            fallback_converged += 1;
                        }
                        // The fixed-point loop used all 8 steps; the count excludes the
                        // Newton steps.
                        assert_eq!(iters, 8, "s0 {s0} t {t}");
                    }
                }
            }
        }
        s0 += 23.9;
    }
    assert!(converged > 10_000, "too few converged samples: {converged}");
    // The dense grid reaches the hairpin's off-track region, where the old loop failed.
    assert!(fallback_cases > 0, "the grid never exercised the fallback");
    eprintln!("converged {converged}, fallback {fallback_cases} (converged {fallback_converged})");
}

/// The pathological off-track points of the hairpin diagnosis (`diag_projection_synth`,
/// s near 3340 m, curvature about 0.05 1/m): the old loop ended with `|g|` up to several
/// metres, the fallback converges on every one of them.
#[test]
fn hairpin_off_track_points_that_did_not_converge_now_converge() {
    let track = aoyama();
    let s0 = 3340.0;
    let mut old_failures = 0;
    for &t in &[
        2.0, 4.0, 6.0, 8.0, 12.0, -7.0, -20.0, -31.0, -37.0, -60.0, -100.0,
    ] {
        let p = track.track_to_world(TrackCoord::new(s0, t));
        let hint = Some(s0 - 0.5);
        let (_, old_g) = old_world_to_track(&track, p, hint);
        old_failures += usize::from(old_g > 1.0e-9);
        let (c, ok, iters) = track.world_to_track_checked(p, hint);
        assert!(ok, "t {t}: not converged after {iters} steps");
        assert!(
            (c.s - s0).abs() < 1.0e-6 && (c.t - t).abs() < 1.0e-6,
            "t {t}: {c:?}"
        );
        assert_eq!(bits(track.world_to_track(p, hint)), bits(c));
    }
    // The diagnosis showed non-convergence on most of these points; the test is only
    // meaningful while the old loop fails on some.
    assert!(
        old_failures >= 5,
        "old loop failed on {old_failures} points only"
    );
}

#[test]
fn non_finite_points_are_not_touched_by_the_fallback() {
    let track = aoyama();
    let p = Vec3::new(f64::NAN, 0.0, 0.0);
    let (_, _, iters) = track.world_to_track_checked(p, Some(100.0));
    // No Newton step is taken on a non-finite residual (the fixed-point loop is unchanged).
    assert!(iters <= 8);
}

/// docs/sim-speedup.md M2: the projection exactly as it was before `frame_pos_tan` (every
/// step through the full `frame_at`), for the bitwise comparison below.
fn pre_m2_world_to_track(track: &Track, p: Vec3, hint: Option<f64>) -> TrackCoord {
    let mut s = track.centerline.closest_s(p, hint);
    let max_step = Track::FRAME_SPACING_M * 8.0;
    for _ in 0..8 {
        let f = track.frame_at(s);
        let g = (f.position - p).dot(f.tangent);
        if g.abs() <= 1.0e-9 {
            break;
        }
        s = track.wrap_s(s + clamp(-g, -max_step, max_step));
    }
    for _ in 0..8 {
        let f = track.frame_at(s);
        let g = (f.position - p).dot(f.tangent);
        if g.abs() <= 1.0e-9 || !g.is_finite() {
            break;
        }
        let t = (p - f.position).dot(f.lateral);
        let slope = (1.0 - f.curvature * t).max(0.25);
        s = track.wrap_s(s + clamp(-g / slope, -max_step, max_step));
    }
    let f = track.frame_at(s);
    let t = (p - f.position).dot(f.lateral);
    TrackCoord::new(s, t)
}

#[test]
fn frame_pos_tan_and_the_projection_are_bitwise_the_full_frame_path() {
    let track = aoyama();
    let l = track.length();
    let mut rng = sim_math::Rng::from_seed(0x5EED_0006);
    for k in 0..200_000u32 {
        let s = match k % 5 {
            0 => rng.range_f64(-l, 2.0 * l),
            1 => (k / 5) as f64 * Track::FRAME_SPACING_M,
            _ => rng.range_f64(0.0, l),
        };
        let f = track.frame_at(s);
        let (p, t) = track.frame_pos_tan(s);
        assert_eq!(
            (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()),
            (
                f.position.x.to_bits(),
                f.position.y.to_bits(),
                f.position.z.to_bits()
            )
        );
        assert_eq!(
            (t.x.to_bits(), t.y.to_bits(), t.z.to_bits()),
            (
                f.tangent.x.to_bits(),
                f.tangent.y.to_bits(),
                f.tangent.z.to_bits()
            )
        );
    }
    for k in 0..50_000u32 {
        let s = rng.range_f64(0.0, l);
        let off = rng.range_f64(-25.0, 25.0);
        let f = track.frame_at(s);
        let p = f.position + f.lateral * off + f.normal * rng.range_f64(-1.0, 2.0);
        let hint = if k % 4 == 0 {
            None
        } else {
            Some(s + rng.range_f64(-3.0, 3.0))
        };
        assert_eq!(
            bits(track.world_to_track(p, hint)),
            bits(pre_m2_world_to_track(&track, p, hint))
        );
        let (c, _, _) = track.world_to_track_checked(p, hint);
        assert_eq!(bits(c), bits(pre_m2_world_to_track(&track, p, hint)));
    }
}

/// docs/sim-speedup.md M4: `frame_bracket`'s index is the one of `floor`.
#[test]
fn frame_bracket_index_is_the_floor_index() {
    let track = aoyama();
    let n = track.frame_s.len();
    let pre = |s: f64| {
        let raw_idx = (s / Track::FRAME_SPACING_M).floor();
        let mut idx = if raw_idx.is_finite() && raw_idx > 0.0 {
            raw_idx as usize
        } else {
            0
        };
        if idx > n - 2 {
            idx = n - 2;
        }
        while idx + 1 < n - 1 && track.frame_s[idx + 1] < s {
            idx += 1;
        }
        while idx > 0 && track.frame_s[idx] > s {
            idx -= 1;
        }
        idx
    };
    let mut rng = sim_math::Rng::from_seed(0x5EED_0009);
    let mut ss = vec![
        0.0,
        -0.0,
        0.25,
        0.5,
        1.0,
        f64::NAN,
        f64::INFINITY,
        -1.0,
        track.length(),
    ];
    for _ in 0..200_000 {
        ss.push(rng.range_f64(-10.0, track.length() + 10.0));
    }
    for s in ss {
        assert_eq!(track.frame_bracket(s).0, pre(s), "s = {s}");
    }
}
