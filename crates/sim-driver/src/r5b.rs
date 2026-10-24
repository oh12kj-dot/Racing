//! R5B certifiable Bernstein offset representation, production module.
//! Contract: `docs/phase-4-blue-flag-offset-representation.md`, selected for
//! B2 by `docs/phase-4-blue-flag-b2-hybrid.md` (slice B2-1).
//!
//! Sign/range/terminal claims are binary64 comparisons of stored control points.
//! No epsilon applies to them; the 1e-10 threshold bounds only the initial
//! C2 handover jump, which is computed exactly with error-free transforms.
//! The evaluator is deterministic f64 with a fixed operation order and no FMA
//! contraction (Rust never contracts `a + u * (b - a)`); the only fused operation
//! is the error term of [`two_prod`], which is part of the exact certificate and
//! never runs in the evaluator.
//!
//! This is an independent production copy of the logic in the test-only
//! `blue_flag_r5b` module. A test (feature `observation`) compares the two
//! bitwise, so the observation results continue to describe this module.

/// Registered numerical-consistency threshold for the handover jump (u units).
const JUMP_LIMIT: f64 = 1e-10;

/// Certificate verdict of one stored path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum R5bOutcome {
    /// Monotone control polygon, finite span and handover jumps within 1e-10.
    Pass,
    /// The polygon is not monotone (conservative: not proof of reversal).
    PolygonReject,
    /// A handover derivative jump exceeds the registered threshold.
    JumpReject,
    /// Non-finite input, span outside `(0, max_span]`, or `side` not +-1.
    SpanInvalid,
}

/// Stored quintic Bernstein path and its certificate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct R5b {
    pub s0: f64,
    pub h: f64,
    pub side: f64,
    /// Control points P0..P5 [m]. P3 = P4 = P5 = Y are bitwise copies.
    pub p: [f64; 6],
    pub outcome: R5bOutcome,
    /// Exact |5(P1-P0)-b| and |20(P2-2P1+P0)-2c|, rounded once for reporting.
    pub j1: f64,
    pub j2: f64,
}

/// Monotone control polygon in exact binary64 comparisons (mirrored for side<0).
pub(crate) fn polygon_ok(p: &[f64; 6], side: f64) -> bool {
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
    pub(crate) fn build(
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
    pub(crate) fn eval_u(&self, u: f64) -> (f64, f64, f64) {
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
    pub(crate) fn eval(&self, s: f64) -> (f64, f64, f64) {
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

/// Non-overlapping floating-point expansion (exact sum of its components).
#[derive(Clone, Debug, Default)]
pub(crate) struct Expansion(Vec<f64>);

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
    pub(crate) fn approx(&self) -> f64 {
        self.0.iter().sum::<f64>().abs()
    }
    /// Exact |sum| <= t for a binary64 threshold t.
    pub(crate) fn abs_le(&self, t: f64) -> bool {
        let mut hi = self.clone();
        hi.add(-t);
        let mut lo = self.clone();
        lo.add(t);
        hi.sign() <= 0 && lo.sign() >= 0
    }
}

/// Exact 5(P1-P0)-H*d and 20(P2-2P1+P0)-H*H*e.
pub(crate) fn jumps(p: &[f64; 6], h: f64, d: f64, e: f64) -> (Expansion, Expansion) {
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

    /// Fixed-seed ideal-feasible parameters; returns (y, d, e, Y, H).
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
        let mut x = 1.0_f64;
        for _ in 0..64 {
            x = f64::from_bits(x.to_bits() - 1);
            g.push(x);
        }
        let mut x = 0.0_f64;
        for _ in 0..64 {
            x = f64::from_bits(x.to_bits() + 1);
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
    fn terminal_branch_is_exactly_y_zero_zero() {
        for r in pass_cases() {
            let yy = r.p[5];
            for s in [r.s0 + r.h, r.s0 + r.h + 1e-9, r.s0 + r.h * 3.0] {
                let (q, qs, qss) = r.eval(s);
                assert_eq!(q.to_bits(), yy.to_bits());
                assert_eq!((qs.to_bits(), qss.to_bits()), (0, 0));
            }
            assert_eq!(r.p[4] - r.p[3], 0.0);
            assert_eq!(r.p[5] - r.p[4], 0.0);
            let (q, qu, quu) = r.eval_u(1.0);
            assert_eq!(q.to_bits(), yy.to_bits());
            assert_eq!((qu, quu), (0.0, 0.0));
        }
    }

    #[test]
    fn boundary_contact_and_ulp_reject() {
        assert!(polygon_ok(&[0.0, 0.2, 1.0, 1.0, 1.0, 1.0], 1.0));
        assert!(polygon_ok(&[0.0, 0.2, 0.2, 1.0, 1.0, 1.0], 1.0));
        assert!(polygon_ok(&[0.0, -0.2, -1.0, -1.0, -1.0, -1.0], -1.0));
        let below = f64::from_bits(0.2f64.to_bits() - 1);
        assert!(!polygon_ok(&[0.0, 0.2, below, 1.0, 1.0, 1.0], 1.0));
        assert!(!polygon_ok(&[0.0, 0.0, 0.5, 1.0, 1.0, 1.0], 1.0));
        let r = R5b::build(0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 1.0, 10.0);
        assert_eq!(r.outcome, R5bOutcome::PolygonReject, "b=0 needs P1>P0");
    }

    #[test]
    fn span_invalid_and_jump_reject() {
        for (h, side, max) in [
            (0.0, 1.0, 10.0),
            (-1.0, 1.0, 10.0),
            (f64::NAN, 1.0, 10.0),
            (11.0, 1.0, 10.0),
            (1.0, 0.0, 10.0),
        ] {
            let r = R5b::build(0.0, 0.0, 0.1, 0.0, 1.0, h, side, max);
            assert_eq!(r.outcome, R5bOutcome::SpanInvalid);
        }
        let r = R5b::build(0.0, 0.0, 0.1, 0.0, 1.0, 4.0, 1.0, 10.0);
        assert_eq!(r.outcome, R5bOutcome::Pass);
        let mut p = r.p;
        p[1] += 1e-9;
        let (j1, _) = jumps(&p, 4.0, 0.1, 0.0);
        assert!(!j1.abs_le(JUMP_LIMIT));
    }

    #[test]
    fn dense_grid_range_and_sign() {
        let cases = pass_cases();
        for r in &cases {
            let (lo, hi) = (r.p[0].min(r.p[5]), r.p[0].max(r.p[5]));
            for u in grid() {
                let (q, qu, qs_u) = r.eval_u(u);
                assert!(lo <= q && q <= hi, "range u={u}");
                assert!(r.side * qu >= 0.0, "slope sign u={u}");
                assert!(qs_u.is_finite());
            }
        }
    }

    /// The production module and the test-only `blue_flag_r5b` module (whose
    /// observation results are on record) agree bitwise: control points, outcome,
    /// both jumps and the evaluator in value, slope and curvature.
    #[cfg(feature = "observation")]
    #[test]
    fn production_equals_test_only_bitwise() {
        use crate::blue_flag_r5b as t;
        let mut g = Lcg(0xb2_0001);
        let mut compared = 0;
        let mut outcomes = [0usize; 4];
        for i in 0..4000 {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            // Mix ideal-feasible samples with arbitrary (often rejected) inputs.
            let (y, d, e, yy, h) = if i % 4 < 2 {
                sample(&mut g, side)
            } else {
                (
                    (g.next() * 2.0 - 1.0) * 10.0,
                    (g.next() * 2.0 - 1.0) * 0.3,
                    (g.next() * 2.0 - 1.0) * 0.05,
                    (g.next() * 2.0 - 1.0) * 10.0,
                    0.5 + g.next() * 40.0,
                )
            };
            let s0 = g.next() * 100.0;
            let a = R5b::build(s0, y, d, e, yy, h, side, 50.0);
            let b = t::R5b::build(s0, y, d, e, yy, h, side, 50.0);
            let code = |o: R5bOutcome| match o {
                R5bOutcome::Pass => 0,
                R5bOutcome::PolygonReject => 1,
                R5bOutcome::JumpReject => 2,
                R5bOutcome::SpanInvalid => 3,
            };
            let tcode = |o: t::R5bOutcome| match o {
                t::R5bOutcome::Pass => 0,
                t::R5bOutcome::PolygonReject => 1,
                t::R5bOutcome::JumpReject => 2,
                t::R5bOutcome::SpanInvalid => 3,
            };
            assert_eq!(code(a.outcome), tcode(b.outcome), "outcome i={i}");
            outcomes[code(a.outcome)] += 1;
            assert_eq!(
                (a.s0.to_bits(), a.h.to_bits()),
                (b.s0.to_bits(), b.h.to_bits())
            );
            for k in 0..6 {
                assert_eq!(a.p[k].to_bits(), b.p[k].to_bits(), "P{k} i={i}");
            }
            assert_eq!(a.j1.to_bits(), b.j1.to_bits(), "j1 i={i}");
            assert_eq!(a.j2.to_bits(), b.j2.to_bits(), "j2 i={i}");
            let (ja, jb) = (jumps(&a.p, h, d, e), t::jumps(&b.p, h, d, e));
            assert_eq!(ja.0.approx().to_bits(), jb.0.approx().to_bits());
            assert_eq!(ja.1.approx().to_bits(), jb.1.approx().to_bits());
            for u in grid().into_iter().step_by(7) {
                let (x, y2) = (a.eval_u(u), b.eval_u(u));
                assert_eq!(x.0.to_bits(), y2.0.to_bits(), "q u={u}");
                assert_eq!(x.1.to_bits(), y2.1.to_bits(), "q_u u={u}");
                assert_eq!(x.2.to_bits(), y2.2.to_bits(), "q_uu u={u}");
                let s = s0 + u * h;
                let (x, y2) = (a.eval(s), b.eval(s));
                assert_eq!(x.0.to_bits(), y2.0.to_bits());
                assert_eq!(x.1.to_bits(), y2.1.to_bits());
                assert_eq!(x.2.to_bits(), y2.2.to_bits());
            }
            // Terminal branch and just beyond it.
            for s in [s0 + h, s0 + h * 1.5, s0 - 1.0] {
                let (x, y2) = (a.eval(s), b.eval(s));
                assert_eq!(
                    (x.0.to_bits(), x.1.to_bits(), x.2.to_bits()),
                    (y2.0.to_bits(), y2.1.to_bits(), y2.2.to_bits())
                );
            }
            compared += 1;
        }
        assert_eq!(compared, 4000);
        assert!(outcomes[0] > 1000, "enough Pass cases: {outcomes:?}");
        assert!(
            outcomes[1] > 100,
            "enough PolygonReject cases: {outcomes:?}"
        );
    }
}
