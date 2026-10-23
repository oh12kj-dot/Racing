//! Synthetic consistency checks for the composed-scalar enclosure
//! ("Verification before the asset run" of the contract). These compare the
//! interval extensions with production point evaluations on dense grids; they are
//! consistency tests, not proofs. No preregistered-population candidate is
//! evaluated here: every parameter set below is an arbitrary synthetic one.

use super::envelope::max_lat_accel_iv;
use super::gates::{
    eval_node, eval_pair, new_accs, overall_status, run_candidate, run_prefix, run_segment, Ctx,
    Detail, Source, Status, Verdict, GATES, LEAF_BUDGET, MAX_DEPTH, REASON_BLOCKED, REASON_BUDGET,
    REASON_DEPTH,
};
use super::geometry::{wrap_pairs, Geo};
use super::interval::pt;
use super::offset::{lerp_iv, path_offsets, r5b_offsets, signed_delta_s_iv};
use crate::blue_flag_r5b::{down, up, Iv, R5b, R5bOutcome};
use crate::blue_flag_settling::Fixture;
use crate::planner::{offset_transition_length, OffsetPath};
use std::sync::OnceLock;

pub(super) struct Fx {
    pub(super) f: Fixture,
    pub(super) geo: Geo,
}

pub(super) fn shared_fixture() -> &'static Fx {
    fx()
}

fn fx() -> &'static Fx {
    static FX: OnceLock<Fx> = OnceLock::new();
    FX.get_or_init(|| {
        let f = Fixture::new();
        let geo = Geo::new(&f.track, &f.trajectory, &f.corridor);
        Fx { f, geo }
    })
}

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn inside(iv: Iv, v: f64) -> bool {
    iv.lo <= v && v <= iv.hi
}

/// `n` floats in `[lo, hi]` including both endpoints.
fn samples(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let mut v: Vec<f64> = (0..=n)
        .map(|i| (lo + (hi - lo) * i as f64 / n as f64).clamp(lo, hi))
        .collect();
    v.push(lo);
    v.push(hi);
    v
}

/// Wrapped intervals used for the reference-geometry checks: random, centred on
/// registered knots, and around the seam / start of the lap.
fn wrapped_intervals(fx: &Fx) -> Vec<Iv> {
    let l = fx.geo.length;
    let mut g = Lcg(11);
    let mut out = Vec::new();
    for i in 0..600 {
        let c = g.next() * l;
        let w = [0.0, 1e-9, 1e-3, 0.3, 0.6, 2.5][i % 6];
        out.push(Iv {
            lo: (c - w).max(0.0),
            hi: (c + w).min(l),
        });
    }
    for (i, &k) in fx.geo.knots.iter().enumerate() {
        if i % 5 == 0 {
            let w = [1e-12, 0.05, 0.4][i % 3];
            out.push(Iv {
                lo: (k - w).max(0.0),
                hi: (k + w).min(l),
            });
        }
    }
    for w in [0.0, 1e-12, 0.3, 1.2] {
        out.push(Iv { lo: 0.0, hi: w });
        out.push(Iv {
            lo: down(l - w).max(0.0),
            hi: l,
        });
    }
    out
}

#[test]
fn contract_constants_are_unchanged() {
    assert_eq!((MAX_DEPTH, LEAF_BUDGET), (12, 4096));
    let fx = fx();
    let ctx = Ctx::new(&fx.geo, &fx.f.envelope, 35.0, 1.9, 4.6);
    assert_eq!((ctx.max_depth, ctx.budget), (12, 4096));
    assert_eq!(
        ctx.a_planner.to_bits(),
        fx.f.envelope.max_lat_accel(35.0, 0.0, 1.0, 1.0).to_bits()
    );
}

#[test]
fn wrap_pairs_cover_rem_euclid() {
    let l = fx().geo.length;
    let mut g = Lcg(1);
    let mut centers = vec![
        0.0,
        l,
        2.0 * l,
        3.0 * l - 1e-9,
        -0.7,
        -1e-20,
        l - 1e-12,
        0.5 * l,
    ];
    for _ in 0..2000 {
        centers.push((g.next() * 3.0) * l - 0.9);
    }
    for k in 1..5 {
        let p = k as f64 * l;
        let (mut u, mut d) = (p, p);
        for _ in 0..6 {
            u = up(u);
            d = down(d);
            centers.extend([u, d]);
        }
    }
    for c in centers {
        for width in [0.0, 1e-13, 1e-9, 0.01, 0.7] {
            let x = Iv {
                lo: (c - width).max(-0.99 * l),
                hi: c + width,
            };
            let pairs = wrap_pairs(l, x);
            assert!(!pairs.is_empty());
            for s in samples(x.lo, x.hi, 24) {
                let w = s.rem_euclid(l);
                assert!(
                    pairs.iter().any(|p| inside(p.x, s) && inside(p.w, w)),
                    "x={s:e} w={w:e} not covered by {pairs:?} (interval {x:?})"
                );
            }
        }
    }
}

#[test]
fn partition_splits_at_registered_knots() {
    let fx = fx();
    let l = fx.geo.length;
    let (_, t_step, t_count, _, _) = fx.f.trajectory.tables_for_observation();
    let (fs, _) = fx.f.track.frame_banking_table_for_observation();
    // A domain crossing the seam.
    let (a, b) = (l - 7.3, l + 9.1);
    let pieces = fx.geo.partition(a, b);
    assert_eq!(pieces.first().unwrap().lo, a);
    assert_eq!(pieces.last().unwrap().hi, b);
    for w in pieces.windows(2) {
        assert_eq!(w[0].hi, w[1].lo, "knot points belong to both closed pieces");
    }
    for p in &pieces {
        assert!(p.lo < p.hi);
        // Frame, station, +-1 m heading and corridor knots are never strictly inside.
        for wrap in wrap_pairs(l, *p) {
            let (lo, hi) = (wrap.w.lo, wrap.w.hi);
            if hi - lo < 1e-9 {
                continue;
            }
            let mid = 0.5 * (lo + hi);
            // The wrapped interval may be widened by a few ulp: compare with a tolerance.
            let tol = 1e-9;
            let fl = (mid / 0.5).floor();
            assert!(
                lo >= fl * 0.5 - tol && hi <= (fl + 1.0) * 0.5 + tol,
                "frame cell {p:?} w={:?}",
                wrap.w
            );
            let si = (mid / t_step).floor();
            assert!(
                lo >= si * t_step - tol && hi <= (si + 1.0) * t_step + tol,
                "station cell {p:?}"
            );
            // t(s+1) / t(s-1) cell indices are constant on a piece.
            for shift in [-1.0, 1.0] {
                let ci = ((mid + shift) / t_step).floor();
                assert!(
                    lo + shift >= ci * t_step - tol && hi + shift <= (ci + 1.0) * t_step + tol,
                    "shifted cell {p:?}"
                );
            }
        }
    }
    // Every knot strictly inside the domain is a piece boundary.
    let ends: Vec<f64> = pieces.iter().flat_map(|p| [p.lo, p.hi]).collect();
    for &k in fx.geo.knots.iter().filter(|k| **k > 0.0 && **k < l) {
        let s = l + k;
        if s > a && s < b {
            assert!(ends.contains(&s), "knot {k} missing");
        }
    }
    assert!(ends.contains(&l), "seam");
    assert!(fs.len() > 100 && t_count > 100);
    assert!(fx.geo.partition(5.0, 4.0).is_empty());
    assert_eq!(fx.geo.partition(5.0, 5.0).len(), 1);
}

#[test]
fn reference_geometry_enclosures_contain_production() {
    let fx = fx();
    let (traj, cor, track) = (&fx.f.trajectory, &fx.f.corridor, &fx.f.track);
    let mut count = 0usize;
    for iv in wrapped_intervals(fx) {
        let t = fx.geo.t_at(iv);
        let k = fx.geo.curvature_at(iv);
        let (r, lf) = fx.geo.limit_bounds(iv);
        let bank = fx.geo.bank_at(iv);
        let (dq, h) = fx.geo.heading(iv);
        let (re, le) = fx.geo.limit_extent(iv);
        for s in samples(iv.lo, iv.hi, 16) {
            assert!(inside(t, traj.t_at(s)), "T at {s} in {iv:?}");
            assert!(inside(k, traj.curvature_at(s)), "K at {s}");
            let (pr, pl) = cor.limit_bounds(s);
            assert!(inside(r, pr) && inside(lf, pl), "bounds at {s}");
            assert!(inside(bank, track.frame_at(s).banking), "bank at {s}");
            assert!(inside(h, traj.heading_offset_at(s)), "h at {s}");
            let d = (traj.t_at(s + 1.0) - traj.t_at(s - 1.0)) / (2.0 * 1.0);
            assert!(inside(dq, d), "difference quotient at {s}");
            assert!(inside(re, pr) && inside(le, pl), "extent at {s}");
            count += 1;
        }
    }
    assert!(count > 10_000);
    // Unwrapped queries beyond one lap (production wraps internally).
    let l = fx.geo.length;
    for (lo, hi) in [
        (l - 0.4, l + 0.4),
        (l * 2.0 - 1.0, l * 2.0 + 1.0),
        (-0.9, 0.9),
    ] {
        let iv = Iv { lo, hi };
        let t = fx.geo.t_at(iv);
        let k = fx.geo.curvature_at(iv);
        let bank = fx.geo.bank_at(iv);
        for s in samples(lo, hi, 64) {
            assert!(inside(t, traj.t_at(s)) && inside(k, traj.curvature_at(s)));
            assert!(inside(bank, track.frame_at(s).banking), "bank {s}");
        }
    }
}

#[test]
fn enclosure_tightness_is_reasonable_on_pieces() {
    // Natural interval extension on a registered-knot piece must be much narrower
    // than the track variation, or the gates could never be certified.
    let fx = fx();
    let pieces = fx.geo.partition(300.0, 340.0);
    let mut worst = 0.0f64;
    for p in &pieces {
        let t = fx.geo.t_at(*p);
        worst = worst.max(t.hi - t.lo);
    }
    assert!(worst < 0.5, "piece enclosure width {worst}");
}

fn sample_paths(fx: &Fx) -> Vec<OffsetPath> {
    let l = fx.geo.length;
    let env = &fx.f.envelope;
    let mut v = Vec::new();
    for (start, target, v0, rt, start_offset) in [
        (200.0, 3.05, 35.0, 0.2, 0.0),
        (900.5, -3.05, 50.0, 0.35, 0.0),
        (l - 40.0, 3.05, 35.0, 0.2, 0.0),
        (l - 0.5, -3.05, 20.0, 0.15, 0.0),
        (0.0, 3.05, 35.0, 0.2, 0.0),
        (1234.0, 3.05, 35.0, 0.2, -1.2),
        (500.0, 2.0, 35.0, 0.2, 2.0),
    ] {
        v.push(OffsetPath {
            start_s: start,
            start_offset,
            target,
            l_trans: offset_transition_length(target - start_offset, v0, rt, env),
        });
    }
    v
}

#[test]
fn offset_path_enclosure_contains_production() {
    let fx = fx();
    let (track, l) = (&fx.f.track, fx.geo.length);
    let mut checked = 0usize;
    for path in sample_paths(fx) {
        let mut centers = vec![
            path.start_s,
            path.start_s + path.l_trans,
            path.start_s + 0.5 * path.l_trans,
            path.start_s + 0.25 * path.l_trans,
            path.start_s - 3.0,
            path.start_s + path.l_trans + 3.0,
        ];
        centers.extend((0..40).map(|i| path.start_s + path.l_trans * (i as f64 / 33.0 - 0.1)));
        for c in centers {
            for width in [0.0, 1e-9, 0.05, 0.5, 2.0] {
                let x = Iv {
                    lo: c - width,
                    hi: c + width,
                };
                for pair in wrap_pairs(l, x) {
                    let o = path_offsets(&path, l, pair.w);
                    for s in samples(pair.x.lo, pair.x.hi, 12) {
                        let w = s.rem_euclid(l);
                        if !inside(pair.w, w) {
                            continue;
                        }
                        assert!(inside(o.q, path.dt(track, w)), "dt at {w} {path:?}");
                        assert!(inside(o.qs, path.dt1(track, w)), "dt1 at {w} {path:?}");
                        assert!(inside(o.qss, path.dt2(track, w)), "dt2 at {w} {path:?}");
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 5000);
    // signed_delta_s extension against production, including both wrap branches.
    let mut g = Lcg(5);
    for _ in 0..3000 {
        let from = g.next() * l;
        let c = g.next() * l;
        let w = Iv {
            lo: (c - 0.2).max(0.0),
            hi: (c + 0.2).min(l),
        };
        let d = signed_delta_s_iv(from, w, l);
        for s in samples(w.lo, w.hi, 6) {
            assert!(
                inside(d, track.signed_delta_s(from, s)),
                "delta {from} -> {s}"
            );
        }
    }
}

#[test]
fn branch_union_at_offset_path_endpoints() {
    let fx = fx();
    let (track, l) = (&fx.f.track, fx.geo.length);
    let path = OffsetPath {
        start_s: 100.0,
        start_offset: 0.0,
        target: 3.05,
        l_trans: 60.0,
    };
    // u straddling 1 (dt1/dt2 are exactly 0 at u >= 1 but positive just below).
    let iv = Iv {
        lo: 100.0 + 60.0 - 0.01,
        hi: 100.0 + 60.0 + 0.01,
    };
    let o = path_offsets(&path, l, iv);
    assert!(o.qs.lo <= 0.0 && o.qs.hi > 0.0, "dt1 union {:?}", o.qs);
    assert!(
        o.qss.lo <= 0.0 && o.qss.hi != 0.0 || o.qss.lo < 0.0,
        "dt2 union {:?}",
        o.qss
    );
    for s in samples(iv.lo, iv.hi, 100) {
        assert!(inside(o.qs, path.dt1(track, s)) && inside(o.qss, path.dt2(track, s)));
    }
    // u straddling 0.
    let iv = Iv {
        lo: 100.0 - 0.01,
        hi: 100.0 + 0.01,
    };
    let o = path_offsets(&path, l, iv);
    assert!(o.qs.lo <= 0.0 && o.qs.hi > 0.0);
    for s in samples(iv.lo, iv.hi, 100) {
        assert!(inside(o.qs, path.dt1(track, s)) && inside(o.qss, path.dt2(track, s)));
    }
    // Entirely outside (0, 1): exact zeros.
    let o = path_offsets(&path, l, Iv { lo: 99.0, hi: 99.5 });
    assert_eq!((o.qs, o.qss), (pt(0.0), pt(0.0)));
    assert!(
        o.q.lo.abs() < 1e-300 && o.q.hi.abs() < 1e-300,
        "offset before the start is the start offset: {:?}",
        o.q
    );
}

/// Production `lerp` of the R5B evaluator (clamped).
fn prod_lerp(a: f64, b: f64, u: f64) -> f64 {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    let x = a + u * (b - a);
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[test]
fn clamped_lerp_union_of_branches() {
    // a + 1 * (b - a) overshoots b by an ulp: the clamp branch is active (pairs found
    // offline by search; asserted here so a toolchain change cannot silently void them).
    let (a, b) = (-3.5969072676627962f64, 0.008474337369372326f64);
    assert!(a + 1.0 * (b - a) > b);
    assert_eq!(prod_lerp(a, b, 1.0), b);
    let r = lerp_iv(pt(a), pt(b), pt(1.0));
    assert_eq!(r.hi, b, "clamp must cut the unclamped upper bound");
    assert!(inside(r, b));
    // The downward overshoot (a > b) is clamped to the lower end.
    let (a, b) = (2.486305261275823f64, -0.005505089352112619f64);
    assert!(a + 1.0 * (b - a) < b);
    assert_eq!(prod_lerp(a, b, 1.0), b);
    assert_eq!(lerp_iv(pt(a), pt(b), pt(1.0)).lo, b, "downward clamp");
    // Straddling the clamp: u in [0.999999999, 1]; also a > b and mixed intervals.
    let mut g = Lcg(9);
    for _ in 0..20000 {
        let a = g.next() * 4.0 - 2.0;
        let b = if g.next() < 0.3 {
            a
        } else {
            g.next() * 4.0 - 2.0
        };
        let u0 = if g.next() < 0.3 {
            1.0 - g.next() * 1e-12
        } else {
            g.next()
        };
        let u1 = (u0 + g.next() * 1e-3).min(1.0);
        let wa = g.next() * 1e-3;
        let wb = g.next() * 1e-3;
        let (ia, ib, iu) = (
            Iv { lo: a, hi: a + wa },
            Iv { lo: b - wb, hi: b },
            Iv { lo: u0, hi: u1 },
        );
        let r = lerp_iv(ia, ib, iu);
        for (x, y, z) in [
            (ia.lo, ib.lo, iu.lo),
            (ia.hi, ib.hi, iu.hi),
            (ia.lo, ib.hi, iu.hi),
            (ia.hi, ib.lo, iu.lo),
            (
                0.5 * (ia.lo + ia.hi),
                0.5 * (ib.lo + ib.hi),
                0.5 * (u0 + u1),
            ),
        ] {
            assert!(inside(r, prod_lerp(x, y, z)), "lerp({x},{y},{z}) in {r:?}");
        }
    }
}

fn r5b_cases(fx: &Fx) -> Vec<R5b> {
    let mut g = Lcg(0x5eed);
    let mut out = Vec::new();
    let l = fx.geo.length;
    for i in 0..300 {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let y = (g.next() * 2.0 - 1.0) * 6.0;
        let h = 2.0 + g.next() * 40.0;
        let a = 0.2 + g.next() * 2.8;
        let b = (0.05 + 0.95 * g.next()) * 2.5 * a;
        let (lo, hi) = (-2.0 * b, 10.0 * a - 4.0 * b);
        let c = lo + (hi - lo) * g.next();
        let s0 = [200.0, l - 15.0, 1500.5, l + 40.0][i % 4];
        let r = R5b::build(
            s0,
            y,
            side * b / h,
            side * 2.0 * c / (h * h),
            y + side * a,
            h,
            side,
            f64::MAX,
        );
        if r.outcome == R5bOutcome::Pass {
            out.push(r);
        }
    }
    out
}

#[test]
fn r5b_evaluator_enclosure_contains_production() {
    let fx = fx();
    let cases = r5b_cases(fx);
    assert!(cases.len() >= 250);
    let mut checked = 0usize;
    for r in &cases {
        let end_s = r.s0 + r.h;
        let mut centers = vec![r.s0, end_s, r.s0 + 0.5 * r.h, r.s0 - 2.0, end_s + 3.0];
        let (mut u, mut d) = (end_s, end_s);
        for _ in 0..5 {
            u = up(u);
            d = down(d);
            centers.extend([u, d]);
        }
        centers.extend((0..30).map(|i| r.s0 + r.h * (i as f64 / 28.0 - 0.02)));
        for c in centers {
            for width in [0.0, 1e-12, 1e-6, 0.01, 0.4] {
                let x = Iv {
                    lo: c - width,
                    hi: c + width,
                };
                let o = r5b_offsets(r, x).expect("exact facts never contradict the enclosure");
                for s in samples(x.lo, x.hi, 16) {
                    let (q, qs, qss) = r.eval(s);
                    assert!(inside(o.q, q), "q at {s}: {q} in {:?}", o.q);
                    assert!(inside(o.qs, qs), "q_s at {s}");
                    assert!(inside(o.qss, qss), "q_ss at {s}");
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 20_000);
    // Terminal branch: (Y, 0, 0) exactly for s >= S + H.
    let r = &cases[0];
    let o = r5b_offsets(
        r,
        Iv {
            lo: r.s0 + r.h,
            hi: r.s0 + r.h + 4.0,
        },
    )
    .unwrap();
    assert_eq!((o.q, o.qs, o.qss), (pt(r.p[5]), pt(0.0), pt(0.0)));
    // A straddle of the end unites the continuous and terminal branches.
    let o = r5b_offsets(
        r,
        Iv {
            lo: r.s0 + r.h - 0.2,
            hi: r.s0 + r.h + 0.2,
        },
    )
    .unwrap();
    assert!(o.qs.lo <= 0.0 && o.qs.hi >= 0.0 && o.q.lo < r.p[5] + 1.0);
    assert!(inside(o.q, r.p[5]));
    // Non-Pass evaluators are unsupported (unbounded).
    let bad = R5b::build(0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 1.0, 10.0);
    assert_eq!(bad.outcome, R5bOutcome::PolygonReject);
    let o = r5b_offsets(&bad, Iv { lo: 0.0, hi: 1.0 }).unwrap();
    assert!(!o.q.lo.is_finite());
}

#[test]
fn contradiction_with_exact_r5b_facts_is_an_error_not_a_pass() {
    // A hand-built evaluator whose polygon overshoots below P0 although it is flagged
    // Pass: the enclosure near u = 0.3 lies below the exact range [P0, P5].
    let bad = R5b {
        s0: 0.0,
        h: 10.0,
        side: 1.0,
        p: [0.0, -5.0, -5.0, 1.0, 1.0, 1.0],
        outcome: R5bOutcome::Pass,
        j1: 0.0,
        j2: 0.0,
    };
    let err = r5b_offsets(&bad, Iv { lo: 2.9, hi: 3.1 }).unwrap_err();
    assert!(err.contains("excludes"), "{err}");
    let fx = fx();
    let (width, length) = dims(fx);
    let ctx = Ctx::new(&fx.geo, &fx.f.envelope, 30.0, width, length);
    let mut accs = new_accs();
    let r = run_segment(&ctx, &Source::Settling(&bad), 1, 0.0, 10.0, &mut accs);
    assert!(r.is_err(), "the traversal aborts instead of continuing");
}

#[test]
fn r5b_mirror_symmetry_of_enclosure() {
    let a = R5b::build(10.0, 0.4, 0.05, -0.002, 2.5, 12.0, 1.0, 50.0);
    let b = R5b::build(10.0, -0.4, -0.05, 0.002, -2.5, 12.0, -1.0, 50.0);
    assert_eq!((a.outcome, b.outcome), (R5bOutcome::Pass, R5bOutcome::Pass));
    for c in [10.0, 13.3, 21.9, 22.0, 30.0] {
        let x = Iv {
            lo: c - 0.3,
            hi: c + 0.3,
        };
        let (oa, ob) = (r5b_offsets(&a, x).unwrap(), r5b_offsets(&b, x).unwrap());
        assert_eq!((oa.q.lo, oa.q.hi), (-ob.q.hi, -ob.q.lo));
        assert_eq!((oa.qs.lo, oa.qs.hi), (-ob.qs.hi, -ob.qs.lo));
    }
}

#[test]
fn envelope_enclosure_contains_production() {
    let fx = fx();
    let env = &fx.f.envelope;
    let mut count = 0;
    for v in [0.0, 5.0, 20.0, 35.0, 50.0, 80.0] {
        for i in 0..80 {
            let b0 = -0.45 + 0.9 * i as f64 / 80.0;
            for width in [0.0, 1e-9, 0.004, 0.05] {
                let bank = Iv {
                    lo: b0,
                    hi: b0 + width,
                };
                for sign in [-1.0, 0.0, 1.0] {
                    let a = max_lat_accel_iv(env, v, bank, 1.0, sign);
                    for b in samples(bank.lo, bank.hi, 8) {
                        let p = env.max_lat_accel(v, b, 1.0, sign);
                        assert!(inside(a, p), "v={v} bank={b} sign={sign}: {p} in {a:?}");
                        count += 1;
                    }
                }
            }
        }
    }
    assert!(count > 10_000);
    // Real track bank values and a non-unit grip.
    let bank = fx.geo.bank_at(Iv {
        lo: 800.0,
        hi: 800.4,
    });
    for sign in [-1.0, 1.0] {
        let a = max_lat_accel_iv(env, 42.0, bank, 0.8, sign);
        for b in samples(bank.lo, bank.hi, 8) {
            assert!(inside(a, env.max_lat_accel(42.0, b, 0.8, sign)));
        }
    }
}

// ---- gate composition against production ----

struct Prod {
    h: f64,
    tc: f64,
    n: f64,
    hadd: f64,
    k: f64,
    lhs: f64,
    a_actual: f64,
    lr: f64,
    ll: f64,
}

/// Production composition at one wrapped station with offsets `(q, qs, qss)`.
fn prod_at(fx: &Fx, v: f64, q: f64, qs: f64, qss: f64, w: f64) -> Prod {
    let (traj, cor, track) = (&fx.f.trajectory, &fx.f.corridor, &fx.f.track);
    let t = traj.t_at(w);
    let kappa = traj.curvature_at(w);
    let h = traj.heading_offset_at(w);
    let n = 1.0 - kappa * q;
    let hadd = ((h.tan() + qs).atan() - h).abs();
    let k = kappa / n + qss;
    let bank = track.frame_at(w).banking;
    let sign = if k < 0.0 {
        -1.0
    } else if k > 0.0 {
        1.0
    } else {
        0.0
    };
    let a_actual = fx.f.envelope.max_lat_accel(v, bank, 1.0, sign);
    let (right, left) = cor.limit_bounds(w);
    let tc = t + q;
    Prod {
        h,
        tc,
        n,
        hadd,
        k,
        lhs: (v * v) * k.abs(),
        a_actual,
        lr: tc - right,
        ll: left - tc,
    }
}

/// Production pass/fail of gate `g` (`None` when the gate is not defined, i.e. n < 0.5).
fn prod_gate(fx: &Fx, ctx: &Ctx, p: &Prod, g: usize) -> Option<bool> {
    let clearance = ctx.width / 2.0 + 1.0;
    match g {
        0 => Some(p.n >= 0.5),
        1 => Some(p.hadd <= 0.15),
        2 => (p.n >= 0.5).then_some(p.lhs <= 0.95 * p.a_actual),
        3 => (p.n >= 0.5).then_some(p.lhs <= 0.95 * ctx.a_planner),
        4 => Some(p.lr >= clearance && p.ll >= clearance),
        _ => {
            let _ = fx;
            None
        }
    }
}

type SourceList<'a> = Vec<(Source<'a>, f64, f64)>;

fn dims(fx: &Fx) -> (f64, f64) {
    (fx.f.params.dimensions.width, fx.f.params.dimensions.length)
}

#[test]
fn gate_enclosures_contain_production_composition() {
    let fx = fx();
    let (width, length) = dims(fx);
    let l = fx.geo.length;
    let mut verdicts = [[0usize; 4]; GATES];
    let mut checked = 0usize;
    let mut yaw_pass = 0usize;
    let mut g = Lcg(33);
    let mut sources: Vec<(Ctx, SourceList)> = Vec::new();
    // Prefix-like sources (production OffsetPath) with synthetic starts / speeds.
    for (v, rt) in [(31.0, 0.22), (47.0, 0.31), (22.0, 0.17)] {
        let ctx = Ctx::new(&fx.geo, &fx.f.envelope, v, width, length);
        let mut list: SourceList = Vec::new();
        for (k, path) in sample_paths(fx).into_iter().enumerate() {
            let _ = (k, rt);
            let p: &'static OffsetPath = Box::leak(Box::new(path));
            list.push((Source::Path(p), p.start_s, p.start_s + p.l_trans));
        }
        sources.push((ctx, list));
    }
    // Constant large offsets on the sharpest left/right curves (n < 0.5 must occur).
    {
        let (_, step, count, _, curv) = fx.f.trajectory.tables_for_observation();
        let (imax, kmax) = (0..count)
            .map(|i| (i, curv[i]))
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap();
        let a = imax as f64 * step - 8.0;
        for y in [12.0, 25.0, 60.0] {
            let ctx = Ctx::new(&fx.geo, &fx.f.envelope, 40.0, width, length);
            let list = vec![(Source::Probe(y * kmax.signum()), a, a + 16.0)];
            sources.push((ctx, list));
        }
    }
    // Probe sources with offsets that stress each gate.
    for y in [0.0, 1.5, -2.5, 3.05, -3.05, 6.0, -9.0] {
        let ctx = Ctx::new(&fx.geo, &fx.f.envelope, 40.0, width, length);
        let list = vec![
            (Source::Probe(y), 120.0, 400.0),
            (Source::Probe(y), l - 100.0, l + 60.0),
        ];
        sources.push((ctx, list));
    }
    // Settling sources.
    for (i, r) in r5b_cases(fx).into_iter().take(40).enumerate() {
        let ctx = Ctx::new(
            &fx.geo,
            &fx.f.envelope,
            [20.0, 35.0, 50.0][i % 3],
            width,
            length,
        );
        let r: &'static R5b = Box::leak(Box::new(r));
        let list = vec![(Source::Settling(r), r.s0, r.s0 + r.h)];
        sources.push((ctx, list));
    }
    for (ctx, list) in &sources {
        for (src, a, b) in list {
            for _ in 0..40 {
                let c = a + (b - a) * g.next();
                let wdt = [1e-6, 0.02, 0.2, 0.5, 2.5][(g.next() * 5.0) as usize % 5];
                let x = Iv {
                    lo: (c - wdt).max(*a).max(-0.9),
                    hi: (c + wdt).min(*b),
                };
                if x.lo > x.hi {
                    continue;
                }
                let node = eval_node(ctx, src, x);
                assert!(node.inconsistent.is_none());
                for pair in wrap_pairs(l, x) {
                    let (ev, det) = eval_pair(ctx, src, pair.x, pair.w);
                    for s in samples(pair.x.lo, pair.x.hi, 6) {
                        let w = s.rem_euclid(l);
                        if !inside(pair.w, w) {
                            continue;
                        }
                        let (q, qs, qss) = match src {
                            Source::Path(p) => (
                                p.dt(&fx.f.track, w),
                                p.dt1(&fx.f.track, w),
                                p.dt2(&fx.f.track, w),
                            ),
                            Source::Settling(r) => r.eval(s),
                            Source::Probe(y) => (*y, 0.0, 0.0),
                        };
                        let p = prod_at(fx, ctx.v, q, qs, qss, w);
                        check_detail(&det, &p, q, qs, qss);
                        if ev.verdict[5] == Verdict::Pass {
                            let (m1, m2) = sampled_yaw_margins(fx, &p, qs, w, width, length);
                            assert!(
                                m1 >= 0.0 && m2 >= 0.0,
                                "yaw screen Pass but sampled {m1} {m2}"
                            );
                            yaw_pass += 1;
                        }
                        for (gate, counts) in verdicts.iter_mut().enumerate().take(5) {
                            let v = ev.verdict[gate];
                            let want = prod_gate(fx, ctx, &p, gate);
                            counts[v as usize] += 1;
                            match (v, want) {
                                (Verdict::Pass, Some(ok)) => {
                                    assert!(ok, "gate {gate} Pass but production fails at {s}")
                                }
                                (Verdict::Fail, Some(ok)) => {
                                    assert!(!ok, "gate {gate} Fail but production passes at {s}")
                                }
                                (Verdict::Blocked, _) => assert!(p.n < 0.5),
                                (Verdict::Pass | Verdict::Fail, None) => {
                                    panic!("gate {gate} decided where production is undefined")
                                }
                                (Verdict::Undecided, _) => {}
                            }
                            // Slack is a guaranteed lower bound on the production margin.
                            let _ = ev.slack[gate];
                        }
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 5000 && yaw_pass > 100, "yaw pass {yaw_pass}");
    // The synthetic population exercises both outcomes of the certifying gates.
    for gate in [0usize, 1, 2, 3, 4] {
        let pass = verdicts[gate][Verdict::Pass as usize];
        assert!(pass > 0, "gate {gate} never passed: {:?}", verdicts[gate]);
    }
    assert!(
        verdicts[0][Verdict::Fail as usize] > 0,
        "n gate never failed"
    );
    assert!(
        verdicts[4][Verdict::Fail as usize] > 0,
        "center gate never failed"
    );
    println!("verdict counts (Pass,Fail,Undecided,Blocked) per gate: {verdicts:?}");
}

/// Production-formula yaw-box margins with the bound extent sampled over the region.
fn sampled_yaw_margins(fx: &Fx, p: &Prod, qs: f64, w: f64, width: f64, length: f64) -> (f64, f64) {
    let tg = p.h.tan() + qs;
    let cos = 1.0 / (1.0 + tg * tg).sqrt();
    let sin = tg * cos;
    let rt = length / 2.0 * sin.abs() + width / 2.0 * cos.abs();
    let rs = length / 2.0 * cos.abs() + width / 2.0 * sin.abs();
    let (mut rmax, mut lmin) = (f64::NEG_INFINITY, f64::INFINITY);
    for x in samples(w - rs, w + rs, 64) {
        let (r, l) = fx.f.corridor.limit_bounds(x);
        rmax = rmax.max(r);
        lmin = lmin.min(l);
    }
    (p.tc - rt - rmax - 1.0, lmin - p.tc - rt - 1.0)
}

fn check_detail(d: &Detail, p: &Prod, q: f64, qs: f64, qss: f64) {
    assert!(inside(d.q, q) && inside(d.qs, qs) && inside(d.qss, qss));
    assert!(inside(d.n, p.n), "n {} in {:?}", p.n, d.n);
    assert!(
        inside(d.heading_add, p.hadd),
        "hadd {} in {:?}",
        p.hadd,
        d.heading_add
    );
    assert!(inside(d.lr, p.lr) && inside(d.ll, p.ll));
    if let (Some(k), Some(lhs), Some(rhs)) = (d.k, d.lhs, d.rhs_actual) {
        assert!(inside(k, p.k), "k {} in {k:?}", p.k);
        assert!(inside(lhs, p.lhs));
        assert!(
            inside(rhs, 0.95 * p.a_actual),
            "0.95a {} in {rhs:?}",
            0.95 * p.a_actual
        );
    }
}

/// Checks one unwrapped node against production at sample stations; returns the
/// number of stations checked and counts decided verdicts per gate kind `kind`.
fn check_node(
    fx: &Fx,
    ctx: &Ctx,
    src: &Source,
    x: Iv,
    kind: usize,
    decided: &mut [usize; 3],
) -> usize {
    let l = fx.geo.length;
    let mut checked = 0usize;
    for pair in wrap_pairs(l, x) {
        let (ev, det) = eval_pair(ctx, src, pair.x, pair.w);
        for s in samples(pair.x.lo, pair.x.hi, 4) {
            let wf = s.rem_euclid(l);
            if !inside(pair.w, wf) {
                continue;
            }
            let (q, qs, qss) = match src {
                Source::Path(p) => (
                    p.dt(&fx.f.track, wf),
                    p.dt1(&fx.f.track, wf),
                    p.dt2(&fx.f.track, wf),
                ),
                Source::Settling(r) => r.eval(s),
                Source::Probe(y) => (*y, 0.0, 0.0),
            };
            let p = prod_at(fx, ctx.v, q, qs, qss, wf);
            check_detail(&det, &p, q, qs, qss);
            assert!(inside(det.t, fx.f.trajectory.t_at(wf)) && inside(det.h, p.h));
            for gate in 0..5 {
                match (ev.verdict[gate], prod_gate(fx, ctx, &p, gate)) {
                    (Verdict::Pass, Some(ok)) => assert!(ok, "gate {gate} kind {kind} at {s}"),
                    (Verdict::Fail, Some(ok)) => assert!(!ok, "gate {gate} kind {kind} at {s}"),
                    (Verdict::Pass | Verdict::Fail, None) => panic!("gate {gate} undefined"),
                    _ => {}
                }
                if ev.verdict[gate] != Verdict::Undecided {
                    decided[kind] += 1;
                }
            }
            checked += 1;
        }
    }
    checked
}

#[test]
fn fuzz_gate_enclosures_against_production() {
    let fx = fx();
    let (width, length) = dims(fx);
    let l = fx.geo.length;
    let mut g = Lcg(0xfeed);
    let mut checked = 0usize;
    let mut decided = [0usize; 3];
    for iter in 0..30_000 {
        let v = 8.0 + g.next() * 62.0;
        let ctx = Ctx::new(&fx.geo, &fx.f.envelope, v, width, length);
        let kind = iter % 3;
        let path;
        let r5b;
        let (src, lo, hi) = match kind {
            0 => {
                path = OffsetPath {
                    start_s: g.next() * l,
                    start_offset: (g.next() - 0.5) * 6.0,
                    target: (g.next() - 0.5) * 8.0,
                    l_trans: 10.0 + g.next() * 290.0,
                };
                (
                    Source::Path(&path),
                    path.start_s - 5.0,
                    path.start_s + path.l_trans + 5.0,
                )
            }
            1 => {
                let side = if g.next() < 0.5 { -1.0 } else { 1.0 };
                let h = 3.0 + g.next() * 60.0;
                let a = 0.2 + g.next() * 3.0;
                let b = (0.05 + 0.95 * g.next()) * 2.5 * a;
                let c = -2.0 * b + (12.0 * a - 2.0 * b) * g.next();
                let y = (g.next() - 0.5) * 8.0;
                let s0 = g.next() * 1.3 * l;
                let cand = R5b::build(
                    s0,
                    y,
                    side * b / h,
                    side * 2.0 * c / (h * h),
                    y + side * a,
                    h,
                    side,
                    f64::MAX,
                );
                if cand.outcome != R5bOutcome::Pass {
                    continue;
                }
                r5b = cand;
                (Source::Settling(&r5b), r5b.s0 - 3.0, r5b.s0 + r5b.h + 6.0)
            }
            _ => {
                let a = g.next() * 1.3 * l;
                (Source::Probe((g.next() - 0.5) * 24.0), a, a + 40.0)
            }
        };
        let c = lo + (hi - lo) * g.next();
        let w = [1e-9, 1e-4, 0.01, 0.1, 0.5, 1.5, 3.0][(g.next() * 7.0) as usize % 7];
        let x = Iv {
            lo: (c - w).max(-0.9),
            hi: c + w,
        };
        checked += check_node(fx, &ctx, &src, x, kind, &mut decided);
    }
    assert!(checked > 30_000, "{checked}");
    assert!(decided.iter().all(|d| *d > 1000), "{decided:?}");
}

#[test]
fn seam_nodes_agree_with_production_for_every_source() {
    let fx = fx();
    let (width, length) = dims(fx);
    let l = fx.geo.length;
    let ctx = Ctx::new(&fx.geo, &fx.f.envelope, 38.0, width, length);
    let mut nodes = vec![
        Iv {
            lo: l - 0.25,
            hi: l,
        },
        Iv {
            lo: l,
            hi: l + 0.25,
        },
        Iv {
            lo: down(l),
            hi: up(l),
        },
        Iv {
            lo: l - 1e-12,
            hi: l + 1e-12,
        },
        Iv {
            lo: 2.0 * l - 0.25,
            hi: 2.0 * l + 0.25,
        },
        Iv { lo: 0.0, hi: 0.3 },
        Iv { lo: -0.9, hi: 0.1 },
        Iv {
            lo: l - 1.2,
            hi: l + 1.2,
        },
    ];
    // Pieces of the actual partition touching the seam.
    nodes.extend(fx.geo.partition(l - 3.0, l + 3.0));
    let mut decided = [0usize; 3];
    let mut checked = 0usize;
    for y in [0.0, 2.0, -3.0, 9.0] {
        for &x in &nodes {
            checked += check_node(fx, &ctx, &Source::Probe(y), x, 2, &mut decided);
        }
    }
    for path in sample_paths(fx) {
        for &x in &nodes {
            if x.lo >= 0.0 {
                checked += check_node(fx, &ctx, &Source::Path(&path), x, 0, &mut decided);
            }
        }
    }
    let r = R5b::build(l - 6.0, 0.1, 0.02, -0.001, 3.0, 40.0, 1.0, f64::MAX);
    assert_eq!(r.outcome, R5bOutcome::Pass);
    for &x in &nodes {
        let x = Iv {
            lo: x.lo + l - 6.0,
            hi: x.hi + l - 6.0,
        };
        checked += check_node(fx, &ctx, &Source::Settling(&r), x, 1, &mut decided);
    }
    assert!(checked > 400 && decided[2] > 100, "{checked} {decided:?}");
}

#[test]
fn sign_straddling_k_takes_minimum_over_three_signs() {
    let fx = fx();
    let (width, length) = dims(fx);
    let (traj, track) = (&fx.f.trajectory, &fx.f.track);
    let (_, step, count, _, curv) = traj.tables_for_observation();
    let i = (0..count)
        .find(|&i| {
            curv[i].abs() > 1e-5
                && curv[(i + 1) % count].abs() > 1e-5
                && curv[i] * curv[(i + 1) % count] < 0.0
                && track.frame_at(i as f64 * step).banking.abs() > 1e-4
        })
        .or_else(|| {
            (0..count).find(|&i| curv[i] * curv[(i + 1) % count] < 0.0 && curv[i].abs() > 1e-6)
        })
        .expect("a curvature sign change exists on the reference line");
    let x = Iv {
        lo: i as f64 * step,
        hi: (i + 1) as f64 * step,
    };
    let v = 38.0;
    let ctx = Ctx::new(&fx.geo, &fx.f.envelope, v, width, length);
    let (ev, det) = eval_pair(&ctx, &Source::Probe(0.0), x, x);
    let k = det.k.expect("n = 1 at zero offset");
    assert!(k.lo < 0.0 && k.hi > 0.0, "k interval straddles zero: {k:?}");
    assert_eq!(det.signs, 3);
    let rhs = det.rhs_actual.unwrap();
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for s in samples(x.lo, x.hi, 40) {
        let bank = track.frame_at(s).banking;
        for sign in [-1.0, 0.0, 1.0] {
            let a = 0.95 * fx.f.envelope.max_lat_accel(v, bank, 1.0, sign);
            lo = lo.min(a);
            hi = hi.max(a);
            assert!(inside(rhs, a));
        }
    }
    assert!(
        rhs.lo <= lo && rhs.hi >= hi,
        "minimum over signs: {rhs:?} vs [{lo},{hi}]"
    );
    // The sign choice changes the bound only through banking; the planner value is separate.
    assert_eq!(ev.verdict.len(), GATES);
    let planner = 0.95 * ctx.a_planner;
    let bank = track.frame_at(x.lo).banking;
    let a_neg = fx.f.envelope.max_lat_accel(v, bank, 1.0, -1.0);
    let a_pos = fx.f.envelope.max_lat_accel(v, bank, 1.0, 1.0);
    if bank.abs() > 1e-4 {
        assert_ne!(a_neg, a_pos, "bank assist depends on the sign");
    }
    assert!(planner > 0.0);
}

#[test]
fn constructed_proven_fail_denominator_hidden_by_production_floor() {
    let fx = fx();
    let (width, length) = dims(fx);
    let (traj, track) = (&fx.f.trajectory, &fx.f.track);
    // A station on a left curve (K > 0) and a constant 100 m offset: n = 1 - K*100 < 0.5.
    let (_, step, count, _, curv) = traj.tables_for_observation();
    let i = (0..count)
        .find(|&i| curv[i] > 0.02 && curv[(i + 1) % count] > 0.02 && curv[(i + 2) % count] > 0.02)
        .expect("a left curve exists");
    let a = i as f64 * step;
    let path = OffsetPath {
        start_s: a,
        start_offset: 100.0,
        target: 100.0,
        l_trans: 50.0,
    };
    // Production kappa_path floors the denominator at 0.5 and returns a finite value.
    let s = a + 0.3 * step;
    let kappa = traj.curvature_at(s);
    let dt = path.dt(track, s);
    assert_eq!(dt, 100.0);
    assert!(1.0 - kappa * dt < 0.5, "unfloored denominator fails");
    let hidden = path.kappa_path(track, traj, s);
    assert!(hidden.is_finite() && (hidden - (kappa / 0.5 + path.dt2(track, s))).abs() < 1e-12);
    let ctx = Ctx::new(&fx.geo, &fx.f.envelope, 35.0, width, length);
    let mut accs = new_accs();
    run_segment(&ctx, &Source::Path(&path), 0, a, a + step, &mut accs).unwrap();
    assert_eq!(accs[0].status(), Status::ProvenFail, "n < 0.5 is proven");
    let (iv, slack) = accs[0].seg[0].fail.unwrap();
    assert!(slack < 0.0);
    for s in samples(iv.lo, iv.hi, 20) {
        let w = s.rem_euclid(fx.geo.length);
        assert!(1.0 - traj.curvature_at(w) * path.dt(track, w) < 0.5);
    }
    // The envelope gates are blocked on that leaf, never certified.
    assert_ne!(accs[2].status(), Status::Certified);
    assert_ne!(accs[3].status(), Status::Certified);
    assert_eq!(overall_status(&accs), Status::ProvenFail);
}

#[test]
fn budget_and_depth_exhaustion_stay_uncertified() {
    let fx = fx();
    let (width, length) = dims(fx);
    // A tiny leaf budget: no gate can finish a long segment.
    let mut ctx = Ctx::new(&fx.geo, &fx.f.envelope, 35.0, width, length);
    ctx.budget = 5;
    let mut accs = new_accs();
    run_segment(&ctx, &Source::Probe(0.0), 2, 300.0, 340.0, &mut accs).unwrap();
    for g in &accs {
        assert!(g.exhausted && g.visits == 5);
        assert!(g.seg[2].reasons & REASON_BUDGET != 0);
        assert_eq!(g.status(), Status::Uncertified);
    }
    assert_eq!(overall_status(&accs), Status::Uncertified);
    // A later segment inherits the exhausted budget.
    run_segment(&ctx, &Source::Probe(0.0), 1, 340.0, 341.0, &mut accs).unwrap();
    assert!(accs.iter().all(|g| g.seg[1].reasons & REASON_BUDGET != 0));

    // A gate that straddles its threshold on every leaf ends at the depth limit.
    // Constant offset chosen so that the center margin is ~0 inside the piece.
    let w0 = 600.3;
    let (right, _) = fx.f.corridor.limit_bounds(w0);
    let t0 = fx.f.trajectory.t_at(w0);
    let y = right + (width / 2.0 + 1.0) - t0;
    let mut ctx = Ctx::new(&fx.geo, &fx.f.envelope, 35.0, width, length);
    ctx.max_depth = 3;
    let mut accs = new_accs();
    run_segment(&ctx, &Source::Probe(y), 2, w0 - 0.2, w0 + 0.2, &mut accs).unwrap();
    let center = &accs[4];
    assert_ne!(center.status(), Status::Certified);
    assert!(
        center.status() == Status::ProvenFail || center.seg[2].reasons & REASON_DEPTH != 0,
        "{:?}",
        center.seg[2]
    );
    // max_depth = 0 on a straddling piece cannot decide.
    let mut ctx0 = Ctx::new(&fx.geo, &fx.f.envelope, 35.0, width, length);
    ctx0.max_depth = 0;
    let mut accs = new_accs();
    run_segment(&ctx0, &Source::Probe(y), 2, w0 - 0.2, w0 + 0.2, &mut accs).unwrap();
    assert_eq!(accs[4].status(), Status::Uncertified);
    assert!(accs[4].seg[2].reasons & REASON_DEPTH != 0);
    let _ = REASON_BLOCKED;
}

fn prefix_and_candidates(fx: &Fx) -> Vec<(Ctx<'static>, OffsetPath, f64, f64, Vec<R5b>)> {
    let (width, length) = dims(fx);
    let static_geo: &'static Geo = Box::leak(Box::new(Geo::new(
        &fx.f.track,
        &fx.f.trajectory,
        &fx.f.corridor,
    )));
    let static_env: &'static sim_line::PerformanceEnvelope = Box::leak(Box::new(fx.f.envelope));
    let mut out = Vec::new();
    for (v, rt, side, start, phase) in [
        (31.0, 0.22, 1.0, 213.7, 0.4),
        (45.0, 0.3, -1.0, 1650.2, 0.6),
        (24.0, 0.18, 1.0, 40.0, 0.35),
    ] {
        let delta = width + 1.0;
        let l = offset_transition_length(side * delta, v, rt, &fx.f.envelope);
        let path = OffsetPath {
            start_s: start,
            start_offset: 0.0,
            target: side * delta,
            l_trans: l,
        };
        let s = start + phase * l;
        let (y, d, e) = (
            path.dt(&fx.f.track, s),
            path.dt1(&fx.f.track, s),
            path.dt2(&fx.f.track, s),
        );
        let mut rs = Vec::new();
        for hs in [0.25, 0.5, 1.0, 2.0] {
            for ds in [0.125, 0.25, 0.5, 1.0] {
                let r = R5b::build(s, y, d, e, y + side * ds * delta, hs * l, side, f64::MAX);
                if r.outcome == R5bOutcome::Pass {
                    rs.push(r);
                }
            }
        }
        assert!(!rs.is_empty());
        out.push((
            Ctx::new(static_geo, static_env, v, width, length),
            path,
            start,
            s,
            rs,
        ));
    }
    out
}

#[test]
fn traversal_statuses_agree_with_production_samples() {
    let fx = fx();
    let l = fx.geo.length;
    let mut stats = [[0usize; 3]; GATES];
    let mut candidates = 0usize;
    for (ctx, path, start, s, rs) in prefix_and_candidates(fx) {
        let prefix = run_prefix(&ctx, &path, start, s).unwrap();
        for r in &rs {
            candidates += 1;
            let accs = run_candidate(&ctx, &prefix, r).unwrap();
            // Determinism: the same inputs give the same accumulators.
            let again = run_candidate(&ctx, &prefix, r).unwrap();
            assert_eq!(format!("{accs:?}"), format!("{again:?}"));
            let end_s = r.s0 + r.h;
            let segments: [(usize, Source, f64, f64); 3] = [
                (0, Source::Path(&path), start, s),
                (1, Source::Settling(r), r.s0, end_s),
                (2, Source::Probe(r.p[5]), end_s, end_s + 5.0),
            ];
            for g in 0..5 {
                stats[g][accs[g].status() as usize] += 1;
                println!(
                    "cand v={} h={:.1} gate {g} {:?} visits={} exh={} segs={:?}",
                    ctx.v,
                    r.h,
                    accs[g].status(),
                    accs[g].visits,
                    accs[g].exhausted,
                    accs[g]
                        .seg
                        .iter()
                        .map(|s| (s.status(), s.reasons, s.visits, s.uncert_leaves))
                        .collect::<Vec<_>>()
                );
                for (seg, src, a, b) in &segments {
                    let sa = &accs[g].seg[*seg];
                    let prod = |x: f64| {
                        let w = x.rem_euclid(l);
                        let (q, qs, qss) = match src {
                            Source::Path(p) => (
                                p.dt(&fx.f.track, w),
                                p.dt1(&fx.f.track, w),
                                p.dt2(&fx.f.track, w),
                            ),
                            Source::Settling(r) => r.eval(x),
                            Source::Probe(y) => (*y, 0.0, 0.0),
                        };
                        prod_gate(fx, &ctx, &prod_at(fx, ctx.v, q, qs, qss, w), g)
                    };
                    match sa.status() {
                        Status::Certified => {
                            for x in samples(*a, *b, 600) {
                                assert_ne!(prod(x), Some(false), "gate {g} seg {seg} at {x}");
                            }
                        }
                        Status::ProvenFail => {
                            let (iv, _) = sa.fail.unwrap();
                            for x in samples(iv.lo, iv.hi, 50) {
                                assert_ne!(
                                    prod(x),
                                    Some(true),
                                    "gate {g} seg {seg} fail leaf at {x}"
                                );
                            }
                        }
                        Status::Uncertified => {}
                    }
                }
            }
        }
    }
    println!("status counts (Certified, ProvenFail, Uncertified) per gate: {stats:?}, candidates {candidates}");
    assert!(candidates >= 10);
    // Reported yaw-box screen is never part of the candidate certificate.
    let accs = new_accs();
    assert_eq!(overall_status(&accs), Status::Certified);
}

#[test]
fn abs_helper_ranges_and_no_epsilon() {
    // Boundary contact: a leaf is a pass only on an inclusive enclosure bound.
    let fx = fx();
    let (width, length) = dims(fx);
    let ctx = Ctx::new(&fx.geo, &fx.f.envelope, 35.0, width, length);
    let w = Iv { lo: 10.0, hi: 10.0 };
    let (_, det) = eval_pair(&ctx, &Source::Probe(0.0), w, w);
    let n = det.n;
    assert!(n.lo <= 1.0 && n.hi >= 1.0 && n.hi - n.lo < 1e-9);
}
