//! TB1 consistency check: the platform `sin`, `cos`, `tan`, `atan` and `powi` are
//! compared against a double-double (about 106 bit) reference on a fixed grid.
//! This is a consistency check of a declared assumption, not a proof of TB1.

use super::interval::{atan_tb1, cos_tb1, powi_tb1, sin_tb1, tan_tb1, TB1_ULPS};
use crate::blue_flag_r5b::{up, Iv};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Dd {
    hi: f64,
    lo: f64,
}

fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let bb = s - a;
    (s, (a - (s - bb)) + (b - bb))
}

fn quick_two_sum(a: f64, b: f64) -> Dd {
    let s = a + b;
    Dd {
        hi: s,
        lo: b - (s - a),
    }
}

fn two_prod(a: f64, b: f64) -> (f64, f64) {
    let p = a * b;
    (p, a.mul_add(b, -p))
}

impl Dd {
    pub(crate) fn from(x: f64) -> Dd {
        Dd { hi: x, lo: 0.0 }
    }
    fn neg(self) -> Dd {
        Dd {
            hi: -self.hi,
            lo: -self.lo,
        }
    }
    fn add(self, b: Dd) -> Dd {
        let (s1, s2) = two_sum(self.hi, b.hi);
        let (t1, t2) = two_sum(self.lo, b.lo);
        let s2 = s2 + t1;
        let r = quick_two_sum(s1, s2);
        quick_two_sum(r.hi, r.lo + t2)
    }
    fn sub(self, b: Dd) -> Dd {
        self.add(b.neg())
    }
    fn mul(self, b: Dd) -> Dd {
        let (p1, p2) = two_prod(self.hi, b.hi);
        quick_two_sum(p1, p2 + (self.hi * b.lo + self.lo * b.hi))
    }
    fn div(self, b: Dd) -> Dd {
        let q1 = self.hi / b.hi;
        let r = self.sub(b.mul(Dd::from(q1)));
        let q2 = r.hi / b.hi;
        let r = r.sub(b.mul(Dd::from(q2)));
        let q3 = r.hi / b.hi;
        let q = quick_two_sum(q1, q2);
        q.add(Dd::from(q3))
    }
    fn sqrt(self) -> Dd {
        let x = 1.0 / self.hi.sqrt();
        let ax = self.hi * x;
        let d = self.sub(Dd::from(ax).mul(Dd::from(ax)));
        Dd::from(ax).add(Dd::from(d.hi * (x * 0.5)))
    }
}

const HALF_PI: Dd = Dd {
    hi: std::f64::consts::FRAC_PI_2,
    lo: 6.123233995736766e-17,
};

/// `(sin r, cos r)` for `|r| <= pi/4` by Taylor series.
fn sin_cos_small(r: Dd) -> (Dd, Dd) {
    let r2 = r.mul(r);
    let mut sin = r;
    let mut cos = Dd::from(1.0);
    let mut ts = r;
    let mut tc = Dd::from(1.0);
    for n in 1..=30 {
        let a = (2 * n - 1) as f64 * (2 * n) as f64;
        tc = tc.mul(r2).div(Dd::from(a)).neg();
        cos = cos.add(tc);
        let b = (2 * n) as f64 * (2 * n + 1) as f64;
        ts = ts.mul(r2).div(Dd::from(b)).neg();
        sin = sin.add(ts);
    }
    (sin, cos)
}

pub(crate) fn dd_sin_cos(x: f64) -> (Dd, Dd) {
    dd_sin_cos_dd(Dd::from(x))
}

fn dd_sin_cos_dd(x: Dd) -> (Dd, Dd) {
    let k = (x.hi / HALF_PI.hi).round();
    let r = x.sub(HALF_PI.mul(Dd::from(k)));
    let (s, c) = sin_cos_small(r);
    match (k as i64).rem_euclid(4) {
        0 => (s, c),
        1 => (c, s.neg()),
        2 => (s.neg(), c.neg()),
        _ => (c.neg(), s),
    }
}

fn atan_small(x: Dd) -> Dd {
    let x2 = x.mul(x);
    let mut term = x;
    let mut sum = x;
    for n in 1..=40 {
        term = term.mul(x2).neg();
        sum = sum.add(term.div(Dd::from((2 * n + 1) as f64)));
    }
    sum
}

pub(crate) fn dd_atan(x: f64) -> Dd {
    let neg = x < 0.0;
    let ax = x.abs();
    let (mut y, inverted) = if ax > 1.0 {
        (Dd::from(1.0).div(Dd::from(ax)), true)
    } else {
        (Dd::from(ax), false)
    };
    for _ in 0..3 {
        let root = Dd::from(1.0).add(y.mul(y)).sqrt();
        y = y.div(Dd::from(1.0).add(root));
    }
    let mut a = atan_small(y);
    a = a.add(a).add(a).add(a).add(a).add(a).add(a).add(a); // times 8 (three halvings)
    if inverted {
        a = HALF_PI.sub(a);
    }
    if neg {
        a.neg()
    } else {
        a
    }
}

pub(crate) fn dd_powi(x: f64, n: i32) -> Dd {
    let mut p = Dd::from(1.0);
    for _ in 0..n {
        p = p.mul(Dd::from(x));
    }
    p
}

/// Distance of `got` from the double-double `want` in ulp of `want`.
pub(crate) fn err_ulps(got: f64, want: Dd) -> f64 {
    let spacing = up(want.hi.abs()) - want.hi.abs();
    if spacing == 0.0 || !spacing.is_finite() {
        return 0.0;
    }
    ((got - want.hi) - want.lo).abs() / spacing
}

struct Report {
    name: &'static str,
    worst: f64,
    at: f64,
    points: usize,
}

fn lin(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    (0..=n)
        .map(|i| lo + (hi - lo) * i as f64 / n as f64)
        .collect()
}

fn reports() -> Vec<Report> {
    let mut out = Vec::new();
    // sin/cos: dense grid over [-4, 4], neighbours of multiples of pi/2, tiny values.
    let mut xs = lin(-4.0, 4.0, 8000);
    for m in -3..=3 {
        let c = m as f64 * std::f64::consts::FRAC_PI_2;
        let (mut u, mut d) = (c, c);
        for _ in 0..8 {
            u = up(u);
            d = -up(-d);
            xs.push(u);
            xs.push(d);
        }
    }
    xs.extend((1..=30).map(|k| 10f64.powi(-k)));
    for (name, is_cos) in [("sin", false), ("cos", true)] {
        let mut r = Report {
            name,
            worst: 0.0,
            at: 0.0,
            points: xs.len(),
        };
        for &x in &xs {
            let (s, c) = dd_sin_cos(x);
            let (got, want) = if is_cos { (x.cos(), c) } else { (x.sin(), s) };
            let e = err_ulps(got, want);
            if e > r.worst {
                r.worst = e;
                r.at = x;
            }
        }
        out.push(r);
    }
    // tan on the supported branch.
    let mut r = Report {
        name: "tan",
        worst: 0.0,
        at: 0.0,
        points: 0,
    };
    for x in lin(-1.45, 1.45, 4000) {
        let (s, c) = dd_sin_cos(x);
        let e = err_ulps(x.tan(), s.div(c));
        r.points += 1;
        if e > r.worst {
            r.worst = e;
            r.at = x;
        }
    }
    out.push(r);
    // atan: linear [-5, 5] and logarithmic magnitudes 1e-12 .. 1e12.
    let mut xs = lin(-5.0, 5.0, 4000);
    for k in -120..=120 {
        let m = 10f64.powf(k as f64 / 10.0);
        xs.push(m);
        xs.push(-m);
    }
    let mut r = Report {
        name: "atan",
        worst: 0.0,
        at: 0.0,
        points: xs.len(),
    };
    for &x in &xs {
        let e = err_ulps(x.atan(), dd_atan(x));
        if e > r.worst {
            r.worst = e;
            r.at = x;
        }
    }
    out.push(r);
    // powi(3,4,5) on [-3, 3] (u in [0,1] is the gate range).
    for (name, n) in [("powi3", 3), ("powi4", 4), ("powi5", 5)] {
        let mut r = Report {
            name,
            worst: 0.0,
            at: 0.0,
            points: 0,
        };
        for x in lin(-3.0, 3.0, 6000).into_iter().chain(lin(0.0, 1.0, 6000)) {
            let e = err_ulps(x.powi(n), dd_powi(x, n));
            r.points += 1;
            if e > r.worst {
                r.worst = e;
                r.at = x;
            }
        }
        out.push(r);
    }
    out
}

#[test]
fn double_double_reference_is_self_consistent() {
    // Correctly rounded known values.
    let (s, c) = dd_sin_cos(1.0);
    assert_eq!(s.hi, 0.8414709848078965);
    assert_eq!(c.hi, 0.5403023058681398);
    assert_eq!(dd_atan(1.0).hi, std::f64::consts::FRAC_PI_4);
    assert_eq!(Dd::from(2.0).sqrt().hi, std::f64::consts::SQRT_2);
    // Identities to far below one double ulp.
    for x in lin(-3.0, 3.0, 60) {
        let (s, c) = dd_sin_cos(x);
        let one = s.mul(s).add(c.mul(c)).sub(Dd::from(1.0));
        assert!(one.hi.abs() < 1e-30, "sin^2+cos^2 at {x}: {}", one.hi);
        let t = s.div(c);
        let back = dd_atan(t.hi);
        // atan(tan x) = x for |x| < pi/2 up to the rounding of t.hi.
        if x.abs() < 1.4 {
            let d = back.hi - x;
            assert!(d.abs() < 1e-14 * (1.0 + t.hi * t.hi), "atan(tan {x})");
        }
        let a = dd_atan(x);
        let (sa, ca) = dd_sin_cos_dd(a);
        let r = sa.div(ca).sub(Dd::from(x));
        assert!(
            r.hi.abs() < 1e-30 * (1.0 + x * x),
            "tan(atan {x}) = {}",
            r.hi
        );
    }
    let p = dd_powi(1.1, 5);
    let q = dd_powi(1.1, 2).mul(dd_powi(1.1, 3));
    assert!(p.sub(q).hi.abs() < 1e-30);
}

#[test]
fn tb1_platform_functions_within_four_ulp_of_reference() {
    let mut worst = 0.0f64;
    for r in reports() {
        println!(
            "TB1 {:6}: max error {:.3} ulp at x={:e} over {} points",
            r.name, r.worst, r.at, r.points
        );
        assert!(
            r.worst <= TB1_ULPS as f64,
            "{} exceeds TB1: {} ulp at {}",
            r.name,
            r.worst,
            r.at
        );
        worst = worst.max(r.worst);
    }
    println!("TB1 worst over all functions: {worst:.3} ulp (declared bound {TB1_ULPS})");
}

/// The widened hull of the endpoint evaluations contains platform evaluations at
/// interior points (empirical support for the per-endpoint 4 ulp widening).
#[test]
fn tb1_interval_functions_contain_interior_platform_values() {
    let cases: Vec<(f64, f64)> = (0..400)
        .map(|i| {
            let lo = -1.3 + 2.6 * (i as f64 / 400.0);
            (lo, lo + 0.003 + 0.0001 * (i % 17) as f64)
        })
        .collect();
    for (lo, hi) in cases {
        let iv = Iv { lo, hi };
        let (sa, ca, ta, aa) = (sin_tb1(iv), cos_tb1(iv), tan_tb1(iv), atan_tb1(iv));
        let p3 = powi_tb1(iv, 3);
        let p4 = powi_tb1(iv, 4);
        let p5 = powi_tb1(iv, 5);
        for j in 0..=64 {
            let x = if j == 64 {
                hi
            } else {
                lo + (hi - lo) * j as f64 / 64.0
            };
            for (b, v) in [
                (sa, x.sin()),
                (ca, x.cos()),
                (ta, x.tan()),
                (aa, x.atan()),
                (p3, x.powi(3)),
                (p4, x.powi(4)),
                (p5, x.powi(5)),
            ] {
                assert!(b.lo <= v && v <= b.hi, "interior {x} in [{lo},{hi}]");
            }
        }
    }
}

/// The exactness-aware interval operations enclose the exact real result of an
/// operation chain (computed in double-double, error far below one ulp), not only
/// the rounded production float.
#[test]
fn interval_chain_encloses_exact_value_and_production_float() {
    use super::interval::{add, div, mul, pt, sqrt, sub};
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut next = move || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut exact_hits = 0;
    for i in 0..30_000 {
        let scale = 10f64.powi((i % 7) - 3);
        let (a, b, c, x, d) = (
            (next() - 0.5) * scale,
            (next() - 0.5) * 3.0,
            (next() - 0.5) * scale * scale,
            next() * 2.0 - 1.0,
            0.25 + next(),
        );
        // ((a*x + b)*x - c) / d, then sqrt(|.| + 1)
        let iv = div(sub(mul(add(mul(pt(a), pt(x)), pt(b)), pt(x)), pt(c)), pt(d));
        let fl = ((a * x + b) * x - c) / d;
        assert!(iv.lo <= fl && fl <= iv.hi, "float {fl} in {iv:?}");
        let ex = Dd::from(a)
            .mul(Dd::from(x))
            .add(Dd::from(b))
            .mul(Dd::from(x))
            .sub(Dd::from(c))
            .div(Dd::from(d));
        assert!(ex.sub(Dd::from(iv.lo)).hi >= 0.0, "exact below lo at {i}");
        assert!(Dd::from(iv.hi).sub(ex).hi >= 0.0, "exact above hi at {i}");
        exact_hits += usize::from(iv.lo == iv.hi);
        let r = sqrt(add(pt(fl.abs()), pt(1.0)));
        let exr = Dd::from(fl.abs()).add(Dd::from(1.0)).sqrt();
        assert!(exr.sub(Dd::from(r.lo)).hi >= 0.0 && Dd::from(r.hi).sub(exr).hi >= 0.0);
    }
    // Some chains are exact (e.g. x = 0 style cases never widen), most are not.
    assert!(exact_hits < 30_000);
}
