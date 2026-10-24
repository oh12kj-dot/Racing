//! Composed scalar gates (denominator, heading, both envelopes, center headroom
//! and the reported yaw-box screen) evaluated by interval extension of the
//! production composition, with the preregistered depth-first bisection.

use super::envelope::max_lat_accel_iv;
use super::geometry::{wrap_pairs, Geo};
use super::interval::{abs, add, atan_tb1, bounded, div, hull, mul, pt, sqrt, sub, tan_tb1};
use super::offset::{path_offsets, r5b_offsets, Offs};
use crate::blue_flag_r5b::{Iv, R5b};
use crate::planner::OffsetPath;
use sim_line::PerformanceEnvelope;

/// Bisection levels per initial piece (preregistered, unchanged).
pub(crate) const MAX_DEPTH: u32 = 12;
/// Leaf visits per candidate per gate (preregistered, unchanged).
pub(crate) const LEAF_BUDGET: u32 = 4096;
/// `|heading_add|` limit [rad] (`HEADING_ADD_MAX_RAD`).
pub(crate) const HEADING_ADD_LIMIT: f64 = 0.15;
/// Denominator limit `n >= 0.5` (no floor).
pub(crate) const DENOMINATOR_LIMIT: f64 = 0.5;
/// Envelope utilisation `0.95`.
pub(crate) const ENVELOPE_UTIL: f64 = 0.95;
/// Fixed terminal probe length [m].
pub(crate) const PROBE_M: f64 = 5.0;

pub(crate) const GATES: usize = 6;
/// The reported yaw-box screen is not part of the scalar certificate.
pub(crate) const SCREEN_GATE: usize = 5;
pub(crate) const GATE_NAMES: [&str; GATES] = [
    "denominator",
    "heading",
    "envelope_actual",
    "envelope_planner",
    "center",
    "yaw_box_screen",
];
pub(crate) const SEGMENTS: usize = 3;
pub(crate) const SEGMENT_NAMES: [&str; SEGMENTS] = ["prefix", "settling", "probe"];

pub(crate) const REASON_BUDGET: u8 = 1;
pub(crate) const REASON_DEPTH: u8 = 2;
pub(crate) const REASON_BLOCKED: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Certified,
    ProvenFail,
    Uncertified,
}

impl Status {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Status::Certified => "SCALAR_CERTIFIED",
            Status::ProvenFail => "SCALAR_PROVEN_FAIL",
            Status::Uncertified => "SCALAR_UNCERTIFIED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Pass,
    Fail,
    Undecided,
    /// Cannot be evaluated because the denominator is proven below 0.5.
    Blocked,
}

/// Everything that is fixed for one `(configuration)`.
pub(crate) struct Ctx<'a> {
    pub geo: &'a Geo,
    pub env: &'a PerformanceEnvelope,
    pub v: f64,
    pub width: f64,
    pub length: f64,
    /// `max_lat_accel(v, 0, 1, 1)`, a point value.
    pub a_planner: f64,
    pub max_depth: u32,
    pub budget: u32,
}

impl<'a> Ctx<'a> {
    pub(crate) fn new(
        geo: &'a Geo,
        env: &'a PerformanceEnvelope,
        v: f64,
        width: f64,
        length: f64,
    ) -> Self {
        Self {
            geo,
            env,
            v,
            width,
            length,
            a_planner: env.max_lat_accel(v, 0.0, 1.0, 1.0),
            max_depth: MAX_DEPTH,
            budget: LEAF_BUDGET,
        }
    }
}

/// Offset source of one segment.
pub(crate) enum Source<'a> {
    /// Production `OffsetPath` (prefix), queried at the wrapped station.
    Path(&'a OffsetPath),
    /// R5B evaluator (settling), queried at the unwrapped station.
    Settling(&'a R5b),
    /// Constant terminal offset `Y` (probe).
    Probe(f64),
}

pub(crate) struct NodeEval {
    pub verdict: [Verdict; GATES],
    pub slack: [f64; GATES],
    pub inconsistent: Option<String>,
}

fn judge(pass: bool, fail: bool) -> Verdict {
    if pass {
        Verdict::Pass
    } else if fail {
        Verdict::Fail
    } else {
        Verdict::Undecided
    }
}

fn slack_of(x: f64) -> f64 {
    if x.is_nan() {
        f64::NEG_INFINITY
    } else {
        x
    }
}

/// Intermediate enclosures of one pair (consistency tests and evidence only).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Detail {
    pub q: Iv,
    pub qs: Iv,
    pub qss: Iv,
    pub t: Iv,
    pub k_ref: Iv,
    pub h: Iv,
    pub n: Iv,
    pub heading_add: Iv,
    pub bank: Option<Iv>,
    pub k: Option<Iv>,
    pub lhs: Option<Iv>,
    pub rhs_actual: Option<Iv>,
    pub signs: usize,
    pub lr: Iv,
    pub ll: Iv,
}

const NONE: Iv = Iv {
    lo: f64::NEG_INFINITY,
    hi: f64::INFINITY,
};

/// Gate enclosures for one `(unwrapped x, wrapped w)` pair.
pub(super) fn eval_pair(ctx: &Ctx, src: &Source, x: Iv, w: Iv) -> (NodeEval, Detail) {
    let mut det = Detail {
        q: NONE,
        qs: NONE,
        qss: NONE,
        t: NONE,
        k_ref: NONE,
        h: NONE,
        n: NONE,
        heading_add: NONE,
        bank: None,
        k: None,
        lhs: None,
        rhs_actual: None,
        signs: 0,
        lr: NONE,
        ll: NONE,
    };
    let mut out = NodeEval {
        verdict: [Verdict::Undecided; GATES],
        slack: [f64::NEG_INFINITY; GATES],
        inconsistent: None,
    };
    let geo = ctx.geo;
    let o: Offs = match src {
        Source::Path(p) => path_offsets(p, geo.length, w),
        Source::Settling(r) => match r5b_offsets(r, x) {
            Ok(o) => o,
            Err(e) => {
                out.inconsistent = Some(e);
                return (out, det);
            }
        },
        Source::Probe(y) => Offs::constant(*y),
    };
    let t = geo.t_at(w);
    let k_ref = geo.curvature_at(w);
    let (_, h) = geo.heading(w);
    let (right, left) = geo.limit_bounds(w);
    let t_center = add(t, o.q);

    // Gate 0: n = 1 - K q without any floor.
    let n = sub(pt(1.0), mul(k_ref, o.q));
    (det.q, det.qs, det.qss) = (o.q, o.qs, o.qss);
    (det.t, det.k_ref, det.h, det.n) = (t, k_ref, h, n);
    if bounded(n) {
        out.verdict[0] = judge(n.lo >= DENOMINATOR_LIMIT, n.hi < DENOMINATOR_LIMIT);
        out.slack[0] = slack_of(n.lo - DENOMINATOR_LIMIT);
    }

    // Gate 1: |atan(tan(h) + q_s) - h| <= 0.15.
    let tan_h = tan_tb1(h);
    let h_total = atan_tb1(add(tan_h, o.qs));
    let heading_add = abs(sub(h_total, h));
    det.heading_add = heading_add;
    if bounded(heading_add) {
        out.verdict[1] = judge(
            heading_add.hi <= HEADING_ADD_LIMIT,
            heading_add.lo > HEADING_ADD_LIMIT,
        );
        out.slack[1] = slack_of(HEADING_ADD_LIMIT - heading_add.hi);
    }

    // Gates 2, 3: |k| v^2 <= 0.95 a with k = K / n + q_ss (only after n >= 0.5).
    if bounded(n) && n.lo >= DENOMINATOR_LIMIT {
        let k = add(div(k_ref, n), o.qss);
        let lhs = mul(pt(ctx.v * ctx.v), abs(k));
        (det.k, det.lhs) = (Some(k), Some(lhs));
        if bounded(lhs) {
            let bank = geo.bank_at(w);
            det.bank = Some(bank);
            let signs: &[f64] = if k.lo > 0.0 {
                &[1.0]
            } else if k.hi < 0.0 {
                &[-1.0]
            } else {
                &[-1.0, 0.0, 1.0]
            };
            let mut a_actual: Option<Iv> = None;
            for &s in signs {
                let a = max_lat_accel_iv(ctx.env, ctx.v, bank, 1.0, s);
                a_actual = Some(a_actual.map_or(a, |p| hull(p, a)));
            }
            let rhs = mul(pt(ENVELOPE_UTIL), a_actual.unwrap());
            det.rhs_actual = Some(rhs);
            det.signs = signs.len();
            if bounded(rhs) {
                out.verdict[2] = judge(lhs.hi <= rhs.lo, lhs.lo > rhs.hi);
                out.slack[2] = slack_of(rhs.lo - lhs.hi);
            }
            let rhs_p = ENVELOPE_UTIL * ctx.a_planner;
            out.verdict[3] = judge(lhs.hi <= rhs_p, lhs.lo > rhs_p);
            out.slack[3] = slack_of(rhs_p - lhs.hi);
        }
    } else if bounded(n) && n.hi < DENOMINATOR_LIMIT {
        out.verdict[2] = Verdict::Blocked;
        out.verdict[3] = Verdict::Blocked;
    }

    // Gate 4: center headroom with half width + 1 m.
    let clearance = ctx.width / 2.0 + 1.0;
    let lr = sub(t_center, right);
    let ll = sub(left, t_center);
    (det.lr, det.ll) = (lr, ll);
    if bounded(lr) && bounded(ll) {
        out.verdict[4] = judge(
            lr.lo >= clearance && ll.lo >= clearance,
            lr.hi < clearance || ll.hi < clearance,
        );
        out.slack[4] = slack_of(lr.lo.min(ll.lo) - clearance);
    }

    // Gate 5 (reported screen): yaw-projected rectangle against the track limits
    // over the whole station extent.
    let tangent = add(tan_h, o.qs);
    let cos = div(pt(1.0), sqrt(add(pt(1.0), mul(tangent, tangent))));
    let sin = mul(tangent, cos);
    let rt = add(
        mul(pt(ctx.length / 2.0), abs(sin)),
        mul(pt(ctx.width / 2.0), abs(cos)),
    );
    let rs = add(
        mul(pt(ctx.length / 2.0), abs(cos)),
        mul(pt(ctx.width / 2.0), abs(sin)),
    );
    if bounded(rs) && bounded(rt) {
        let region = Iv {
            lo: sub(w, pt(rs.hi)).lo,
            hi: add(w, pt(rs.hi)).hi,
        };
        let (r_hull, l_hull) = geo.limit_extent(region);
        let m1 = sub(sub(sub(t_center, rt), r_hull), pt(1.0));
        let m2 = sub(sub(sub(l_hull, t_center), rt), pt(1.0));
        if bounded(m1) && bounded(m2) {
            out.verdict[5] = judge(m1.lo >= 0.0 && m2.lo >= 0.0, m1.hi < 0.0 || m2.hi < 0.0);
            out.slack[5] = slack_of(m1.lo.min(m2.lo));
        }
    }
    (out, det)
}

/// Footprint pose quantities of one `(unwrapped x, wrapped w)` pair: the enclosures
/// of `T + q` and `h_total = atan(tan(h) + q_s)`, replaying the offset sources,
/// `t_at`, `heading` and the TB1 functions exactly as [`eval_pair`] does.
pub(super) fn pose_pair(ctx: &Ctx, src: &Source, x: Iv, w: Iv) -> Result<(Iv, Iv), String> {
    let geo = ctx.geo;
    let o: Offs = match src {
        Source::Path(p) => path_offsets(p, geo.length, w),
        Source::Settling(r) => r5b_offsets(r, x)?,
        Source::Probe(y) => Offs::constant(*y),
    };
    let t = geo.t_at(w);
    let (_, h) = geo.heading(w);
    let t_center = add(t, o.q);
    let h_total = atan_tb1(add(tan_tb1(h), o.qs));
    Ok((t_center, h_total))
}

/// Gate enclosures for an unwrapped interval: all wrap pairs must pass to pass,
/// all must fail to fail (a sliver pair created only by outward rounding of a
/// lap boundary can then never produce a false failure).
pub(crate) fn eval_node(ctx: &Ctx, src: &Source, x: Iv) -> NodeEval {
    let pairs = wrap_pairs(ctx.geo.length, x);
    let evals: Vec<NodeEval> = pairs
        .iter()
        .map(|p| eval_pair(ctx, src, p.x, p.w).0)
        .collect();
    let mut out = NodeEval {
        verdict: [Verdict::Undecided; GATES],
        slack: [f64::INFINITY; GATES],
        inconsistent: None,
    };
    for e in &evals {
        if out.inconsistent.is_none() {
            out.inconsistent.clone_from(&e.inconsistent);
        }
    }
    for g in 0..GATES {
        let vs: Vec<Verdict> = evals.iter().map(|e| e.verdict[g]).collect();
        out.verdict[g] = if vs.is_empty() {
            Verdict::Undecided
        } else if vs.iter().all(|v| *v == Verdict::Pass) {
            Verdict::Pass
        } else if vs.iter().all(|v| *v == Verdict::Fail) {
            Verdict::Fail
        } else if vs.iter().all(|v| *v == Verdict::Blocked) {
            Verdict::Blocked
        } else {
            Verdict::Undecided
        };
        out.slack[g] = evals
            .iter()
            .map(|e| e.slack[g])
            .fold(f64::INFINITY, f64::min);
    }
    out
}

/// Per `(gate, segment)` accumulator.
#[derive(Clone, Debug)]
pub(crate) struct SegAcc {
    pub fail: Option<(Iv, f64)>,
    pub reasons: u8,
    pub pass_leaves: u32,
    pub uncert_leaves: u32,
    pub worst_slack: f64,
    pub worst_at: Iv,
    pub visits: u32,
}

impl SegAcc {
    fn new() -> Self {
        Self {
            fail: None,
            reasons: 0,
            pass_leaves: 0,
            uncert_leaves: 0,
            worst_slack: f64::INFINITY,
            worst_at: Iv { lo: 0.0, hi: 0.0 },
            visits: 0,
        }
    }

    pub(crate) fn status(&self) -> Status {
        if self.fail.is_some() {
            Status::ProvenFail
        } else if self.uncert_leaves > 0 || self.reasons != 0 {
            Status::Uncertified
        } else {
            Status::Certified
        }
    }
}

/// Per gate: the shared leaf-visit budget and the three segment accumulators.
#[derive(Clone, Debug)]
pub(crate) struct GateAcc {
    pub visits: u32,
    pub exhausted: bool,
    pub seg: [SegAcc; SEGMENTS],
}

impl GateAcc {
    fn new() -> Self {
        Self {
            visits: 0,
            exhausted: false,
            seg: [SegAcc::new(), SegAcc::new(), SegAcc::new()],
        }
    }

    pub(crate) fn status(&self) -> Status {
        let st: Vec<Status> = self.seg.iter().map(SegAcc::status).collect();
        if st.contains(&Status::ProvenFail) {
            Status::ProvenFail
        } else if st.contains(&Status::Uncertified) {
            Status::Uncertified
        } else {
            Status::Certified
        }
    }

    /// Worst (smallest) guaranteed slack over every visited leaf with its interval.
    pub(crate) fn worst(&self) -> (f64, Iv) {
        let mut best = (f64::INFINITY, Iv { lo: 0.0, hi: 0.0 });
        for s in &self.seg {
            if s.worst_slack < best.0 {
                best = (s.worst_slack, s.worst_at);
            }
        }
        best
    }
}

pub(crate) type Accs = [GateAcc; GATES];

pub(crate) fn new_accs() -> Accs {
    std::array::from_fn(|_| GateAcc::new())
}

/// Candidate status over the five certifying gates (the yaw-box screen excluded).
pub(crate) fn overall_status(accs: &Accs) -> Status {
    let st: Vec<Status> = accs[..SCREEN_GATE].iter().map(GateAcc::status).collect();
    if st.contains(&Status::ProvenFail) {
        Status::ProvenFail
    } else if st.iter().all(|s| *s == Status::Certified) {
        Status::Certified
    } else {
        Status::Uncertified
    }
}

/// Depth-first, left-before-right midpoint bisection of every initial knot piece of
/// the unwrapped interval `[a, b]` for segment `seg`. Each gate keeps its own active
/// set, so its visited nodes are exactly those of a separate traversal of that gate.
pub(crate) fn run_segment(
    ctx: &Ctx,
    src: &Source,
    seg: usize,
    a: f64,
    b: f64,
    accs: &mut Accs,
) -> Result<(), String> {
    for g in accs.iter_mut() {
        if g.exhausted {
            g.seg[seg].reasons |= REASON_BUDGET;
        }
    }
    for piece in ctx.geo.partition(a, b) {
        let first: [bool; GATES] =
            std::array::from_fn(|g| !accs[g].exhausted && accs[g].seg[seg].fail.is_none());
        let mut stack: Vec<(Iv, u32, [bool; GATES])> = vec![(piece, 0, first)];
        while let Some((iv, depth, mut mask)) = stack.pop() {
            for g in 0..GATES {
                if !mask[g] {
                    continue;
                }
                if accs[g].seg[seg].fail.is_some() {
                    mask[g] = false;
                } else if accs[g].visits >= ctx.budget {
                    accs[g].exhausted = true;
                    accs[g].seg[seg].reasons |= REASON_BUDGET;
                    mask[g] = false;
                }
            }
            if !mask.iter().any(|m| *m) {
                continue;
            }
            let ev = eval_node(ctx, src, iv);
            if let Some(e) = ev.inconsistent {
                return Err(e);
            }
            let mut child = [false; GATES];
            for g in 0..GATES {
                if !mask[g] {
                    continue;
                }
                accs[g].visits += 1;
                let sa = &mut accs[g].seg[seg];
                sa.visits += 1;
                if ev.slack[g] < sa.worst_slack {
                    sa.worst_slack = ev.slack[g];
                    sa.worst_at = iv;
                }
                match ev.verdict[g] {
                    Verdict::Pass => sa.pass_leaves += 1,
                    Verdict::Fail => {
                        if sa.fail.is_none() {
                            sa.fail = Some((iv, ev.slack[g]));
                        }
                    }
                    Verdict::Blocked => {
                        sa.uncert_leaves += 1;
                        sa.reasons |= REASON_BLOCKED;
                    }
                    Verdict::Undecided => {
                        let mid = 0.5 * (iv.lo + iv.hi);
                        if depth >= ctx.max_depth || !(mid > iv.lo && mid < iv.hi) {
                            sa.uncert_leaves += 1;
                            sa.reasons |= REASON_DEPTH;
                        } else {
                            child[g] = true;
                        }
                    }
                }
            }
            if child.iter().any(|c| *c) {
                let mid = 0.5 * (iv.lo + iv.hi);
                // Right child first so the left child is processed first.
                stack.push((Iv { lo: mid, hi: iv.hi }, depth + 1, child));
                stack.push((Iv { lo: iv.lo, hi: mid }, depth + 1, child));
            }
        }
    }
    Ok(())
}

/// Prefix `[start, S]`: the production `OffsetPath` extension; independent of the
/// settling candidate, so it is computed once per `(configuration, start, phase)`.
pub(crate) fn run_prefix(
    ctx: &Ctx,
    path: &OffsetPath,
    start: f64,
    handover: f64,
) -> Result<Accs, String> {
    let mut accs = new_accs();
    run_segment(ctx, &Source::Path(path), 0, start, handover, &mut accs)?;
    Ok(accs)
}

/// Settling `[S, S+H]` and probe `[S+H, S+H+5]` on top of a copy of the prefix state
/// (the leaf-visit budget per gate is shared across the three segments in this order).
pub(crate) fn run_candidate(ctx: &Ctx, prefix: &Accs, r5b: &R5b) -> Result<Accs, String> {
    let mut accs = prefix.clone();
    let end_s = r5b.s0 + r5b.h;
    run_segment(ctx, &Source::Settling(r5b), 1, r5b.s0, end_s, &mut accs)?;
    run_segment(
        ctx,
        &Source::Probe(r5b.p[5]),
        2,
        end_s,
        end_s + PROBE_M,
        &mut accs,
    )?;
    Ok(accs)
}
