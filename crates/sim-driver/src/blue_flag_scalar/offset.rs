//! Interval extensions of the offset sources: production `OffsetPath::{dt, dt1,
//! dt2}` (prefix) and the R5B evaluator `R5b::eval` (settling).

use super::interval::{add, clamp_c, div, hull, max_iv, min_iv, mul, powi_tb1, pt, sub, ENTIRE};
use crate::blue_flag_r5b::{Iv, R5b, R5bOutcome};
use crate::planner::OffsetPath;

/// Offset, its slope and its second derivative with respect to arc length.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Offs {
    pub q: Iv,
    pub qs: Iv,
    pub qss: Iv,
}

impl Offs {
    pub(crate) fn constant(q: f64) -> Self {
        Self {
            q: pt(q),
            qs: pt(0.0),
            qss: pt(0.0),
        }
    }
    fn unsupported() -> Self {
        Self {
            q: ENTIRE,
            qs: ENTIRE,
            qss: ENTIRE,
        }
    }
}

/// `f64::rem_euclid(l)`: `r = x % l` (exact), `r < 0 => r + l` (rounded).
fn rem_euclid_iv(x: Iv, l: f64) -> Iv {
    if !x.lo.is_finite() || !x.hi.is_finite() || x.lo <= -l || x.hi >= 2.0 * l {
        return ENTIRE;
    }
    let mut acc: Option<Iv> = None;
    let mut push = |v: Iv| acc = Some(acc.map_or(v, |a| hull(a, v)));
    if x.lo < 0.0 {
        let r = add(
            Iv {
                lo: x.lo,
                hi: x.hi.min(0.0),
            },
            pt(l),
        );
        push(Iv {
            lo: r.lo.max(0.0),
            hi: r.hi.min(l),
        });
    }
    if x.hi >= 0.0 {
        let lo = x.lo.max(0.0);
        if x.hi < l {
            push(Iv { lo, hi: x.hi });
        } else {
            if lo < l {
                push(Iv { lo, hi: l });
            }
            let r = sub(
                Iv {
                    lo: lo.max(l),
                    hi: x.hi,
                },
                pt(l),
            );
            push(Iv {
                lo: r.lo.max(0.0),
                hi: r.hi,
            });
        }
    }
    acc.unwrap_or(ENTIRE)
}

/// `Track::signed_delta_s(from, to)` for a closed track of length `l` (a wrapped
/// query `to`): `d = (to - from).rem_euclid(l)`, `d > l * 0.5 => d - l`.
pub(crate) fn signed_delta_s_iv(from: f64, to: Iv, l: f64) -> Iv {
    let d = rem_euclid_iv(sub(to, pt(from)), l);
    let half = l * 0.5;
    if d.hi <= half {
        d
    } else if d.lo > half {
        sub(d, pt(l))
    } else {
        hull(
            Iv { lo: d.lo, hi: half },
            sub(Iv { lo: half, hi: d.hi }, pt(l)),
        )
    }
}

/// Production `OffsetPath::{dt, dt1, dt2}` at a wrapped query interval `w`
/// (`u = saturate(signed_delta_s(start_s, s) / l_trans)`).
pub(crate) fn path_offsets(path: &OffsetPath, length: f64, w: Iv) -> Offs {
    let delta = signed_delta_s_iv(path.start_s, w, length);
    let u = clamp_c(div(delta, pt(path.l_trans)), 0.0, 1.0);
    let a = path.target - path.start_offset;
    // dt
    let f = add(
        sub(mul(pt(10.0), powi_tb1(u, 3)), mul(pt(15.0), powi_tb1(u, 4))),
        mul(pt(6.0), powi_tb1(u, 5)),
    );
    let q = add(pt(path.start_offset), mul(pt(a), f));
    // dt1 / dt2 are exactly 0.0 when u <= 0 or u >= 1 (branch union on straddle).
    let (qs, qss) = if u.hi <= 0.0 || u.lo >= 1.0 {
        (pt(0.0), pt(0.0))
    } else {
        let inner = Iv {
            lo: u.lo.max(0.0),
            hi: u.hi.min(1.0),
        };
        let om = sub(pt(1.0), inner);
        let c1 = (a / path.l_trans) * 30.0;
        let m = mul(pt(c1), inner);
        let m = mul(m, inner);
        let m = mul(m, om);
        let d1 = mul(m, om);
        let c2 = (a / (path.l_trans * path.l_trans)) * 60.0;
        let m = mul(pt(c2), inner);
        let m = mul(m, om);
        let d2 = mul(m, sub(pt(1.0), mul(pt(2.0), inner)));
        if u.lo > 0.0 && u.hi < 1.0 {
            (d1, d2)
        } else {
            (hull(pt(0.0), d1), hull(pt(0.0), d2))
        }
    };
    Offs { q, qs, qss }
}

/// Production `lerp` of the R5B evaluator: `x = a + u * (b - a)` clamped into
/// `[min(a, b), max(a, b)]` (clamp is monotone in all three arguments).
pub(super) fn lerp_iv(a: Iv, b: Iv, u: Iv) -> Iv {
    let x = add(a, mul(u, sub(b, a)));
    let (lo, hi) = (min_iv(a, b), max_iv(a, b));
    let clamp = |x: f64, l: f64, h: f64| {
        if x < l {
            l
        } else if x > h {
            h
        } else {
            x
        }
    };
    Iv {
        lo: clamp(x.lo, lo.lo, hi.lo),
        hi: clamp(x.hi, lo.hi, hi.hi),
    }
}

/// Production `casteljau` (in-place, same loop structure).
fn casteljau_iv(v: &mut [Iv], u: Iv) -> Iv {
    let mut n = v.len();
    while n > 1 {
        for i in 0..n - 1 {
            v[i] = lerp_iv(v[i], v[i + 1], u);
        }
        n -= 1;
    }
    v[0]
}

/// Production `R5b::eval_u` for an interval `u` in `[0, 1]`.
fn eval_u_iv(r: &R5b, u: Iv) -> (Iv, Iv, Iv) {
    let mut v = r.p.map(pt);
    let q = casteljau_iv(&mut v, u);
    let mut dd = [0.0; 5];
    for (i, x) in dd.iter_mut().enumerate() {
        *x = r.p[i + 1] - r.p[i];
    }
    let mut ee = [0.0; 4];
    for (i, x) in ee.iter_mut().enumerate() {
        *x = dd[i + 1] - dd[i];
    }
    let mut dv = dd.map(pt);
    let mut ev = ee.map(pt);
    let r1 = casteljau_iv(&mut dv, u);
    let r2 = casteljau_iv(&mut ev, u);
    (q, mul(pt(5.0), r1), mul(pt(20.0), r2))
}

/// Production `R5b::eval(s)` over the unwrapped query interval `x`, intersected
/// only with the facts the exact R5B certificate proves for the evaluator's
/// float outputs (`q` in `[min(P0, P5), max(P0, P5)]`, `side * q_s >= 0`, and the
/// exact terminal triple `(Y, 0, 0)` for `s >= S + H`). `Err` signals that an
/// exact fact contradicts the enclosure (an implementation error).
pub(crate) fn r5b_offsets(r: &R5b, x: Iv) -> Result<Offs, String> {
    if r.outcome != R5bOutcome::Pass {
        return Ok(Offs::unsupported());
    }
    let end_s = r.s0 + r.h;
    let terminal = Offs::constant(r.p[5]);
    if x.lo >= end_s {
        return Ok(terminal);
    }
    let xc = Iv {
        lo: x.lo,
        hi: x.hi.min(end_s),
    };
    let u = clamp_c(div(sub(xc, pt(r.s0)), pt(r.h)), 0.0, 1.0);
    let (q, qu, quu) = eval_u_iv(r, u);
    let mut q = q;
    let mut qs = div(qu, pt(r.h));
    let qss = div(quu, pt(r.h * r.h));
    let range = Iv {
        lo: r.p[0].min(r.p[5]),
        hi: r.p[0].max(r.p[5]),
    };
    let sign_half = if r.side > 0.0 {
        Iv {
            lo: 0.0,
            hi: f64::INFINITY,
        }
    } else {
        Iv {
            lo: f64::NEG_INFINITY,
            hi: 0.0,
        }
    };
    if let Some(m) = super::interval::meet(q, range) {
        q = m;
    } else {
        return Err(format!(
            "R5B exact range {range:?} excludes enclosure {q:?}"
        ));
    }
    if let Some(m) = super::interval::meet(qs, sign_half) {
        qs = m;
    } else {
        return Err(format!(
            "R5B exact slope sign excludes enclosure {qs:?} (side {})",
            r.side
        ));
    }
    let mut o = Offs { q, qs, qss };
    if x.hi >= end_s {
        o = Offs {
            q: hull(o.q, terminal.q),
            qs: hull(o.qs, terminal.qs),
            qss: hull(o.qss, terminal.qss),
        };
    }
    Ok(o)
}
