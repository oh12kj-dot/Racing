//! The low-speed pass by eye (`docs/stopped-car-on-track.md`, Amendment 1, A1.3): a car that
//! cannot take the Planner's offset pass goes round a standing flagged car in the track frame,
//! the way the pit lane bypass does (`pit.rs`, procedure 7.4), at a speed its steering allows.
//!
//! Reached only with a hazard flag in the observation. Without one the machine is idle and
//! returns `None`.

use super::{flagged, A_STAND, V_EYE};
use crate::decision::{candidate_geom, lateral_overlap, HazardContext, OTHER_CARS_REAR_M};
use crate::interaction::{bumper_gap, PathCtx};
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use sim_math::{wrap_angle, DetMath};
use sim_track::Track;
use sim_vehicle::VehicleParams;

/// Trigger: the latched car stands slower than this [m/s].
const EYE_STANDING_MPS: f64 = 0.5;
/// Trigger: the ego is at most this much faster than [`V_EYE`] [m/s].
const EYE_ENTRY_SLACK_MPS: f64 = 1.0;
/// Trigger range: the bumper gap is at most this [m].
pub(crate) const D_EYE: f64 = 25.0;
/// Lateral margin to the standing car [m].
pub(crate) const EYE_MARGIN_M: f64 = 0.6;
/// Beside it: this lateral clearance beyond the half widths [m].
pub(crate) const EYE_BESIDE_M: f64 = 0.25;
/// The pass ends this far past the standing car, beyond the half lengths [m].
pub(crate) const EYE_CLEAR_M: f64 = 2.0;
/// Until beside, the speed plans to stop this far before the car [m].
const EYE_STOP_GAP_M: f64 = 1.0;
/// The aim keeps the body this far inside the track limit [m].
pub(crate) const EYE_LIMIT_MARGIN_M: f64 = 0.3;
/// A car behind rejects a side only if it closes on the ego by at least this much [m/s] (A1.1).
pub(crate) const REAR_CLOSING_MPS: f64 = 1.0;
/// The tracker's lateral acceleration budget [m/s^2].
const A_LAT_EYE: f64 = 6.0;
/// Tracker look-ahead: `max(MIN, v * TIME)` (the pit bay tracker's values).
const AIM_MIN_M: f64 = 4.0;
const AIM_TIME_S: f64 = 0.6;
/// Hand-back to the Planner (the pit's `HANDBACK_*`): within this of the line [m] ...
const HANDBACK_DT_M: f64 = 0.4;
/// ... and this of its tangent [rad] ...
const HANDBACK_PSI_RAD: f64 = 0.07;
/// ... for this long [ticks].
const HANDBACK_TICKS: u32 = 15;
/// The way back caps the speed at `V_EYE` for this long, then sets no cap of its own [ticks]
/// (A4.2: 10 s).
pub(crate) const BACK_CRAWL_TICKS: u32 = 600;
/// The way back to the line asks for at most this heading change per look-ahead [rad] (A2.4; the
/// heading of the retiring car's reachability, `REACH_HEADING_RAD`).
pub(crate) const PSI_BACK_RAD: f64 = 0.15;

/// The tracker's look-ahead distance at speed `v` [m].
pub(crate) fn look_ahead_m(v: f64) -> f64 {
    AIM_MIN_M.max(v.max(0.0) * AIM_TIME_S)
}

/// The track-frame tracker (A1.3): pure pursuit to a lateral position with the centreline
/// curvature as feed-forward. It never touches the Planner; the Driver applies its steering
/// command after the Controller, like the pit bay tracker.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EyeSteer {
    /// `wheelbase / max_steer_angle`: the normalised steering for a curvature (`steer = -gain * kappa`).
    gain: f64,
}

impl EyeSteer {
    pub(crate) fn new(params: &VehicleParams) -> EyeSteer {
        EyeSteer {
            gain: params.dimensions.wheelbase / params.steering.max_steer_angle,
        }
    }

    /// The curvature command [1/m] (left positive): `kappa_c / (1 - kappa_c t)` plus the
    /// pursuit correction `2 sin(alpha) / ahead`, clamped to `A_LAT_EYE / max(v, 1)^2`.
    /// `t` is the ego's lateral position, `psi` its yaw from the centreline tangent.
    pub(crate) fn curvature(aim_t: f64, kappa_c: f64, t: f64, v: f64, psi: f64) -> f64 {
        let ahead = look_ahead_m(v);
        let alpha = wrap_angle((aim_t - t).datan2(ahead) - psi);
        let v1 = v.max(1.0);
        let limit = A_LAT_EYE / (v1 * v1);
        let correction = (2.0 * alpha.dsin() / ahead).clamp(-limit, limit);
        kappa_c / (1.0 - kappa_c * t) + correction
    }

    /// The normalised steering command that pursues `aim_t`.
    pub(crate) fn steer(&self, aim_t: f64, kappa_c: f64, t: f64, v: f64, psi: f64) -> f64 {
        (-self.gain * Self::curvature(aim_t, kappa_c, t, v, psi)).clamp(-1.0, 1.0)
    }
}

/// What the pass asks of the Driver this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EyeCmd {
    /// The flagged car being passed (excluded from `assess`), `None` on the way back to the line.
    pub id: Option<u32>,
    /// The speed cap [m/s]; `None` on a way back longer than `BACK_CRAWL_TICKS` (A4.2).
    pub cap: Option<f64>,
    /// The lateral position to pursue [m].
    pub aim_t: f64,
    pub escape_steer: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
struct EyeLatch {
    id: u32,
    /// Target position, fixed at the latch [m].
    target: f64,
}

/// The pass state machine of one car.
#[derive(Clone, Debug, Default)]
pub(crate) struct EyePass {
    latch: Option<EyeLatch>,
    /// Past the car and steering back to the line until the hand-back test holds.
    back: bool,
    converged_ticks: u32,
    /// Ticks spent on the way back (A4.2).
    back_ticks: u32,
    escape: Option<CrawlEscape>,
    attempted: Option<u32>,
    peel_origin: Option<f64>,
    standing_ticks: u8,
    standing_sample:Option<u64>,
    next_escape_probe:u64,

}

/// The track-limit bounds of a body of half width `hw` at station `s` [m].
pub(crate) fn body_bounds(ctx: &HazardContext<'_>, s: f64) -> (f64, f64) {
    let (r, l) = ctx.corridor.limit_bounds(ctx.track.wrap_s(s));
    (
        r + ctx.ego_half_width + EYE_LIMIT_MARGIN_M,
        l - ctx.ego_half_width - EYE_LIMIT_MARGIN_M,
    )
}

/// The track-limit bounds of the ego body at station `s` for the yaw `psi` to the track (A2.4):
/// the half width is the yaw-projected one, `hl |sin psi| + hw |cos psi|`.
pub(crate) fn body_bounds_yawed(ctx: &HazardContext<'_>, s: f64, psi: f64) -> (f64, f64) {
    let (_, hw) = projected_half_extents(ctx.ego_half_length, ctx.ego_half_width, psi);
    let (r, l) = ctx.corridor.limit_bounds(ctx.track.wrap_s(s));
    (r + hw + EYE_LIMIT_MARGIN_M, l - hw - EYE_LIMIT_MARGIN_M)
}

/// The aim of the way back (A2.4): toward the line `a` ahead (the tracker's look-ahead), but no
/// more than `a tan(PSI_BACK_RAD)` from the current position `t`.
pub(crate) fn back_aim(t: f64, t_line_ahead: f64, a: f64) -> f64 {
    let step = a * PSI_BACK_RAD.dtan();
    t + (t_line_ahead - t).clamp(-step, step)
}

/// A car on the line side is given way to while it overlaps the ego in station or is behind it by
/// at most this bumper gap [m] (A3.4; at least `D0 + V_EYE tau`).
pub(crate) const D_GIVE_M: f64 = 5.0;
/// The returning car keeps this lateral clearance beyond the half widths to the car it gives way to [m].
pub(crate) const GIVE_MARGIN_M: f64 = 0.5;

/// A3.4: the car coming back gives way. `aim` is the (clamped) A2.4 way-back aim, `t` the ego's
/// position. For every running unflagged car `o` inside the limits, with `ds_o` in
/// `[-(hl_sum + D_GIVE_M), +hl_sum]` and on the line side of the ego (`sign(t_o - t) = sign(aim - t)`),
/// the aim goes only as far toward the line as keeps `|aim - t_o| >= hw_ego + hw_o_proj + 0.5 m`,
/// and never back past `t`: a car already nearer than that holds its lane (`aim = t`).
pub(crate) fn give_way_aim(
    aim: f64,
    t: f64,
    perceived_s: f64,
    ctx: &HazardContext<'_>,
    view: &TrafficView,
) -> f64 {
    let dir = aim - t;
    if dir == 0.0 {
        return aim;
    }
    let mut aim = aim;
    for o in view.relative_cars(ctx.track) {
        if flagged(ctx.hazards, o.id) {
            continue;
        }
        let hl_sum = ctx.ego_half_length + o.half_length;
        if !(-(hl_sum + D_GIVE_M)..=hl_sum).contains(&o.ds) {
            continue;
        }
        let (r, l) = ctx
            .corridor
            .limit_bounds(ctx.track.wrap_s(perceived_s + o.ds));
        if !(r <= o.t && o.t <= l) || (o.t - t) * dir <= 0.0 {
            continue;
        }
        let (_, hw_o) = projected_half_extents(o.half_length, o.half_width, o.yaw_rel);
        let keep = ctx.ego_half_width + hw_o + GIVE_MARGIN_M;
        aim = if dir > 0.0 {
            aim.min(o.t - keep).max(t)
        } else {
            aim.max(o.t + keep).min(t)
        };
    }
    aim
}

/// A1.1: whether another car (not `except`) blocks a lateral target `target_t` from behind or
/// alongside. A car alongside (`|ds| <= hl_sum`) blocks a target it overlaps; a car behind
/// (`-OTHER_CARS_REAR_M <= ds < -hl_sum`) blocks it only if it closes on the ego by at least
/// [`REAR_CLOSING_MPS`]; a car ahead is not checked.
pub(crate) fn rear_blocked(
    target_t: f64,
    except: u32,
    perceived_s: f64,
    v_self: f64,
    ctx: &HazardContext<'_>,
    view: &TrafficView,
) -> bool {
    for other in view.relative_cars(ctx.track) {
        let hl_sum = ctx.ego_half_length + other.half_length;
        if other.id == except
            || !(-OTHER_CARS_REAR_M..=hl_sum).contains(&other.ds)
        {
            continue;
        }
        if other.ds < -hl_sum && other.s_dot - v_self < REAR_CLOSING_MPS {
            continue;
        }
        let og = candidate_geom(&other, perceived_s, v_self, ctx);
        if lateral_overlap(&other, &og, ctx.ego_half_width, target_t, 0.0) {
            return true;
        }
    }
    false
}

// Use what the driver sees: a stopped obstacle can be broadside, so
// its length contributes to lateral occupancy alongside the race line.
fn standing_body(c: &PerceivedCar) -> (f64, f64) {
    projected_half_extents(c.half_length, c.half_width, c.yaw_rel)
}

/// A1.3 side and target for standing car `c`: the side with more room at the car's station
/// (room = distance from `c.t +- away` to that limit), the other if the roomier one is not
/// feasible. Feasible: `c.t +- away` within the body bounds at the car and the target (the
/// ego's own `t` kept when it is already clear) passes the A1.1 rear check. Fixed by the hazard
/// alone, so every follower of one hazard takes the same side.
pub(crate) fn choose_side(
    c: &PerceivedCar,
    perceived: &PerceivedSelf,
    v_self: f64,
    ctx: &HazardContext<'_>,
    view: &TrafficView,
) -> Option<f64> {
    let away = ctx.ego_half_width + standing_body(c).1 + EYE_MARGIN_M;
    let s_c = ctx.track.wrap_s(perceived.s + c.ds);
    let (r, l) = ctx.corridor.limit_bounds(s_c);
    let (lo, hi) = body_bounds(ctx, s_c);
    let left_t = c.t + away;
    let right_t = c.t - away;
    let room_left = l - left_t;
    let room_right = right_t - r;
    let order: [bool; 2] = if room_left >= room_right {
        [true, false]
    } else {
        [false, true]
    };
    for left in order {
        let side_t = if left { left_t } else { right_t };
        if !(lo <= side_t && side_t <= hi) {
            continue;
        }
        let target = if left {
            perceived.t.max(side_t)
        } else {
            perceived.t.min(side_t)
        };
        if rear_blocked(target, c.id, perceived.s, v_self, ctx, view) {
            continue;
        }
        return Some(target);
    }
    None
}

impl EyePass {
    /// Forgets everything (no flag in the observation).
    pub(crate) fn reset(&mut self) {
        *self = EyePass::default();
    }

    /// 0 idle, 1 latched on a flagged car, 2 way back to the line (read-only telemetry).
    pub(crate) fn phase(&self) -> u8 {
        if self.latch.is_some() {
            1
        } else if self.back {
            2
        } else {
            0
        }
    }

    /// Latches on car `id` with the target `target` (tests).
    #[cfg(test)]
    pub(crate) fn latch_for_test(&mut self, id: u32, target: f64) {
        self.latch = Some(EyeLatch { id, target });
    }

    /// Whether the pass owns the steering.
    #[cfg(test)]
    pub(crate) fn active(&self) -> bool {
        self.latch.is_some() || self.back
    }

    /// One tick. `perceived` is the delayed self (decisions), `steady` the short-delay state
    /// the tracker and the hand-back read. `None` when the pass does not own the car.
    pub(crate) fn step(
        &mut self,
        view: &TrafficView,
        perceived: &PerceivedSelf,
        steady: &PerceivedSelf,
        entry_path: &PathCtx<'_>,
        ctx: &HazardContext<'_>,
        steering: &EyeSteer,
        fresh: bool,
        pit_allows: bool,
    ) -> Option<EyeCmd> {
        let v_self = perceived.speed.max(0.0);
        // Release: past the car (plus the clearance), or it is no longer flagged or seen.
        if let Some(l) = self.latch {
            let keep = view.car(l.id, ctx.track).is_some_and(|c| {
                flagged(ctx.hazards, c.id)
                    && c.ds >= -(ctx.ego_half_length + c.half_length + EYE_CLEAR_M)
            });
            if !keep {
                self.latch = None;
                self.escape = None;
                self.attempted = None;
                self.peel_origin = None;
                self.standing_ticks = 0;
                self.standing_sample=None;
                self.next_escape_probe=0;
                self.back = true;
                self.converged_ticks = 0;
                self.back_ticks = 0;
            }
        }
        // Trigger: no waiting time.
        if self.latch.is_none() && v_self <= V_EYE + EYE_ENTRY_SLACK_MPS {
            let mut chosen: Option<PerceivedCar> = None;
            for c in view.relative_cars(ctx.track) {
                let g = bumper_gap(&c, ctx.ego_half_length);
                if !flagged(ctx.hazards, c.id)
                    || c.s_dot.abs() >= EYE_STANDING_MPS
                    || !(g > 0.0 && g <= D_EYE)
                {
                    continue;
                }
                let (in_path, overlapping) = entry_path.relation(&c);
                if (in_path || overlapping) && chosen.is_none_or(|b| c.ds < b.ds) {
                    chosen = Some(c);
                }
            }
            if let Some(c) = chosen {
                if let Some(target) = choose_side(&c, perceived, v_self, ctx, view) {
                    self.latch = Some(EyeLatch { id: c.id, target });
                    self.back = false;
                    self.converged_ticks = 0;
                }
            }
        }
        let s = ctx.track.wrap_s(steady.s);
        // The yaw of the ego to the track, for the yawed footprint of the aim clamp (A2.4).
        let psi = wrap_angle(steady.heading_error + ctx.trajectory.heading_offset_at(s));
        if let Some(l) = self.latch {
            let c = view.car(l.id, ctx.track)?;
            let (lo, hi) = body_bounds_yawed(ctx, s, psi);
            let aim_t = l.target.max(lo).min(hi);
            let (hl, hw) = standing_body(&c);
            let (_, body_hw) = projected_half_extents(ctx.ego_half_length, ctx.ego_half_width, psi);
            let beside = (perceived.t - c.t).abs() >= body_hw + hw + EYE_BESIDE_M;
            let mut cap = V_EYE;
            if !beside {
                let g = c.ds - ctx.ego_half_length - hl;
                cap = cap.min((2.0 * A_STAND * (g - EYE_STOP_GAP_M).max(0.0)).sqrt());
            }
            let mut escape_steer=None;
            if !pit_allows { self.escape=None; }
            let stamp=view.snapshot().sample_tick();
            let now=view.snapshot().now_tick();
            let standing=pit_allows && fresh && stamp.is_some() && c.s_dot.abs()<=0.35 && c.t_dot.abs()<=0.25;
            if standing {
                if self.standing_sample!=stamp {
                    let contiguous=self.standing_sample.zip(stamp).is_some_and(|(a,b)|a+1==b);
                    self.standing_ticks=if contiguous {self.standing_ticks.saturating_add(1)}else{1};
                    self.standing_sample=stamp;
                }
            } else {
                self.standing_ticks=0;
                self.standing_sample=None;
            }
            // At most one full scan per 30 frames per eligible car. The
            // active fallback below is reconsidered every frame; it owns
            // only its short stopping tube, never the controller's safety cap.
            let new_obstacle = self.attempted != Some(l.id);
            let advanced_peel = self.peel_origin.is_some_and(|start| {
                ctx.track.signed_delta_s(start,s) >= 0.30
            });
            if self.escape.is_none() && self.standing_ticks>=24 && steady.speed.abs()<=0.18
                && cap<=0.10 && (new_obstacle || advanced_peel) && now>=self.next_escape_probe {
                self.next_escape_probe=now.saturating_add(30);
                let end=l.target+(l.target-c.t).signum()*0.45;
                let plan=CrawlEscape::from(ctx,steady,s,psi,end);
                let confirmed = if new_obstacle && plan.reserve(ctx,view,0.,8.,steering)>0. {
                    Some((plan,false))
                } else if c.ds < -ctx.ego_half_length {
                    // An obstacle that stopped beside/behind the ego is still tracked.
                    // The original approach target can now demand an unreachable turn.
                    // Try an aligned continuation based on the delivered heading; give
                    // it no authority unless the *same* full eight-metre check succeeds.
                    let tangent=(1.-ctx.track.frame_at(s).curvature*steady.t)*psi.tan();
                    let peel=CrawlEscape::from(ctx,steady,s,psi,steady.t+2.65*tangent);
                    (peel.reserve(ctx,view,0.,8.,steering)>0.).then_some((peel,true))
                } else {
                    None
                };
                if let Some((plan,peel))=confirmed {
                    self.peel_origin=peel.then_some(s);
                    if (17_000..=20_000).contains(&now) && (230.0..260.0).contains(&s) {
                        eprintln!("CANDIDATE acquired at now={now} s={s:.4} t={:.4} psi={psi:.4}",steady.t);
                    }
                    self.escape=Some(plan);
                    self.attempted=Some(l.id);
                }
            }
            if now % 60 == 0 && (17_000..=20_000).contains(&now) && (230.0..260.0).contains(&s) && steady.speed.abs() < 1.0 {
                let end=l.target+(l.target-c.t).signum()*0.45;
                let plan=CrawlEscape::from(ctx,steady,s,psi,end);
                eprintln!("EYEPROBE now={now} s={s:.4} t={:.4} psi={psi:.5} id={} obs={:.4},{:.4},{:.3},{:.3},{:.4} beside={beside} cap={cap:.4} aim={aim_t:.4} latched={:.4} end={end:.4} standing={standing} samples={} pit={pit_allows} fresh={fresh} tried={:?} margin={:.4}",
                    steady.t,l.id,c.ds,c.t,c.s_dot,c.t_dot,c.yaw_rel,l.target,self.standing_ticks,self.attempted,plan.reserve(ctx,view,0.,8.,steering));
                for (label, end) in [("right",steady.t-0.50),("same",steady.t),("peel",steady.t+2.65*(1.-ctx.track.frame_at(s).curvature*steady.t)*psi.tan()),("left",steady.t+0.50),("ref",ctx.trajectory.t_at(ctx.track.wrap_s(s+5.0)))] {
                    let q=CrawlEscape::from(ctx,steady,s,psi,end);
                    eprintln!("EYETUBE alt={label} end={end:.3} full={:.4} prefix={:.4}",q.reserve(ctx,view,0.,8.,steering),q.reserve(ctx,view,0.,3.,steering));
                }
            }
            if let Some(plan)=self.escape {
                let x=ctx.track.signed_delta_s(plan.s,s);
                let (pt,phead,ck)=plan.reference(ctx.track,x);
                let tracking=(pt-steady.t).abs()<=0.25 && (phead-psi).abs()<=0.20;
                let moving_margin=plan.reserve(ctx,view,x,(x+2.0).min(8.0),steering);
                // Admission still requires the original consecutive stationary samples.
                // During a behind-obstacle peel, a small measured creep does not by
                // itself invalidate the path: the same swept check expands the observed
                // obstacle by its current velocity and every nearby car must clear.
                let slow_peel=self.peel_origin.is_some() && pit_allows && fresh
                    && stamp.is_some() && c.ds < 0.0 && c.s_dot.abs()<=0.50 && c.t_dot.abs()<=0.50;
                let local_safe=(standing || slow_peel) && tracking && moving_margin>0.;
                if !local_safe && (17_000..=20_000).contains(&now) && (230.0..260.0).contains(&s) {
                    eprintln!("EYEABORT now={now} s={s:.5} station_from_begin={x:.4} track={tracking} margin={moving_margin:.3} standing={standing} creep={slow_peel} cvel={:.4},{:.4} ds={:.4} lateral_error={:.4} angle_error={:.4}",c.s_dot,c.t_dot,c.ds,pt-steady.t,phead-psi);
                }
                if local_safe && x>=5.0 && beside {
                    // The old Eye state has the measured, aligned beside
                    // clearance now; retain its ordinary rear/return gates.
                    self.escape=None;
                } else if !local_safe {
                    self.escape=None;
                    cap=0.;
                } else {
                    let k=ck+1.2*(phead-psi)+1.0*(pt-steady.t);
                    escape_steer=Some((-steering.gain*k).clamp(-1.,1.));
                    cap=(3.0*(8.0-x).max(0.)).sqrt().min(1.35);
                }
            }
            return Some(EyeCmd {
                id: Some(l.id),
                cap: Some(cap),
                aim_t,
                escape_steer,
            });
        }
        if self.back {
            let t_line = ctx.trajectory.t_at(s);
            let near = (steady.t - t_line).abs() <= HANDBACK_DT_M
                && steady.heading_error.abs() <= HANDBACK_PSI_RAD;
            self.converged_ticks = if near { self.converged_ticks + 1 } else { 0 };
            if self.converged_ticks >= HANDBACK_TICKS {
                self.back = false;
                return None;
            }
            let a = look_ahead_m(steady.speed);
            let s_aim = ctx.track.wrap_s(s + a);
            // The tighter of the bounds at the ego's station and at the aim's (A2.4).
            let (lo_s, hi_s) = body_bounds_yawed(ctx, s, psi);
            let (lo_a, hi_a) = body_bounds_yawed(ctx, s_aim, psi);
            let (lo, hi) = (lo_s.max(lo_a), hi_s.min(hi_a));
            let aim_back = back_aim(steady.t, ctx.trajectory.t_at(s_aim), a)
                .max(lo)
                .min(hi);
            // A3.4: give way to the cars on the line side.
            let aim_t = give_way_aim(aim_back, steady.t, perceived.s, ctx, view)
                .max(lo)
                .min(hi);
            self.back_ticks = self.back_ticks.saturating_add(1);
            return Some(EyeCmd {
                id: None,
                cap: (self.back_ticks <= BACK_CRAWL_TICKS).then_some(V_EYE),
                aim_t,
                escape_steer: None,
            });
        }
        None
    }
}

/// The centreline curvature at station `s` [1/m] (left positive).
pub(crate) fn centreline_curvature(track: &Track, s: f64) -> f64 {
    track.frame_at(track.wrap_s(s)).curvature
}

// Experiment: one locally held, stop-capable path instead of deleting
// a longitudinal cap while still aiming at an unrelated lateral point.
#[derive(Clone,Copy,Debug)]
struct CrawlEscape { s:f64,t:f64,m:f64,c3:f64,c4:f64,c5:f64 }
impl CrawlEscape {
    fn from(ctx:&HazardContext<'_>,steady:&PerceivedSelf,s:f64,psi:f64,end:f64)->Self {
        let d=end-steady.t;
        let m=5.*(1.-ctx.track.frame_at(s).curvature*steady.t)*psi.tan();
        Self{s,t:steady.t,m,c3:10.*d-6.*m,c4:-15.*d+8.*m,c5:6.*d-3.*m}
    }
    fn position(self,x:f64)->(f64,f64) {
        let u=(x/5.).clamp(0.,1.);
        (self.t+self.m*u+u.powi(3)*(self.c3+u*(self.c4+u*self.c5)),
         if x<5. {(self.m+u*u*(3.*self.c3+u*(4.*self.c4+u*5.*self.c5)))/5.}else{0.})
    }
    fn reference(self,track:&Track,x:f64)->(f64,f64,f64) {
        let s=track.wrap_s(self.s+x);
        let (t,slope)=self.position(x);
        let (at,ad)=self.position(x+0.10);
        let k=track.frame_at(s).curvature;
        let ka=track.frame_at(track.wrap_s(s+0.1)).curvature;
        let psi=slope.atan2(1.-t*k);
        let next=ad.atan2(1.-at*ka);
        (t,psi,(k+(next-psi)*10.)/(1.-t*k).max(0.65))
    }
    fn reserve(self,ctx:&HazardContext<'_>,view:&TrafficView,x:f64,end:f64,steering:&EyeSteer)->f64 {
        #[derive(Clone,Copy)]
        struct Peer {
            o:sim_math::Vec3, h:sim_math::Vec3, w:sim_math::Vec3,
            hl:f64,hw:f64, speed:f64,
        }
        // The expanded field has 24 entrants. Never silently discard an
        // entrant if a future consumer uses this beyond that roster size.
        let mut peers:[Option<Peer>;24]=[None;24];
        let mut count=0;
        for other in view.relative_cars(ctx.track) {
            let ahead=17.0+2.30*(-other.s_dot).max(0.);
            let behind=9.0+2.30*other.s_dot.max(0.);
            if other.ds>ahead || other.ds< -behind {continue;}
            let Some(slot)=peers.get_mut(count) else {return -1.;};
            let os=ctx.track.wrap_s(view.ego_s()+other.ds);
            let at=ctx.track.frame_at(os);
            let (sin,cos)=other.yaw_rel.sin_cos();
            *slot=Some(Peer{
                o:at.position+at.lateral*other.t,
                h:at.tangent*cos+at.lateral*sin,w:at.lateral*cos-at.tangent*sin,
                hl:other.half_length,hw:other.half_width,
                speed:other.s_dot.abs().max(other.t_dot.abs()),
            });
            count+=1;
        }
        let mut r=f64::INFINITY;
        // Grid exactly .25m. Admission <=33 points; active recheck <=11.
        let start=(x*4.).floor().clamp(0.,32.) as usize;
        let stop=(end*4.).ceil().clamp(start as f64,32.) as usize;
        for k in start..=stop {
            let q=k as f64*0.25;
            let s=ctx.track.wrap_s(self.s+q);
            let (t,psi,curve)=self.reference(ctx.track,q);
            if curve.abs()*steering.gain>0.92 {return -1.;}
            let (lo,hi)=body_bounds_yawed(ctx,s,psi);
            r=r.min((t-lo).min(hi-t)-0.22);
            if r<=0. {return r;}
            let f=ctx.track.frame_at(s);
            let (sin,cos)=psi.sin_cos();
            let h=f.tangent*cos+f.lateral*sin;
            let w=f.lateral*cos-f.tangent*sin;
            let p=f.position+f.lateral*t;
            let future=((q-x).max(0.)/1.0).min(2.0)+0.30;
            for other in peers[..count].iter().flatten() {
                let sep=other.o-p;
                let uncertainty=0.35+future*other.speed;
                let margin=[h,w,other.h,other.w].into_iter().map(|n|
                    sep.dot(n).abs()-ctx.ego_half_length*h.dot(n).abs()-ctx.ego_half_width*w.dot(n).abs()
                    -other.hl*other.h.dot(n).abs()-other.hw*other.w.dot(n).abs()-uncertainty
                ).fold(f64::NEG_INFINITY,f64::max);
                r=r.min(margin);
                if r<=0. {return r;}
            }
        }
        r
    }
}

#[cfg(test)]
mod standing_body_tests {
    use super::*;

    fn stopped(yaw_rel:f64)->PerceivedCar {
        PerceivedCar{id:0,ds:5.,t:0.,s_dot:0.,t_dot:0.,yaw_rel,half_length:2.35,half_width:1.03}
    }

    #[test]
    fn a_stopped_sideways_car_occupies_its_length_not_only_width() {
        assert_eq!(standing_body(&stopped(0.)),(2.35,1.03));
        let broad=standing_body(&stopped(1.389));
        let mirror=standing_body(&stopped(-1.389));
        assert!((broad.1-mirror.1).abs()<1e-10 && (broad.0-mirror.0).abs()<1e-10);
        let measured_t_difference: f64=6.78-4.146;
        assert!(measured_t_difference>2.*1.03);
        assert!(measured_t_difference<broad.1+1.03);
    }
}
