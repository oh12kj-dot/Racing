//! Frame-map footprint containment (test-only). Contract and preregistration:
//! `docs/phase-4-blue-flag-footprint-containment.md` (F1, F2).
//!
//! The road frame map is `Phi(sigma, tau) = Pf(sigma) + tau * Bf(sigma)` built from the
//! production `Track::frame_at` tables: position lerp, normalised tangent lerp `Tf`
//! and the Gram-Schmidt lateral `Bf`. A footprint point `P` has the *ideal preimage*
//! `sigma*` solving `g(sigma; P) = (Pf(sigma) - P) . Tf(sigma) = 0` in a window `W`.
//! This module proves, by interval arithmetic (D1 rules of the scalar contract),
//! that every footprint point has a unique ideal preimage in `W` and that its
//! lateral coordinate `tau*` satisfies `r(sigma*) + 1 <= tau* <= l(sigma*) - 1`.
//!
//! # Semantics of the enclosed map
//!
//! The enclosures contain both the production float values and the exact real values of
//! the piecewise formulas: every table difference is an interval (`sub(pt, pt)`), so the
//! ideal map is the exact piecewise-linear lerp of the stored tables, which is
//! continuous at the knots (the closing frame is bit-identical to frame 0; a test
//! asserts it). The derivative arguments are made for that exact real map.
//!
//! # Step map (F2)
//!
//! * step 1: `eval_piece` lower-bounds `dg/dsigma` on every sigma piece
//!   (`R_MONO` when it cannot);
//! * step 2: `g_range_at` evaluates `g` at the window ends (`R_EXISTENCE`);
//! * step 3: `eval_piece` solves the slice `xi(eta)`, rejects a vanishing `E.Tf`
//!   (`R_DENOM`) and bounds `tau = a(sigma) + b(sigma) eta` over `eta` in `[-W/2, W/2]`;
//! * step 4: `eval_piece` compares with the corridor limits (inclusive, no epsilon).

use super::gates::{pose_pair, Ctx, Source, PROBE_M};
use super::geometry::{frame_idx_in, wrap_pairs, Geo};
use super::interval::{
    abs, add, bounded, cos_tb1, div, hull, meet, mul, neg, pt, sin_tb1, sqrt, sub,
};
use crate::blue_flag_r5b::{Iv, R5b};
use crate::planner::OffsetPath;
use sim_track::Track;

/// Window half extension around the station leaf [m] (registered).
pub(crate) const WINDOW_M: f64 = 8.0;
/// sigma bisection levels per piece (registered).
pub(crate) const SIGMA_DEPTH: u32 = 12;
/// Station bisection levels per initial piece (registered with the scalar run).
pub(crate) const STATION_DEPTH: u32 = 12;
/// Station-node visits per candidate, shared by prefix, settling and probe (registered).
pub(crate) const STATION_BUDGET: u32 = 4096;
/// Clearance to the track limits [m].
pub(crate) const CLEARANCE_M: f64 = 1.0;

pub(crate) const R_MONO: u8 = 1;
pub(crate) const R_EXISTENCE: u8 = 2;
pub(crate) const R_DENOM: u8 = 4;
pub(crate) const R_LATERAL: u8 = 8;
pub(crate) const R_BUDGET: u8 = 16;
pub(crate) const R_UNSUPPORTED: u8 = 32;
pub(crate) const REASONS: usize = 6;
pub(crate) const REASON_NAMES: [&str; REASONS] = [
    "non_monotone",
    "existence",
    "denominator",
    "lateral_bound",
    "budget",
    "unsupported",
];

// ---- 3-vector interval helpers ----

pub(crate) type V3 = [Iv; 3];

fn sq(a: Iv) -> Iv {
    let m = abs(a);
    mul(m, m)
}

fn v_sub(a: V3, b: V3) -> V3 {
    [sub(a[0], b[0]), sub(a[1], b[1]), sub(a[2], b[2])]
}

fn v_dot(a: V3, b: V3) -> Iv {
    add(add(mul(a[0], b[0]), mul(a[1], b[1])), mul(a[2], b[2]))
}

fn v_norm(a: V3) -> Iv {
    sqrt(add(add(sq(a[0]), sq(a[1])), sq(a[2])))
}

fn v_cross(a: V3, b: V3) -> V3 {
    [
        sub(mul(a[1], b[2]), mul(a[2], b[1])),
        sub(mul(a[2], b[0]), mul(a[0], b[2])),
        sub(mul(a[0], b[1]), mul(a[1], b[0])),
    ]
}

fn v_hull(a: V3, b: V3) -> V3 {
    [hull(a[0], b[0]), hull(a[1], b[1]), hull(a[2], b[2])]
}

fn v_all_bounded(a: &V3) -> bool {
    a.iter().all(|c| bounded(*c))
}

/// Interval `a + d * t` with `d` an interval enclosing the exact table difference.
fn lerp_d(a: f64, d: Iv, t: Iv) -> Iv {
    add(pt(a), mul(d, t))
}

// ---- frame map ----

/// Per-frame-piece constants (exact-difference intervals and their rates in sigma).
struct Seg {
    a: f64,
    span: Iv,
    dpos: V3,
    dtan: V3,
    dlat: V3,
    /// `Pf'` and `v'` (the rate of the un-normalised tangent lerp).
    rate_pos: V3,
    rate_tan: V3,
}

/// Interval enclosures of the frame map on one frame piece and sigma interval.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FramePiece {
    pub pos: V3,
    pub t: V3,
    pub b: V3,
    /// `Pf'`
    pub dpos: V3,
    /// `Tf'`
    pub dt: V3,
}

/// The cached frame tables of a track (position, tangent, lateral) and per-piece constants.
pub(crate) struct FrameMap {
    pub length: f64,
    s: Vec<f64>,
    pos: Vec<[f64; 3]>,
    tan: Vec<[f64; 3]>,
    lat: Vec<[f64; 3]>,
    segs: Vec<Option<Seg>>,
    /// Enclosures over each whole frame piece (identical to `frame_piece_uncached`).
    full: Vec<Option<FramePiece>>,
}

fn v3(v: sim_math::Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

impl FrameMap {
    pub(crate) fn from_track(track: &Track) -> Self {
        let (s, pos, tan, lat) = track.frame_geometry_table_for_observation();
        Self::new(
            track.length(),
            s.to_vec(),
            pos.iter().map(|v| v3(*v)).collect(),
            tan.iter().map(|v| v3(*v)).collect(),
            lat.iter().map(|v| v3(*v)).collect(),
        )
    }

    /// Builds the map from explicit tables (synthetic tests use analytic ones).
    pub(crate) fn new(
        length: f64,
        s: Vec<f64>,
        pos: Vec<[f64; 3]>,
        tan: Vec<[f64; 3]>,
        lat: Vec<[f64; 3]>,
    ) -> Self {
        let n = s.len();
        assert!(n >= 2 && pos.len() == n && tan.len() == n && lat.len() == n);
        let mut segs = Vec::with_capacity(n - 1);
        for i in 0..n - 1 {
            let span = sub(pt(s[i + 1]), pt(s[i]));
            if !(bounded(span) && span.lo > sim_math::EPSILON) {
                segs.push(None);
                continue;
            }
            let d3 = |t: &[[f64; 3]]| -> V3 {
                std::array::from_fn(|k| sub(pt(t[i + 1][k]), pt(t[i][k])))
            };
            let (dpos, dtan, dlat) = (d3(&pos), d3(&tan), d3(&lat));
            let rate = |d: V3| -> V3 { std::array::from_fn(|k| div(d[k], span)) };
            segs.push(Some(Seg {
                a: s[i],
                span,
                dpos,
                dtan,
                dlat,
                rate_pos: rate(dpos),
                rate_tan: rate(dtan),
            }));
        }
        let mut map = Self {
            length,
            s,
            pos,
            tan,
            lat,
            segs,
            full: Vec::new(),
        };
        map.full = (0..n - 1)
            .map(|i| {
                let whole = Iv {
                    lo: map.s[i],
                    hi: map.s[i + 1],
                };
                map.frame_piece_uncached(i, whole)
            })
            .collect();
        map
    }

    pub(crate) fn frame_s(&self) -> &[f64] {
        &self.s
    }

    /// Plain-float replay of `Track::frame_at(w)` (position, tangent, lateral) for a
    /// wrapped `w`; the test reference for the interval extension.
    pub(crate) fn frame_f64(&self, w: f64) -> ([f64; 3], [f64; 3], [f64; 3]) {
        use sim_math::Vec3;
        let idx = frame_idx_in(&self.s, w);
        let span = self.s[idx + 1] - self.s[idx];
        let f = if span > sim_math::EPSILON {
            (w - self.s[idx]) / span
        } else {
            0.0
        };
        let at = |t: &[[f64; 3]], i: usize| Vec3::new(t[i][0], t[i][1], t[i][2]);
        let position = at(&self.pos, idx).lerp(at(&self.pos, idx + 1), f);
        let tangent = at(&self.tan, idx)
            .lerp(at(&self.tan, idx + 1), f)
            .normalize();
        let ll = at(&self.lat, idx).lerp(at(&self.lat, idx + 1), f);
        let lateral = (ll - tangent * ll.dot(tangent)).normalize();
        (v3(position), v3(tangent), v3(lateral))
    }

    /// Interval extension of `Track::frame_at` (position, normalised tangent lerp,
    /// Gram-Schmidt lateral) and of the piece derivatives `Pf'`, `Tf'`, for a local
    /// (wrapped) station interval `wc` inside frame piece `idx`.
    pub(crate) fn frame_piece(&self, idx: usize, wc: Iv) -> Option<FramePiece> {
        if idx < self.full.len() && wc.lo == self.s[idx] && wc.hi == self.s[idx + 1] {
            return self.full[idx];
        }
        self.frame_piece_uncached(idx, wc)
    }

    /// The enclosure itself (the cache only memoises whole-piece intervals).
    pub(crate) fn frame_piece_uncached(&self, idx: usize, wc: Iv) -> Option<FramePiece> {
        let seg = self.segs.get(idx)?.as_ref()?;
        if !bounded(wc) {
            return None;
        }
        let f = div(sub(wc, pt(seg.a)), seg.span);
        let (pi, ti, li) = (&self.pos[idx], &self.tan[idx], &self.lat[idx]);
        let pos: V3 = std::array::from_fn(|k| lerp_d(pi[k], seg.dpos[k], f));
        let v: V3 = std::array::from_fn(|k| lerp_d(ti[k], seg.dtan[k], f));
        let len = v_norm(v);
        if !(bounded(len) && len.lo > sim_math::EPSILON) {
            return None;
        }
        let t: V3 = std::array::from_fn(|k| div(v[k], len));
        let l: V3 = std::array::from_fn(|k| lerp_d(li[k], seg.dlat[k], f));
        let d = v_dot(l, t);
        let u: V3 = std::array::from_fn(|k| sub(l[k], mul(t[k], d)));
        let ulen = v_norm(u);
        if !(bounded(ulen) && ulen.lo > sim_math::EPSILON) {
            return None;
        }
        let b: V3 = std::array::from_fn(|k| div(u[k], ulen));
        // d/dsigma of normalize(v): (v' - (T . v') T) / |v|.
        let tv = v_dot(t, seg.rate_tan);
        let dt: V3 = std::array::from_fn(|k| div(sub(seg.rate_tan[k], mul(tv, t[k])), len));
        let fp = FramePiece {
            pos,
            t,
            b,
            dpos: seg.rate_pos,
            dt,
        };
        if v_all_bounded(&fp.pos)
            && v_all_bounded(&fp.t)
            && v_all_bounded(&fp.b)
            && v_all_bounded(&fp.dt)
        {
            Some(fp)
        } else {
            None
        }
    }

    /// `(frame piece, local interval)` list covering a wrapped interval `w` in one lap.
    fn plan_wrapped(&self, w: Iv, out: &mut Vec<(usize, Iv)>) {
        let (i_lo, i_hi) = (frame_idx_in(&self.s, w.lo), frame_idx_in(&self.s, w.hi));
        for idx in i_lo..=i_hi.max(i_lo) {
            let wc = Iv {
                lo: w.lo.max(self.s[idx]),
                hi: w.hi.min(self.s[idx + 1]),
            };
            if wc.lo <= wc.hi {
                out.push((idx, wc));
            }
        }
    }

    /// Splits the unwrapped interval `[a, b]` at the seams (laps) and at every frame
    /// knot. Each returned piece lies inside one frame piece (clipped, so a knot point
    /// belongs to both neighbouring pieces). `None` on anything unsupported.
    pub(crate) fn plan(&self, a: f64, b: f64) -> Option<Vec<(usize, Iv)>> {
        if !(a.is_finite() && b.is_finite() && a <= b) {
            return None;
        }
        let mut out = Vec::new();
        for p in wrap_pairs(self.length, Iv { lo: a, hi: b }) {
            // The whole-lap fallback of `wrap_pairs` is unsupported here.
            if p.w.hi - p.w.lo > (b - a) + 1.0e-6 {
                return None;
            }
            self.plan_wrapped(p.w, &mut out);
        }
        if out.is_empty() || out.len() > 4096 {
            None
        } else {
            Some(out)
        }
    }

    /// Footprint pose (F1) for a wrapped station interval `w` with enclosures of
    /// `T + q` and `h_total`: `X = C + B (T+q)`, `E = F cos h + B sin h`,
    /// `N = -F sin h + B cos h`; `C, F, B` is the hull of the frame enclosure over `w`.
    pub(crate) fn pose_from_parts(&self, w: Iv, tq: Iv, ht: Iv) -> Option<Pose> {
        let mut plan = Vec::new();
        self.plan_wrapped(w, &mut plan);
        let mut acc: Option<(V3, V3, V3)> = None;
        for (idx, wc) in plan {
            let fp = self.frame_piece(idx, wc)?;
            acc = Some(match acc {
                None => (fp.pos, fp.t, fp.b),
                Some((c, f, b)) => (v_hull(c, fp.pos), v_hull(f, fp.t), v_hull(b, fp.b)),
            });
        }
        let (c, f, b) = acc?;
        let (cs, sn) = (cos_tb1(ht), sin_tb1(ht));
        let x: V3 = std::array::from_fn(|k| add(c[k], mul(b[k], tq)));
        let e: V3 = std::array::from_fn(|k| add(mul(f[k], cs), mul(b[k], sn)));
        let n: V3 = std::array::from_fn(|k| add(neg(mul(f[k], sn)), mul(b[k], cs)));
        let p = Pose { x, e, n };
        if v_all_bounded(&p.x) && v_all_bounded(&p.e) && v_all_bounded(&p.n) {
            Some(p)
        } else {
            None
        }
    }
}

/// Enclosure of the planned footprint pose over a station leaf.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose {
    pub x: V3,
    pub e: V3,
    pub n: V3,
}

fn pose_hull(a: Pose, b: Pose) -> Pose {
    Pose {
        x: v_hull(a.x, b.x),
        e: v_hull(a.e, b.e),
        n: v_hull(a.n, b.n),
    }
}

// ---- limits ----

/// `Corridor::limit_bounds` as `(t_right, t_left)` over a wrapped station interval.
pub(crate) trait LimitSource {
    fn bounds(&self, w: Iv) -> (Iv, Iv);
}

impl LimitSource for Geo {
    fn bounds(&self, w: Iv) -> (Iv, Iv) {
        self.limit_bounds(w)
    }
}

/// Constant limits (synthetic tests).
pub(crate) struct ConstLimits {
    pub right: f64,
    pub left: f64,
}

impl LimitSource for ConstLimits {
    fn bounds(&self, _w: Iv) -> (Iv, Iv) {
        (pt(self.right), pt(self.left))
    }
}

// ---- footprint evaluation (F2) ----

/// Footprint parameters and registered numerical settings.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BodyParams {
    /// Half length / half width [m].
    pub hl: f64,
    pub hw: f64,
    /// `rho` = half the footprint diagonal, rounded up.
    pub rho: f64,
    pub window: f64,
    pub sigma_depth: u32,
    pub collect: bool,
}

impl BodyParams {
    pub(crate) fn new(length: f64, width: f64) -> Self {
        let (hl, hw) = (length / 2.0, width / 2.0);
        let rho = sqrt(add(mul(pt(hl), pt(hl)), mul(pt(hw), pt(hw)))).hi;
        Self {
            hl,
            hw,
            rho,
            window: WINDOW_M,
            sigma_depth: SIGMA_DEPTH,
            collect: false,
        }
    }
}

struct PieceCtx<'a> {
    map: &'a FrameMap,
    lim: &'a dyn LimitSource,
    prm: &'a BodyParams,
    pose: &'a Pose,
    xi0: Iv,
    hiv: Iv,
}

impl<'a> PieceCtx<'a> {
    fn new(
        map: &'a FrameMap,
        lim: &'a dyn LimitSource,
        prm: &'a BodyParams,
        pose: &'a Pose,
    ) -> Self {
        Self {
            map,
            lim,
            prm,
            pose,
            xi0: Iv {
                lo: -prm.hl,
                hi: prm.hl,
            },
            hiv: Iv {
                lo: -prm.hw,
                hi: prm.hw,
            },
        }
    }
}

/// Result of one sigma piece.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PieceRes {
    /// Steps 1, 3, 4 hold; `margin` is the guaranteed clearance beyond the 1 m threshold.
    Pass {
        tau: Iv,
        oop: Iv,
        margin: f64,
    },
    /// No footprint point can have its preimage in this piece (step 1 holds).
    Skip,
    /// Step 1 holds and the slice `tau` enclosure lies entirely outside the limits.
    Fail {
        tau: Iv,
        oop: Iv,
    },
    Undecided(u8),
}

fn all_bounded(xs: &[Iv]) -> bool {
    xs.iter().all(|x| bounded(*x))
}

/// F2 steps 1, 3 and 4 on one sigma piece.
pub(crate) fn eval_piece_with(
    map: &FrameMap,
    lim: &dyn LimitSource,
    prm: &BodyParams,
    pose: &Pose,
    idx: usize,
    wc: Iv,
) -> PieceRes {
    eval_piece(&PieceCtx::new(map, lim, prm, pose), idx, wc)
}

fn eval_piece(c: &PieceCtx, idx: usize, wc: Iv) -> PieceRes {
    let Some(fp) = c.map.frame_piece(idx, wc) else {
        return PieceRes::Undecided(R_UNSUPPORTED);
    };
    let p = c.pose;
    let (t, b) = (fp.t, fp.b);
    let a = v_sub(fp.pos, p.x); // Pf - X
    let a0 = v_dot(a, t);
    let e = v_dot(p.e, t);
    let n = v_dot(p.n, t);

    // Step 1: dg/dsigma = Pf'.Tf + (Pf - X).Tf' - xi (E.Tf') - eta (N.Tf') > 0, and the
    // contract's bound Pf'.Tf - (|Pf - X| + rho) |Tf'|; each is a valid lower bound.
    let pt_ = v_dot(fp.dpos, t);
    let at = v_dot(a, fp.dt);
    let et = v_dot(p.e, fp.dt);
    let nt = v_dot(p.n, fp.dt);
    let dd = sub(sub(add(pt_, at), mul(c.xi0, et)), mul(c.hiv, nt));
    // |xi E + eta N| <= hl |E| + hw |N| holds without assuming E, N exactly orthonormal.
    let reach = add(
        mul(pt(c.prm.hl), v_norm(p.e)),
        mul(pt(c.prm.hw), v_norm(p.n)),
    );
    let dn = sub(pt_, mul(add(v_norm(a), reach), v_norm(fp.dt)));
    let lb_d = if bounded(dd) {
        dd.lo
    } else {
        f64::NEG_INFINITY
    };
    let lb_n = if bounded(dn) {
        dn.lo
    } else {
        f64::NEG_INFINITY
    };
    if !(bounded(dd) || bounded(dn)) {
        return PieceRes::Undecided(R_UNSUPPORTED);
    }
    if lb_d.max(lb_n) <= 0.0 {
        return PieceRes::Undecided(R_MONO);
    }

    // Step 3: the slice g = 0 is linear in (xi, eta); solve xi(eta) = (a0 - eta n) / e.
    if !all_bounded(&[e, n, a0]) {
        return PieceRes::Undecided(R_UNSUPPORTED);
    }
    if !(e.lo > 0.0 || e.hi < 0.0) {
        return PieceRes::Undecided(R_DENOM);
    }
    let xi = div(sub(a0, mul(c.hiv, n)), e);
    if !bounded(xi) {
        return PieceRes::Undecided(R_UNSUPPORTED);
    }
    if meet(xi, c.xi0).is_none() {
        return PieceRes::Skip;
    }
    // tau = (P - Pf) . Bf = -(A.B) + xi (E.B) + eta (N.B), xi substituted.
    let q0 = div(a0, e);
    let ne = div(n, e);
    let eb = v_dot(p.e, b);
    let nb = v_dot(p.n, b);
    let ab = v_dot(a, b);
    let a_tau = sub(mul(q0, eb), ab);
    let b_tau = sub(nb, mul(ne, eb));
    let tau = add(a_tau, mul(b_tau, c.hiv));
    // Out-of-plane diagnostic (P - Pf) . Nf with Nf = Tf x Bf.
    let nf = v_cross(t, b);
    let an = v_dot(a, nf);
    let en = v_dot(p.e, nf);
    let nn = v_dot(p.n, nf);
    let a_oop = sub(mul(q0, en), an);
    let b_oop = sub(nn, mul(ne, en));
    let oop = add(a_oop, mul(b_oop, c.hiv));
    if !(bounded(tau) && bounded(oop)) {
        return PieceRes::Undecided(R_UNSUPPORTED);
    }

    // Step 4: inclusive thresholds r + 1 <= tau <= l - 1 over the piece.
    let (right, left) = c.lim.bounds(wc);
    if !all_bounded(&[right, left]) {
        return PieceRes::Undecided(R_UNSUPPORTED);
    }
    let r1 = add(right, pt(CLEARANCE_M));
    let l1 = sub(left, pt(CLEARANCE_M));
    let (lo_thr, hi_thr) = (r1.hi, l1.lo);
    if tau.lo >= lo_thr && tau.hi <= hi_thr {
        let margin = (tau.lo - lo_thr).min(hi_thr - tau.hi);
        PieceRes::Pass { tau, oop, margin }
    } else if tau.hi < r1.lo || tau.lo > l1.hi {
        PieceRes::Fail { tau, oop }
    } else {
        PieceRes::Undecided(R_LATERAL)
    }
}

/// F2 step 2 helper: range of `g(sigma; P)` over the footprint at a single station.
fn g_range_at(c: &PieceCtx, sigma: f64) -> Option<Iv> {
    let plan = c.map.plan(sigma, sigma)?;
    let mut acc: Option<Iv> = None;
    for (idx, wc) in plan {
        let fp = c.map.frame_piece(idx, wc)?;
        let a = v_sub(fp.pos, c.pose.x);
        let a0 = v_dot(a, fp.t);
        let e = v_dot(c.pose.e, fp.t);
        let n = v_dot(c.pose.n, fp.t);
        let g = sub(sub(a0, mul(c.xi0, e)), mul(c.hiv, n));
        if !bounded(g) {
            return None;
        }
        acc = Some(acc.map_or(g, |x| hull(x, g)));
    }
    acc
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NodeRes {
    Pass,
    /// Diagnostic only: steps 1-2 hold and a slice `tau` enclosure lies outside the limits.
    FailIndicated,
    Undecided(u8),
}

/// Station-node result with diagnostics.
#[derive(Clone, Debug)]
pub(crate) struct NodeOut {
    pub res: NodeRes,
    /// Hull of the certified/indicated slice `tau` enclosures.
    pub tau: Option<Iv>,
    /// Hull of the out-of-plane enclosures.
    pub oop: Option<Iv>,
    /// Smallest guaranteed margin over the passing pieces.
    pub margin: f64,
    /// First indicated failure: wrapped sigma piece and its `tau` enclosure.
    pub fail: Option<(Iv, Iv)>,
    /// With `BodyParams::collect`: `(frame piece, local sigma, tau)` of every non-skipped piece.
    pub pieces: Vec<(usize, Iv, Iv)>,
}

impl NodeOut {
    fn new() -> Self {
        Self {
            res: NodeRes::Undecided(R_UNSUPPORTED),
            tau: None,
            oop: None,
            margin: f64::INFINITY,
            fail: None,
            pieces: Vec::new(),
        }
    }

    fn add_diag(&mut self, tau: Iv, oop: Iv) {
        self.tau = Some(self.tau.map_or(tau, |x| hull(x, tau)));
        self.oop = Some(self.oop.map_or(oop, |x| hull(x, oop)));
    }
}

/// F2 for one station leaf `[s_lo, s_hi]` (unwrapped) and its pose enclosure.
pub(crate) fn eval_footprint(
    map: &FrameMap,
    lim: &dyn LimitSource,
    prm: &BodyParams,
    pose: &Pose,
    s_lo: f64,
    s_hi: f64,
) -> NodeOut {
    let mut out = NodeOut::new();
    let c = PieceCtx::new(map, lim, prm, pose);
    // Window W = [s.lo - 8, s.hi + 8]; the end points are exactly these floats.
    let (wa, wb) = (s_lo - prm.window, s_hi + prm.window);
    // Step 2: g(W.lo) < 0 < g(W.hi) for the whole footprint.
    let (ga, gb) = (g_range_at(&c, wa), g_range_at(&c, wb));
    let (Some(ga), Some(gb)) = (ga, gb) else {
        out.res = NodeRes::Undecided(R_UNSUPPORTED);
        return out;
    };
    if !(ga.hi < 0.0 && gb.lo > 0.0) {
        out.res = NodeRes::Undecided(R_EXISTENCE);
        return out;
    }
    let Some(plan) = map.plan(wa, wb) else {
        out.res = NodeRes::Undecided(R_UNSUPPORTED);
        return out;
    };
    // Steps 1, 3, 4 on every sigma piece, depth-first. The pieces nearest to the station
    // come first (an evaluation order only: the node passes iff every piece does).
    let mid = plan.len() / 2;
    let mut order: Vec<usize> = (0..plan.len()).collect();
    order.sort_by_key(|&i| (i.abs_diff(mid), i));
    let mut stack: Vec<(usize, Iv, u32)> = order
        .into_iter()
        .rev()
        .map(|i| (plan[i].0, plan[i].1, 0))
        .collect();
    while let Some((idx, wc, depth)) = stack.pop() {
        match eval_piece(&c, idx, wc) {
            PieceRes::Pass { tau, oop, margin } => {
                out.margin = out.margin.min(margin);
                out.add_diag(tau, oop);
                if prm.collect {
                    out.pieces.push((idx, wc, tau));
                }
            }
            PieceRes::Skip => {}
            PieceRes::Fail { tau, oop } => {
                out.add_diag(tau, oop);
                if out.fail.is_none() {
                    out.fail = Some((wc, tau));
                }
                if prm.collect {
                    out.pieces.push((idx, wc, tau));
                }
            }
            PieceRes::Undecided(r) => {
                let mid = 0.5 * (wc.lo + wc.hi);
                if depth < prm.sigma_depth && mid > wc.lo && mid < wc.hi {
                    stack.push((idx, Iv { lo: mid, hi: wc.hi }, depth + 1));
                    stack.push((idx, Iv { lo: wc.lo, hi: mid }, depth + 1));
                } else if out.fail.is_none() || r & (R_MONO | R_UNSUPPORTED) != 0 {
                    // A leaf that cannot be decided ends the node. After an indicated
                    // failure only a missing step-1 proof (or unsupported data) matters.
                    out.res = NodeRes::Undecided(r);
                    return out;
                }
            }
        }
    }
    out.res = if out.fail.is_some() {
        NodeRes::FailIndicated
    } else {
        NodeRes::Pass
    };
    out
}

// ---- station traversal ----

/// Everything fixed for one configuration.
pub(crate) struct BodyCtx<'a> {
    pub ctx: &'a Ctx<'a>,
    pub map: &'a FrameMap,
    pub lim: &'a dyn LimitSource,
    pub prm: BodyParams,
    pub station_depth: u32,
    pub budget: u32,
}

impl<'a> BodyCtx<'a> {
    pub(crate) fn new(ctx: &'a Ctx<'a>, map: &'a FrameMap, lim: &'a dyn LimitSource) -> Self {
        Self {
            ctx,
            map,
            lim,
            prm: BodyParams::new(ctx.length, ctx.width),
            station_depth: STATION_DEPTH,
            budget: STATION_BUDGET,
        }
    }
}

/// Station leaf `x` (unwrapped) -> pose enclosure -> F2.
pub(crate) fn station_node(bc: &BodyCtx, src: &Source, x: Iv) -> Result<NodeOut, String> {
    let mut pose: Option<Pose> = None;
    for pair in wrap_pairs(bc.map.length, x) {
        let (tq, ht) = pose_pair(bc.ctx, src, pair.x, pair.w)?;
        match bc.map.pose_from_parts(pair.w, tq, ht) {
            Some(p) => pose = Some(pose.map_or(p, |q| pose_hull(q, p))),
            None => {
                let mut o = NodeOut::new();
                o.res = NodeRes::Undecided(R_UNSUPPORTED);
                return Ok(o);
            }
        }
    }
    let Some(pose) = pose else {
        let mut o = NodeOut::new();
        o.res = NodeRes::Undecided(R_UNSUPPORTED);
        return Ok(o);
    };
    Ok(eval_footprint(bc.map, bc.lim, &bc.prm, &pose, x.lo, x.hi))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BodyStatus {
    Certified,
    Uncertified,
}

impl BodyStatus {
    pub(crate) fn name(self) -> &'static str {
        match self {
            BodyStatus::Certified => "BODY_CERTIFIED",
            BodyStatus::Uncertified => "BODY_UNCERTIFIED",
        }
    }
}

/// First indicated failure of a segment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FailRec {
    pub station: Iv,
    pub sigma: Iv,
    pub tau: Iv,
}

/// Per-segment accumulator.
#[derive(Clone, Debug)]
pub(crate) struct SegBody {
    pub pass_leaves: u32,
    pub uncert_leaves: u32,
    pub reasons: u8,
    pub fail: Option<FailRec>,
    pub visits: u32,
    pub margin: f64,
    pub margin_at: Iv,
    pub tau: Option<Iv>,
    pub oop: Option<Iv>,
}

impl SegBody {
    fn new() -> Self {
        Self {
            pass_leaves: 0,
            uncert_leaves: 0,
            reasons: 0,
            fail: None,
            visits: 0,
            margin: f64::INFINITY,
            margin_at: Iv { lo: 0.0, hi: 0.0 },
            tau: None,
            oop: None,
        }
    }

    pub(crate) fn status(&self) -> BodyStatus {
        if self.fail.is_none()
            && self.uncert_leaves == 0
            && self.reasons == 0
            && self.pass_leaves > 0
        {
            BodyStatus::Certified
        } else {
            BodyStatus::Uncertified
        }
    }
}

/// Station-node budget (shared by the three segments) and the three accumulators.
#[derive(Clone, Debug)]
pub(crate) struct BodyAcc {
    pub visits: u32,
    pub exhausted: bool,
    pub seg: [SegBody; 3],
}

impl BodyAcc {
    pub(crate) fn new() -> Self {
        Self {
            visits: 0,
            exhausted: false,
            seg: [SegBody::new(), SegBody::new(), SegBody::new()],
        }
    }

    pub(crate) fn status(&self) -> BodyStatus {
        if self.seg.iter().all(|s| s.status() == BodyStatus::Certified) {
            BodyStatus::Certified
        } else {
            BodyStatus::Uncertified
        }
    }

    pub(crate) fn reasons(&self) -> u8 {
        self.seg.iter().fold(0, |m, s| m | s.reasons)
    }

    pub(crate) fn fail(&self) -> Option<(usize, FailRec)> {
        self.seg
            .iter()
            .enumerate()
            .find_map(|(i, s)| s.fail.map(|f| (i, f)))
    }

    /// Smallest guaranteed margin over the segments, with its station interval.
    pub(crate) fn worst_margin(&self) -> (f64, Iv) {
        let mut best = (f64::INFINITY, Iv { lo: 0.0, hi: 0.0 });
        for s in &self.seg {
            if s.margin < best.0 {
                best = (s.margin, s.margin_at);
            }
        }
        best
    }

    pub(crate) fn tau(&self) -> Option<Iv> {
        self.seg.iter().filter_map(|s| s.tau).reduce(hull)
    }

    pub(crate) fn oop(&self) -> Option<Iv> {
        self.seg.iter().filter_map(|s| s.oop).reduce(hull)
    }
}

/// Depth-first, left-before-right midpoint bisection of every initial knot piece of the
/// unwrapped interval `[a, b]` for segment `seg`. Station nodes are counted (interior and
/// leaves) against the shared budget; an indicated failure ends the segment.
pub(crate) fn run_body_segment(
    bc: &BodyCtx,
    src: &Source,
    seg: usize,
    a: f64,
    b: f64,
    acc: &mut BodyAcc,
) -> Result<(), String> {
    if acc.exhausted {
        acc.seg[seg].reasons |= R_BUDGET;
        return Ok(());
    }
    for piece in bc.ctx.geo.partition(a, b) {
        let mut stack: Vec<(Iv, u32)> = vec![(piece, 0)];
        while let Some((iv, depth)) = stack.pop() {
            if acc.visits >= bc.budget {
                acc.exhausted = true;
                acc.seg[seg].reasons |= R_BUDGET;
                return Ok(());
            }
            let node = station_node(bc, src, iv)?;
            acc.visits += 1;
            let sa = &mut acc.seg[seg];
            sa.visits += 1;
            match node.res {
                NodeRes::Pass => {
                    sa.pass_leaves += 1;
                    if node.margin < sa.margin {
                        sa.margin = node.margin;
                        sa.margin_at = iv;
                    }
                    sa.tau = merge(sa.tau, node.tau);
                    sa.oop = merge(sa.oop, node.oop);
                }
                NodeRes::FailIndicated => {
                    let (sigma, tau) = node.fail.expect("fail record");
                    sa.fail = Some(FailRec {
                        station: iv,
                        sigma,
                        tau,
                    });
                    sa.tau = merge(sa.tau, node.tau);
                    sa.oop = merge(sa.oop, node.oop);
                    return Ok(());
                }
                NodeRes::Undecided(r) => {
                    let mid = 0.5 * (iv.lo + iv.hi);
                    if depth >= bc.station_depth || !(mid > iv.lo && mid < iv.hi) {
                        sa.uncert_leaves += 1;
                        sa.reasons |= r;
                    } else {
                        stack.push((Iv { lo: mid, hi: iv.hi }, depth + 1));
                        stack.push((Iv { lo: iv.lo, hi: mid }, depth + 1));
                    }
                }
            }
        }
    }
    Ok(())
}

fn merge(a: Option<Iv>, b: Option<Iv>) -> Option<Iv> {
    match (a, b) {
        (Some(x), Some(y)) => Some(hull(x, y)),
        (x, None) => x,
        (None, y) => y,
    }
}

/// Prefix `[start, S]`: production `OffsetPath`; independent of the settling candidate.
pub(crate) fn run_body_prefix(
    bc: &BodyCtx,
    path: &OffsetPath,
    start: f64,
    handover: f64,
) -> Result<BodyAcc, String> {
    let mut acc = BodyAcc::new();
    run_body_segment(bc, &Source::Path(path), 0, start, handover, &mut acc)?;
    Ok(acc)
}

/// Settling `[S, S+H]` and probe `[S+H, S+H+5]` on top of a copy of the prefix state.
pub(crate) fn run_body_candidate(
    bc: &BodyCtx,
    prefix: &BodyAcc,
    r5b: &R5b,
) -> Result<BodyAcc, String> {
    let mut acc = prefix.clone();
    let end_s = r5b.s0 + r5b.h;
    run_body_segment(bc, &Source::Settling(r5b), 1, r5b.s0, end_s, &mut acc)?;
    run_body_segment(
        bc,
        &Source::Probe(r5b.p[5]),
        2,
        end_s,
        end_s + PROBE_M,
        &mut acc,
    )?;
    Ok(acc)
}
