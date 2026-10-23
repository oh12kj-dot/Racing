//! R5B certifiable Bernstein offset representation (test-only; never compiled into
//! a production Driver). Contract: `docs/phase-4-blue-flag-offset-representation.md`.
//!
//! Sign/range/terminal claims are binary64 comparisons of stored control points.
//! No epsilon applies to them; the 1e-10 threshold bounds only the initial
//! C2 handover jump, which is computed exactly with error-free transforms.

pub(crate) mod observation;

/// Registered numerical-consistency threshold for the handover jump (u units).
const JUMP_LIMIT: f64 = 1e-10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum R5bOutcome {
    Pass,
    PolygonReject,
    JumpReject,
    SpanInvalid,
}

#[derive(Clone, Copy, Debug)]
pub struct R5b {
    pub s0: f64,
    pub h: f64,
    pub side: f64,
    pub p: [f64; 6],
    pub outcome: R5bOutcome,
    /// Exact |5(P1-P0)-b| and |20(P2-2P1+P0)-2c|, rounded once for reporting.
    pub j1: f64,
    pub j2: f64,
}

/// Monotone control polygon in exact binary64 comparisons (mirrored for side<0).
pub fn polygon_ok(p: &[f64; 6], side: f64) -> bool {
    if side > 0.0 {
        p[1] > p[0] && p[2] >= p[1] && p[3] >= p[2]
    } else {
        p[1] < p[0] && p[2] <= p[1] && p[3] <= p[2]
    }
}

impl R5b {
    /// Builds P0..P5 with the contract's fixed operation order and certifies.
    /// `max_span` is the caller's SPAN/half-lap validity bound for `h`.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        s0: f64,
        y: f64,
        d: f64,
        e: f64,
        yy: f64,
        h: f64,
        side: f64,
        max_span: f64,
    ) -> Self {
        let finite = [s0, y, d, e, yy, h, max_span].iter().all(|v| v.is_finite());
        let span_ok = finite && h > 0.0 && h <= max_span && (side == 1.0 || side == -1.0);
        if !span_ok {
            return Self {
                s0,
                h,
                side,
                p: [y, y, y, yy, yy, yy],
                outcome: R5bOutcome::SpanInvalid,
                j1: f64::NAN,
                j2: f64::NAN,
            };
        }
        let b = h * d;
        let c = (h * h * e) * 0.5;
        let p1 = y + b / 5.0;
        let p2 = (y + (2.0 * b) / 5.0) + c / 10.0;
        let p = [y, p1, p2, yy, yy, yy];
        let (j1_exact, j2_exact) = jumps(&p, h, d, e);
        let (j1, j2) = (j1_exact.approx(), j2_exact.approx());
        let outcome = if !p.iter().all(|v| v.is_finite()) || !polygon_ok(&p, side) {
            R5bOutcome::PolygonReject
        } else if j1_exact.abs_le(JUMP_LIMIT) && j2_exact.abs_le(JUMP_LIMIT) {
            R5bOutcome::Pass
        } else {
            R5bOutcome::JumpReject
        };
        Self {
            s0,
            h,
            side,
            p,
            outcome,
            j1,
            j2,
        }
    }

    /// Value and derivatives with respect to u, deterministic, no FMA.
    pub fn eval_u(&self, u: f64) -> (f64, f64, f64) {
        let mut v = self.p;
        let q = casteljau(&mut v, u);
        let mut dd = [0.0; 5];
        for (i, x) in dd.iter_mut().enumerate() {
            *x = self.p[i + 1] - self.p[i];
        }
        let mut ee = [0.0; 4];
        for (i, x) in ee.iter_mut().enumerate() {
            *x = dd[i + 1] - dd[i];
        }
        let r1 = casteljau(&mut dd, u);
        let r2 = casteljau(&mut ee, u);
        (q, 5.0 * r1, 20.0 * r2)
    }

    /// (value, q_s, q_ss). Exactly (Y,0,0) for s >= S+H.
    pub fn eval(&self, s: f64) -> (f64, f64, f64) {
        if s >= self.s0 + self.h {
            return (self.p[5], 0.0, 0.0);
        }
        let mut u = (s - self.s0) / self.h;
        if u.is_nan() || u <= 0.0 {
            u = 0.0;
        } else if u > 1.0 {
            u = 1.0;
        }
        let (q, qu, quu) = self.eval_u(u);
        (q, qu / self.h, quu / (self.h * self.h))
    }

    /// Outward-rounded enclosure of (q, q_u, q_uu) over u in [u0,u1], intersected
    /// only with facts that the exact certificate proves (Pass only).
    pub fn enclose(&self, u0: f64, u1: f64) -> Option<[Iv; 3]> {
        if !(0.0 <= u0 && u0 <= u1 && u1 <= 1.0) {
            return None;
        }
        let pts: Vec<Iv> = self.p.iter().map(|&x| Iv::pt(x)).collect();
        let d1: Vec<Iv> = (0..5)
            .map(|i| mul(Iv::pt(5.0), sub(pts[i + 1], pts[i])))
            .collect();
        let d2: Vec<Iv> = (0..4)
            .map(|i| mul(Iv::pt(4.0), sub(d1[i + 1], d1[i])))
            .collect();
        let mut q = piece_hull(&pts, u0, u1);
        let mut qu = piece_hull(&d1, u0, u1);
        let mut quu = piece_hull(&d2, u0, u1);
        if self.outcome == R5bOutcome::Pass {
            q = q.meet(Iv {
                lo: self.p[0].min(self.p[5]),
                hi: self.p[0].max(self.p[5]),
            });
            qu = qu.meet(if self.side > 0.0 {
                Iv {
                    lo: 0.0,
                    hi: f64::INFINITY,
                }
            } else {
                Iv {
                    lo: f64::NEG_INFINITY,
                    hi: 0.0,
                }
            });
            if u0 >= 1.0 {
                q = Iv::pt(self.p[5]);
                qu = Iv::pt(0.0);
                quu = Iv::pt(0.0);
            }
        }
        Some([q, qu, quu])
    }
}

fn lerp(a: f64, b: f64, u: f64) -> f64 {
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

fn casteljau(v: &mut [f64], u: f64) -> f64 {
    let mut n = v.len();
    while n > 1 {
        for i in 0..n - 1 {
            v[i] = lerp(v[i], v[i + 1], u);
        }
        n -= 1;
    }
    v[0]
}

// ---- exact arithmetic (Shewchuk expansions) ----

fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let x = a + b;
    let bv = x - a;
    (x, (a - (x - bv)) + (b - bv))
}

/// Exact product a*b = hi + lo; the correctly rounded fused op is used only
/// for the error term of this transform, never in the evaluator.
fn two_prod(a: f64, b: f64) -> (f64, f64) {
    let p = a * b;
    (p, a.mul_add(b, -p))
}

#[derive(Clone, Debug, Default)]
pub struct Expansion(Vec<f64>);

impl Expansion {
    fn add(&mut self, b: f64) {
        let mut q = b;
        let mut out = Vec::with_capacity(self.0.len() + 1);
        for &e in &self.0 {
            let (s, h) = two_sum(q, e);
            q = s;
            if h != 0.0 {
                out.push(h);
            }
        }
        if q != 0.0 {
            out.push(q);
        }
        self.0 = out;
    }
    fn add_prod(&mut self, a: f64, b: f64) {
        let (hi, lo) = two_prod(a, b);
        self.add(hi);
        self.add(lo);
    }
    fn sign(&self) -> i32 {
        match self.0.last() {
            Some(&x) if x > 0.0 => 1,
            Some(_) => -1,
            None => 0,
        }
    }
    /// Sum of components, smallest first (reporting only).
    pub fn approx(&self) -> f64 {
        self.0.iter().sum::<f64>().abs()
    }
    /// Exact |sum| <= t for a binary64 threshold t.
    fn abs_le(&self, t: f64) -> bool {
        let mut hi = self.clone();
        hi.add(-t);
        let mut lo = self.clone();
        lo.add(t);
        hi.sign() <= 0 && lo.sign() >= 0
    }
}

/// Exact 5(P1-P0)-H*d and 20(P2-2P1+P0)-H*H*e.
pub fn jumps(p: &[f64; 6], h: f64, d: f64, e: f64) -> (Expansion, Expansion) {
    let mut j1 = Expansion::default();
    j1.add_prod(5.0, p[1]);
    j1.add_prod(-5.0, p[0]);
    j1.add_prod(-h, d);
    let mut j2 = Expansion::default();
    j2.add_prod(20.0, p[2]);
    j2.add_prod(-40.0, p[1]);
    j2.add_prod(20.0, p[0]);
    let (hh, hl) = two_prod(h, h);
    j2.add_prod(-hh, e);
    j2.add_prod(-hl, e);
    (j1, j2)
}

// ---- outward-rounded intervals ----

// Workspace MSRV is 1.85; f64::next_up/next_down are stable only from 1.86.
pub(crate) fn up(x: f64) -> f64 {
    if x.is_nan() || x == f64::INFINITY {
        x
    } else if x == 0.0 {
        f64::from_bits(1)
    } else if x > 0.0 {
        f64::from_bits(x.to_bits() + 1)
    } else {
        f64::from_bits(x.to_bits() - 1)
    }
}
pub(crate) fn down(x: f64) -> f64 {
    -up(-x)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Iv {
    pub lo: f64,
    pub hi: f64,
}

impl Iv {
    fn pt(x: f64) -> Self {
        Self { lo: x, hi: x }
    }
    fn meet(self, o: Iv) -> Iv {
        Iv {
            lo: self.lo.max(o.lo),
            hi: self.hi.min(o.hi),
        }
    }
}

fn add(a: Iv, b: Iv) -> Iv {
    Iv {
        lo: down(a.lo + b.lo),
        hi: up(a.hi + b.hi),
    }
}
fn sub(a: Iv, b: Iv) -> Iv {
    Iv {
        lo: down(a.lo - b.hi),
        hi: up(a.hi - b.lo),
    }
}
fn mul(a: Iv, b: Iv) -> Iv {
    let c = [a.lo * b.lo, a.lo * b.hi, a.hi * b.lo, a.hi * b.hi];
    let lo = c.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = c.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    Iv {
        lo: down(lo),
        hi: up(hi),
    }
}
fn lerp_iv(a: Iv, b: Iv, t: Iv) -> Iv {
    add(a, mul(t, sub(b, a)))
}

/// De Casteljau edge: control points of the left (or right) sub-piece at t.
fn edge(pts: &[Iv], t: Iv, left: bool) -> Vec<Iv> {
    let mut cur = pts.to_vec();
    let pick = |c: &Vec<Iv>| if left { c[0] } else { c[c.len() - 1] };
    let mut out = vec![pick(&cur)];
    while cur.len() > 1 {
        cur = (0..cur.len() - 1)
            .map(|i| lerp_iv(cur[i], cur[i + 1], t))
            .collect();
        out.push(pick(&cur));
    }
    out
}

/// Hull of the control points of the sub-piece on [u0,u1].
fn piece_hull(pts: &[Iv], u0: f64, u1: f64) -> Iv {
    let l = edge(pts, Iv::pt(u1), true);
    let v = if u1 == 0.0 {
        Iv::pt(0.0)
    } else {
        let r = u0 / u1;
        Iv {
            lo: down(r).max(0.0),
            hi: up(r).min(1.0),
        }
    };
    let r = edge(&l, v, false);
    Iv {
        lo: r.iter().map(|x| x.lo).fold(f64::INFINITY, f64::min),
        hi: r.iter().map(|x| x.hi).fold(f64::NEG_INFINITY, f64::max),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// Fixed-seed ideal-feasible parameters; returns (y, d, e, Y, H, side).
    fn sample(g: &mut Lcg, side: f64) -> (f64, f64, f64, f64, f64) {
        let y = (g.next() * 2.0 - 1.0) * 10.0;
        let h = 1.0 + g.next() * 19.0;
        let a = 0.1 + g.next() * 2.9;
        let b = (0.05 + 0.95 * g.next()) * 2.5 * a;
        let (lo, hi) = (-2.0 * b, 10.0 * a - 4.0 * b);
        let c = lo + (hi - lo) * g.next();
        (y, side * b / h, side * 2.0 * c / (h * h), y + side * a, h)
    }

    fn grid() -> Vec<f64> {
        let mut g: Vec<f64> = (0..=1024).map(|i| i as f64 / 1024.0).collect();
        let mut x = 1.0;
        for _ in 0..64 {
            x = down(x);
            g.push(x);
        }
        let mut x = 0.0;
        for _ in 0..64 {
            x = up(x);
            g.push(x);
        }
        g
    }

    fn pass_cases() -> Vec<R5b> {
        let mut g = Lcg(0x5eed);
        let mut v = Vec::new();
        for i in 0..400 {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let (y, d, e, yy, h) = sample(&mut g, side);
            let r = R5b::build(3.0, y, d, e, yy, h, side, 50.0);
            if r.outcome == R5bOutcome::Pass {
                v.push(r);
            }
        }
        v
    }

    #[test]
    fn construction_copies_and_passes() {
        let r = R5b::build(1.0, 0.25, 0.1, -0.02, 1.5, 8.0, 1.0, 50.0);
        assert_eq!(r.outcome, R5bOutcome::Pass);
        assert_eq!(r.p[0].to_bits(), 0.25f64.to_bits());
        for i in 3..6 {
            assert_eq!(r.p[i].to_bits(), 1.5f64.to_bits());
        }
        assert!(r.j1 <= JUMP_LIMIT && r.j2 <= JUMP_LIMIT);
        assert!(pass_cases().len() >= 380);
    }

    #[test]
    fn ulp_helpers() {
        let tiny = f64::from_bits(1);
        assert_eq!(up(1.0), 1.0 + f64::EPSILON);
        assert_eq!(down(1.0), 1.0 - f64::EPSILON / 2.0);
        assert_eq!(up(-1.0), -(1.0 - f64::EPSILON / 2.0));
        assert_eq!((up(0.0), up(-0.0), down(0.0)), (tiny, tiny, -tiny));
        assert_eq!(up(-tiny).to_bits(), (-0.0f64).to_bits());
    }

    #[test]
    fn terminal_exact() {
        for r in pass_cases() {
            let yy = r.p[5];
            for s in [r.s0 + r.h, r.s0 + r.h + 1e-9, r.s0 + r.h * 3.0] {
                let (q, qs, qss) = r.eval(s);
                assert_eq!(q.to_bits(), yy.to_bits());
                assert_eq!((qs.to_bits(), qss.to_bits()), (0, 0));
            }
            // D3, D4, E3 are exact zeros.
            assert_eq!(r.p[4] - r.p[3], 0.0);
            assert_eq!(r.p[5] - r.p[4], 0.0);
            assert_eq!((r.p[5] - r.p[4]) - (r.p[4] - r.p[3]), 0.0);
            // de Casteljau limit u -> 1.
            let (q, qu, quu) = r.eval_u(1.0);
            assert_eq!(q.to_bits(), yy.to_bits());
            assert_eq!((qu, quu), (0.0, 0.0));
            let (q, qs, _) = r.eval(r.s0 + r.h * down(1.0));
            assert!((q - yy).abs() < 1e-12 && r.side * qs >= 0.0 && qs.abs() < 1e-9);
        }
    }

    #[test]
    fn boundary_contact_and_ulp_reject() {
        // P2 == Y and P1 == P2 pass the polygon.
        assert!(polygon_ok(&[0.0, 0.2, 1.0, 1.0, 1.0, 1.0], 1.0));
        assert!(polygon_ok(&[0.0, 0.2, 0.2, 1.0, 1.0, 1.0], 1.0));
        assert!(polygon_ok(&[0.0, -0.2, -1.0, -1.0, -1.0, -1.0], -1.0));
        // One ulp non-monotone is rejected exactly, in both directions.
        let p2 = down(0.2);
        assert!(!polygon_ok(&[0.0, 0.2, p2, 1.0, 1.0, 1.0], 1.0));
        assert!(!polygon_ok(&[0.0, 0.2, 1.0, down(1.0), 1.0, 1.0], 1.0));
        assert!(!polygon_ok(&[0.0, -0.2, up(-0.2), -1.0, -1.0, -1.0], -1.0));
        assert!(!polygon_ok(&[0.0, 0.0, 0.5, 1.0, 1.0, 1.0], 1.0));
        // Built path with 4b+c=10A boundary (c=0): passes without any tolerance.
        let (h, a) = (2.0, 1.0);
        let b = 10.0 * a / 4.0;
        let r = R5b::build(0.0, 0.0, b / h, 0.0, a, h, 1.0, 10.0);
        assert_eq!(r.outcome, R5bOutcome::Pass);
        assert_eq!(r.p[1], 0.5);
        assert!(r.p[2] <= r.p[3]);
        let r = R5b::build(0.0, 0.0, 0.0, 0.0, 1.0, h, 1.0, 10.0);
        assert_eq!(r.outcome, R5bOutcome::PolygonReject, "b=0 needs P1>P0");
    }

    #[test]
    fn conservative_reject_is_not_reversal() {
        // Derivative control points D=(1,-0.5,1): D1^2 <= D0*D2, so ideal Q>=0.
        let p = [0.0, 0.2, 0.1, 0.3, 0.3, 0.3];
        assert!(!polygon_ok(&p, 1.0));
        let (d0, d1, d2) = (1.0f64, -0.5f64, 1.0f64);
        assert!(d1 * d1 <= d0 * d2);
        let r = R5b {
            s0: 0.0,
            h: 1.0,
            side: 1.0,
            p,
            outcome: R5bOutcome::PolygonReject,
            j1: 0.0,
            j2: 0.0,
        };
        for u in grid() {
            assert!(r.eval_u(u).1 >= 0.0, "no actual reversal at u={u}");
        }
        // Same shape through build: b=1, c=-3 violates c>=-2b, so it is a conservative reject.
        let b = R5b::build(0.0, 0.0, 1.0, -6.0, 0.3, 1.0, 1.0, 10.0);
        assert_eq!(b.outcome, R5bOutcome::PolygonReject);
    }

    #[test]
    fn span_invalid_and_jump_reject() {
        for (h, side, max) in [
            (0.0, 1.0, 10.0),
            (-1.0, 1.0, 10.0),
            (f64::NAN, 1.0, 10.0),
            (f64::INFINITY, 1.0, f64::INFINITY),
            (11.0, 1.0, 10.0),
            (1.0, 0.0, 10.0),
        ] {
            let r = R5b::build(0.0, 0.0, 0.1, 0.0, 1.0, h, side, max);
            assert_eq!(r.outcome, R5bOutcome::SpanInvalid);
        }
        // Jump >1e-10 with a monotone polygon: direct jumps() on a perturbed P1.
        let r = R5b::build(0.0, 0.0, 0.1, 0.0, 1.0, 4.0, 1.0, 10.0);
        assert_eq!(r.outcome, R5bOutcome::Pass);
        let mut p = r.p;
        p[1] += 1e-9;
        let (j1, _) = jumps(&p, 4.0, 0.1, 0.0);
        assert!(!j1.abs_le(JUMP_LIMIT));
        assert!(j1.approx() > 4e-9 && j1.approx() < 6e-9);
        // A caller-declared derivative inconsistent with the stored points.
        let r = R5b::build(0.0, 0.0, 0.1, 0.0, 1.0, 4.0, 1.0, 10.0);
        let (j1, j2) = jumps(&r.p, 4.0, 0.1 + 1e-9, 0.0);
        assert!(!j1.abs_le(JUMP_LIMIT) && j2.abs_le(JUMP_LIMIT));
    }

    #[test]
    fn mirrored_bitwise() {
        let mut g = Lcg(77);
        for _ in 0..200 {
            let (y, d, e, yy, h) = sample(&mut g, 1.0);
            let a = R5b::build(2.0, y, d, e, yy, h, 1.0, 50.0);
            let b = R5b::build(2.0, -y, -d, -e, -yy, h, -1.0, 50.0);
            assert_eq!(a.outcome, b.outcome);
            for i in 0..6 {
                assert_eq!(a.p[i].to_bits(), (-b.p[i]).to_bits());
            }
            for u in grid() {
                let (x, y2) = (a.eval_u(u), b.eval_u(u));
                for (m, n) in [(x.0, y2.0), (x.1, y2.1), (x.2, y2.2)] {
                    assert!(m == -n && (m == 0.0 || m.to_bits() == (-n).to_bits()));
                }
            }
        }
    }

    #[test]
    fn dense_grid_range_and_sign() {
        let cases = pass_cases();
        assert!(cases.len() >= 380);
        for r in &cases {
            let (lo, hi) = (r.p[0].min(r.p[5]), r.p[0].max(r.p[5]));
            for u in grid() {
                let (q, qu, qs_u) = r.eval_u(u);
                assert!(lo <= q && q <= hi, "range u={u}");
                assert!(r.side * qu >= 0.0, "slope sign u={u}");
                assert!(qs_u.is_finite());
                let s = r.s0 + u * r.h;
                let (q, qs, _) = r.eval(s);
                assert!(lo <= q && q <= hi && r.side * qs >= 0.0, "s grid u={u}");
            }
        }
    }

    #[test]
    fn exact_jumps_match_fraction_reference() {
        // Python Fraction values for the same op-order stored points (exact).
        let cases = [
            (
                (9.75, 0.0123, -0.0007, 9.95, 7.5),
                1.8344700758454735e-15,
                7.389244381303395e-15,
            ),
            (
                (-9.8, -0.0371, 0.0011, -9.1, 12.25),
                1.3825746103535153e-15,
                1.0301452074180928e-14,
            ),
            (
                (0.1, 0.3, 0.02, 2.5, 6.0),
                1.3877787807814457e-16,
                1.1796119636642288e-15,
            ),
        ];
        for ((y, d, e, yy, h), want1, want2) in cases {
            let r = R5b::build(0.0, y, d, e, yy, h, 1.0, 50.0);
            let (j1, j2) = jumps(&r.p, h, d, e);
            assert_eq!(j1.approx(), want1);
            assert_eq!(j2.approx(), want2);
            assert_eq!((r.j1, r.j2), (want1, want2));
            assert!(j1.abs_le(JUMP_LIMIT) && j2.abs_le(JUMP_LIMIT));
        }
    }

    #[test]
    fn enclosure_contains_point_evaluations() {
        for r in pass_cases().iter().take(60) {
            for i in 0..16 {
                for k in i..=16 {
                    let (u0, u1) = (i as f64 / 16.0, k as f64 / 16.0);
                    let [q, qu, quu] = r.enclose(u0, u1).unwrap();
                    assert!(q.lo <= q.hi && qu.lo <= qu.hi && quu.lo <= quu.hi);
                    for j in 0..=8 {
                        let u = u0 + (u1 - u0) * j as f64 / 8.0;
                        let (a, b, c) = r.eval_u(u);
                        assert!(q.lo <= a && a <= q.hi, "q [{u0},{u1}] u={u}");
                        assert!(qu.lo <= b && b <= qu.hi, "q_u [{u0},{u1}] u={u}");
                        assert!(quu.lo <= c && c <= quu.hi, "q_uu [{u0},{u1}] u={u}");
                    }
                }
            }
            let [q, qu, quu] = r.enclose(1.0, 1.0).unwrap();
            assert_eq!((q, qu, quu), (Iv::pt(r.p[5]), Iv::pt(0.0), Iv::pt(0.0)));
            assert!(r.enclose(0.5, 0.25).is_none() && r.enclose(0.0, 1.5).is_none());
        }
    }
}
