//! Owner-aware lateral path (TASK-4-8 B2-1, `docs/phase-4-blue-flag-b2-hybrid.md`).
//!
//! A lateral path is either the production [`OffsetPath`] (quintic ease, bitwise as
//! before) or an R5B forward settling ([`SettlingPath`]), and carries an owner tag.
//! This module also holds the sampled geometry gate G (reusable by the outward,
//! hold and return checks of B2-2/B2-3) and the interruption search that replaces
//! the active path with a settling.
//!
//! Nothing here draws random numbers, and nothing here runs unless a caller asks:
//! with no interruption the Planner only dispatches to [`OffsetPath`] unchanged.

use sim_math::DetMath;
use crate::lateral_control::LateralGains;
use crate::planner::OffsetPath;
use crate::r5b::{R5b, R5bOutcome};
use sim_line::{Corridor, PerformanceEnvelope, Trajectory};
use sim_track::Track;
use std::borrow::Cow;

/// Who owns the active lateral path. Priority is Avoidance > BlueFlag > Engagement >
/// Scenario; the arbitration itself lives in `Driver::update`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PathOwner {
    /// Scenario / grid-spawn target offset (production behaviour before B2).
    #[default]
    Scenario,
    /// Avoidance lateral target (or an avoidance-owned settling).
    Avoidance,
    /// Blue-flag yielding maneuver.
    BlueFlag,
    /// Engagement attack path (Phase 5 P5-B: Attack, Alongside, and the checked return).
    Engagement,
    /// A Scenario target changed by the side clearance clamp (Phase 5 Amendment 5 §3). Its
    /// transition is re-targeted when the clamp moves or releases.
    SideClearance,
    /// D1 (`docs/attack-defence-contract.md`): the defender's cover to the inside before a heavy braking
    /// zone. Below Avoidance, BlueFlag and Engagement, above Scenario.
    Defence,
}

/// R5B forward settling: a certified quintic Bernstein continuation from the
/// current `(y, d, e)` to a constant offset `Y` with `(Y, 0, 0)` exactly at the end.
///
/// Distances are measured from `start_s` with [`Track::signed_delta_s`], like
/// [`OffsetPath`]; the stored R5B has `s0 = 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettlingPath {
    start_s: f64,
    r5b: R5b,
}

impl SettlingPath {
    /// `r5b` must be a `Pass` built with `s0 == 0`.
    pub(crate) fn new(start_s: f64, r5b: R5b) -> Option<SettlingPath> {
        (r5b.outcome == R5bOutcome::Pass && r5b.s0 == 0.0 && start_s.is_finite())
            .then_some(SettlingPath { start_s, r5b })
    }

    pub(crate) fn new_handoff(start_s: f64, r5b: R5b) -> Option<Self> {
        (r5b.outcome == R5bOutcome::HandoffPass && r5b.s0 == 0.0 && start_s.is_finite())
            .then_some(Self { start_s, r5b })
    }

    /// Handover station (wrapped arc length) [m].
    pub fn start_s(&self) -> f64 {
        self.start_s
    }

    /// Offset at the handover [m] (`P0`, bitwise the value of the replaced path).
    pub fn start_offset(&self) -> f64 {
        self.r5b.p[0]
    }

    /// Terminal constant offset `Y` [m].
    pub fn target(&self) -> f64 {
        self.r5b.p[5]
    }

    /// Settling length `H` [m].
    pub fn span(&self) -> f64 {
        self.r5b.h
    }

    #[cfg(test)]
    pub(crate) fn r5b(&self) -> &R5b {
        &self.r5b
    }

    fn eval(&self, track: &Track, s: f64) -> (f64, f64, f64) {
        self.r5b.eval(track.signed_delta_s(self.start_s, s))
    }

    /// `Δt(s)`. Before the handover it is the initial offset; from `H` on it is exactly `Y`.
    pub fn dt(&self, track: &Track, s: f64) -> f64 {
        self.eval(track, s).0
    }

    /// `Δt'(s)`. Exactly `0.0` from `H` on.
    pub fn dt1(&self, track: &Track, s: f64) -> f64 {
        self.eval(track, s).1
    }

    /// `Δt''(s)`. Exactly `0.0` from `H` on.
    pub fn dt2(&self, track: &Track, s: f64) -> f64 {
        self.eval(track, s).2
    }

    /// The settling has reached its constant terminal offset.
    pub fn is_complete(&self, track: &Track, s: f64) -> bool {
        track.signed_delta_s(self.start_s, s) >= self.r5b.h
    }

    /// The completed path as a constant-offset [`OffsetPath`] (`a = 0`, so its
    /// `dt` is exactly `Y`). It is complete at every station where this settling
    /// is, which lets the Planner hold it with the existing completed-path rules.
    pub(crate) fn hold_path(&self) -> OffsetPath {
        OffsetPath {
            start_s: self.start_s,
            start_offset: self.target(),
            target: self.target(),
            l_trans: self.span(),
        }
    }

    /// Fractions `u` in `(0, 1)` where `q_u` or `q_uu` has a stationary point
    /// (roots of `q_uu` and `q_uuu`), found by sign-change bisection.
    fn critical_fractions(&self) -> Vec<f64> {
        let p = &self.r5b.p;
        let d: Vec<f64> = (0..5).map(|i| 5.0 * (p[i + 1] - p[i])).collect();
        let e: Vec<f64> = (0..4).map(|i| 4.0 * (d[i + 1] - d[i])).collect();
        let f: Vec<f64> = (0..3).map(|i| 3.0 * (e[i + 1] - e[i])).collect();
        let mut out = roots_in_unit(&e);
        out.extend(roots_in_unit(&f));
        out
    }
}

fn bernstein(c: &[f64], u: f64) -> f64 {
    let mut v = c.to_vec();
    for n in (1..v.len()).rev() {
        for i in 0..n {
            v[i] += u * (v[i + 1] - v[i]);
        }
    }
    v[0]
}

/// Roots in `(0, 1)` by sign changes on a fixed grid, then 64 bisections.
/// Double roots are inflections of the derivative, not extrema, and are not needed.
fn roots_in_unit(c: &[f64]) -> Vec<f64> {
    const CELLS: usize = 128;
    let mut out = Vec::new();
    let mut prev_u = 0.0;
    let mut prev = bernstein(c, 0.0);
    for i in 1..=CELLS {
        let u = i as f64 / CELLS as f64;
        let cur = bernstein(c, u);
        if prev == 0.0 && prev_u > 0.0 {
            out.push(prev_u);
        } else if prev * cur < 0.0 {
            let (mut lo, mut hi) = (prev_u, u);
            for _ in 0..64 {
                let mid = 0.5 * (lo + hi);
                if bernstein(c, mid) * prev <= 0.0 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            out.push(0.5 * (lo + hi));
        }
        prev_u = u;
        prev = cur;
    }
    out.retain(|u| *u > 0.0 && *u < 1.0);
    out
}

// ---------------------------------------------------------------------------
// APP1 S5 grid lane (standing start)
// ---------------------------------------------------------------------------

/// Sample spacing of a [`LanePath`] window [m].
pub(crate) const LANE_DS_M: f64 = 5.0;
/// Samples of a [`LanePath`] window (`(LANE_SAMPLES - 1) * LANE_DS_M` = 2000 m, S10).
pub(crate) const LANE_SAMPLES: usize = 401;
/// Length of a [`LanePath`] window [m].
pub(crate) const LANE_WINDOW_M: f64 = (LANE_SAMPLES - 1) as f64 * LANE_DS_M;

/// The merge of a [`LanePath`] onto a constant offset: from `x_m` (distance from the lane
/// start) over `l_m` with the quintic ease.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaneMerge {
    /// Merge start, distance from the lane start [m].
    pub x_m: f64,
    /// Merge length [m].
    pub l_m: f64,
    /// Constant offset from the line at the end of the merge [m].
    pub target: f64,
}

/// Origin of the two columns must agree with how the grid was built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GridLane {
    #[default]
    Reference,
    Paired,
    CentrePaired,
}

/// APP1 fix S5/S10 (Opus 2026-12-09): a standing-start grid lane. S10: the lane follows the
/// line as one of a pair, `lane(s) = c(s) + d_i`, with the pair centre `c(s) = t_ref(s)` clamped
/// `D_PAIR + w + margin` inside the track limits and `d_i = t_grid - c(s0)` (the lane itself is
/// kept `w + margin` inside the limits). Relative to the line the offset is
/// `g(x) = lane(s0 + x) - t_ref(s0 + x)`, sampled once at creation (the trajectory is not available
/// to the path queries) and read by uniform Catmull-Rom; beyond the window `g` holds its last
/// value. The merge then eases onto a constant offset from the line with the quintic ease.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LanePath {
    continuation:Option<ContinuousContinuation>,
    /// Station of the lane start (wrapped) [m].
    pub s0: f64,
    /// Absolute lateral position of the grid slot [m].
    pub t_lane: f64,
    /// Track length [m] (distance along the lane is unwrapped with it).
    length: f64,
    /// The car has run more than three quarters of a lap from `s0` (set by the planner).
    pub(crate) lapped: bool,
    paired_start: bool,
    /// A passing opportunity extended this grid guide once. Keep the
    /// normal merge gate and sweep the return until the merge starts.
    pub(crate) extended: bool,
    samples: [f64; LANE_SAMPLES],
    gs: [f64; LANE_SAMPLES],
    /// The merge, once triggered.
    pub merge: Option<LaneMerge>,
}

/// APP1 fix S10 (pre-registered): half separation of a grid pair [m] (the grid's `d_lat`) and
/// the lateral margin [m].
pub(crate) const LANE_PAIR_HALF_M: f64 = 2.117;
pub(crate) const LANE_MARGIN_M: f64 = 0.3;
const AOYAMA_PAIRED_TURN_EXIT_S: f64 = 280.0;
const AOYAMA_PAIRED_BLEND_M: f64 = 180.0;
#[derive(Clone,Copy,Debug,PartialEq)]
struct ContinuousContinuation { prior:LaneMerge, begin:LaneMerge, absolute:f64, side:f64, soft:f64 }
/// Smooth max/min against a measured side boundary; wherever the ordinary
/// line is already on the permitted side, the profile tends back to that line.
fn corridor_goal(reference:Curve,boundary:f64,side:f64,soft:f64)->Curve{
 let (y,d,e)=reference;let u=side*(boundary-y);let rad=(u*u+soft*soft).sqrt();let w=0.5*(1.+u/rad);
 (side*0.5*(u+rad),-w*d,side*0.5*soft*soft/rad.powi(3)*d*d-w*e)
}
type Curve=(f64,f64,f64);
fn blend_now(base:Curve,goal:Curve,w:Curve)->Curve{
    let (y,a,b)=base;let (g,h,k)=goal;let(f,df,ddf)=w;
    ((1.-f)*y+f*g,(1.-f)*a+f*h+df*(g-y),(1.-f)*b+f*k+2.*df*(h-a)+ddf*(g-y))
}
fn blend_zero(base:Curve,goal:f64,w:Curve)->Curve{
    // Keep the original (bitwise) arithmetic on every untouched lane.
    let(g,g1,g2)=base;let(f,f1,f2)=w;
    ((1.-f)*g+f*goal,(1.-f)*g1+f1*(goal-g),(1.-f)*g2-2.*f1*g1+f2*(goal-g))
}
impl LanePath {
    /// Observe the driver's registered path at fixed track stations. No grid
    /// reserve, ideal-lane merge or paired-start taper is introduced here.
    /// This finite sampling is an audit of the command, not a path to publish.
    pub(crate) fn watch_published(track:&Track,trajectory:&Trajectory,s0:f64,
        published:Option<&LateralPath>,corridor:&Corridor,engaged:Option<f64>)->LanePath {
        let samples=std::array::from_fn(|i|trajectory.t_at(track.wrap_s(s0+i as f64*LANE_DS_M)));
        let gs=std::array::from_fn(|i|published.map_or(0.,|p|{
            let s=track.wrap_s(s0+i as f64*LANE_DS_M);
            crate::planner::clamp_target(corridor,engaged,s,samples[i]+p.dt(track,s))-samples[i]}));
        LanePath{continuation:None,s0,t_lane:samples[0]+gs[0],length:track.length(),lapped:false,
          paired_start:false,extended:false,samples,gs,merge:None}
    }
    pub(crate) fn new(
        track: &Track,
        trajectory: &Trajectory,
        corridor: &Corridor,
        s0: f64,
        t_lane: f64,
        half_width: f64,
        grid: GridLane,
    ) -> LanePath {
        let paired_start = grid != GridLane::Reference;
        let centre = |s: f64| {
            let (r, l) = corridor.limit_bounds(s);
            let (lo, hi) = (
                r + LANE_PAIR_HALF_M + half_width + LANE_MARGIN_M,
                l - LANE_PAIR_HALF_M - half_width - LANE_MARGIN_M,
            );
            let t = trajectory.t_at(s);
            if lo <= hi { t.clamp(lo, hi) } else { 0.5 * (lo + hi) }
        };
        // A centreline grid is already in the column frame. Subtracting
        // t_ref(s0) again would introduce a row-dependent lateral error.
        let d_i = match grid {
            GridLane::CentrePaired => t_lane,
            _ => t_lane - centre(track.wrap_s(s0)),
        };
        let mut samples = [0.0; LANE_SAMPLES];
        let mut gs = [0.0; LANE_SAMPLES];
        for k in 0..LANE_SAMPLES {
            let s = track.wrap_s(s0 + k as f64 * LANE_DS_M);
            let t_ref = trajectory.t_at(s);
            let (r, l) = corridor.limit_bounds(s);
            let (lo, hi) = (r + half_width + LANE_MARGIN_M, l - half_width - LANE_MARGIN_M);
            let lane = if paired_start {
                // The first bend has a steady track radius. Stay on each
                // grid row's own parallel lane instead of chasing an apex
                // line shared with other cars and abruptly clamped at edges.
                let from_start = track.signed_delta_s(0.0, s);
                let u = ((from_start - AOYAMA_PAIRED_TURN_EXIT_S) / AOYAMA_PAIRED_BLEND_M)
                    .clamp(0.0, 1.0);
                let ease = u * u * u * (10.0 - 15.0 * u + 6.0 * u * u);
                t_lane * (1.0 - ease) + (centre(s) + d_i) * ease
            } else {
                centre(s) + d_i
            };

            let lane = if lo <= hi { lane.clamp(lo, hi) } else { 0.5 * (lo + hi) };
            samples[k] = t_ref;
            gs[k] = lane - t_ref;
        }
        LanePath { continuation:None,s0, t_lane, length: track.length(), lapped: false, paired_start, extended: false, samples, gs, merge: None }
    }

    pub(crate) fn paired_hold(&self, track: &Track, s: f64) -> bool {
        self.paired_start
            && self.merge.is_none()
            && self.x(track, s) < 600.0
            && track.signed_delta_s(0.0, track.wrap_s(s)) < AOYAMA_PAIRED_TURN_EXIT_S
    }

    /// Distance from the lane start [m]: unwrapped over a lap with `lapped`, never negative (before
    /// `lapped`, raw x > 0.9 lap reads as behind the slot; the planner sets `lapped` at 0.75 lap of
    /// travel, so a look-ahead point never wraps to 0 — audit F1).
    pub fn x(&self, track: &Track, s: f64) -> f64 {
        let x = (track.wrap_s(s) - self.s0).rem_euclid(self.length);
        if self.lapped {
            if x < 0.5 * self.length { x + self.length } else { x }
        } else if x > 0.9 * self.length {
            0.0
        } else {
            x
        }
    }

    /// Catmull-Rom value and first two derivatives of `table` at `x`; constant beyond the window.
    fn cr(table: &[f64; LANE_SAMPLES], x: f64) -> (f64, f64, f64) {
        let h = LANE_DS_M;
        let n = LANE_SAMPLES;
        if x >= LANE_WINDOW_M {
            return (table[n - 1], 0.0, 0.0);
        }
        let xc = x.max(0.0);
        let i = ((xc / h).floor() as usize).min(n - 2);
        let tau = xc / h - i as f64;
        let p1 = table[i];
        let p2 = table[i + 1];
        let p0 = if i == 0 { 2.0 * p1 - p2 } else { table[i - 1] };
        let p3 = if i + 2 < n { table[i + 2] } else { 2.0 * p2 - p1 };
        let c1 = -p0 + p2;
        let c2 = 2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3;
        let c3 = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
        let v = 0.5 * (2.0 * p1 + c1 * tau + c2 * tau * tau + c3 * tau * tau * tau);
        let d1 = 0.5 * (c1 + 2.0 * c2 * tau + 3.0 * c3 * tau * tau) / h;
        let d2 = 0.5 * (2.0 * c2 + 6.0 * c3 * tau) / (h * h);
        (v, d1, d2)
    }

    /// The lane relative to the line, `g = lane - t_ref`, and its derivatives.
    pub fn g(&self, x: f64) -> (f64, f64, f64) {
        Self::cr(&self.gs, x)
    }

    /// The planned absolute lane `t` at `x` (inside the window; telemetry and tests).
    pub fn lane_t(&self, x: f64) -> f64 {
        Self::cr(&self.gs, x).0 + Self::cr(&self.samples, x).0
    }

    /// Continue along the space already occupied, not a new side offset.
    /// The first changed sample lies strictly beyond the four Catmull-Rom
    /// controls supporting the estimated current point. The original guide
    /// resumes before turn-in; an earlier release still uses LaneMerge.
    pub(crate) fn extend_column(
        &mut self,
        first: f64,
        length: f64,
        held_t: f64,
        end: f64,
        track: &Track,
        corridor: &Corridor,
    ) {
        let start = ((first / LANE_DS_M).floor() + 2.0) * LANE_DS_M;
        let ease = |u: f64| {
            let u = u.clamp(0.0, 1.0);
            u * u * u * (10.0 - 15.0 * u + 6.0 * u * u)
        };
        for (i, g) in self.gs.iter_mut().enumerate() {
            let at = i as f64 * LANE_DS_M;
            if at > start && at < end {
                let w = ease((at - start) / length) * ease((end - at) / length);
                *g += (held_t - self.samples[i] - *g) * w;
            }
        }
        // A return can be blocked. Do not let a held guide acquire the
        // curvature spike of the kerb clamp at the first bend. Round its
        // absolute road coordinate (not its offset from the moving line),
        // including a sample halo to avoid a second kink at either splice.
        let radius = (0.2 * length / LANE_DS_M).ceil() as usize;
        let halo = radius as f64 * LANE_DS_M;
        let mut white = self.gs;
        for (i, t) in white.iter_mut().enumerate() {
            let at = i as f64 * LANE_DS_M;
            if at < end - length - halo || at > end + 3.0 * length + halo {
                continue;
            }
            let (right, left) = corridor.white_bounds(track.wrap_s(self.s0 + at));
            let margin = 2.0 * LANE_MARGIN_M;
            let y = *t + self.samples[i];
            *t = if right + margin >= left - margin {
                (right + left) * 0.5
            } else {
                y.clamp(right + margin, left - margin)
            };
        }
        for i in radius..LANE_SAMPLES - radius {
            let u = (i as f64 * LANE_DS_M - end) / length;
            if !(-1.0..3.0).contains(&u) {
                continue;
            }
            let w = ease(u + 1.0) * ease(3.0 - u);
            let mut sum = 0.0;
            let mut weights = 0.0;
            for (j, t) in white[i - radius..=i + radius].iter().enumerate() {
                let scale = (radius + 1 - j.abs_diff(radius)) as f64;
                sum += scale * t;
                weights += scale;
            }
            self.gs[i] += w * (sum / weights - self.samples[i] - self.gs[i]);
        }
        self.extended = true;
    }

    /// Stage a side corridor and a complete, smooth geometric return. The
    /// two-sample Catmull support halo leaves the common past trajectory unchanged.
    pub(crate) fn make_pass_and_return(&mut self,x:f64,out:f64,lat:f64,back:f64,span:f64){
        let a=((x/LANE_DS_M).floor()+2.)*LANE_DS_M;
        for i in 0..LANE_SAMPLES {
            let dx=i as f64*LANE_DS_M; if dx<=a {continue}
            let u=((dx-a)/out).clamp(0.,1.);let f=u*u*u*(10.+u*(6.*u-15.));
            self.gs[i]+=f*(lat-self.samples[i]-self.gs[i]);
        }
        self.merge=Some(LaneMerge{x_m:back.max(a+out),l_m:span,target:0.});
    }
    /// Continue the exact registered path through the issue epoch, then smoothly
    /// diverge to an absolute corridor and eventually return to the race line.
    /// Nested interruptions are not independently certified; retain safety control.
    pub(crate) fn restart_route(&mut self,at:f64,out:f64,absolute:f64,back:f64,ret:f64)->bool {
        let Some(prior)=self.merge else{return false};
        if self.continuation.is_some()||out<=0.||ret<=0.{return false}
        self.continuation=Some(ContinuousContinuation{prior,begin:LaneMerge{x_m:at,l_m:out,target:0.},absolute,side:0.,soft:1.});
        self.merge=Some(LaneMerge{x_m:back.max(at+out),l_m:ret,target:0.});true
    }
    pub(crate) fn corridor_and_join(&mut self,at:f64,out:f64,wall:f64,side:f64,soft:f64,back:f64,ret:f64)->bool{
        if self.merge.is_some(){
          if !self.restart_route(at,out,wall,back,ret){return false}
          let q=self.continuation.as_mut().unwrap();q.side=side;q.soft=soft;return true
        }
        let a=((at/LANE_DS_M).floor()+2.)*LANE_DS_M;
        for i in 0..LANE_SAMPLES {
          let x=i as f64*LANE_DS_M;if x<=a{continue}
          let u=((x-a)/out).clamp(0.,1.);let w=u*u*u*(10.+u*(6.*u-15.));
          let g=corridor_goal((self.samples[i],0.,0.),wall,side,soft).0;
          self.gs[i]+=w*(g-self.gs[i]);
        }
        self.merge=Some(LaneMerge{x_m:back.max(a+out),l_m:ret,target:0.});true
    }
    /// A finite probing move, issued with its own independent C2 withdrawal.
    /// Preserve both legs' identical travel through the checked decision prefix,
    /// then return to the original corridor rather than a speculative future slot.
    pub(crate) fn withdraw_to(&mut self,prior:&LanePath,split:f64,span:f64,rejoin:f64,ret:f64)->bool{
       if prior.merge.is_some()||self.continuation.is_some(){return false}
       let edge=((split/LANE_DS_M).floor()+2.)*LANE_DS_M;
       if self.merge.is_some_and(|m|m.x_m<=edge+LANE_DS_M){return false}
       for i in 0..LANE_SAMPLES {
         let x=i as f64*LANE_DS_M;if x<=edge{continue}
         let u=((x-edge)/span).clamp(0.,1.);
         self.gs[i]+=(prior.gs[i]-self.gs[i])*u*u*u*(10.+u*(6.*u-15.));
       }
       self.merge=Some(LaneMerge{x_m:rejoin.max(edge+span),l_m:ret,target:0.});
       true
    }
    pub(crate) fn is_revised(&self)->bool{self.continuation.is_some()}
    fn ease(merge:Option<LaneMerge>, x: f64) -> (f64, f64, f64) {
        let Some(m) = merge else {
            return (0.0, 0.0, 0.0);
        };
        let u = ((x - m.x_m) / m.l_m).clamp(0.0, 1.0);
        let f = 10.0 * u.powi(3) - 15.0 * u.powi(4) + 6.0 * u.powi(5);
        if u <= 0.0 || u >= 1.0 {
            return (f, 0.0, 0.0);
        }
        let f1 = 30.0 * u * u * (1.0 - u) * (1.0 - u) / m.l_m;
        let f2 = 60.0 * u * (1.0 - u) * (1.0 - 2.0 * u) / (m.l_m * m.l_m);
        (f, f1, f2)
    }

    fn eval(&self, track: &Track, s: f64) -> (f64, f64, f64) {
        let x = self.x(track, s);
        self.local_curve(x)
    }
    fn local_curve(&self,x:f64)->Curve{
        let g=self.g(x);let end=Self::ease(self.merge,x);
        if let Some(q)=self.continuation{
            let prev=blend_zero(g,q.prior.target,Self::ease(Some(q.prior),x));
            if x<=q.begin.x_m{return prev}
            let r=Self::cr(&self.samples,x);
            let aim=if q.side==0.{(q.absolute-r.0,-r.1,-r.2)}else{corridor_goal(r,q.absolute,q.side,q.soft)};
            let diverged=blend_now(prev,aim,Self::ease(Some(q.begin),x));
            blend_zero(diverged,0.,end)
        }else{blend_zero(g,self.merge.map_or(0.,|m|m.target),end)}
    }

    /// The merge has finished: the offset is the constant `target` from here on.
    pub fn is_complete(&self, track: &Track, s: f64) -> bool {
        self.merge.is_some_and(|m| self.x(track, s) >= m.x_m + m.l_m)
    }

    /// The completed lane endpoint can use the ordinary offset handover
    /// immediately, just like a completed settling path. No zero-length ease.
    pub(crate) fn completed_offset(&self) -> Option<OffsetPath> {
        let q = self.merge?.target;
        (q != 0.0).then_some(OffsetPath {
            start_s: self.s0,
            start_offset: q,
            target: q,
            l_trans: self.span(),
        })
    }

    /// Terminal offset: the merge target, or the lane's offset at its start.
    pub fn target(&self) -> f64 {
        self.merge.map_or(self.gs[0], |m| m.target)
    }

    /// Length from the lane start to the end of the merge (the window before one) [m].
    pub fn span(&self) -> f64 {
        self.merge.map_or(LANE_WINDOW_M, |m| m.x_m + m.l_m)
    }
}

/// The active lateral path of a Planner: the production [`OffsetPath`] or an R5B
/// [`SettlingPath`]. Every query dispatches to the variant's own formula, so the
/// `Offset` variant is bitwise the existing behaviour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LateralPath {
    /// Production quintic ease (TASK-4-4).
    Offset(OffsetPath),
    /// R5B forward settling (TASK-4-8 B2).
    Settling(SettlingPath),
    /// Standing-start grid lane (APP1 S5).
    Lane(LanePath),
}

impl LateralPath {
    /// `Δt(s)`.
    pub fn dt(&self, track: &Track, s: f64) -> f64 {
        match self {
            LateralPath::Offset(p) => p.dt(track, s),
            LateralPath::Settling(p) => p.dt(track, s),
            LateralPath::Lane(p) => p.eval(track, s).0,
        }
    }

    /// `Δt'(s)`.
    pub fn dt1(&self, track: &Track, s: f64) -> f64 {
        match self {
            LateralPath::Offset(p) => p.dt1(track, s),
            LateralPath::Settling(p) => p.dt1(track, s),
            LateralPath::Lane(p) => p.eval(track, s).1,
        }
    }

    /// `Δt''(s)`.
    pub fn dt2(&self, track: &Track, s: f64) -> f64 {
        match self {
            LateralPath::Offset(p) => p.dt2(track, s),
            LateralPath::Settling(p) => p.dt2(track, s),
            LateralPath::Lane(p) => p.eval(track, s).2,
        }
    }

    /// The transition has finished and the offset is constant.
    pub fn is_complete(&self, track: &Track, s: f64) -> bool {
        match self {
            LateralPath::Offset(p) => p.is_complete(track, s),
            LateralPath::Settling(p) => p.is_complete(track, s),
            LateralPath::Lane(p) => p.is_complete(track, s),
        }
    }

    /// Path curvature (parallel-offset term + `Δt''`, with the production `0.5`
    /// denominator floor; the geometry gate checks the unfloored denominator).
    pub fn kappa_path(&self, track: &Track, trajectory: &Trajectory, s: f64) -> f64 {
        match self {
            LateralPath::Offset(p) => p.kappa_path(track, trajectory, s),
            LateralPath::Settling(p) => {
                let kappa = trajectory.curvature_at(s);
                let dt = p.dt(track, s);
                kappa / (1.0 - kappa * dt).max(0.5) + p.dt2(track, s)
            }
            LateralPath::Lane(p) => {
                if p.paired_hold(track, s) {
                    // Exact constant Frenet offset curvature, not a noisy
                    // second derivative of the difference to the eager line.
                    let frame = track.frame_at(s);
                    return frame.curvature / (1.0 - frame.curvature * p.t_lane).max(0.5);
                }
                let kappa = trajectory.curvature_at(s);
                let (dt, _, dt2) = p.eval(track, s);
                kappa / (1.0 - kappa * dt).max(0.5) + dt2
            }
        }
    }

    /// Terminal constant offset of the transition [m].
    pub fn target(&self) -> f64 {
        match self {
            LateralPath::Offset(p) => p.target,
            LateralPath::Settling(p) => p.target(),
            LateralPath::Lane(p) => p.target(),
        }
    }

    /// Station where the transition starts (wrapped) [m].
    pub fn start_s(&self) -> f64 {
        match self {
            LateralPath::Offset(p) => p.start_s,
            LateralPath::Settling(p) => p.start_s(),
            LateralPath::Lane(p) => p.s0,
        }
    }

    /// Transition length [m] (`l_trans` or settling `H`).
    pub fn span(&self) -> f64 {
        match self {
            LateralPath::Offset(p) => p.l_trans,
            LateralPath::Settling(p) => p.span(),
            LateralPath::Lane(p) => p.span(),
        }
    }

    /// An [`OffsetPath`] describing this path for legacy readers of
    /// `PlanOffset::path`: exact for `Offset`, and for `Settling` the quintic
    /// ease with the same start, endpoints and length (its `dt` is only an
    /// approximation of the settling shape; use [`LateralPath`] for values).
    pub fn as_offset_path(&self) -> OffsetPath {
        match self {
            LateralPath::Offset(p) => *p,
            LateralPath::Settling(p) => OffsetPath {
                start_s: p.start_s(),
                start_offset: p.start_offset(),
                target: p.target(),
                l_trans: p.span(),
            },
            LateralPath::Lane(p) => OffsetPath {
                start_s: p.s0,
                start_offset: p.gs[0],
                target: p.target(),
                l_trans: p.span(),
            },
        }
    }

    /// Fractions `u` in `(0, 1)` of the transition where `Δt'` or `Δt''` has a
    /// stationary point (closed form for the quintic ease, roots for R5B).
    fn critical_fractions(&self) -> Vec<f64> {
        match self {
            LateralPath::Offset(_) | LateralPath::Lane(_) => {
                let r = 3.0_f64.sqrt();
                vec![0.5, (3.0 - r) / 6.0, (3.0 + r) / 6.0]
            }
            LateralPath::Settling(p) => p.critical_fractions(),
        }
    }
}

// ---------------------------------------------------------------------------
// Geometry gate G
// ---------------------------------------------------------------------------

/// `|heading_add|` limit [rad] (same as the planner's `HEADING_ADD_MAX_RAD`).
pub(crate) const HEADING_ADD_LIMIT_RAD: f64 = 0.15;
/// Unfloored `1 - K q` lower limit.
pub(crate) const DENOMINATOR_LIMIT: f64 = 0.5;
/// Lateral acceleration utilisation (`A_LAT_PATH_UTIL`).
pub(crate) const ENVELOPE_UTIL: f64 = 0.95;
/// Clearance of the yaw-projected body inside `limit_bounds` [m].
pub(crate) const BODY_CLEARANCE_M: f64 = 1.0;
/// Hold probe appended to a transition when checking it [m].
pub(crate) const PROBE_M: f64 = 5.0;
/// Sampling grid [m].
const GRID_M: f64 = 5.0;

/// Everything gate G reads. Built once per race by the caller.
pub(crate) struct GeometryCtx<'a> {
    pub track: &'a Track,
    pub corridor: &'a Corridor,
    pub trajectory: &'a Trajectory,
    pub envelope: &'a PerformanceEnvelope,
    pub vehicle_length: f64,
    pub vehicle_width: f64,
    /// Actual spacing of the corridor stations (`length / count`).
    station_step: f64,
    /// Sorted partition points in `[0, length)`: corridor/trajectory stations and
    /// their +-1 m neighbours, plus the caller's extra knots.
    knots: Cow<'a, [f64]>,
    /// Overtaking v3 G2 amendment 4 A: the heading test of [`check_geometry_realised`] is not
    /// applied to samples clamped at the engagement bound (set only by the engagement machine's
    /// commit checks with ownership on).
    pub(crate) exempt_clamped_heading: bool,
}

/// The partition points of a [`GeometryCtx`], built once and shared so that the
/// per-tick state machine does not rebuild and sort them (B2-3).
pub(crate) struct KnotTable {
    station_step: f64,
    knots: Vec<f64>,
}

impl KnotTable {
    /// `count` corridor stations (>= 4) plus the extra knots.
    pub(crate) fn with_count(track: &Track, count: usize, extra_knots: &[f64]) -> Self {
        let count = count.max(4);
        let station_step = track.length() / count as f64;
        let mut knots: Vec<f64> = Vec::with_capacity(3 * count + extra_knots.len());
        for i in 0..count {
            let s = i as f64 * station_step;
            knots.extend([s, track.wrap_s(s - 1.0), track.wrap_s(s + 1.0)]);
        }
        knots.extend(extra_knots.iter().map(|&k| track.wrap_s(k)));
        knots.sort_by(f64::total_cmp);
        knots.dedup();
        Self {
            station_step,
            knots,
        }
    }

    /// The production table: the corridor's own stations plus every frame-table and
    /// section knot of the road geometry ([`Track::geometry_knots`]).
    pub(crate) fn for_corridor(track: &Track, corridor: &Corridor) -> Self {
        Self::with_count(track, corridor.station_count(), &track.geometry_knots())
    }
}

impl<'a> GeometryCtx<'a> {
    /// `station_step_m` is the requested spacing the `Corridor` and `Trajectory` were
    /// built with (the Driver's line step). `extra_knots` are further partition
    /// points of the road geometry (e.g. frame/section knots); the sampled gate
    /// always includes the corridor stations and +-1 m around them.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        track: &'a Track,
        corridor: &'a Corridor,
        trajectory: &'a Trajectory,
        envelope: &'a PerformanceEnvelope,
        vehicle_length: f64,
        vehicle_width: f64,
        station_step_m: f64,
        extra_knots: &[f64],
    ) -> Self {
        let count = (track.length() / station_step_m).ceil().max(4.0) as usize;
        let table = KnotTable::with_count(track, count, extra_knots);
        Self {
            track,
            corridor,
            trajectory,
            envelope,
            vehicle_length,
            vehicle_width,
            station_step: table.station_step,
            knots: Cow::Owned(table.knots),
            exempt_clamped_heading: false,
        }
    }

    /// A context over a shared [`KnotTable`] (no allocation, no sort).
    pub(crate) fn from_table(
        track: &'a Track,
        corridor: &'a Corridor,
        trajectory: &'a Trajectory,
        envelope: &'a PerformanceEnvelope,
        vehicle_length: f64,
        vehicle_width: f64,
        table: &'a KnotTable,
    ) -> Self {
        Self {
            track,
            corridor,
            trajectory,
            envelope,
            vehicle_length,
            vehicle_width,
            station_step: table.station_step,
            knots: Cow::Borrowed(&table.knots),
            exempt_clamped_heading: false,
        }
    }

    /// The production construction (TASK-4-8 B2-2): the corridor stations and their
    /// +-1 m neighbours plus every frame-table and section knot of the road
    /// geometry ([`Track::geometry_knots`]).
    #[cfg(test)]
    pub(crate) fn with_track_knots(
        track: &'a Track,
        corridor: &'a Corridor,
        trajectory: &'a Trajectory,
        envelope: &'a PerformanceEnvelope,
        vehicle_length: f64,
        vehicle_width: f64,
        station_step_m: f64,
    ) -> Self {
        Self::new(
            track,
            corridor,
            trajectory,
            envelope,
            vehicle_length,
            vehicle_width,
            station_step_m,
            &track.geometry_knots(),
        )
    }

    /// Distances from `start_s` (wrapped) over `[0, length]` where gate G samples
    /// `path`: both ends, the 5 m grid, crossed knots and the path's stationary
    /// points.
    fn sample_distances(&self, path: &LateralPath, start_s: f64, length: f64) -> Vec<f64> {
        let lap = self.track.length();
        let mut out = vec![0.0, length];
        out.extend(
            (0..(length / GRID_M).ceil() as usize)
                .map(|i| i as f64 * GRID_M)
                .filter(|d| *d <= length),
        );
        let first = (start_s / lap).floor() as i64;
        let last = ((start_s + length) / lap).floor() as i64;
        for n in first..=last {
            let base = n as f64 * lap;
            let lo = self.knots.partition_point(|k| *k < start_s - base);
            let hi = self
                .knots
                .partition_point(|k| *k <= start_s + length - base);
            out.extend(self.knots[lo..hi].iter().map(|k| k + base - start_s));
        }
        let offset = self.track.signed_delta_s(start_s, path.start_s());
        for u in path.critical_fractions() {
            let d = offset + u * path.span();
            if d > 0.0 && d < length {
                out.push(d);
            }
        }
        out.retain(|d| d.is_finite() && *d >= 0.0 && *d <= length);
        out.sort_by(f64::total_cmp);
        out.dedup();
        out
    }

    /// Worst-case (right, left) `limit_bounds` over `[s - rs, s + rs]`: the table is
    /// piecewise linear, so extrema are at the ends and at stations inside.
    fn box_bounds(&self, s: f64, rs: f64) -> (f64, f64) {
        let mut right = f64::NEG_INFINITY;
        let mut left = f64::INFINITY;
        let mut take = |x: f64| {
            let (r, l) = self.corridor.limit_bounds(self.track.wrap_s(x));
            right = right.max(r);
            left = left.min(l);
        };
        take(s - rs);
        take(s + rs);
        let lo = ((s - rs) / self.station_step).ceil() as i64;
        let hi = ((s + rs) / self.station_step).floor() as i64;
        for i in lo..=hi {
            take(i as f64 * self.station_step);
        }
        (right, left)
    }
}

/// Gate values at one station (all pure functions of the inputs; no NaN passes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PointGates {
    /// Unfloored `1 - K q`.
    pub denominator: f64,
    /// `|atan(tan h + q') - h|` [rad].
    pub heading_add: f64,
    /// `|k_production| v^2 / (0.95 min(a_actual, a_planner))`; `<= 1` passes.
    pub envelope_ratio: f64,
    /// Yaw-projected body clearance to `limit_bounds` minus 1 m; `>= 0` passes.
    pub body_clearance: f64,
}

impl PointGates {
    #[cfg(test)]
    pub(crate) fn passes(&self) -> bool {
        self.denominator >= DENOMINATOR_LIMIT
            && self.heading_add <= HEADING_ADD_LIMIT_RAD
            && self.envelope_ratio <= 1.0
            && self.body_clearance >= 0.0
    }
}

/// Aggregate of gate G over one checked interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GateReport {
    /// All four gates held at every sample, with no non-finite value.
    pub pass: bool,
    pub denominator_ok: bool,
    pub heading_ok: bool,
    pub envelope_ok: bool,
    pub body_ok: bool,
    pub min_denominator: f64,
    pub max_heading_add: f64,
    pub max_envelope_ratio: f64,
    pub min_body_clearance: f64,
    pub points: usize,
}

/// Gate values for given offset derivatives `(q, q', q'')` at wrapped station `s`
/// and speed `v` (fixed over the interval, grip 1, road bank from the frame).
pub(crate) fn point_gates(
    ctx: &GeometryCtx<'_>,
    v: f64,
    s: f64,
    q: f64,
    d: f64,
    e: f64,
) -> PointGates {
    let traj = ctx.trajectory;
    let kappa = traj.curvature_at(s);
    let h = traj.heading_offset_at(s);
    let t = traj.t_at(s) + q;

    let denominator = 1.0 - kappa * q;
    let tangent = h.dtan() + d;
    let angle = tangent.datan();
    let heading_add = (angle - h).abs();

    // Production path curvature (with its 0.5 floor; the denominator gate rejects
    // the floored region, so passing points equal the unfloored value).
    let k_prod = kappa / denominator.max(0.5) + e;
    let sign = if k_prod < 0.0 {
        -1.0
    } else if k_prod > 0.0 {
        1.0
    } else {
        0.0
    };
    let bank = ctx.track.frame_at(s).banking;
    let a_actual = ctx.envelope.max_lat_accel(v, bank, 1.0, sign);
    let a_planner = ctx.envelope.max_lat_accel(v, 0.0, 1.0, 1.0);
    let avail = ENVELOPE_UTIL * a_actual.min(a_planner);
    let envelope_ratio = k_prod.abs() * v * v / avail;

    let cos = 1.0 / (1.0 + tangent * tangent).sqrt();
    let sin = tangent * cos;
    let rt = ctx.vehicle_length / 2.0 * sin.abs() + ctx.vehicle_width / 2.0 * cos.abs();
    let rs = ctx.vehicle_length / 2.0 * cos.abs() + ctx.vehicle_width / 2.0 * sin.abs();
    let (right, left) = ctx.box_bounds(s, rs);
    let body_clearance = (t - rt - right - BODY_CLEARANCE_M).min(left - t - rt - BODY_CLEARANCE_M);

    PointGates {
        denominator,
        heading_add,
        // A non-finite or non-positive available acceleration must fail closed.
        envelope_ratio: if avail > 0.0 {
            envelope_ratio
        } else {
            f64::INFINITY
        },
        body_clearance,
    }
}

/// Gate G over `path` on `[start_s, start_s + length]` (length along the track,
/// not wrapped): evaluates the production path functions at every sample of
/// [`GeometryCtx::sample_distances`] and aggregates [`PointGates`].
/// Any non-finite value fails every gate it touches.
pub(crate) fn check_geometry(
    ctx: &GeometryCtx<'_>,
    v: f64,
    path: &LateralPath,
    start_s: f64,
    length: f64,
) -> GateReport {
    let start = ctx.track.wrap_s(start_s);
    let mut report = GateReport {
        pass: false,
        denominator_ok: true,
        heading_ok: true,
        envelope_ok: true,
        body_ok: true,
        min_denominator: f64::INFINITY,
        max_heading_add: 0.0,
        max_envelope_ratio: 0.0,
        min_body_clearance: f64::INFINITY,
        points: 0,
    };
    if !(length.is_finite() && length >= 0.0 && v.is_finite() && start.is_finite()) {
        report.denominator_ok = false;
        report.heading_ok = false;
        report.envelope_ok = false;
        report.body_ok = false;
        return report;
    }
    for dist in ctx.sample_distances(path, start, length) {
        let s = ctx.track.wrap_s(start + dist);
        let g = point_gates(
            ctx,
            v.max(0.0),
            s,
            path.dt(ctx.track, s),
            path.dt1(ctx.track, s),
            path.dt2(ctx.track, s),
        );
        // `!(x >= limit)` treats NaN as a failure.
        report.denominator_ok &= g.denominator >= DENOMINATOR_LIMIT;
        report.heading_ok &= g.heading_add <= HEADING_ADD_LIMIT_RAD;
        report.envelope_ok &= g.envelope_ratio <= 1.0;
        report.body_ok &= g.body_clearance >= 0.0;
        report.min_denominator = report.min_denominator.min(g.denominator);
        if g.heading_add.is_nan() || g.heading_add > report.max_heading_add {
            report.max_heading_add = g.heading_add;
        }
        if g.envelope_ratio.is_nan() || g.envelope_ratio > report.max_envelope_ratio {
            report.max_envelope_ratio = g.envelope_ratio;
        }
        report.min_body_clearance = report.min_body_clearance.min(g.body_clearance);
        report.points += 1;
    }
    report.pass = report.denominator_ok
        && report.heading_ok
        && report.envelope_ok
        && report.body_ok
        && report.points > 0;
    report
}

/// Step of the finite differences of the realised (clamped) offset [m].
const REALISED_FD_M: f64 = 2.5;

/// Margin between the car's body and the track limits for the targets the engagement owns
/// (attack, alongside, return) [m] (Phase 5 Amendment 2, body-aware since Amendment 4). It
/// exceeds the measured tracking error of 0.3 m on a long held offset.
pub(crate) const ENGAGEMENT_LIMIT_MARGIN_M: f64 = 0.5;

/// The `(right, left)` bounds an engagement-owned target (the car centre) is clamped to: the
/// point-wise corridor limits pulled in by the car's static `half_width` plus
/// [`ENGAGEMENT_LIMIT_MARGIN_M`], so the wheels stay that margin inside the limits (Phase 5
/// Amendment 4 §1). The middle when the corridor is too narrow.
pub(crate) fn engagement_bounds(corridor: &Corridor, s: f64, half_width: f64) -> (f64, f64) {
    let (right, left) = corridor.limit_bounds(s);
    let inset = half_width + ENGAGEMENT_LIMIT_MARGIN_M;
    let (lo, hi) = (right + inset, left - inset);
    if lo <= hi {
        (lo, hi)
    } else {
        let mid = 0.5 * (right + left);
        (mid, mid)
    }
}

/// Gate G for a path as the Planner **realises** it (Phase 5 Amendment 1): the lateral target
/// is `clamp_limits(s, t_ref + q)`, so on the stations where the clamp is active the offset
/// the car drives is `q_eff = clamp(t_ref + q) - t_ref`, not `q`.
///
/// * Containment is the clamp itself (the limits pulled in by [`ENGAGEMENT_LIMIT_MARGIN_M`], as
///   the Planner clamps an engagement-owned target): there is no body-clearance gate.
/// * Where the clamp is inactive the path's own `(q, q', q'')` are used (bitwise the values of
///   [`check_geometry`]); where it is active they are central differences of `q_eff`.
/// * The denominator `1 - K q_eff >= 0.5` and the heading change `<= 0.15 rad` hold at every
///   sample over `length`.
/// * The curvature/envelope ratio holds over the first `envelope_length` metres (the transition
///   and its probe, where the speed cannot adapt), at `min(v, speed_at(s))`; beyond it the
///   Planner's offset-path lateral cap sets the speed.
pub(crate) fn check_geometry_realised(
    ctx: &GeometryCtx<'_>,
    v: f64,
    speed_at: &dyn Fn(f64) -> f64,
    path: &LateralPath,
    start_s: f64,
    length: f64,
    envelope_length: f64,
) -> GateReport {
    let start = ctx.track.wrap_s(start_s);
    let mut report = GateReport {
        pass: false,
        denominator_ok: true,
        heading_ok: true,
        envelope_ok: true,
        body_ok: true,
        min_denominator: f64::INFINITY,
        max_heading_add: 0.0,
        max_envelope_ratio: 0.0,
        min_body_clearance: f64::INFINITY,
        points: 0,
    };
    if !(length.is_finite() && length >= 0.0 && v.is_finite() && start.is_finite()) {
        report.denominator_ok = false;
        report.heading_ok = false;
        report.envelope_ok = false;
        return report;
    }
    let q_eff = |x: f64| -> f64 {
        let x = ctx.track.wrap_s(x);
        let t_ref = ctx.trajectory.t_at(x);
        let (right, left) = engagement_bounds(ctx.corridor, x, 0.5 * ctx.vehicle_width);
        sim_math::clamp(t_ref + path.dt(ctx.track, x), right, left) - t_ref
    };
    for dist in ctx.sample_distances(path, start, length) {
        let s = ctx.track.wrap_s(start + dist);
        let q_path = path.dt(ctx.track, s);
        let t_ref = ctx.trajectory.t_at(s);
        let (right, left) = engagement_bounds(ctx.corridor, s, 0.5 * ctx.vehicle_width);
        let raw = t_ref + q_path;
        let clamped = !(raw >= right && raw <= left);
        let (q, d, e) = if !clamped {
            (q_path, path.dt1(ctx.track, s), path.dt2(ctx.track, s))
        } else {
            let (m, c, p) = (q_eff(s - REALISED_FD_M), q_eff(s), q_eff(s + REALISED_FD_M));
            (
                c,
                (p - m) / (2.0 * REALISED_FD_M),
                (p - 2.0 * c + m) / (REALISED_FD_M * REALISED_FD_M),
            )
        };
        let v_eval = v.max(0.0).min(speed_at(s).max(0.0));
        let g = point_gates(ctx, v_eval, s, q, d, e);
        report.denominator_ok &= g.denominator >= DENOMINATOR_LIMIT;
        // Amendment 4 A: along the bound the realised path runs along the track edge.
        report.heading_ok &=
            g.heading_add <= HEADING_ADD_LIMIT_RAD || (clamped && ctx.exempt_clamped_heading);
        if dist <= envelope_length {
            report.envelope_ok &= g.envelope_ratio <= 1.0;
            if g.envelope_ratio.is_nan() || g.envelope_ratio > report.max_envelope_ratio {
                report.max_envelope_ratio = g.envelope_ratio;
            }
        }
        report.min_denominator = report.min_denominator.min(g.denominator);
        if g.heading_add.is_nan() || g.heading_add > report.max_heading_add {
            report.max_heading_add = g.heading_add;
        }
        report.points += 1;
    }
    report.pass =
        report.denominator_ok && report.heading_ok && report.envelope_ok && report.points > 0;
    report
}

// ---------------------------------------------------------------------------
// Interruption: R5B forward settling
// ---------------------------------------------------------------------------

/// Time-scale separation between the settling time `H / v` and the slowest designed
/// closed-loop lateral mode `1 / omega_n_min` (Amendment 2 item 3; a standard design
/// ratio, fixed).
pub(crate) const SETTLE_TIME_SEPARATION: f64 = 2.5;

/// Registered span multipliers `H / L` (outer loop of the search).
pub(crate) const SETTLING_SPANS: [f64; 4] = [0.25, 0.5, 1.0, 2.0];
/// Registered endpoint multipliers `D / (vehicle width + 1 m)` (inner loop).
pub(crate) const SETTLING_ENDS: [f64; 4] = [0.125, 0.25, 0.5, 1.0];

/// A settling that passed the exact R5B certificate and the sampled gate G.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SettlingChoice {
    pub path: SettlingPath,
    /// Index into [`SETTLING_SPANS`] / [`SETTLING_ENDS`] of the chosen pair.
    pub span_index: usize,
    pub end_index: usize,
}

/// Result of an interruption request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SettlingOutcome {
    /// No lateral path is active or it already finished, or its lateral velocity is
    /// exactly zero with a non-zero acceleration: nothing is replaced.
    NotNeeded,
    /// The incomplete path has `d == 0 && e == 0` (its very start): there is no
    /// motion to settle, so the caller replaces it with a constant-offset path at
    /// the current offset (Opus decision 2, B2-1 report 2026-10-24).
    Constant {
        /// The current offset `y`, held.
        offset: f64,
    },
    /// The first of the 16 registered pairs that certifies.
    Settling(SettlingChoice),
    /// None of the 16 pairs certifies: the existing path continues.
    SettlingUnavailable,
}

/// Searches the registered 16 `(H, D)` pairs, in registered order, for a settling that
/// replaces `active` at station `s` (current offset state `(y, d, e)` read from the
/// path, side = sign of `d`, `Y = y + side * D`). The first pair whose exact R5B
/// certificate passes and whose sampled gate G passes over `H + 5 m` is returned.
///
/// Above [`crate::controller::BLEND_V_LO_MS`] (where the model-based lateral law is
/// blended in) a pair is admitted only if it leaves the car time to settle within its
/// designed bandwidth: `H / v >= SETTLE_TIME_SEPARATION / omega_n_min(v)`, with
/// `omega_n_min` the slowest closed-loop lateral mode of the car's own designed gain table
/// (`bandwidth`; `None` applies no constraint). The registered order is kept; infeasible
/// pairs are only skipped (`docs/lateral-controller-redesign.md`, Amendment 2 item 3).
pub(crate) fn plan_settling(
    ctx: &GeometryCtx<'_>,
    active: &LateralPath,
    s: f64,
    v: f64,
    bandwidth: Option<&LateralGains>,
) -> SettlingOutcome {
    let track = ctx.track;
    let s = track.wrap_s(s);
    if active.is_complete(track, s) {
        return SettlingOutcome::NotNeeded;
    }
    let y = active.dt(track, s);
    let d = active.dt1(track, s);
    let e = active.dt2(track, s);
    if !(y.is_finite() && d.is_finite() && e.is_finite()) {
        return SettlingOutcome::SettlingUnavailable;
    }
    if d == 0.0 {
        return if e == 0.0 {
            SettlingOutcome::Constant { offset: y }
        } else {
            SettlingOutcome::NotNeeded
        };
    }
    let side = d.signum();
    let l = active.span();
    let width_step = ctx.vehicle_width + 1.0;
    // Minimum settling time [s] at this speed; `None` at or below the blend start (no
    // constraint).
    let t_settle_min = match bandwidth {
        Some(g) if v > crate::controller::BLEND_V_LO_MS => {
            Some(SETTLE_TIME_SEPARATION / g.omega_n_min(v))
        }
        _ => None,
    };
    for (span_index, hm) in SETTLING_SPANS.iter().enumerate() {
        for (end_index, dm) in SETTLING_ENDS.iter().enumerate() {
            let h = hm * l;
            let displacement = dm * width_step;
            let end = y + side * displacement;
            // Finite positive L, H, D and the whole span (+ probe) under half a lap.
            if !(h.is_finite()
                && h > 0.0
                && displacement.is_finite()
                && displacement > 0.0
                && h + PROBE_M < track.length() / 2.0)
            {
                continue;
            }
            // Bandwidth feasibility; a NaN requirement fails closed.
            if let Some(t_min) = t_settle_min {
                let feasible = matches!(
                    (h / v).partial_cmp(&t_min),
                    Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
                );
                if !feasible {
                    continue;
                }
            }
            let r5b = R5b::build(0.0, y, d, e, end, h, side, f64::MAX);
            let Some(path) = SettlingPath::new(s, r5b) else {
                continue;
            };
            let report = check_geometry(ctx, v, &LateralPath::Settling(path), s, h + PROBE_M);
            if report.pass {
                return SettlingOutcome::Settling(SettlingChoice {
                    path,
                    span_index,
                    end_index,
                });
            }
        }
    }
    SettlingOutcome::SettlingUnavailable
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decision::{DriverIntent, DriverMode};
    use crate::model::DriverModel;
    use crate::perception::PerceivedSelf;
    use crate::planner::{offset_transition_length, Plan, Planner};
    use sim_line::SpeedProfile;
    use sim_track::load_track;
    use sim_vehicle::VehicleParams;

    const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
    const STEP_M: f64 = 2.0;

    struct Fx {
        track: Track,
        corridor: Corridor,
        trajectory: Trajectory,
        envelope: PerformanceEnvelope,
        speed_profile: SpeedProfile,
        length: f64,
        width: f64,
    }

    impl Fx {
        fn new() -> Fx {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("assets")
                .join("tracks")
                .join("aoyama_ring.track.json");
            let track = load_track(path).expect("bundled circuit loads");
            let params = VehicleParams::from_json_str(SPEC_JSON).expect("spec loads");
            let corridor =
                Corridor::from_track(&track, STEP_M, 0.5 * params.dimensions.width, 0.20);
            let trajectory = Trajectory::reference(&corridor, &track, STEP_M);
            let envelope = PerformanceEnvelope::from_params(&params);
            let speed_profile = SpeedProfile::generate(&trajectory, &track, &envelope, STEP_M);
            Fx {
                track,
                corridor,
                trajectory,
                envelope,
                speed_profile,
                length: params.dimensions.length,
                width: params.dimensions.width,
            }
        }

        fn ctx(&self) -> GeometryCtx<'_> {
            GeometryCtx::new(
                &self.track,
                &self.corridor,
                &self.trajectory,
                &self.envelope,
                self.length,
                self.width,
                STEP_M,
                &[],
            )
        }

        fn outward(&self, start: f64, side: f64, v: f64) -> OffsetPath {
            let target = side * (self.width + 1.0);
            OffsetPath {
                start_s: start,
                start_offset: 0.0,
                target,
                l_trans: offset_transition_length(target, v, 0.2, &self.envelope),
            }
        }

        /// One Planner tick at station `s` (speed `v`, car exactly on the reference line).
        fn tick(&self, planner: &mut Planner, s: f64, v: f64, target: f64) -> Plan {
            let intent = DriverIntent {
                mode: DriverMode::FreeAir,
                target_gap: 0.4,
                avoidance: None,
            };
            let perceived = PerceivedSelf {
                s,
                t: self.trajectory.t_at(s),
                speed: v,
                within_limits: true,
                ..PerceivedSelf::zeroed()
            };
            planner.update(
                &intent,
                &perceived,
                &self.trajectory,
                &self.corridor,
                &self.speed_profile,
                &self.track,
                &self.envelope,
                &DriverModel::balanced(),
                0.7,
                &crate::interaction::Interaction::none(8.0, 0.4),
                &crate::interaction::GapLaw { h: 0.6 },
                target,
            )
        }

        /// Station of maximum |curvature| of the reference line.
        fn max_curvature_station(&self) -> f64 {
            let n = 4000;
            (0..n)
                .map(|i| self.track.length() * i as f64 / n as f64)
                .max_by(|a, b| {
                    self.trajectory
                        .curvature_at(*a)
                        .abs()
                        .total_cmp(&self.trajectory.curvature_at(*b).abs())
                })
                .unwrap()
        }
    }

    fn bits3(a: (f64, f64, f64)) -> (u64, u64, u64) {
        (a.0.to_bits(), a.1.to_bits(), a.2.to_bits())
    }

    /// The `Offset` variant is a pure delegation: every query is bitwise the
    /// `OffsetPath` method, before the start, inside, at the end, beyond it, and
    /// across the start/finish seam.
    #[test]
    fn offset_variant_dispatch_is_bitwise_equal() {
        let fx = Fx::new();
        let len = fx.track.length();
        for (start, target) in [(100.0, 3.05), (len - 30.0, -3.05), (500.0, 0.0), (0.0, 2.5)] {
            let p = OffsetPath {
                start_s: start,
                start_offset: 0.7,
                target,
                l_trans: 80.0,
            };
            let lp = LateralPath::Offset(p);
            for i in -20..=140 {
                let s = fx.track.wrap_s(start + i as f64 * 1.0);
                assert_eq!(lp.dt(&fx.track, s).to_bits(), p.dt(&fx.track, s).to_bits());
                assert_eq!(
                    lp.dt1(&fx.track, s).to_bits(),
                    p.dt1(&fx.track, s).to_bits()
                );
                assert_eq!(
                    lp.dt2(&fx.track, s).to_bits(),
                    p.dt2(&fx.track, s).to_bits()
                );
                assert_eq!(lp.is_complete(&fx.track, s), p.is_complete(&fx.track, s));
                assert_eq!(
                    lp.kappa_path(&fx.track, &fx.trajectory, s).to_bits(),
                    p.kappa_path(&fx.track, &fx.trajectory, s).to_bits()
                );
            }
            assert_eq!(lp.as_offset_path(), p);
            assert_eq!(
                (lp.target(), lp.start_s(), lp.span()),
                (target, start, 80.0)
            );
        }
    }

    /// A settling queries R5B at the signed distance from its handover station,
    /// ends exactly in `(Y, 0, 0)`, and its `kappa_path` uses the production formula.
    #[test]
    fn settling_dispatch_matches_r5b_and_terminal_is_exact() {
        let fx = Fx::new();
        let start = fx.track.length() - 10.0; // crosses the seam
        let r5b = R5b::build(0.0, 0.4, 0.05, -0.002, 1.9, 60.0, 1.0, f64::MAX);
        assert_eq!(r5b.outcome, R5bOutcome::Pass);
        let sp = SettlingPath::new(start, r5b).unwrap();
        let lp = LateralPath::Settling(sp);
        for i in -5..=90 {
            let s = fx.track.wrap_s(start + i as f64);
            let delta = fx.track.signed_delta_s(start, s);
            let got = (
                lp.dt(&fx.track, s),
                lp.dt1(&fx.track, s),
                lp.dt2(&fx.track, s),
            );
            assert_eq!(bits3(got), bits3(r5b.eval(delta)));
            assert_eq!(lp.is_complete(&fx.track, s), delta >= 60.0);
            let kappa = fx.trajectory.curvature_at(s);
            let want = kappa / (1.0 - kappa * got.0).max(0.5) + got.2;
            assert_eq!(
                lp.kappa_path(&fx.track, &fx.trajectory, s).to_bits(),
                want.to_bits()
            );
            if delta >= 60.0 {
                assert_eq!(bits3(got), bits3((1.9, 0.0, 0.0)));
            }
        }
        // Rejected certificates cannot become paths.
        let bad = R5b::build(0.0, 0.0, 0.0, 0.0, 1.0, 5.0, 1.0, f64::MAX);
        assert!(SettlingPath::new(start, bad).is_none());
        let offset = R5b::build(1.0, 0.4, 0.05, -0.002, 1.9, 60.0, 1.0, f64::MAX);
        assert!(SettlingPath::new(start, offset).is_none());
        assert_eq!(
            sp.hold_path().dt(&fx.track, start + 70.0).to_bits(),
            1.9f64.to_bits()
        );
    }

    /// A configuration scan used by several tests: outward paths interrupted at
    /// several phases, with the result of the fixed-order search.
    struct Case {
        active: LateralPath,
        s: f64,
        v: f64,
        outcome: SettlingOutcome,
    }

    fn scan(fx: &Fx, speeds: &[f64]) -> Vec<Case> {
        let ctx = fx.ctx();
        let mut out = Vec::new();
        for &v in speeds {
            for side in [-1.0, 1.0] {
                for k in 0..28 {
                    let start = k as f64 * (fx.track.length() / 28.0) + 3.7;
                    let p = fx.outward(start, side, v);
                    for phase in [0.25, 0.5, 0.75] {
                        let s = fx.track.wrap_s(start + phase * p.l_trans);
                        let active = LateralPath::Offset(p);
                        let outcome = plan_settling(&ctx, &active, s, v, None);
                        out.push(Case {
                            active,
                            s,
                            v,
                            outcome,
                        });
                    }
                }
            }
        }
        out
    }

    /// Independent brute-force enumeration in the registered order.
    fn first_passing(fx: &Fx, c: &Case) -> (Option<(usize, usize)>, usize) {
        let ctx = fx.ctx();
        let track = &fx.track;
        let (y, d, e) = (
            c.active.dt(track, c.s),
            c.active.dt1(track, c.s),
            c.active.dt2(track, c.s),
        );
        let side = d.signum();
        let mut first = None;
        let mut passing = 0;
        for (i, hm) in [0.25, 0.5, 1.0, 2.0].into_iter().enumerate() {
            for (j, dm) in [0.125, 0.25, 0.5, 1.0].into_iter().enumerate() {
                let h = hm * c.active.span();
                let end = y + side * (dm * (fx.width + 1.0));
                let r = R5b::build(0.0, y, d, e, end, h, side, f64::MAX);
                if r.outcome != R5bOutcome::Pass {
                    continue;
                }
                let sp = SettlingPath::new(c.s, r).unwrap();
                if check_geometry(&ctx, c.v, &LateralPath::Settling(sp), c.s, h + 5.0).pass {
                    passing += 1;
                    first.get_or_insert((i, j));
                }
            }
        }
        (first, passing)
    }

    #[test]
    fn settling_selection_follows_registered_order() {
        let fx = Fx::new();
        let cases = scan(&fx, &[35.0]);
        let (mut multi, mut later, mut unavailable, mut chosen) = (0, 0, 0, 0);
        for c in &cases {
            let (first, passing) = first_passing(&fx, c);
            match c.outcome {
                SettlingOutcome::Settling(choice) => {
                    chosen += 1;
                    let pair = (choice.span_index, choice.end_index);
                    assert_eq!(Some(pair), first);
                    multi += usize::from(passing > 1);
                    later += usize::from(pair != (0, 0));
                    assert_eq!(choice.path.r5b().outcome, R5bOutcome::Pass);
                    assert_eq!(choice.path.start_s().to_bits(), c.s.to_bits());
                    let h = [0.25, 0.5, 1.0, 2.0][choice.span_index] * c.active.span();
                    assert_eq!(choice.path.span(), h);
                }
                SettlingOutcome::SettlingUnavailable => {
                    unavailable += 1;
                    assert_eq!(first, None);
                }
                SettlingOutcome::NotNeeded | SettlingOutcome::Constant { .. } => {
                    panic!("scan phases are mid-transition")
                }
            }
        }
        // The scan must exercise the ordering, not just the first pair.
        assert!(chosen >= 40, "chosen = {chosen}");
        assert!(multi >= 5, "cases where several pairs pass: {multi}");
        assert!(
            later >= 5,
            "cases where the first pair was not chosen: {later}"
        );
        assert!(unavailable >= 1, "unavailable = {unavailable}");
    }

    /// The handover is C2: value bitwise, slope and curvature within the exact
    /// R5B J1/J2 bound (u units converted to s units) plus evaluation rounding.
    #[test]
    fn handover_is_c2_within_j_bounds() {
        let fx = Fx::new();
        let cases = scan(&fx, &[20.0, 35.0, 50.0]);
        let mut n = 0;
        for c in &cases {
            let SettlingOutcome::Settling(choice) = c.outcome else {
                continue;
            };
            n += 1;
            let sp = choice.path;
            let track = &fx.track;
            let (y, d, e) = (
                c.active.dt(track, c.s),
                c.active.dt1(track, c.s),
                c.active.dt2(track, c.s),
            );
            let h = sp.span();
            assert_eq!(sp.dt(track, c.s).to_bits(), y.to_bits(), "value is exact");
            assert_eq!(sp.start_offset().to_bits(), y.to_bits());
            let (j1, j2) = (sp.r5b().j1, sp.r5b().j2);
            assert!(j1 <= 1e-10 && j2 <= 1e-10);
            let ulp = f64::EPSILON;
            let d_err = (sp.dt1(track, c.s) - d).abs();
            let e_err = (sp.dt2(track, c.s) - e).abs();
            assert!(
                d_err <= j1 / h * (1.0 + 1e-9) + 8.0 * ulp * d.abs(),
                "d err {d_err} j1/H {}",
                j1 / h
            );
            assert!(
                e_err <= j2 / (h * h) * (1.0 + 1e-9) + 8.0 * ulp * e.abs(),
                "e err {e_err} j2/H^2 {}",
                j2 / (h * h)
            );
            assert!(d_err <= 1e-10 / h + 8.0 * ulp * d.abs());
            // The end state is exact, and the settling continues in the direction of motion.
            // wrap/subtract rounding can leave delta a few ulps under H, so go slightly past it.
            let end = fx.track.wrap_s(c.s + h + 1e-6);
            let got = (sp.dt(track, end), sp.dt1(track, end), sp.dt2(track, end));
            assert_eq!(bits3(got), bits3((sp.target(), 0.0, 0.0)));
            assert_eq!((sp.target() - y).signum(), d.signum());
        }
        assert!(n >= 60, "settling cases: {n}");
    }

    /// Amendment 2 item 3: with the car's own designed table, above the blend start a
    /// pair is admitted only if `H / v >= 2.5 / omega_n_min(v)`; the registered order is
    /// kept (the result is the first *feasible* certified pair); at or below the blend
    /// start the constraint is not applied (bitwise the unconstrained search).
    #[test]
    fn plan_settling_bandwidth_constraint_filters_by_settling_time_and_keeps_order() {
        use crate::controller::steer_tau_s;
        use crate::lateral_control::SingleTrack;
        let fx = Fx::new();
        let ctx = fx.ctx();
        let params = VehicleParams::from_json_str(SPEC_JSON).expect("spec loads");
        let gains = LateralGains::shared(
            &SingleTrack::from_params(&params, steer_tau_s(0.5)),
            crate::SIM_DT,
        );
        // At or below the blend start the table is ignored.
        for c in scan(&fx, &[35.0, 45.0]) {
            let with = plan_settling(&ctx, &c.active, c.s, c.v, Some(&gains));
            assert_eq!(with, c.outcome, "v={}", c.v);
        }
        // Above it, every admitted pair meets the bound, and the choice is the first
        // feasible pair of the unconstrained registered order.
        let mut differs = 0;
        let mut feasible_kept = 0;
        for v in [50.0, 60.0, 75.0] {
            let t_min = SETTLE_TIME_SEPARATION / gains.omega_n_min(v);
            for c in scan(&fx, &[v]) {
                let with = plan_settling(&ctx, &c.active, c.s, v, Some(&gains));
                match (c.outcome, with) {
                    (SettlingOutcome::Settling(a), SettlingOutcome::Settling(b)) => {
                        let h = |x: SettlingChoice| SETTLING_SPANS[x.span_index] * c.active.span();
                        assert!(h(b) / v >= t_min, "v={v}: H/v {} < {t_min}", h(b) / v);
                        assert!(
                            (b.span_index, b.end_index) >= (a.span_index, a.end_index),
                            "registered order violated"
                        );
                        if h(a) / v >= t_min {
                            assert_eq!(a, b, "feasible first pair must be kept");
                            feasible_kept += 1;
                        } else {
                            differs += 1;
                        }
                    }
                    (SettlingOutcome::Settling(a), SettlingOutcome::SettlingUnavailable) => {
                        // Allowed only when no later pair is both certified and feasible.
                        let _ = a;
                        differs += 1;
                    }
                    (x, y) => assert_eq!(x, y, "v={v}"),
                }
            }
        }
        assert!(differs > 0, "the bound never bit: the test is vacuous");
        assert!(feasible_kept > 0, "no feasible first pair was kept");
    }

    #[test]
    fn plan_settling_not_needed_cases() {
        let fx = Fx::new();
        let ctx = fx.ctx();
        let p = fx.outward(200.0, -1.0, 35.0);
        let active = LateralPath::Offset(p);
        // Completed path: nothing to settle.
        let done = 200.0 + p.l_trans + 1.0;
        assert_eq!(
            plan_settling(&ctx, &active, done, 35.0, None),
            SettlingOutcome::NotNeeded
        );
        // Exactly zero lateral velocity and acceleration (the very start of the
        // ease): replaced by a constant offset at the current value (Opus decision 2).
        assert_eq!(
            plan_settling(&ctx, &active, 200.0, 35.0, None),
            SettlingOutcome::Constant {
                offset: p.start_offset
            }
        );
    }

    fn started_planner(fx: &Fx, start: f64, v: f64, target: f64, advance: f64) -> (Planner, f64) {
        let mut planner = Planner::new();
        planner.set_target_owner(PathOwner::BlueFlag);
        let mut s = start;
        let _ = fx.tick(&mut planner, s, v, target);
        let mut travelled = 0.0;
        while travelled < advance {
            s = fx.track.wrap_s(s + v * crate::SIM_DT);
            travelled += v * crate::SIM_DT;
            let _ = fx.tick(&mut planner, s, v, target);
        }
        (planner, s)
    }

    /// No pair certifies at an impossible speed: the existing incomplete path keeps
    /// running (bitwise) and its owner is unchanged.
    #[test]
    fn unavailable_keeps_the_existing_path() {
        let fx = Fx::new();
        let ctx = fx.ctx();
        let start = 40.0 + fx.track.start_finish_s();
        let (mut planner, s) = started_planner(&fx, start, 30.0, -3.05, 25.0);
        let before = planner.lateral_path().expect("transition in progress");
        assert!(matches!(before.1, LateralPath::Offset(_)));
        assert!(!before.1.is_complete(&fx.track, s));

        let outcome = planner.interrupt_with_settling(&ctx, s, 150.0, PathOwner::Avoidance);
        assert_eq!(outcome, SettlingOutcome::SettlingUnavailable);
        assert_eq!(
            planner.lateral_path(),
            Some(before),
            "path and owner unchanged"
        );
        // The next tick still evaluates the original path.
        let plan = fx.tick(&mut planner, fx.track.wrap_s(s + 0.5), 30.0, -3.05);
        let po = plan.offset.unwrap();
        assert_eq!(po.lateral, before.1);
        assert_eq!(po.owner, PathOwner::BlueFlag);
    }

    /// No active path, or a completed one: the request is a no-op.
    #[test]
    fn interruption_without_an_active_transition_is_a_no_op() {
        let fx = Fx::new();
        let ctx = fx.ctx();
        let mut planner = Planner::new();
        assert_eq!(
            planner.interrupt_with_settling(&ctx, 100.0, 30.0, PathOwner::Avoidance),
            SettlingOutcome::NotNeeded
        );
        assert_eq!(planner.lateral_path(), None);
    }

    /// Opus decision 2 (B2-1 report): an interruption at the very start of a path
    /// (`d == 0 && e == 0`) replaces it with a constant offset at the current value,
    /// owned by the interrupter, which completes and is then held like any path.
    #[test]
    fn interruption_at_the_very_start_holds_the_current_offset() {
        let fx = Fx::new();
        let ctx = fx.ctx();
        let start = 40.0 + fx.track.start_finish_s();
        let mut planner = Planner::new();
        planner.set_target_owner(PathOwner::BlueFlag);
        let _ = fx.tick(&mut planner, start, 30.0, -3.05);
        let (_, active) = planner.lateral_path().unwrap();
        assert!(!active.is_complete(&fx.track, start));
        let y = active.dt(&fx.track, start);
        let outcome = planner.interrupt_with_settling(&ctx, start, 30.0, PathOwner::Avoidance);
        assert_eq!(outcome, SettlingOutcome::Constant { offset: y });
        let (owner, path) = planner.lateral_path().unwrap();
        assert_eq!(owner, PathOwner::Avoidance);
        let LateralPath::Offset(c) = path else {
            panic!("a constant offset path is installed");
        };
        assert_eq!(
            (c.start_offset.to_bits(), c.target.to_bits()),
            (y.to_bits(), y.to_bits())
        );
        assert_eq!(path.dt1(&fx.track, start), 0.0);
        assert_eq!(path.dt2(&fx.track, start), 0.0);
        // It completes after its span, so a later target change is honoured.
        let later = fx.track.wrap_s(start + c.l_trans + 0.5);
        assert!(path.is_complete(&fx.track, later));
    }

    /// Install, ignore target changes until complete, then hold exactly `Y`.
    #[test]
    fn interruption_installs_settling_then_holds() {
        let fx = Fx::new();
        let ctx = fx.ctx();
        let v = 30.0;
        let start = 40.0 + fx.track.start_finish_s();
        let (mut planner, s) = started_planner(&fx, start, v, -3.05, 25.0);
        let (_, active) = planner.lateral_path().unwrap();
        let y = active.dt(&fx.track, s);

        let outcome = planner.interrupt_with_settling(&ctx, s, v, PathOwner::Avoidance);
        let SettlingOutcome::Settling(choice) = outcome else {
            panic!("expected a settling on the start straight, got {outcome:?}");
        };
        assert_eq!(
            planner.lateral_path(),
            Some((PathOwner::Avoidance, LateralPath::Settling(choice.path)))
        );
        assert_eq!(choice.path.start_offset().to_bits(), y.to_bits());

        // Target changes are ignored while the settling is incomplete (C2 kept).
        let h = choice.path.span();
        let mut s_now = s;
        let mut ticks = 0;
        loop {
            s_now = fx.track.wrap_s(s_now + v * crate::SIM_DT);
            if fx.track.signed_delta_s(s, s_now) >= h {
                break;
            }
            let plan = fx.tick(&mut planner, s_now, v, 1.0);
            let po = plan.offset.unwrap();
            assert_eq!(po.lateral, LateralPath::Settling(choice.path));
            assert_eq!(po.owner, PathOwner::Avoidance);
            ticks += 1;
            assert!(ticks < 10_000);
        }
        // First tick at or beyond H with a target equal to Y: the hold is kept.
        let end = choice.path.target();
        let plan = fx.tick(&mut planner, s_now, v, end);
        let po = plan.offset.unwrap();
        let LateralPath::Offset(hold) = po.lateral else {
            panic!("completed settling becomes a constant-offset OffsetPath");
        };
        assert_eq!(hold.target.to_bits(), end.to_bits());
        assert_eq!(po.lateral.dt(&fx.track, s_now).to_bits(), end.to_bits());
        assert_eq!(po.lateral.dt1(&fx.track, s_now), 0.0);
        assert_eq!(po.lateral.dt2(&fx.track, s_now), 0.0);
        assert_eq!(po.path, hold);
        assert_eq!(po.owner, PathOwner::Avoidance);
        assert!(po.lateral.is_complete(&fx.track, s_now));

        // A different target now starts a new transition from Y, owned by the target owner.
        let plan = fx.tick(&mut planner, s_now, v, 0.0);
        let po = plan.offset.unwrap();
        let LateralPath::Offset(next) = po.lateral else {
            panic!("new quintic transition");
        };
        assert_eq!(
            (next.start_offset.to_bits(), next.target),
            (end.to_bits(), 0.0)
        );
        assert_eq!(po.owner, PathOwner::BlueFlag);
    }

    // ---- gate G ----

    #[test]
    fn point_gates_each_gate_can_fail_alone() {
        let fx = Fx::new();
        let ctx = fx.ctx();
        let s = 40.0 + fx.track.start_finish_s();
        let ok = point_gates(&ctx, 20.0, s, 0.0, 0.0, 0.0);
        assert!(ok.passes(), "{ok:?}");

        // Heading: slope 0.2 gives ~0.197 rad > 0.15, everything else unchanged.
        let g = point_gates(&ctx, 20.0, s, 0.0, 0.2, 0.0);
        assert!(g.heading_add > 0.15 && g.denominator >= 0.5 && g.envelope_ratio <= 1.0);
        assert!(!g.passes());
        let g = point_gates(&ctx, 20.0, s, 0.0, 0.13, 0.0);
        assert!(g.heading_add < 0.15 && g.passes(), "{g:?}");

        // Envelope: a curvature term that the speed cannot hold, to either side.
        for e in [0.05, -0.05] {
            let g = point_gates(&ctx, 70.0, s, 0.0, 0.0, e);
            assert!(g.envelope_ratio > 1.0 && g.heading_add <= 0.15 && g.denominator >= 0.5);
            assert!(!g.passes());
        }
        let g = point_gates(&ctx, 5.0, s, 0.0, 0.0, 0.05);
        assert!(g.envelope_ratio <= 1.0 && g.passes());

        // Body: far enough toward either limit, with the other gates fine.
        let t0 = fx.trajectory.t_at(s);
        let (right, left) = fx.corridor.limit_bounds(s);
        for q in [left - t0 - 0.5, right - t0 + 0.5] {
            let g = point_gates(&ctx, 20.0, s, q, 0.0, 0.0);
            assert!(g.body_clearance < 0.0);
            assert!(g.denominator >= 0.5 && g.heading_add <= 0.15 && g.envelope_ratio <= 1.0);
            assert!(!g.passes());
        }
        // A body comfortably inside the limit passes.
        let g = point_gates(&ctx, 20.0, s, left - t0 - 4.0, 0.0, 0.0);
        assert!(g.body_clearance > 0.0 && g.passes());
    }

    /// `1 - Kq < 0.5` is invisible to the production curvature (its denominator is
    /// floored at 0.5, so the envelope sees a smaller curvature), but G rejects it.
    #[test]
    fn denominator_below_half_is_hidden_by_the_floor_but_rejected() {
        let fx = Fx::new();
        let ctx = fx.ctx();
        let s = fx.max_curvature_station();
        let k = fx.trajectory.curvature_at(s);
        assert!(k.abs() > 0.005, "needs a real corner, k = {k}");
        // Inside the corner: 1 - k q = 0.3.
        let q = 0.7 / k;
        let g = point_gates(&ctx, 5.0, s, q, 0.0, 0.0);
        assert!((g.denominator - 0.3).abs() < 1e-12);
        assert!(!g.passes());
        // With the floor the production curvature is k / 0.5, which the low-speed
        // envelope accepts; the unfloored value is k / 0.3 > k / 0.5.
        assert!(
            g.envelope_ratio <= 1.0,
            "floored curvature passes the envelope at v = 5"
        );
        let floored = k / (1.0f64 - k * q).max(0.5);
        let unfloored = k / (1.0 - k * q);
        assert!(floored.abs() < unfloored.abs());
        // Through a real path: a hold offset deep inside the corner fails on the denominator.
        let hold = OffsetPath {
            start_s: s,
            start_offset: q,
            target: q,
            l_trans: 20.0,
        };
        let r = check_geometry(&ctx, 5.0, &LateralPath::Offset(hold), s, 20.0);
        assert!(!r.pass && !r.denominator_ok && r.min_denominator < 0.5);
        // Production kappa_path equals the floored formula (no unfloored value leaks in).
        let kp = LateralPath::Offset(hold).kappa_path(&fx.track, &fx.trajectory, s);
        assert_eq!(kp.to_bits(), floored.to_bits());
    }

    #[test]
    fn check_geometry_reports_each_failing_gate_and_non_finite_input() {
        let fx = Fx::new();
        let ctx = fx.ctx();
        let start = 40.0 + fx.track.start_finish_s();
        let good = LateralPath::Offset(fx.outward(start, -1.0, 20.0));
        let len = good.span() + PROBE_M;
        let r = check_geometry(&ctx, 20.0, &good, start, len);
        assert!(r.pass && r.points > 10, "{r:?}");
        // Speed that the envelope cannot hold through the ease.
        let fast = check_geometry(&ctx, 140.0, &good, start, len);
        assert!(!fast.pass && !fast.envelope_ok && fast.max_envelope_ratio > 1.0);
        // A short, steep ease violates the heading limit only.
        let steep = LateralPath::Offset(OffsetPath {
            start_s: start,
            start_offset: 0.0,
            target: -3.0,
            l_trans: 20.0,
        });
        let r = check_geometry(&ctx, 5.0, &steep, start, 25.0);
        assert!(!r.pass && !r.heading_ok && r.denominator_ok && r.max_heading_add > 0.15);
        // Offset past the limit fails the body gate only.
        let (right, _) = fx.corridor.limit_bounds(start);
        let out = right - fx.trajectory.t_at(start) - 0.5;
        let hold = LateralPath::Offset(OffsetPath {
            start_s: start,
            start_offset: out,
            target: out,
            l_trans: 20.0,
        });
        let r = check_geometry(&ctx, 5.0, &hold, start, 20.0);
        assert!(!r.pass && !r.body_ok && r.denominator_ok && r.heading_ok && r.envelope_ok);
        // Non-finite input fails closed.
        let bad = LateralPath::Offset(OffsetPath {
            start_s: start,
            start_offset: 0.0,
            target: f64::NAN,
            l_trans: 30.0,
        });
        assert!(!check_geometry(&ctx, 20.0, &bad, start, 35.0).pass);
        assert!(!check_geometry(&ctx, f64::NAN, &good, start, len).pass);
        assert!(!check_geometry(&ctx, 20.0, &good, start, f64::INFINITY).pass);
    }

    /// The production context carries the track's frame and section knots on top of
    /// the corridor stations, so crossed knots become samples; adding samples can only
    /// tighten a verdict, never relax it.
    #[test]
    fn track_knots_extend_the_sample_set_and_only_tighten_the_gate() {
        let fx = Fx::new();
        let plain = fx.ctx();
        let knotted = GeometryCtx::with_track_knots(
            &fx.track,
            &fx.corridor,
            &fx.trajectory,
            &fx.envelope,
            fx.length,
            fx.width,
            STEP_M,
        );
        // Frame knots (0.5 m) and corridor knots are all present.
        let knots = fx.track.geometry_knots();
        for k in &knots {
            let w = fx.track.wrap_s(*k);
            assert!(knotted.knots.binary_search_by(|x| x.total_cmp(&w)).is_ok());
        }
        assert!(knotted.knots.len() > plain.knots.len());
        let start = fx.track.length() - 20.0; // across the seam
        let p = LateralPath::Offset(fx.outward(start, 1.0, 30.0));
        let len = p.span() + PROBE_M;
        let a = knotted.sample_distances(&p, fx.track.wrap_s(start), len);
        let b = plain.sample_distances(&p, fx.track.wrap_s(start), len);
        assert!(b.iter().all(|d| a.iter().any(|x| (x - d).abs() < 1e-9)));
        assert!(a.len() as f64 >= len / Track::FRAME_SPACING_M);
        // Every road-geometry knot inside the interval is a sample, across the seam too.
        let lap = fx.track.length();
        let from = fx.track.wrap_s(start);
        let mut crossed = 0;
        for k in &knots {
            let d = (k - from).rem_euclid(lap);
            if d <= len {
                crossed += 1;
                assert!(a.iter().any(|x| (x - d).abs() < 1e-6), "knot at {d}");
            }
        }
        assert!(crossed as f64 >= len / Track::FRAME_SPACING_M - 1.0);
        for k in 0..28 {
            let st = k as f64 * (fx.track.length() / 28.0) + 3.7;
            for side in [-1.0, 1.0] {
                let p = LateralPath::Offset(fx.outward(st, side, 35.0));
                let len = p.span() + PROBE_M;
                let with = check_geometry(&knotted, 35.0, &p, st, len);
                let without = check_geometry(&plain, 35.0, &p, st, len);
                assert!(with.points > without.points);
                assert!(!with.pass || without.pass, "knots cannot relax a verdict");
                assert!(with.min_denominator <= without.min_denominator);
                assert!(with.max_heading_add >= without.max_heading_add);
                assert!(with.max_envelope_ratio >= without.max_envelope_ratio);
                assert!(with.min_body_clearance <= without.min_body_clearance);
            }
        }
    }

    #[test]
    fn sample_set_has_ends_grid_knots_and_extrema() {
        let fx = Fx::new();
        let ctx = fx.ctx();
        let start = fx.track.length() - 30.0; // the interval crosses the seam
        let length = 83.0;
        let p = OffsetPath {
            start_s: start,
            start_offset: 0.0,
            target: 2.0,
            l_trans: 78.0,
        };
        let lp = LateralPath::Offset(p);
        let d = ctx.sample_distances(&lp, start, length);
        assert!(d.windows(2).all(|w| w[0] < w[1]), "sorted and unique");
        assert_eq!((d[0], *d.last().unwrap()), (0.0, length));
        for g in (0..17).map(|i| i as f64 * 5.0) {
            assert!(d.contains(&g), "grid point {g}");
        }
        // A crossed corridor station (wrapped across the seam).
        let step = fx.track.length() / (fx.track.length() / STEP_M).ceil();
        let first = (start / step).ceil() * step;
        assert!(d.iter().any(|x| (x - (first - start)).abs() < 1e-9));
        // Extrema of the quintic ease: u = 0.5 and (3 -+ sqrt 3) / 6.
        let r = 3.0_f64.sqrt();
        for u in [0.5, (3.0 - r) / 6.0, (3.0 + r) / 6.0] {
            assert!(
                d.iter().any(|x| (x - u * 78.0).abs() < 1e-9),
                "extremum u={u}"
            );
        }
        // Extra knots supplied by the caller are included.
        let extra = [fx.track.wrap_s(start + 17.123)];
        let ctx2 = GeometryCtx::new(
            &fx.track,
            &fx.corridor,
            &fx.trajectory,
            &fx.envelope,
            fx.length,
            fx.width,
            STEP_M,
            &extra,
        );
        let d2 = ctx2.sample_distances(&lp, start, length);
        assert!(d2.iter().any(|x| (x - 17.123).abs() < 1e-9));
        // Distances are relative to the interval start even when the path started earlier.
        let later = fx.track.wrap_s(start + 20.0);
        let d3 = ctx.sample_distances(&lp, later, 30.0);
        assert!(d3.iter().any(|x| (x - (0.5 * 78.0 - 20.0)).abs() < 1e-9));
    }

    /// The stationary points found for an R5B settling really are where the slope
    /// and curvature peak, so sampling them captures the gate maxima.
    #[test]
    fn settling_critical_fractions_capture_the_extrema() {
        let mut checked = 0;
        for (y, d, e, end, h) in [
            (0.0, 0.03, 0.001, 1.5, 60.0),
            (-1.0, -0.05, 0.0004, -2.9, 90.0),
            (2.0, 0.02, -0.0008, 3.4, 45.0),
            (0.3, 0.1, 0.0, 1.0, 30.0),
        ] {
            let side = if d > 0.0 { 1.0 } else { -1.0 };
            let r = R5b::build(0.0, y, d, e, end, h, side, f64::MAX);
            if r.outcome != R5bOutcome::Pass {
                continue;
            }
            checked += 1;
            let sp = SettlingPath::new(0.0, r).unwrap();
            let crit = sp.critical_fractions();
            let grid_max = |pick: fn((f64, f64, f64)) -> f64| {
                (0..=20_000)
                    .map(|i| pick(r.eval_u(i as f64 / 20_000.0)).abs())
                    .fold(0.0, f64::max)
            };
            let crit_max = |pick: fn((f64, f64, f64)) -> f64| {
                crit.iter()
                    .chain([0.0, 1.0].iter())
                    .map(|u| pick(r.eval_u(*u)).abs())
                    .fold(0.0, f64::max)
            };
            let (a, b) = (grid_max(|t| t.1), crit_max(|t| t.1));
            assert!(b >= a * (1.0 - 1e-9), "slope max {a} vs critical {b}");
            let (a, b) = (grid_max(|t| t.2), crit_max(|t| t.2));
            assert!(b >= a * (1.0 - 1e-9), "curvature max {a} vs critical {b}");
        }
        assert!(checked >= 3, "checked = {checked}");
    }

    #[test]
    fn held_column_preserves_the_approach_and_can_still_return_to_zero() {
        let fx = Fx::new();
        let mut lane = LanePath::new(
            &fx.track,
            &fx.trajectory,
            &fx.corridor,
            0.0,
            2.117,
            1.0,
            GridLane::Paired,
        );
        let before = lane;
        let first = 392.32;
        let length = 136.0;
        let held_t = -2.18;
        lane.extend_column(first, length, held_t, 800.0, &fx.track, &fx.corridor);
        assert!(lane.extended);
        assert!(lane.merge.is_none());
        for x in [0.0, 280.0, 350.0, 377.9, first] {
            assert_eq!(before.g(x), lane.g(x));
        }
        assert!((lane.lane_t(600.0) - held_t).abs() < 1e-9);
        assert_eq!(before.g(1350.0), lane.g(1350.0));
        let x = 700.0;
        let at = lane.eval(&fx.track, x);
        lane.merge = Some(LaneMerge {
            x_m: x,
            l_m: length,
            target: 0.0,
        });
        assert_eq!(at, lane.eval(&fx.track, x));
        assert_eq!((0.0, 0.0, 0.0), lane.eval(&fx.track, x + length));
    }

    #[test]
    fn centre_pairs_keep_their_slot_then_merge_without_a_row_dependent_bias() {
        let fx = Fx::new();
        for side in [-2.117, 2.117] {
            let row = |behind: f64| LanePath::new(
                &fx.track, &fx.trajectory, &fx.corridor,
                fx.track.wrap_s(-behind), side, 1.0, GridLane::CentrePaired,
            );
            let (front, back) = (row(10.0), row(150.0));
            for s in [0.0, 100.0, 270.0] {
                assert!((front.lane_t(s + 10.0) - side).abs() < 1e-8);
                assert!((back.lane_t(s + 150.0) - side).abs() < 1e-8);
            }
            for s in [310.0, 400.0, 500.0, 840.0] {
                assert!((front.lane_t(s + 10.0) - back.lane_t(s + 150.0)).abs() < 1e-8);
            }
        }
    }

    /// APP1 S10: the lane follows the line as one of a pair: the pair separation is kept where
    /// the line runs to an edge (centre clamped), the lane stays inside the limits, it follows the
    /// line through curves, and `dt1` matches finite differences of `dt`.
    #[test]
    fn t_lane_follows_the_line_as_a_pair() {
        let fx = Fx::new();
        let s0 = fx.track.wrap_s(fx.track.length() - 150.0);
        let t_ref0 = fx.trajectory.t_at(s0);
        let hw = 1.0;
        let a = LanePath::new(&fx.track, &fx.trajectory, &fx.corridor, s0, t_ref0 + 2.117, hw, GridLane::Reference);
        let b = LanePath::new(&fx.track, &fx.trajectory, &fx.corridor, s0, t_ref0 - 2.117, hw, GridLane::Reference);
        let (la, lb) = (LateralPath::Lane(a), LateralPath::Lane(b));
        let mut clamped_somewhere = false;
        for k in 0..390 {
            let x = 2.5 + 5.0 * k as f64;
            let s = fx.track.wrap_s(s0 + x);
            let t_ref = fx.trajectory.t_at(s);
            let (ta, tb) = (t_ref + la.dt(&fx.track, s), t_ref + lb.dt(&fx.track, s));
            let (r, l) = fx.corridor.limit_bounds(s);
            // 0.05 m: Catmull-Rom overshoot between clamped 5 m samples.
            assert!(ta <= l - hw - 0.3 + 0.05 && tb >= r + hw + 0.3 - 0.05, "inside limits at {s}: ta {ta} tb {tb} r {r} l {l} tref {t_ref}");
            if (ta - tb - 2.0 * 2.117).abs() < 0.05 {
                if (ta + tb) * 0.5 - t_ref > 0.5 || t_ref - (ta + tb) * 0.5 > 0.5 {
                    clamped_somewhere = true;
                }
            }
            let h = 0.05;
            let d1 = (la.dt(&fx.track, s + h) - la.dt(&fx.track, s - h)) / (2.0 * h);
            assert!((d1 - la.dt1(&fx.track, s)).abs() < 1e-3, "dt1 at {s}");
        }
        assert!(clamped_somewhere, "the centre is clamped somewhere with the pair kept apart");
        assert!((t_ref0 + la.dt(&fx.track, s0) - (t_ref0 + 2.117)).abs() < 1e-9, "starts at the slot");
        // Beyond the window the offset holds its last value.
        let far = fx.track.wrap_s(s0 + 2100.0);
        assert_eq!(la.dt1(&fx.track, far), 0.0);
    }

    /// APP1 S5: a merge eases from the lane onto the target offset, continuous in value and
    /// slope at its start, and ends exactly on the target (then the lane is complete).
    #[test]
    fn analytically_settled_lane_tail_belongs_to_the_actual_published_reference() {
        let fx=Fx::new();let s0=100.;let tr=&fx.track;let rat=&fx.trajectory;
        let mut a=LanePath::new(tr,rat,&fx.corridor,s0,2.,1.,GridLane::Reference);
        for target in [0.0,0.5,-1.5] {
            // Both the immediate join and deferred join end before the last sampled knot.
            // Beyond the physical endpoint the plan, execution and proposed
            // evaluator read the same path object (not a fabricated zero).
            for after in [680.,708.]{
                a.merge=Some(LaneMerge{x_m:after,l_m:180.,target});let path=LateralPath::Lane(a);
                for x in [after+180.,1900.,2000.,2100.,2700.]{
                    let s=tr.wrap_s(s0+x);let k=rat.curvature_at(s);
                    assert!(a.is_complete(tr,s));
                    assert_eq!(path.dt(tr,s),target);
                    assert_eq!(path.dt1(tr,s),0.);
                    assert_eq!(path.dt2(tr,s),0.);
                    assert_eq!(rat.t_at(s)+path.dt(tr,s),rat.t_at(s)+target);
                    assert_eq!(rat.heading_offset_at(s)+path.dt1(tr,s).atan(),rat.heading_offset_at(s));
                    assert_eq!(path.kappa_path(tr,rat,s),k/(1.-k*target).max(0.5));
                }
            }
        }
    }
    #[test]
    fn t_lane_merge_is_c1_and_ends_on_target() {
        let fx = Fx::new();
        let s0 = 100.0;
        let mut lp = LanePath::new(&fx.track, &fx.trajectory, &fx.corridor, s0, 2.0, 1.0, GridLane::Reference);
        let before = LateralPath::Lane(lp);
        let x_m = 200.0;
        lp.merge = Some(LaneMerge { x_m, l_m: 120.0, target: 0.5 });
        let merged = LateralPath::Lane(lp);
        let sm = s0 + x_m;
        for d in [-30.0, -1.0, 0.0] {
            let s = sm + d;
            assert_eq!(before.dt(&fx.track, s), merged.dt(&fx.track, s));
        }
        let e = 0.01;
        assert!((merged.dt1(&fx.track, sm + e) - before.dt1(&fx.track, sm + e)).abs() < 1e-3);
        assert!(!merged.is_complete(&fx.track, sm + 119.0));
        assert!(merged.is_complete(&fx.track, sm + 120.0));
        assert!((merged.dt(&fx.track, sm + 120.0) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn paired_endpoint_preserves_position_heading_and_curvature_across_grid_wrap() {
        let fx = Fx::new();
        let s0 = fx.track.length() - 64.0;
        let mut lane = LanePath::new(
            &fx.track, &fx.trajectory, &fx.corridor, s0, 2.0, 1.0, GridLane::CentrePaired,
        );
        assert!(lane.completed_offset().is_none());
        for target in [2.8, -2.8, 0.0] {
            lane.merge = Some(LaneMerge { x_m: 460.0, l_m: 132.0, target });
            if target == 0.0 {
                assert!(lane.completed_offset().is_none());
                continue;
            }
            let end = 528.0;
            let old = LateralPath::Lane(lane);
            let new = LateralPath::Offset(lane.completed_offset().unwrap());
            assert!(old.is_complete(&fx.track, end));
            assert!(new.is_complete(&fx.track, end));
            assert_eq!(old.dt(&fx.track, end), new.dt(&fx.track, end));
            assert_eq!(old.dt1(&fx.track, end), new.dt1(&fx.track, end));
            assert_eq!(old.dt2(&fx.track, end), new.dt2(&fx.track, end));
        }
    }
}

#[cfg(test)]
mod continuation_tests{
 use super::*;
 fn fixture()->LanePath{
  let mut r=[0.;LANE_SAMPLES];let mut g=r;
  for(i,v)in r.iter_mut().enumerate(){*v=0.015*i as f64;g[i]=2.-0.01*i as f64;}
  LanePath{continuation:None,s0:0.,t_lane:2.,length:4000.,lapped:false,paired_start:true,extended:false,samples:r,gs:g,merge:Some(LaneMerge{x_m:3.,l_m:85.,target:0.})}
 }
 #[test]fn splice_preserves_old_prefix_value_slope_curvature_and_smooth_end(){
   let p=fixture();let mut q=p;let start=37.5;
   assert!(q.restart_route(start,27.,3.25,100.25,44.));
   for x in [0.,4.,16.23,start]{assert_eq!(p.local_curve(x),q.local_curve(x));}
   for x in [start,start+27.,100.25,144.25]{
     let eps=1e-6;let a=q.local_curve(x-eps);let b=q.local_curve(x+eps);
     assert!((a.0-b.0).abs()<1e-6 && (a.1-b.1).abs()<1e-6 && (a.2-b.2).abs()<1e-6);
   }
   assert_eq!(q.local_curve(155.),(0.,0.,0.));assert!(!q.restart_route(50.,1.,2.,60.,3.));
 }
 #[test]fn wrong_route_or_higher_duty_is_not_an_atomic_publication(){
   let p=fixture();let mut q=p;assert!(q.restart_route(36.5,21.,3.,100.,22.));
   assert!(!crate::planner::joint_authorized(PathOwner::Scenario,PathOwner::Scenario,&p,&q,true));
   assert!(!crate::planner::joint_authorized(PathOwner::Avoidance,PathOwner::Scenario,&p,&p,true));
   assert!(!crate::planner::joint_authorized(PathOwner::Scenario,PathOwner::Scenario,&p,&p,false));
   assert!(crate::planner::joint_authorized(PathOwner::Scenario,PathOwner::Scenario,&p,&p,true));
 }
}
