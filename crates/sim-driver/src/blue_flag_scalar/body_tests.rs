//! Synthetic consistency checks for the frame-map footprint containment ("Verification
//! before the asset run" of `docs/phase-4-blue-flag-footprint-containment.md`). They
//! compare the interval extension with plain-float and production evaluations and with
//! closed forms; they are consistency tests, not proofs. No preregistered-population
//! candidate is evaluated here: every parameter set below is an arbitrary synthetic one.

use super::body::{
    eval_footprint, eval_piece_with, run_body_candidate, run_body_prefix, run_body_segment,
    station_node, BodyAcc, BodyCtx, BodyParams, BodyStatus, ConstLimits, FrameMap, LimitSource,
    NodeOut, NodeRes, PieceRes, Pose, CLEARANCE_M, R_BUDGET, R_DENOM, R_EXISTENCE, R_LATERAL,
    R_MONO, SIGMA_DEPTH, STATION_BUDGET, STATION_DEPTH, WINDOW_M,
};
use super::gates::{eval_pair, pose_pair, Ctx, Source};
use super::interval::{add, atan_tb1, pt, tan_tb1};
use super::tests::shared_fixture;
use crate::blue_flag_r5b::{Iv, R5b, R5bOutcome};
use crate::planner::{offset_transition_length, OffsetPath};
use sim_math::Vec3;
use sim_track::{CrossSection, Track, TrackDefinition};

type P3 = [f64; 3];

const CAR_L: f64 = 4.6;
const CAR_W: f64 = 1.9;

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

fn dot3(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub3(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add3(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale3(a: P3, s: f64) -> P3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn inside(iv: Iv, v: f64) -> bool {
    iv.lo <= v && v <= iv.hi
}

// ---- synthetic frame maps ----

fn tables(
    len: f64,
    f: impl Fn(f64) -> (P3, P3, P3),
    closed: bool,
) -> (Vec<f64>, Vec<P3>, Vec<P3>, Vec<P3>) {
    let n_steps = (len / 0.5).ceil() as usize;
    let (mut s, mut p, mut t, mut l) = (vec![], vec![], vec![], vec![]);
    for i in 0..=n_steps {
        let raw = if i == n_steps { len } else { i as f64 * 0.5 };
        let eval = if closed && i == n_steps { 0.0 } else { raw };
        let (pp, tt, ll) = f(eval);
        s.push(raw);
        p.push(pp);
        t.push(tt);
        l.push(ll);
    }
    (s, p, t, l)
}

/// Flat straight road along +X (`lateral = up x tangent = -Z`).
fn straight_map(len: f64) -> FrameMap {
    let (s, p, t, l) = tables(
        len,
        |x| ([x, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        false,
    );
    FrameMap::new(len, s, p, t, l)
}

/// Closed flat circle of radius `r`, left-turning (the centre is at the origin, on the
/// left of the direction of travel): `pos = r (sin th, 0, cos th)`, `th = s / r`.
fn arc_map(r: f64) -> FrameMap {
    let len = 2.0 * std::f64::consts::PI * r;
    let (s, p, t, l) = tables(
        len,
        |x| {
            let th = x / r;
            (
                [r * th.sin(), 0.0, r * th.cos()],
                [th.cos(), 0.0, -th.sin()],
                [-th.sin(), 0.0, -th.cos()],
            )
        },
        true,
    );
    FrameMap::new(len, s, p, t, l)
}

/// Closed elevated, banked track built through the production `Track::build`.
fn banked_track() -> Track {
    let n = 24;
    let r = 150.0;
    let centerline: Vec<Vec3> = (0..n)
        .map(|i| {
            let a = 2.0 * std::f64::consts::PI * i as f64 / n as f64;
            Vec3::new(r * a.cos(), 4.0 * (3.0 * a).sin(), r * a.sin())
        })
        .collect();
    let sections: Vec<CrossSection> = (0..n)
        .map(|i| {
            let a = 2.0 * std::f64::consts::PI * i as f64 / n as f64;
            CrossSection {
                banking: 0.25 * (2.0 * a).sin(),
                ..CrossSection::default()
            }
        })
        .collect();
    let def = TrackDefinition {
        name: "synthetic-banked".to_string(),
        centerline,
        sections,
        closed: true,
        sector_splits: vec![0.33, 0.66],
        start_finish: 0.0,
    };
    Track::build(&def).expect("synthetic track")
}

// ---- float reference for the pose, the footprint and the ideal preimage ----

fn ref_pose(map: &FrameMap, s0: f64, tq: f64, h: f64) -> (P3, P3, P3) {
    let (c, f, b) = map.frame_f64(s0.rem_euclid(map.length));
    let x = add3(c, scale3(b, tq));
    let e = add3(scale3(f, h.cos()), scale3(b, h.sin()));
    let n = add3(scale3(f, -h.sin()), scale3(b, h.cos()));
    (x, e, n)
}

fn footprint_points(pose: (P3, P3, P3), hl: f64, hw: f64, nx: usize, ny: usize) -> Vec<P3> {
    let mut v = Vec::new();
    for i in 0..=nx {
        for j in 0..=ny {
            let xi = -hl + 2.0 * hl * i as f64 / nx as f64;
            let eta = -hw + 2.0 * hw * j as f64 / ny as f64;
            v.push(add3(pose.0, add3(scale3(pose.1, xi), scale3(pose.2, eta))));
        }
    }
    v
}

/// Ideal preimage of `p` on the float frame map: bisection of `g` over `[lo, hi]`.
fn ideal_preimage(map: &FrameMap, p: P3, lo: f64, hi: f64) -> Option<(f64, f64)> {
    let l = map.length;
    let g = |sg: f64| {
        let (pos, t, _) = map.frame_f64(sg.rem_euclid(l));
        dot3(sub3(pos, p), t)
    };
    let (mut a, mut b) = (lo, hi);
    if !(g(a) < 0.0 && g(b) > 0.0) {
        return None;
    }
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if g(m) < 0.0 {
            a = m;
        } else {
            b = m;
        }
    }
    let sg = 0.5 * (a + b);
    let (pos, _, bb) = map.frame_f64(sg.rem_euclid(l));
    Some((sg, dot3(sub3(p, pos), bb)))
}

fn pose_at(map: &FrameMap, s0: f64, tq: f64, h: f64) -> Pose {
    map.pose_from_parts(pt(s0.rem_euclid(map.length)), pt(tq), pt(h))
        .expect("pose")
}

fn node_for(
    map: &FrameMap,
    lim: &dyn LimitSource,
    prm: &BodyParams,
    s0: f64,
    tq: f64,
    h: f64,
) -> NodeOut {
    let pose = pose_at(map, s0, tq, h);
    eval_footprint(map, lim, prm, &pose, s0, s0)
}

fn collecting() -> BodyParams {
    let mut p = BodyParams::new(CAR_L, CAR_W);
    p.collect = true;
    p
}

/// A recorded non-skipped piece contains the wrapped station with the `tau` inside.
fn in_pieces(out: &NodeOut, l: f64, sigma: f64, tau: f64) -> bool {
    let w = sigma.rem_euclid(l);
    out.pieces
        .iter()
        .any(|(_, wc, t)| wc.lo - 1e-9 <= w && w <= wc.hi + 1e-9 && inside(*t, tau))
}

// ---- tests ----

#[test]
fn registered_constants_are_unchanged() {
    assert_eq!(
        (WINDOW_M, SIGMA_DEPTH, STATION_DEPTH, STATION_BUDGET),
        (8.0, 12, 12, 4096)
    );
    assert_eq!(CLEARANCE_M, 1.0);
    let p = BodyParams::new(CAR_L, CAR_W);
    assert_eq!((p.window, p.sigma_depth), (8.0, 12));
    assert!(p.rho >= 0.5 * (CAR_L * CAR_L + CAR_W * CAR_W).sqrt());
    assert!(p.rho < 2.6);
    assert_eq!(super::body_observation::BODY_PREREG_SHA256.len(), 64);
}

#[test]
fn closing_frame_is_bit_identical_to_the_first_frame() {
    let fx = shared_fixture();
    for track in [&fx.f.track, &banked_track()] {
        let (s, pos, tan, lat) = track.frame_geometry_table_for_observation();
        let n = s.len();
        assert_eq!(s[0], 0.0);
        assert_eq!(s[n - 1].to_bits(), track.length().to_bits());
        for (a, b) in [(pos, 0), (tan, 0), (lat, 0)].map(|(t, _)| (t[0], t[n - 1])) {
            assert_eq!(
                [a.x.to_bits(), a.y.to_bits(), a.z.to_bits()],
                [b.x.to_bits(), b.y.to_bits(), b.z.to_bits()],
                "seam continuity of the exact frame map"
            );
        }
    }
}

#[test]
fn frame_piece_encloses_production_frame_at() {
    let fx = shared_fixture();
    let banked = banked_track();
    let mut g = Lcg(5);
    for track in [&fx.f.track, &banked] {
        let map = FrameMap::from_track(track);
        let l = map.length;
        let mut checked = 0;
        for k in 0..3000 {
            let c = match k % 10 {
                0 => g.next() * 0.6,
                1 => l - g.next() * 0.6,
                _ => g.next() * l,
            };
            let w = [0.0, 1e-9, 0.05, 0.4, 1.3][k % 5];
            let (a, b) = ((c - w).max(0.0), (c + w).min(l));
            for (idx, wc) in map.plan(a, b).expect("plan") {
                let fp = map.frame_piece(idx, wc).expect("frame piece");
                for i in 0..=8 {
                    let sp = wc.lo + (wc.hi - wc.lo) * i as f64 / 8.0;
                    let sp = sp.clamp(wc.lo, wc.hi);
                    // Production picks its own piece at a knot; compare interior points
                    // and endpoints that production assigns to this very piece.
                    if frame_idx_for(&map, sp) != idx {
                        continue;
                    }
                    let fr = track.frame_at(sp);
                    for (iv, v) in [
                        (fp.pos, fr.position),
                        (fp.t, fr.tangent),
                        (fp.b, fr.lateral),
                    ] {
                        assert!(
                            inside(iv[0], v.x) && inside(iv[1], v.y) && inside(iv[2], v.z),
                            "idx {idx} sp {sp} iv {iv:?} v {v:?}"
                        );
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked > 10_000, "{checked}");
    }
}

fn frame_idx_for(map: &FrameMap, s: f64) -> usize {
    super::geometry::frame_idx_in(map.frame_s(), s)
}

#[test]
fn derivative_enclosures_match_finite_differences() {
    let fx = shared_fixture();
    let banked = banked_track();
    let mut g = Lcg(8);
    for track in [&fx.f.track, &banked] {
        let map = FrameMap::from_track(track);
        let l = map.length;
        for _ in 0..400 {
            let c = g.next() * l;
            let idx = frame_idx_for(&map, c);
            let (lo, hi) = (map.frame_s()[idx], map.frame_s()[idx + 1]);
            if hi - lo < 0.4 {
                continue;
            }
            let wc = Iv { lo, hi };
            let fp = map.frame_piece(idx, wc).unwrap();
            // Pf' is exactly linear inside a piece.
            let (s1, s2) = (lo + 0.05, hi - 0.05);
            let (p1, p2) = (track.frame_at(s1).position, track.frame_at(s2).position);
            let fd = [(p2.x - p1.x), (p2.y - p1.y), (p2.z - p1.z)].map(|d| d / (s2 - s1));
            for (k, d) in fd.iter().enumerate() {
                assert!((d - 0.5 * (fp.dpos[k].lo + fp.dpos[k].hi)).abs() < 1e-8);
                assert!(fp.dpos[k].hi - fp.dpos[k].lo < 1e-9);
            }
            // Tf' against a central difference of the production tangent.
            let sm = 0.5 * (lo + hi);
            let h = 0.02;
            let (t1, t2) = (
                track.frame_at(sm - h).tangent,
                track.frame_at(sm + h).tangent,
            );
            let fdt = [t2.x - t1.x, t2.y - t1.y, t2.z - t1.z].map(|d| d / (2.0 * h));
            let narrow = map
                .frame_piece(
                    idx,
                    Iv {
                        lo: sm - h,
                        hi: sm + h,
                    },
                )
                .unwrap();
            for (k, d) in fdt.iter().enumerate() {
                let iv = narrow.dt[k];
                assert!(
                    iv.lo - 1e-5 <= *d && *d <= iv.hi + 1e-5,
                    "dt {k}: {iv:?} fd {d}"
                );
            }
        }
    }
}

#[test]
fn straight_road_certifies_with_the_exact_rectangle_extent() {
    let map = straight_map(400.0);
    let (tq, h): (f64, f64) = (1.5, 0.1);
    let (hl, hw) = (CAR_L / 2.0, CAR_W / 2.0);
    let ext = hl * h.sin() + hw * h.cos();
    let (tmin, tmax) = (tq - ext, tq + ext);
    let lim = ConstLimits {
        right: -6.0,
        left: 6.0,
    };
    let out = node_for(&map, &lim, &collecting(), 200.0, tq, h);
    assert_eq!(out.res, NodeRes::Pass, "{:?}", out.res);
    let tau = out.tau.unwrap();
    assert!(tau.lo <= tmin && tau.hi >= tmax, "{tau:?} vs {tmin} {tmax}");
    assert!(tau.lo > tmin - 0.1 && tau.hi < tmax + 0.1, "{tau:?}");
    // The exact corners have their preimage inside the recorded pieces.
    let pose = ref_pose(&map, 200.0, tq, h);
    for p in footprint_points(pose, hl, hw, 8, 4) {
        let (sg, t) = ideal_preimage(&map, p, 200.0 - WINDOW_M, 200.0 + WINDOW_M).unwrap();
        assert!(in_pieces(&out, map.length, sg, t), "{sg} {t}");
    }
    // Zero heading: tau range is exactly tq +- W/2.
    let out0 = node_for(&map, &lim, &collecting(), 200.0, tq, 0.0);
    assert_eq!(out0.res, NodeRes::Pass);
    let t0 = out0.tau.unwrap();
    assert!(t0.lo <= tq - hw && t0.hi >= tq + hw && t0.hi - t0.lo < CAR_W + 1e-3);
    // Thresholds are inclusive and exact: just above the exact extent certifies, just
    // below it never does (the corner really violates).
    let above = ConstLimits {
        right: -6.0,
        left: tmax + CLEARANCE_M + 0.02,
    };
    assert_eq!(
        node_for(&map, &above, &collecting(), 200.0, tq, h).res,
        NodeRes::Pass
    );
    let below = ConstLimits {
        right: -6.0,
        left: tmax + CLEARANCE_M - 1e-3,
    };
    assert_ne!(
        node_for(&map, &below, &collecting(), 200.0, tq, h).res,
        NodeRes::Pass
    );
    let below_r = ConstLimits {
        right: tmin - CLEARANCE_M + 1e-3,
        left: 6.0,
    };
    assert_ne!(
        node_for(&map, &below_r, &collecting(), 200.0, tq, h).res,
        NodeRes::Pass
    );
}

#[test]
fn centre_beyond_the_limit_is_an_indicated_failure() {
    let map = straight_map(400.0);
    let lim = ConstLimits {
        right: -6.0,
        left: 5.0,
    };
    let out = node_for(&map, &lim, &collecting(), 200.0, 7.0, 0.05);
    assert_eq!(out.res, NodeRes::FailIndicated);
    let (sigma, tau) = out.fail.unwrap();
    assert!(tau.lo > lim.left - CLEARANCE_M);
    assert!(sigma.lo >= 180.0 && sigma.hi <= 220.0);
}

#[test]
fn constant_radius_arc_encloses_the_exact_corner_preimages() {
    let r = 60.0;
    let map = arc_map(r);
    let lim = ConstLimits {
        right: -8.0,
        left: 8.0,
    };
    let (hl, hw) = (CAR_L / 2.0, CAR_W / 2.0);
    for (s0, tq, h) in [(40.0, 2.0, 0.0), (120.5, -1.5, 0.12), (300.2, 3.0, -0.09)] {
        let out = node_for(&map, &lim, &collecting(), s0, tq, h);
        assert_eq!(out.res, NodeRes::Pass, "s0 {s0}: {:?}", out.res);
        let pose = ref_pose(&map, s0, tq, h);
        let mut closed_min = f64::INFINITY;
        let mut closed_max = f64::NEG_INFINITY;
        for p in footprint_points(pose, hl, hw, 12, 6) {
            // Closed form on the true circle: tau = r - |p - centre|.
            let tau_circle = r - (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            closed_min = closed_min.min(tau_circle);
            closed_max = closed_max.max(tau_circle);
            // Ideal preimage on the lerp frame map (the object that is certified).
            let (sg, t) = ideal_preimage(&map, p, s0 - WINDOW_M, s0 + WINDOW_M).unwrap();
            assert!(
                in_pieces(&out, map.length, sg, t),
                "s0 {s0} sg {sg} tau {t}"
            );
            // The chord interpolation differs from the circle by < r (1 - cos(0.25/r)) + tan terms.
            assert!((t - tau_circle).abs() < 2e-3, "{t} vs {tau_circle}");
        }
        let tau = out.tau.unwrap();
        assert!(tau.lo <= closed_min + 2e-3 && tau.hi >= closed_max - 2e-3);
        // Passing pieces are not refined, so the hull is a coarse superset.
        assert!(
            tau.lo > closed_min - 1.0 && tau.hi < closed_max + 1.0,
            "{tau:?}"
        );
    }
}

#[test]
fn sampled_corners_pass_but_an_interior_edge_violates() {
    // Left turn of radius 18 m: the straight left edge of the footprint bulges towards
    // the centre of curvature in its middle, so the corners have a smaller tau.
    let r = 18.0;
    let map = arc_map(r);
    let (hl, hw) = (CAR_L / 2.0, CAR_W / 2.0);
    let (s0, tq, h) = (25.0, 2.0, 0.0);
    let pose = ref_pose(&map, s0, tq, h);
    let tau_of = |xi: f64, eta: f64| {
        let p = add3(pose.0, add3(scale3(pose.1, xi), scale3(pose.2, eta)));
        ideal_preimage(&map, p, s0 - WINDOW_M, s0 + WINDOW_M)
            .unwrap()
            .1
    };
    let corners = [
        tau_of(-hl, hw),
        tau_of(hl, hw),
        tau_of(-hl, -hw),
        tau_of(hl, -hw),
    ];
    let mid = tau_of(0.0, hw);
    let corner_max = corners.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    assert!(mid > corner_max + 0.1, "{mid} vs {corner_max}");
    // Limit between: corners satisfy tau <= l - 1, the edge midpoint does not.
    let l = 0.5 * (mid + corner_max) + CLEARANCE_M;
    assert!(corner_max <= l - CLEARANCE_M && mid > l - CLEARANCE_M);
    let lim = ConstLimits {
        right: -8.0,
        left: l,
    };
    let out = node_for(&map, &lim, &collecting(), s0, tq, h);
    assert_ne!(
        out.res,
        NodeRes::Pass,
        "an interior edge violates the limit"
    );
    // Control: the same body with a limit above the interior maximum is certified.
    let ok = ConstLimits {
        right: -8.0,
        left: mid + CLEARANCE_M + 0.05,
    };
    assert_eq!(
        node_for(&map, &ok, &collecting(), s0, tq, h).res,
        NodeRes::Pass
    );
}

fn check_against_production(track: &Track, s_list: &[f64]) -> (usize, usize) {
    let map = FrameMap::from_track(track);
    let l = map.length;
    let lim = ConstLimits {
        right: -100.0,
        left: 100.0,
    };
    let (hl, hw) = (CAR_L / 2.0, CAR_W / 2.0);
    let (mut converged, mut total) = (0, 0);
    for &s0 in s_list {
        for (tq, h) in [(1.5, 0.12), (-2.0, -0.1), (0.0, 0.0)] {
            let out = node_for(&map, &lim, &collecting(), s0, tq, h);
            assert_eq!(out.res, NodeRes::Pass, "s0 {s0} tq {tq}: {:?}", out.res);
            let pose = ref_pose(&map, s0, tq, h);
            for p in footprint_points(pose, hl, hw, 14, 6) {
                total += 1;
                let tc = track.world_to_track(Vec3::new(p[0], p[1], p[2]), Some(s0.rem_euclid(l)));
                let f = track.frame_at(tc.s);
                let gres = (f.position - Vec3::new(p[0], p[1], p[2])).dot(f.tangent);
                if gres.abs() > 1.0e-9 {
                    continue; // production did not converge: no claim
                }
                converged += 1;
                assert!(
                    in_pieces(&out, l, tc.s, tc.t),
                    "production result s {} t {} not inside an enclosure (s0 {s0})",
                    tc.s,
                    tc.t
                );
                let oop = (Vec3::new(p[0], p[1], p[2]) - f.position).dot(f.normal);
                assert!(inside(out.oop.unwrap(), oop), "out of plane {oop}");
            }
        }
    }
    println!("production world_to_track converged on {converged}/{total} footprint points");
    (converged, total)
}

#[test]
fn banked_elevated_enclosure_contains_production_world_to_track() {
    let track = banked_track();
    let l = track.length();
    let stations = [l - 0.3, 0.2, 61.7, 260.4, 0.37 * l, 0.8 * l + 0.01, l - 5.0];
    let (conv, total) = check_against_production(&track, &stations);
    assert!(
        conv * 10 >= total * 9,
        "production converged only {conv}/{total}"
    );
}

#[test]
fn registered_track_enclosure_contains_production_world_to_track() {
    let fx = shared_fixture();
    let l = fx.f.track.length();
    // Includes a window across the seam and arbitrary interior stations.
    let stations = [l - 0.2, 3.1, 777.7, 1650.2, 0.61 * l, l - 6.0];
    let (conv, total) = check_against_production(&fx.f.track, &stations);
    assert!(
        conv * 10 >= total * 9,
        "production converged only {conv}/{total}"
    );
}

#[test]
fn short_window_fails_the_existence_check() {
    let map = straight_map(400.0);
    let lim = ConstLimits {
        right: -6.0,
        left: 6.0,
    };
    let mut prm = collecting();
    prm.window = 0.5;
    let out = node_for(&map, &lim, &prm, 200.0, 0.0, 0.0);
    assert_eq!(out.res, NodeRes::Undecided(R_EXISTENCE));
    // The registered window proves it.
    assert_eq!(
        node_for(&map, &lim, &collecting(), 200.0, 0.0, 0.0).res,
        NodeRes::Pass
    );
    // Window just below half the footprint plus a clearance still fails; 2.4 m suffices.
    prm.window = 2.2;
    assert_eq!(
        node_for(&map, &lim, &prm, 200.0, 0.0, 0.0).res,
        NodeRes::Undecided(R_EXISTENCE)
    );
    prm.window = 2.6;
    assert_eq!(
        node_for(&map, &lim, &prm, 200.0, 0.0, 0.0).res,
        NodeRes::Pass
    );
}

#[test]
fn vanishing_e_dot_tangent_makes_the_leaf_uncertified() {
    let map = straight_map(400.0);
    let lim = ConstLimits {
        right: -6.0,
        left: 6.0,
    };
    // The heading enclosure straddles pi/2: the slice runs parallel to an edge.
    let pose = map
        .pose_from_parts(pt(200.0), pt(0.0), Iv { lo: 1.5, hi: 1.65 })
        .unwrap();
    let out = eval_footprint(
        &map,
        &lim,
        &BodyParams::new(CAR_L, CAR_W),
        &pose,
        200.0,
        200.0,
    );
    assert_eq!(out.res, NodeRes::Undecided(R_DENOM));
    // A piece-level call shows the same classification.
    let plan = map.plan(200.0, 200.0).unwrap();
    let r = eval_piece_with(
        &map,
        &lim,
        &BodyParams::new(CAR_L, CAR_W),
        &pose,
        plan[0].0,
        plan[0].1,
    );
    assert!(matches!(r, PieceRes::Undecided(x) if x == R_DENOM));
}

#[test]
fn footprint_beyond_the_centre_of_curvature_is_not_monotone() {
    let r = 12.0;
    let map = arc_map(r);
    let lim = ConstLimits {
        right: -30.0,
        left: 30.0,
    };
    let prm = BodyParams::new(CAR_L, CAR_W);
    // Centre of the body 0.5 m inside the centre of curvature: dg/dsigma < 0 near it.
    let pose = pose_at(&map, 30.0, 11.5, 0.0);
    let plan = map.plan(30.0, 30.0).unwrap();
    let r_ = eval_piece_with(&map, &lim, &prm, &pose, plan[0].0, plan[0].1);
    assert!(
        matches!(r_, PieceRes::Undecided(x) if x == R_MONO),
        "{r_:?}"
    );
    let out = node_for(&map, &lim, &prm, 30.0, 11.5, 0.0);
    assert!(matches!(out.res, NodeRes::Undecided(_)));
    // Control: a body well inside the centre of curvature is monotone and certified.
    let ok = node_for(&map, &lim, &prm, 30.0, 2.0, 0.0);
    assert_eq!(ok.res, NodeRes::Pass);
    let pose_ok = pose_at(&map, 30.0, 2.0, 0.0);
    let r_ok = eval_piece_with(&map, &lim, &prm, &pose_ok, plan[0].0, plan[0].1);
    assert!(!matches!(r_ok, PieceRes::Undecided(x) if x == R_MONO));
}

#[test]
fn seam_window_pieces_cross_the_lap_boundary() {
    let fx = shared_fixture();
    let map = FrameMap::from_track(&fx.f.track);
    let l = map.length;
    let plan = map.plan(l - 7.3, l + 9.1).unwrap();
    // Increasing local coordinate within a lap, and a wrap from ~L to ~0.
    let last_lap_end = plan.iter().position(|(_, w)| w.hi >= l - 1e-9).unwrap();
    assert!(plan[last_lap_end + 1].1.lo <= 1e-9);
    assert!(plan
        .iter()
        .all(|(i, w)| w.lo >= map.frame_s()[*i] && w.hi <= map.frame_s()[i + 1]));
    // The pose station that straddles the seam is evaluated through both laps.
    let lim = ConstLimits {
        right: -100.0,
        left: 100.0,
    };
    let pose = map
        .pose_from_parts(Iv { lo: l - 0.2, hi: l }, pt(1.0), pt(0.05))
        .unwrap();
    let out = eval_footprint(&map, &lim, &collecting(), &pose, l - 0.2, l);
    assert_eq!(out.res, NodeRes::Pass);
}

fn candidates(fx: &super::tests::Fx) -> Vec<(OffsetPath, f64, f64, f64, Vec<R5b>)> {
    let width = fx.f.params.dimensions.width;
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
        for hs in [0.5, 1.0] {
            for ds in [0.25, 0.5] {
                let r = R5b::build(s, y, d, e, y + side * ds * delta, hs * l, side, f64::MAX);
                if r.outcome == R5bOutcome::Pass {
                    rs.push(r);
                }
            }
        }
        assert!(!rs.is_empty());
        out.push((path, v, start, s, rs));
    }
    out
}

#[test]
fn pose_pair_matches_the_scalar_gate_quantities() {
    let fx = shared_fixture();
    let (width, length) = (fx.f.params.dimensions.width, fx.f.params.dimensions.length);
    for (path, v, start, s, rs) in candidates(fx) {
        let ctx = Ctx::new(&fx.geo, &fx.f.envelope, v, width, length);
        let mut srcs: Vec<(Source, f64, f64)> = vec![(Source::Path(&path), start, s)];
        for r in &rs {
            srcs.push((Source::Settling(r), r.s0, r.s0 + r.h));
            srcs.push((Source::Probe(r.p[5]), r.s0 + r.h, r.s0 + r.h + 5.0));
        }
        for (src, a, b) in &srcs {
            for p in fx.geo.partition(*a, *b).into_iter().step_by(7) {
                for pair in super::geometry::wrap_pairs(fx.geo.length, p) {
                    let (_, det) = eval_pair(&ctx, src, pair.x, pair.w);
                    let (tq, ht) = pose_pair(&ctx, src, pair.x, pair.w).unwrap();
                    assert_eq!(tq, add(det.t, det.q));
                    assert_eq!(ht, atan_tb1(add(tan_tb1(det.h), det.qs)));
                }
            }
        }
    }
}

#[test]
fn budget_and_depth_exhaustion_stay_uncertified() {
    let fx = shared_fixture();
    let (width, length) = (fx.f.params.dimensions.width, fx.f.params.dimensions.length);
    let map = FrameMap::from_track(&fx.f.track);
    let (path, v, start, s, rs) = candidates(fx).remove(0);
    let ctx = Ctx::new(&fx.geo, &fx.f.envelope, v, width, length);
    // Budget of three node visits is exhausted by the prefix.
    let mut bc = BodyCtx::new(&ctx, &map, &fx.geo);
    bc.budget = 3;
    let prefix = run_body_prefix(&bc, &path, start, s).unwrap();
    assert!(prefix.exhausted && prefix.visits <= 3);
    assert_eq!(prefix.status(), BodyStatus::Uncertified);
    assert_ne!(prefix.seg[0].reasons & R_BUDGET, 0);
    let acc = run_body_candidate(&bc, &prefix, &rs[0]).unwrap();
    assert_eq!(acc.status(), BodyStatus::Uncertified);
    assert_ne!(acc.seg[1].reasons & R_BUDGET, 0);
    assert_ne!(acc.seg[2].reasons & R_BUDGET, 0);
    assert!(acc.visits <= 3);
    // A prefix that needs bisection exhausts the registered budget...
    let (path, v, start, s, _) = candidates(fx).remove(1);
    let ctx = Ctx::new(&fx.geo, &fx.f.envelope, v, width, length);
    let bc = BodyCtx::new(&ctx, &map, &fx.geo);
    let mut acc = BodyAcc::new();
    run_body_segment(&bc, &Source::Path(&path), 0, start, s, &mut acc).unwrap();
    assert!(acc.exhausted && acc.visits == STATION_BUDGET);
    assert_ne!(acc.seg[0].reasons & (R_BUDGET | R_LATERAL), 0);
    assert_eq!(acc.seg[0].status(), BodyStatus::Uncertified);
    // ...and with station depth 0 every undecided initial piece is an uncertified leaf.
    let mut bc0 = BodyCtx::new(&ctx, &map, &fx.geo);
    bc0.station_depth = 0;
    let mut acc0 = BodyAcc::new();
    run_body_segment(&bc0, &Source::Path(&path), 0, start, s, &mut acc0).unwrap();
    assert!(!acc0.exhausted && acc0.visits < STATION_BUDGET);
    assert!(acc0.seg[0].uncert_leaves > 0);
    assert_eq!(acc0.seg[0].status(), BodyStatus::Uncertified);
    assert_ne!(
        acc0.seg[0].reasons & (R_LATERAL | R_MONO | R_EXISTENCE | R_DENOM),
        0
    );
    // sigma depth 0: a piece needing refinement near a threshold cannot be certified.
    let straight = straight_map(400.0);
    let lim = ConstLimits {
        right: -6.0,
        left: 1.5
            + (CAR_L / 2.0) * 0.1f64.sin()
            + (CAR_W / 2.0) * 0.1f64.cos()
            + CLEARANCE_M
            + 0.02,
    };
    let mut prm = collecting();
    prm.sigma_depth = 0;
    let coarse = node_for(&straight, &lim, &prm, 200.0, 1.5, 0.1);
    assert_eq!(coarse.res, NodeRes::Undecided(R_LATERAL));
    assert_eq!(
        node_for(&straight, &lim, &collecting(), 200.0, 1.5, 0.1).res,
        NodeRes::Pass
    );
}

#[test]
fn whole_piece_cache_equals_the_direct_enclosure() {
    let fx = shared_fixture();
    let map = FrameMap::from_track(&fx.f.track);
    for idx in (0..map.frame_s().len() - 1).step_by(37) {
        let whole = Iv {
            lo: map.frame_s()[idx],
            hi: map.frame_s()[idx + 1],
        };
        let a = map.frame_piece(idx, whole).unwrap();
        let b = map.frame_piece_uncached(idx, whole).unwrap();
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    }
}

#[test]
fn real_asset_candidates_run_and_report_timing() {
    let fx = shared_fixture();
    let (width, length) = (fx.f.params.dimensions.width, fx.f.params.dimensions.length);
    let map = FrameMap::from_track(&fx.f.track);
    let (mut cert, mut total, mut visits) = (0, 0, 0u64);
    let t0 = std::time::Instant::now();
    for (path, v, start, s, rs) in candidates(fx) {
        let ctx = Ctx::new(&fx.geo, &fx.f.envelope, v, width, length);
        let bc = BodyCtx::new(&ctx, &map, &fx.geo);
        let tp = std::time::Instant::now();
        let prefix = run_body_prefix(&bc, &path, start, s).unwrap();
        let prefix_time = tp.elapsed();
        for r in rs.iter().take(2) {
            let tc = std::time::Instant::now();
            let acc = run_body_candidate(&bc, &prefix, r).unwrap();
            println!(
                "v {v} start {start}: prefix {:?} ({} visits) / candidate {:?} -> {} visits {} reasons {:#x} fail {}",
                prefix_time,
                prefix.visits,
                tc.elapsed(),
                acc.status().name(),
                acc.visits,
                acc.reasons(),
                acc.fail().is_some()
            );
            total += 1;
            cert += usize::from(acc.status() == BodyStatus::Certified);
            visits += u64::from(acc.visits);
            assert!(acc.visits <= STATION_BUDGET);
        }
    }
    println!(
        "real-asset sample: {cert}/{total} BODY_CERTIFIED, {visits} station visits, {:?} total",
        t0.elapsed()
    );
}

#[test]
fn station_node_agrees_with_direct_pose_evaluation() {
    let fx = shared_fixture();
    let (width, length) = (fx.f.params.dimensions.width, fx.f.params.dimensions.length);
    let map = FrameMap::from_track(&fx.f.track);
    let (path, v, start, _s, _rs) = candidates(fx).remove(0);
    let ctx = Ctx::new(&fx.geo, &fx.f.envelope, v, width, length);
    let bc = BodyCtx::new(&ctx, &map, &fx.geo);
    let x = Iv {
        lo: start + 3.0,
        hi: start + 3.2,
    };
    let node = station_node(&bc, &Source::Path(&path), x).unwrap();
    let pair = &super::geometry::wrap_pairs(fx.geo.length, x)[0];
    let (tq, ht) = pose_pair(&ctx, &Source::Path(&path), pair.x, pair.w).unwrap();
    let pose = map.pose_from_parts(pair.w, tq, ht).unwrap();
    let direct = eval_footprint(&map, &fx.geo, &bc.prm, &pose, x.lo, x.hi);
    assert_eq!(node.res, direct.res);
    assert_eq!(node.margin.to_bits(), direct.margin.to_bits());
}

/// Arbitrary random starts (not the registered ones): the scalar-certified candidates are
/// re-evaluated by the footprint gate; the printed timing is the basis of the run estimate.
#[test]
fn synthetic_scalar_certified_population_timing_report() {
    use super::gates::{overall_status, run_candidate, run_prefix, Status};
    use crate::blue_flag_settling::{Candidate, ENDS, SPANS};
    let fx = shared_fixture();
    let (width, length) = (fx.f.params.dimensions.width, fx.f.params.dimensions.length);
    let map = FrameMap::from_track(&fx.f.track);
    let mut g = Lcg(99);
    let (mut n_scalar, mut n_body, mut n_cert, mut visits) = (0u32, 0u32, 0u32, 0u64);
    let mut times: Vec<f64> = Vec::new();
    let t_all = std::time::Instant::now();
    let mut reasons = [0u32; 6];
    for k in 0..40 {
        let (v, rt, side, phase) = [
            (20.0, 0.15, 1.0, 0.25),
            (35.0, 0.2, -1.0, 0.5),
            (50.0, 0.35, 1.0, 0.75),
            (35.0, 0.35, -1.0, 0.25),
        ][k % 4];
        let start = g.next() * fx.geo.length;
        let delta = width + 1.0;
        let l = offset_transition_length(side * delta, v, rt, &fx.f.envelope);
        let path = OffsetPath {
            start_s: start,
            start_offset: 0.0,
            target: side * delta,
            l_trans: l,
        };
        let s = start + phase * l;
        let ctx = Ctx::new(&fx.geo, &fx.f.envelope, v, width, length);
        let bc = BodyCtx::new(&ctx, &map, &fx.geo);
        let sp = run_prefix(&ctx, &path, start, s).unwrap();
        let mut bp: Option<BodyAcc> = None;
        for hs in SPANS {
            for ds in ENDS {
                let c = Candidate::new(&path, &fx.f.track, s, hs * l, ds * delta, side);
                let r = R5b::build(s, c.y, c.d, c.e, c.end, c.span, c.side, f64::MAX);
                if r.outcome != R5bOutcome::Pass {
                    continue;
                }
                let accs = run_candidate(&ctx, &sp, &r).unwrap();
                if overall_status(&accs) != Status::Certified {
                    continue;
                }
                n_scalar += 1;
                let t = std::time::Instant::now();
                if bp.is_none() {
                    bp = Some(run_body_prefix(&bc, &path, start, s).unwrap());
                }
                let acc = run_body_candidate(&bc, bp.as_ref().unwrap(), &r).unwrap();
                let dt = t.elapsed().as_secs_f64();
                times.push(dt);
                n_body += 1;
                visits += u64::from(acc.visits);
                if acc.status() == BodyStatus::Certified {
                    n_cert += 1;
                }
                for (b, n) in reasons.iter_mut().enumerate() {
                    *n += u32::from(acc.reasons() & (1 << b) != 0);
                }
            }
        }
    }
    times.sort_by(f64::total_cmp);
    let tot: f64 = times.iter().sum();
    assert!(n_body > 20 && n_cert > 0);
    println!("scalar-certified synthetic: {n_scalar}, body evaluated {n_body}, BODY_CERTIFIED {n_cert}, visits {visits}, total body time {tot:.2}s mean {:.4}s median {:.4}s p90 {:.3}s max {:.3}s; reasons {reasons:?}; wall {:?}",
        tot / n_body.max(1) as f64, times[times.len()/2], times[times.len()*9/10], times[times.len()-1], t_all.elapsed());
}
