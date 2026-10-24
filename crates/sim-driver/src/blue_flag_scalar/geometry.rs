//! Interval extensions of the production reference-geometry queries
//! (`Trajectory::{t_at, curvature_at, heading_offset_at}`, `Corridor::limit_bounds`,
//! `Track::frame_at(..).banking`). Each extension replays the production
//! operation order and branches on the cached tables; every index/floor is
//! resolved per cell and cells crossed by an interval are united (hull).

use super::interval::{add, atan_tb1, bounded, div, hull, lerp_pt, mul, pt, sub, widen, ENTIRE};
use crate::blue_flag_r5b::{down, up, Iv};
use sim_line::{Corridor, Trajectory};
use sim_track::Track;

/// `a * b = p + e` exactly (the fused op is used only for the error term).
fn two_prod(a: f64, b: f64) -> (f64, f64) {
    let p = a * b;
    (p, a.mul_add(b, -p))
}

/// Unwrapped sub-interval `x` paired with the wrapped interval `w` that
/// production computes for it (`rem_euclid(length)`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pair {
    pub x: Iv,
    pub w: Iv,
}

/// Enclosure of `s.rem_euclid(length)` (as used by `Track::wrap_s` and
/// `Stations::wrap_s`) for every float in `x`, resolved per lap. A lap boundary
/// that is not exactly representable is covered because a lap is selected
/// whenever the interval touches an outward-rounded bound of it.
pub(crate) fn wrap_pairs(length: f64, x: Iv) -> Vec<Pair> {
    let whole = || {
        vec![Pair {
            x,
            w: Iv {
                lo: 0.0,
                hi: length,
            },
        }]
    };
    if !bounded(x) || x.lo <= -length || x.hi > 1.0e9 {
        return whole();
    }
    let mut out = Vec::with_capacity(2);
    if x.lo < 0.0 {
        // r = x % L = x (|x| < L, exact); r < 0 => r + L (rounded).
        let xc = Iv {
            lo: x.lo,
            hi: x.hi.min(0.0),
        };
        let w = add(xc, pt(length));
        out.push(Pair {
            x: xc,
            w: Iv {
                lo: w.lo.max(0.0),
                hi: w.hi.min(length),
            },
        });
    }
    if x.hi >= 0.0 {
        let lo = x.lo.max(0.0);
        let k0 = ((lo / length).floor() as i64 - 1).max(0);
        let k1 = (x.hi / length).floor() as i64 + 1;
        for k in k0..=k1 {
            let (p, e) = two_prod(k as f64, length);
            let (p1, _) = two_prod((k + 1) as f64, length);
            let (k_lo, k_hi) = (down(p), up(p1));
            if lo > k_hi || x.hi < k_lo {
                continue;
            }
            let xc = Iv {
                lo: lo.max(k_lo),
                hi: x.hi.min(k_hi),
            };
            // fmod is exact: wrapped = x - kL (kL = p + e exactly).
            let w = sub(sub(xc, pt(p)), pt(e));
            let w = Iv {
                lo: w.lo.max(0.0),
                hi: w.hi.min(length),
            };
            if w.lo <= w.hi {
                out.push(Pair { x: xc, w });
            }
        }
    }
    if out.is_empty() || out.len() > 8 {
        return whole();
    }
    out
}

/// Production `Track::frame_bracket` index for a wrapped `s` on a frame table `frame_s`.
pub(super) fn frame_idx_in(frame_s: &[f64], s: f64) -> usize {
    let n = frame_s.len();
    let raw_idx = (s / 0.5).floor();
    let mut idx = if raw_idx.is_finite() && raw_idx > 0.0 {
        raw_idx as usize
    } else {
        0
    };
    if idx > n - 2 {
        idx = n - 2;
    }
    while idx + 1 < n - 1 && frame_s[idx + 1] < s {
        idx += 1;
    }
    while idx > 0 && frame_s[idx] > s {
        idx -= 1;
    }
    idx
}

/// Production `Stations::wrap_index`.
fn wrap_index(i: i64, n: usize) -> usize {
    let n = n as i64;
    (((i % n) + n) % n) as usize
}

/// Cells `(i0, f)` crossed by the wrapped interval `w` on a station grid
/// (`x = s / step`, `i0 = floor(x)`, `f = x - i0`).
fn cells(w: Iv, step: f64) -> Vec<(i64, Iv)> {
    let x = div(w, pt(step));
    if !bounded(x) || x.hi - x.lo > 1.0e6 {
        return Vec::new();
    }
    let (i_lo, i_hi) = (x.lo.floor() as i64, x.hi.floor() as i64);
    let mut out = Vec::with_capacity((i_hi - i_lo + 1).max(1) as usize);
    for i in i_lo..=i_hi {
        let xi = Iv {
            lo: x.lo.max(i as f64),
            hi: x.hi.min(i as f64 + 1.0),
        };
        if xi.lo <= xi.hi {
            out.push((i, sub(xi, pt(i as f64))));
        }
    }
    out
}

/// Production `catmull_rom` with the point coefficients computed exactly as there.
fn catmull_rom_iv(p0: f64, p1: f64, p2: f64, p3: f64, x: Iv) -> Iv {
    let x2 = mul(x, x);
    let x3 = mul(x2, x);
    let c0 = 2.0 * p1;
    let c1 = -p0 + p2;
    let c2 = 2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3;
    let c3 = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
    let acc = add(pt(c0), mul(pt(c1), x));
    let acc = add(acc, mul(pt(c2), x2));
    let acc = add(acc, mul(pt(c3), x3));
    mul(pt(0.5), acc)
}

/// Read-only copies of the production tables plus the registered knot set.
pub(crate) struct Geo {
    pub length: f64,
    t_step: f64,
    t_count: usize,
    lateral: Vec<f64>,
    curvature: Vec<f64>,
    c_step: f64,
    c_count: usize,
    limits: Vec<(f64, f64)>,
    frame_s: Vec<f64>,
    frame_bank: Vec<f64>,
    /// Sorted wrapped registered knots in `[0, length]`.
    pub knots: Vec<f64>,
}

impl Geo {
    pub(crate) fn new(track: &Track, trajectory: &Trajectory, corridor: &Corridor) -> Self {
        let (tl, t_step, t_count, lateral, curvature) = trajectory.tables_for_observation();
        let (cl, c_step, c_count, limits) = corridor.limit_table_for_observation();
        let length = track.length();
        assert_eq!(tl.to_bits(), length.to_bits());
        assert_eq!(cl.to_bits(), length.to_bits());
        let (fs, fb) = track.frame_banking_table_for_observation();
        // Frame (0.5 m) and section knots, seam; trajectory stations and the same
        // stations shifted by +-1 m (heading difference); corridor stations.
        let mut knots = track.geometry_knots_for_observation();
        for i in 0..t_count {
            let s = i as f64 * t_step;
            knots.extend([s, track.wrap_s(s - 1.0), track.wrap_s(s + 1.0)]);
        }
        for i in 0..c_count {
            knots.push(i as f64 * c_step);
        }
        knots.push(0.0);
        knots.push(length);
        knots.retain(|k| k.is_finite() && *k >= 0.0 && *k <= length);
        knots.sort_by(f64::total_cmp);
        knots.dedup();
        Self {
            length,
            t_step,
            t_count,
            lateral: lateral.to_vec(),
            curvature: curvature.to_vec(),
            c_step,
            c_count,
            limits: limits.to_vec(),
            frame_s: fs.to_vec(),
            frame_bank: fb.to_vec(),
            knots,
        }
    }

    /// Splits the unwrapped interval `[a, b]` at every registered knot (a knot
    /// point belongs to both neighbouring closed pieces). `b < a` is empty.
    pub(crate) fn partition(&self, a: f64, b: f64) -> Vec<Iv> {
        if !(a.is_finite() && b.is_finite()) || b < a {
            return Vec::new();
        }
        let first = (a / self.length).floor() as i64 - 1;
        let last = (b / self.length).floor() as i64 + 1;
        let mut pts = vec![a, b];
        for lap in first..=last {
            let base = lap as f64 * self.length;
            for &k in &self.knots {
                let p = base + k;
                if p > a && p < b {
                    pts.push(p);
                }
            }
        }
        pts.sort_by(f64::total_cmp);
        pts.dedup();
        if pts.len() == 1 {
            return vec![Iv { lo: a, hi: b }];
        }
        pts.windows(2).map(|p| Iv { lo: p[0], hi: p[1] }).collect()
    }

    /// `Trajectory::t_at`.
    pub(crate) fn t_at(&self, x: Iv) -> Iv {
        let mut acc: Option<Iv> = None;
        for pair in wrap_pairs(self.length, x) {
            let cs = cells(pair.w, self.t_step);
            if cs.is_empty() {
                return ENTIRE;
            }
            for (i0, f) in cs {
                let p = |d: i64| self.lateral[wrap_index(i0 + d, self.t_count)];
                let v = catmull_rom_iv(p(-1), p(0), p(1), p(2), f);
                acc = Some(acc.map_or(v, |a| hull(a, v)));
            }
        }
        acc.unwrap_or(ENTIRE)
    }

    /// `Trajectory::curvature_at` (`Stations::lerp_periodic`).
    pub(crate) fn curvature_at(&self, x: Iv) -> Iv {
        let mut acc: Option<Iv> = None;
        for pair in wrap_pairs(self.length, x) {
            let cs = cells(pair.w, self.t_step);
            if cs.is_empty() {
                return ENTIRE;
            }
            for (i0, f) in cs {
                let a = self.curvature[wrap_index(i0, self.t_count)];
                let b = self.curvature[wrap_index(i0 + 1, self.t_count)];
                let v = lerp_pt(a, b, f);
                acc = Some(acc.map_or(v, |a| hull(a, v)));
            }
        }
        acc.unwrap_or(ENTIRE)
    }

    /// `Corridor::limit_bounds` -> `(t_right, t_left)`.
    pub(crate) fn limit_bounds(&self, x: Iv) -> (Iv, Iv) {
        let mut acc: Option<(Iv, Iv)> = None;
        for pair in wrap_pairs(self.length, x) {
            let cs = cells(pair.w, self.c_step);
            if cs.is_empty() {
                return (ENTIRE, ENTIRE);
            }
            for (i0, f) in cs {
                let (ar, al) = self.limits[wrap_index(i0, self.c_count)];
                let (br, bl) = self.limits[wrap_index(i0 + 1, self.c_count)];
                let v = (lerp_pt(ar, br, f), lerp_pt(al, bl, f));
                acc = Some(acc.map_or(v, |a| (hull(a.0, v.0), hull(a.1, v.1))));
            }
        }
        acc.unwrap_or((ENTIRE, ENTIRE))
    }

    /// Hulls of the right bound and of the left bound over every station in the
    /// (wrapped) interval; the table interpolant is linear between nodes, so it
    /// lies within the node values of every cell crossed (one extra ulp for the
    /// interpolation rounding). Used only by the reported yaw-box screen.
    pub(crate) fn limit_extent(&self, x: Iv) -> (Iv, Iv) {
        let mut right: Option<Iv> = None;
        let mut left: Option<Iv> = None;
        for pair in wrap_pairs(self.length, x) {
            let q = div(pair.w, pt(self.c_step));
            if !bounded(q) || q.hi - q.lo > 1.0e6 {
                return (ENTIRE, ENTIRE);
            }
            let (i_lo, i_hi) = (q.lo.floor() as i64, q.hi.floor() as i64 + 1);
            for i in i_lo..=i_hi {
                let (r, l) = self.limits[wrap_index(i, self.c_count)];
                right = Some(right.map_or(pt(r), |a| hull(a, pt(r))));
                left = Some(left.map_or(pt(l), |a| hull(a, pt(l))));
            }
        }
        match (right, left) {
            (Some(r), Some(l)) => (widen(r, 1), widen(l, 1)),
            _ => (ENTIRE, ENTIRE),
        }
    }

    /// Production `Track::frame_bracket` index for a wrapped `s`.
    fn frame_idx(&self, s: f64) -> usize {
        frame_idx_in(&self.frame_s, s)
    }

    /// `Track::frame_at(s).banking` (linear frame-table interpolation).
    pub(crate) fn bank_at(&self, x: Iv) -> Iv {
        let mut acc: Option<Iv> = None;
        for pair in wrap_pairs(self.length, x) {
            let (i_lo, i_hi) = (self.frame_idx(pair.w.lo), self.frame_idx(pair.w.hi));
            for idx in i_lo..=i_hi.max(i_lo) {
                let (a, b) = (self.frame_s[idx], self.frame_s[idx + 1]);
                let wc = Iv {
                    lo: pair.w.lo.max(a),
                    hi: pair.w.hi.min(b),
                };
                if wc.lo > wc.hi {
                    continue;
                }
                let span = b - a;
                let f = if span > sim_math::EPSILON {
                    div(sub(wc, pt(a)), pt(span))
                } else {
                    pt(0.0)
                };
                let v = lerp_pt(self.frame_bank[idx], self.frame_bank[idx + 1], f);
                acc = Some(acc.map_or(v, |a| hull(a, v)));
            }
        }
        acc.unwrap_or(ENTIRE)
    }

    /// `Trajectory::heading_offset_at`: returns `(difference quotient, atan of it)`.
    pub(crate) fn heading(&self, w: Iv) -> (Iv, Iv) {
        let tp = self.t_at(add(w, pt(1.0)));
        let tm = self.t_at(sub(w, pt(1.0)));
        let d = div(sub(tp, tm), pt(2.0 * 1.0));
        (d, atan_tb1(d))
    }
}
