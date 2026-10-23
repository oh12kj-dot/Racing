//! Outward-rounded interval arithmetic for the composed-scalar enclosure
//! (test-only). Contract: `docs/phase-4-blue-flag-scalar-enclosure.md` D1.
//!
//! * `+ - * / sqrt` are IEEE correctly rounded and monotone, so the endpoint
//!   extrema widened by one ulp (`down`/`up`) enclose the production result.
//! * `sin cos tan atan powi` are the declared trust base TB1: every endpoint
//!   value is widened by [`TB1_ULPS`] ulp and the functions are evaluated only
//!   on subintervals where the exact function is monotone.
//! * Any NaN-producing operation yields [`ENTIRE`], which no gate can certify.

use crate::blue_flag_r5b::{down, up, Iv};

/// Unbounded interval returned by every unsupported or NaN-producing operation.
pub(crate) const ENTIRE: Iv = Iv {
    lo: f64::NEG_INFINITY,
    hi: f64::INFINITY,
};

/// TB1 platform error assumption for `sin`, `cos`, `tan`, `atan` and `powi` (ulp).
pub(crate) const TB1_ULPS: u32 = 4;

pub(crate) fn pt(x: f64) -> Iv {
    if x.is_nan() {
        ENTIRE
    } else {
        Iv { lo: x, hi: x }
    }
}

/// Finite, ordered, non-NaN.
pub(crate) fn bounded(a: Iv) -> bool {
    a.lo.is_finite() && a.hi.is_finite() && a.lo <= a.hi
}

fn norm(lo: f64, hi: f64) -> Iv {
    if lo.is_nan() || hi.is_nan() {
        ENTIRE
    } else {
        Iv { lo, hi }
    }
}

pub(crate) fn hull(a: Iv, b: Iv) -> Iv {
    Iv {
        lo: a.lo.min(b.lo),
        hi: a.hi.max(b.hi),
    }
}

/// Intersection; `None` when empty.
pub(crate) fn meet(a: Iv, b: Iv) -> Option<Iv> {
    let lo = a.lo.max(b.lo);
    let hi = a.hi.min(b.hi);
    if lo <= hi {
        Some(Iv { lo, hi })
    } else {
        None
    }
}

// Error-free transforms decide whether a correctly rounded result is exact. An
// exact result needs no widening: it already equals both the production float and
// the exact real value. Every inexact result is widened outward by one ulp.

const TINY: f64 = 1.0e-280;

fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let bb = s - a;
    (s, (a - (s - bb)) + (b - bb))
}

/// Lower / upper candidate of `fl(a + b)`.
fn add_ends(a: f64, b: f64) -> (f64, f64) {
    let (s, e) = two_sum(a, b);
    if !s.is_finite() || e == 0.0 {
        (s, s)
    } else {
        (down(s), up(s))
    }
}

fn mul_ends(a: f64, b: f64) -> (f64, f64) {
    let p = a * b;
    // Below this magnitude the fma residual itself may round, so exactness is not trusted.
    if !p.is_finite() || a == 0.0 || b == 0.0 || (p.abs() >= TINY && a.mul_add(b, -p) == 0.0) {
        (p, p)
    } else {
        (down(p), up(p))
    }
}

fn div_ends(a: f64, b: f64) -> (f64, f64) {
    let q = a / b;
    if !q.is_finite()
        || a == 0.0
        || (q.abs() >= TINY && a.abs() >= TINY && (-q).mul_add(b, a) == 0.0)
    {
        (q, q)
    } else {
        (down(q), up(q))
    }
}

pub(crate) fn add(a: Iv, b: Iv) -> Iv {
    norm(add_ends(a.lo, b.lo).0, add_ends(a.hi, b.hi).1)
}

pub(crate) fn sub(a: Iv, b: Iv) -> Iv {
    norm(add_ends(a.lo, -b.hi).0, add_ends(a.hi, -b.lo).1)
}

fn hull_of_corners(c: [(f64, f64); 4]) -> Iv {
    if c.iter().any(|(l, h)| l.is_nan() || h.is_nan()) {
        return ENTIRE;
    }
    Iv {
        lo: c.iter().map(|x| x.0).fold(f64::INFINITY, f64::min),
        hi: c.iter().map(|x| x.1).fold(f64::NEG_INFINITY, f64::max),
    }
}

pub(crate) fn mul(a: Iv, b: Iv) -> Iv {
    hull_of_corners([
        mul_ends(a.lo, b.lo),
        mul_ends(a.lo, b.hi),
        mul_ends(a.hi, b.lo),
        mul_ends(a.hi, b.hi),
    ])
}

/// Division; a divisor interval that contains zero is unsupported.
pub(crate) fn div(a: Iv, b: Iv) -> Iv {
    if b.lo <= 0.0 && b.hi >= 0.0 {
        return ENTIRE;
    }
    hull_of_corners([
        div_ends(a.lo, b.lo),
        div_ends(a.lo, b.hi),
        div_ends(a.hi, b.lo),
        div_ends(a.hi, b.hi),
    ])
}

pub(crate) fn neg(a: Iv) -> Iv {
    Iv {
        lo: -a.hi,
        hi: -a.lo,
    }
}

pub(crate) fn abs(a: Iv) -> Iv {
    if a.lo >= 0.0 {
        a
    } else if a.hi <= 0.0 {
        neg(a)
    } else {
        Iv {
            lo: 0.0,
            hi: (-a.lo).max(a.hi),
        }
    }
}

/// Correctly rounded square root; a possibly negative argument is unsupported.
pub(crate) fn sqrt(a: Iv) -> Iv {
    if a.lo < 0.0 || a.lo.is_nan() || a.hi.is_nan() {
        return ENTIRE;
    }
    let ends = |x: f64| {
        let q = x.sqrt();
        if (-q).mul_add(q, x) == 0.0 {
            (q, q)
        } else {
            (down(q).max(0.0), up(q))
        }
    };
    Iv {
        lo: ends(a.lo).0,
        hi: ends(a.hi).1,
    }
}

pub(crate) fn min_iv(a: Iv, b: Iv) -> Iv {
    Iv {
        lo: a.lo.min(b.lo),
        hi: a.hi.min(b.hi),
    }
}

pub(crate) fn max_iv(a: Iv, b: Iv) -> Iv {
    Iv {
        lo: a.lo.max(b.lo),
        hi: a.hi.max(b.hi),
    }
}

/// `x.max(c)` for a point `c`.
pub(crate) fn max_c(a: Iv, c: f64) -> Iv {
    Iv {
        lo: a.lo.max(c),
        hi: a.hi.max(c),
    }
}

/// `x.clamp(lo, hi)` / `sim_math::clamp` for point bounds `lo <= hi` (monotone).
pub(crate) fn clamp_c(a: Iv, lo: f64, hi: f64) -> Iv {
    let f = |x: f64| {
        if x < lo {
            lo
        } else if x > hi {
            hi
        } else {
            x
        }
    };
    Iv {
        lo: f(a.lo),
        hi: f(a.hi),
    }
}

/// Production `sim_math::lerp(a, b, t)` as `a + (b - a) * t` (no clamp).
pub(crate) fn lerp_pt(a: f64, b: f64, t: Iv) -> Iv {
    add(pt(a), mul(pt(b - a), t))
}

/// Widens both endpoints outward by `n` ulp.
pub(crate) fn widen(a: Iv, n: u32) -> Iv {
    let (mut lo, mut hi) = (a.lo, a.hi);
    for _ in 0..n {
        lo = down(lo);
        hi = up(hi);
    }
    norm(lo, hi)
}

// The libm endpoint value is within TB1 of the exact endpoint, and an interior
// libm result is within TB1 of an exact value inside the exact endpoint range, so
// enclosing every interior production result needs twice TB1 around endpoint values.
fn widen_val(lo: f64, hi: f64) -> Iv {
    widen(norm(lo, hi), 2 * TB1_ULPS)
}

// ---- TB1 transcendental functions ----

/// `atan` is monotone increasing on the whole real line.
pub(crate) fn atan_tb1(a: Iv) -> Iv {
    widen_val(a.lo.atan(), a.hi.atan())
}

/// `tan` on the monotone branch containing zero; anything near the pole is unsupported.
pub(crate) fn tan_tb1(a: Iv) -> Iv {
    if a.lo > -1.5 && a.hi < 1.5 {
        widen_val(a.lo.tan(), a.hi.tan())
    } else {
        ENTIRE
    }
}

fn pi_iv() -> Iv {
    Iv {
        lo: down(std::f64::consts::PI),
        hi: up(std::f64::consts::PI),
    }
}

fn sin_cos_tb1(a: Iv, is_cos: bool) -> Iv {
    let all = widen(Iv { lo: -1.0, hi: 1.0 }, TB1_ULPS);
    if !bounded(a) || a.hi - a.lo > 7.0 || a.lo.abs() > 1.0e6 || a.hi.abs() > 1.0e6 {
        return all;
    }
    let f = |x: f64| if is_cos { x.cos() } else { x.sin() };
    let (e0, e1) = (f(a.lo), f(a.hi));
    let mut r = widen_val(e0.min(e1), e0.max(e1));
    // Extremum positions: cos at m*pi, sin at pi/2 + m*pi; even m = +1, odd m = -1.
    let offset = if is_cos {
        pt(0.0)
    } else {
        Iv {
            lo: down(std::f64::consts::FRAC_PI_2),
            hi: up(std::f64::consts::FRAC_PI_2),
        }
    };
    let base = if is_cos {
        0.0
    } else {
        std::f64::consts::FRAC_PI_2
    };
    let m0 = ((a.lo - base) / std::f64::consts::PI).floor() as i64 - 1;
    let m1 = ((a.hi - base) / std::f64::consts::PI).ceil() as i64 + 1;
    for m in m0..=m1 {
        let c = add(offset, mul(pt(m as f64), pi_iv()));
        if a.lo <= c.hi && a.hi >= c.lo {
            if m.rem_euclid(2) == 0 {
                r.hi = r.hi.max(up_n(1.0));
            } else {
                r.lo = r.lo.min(down_n(-1.0));
            }
        }
    }
    r
}

fn up_n(mut x: f64) -> f64 {
    for _ in 0..TB1_ULPS {
        x = up(x);
    }
    x
}

fn down_n(mut x: f64) -> f64 {
    for _ in 0..TB1_ULPS {
        x = down(x);
    }
    x
}

pub(crate) fn sin_tb1(a: Iv) -> Iv {
    sin_cos_tb1(a, false)
}

pub(crate) fn cos_tb1(a: Iv) -> Iv {
    sin_cos_tb1(a, true)
}

/// `x.powi(n)` for `n >= 1`, evaluated on monotone pieces only (split at 0 for even `n`).
pub(crate) fn powi_tb1(a: Iv, n: i32) -> Iv {
    debug_assert!(n >= 1);
    if !(a.lo.is_finite() && a.hi.is_finite()) {
        return ENTIRE;
    }
    let (p_lo, p_hi) = (a.lo.powi(n), a.hi.powi(n));
    if n % 2 != 0 || a.lo >= 0.0 {
        widen_val(p_lo, p_hi)
    } else if a.hi <= 0.0 {
        widen_val(p_hi, p_lo)
    } else {
        // Even power across zero: minimum is exactly 0, maximum at an endpoint.
        let mut r = widen_val(p_lo.max(p_hi), p_lo.max(p_hi));
        r.lo = 0.0;
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_ops_enclose_point_results() {
        let a = Iv { lo: -1.5, hi: 2.25 };
        let b = Iv { lo: 0.1, hi: 3.0 };
        for i in 0..=20 {
            for j in 0..=20 {
                let x = a.lo + (a.hi - a.lo) * i as f64 / 20.0;
                let y = b.lo + (b.hi - b.lo) * j as f64 / 20.0;
                for (iv, v) in [
                    (add(a, b), x + y),
                    (sub(a, b), x - y),
                    (mul(a, b), x * y),
                    (div(a, b), x / y),
                ] {
                    assert!(iv.lo <= v && v <= iv.hi);
                }
            }
        }
        assert_eq!(div(a, a), ENTIRE);
        assert_eq!(mul(ENTIRE, pt(0.0)), ENTIRE);
        assert_eq!(sqrt(a), ENTIRE);
        let s = sqrt(Iv { lo: 0.0, hi: 4.0 });
        assert!(s.lo == 0.0 && s.hi >= 2.0);
        assert_eq!(abs(a), Iv { lo: 0.0, hi: 2.25 });
        assert_eq!(abs(Iv { lo: -3.0, hi: -1.0 }), Iv { lo: 1.0, hi: 3.0 });
        assert_eq!(max_c(a, 0.0), Iv { lo: 0.0, hi: 2.25 });
        assert_eq!(clamp_c(a, 0.0, 1.0), Iv { lo: 0.0, hi: 1.0 });
        assert!(meet(a, Iv { lo: 3.0, hi: 4.0 }).is_none());
    }

    #[test]
    fn exact_results_are_not_widened_inexact_ones_are() {
        assert_eq!(add(pt(0.5), pt(0.25)), pt(0.75));
        assert_eq!(sub(pt(8.0), pt(0.5)), pt(7.5));
        assert_eq!(mul(pt(3.0), pt(0.5)), pt(1.5));
        assert_eq!(div(pt(3.0), pt(2.0)), pt(1.5));
        assert_eq!(sqrt(pt(2.25)), pt(1.5));
        // 0.1 + 0.2 is inexact: the interval encloses the float and the exact sum.
        let s = add(pt(0.1), pt(0.2));
        assert!(s.lo < 0.1 + 0.2 && 0.1 + 0.2 < s.hi);
        // Exactness is decided per operation by error-free transforms: sums of nearby
        // floats (Sterbenz) are exact, so a difference of equal floats is exactly zero.
        let x = 4132.088415973119f64;
        assert_eq!(sub(pt(x), pt(x)), pt(0.0));
        let third = div(pt(1.0), pt(3.0));
        assert!(third.lo < 1.0 / 3.0 && 1.0 / 3.0 < third.hi);
        let r = sqrt(pt(2.0));
        assert!(r.lo < 2f64.sqrt() && 2f64.sqrt() < r.hi);
    }

    #[test]
    fn sin_cos_extrema_are_included() {
        // cos has its maximum at 0 inside [-0.1, 0.2] and its minimum at pi.
        let c = cos_tb1(Iv { lo: -0.1, hi: 0.2 });
        assert!(c.hi >= 1.0 && c.lo <= 0.2f64.cos());
        let c = cos_tb1(Iv { lo: 3.0, hi: 3.3 });
        assert!(c.lo <= -1.0 && c.hi >= 3.0f64.cos());
        let s = sin_tb1(Iv { lo: 1.5, hi: 1.7 });
        assert!(s.hi >= 1.0);
        let s = sin_tb1(Iv { lo: -1.7, hi: -1.5 });
        assert!(s.lo <= -1.0);
        // Monotone region has no spurious extremum.
        let s = sin_tb1(Iv { lo: 0.1, hi: 0.2 });
        assert!(s.hi < 0.21 && s.lo > 0.09);
    }

    #[test]
    fn powi_even_straddles_zero() {
        let p = powi_tb1(Iv { lo: -2.0, hi: 1.0 }, 4);
        assert_eq!(p.lo, 0.0);
        assert!(p.hi >= 16.0);
        let p = powi_tb1(Iv { lo: -2.0, hi: -1.0 }, 4);
        assert!(p.lo <= 1.0 && p.hi >= 16.0);
        let p = powi_tb1(Iv { lo: -2.0, hi: 1.0 }, 3);
        assert!(p.lo <= -8.0 && p.hi >= 1.0);
    }
}
