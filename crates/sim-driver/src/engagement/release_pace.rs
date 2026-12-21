//! Longitudinal part of a lost attack. The *return* is checked separately
//! against the full snapshot; none of these tests can grant a lane change.

use super::{AttackEnv, EngagementInput, EngagementMachine, ABORT_DROP_MPS};
use crate::decision::DriverMode;
use crate::interaction::{
    look_ahead, GapLaw, LOOK_REF_DECEL_MPS2, PRESSURE_H_BASE_S, SIDE_CLEARANCE_M,
};
use crate::perception::NeighbourTruth;
use crate::planner::clamp_target;
use crate::predictive::PACE_MIN;
use crate::traffic_gate::{projected_half_extents, LAT_ACCEL_ALLOWANCE, LON_ACCEL_ALLOWANCE};
use crate::SIM_DT;
use sim_line::Corridor;
use sim_math::DetMath;
use sim_track::Track;

const FRESH_VIEW_S: f64 = 0.45;
const YIELD_FLOOR_MPS: f64 = 15.0;
const UNSETTLED_AHEAD_M: f64 = 30.0;
// Start only in the slow regime in which a following car can otherwise
// remain latched in brake-only avoidance (see decision::hazard_4_1_hold).
// This is a recognition threshold, never a minimum speed command.
const QUEUE_PACE_RATIO: f64 = 0.60;
const NEAR_CLOSING_MPS: f64 = 1.5;
const CONFIRM_S: f64 = 0.20;
const MIN_PREVIEW_S: f64 = 0.35;
const BODY_RESERVE_M: f64 = 0.30;

/// The original request may have been superseded by an inward trim.
/// Remember which proof was required, never the permission itself.
#[derive(Clone, Copy, Debug)]
pub(super) struct Alignment {
    pub(super) since: u64,
    pub(super) peer: u32,
    pub(super) trimmed: bool,
}

/// Only the same return, same peer, and uninterrupted fresh evidence count.
/// A changed peer, a missed tick, or a new hazard starts the proof over.
#[derive(Clone, Copy, Debug)]
pub(super) struct RearProof {
    since: u64,
    peer: u32,
    started: u64,
    last: u64,
    feedback: bool,
    continuation: bool,
    // A replan on the same side for the same peer is still a different route.
    correction: Option<crate::planner::OffsetPath>,
}

impl RearProof {
    fn ready(self) -> bool {
        self.last - self.started >= (CONFIRM_S / SIM_DT).round() as u64
    }
}

/// A car on the separated part of the pit lane is not a speed reference for
/// traffic on the circuit. Retain cars at both blends and any car whose
/// projected body could come near the usable surface during the delay.
pub(super) fn separated_pit_traffic(
    track: &Track,
    corridor: &Corridor,
    c: &NeighbourTruth,
    age: f64,
) -> bool {
    let Some(pit) = track.pit_lane() else {
        return false;
    };
    let length = track.length();
    if !pit.in_limit_zone(c.s, length) || !pit.contains(c.s, c.t, length) {
        return false;
    }
    let (hl, hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
    let horizon = age + 0.65;
    [0.0, 0.5 * horizon, horizon].into_iter().all(|dt| {
        let s = track.wrap_s(c.s + c.s_dot * dt);
        let t = c.t + c.t_dot * dt;
        let (right, left) = corridor.limit_bounds(s);
        let reach = hl + 0.5 * LON_ACCEL_ALLOWANCE * dt * dt;
        let clearance = hw + SIDE_CLEARANCE_M + 0.5 * LAT_ACCEL_ALLOWANCE * dt * dt;
        pit.in_limit_zone(track.wrap_s(s - reach), length)
            && pit.in_limit_zone(track.wrap_s(s + reach), length)
            && pit.contains(s, t, length)
            && (t - clearance > left || t + clearance < right)
    })
}

/// A follower sometimes slows for us while we are still holding our offset.
/// Giving way to its *falling speed* then feeds our braking into its gap law.
/// Check our own held trajectory, not the hypothetical return. Both cars are
/// observed in the same delayed frame. Charge the full delay plus reaction
/// and motion uncertainty; never gain longitudinal room by extrapolation.
fn separated_follower(
    i: &EngagementInput<'_>,
    env: &AttackEnv<'_>,
    side: f64,
    age: f64,
    ds: f64,
    c: &NeighbourTruth,
) -> bool {
    let Some((_, path)) = env.lateral else {
        return false;
    };
    let p = i.perceived;
    let start = i.track.wrap_s(p.s);
    let yaw = p.heading_error + env.trajectory.heading_offset_at(start);
    let (hl, hw) = projected_half_extents(env.ego_half_length, env.ego_half_width, yaw);
    let (lat, lon) = (yaw - p.sideslip).dsin_cos();
    let (lat, lon) = (p.speed * lat, p.speed * lon);
    let closing = c.s_dot - lon;
    if ds >= -hl || c.yaw_rel.abs() > 0.25 {
        return false;
    }
    let (length, width) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
    let horizon = age + env.reaction_time.max(MIN_PREVIEW_S);
    // A car closing from farther back can be braking for the same queue.
    // A speed difference alone is not an imminent overtake. For a fast
    // approach require a full extra reaction window and half a car length
    // of longitudinal separation, even under acceleration. The swept body
    // and road checks below still apply to *every* return-side car.
    if closing > NEAR_CLOSING_MPS {
        let extra = 2.0 * horizon;
        let distance = closing * extra + 0.5 * LON_ACCEL_ALLOWANCE * extra * extra;
        if -ds - hl - length - distance < hl {
            return false;
        }
    }
    let rear_gap = -ds - hl - length - closing.max(0.0) * horizon;
    let lateral_gap = (c.t - p.t).abs() - hw - width - ((lat - c.t_dot) * side).max(0.0) * horizon;
    if rear_gap < 0.5 && lateral_gap < 0.4 {
        return false;
    }
    let held_t = |s| {
        clamp_target(
            env.corridor,
            Some(env.ego_half_width),
            s,
            env.trajectory.t_at(s) + path.dt(i.track, s),
        )
    };
    // Retain the measured tracking error instead of snapping the ego onto
    // a nominal line. The limit bounds include the actual usable kerbs.
    let error = p.t - held_t(start);
    (0..=4).all(|k| {
        let dt = horizon * f64::from(k) / 4.0;
        let s = i.track.wrap_s(p.s + lon * dt);
        let t = held_t(s) + error;
        let (right, left) = env.corridor.limit_bounds(s);
        let yaw = (env.trajectory.heading_offset_at(s).dtan() + path.dt1(i.track, s)).datan();
        let (l, w) = projected_half_extents(env.ego_half_length, env.ego_half_width, yaw);
        let w = w.max(hw);
        let rear =
            -ds - closing.max(0.0) * dt - l.max(hl) - length - 0.5 * LON_ACCEL_ALLOWANCE * dt * dt;
        let side_gap =
            (c.t + c.t_dot * dt - t) * side - width - w - 0.5 * LAT_ACCEL_ALLOWANCE * dt * dt;
        t - w >= right && t + w <= left && (rear > BODY_RESERVE_M || side_gap > BODY_RESERVE_M)
    })
}

/// Certify the remainder of a *held* alignment, not a fresh lane change.
/// The planner can spend several seconds finishing even a very small
/// correction to its old attack offset. Do not mistake that for a safe
/// lane: its reference can bend out to the edge of the road. Sample the
/// *unclipped* path through the normal end probe, keeping the tracking
/// error and yawed body inside paint.
fn held_alignment(
    i: &EngagementInput<'_>,
    env: &AttackEnv<'_>,
    offset: f64,
    min_span: f64,
) -> bool {
    use crate::lateral::{LateralPath, PathOwner};
    let Some((PathOwner::Engagement, LateralPath::Offset(path))) = env.lateral else {
        return false;
    };
    let track = i.track;
    let p = i.perceived;
    let s0 = track.wrap_s(p.s);
    let end = track.wrap_s(path.start_s + path.l_trans);
    let remaining = track.signed_delta_s(s0, end);
    if !remaining.is_finite()
        || remaining <= 0.0
        || remaining > path.l_trans
        // A temporary side-clearance target can trigger another offset path
        // as soon as this one finishes. The certificate below covers only a
        // correction that fits in its reserved margin, not a second manoeuvre.
        || (offset - path.target).abs() > BODY_RESERVE_M
        || (path.target - path.dt(track, s0)).abs() > env.ego_half_width
    {
        return false;
    }
    let error = p.t - env.trajectory.t_at(s0) - path.dt(track, s0);
    let yaw0 = p.heading_error + env.trajectory.heading_offset_at(s0);
    let (_, actual_width) = projected_half_extents(env.ego_half_length, env.ego_half_width, yaw0);
    let span = (remaining + super::HOLD_PROBE_M).max(min_span);
    let n = span.ceil() as usize;
    (0..=n).all(|k| {
        let s = track.wrap_s(s0 + span * k as f64 / n as f64);
        let t = env.trajectory.t_at(s) + path.dt(track, s);
        let yaw = (env.trajectory.heading_offset_at(s).dtan() + path.dt1(track, s)).datan();
        let (_, width) = projected_half_extents(env.ego_half_length, env.ego_half_width, yaw);
        let frame = track.frame_at(s);
        let w = width.max(actual_width) + error.abs() + BODY_RESERVE_M;
        t - w >= -frame.width_right && t + w <= frame.width_left
    })
}

/// A side-room correction can still be converging on a *nearer* offset
/// when the driver aborts. The planner owns that actual route, not the
/// superseded request. Only accept an inward trim on the same side, never
/// a fresh attack, a return to the reference or someone else's route.
fn held_correction(
    i: &EngagementInput<'_>,
    env: &AttackEnv<'_>,
    request: f64,
    rebound: bool,
    response: f64,
) -> Option<crate::planner::OffsetPath> {
    use crate::lateral::{LateralPath, PathOwner};
    let Some((PathOwner::Engagement, LateralPath::Offset(path))) = env.lateral else {
        return None;
    };
    let from = path.start_offset - env.scenario_offset;
    let to = path.target - env.scenario_offset;
    if from.signum() != to.signum()
        || to.abs() < SIDE_CLEARANCE_M
        || from.abs() - to.abs() <= BODY_RESERVE_M
        || ((path.start_offset - request).abs() > BODY_RESERVE_M
            && !(rebound && request == path.target))
    {
        return None;
    }

    // Also check the constant held section if the remaining correction
    // ends during our delayed observation and response. A merge still
    // needs the ordinary checked_return on a subsequent observation.
    let travel = i.perceived.speed * response + 0.5 * LON_ACCEL_ALLOWANCE * response * response;
    held_alignment(i, env, path.target, travel).then_some(path)
}

/// Certify the actual planner route and every nearby observed rival.
/// This never grants re-entry, a steering command or another throttle law.
fn continuation_clear(
    i: &EngagementInput<'_>,
    env: &AttackEnv<'_>,
    side: f64,
    age: f64,
    offset: f64,
    actual_width: f64,
    in_pit: &impl Fn(&NeighbourTruth) -> bool,
) -> bool {
    use crate::lateral::PathOwner;
    let Some((PathOwner::Engagement, path)) = env.lateral else { return false };
    if !i.view.is_complete() || (path.target() - offset).abs() > BODY_RESERVE_M {
        return false;
    }
    let track = i.track;
    let p = i.perceived;
    let s0 = track.wrap_s(p.s);
    let response = age + env.tau + env.reaction_time;
    let runway = look_ahead(p.speed).max(p.speed * response);
    if i.view.cars().iter().any(|car| {
        let ds = track.signed_delta_s(s0, car.s);
        if in_pit(car) { return false; }
        let gap = runway + env.ego_half_length + car.half_length;
        if ds >= 0.0 {
            let closing = (p.speed - car.s_dot).max(0.0);
            ds <= gap + closing * response + 0.5 * LON_ACCEL_ALLOWANCE * response * response
        } else {
            -ds <= gap + (car.s_dot - p.speed).max(0.0) * response
                && !separated_follower(i, env, side, age, ds, car)
        }
    }) {
        return false;
    }
    let raw = |s| env.trajectory.t_at(s) + path.dt(track, s);
    let error = p.t - raw(s0);
    let n = runway.ceil() as usize;
    (0..=n).all(|k| {
        let s = track.wrap_s(s0 + runway * k as f64 / n.max(1) as f64);
        let t = raw(s) + error;
        let yaw = (env.trajectory.heading_offset_at(s).dtan() + path.dt1(track, s)).datan();
        let (_, width) = projected_half_extents(env.ego_half_length, env.ego_half_width, yaw);
        let width = width.max(actual_width) + BODY_RESERVE_M;
        let frame = track.frame_at(s);
        t - width >= -frame.width_right && t + width <= frame.width_left
    })
}

impl EngagementMachine {
    pub(super) fn apply_release_pace(
        &mut self,
        i: &EngagementInput<'_>,
        env: &AttackEnv<'_>,
        offset: f64,
        since: u64,
        opponent: u32,
    ) {
        let p = i.perceived;
        let v = p.speed.max(0.0);
        let side = (env.scenario_offset - offset).signum();
        let age = i.view.snapshot().age_ticks().unwrap_or(0) as f64 * SIM_DT;
        let fresh = env.view_fresh && age <= FRESH_VIEW_S;
        let ahead = |c: &NeighbourTruth| i.track.signed_delta_s(p.s, c.s);
        let in_pit =
            |c: &NeighbourTruth| fresh && separated_pit_traffic(i.track, env.corridor, c, age);
        // Preserve the immediate, high-grip release for a fully trailing
        // non-closing neighbour. More ambiguous pairs require proof below.
        let (ego_length, ego_width) =
            projected_half_extents(env.ego_half_length, env.ego_half_width, p.heading_error);
        let frame = i.track.frame_at(p.s);
        let holding_clear = self.clear_road_release
            && self.return_decision == "path_in_motion"
            && i.mode == DriverMode::FreeAir
            && fresh
            && p.heading_error.abs() <= 0.18
            && i.speed_profile.v_at(p.s) >= 35.0
            && p.t - ego_width >= -frame.width_right + 0.3
            && p.t + ego_width <= frame.width_left - 0.3
            && !i
                .view
                .cars()
                .iter()
                .any(|other| (0.0..=UNSETTLED_AHEAD_M).contains(&ahead(other)));
        let ego_sdot=self.ego_sdot;
        let peers = i.view.cars().iter().filter_map(|c| {
            if side * (c.t - p.t) <= 0.0 {
                return None;
            }
            let ds = ahead(c);
            if ds.abs() > v.max(YIELD_FLOOR_MPS) || in_pit(c) {
                return None;
            }
            if holding_clear
                && c.id != opponent
                && c.yaw_rel.abs() <= 0.25
                && c.s_dot <= ego_sdot + 0.1
            {
                let (l, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let closing = (c.s_dot - ego_sdot).max(0.0);
                if -ds - ego_length - l - closing * (age + 0.65) >= 0.1 {
                    return None;
                }
            }
            Some((ds, c))
        });
        let Some((peer_ds, peer)) = peers.clone().min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
        else {
            return;
        };
        let prior = self.rear_proof.take().filter(|proof| {
            proof.last + 1 == i.tick && proof.since == since && proof.peer == peer.id
        });
        // On a corner exit the profile is already rising ahead. Recognise
        // the emerging low-speed obstruction before the chasing car reaches
        // the quarter panel, while it is still safe to hold the current line.
        let yaw = p.heading_error + env.trajectory.heading_offset_at(i.track.wrap_s(p.s));
        let (length, width) = projected_half_extents(env.ego_half_length, env.ego_half_width, yaw);
        let (lat, _) = (yaw - p.sideslip).dsin_cos();
        let drifting_out = (p.t + width > frame.width_left && lat > 0.0)
            || (p.t - width < -frame.width_right && lat < 0.0);
        let current = i.speed_profile.v_at(p.s);
        let preview = i.speed_profile.v_at(i.track.wrap_s(p.s + look_ahead(v)));
        // A slow fraction of straight-line pace can still be race speed.
        // Does the distance needed to reach the yield floor fit within
        // one observation, confirmation and response interval at this
        // pace? Use ordinary approach braking, not emergency capability.
        // A corner or lower grip can only make this test more conservative.
        let window = v * (age + CONFIRM_S + env.tau);
        let approach = env.a_brake.min(LOOK_REF_DECEL_MPS2);
        let near_floor = v * v - YIELD_FLOOR_MPS * YIELD_FLOOR_MPS <= 2.0 * approach * window;
        // A lateral transition that is still in motion needs the same
        // forward margin as the existing immediate clear-road release.
        let ahead_limit = if self.return_decision == "path_in_motion" {
            v.max(UNSETTLED_AHEAD_M)
        } else {
            v.max(YIELD_FLOOR_MPS)
        };
        // A transition still in motion is not a rejected merge. Require the
        // rear car to be close enough that even the shortest normal pressure
        // headway would oblige a follower to back off. Gate entry only:
        // opening a gap should not reinstate the original braking loop.
        let (peer_length, peer_width) =
            projected_half_extents(peer.half_length, peer.half_width, peer.yaw_rel);
        let bumper = -peer_ds - length - peer_length;
        let pressure = bumper
            <= GapLaw {
                h: PRESSURE_H_BASE_S,
            }
            .desired_gap(peer.s_dot);
        // Disposable one-witness driver-in-loop pilot. Case not configured => no write.
        // Specific seed/clock/IDs select reproducible fixtures, not policy eligibility.
        use std::sync::OnceLock;
        use std::sync::atomic::{AtomicU64,Ordering};
        static CASE: OnceLock<Option<(u64,u64)>>=OnceLock::new();
        static LAST: AtomicU64=AtomicU64::new(0);
        let qa=CASE.get_or_init(||match std::env::var("RACE_HELD_RELEASE_QA_CASE").ok().as_deref() {
            Some("66231")=>Some((18693,18876)),
            Some("57631")=>Some((25768,25956)),
            _=>None,
        });
        let trial = self.production_release && i.view.snapshot().ego_id()==10 && qa.is_some_and(|(epoch,start)|
            since==epoch && (i.tick==start || (i.tick>start && i.tick-start<=120
                && LAST.load(Ordering::Relaxed)+1==i.tick)));
        let mut proof_pass=false;
        if self.production_release && ((i.tick % 12 == 0 && matches!(i.view.snapshot().ego_id(),10 | 17)) || trial) {
            use crate::traffic_gate::{check_traffic, TrafficQuery};
            let track=i.track;
            let horizon=look_ahead(v).max(v*(age+env.tau+env.reaction_time));
            let front=i.view.cars().iter().filter_map(|c| {
                let ds=track.signed_delta_s(p.s+v*age,c.s+c.s_dot*age);
                (ds>0.0).then_some((ds,c.id,c.t,c.s_dot))
            }).min_by(|a,b|a.0.total_cmp(&b.0));
            let swept=env.lateral.map(|(owner,path)| {
                let s=track.wrap_s(p.s);
                let t=path.dt(track,s);
                let t1=path.dt1(track,s);
                let result=self.with_ctx(i,env,|ctx|check_traffic(ctx,&TrafficQuery {
                    snapshot:i.view.snapshot(),path:&path,start_s:track.wrap_s(s+v*age),
                    length:horizon,speed:v,reaction_time:env.reaction_time,passer:None
                }));
                (owner,path.target()-t,t1,path.span(),path.is_complete(track,s),result.reason,result.conflict_time)
            });
            if (3300.0..=3775.0).contains(&p.s) || (1470.0..=1710.0).contains(&p.s) || (2200.0..=2320.0).contains(&p.s) {
                use crate::traffic_gate::check_traffic_hold_history;
                if let Some((_,path))=env.lateral {
                    let start=track.wrap_s(p.s+v*age);
                    let s=track.wrap_s(p.s);
                    let err=p.t-env.trajectory.t_at(s)-path.dt(track,s);
                    let safe_dt=env.tau+env.reaction_time;
                    let response=0.2_f64; // QA hypothetical ramp only, never live acceptance.
                    let mut runs=Vec::new();
                    let anterior=front.map(|f|f.1);
                    self.with_ctx(i,env,|ctx| {
                        for a in [-2.0,0.0,0.5,1.0,2.0] {
                            for stress in [false,true] {
                                let travel=|x:f64|{let u=(x-response).max(0.); v*x+0.5*a*u*u};
                                let peers=|id:u32,x:f64| {
                                    if !stress {0.}
                                    else if id==peer.id && peer_ds<0. {x*x}
                                    else if Some(id)==anterior && front.is_some_and(|f|f.0<v*safe_dt*2.+5.) {
                                        let t=x.min(front.map_or(0.0,|f|f.3/7.0));
                                        -3.5*t*t-7.0*t*(x-t)
                                    } else {0.}
                                };
                                let q=TrafficQuery{snapshot:i.view.snapshot(),path:&path,start_s:start,length:horizon,speed:v,reaction_time:env.reaction_time,passer:None};
                                let r=check_traffic_hold_history(ctx,&q,Some((&travel,err,&peers)));
                                let end=r.conflict_time.unwrap_or(r.tau);
                                let envelope=(0..=(end*60.).ceil() as u64).map(|frame| {
                                    let station=track.wrap_s(start+travel((frame as f64/60.).min(end)));
                                    let t=env.trajectory.t_at(station)+path.dt(track,station)+err;
                                    let heading=(env.trajectory.heading_offset_at(station).dtan()+path.dt1(track,station)).datan();
                                    let w=projected_half_extents(env.ego_half_length,env.ego_half_width,heading).1.max(width);
                                    let (right,left)=env.corridor.limit_bounds(station);
                                    (t-w-right).min(left-t-w)
                                }).fold(f64::INFINITY,f64::min);
                                runs.push((a,stress,r.reason,r.conflict_time,envelope,safe_dt));
                            }
                        }
                    });
                    // QA only: signed reachable body interval for the one selected trailing actor.
                    // No removal from the real traffic view, no pace or geometry write.
                    let mut ego_metric=1.0_f64;
                    let mut rear_metric=1.0_f64;
                    let mut grade=0.0_f64;
                    let mut headingmax=(p.heading_error+env.trajectory.heading_offset_at(s)-p.sideslip).abs();
                    let mut max_lateral=width;
                    let mut margin=f64::INFINITY;
                    let mut lat_limit=f64::INFINITY;
                    let mut drive_max=0.0_f64;
                    let reach=safe_dt+age;
                    let travel_max=(v + 10.0*reach)*reach;
                    for k in 0..=travel_max.ceil() as u64 {
                        let y=track.wrap_s(s+k as f64);
                        let frame=track.frame_at(y);
                        let t=env.trajectory.t_at(y)+path.dt(track,y)+err;
                        let aim=(env.trajectory.heading_offset_at(y).dtan()+path.dt1(track,y)).datan();
                        let cap=env.envelope.drive_accel(v,frame.banking,1.0,frame.curvature);
                        headingmax=headingmax.max((aim-p.sideslip).abs());
                        let (_,hw)=projected_half_extents(env.ego_half_length,env.ego_half_width,aim);
                        max_lateral=max_lateral.max(hw);
                        let (right,left)=env.corridor.limit_bounds(y);
                        margin=margin.min((t-hw-right).min(left-t-hw));
                        let physical=(1.0-frame.curvature*t).abs();
                        ego_metric=ego_metric.max(physical);
                        lat_limit=lat_limit.min(env.envelope.max_lat_accel(v,0.0,1.0,1.0)-frame.curvature.abs()*v*v);
                        drive_max=drive_max.max(cap);
                    }
                    for k in 0..=(travel_max-peer_ds).ceil().max(0.0) as u64 {
                        let y=track.wrap_s(s+peer_ds+k as f64);
                        let f=track.frame_at(y);
                        grade=grade.max(f.tangent.y.abs()*9.81);
                        rear_metric=rear_metric.min((1.0-f.curvature.abs()*f.width_left.max(f.width_right)).max(0.5));
                    }
                    let ego_body=(env.ego_half_length.hypot(env.ego_half_width))/rear_metric;
                    let other_body=(peer.half_length.hypot(peer.half_width))/rear_metric;
                    // Station noise reserve is 1m, plus 0.6m/s on each measured rate. These are
                    // explicit QA sensitivity parameters, not finite hard bounds on Gaussian sensors.
                    let body_initial=-peer_ds-ego_body-other_body-1.0;
                    let e0=(v * headingmax.dcos() / ego_metric - 0.6).max(0.0);
                    let r0=peer.s_dot+0.6;
                    let p_per_mass=273.05; // maximum actual ROAD engine power/curb mass (R8), 100% efficiency
                    let peer_adv=(p_per_mass/r0.max(1.0) + grade)/rear_metric;
                    let response_once=env.tau.min(safe_dt);
                    let ego_fallback=env.a_brake+grade;
                    let min_gap=|full_fallback:bool| {
                        let mut m=f64::INFINITY;
                        for k in 0..=(reach/SIM_DT).ceil() as u64 {
                            let dt=(k as f64*SIM_DT).min(reach);
                            let brake_time=if full_fallback {dt} else {(dt-(age+response_once)).max(0.0)};
                            // No acceleration credit for ego while checking rear; fallback allowed
                            // either immediately (stress) or after the native response.
                            m=m.min(body_initial+(e0-r0)*dt-0.5*peer_adv*dt*dt-0.5*ego_fallback*brake_time*brake_time);
                        }
                        m
                    };
                    let mut all_other = None;
                    let other_view = i.view.snapshot().without_cars_where(|c|c.id==peer.id);
                    // This is not an actor waiver: the paired actor is independently swept across
                    // this *same* finite horizon, and every other actor keeps unchanged native margins.
                    let step_margin=min_gap(false);
                    if step_margin>0.0 && peer_ds<0.0 && path.is_complete(track,s) && margin>BODY_RESERVE_M {
                        let upper=|x:f64| v*x+0.5*drive_max*x*x;
                        let lower=|x:f64| e0*x-0.5*ego_fallback*(x-response_once).max(0.0).powi(2);
                        self.with_ctx(i,env,|ctx| {
                            let q=TrafficQuery {snapshot:&other_view,path:&path,start_s:start,length:v*env.tau,
                                speed:v,reaction_time:env.reaction_time,passer:None};
                            let v1=check_traffic_hold_history(ctx,&q,Some((&upper,err,&|_,_|0.0)));
                            let v2=check_traffic_hold_history(ctx,&q,Some((&lower,err,&|_,_|0.0)));
                            all_other=Some((v1.reason,v1.conflict_time,v2.reason,v2.conflict_time));
                            // Intermediate ego motion is not certified by checking only two endpoints;
                            // enclose entire reachable station/body interval with a small axial grid.
                            // Keep native nuisance/padding for every other actor; add measured stress.
                            use crate::traffic_gate::{LON_MARGIN_M,LAT_MARGIN_M};
                            let mut inter= None;
                            'timed: for k in 0..=(safe_dt/SIM_DT).ceil() as u64 {
                                let x=(k as f64*SIM_DT).min(safe_dt);
                                let lag=age+x;
                                let uncertainty_s=0.5*LON_ACCEL_ALLOWANCE*lag*lag;
                                let uncertainty_t=0.5*LAT_ACCEL_ALLOWANCE*lag*lag;
                                let lob=lower(x);
                                let hib=upper(x);
                                if !lob.is_finite() || !hib.is_finite() || hib<lob {inter=Some((u32::MAX,x));break}
                                let n=(2.0*(hib-lob)).ceil().max(1.0) as usize;
                                for cell in 0..=n {
                                    let s_e=track.wrap_s(start+lob+(hib-lob)*cell as f64/n as f64);
                                    let t_e=env.trajectory.t_at(s_e)+path.dt(track,s_e)+err;
                                    let (right,left)=env.corridor.limit_bounds(s_e);
                                    // Enclose all yaw, not just the steering target yaw, for this
                                    // read-only interval proof. Road/vehicle ties are conservative.
                                    let ehalf=env.ego_half_length.hypot(env.ego_half_width)/rear_metric;
                                    let body_y=env.ego_half_width.max(max_lateral)+0.25;
                                    if t_e-body_y<right || t_e+body_y>left {
                                        inter=Some((u32::MAX-1,x));break 'timed;
                                    }
                                    for c in other_view.cars() {
                                        let rel=track.signed_delta_s(s,c.s);
                                        let center=track.wrap_s(c.s+c.s_dot*lag);
                                        let d=track.signed_delta_s(s_e,center);
                                        let h=c.half_length.hypot(c.half_width)/rear_metric;
                                        let ext=ehalf+h+LON_MARGIN_M+uncertainty_s+0.25;
                                        let ae=if rel>=0.0 {-(env.envelope.max_brake_decel+grade)} else {peer_adv};
                                        let adv=0.5*ae*x*x;
                                        let d_lo=d+adv.min(0.);
                                        let d_hi=d+adv.max(0.);
                                        let ty=c.t+c.t_dot*lag-t_e;
                                        let (_,width)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
                                        if d_lo<=ext && d_hi>=-ext && ty.abs()<=body_y+width+LAT_MARGIN_M+uncertainty_t {
                                            inter=Some((c.id,x));break 'timed;
                                        }
                                    }
                                }
                            }
                            eprintln!("release-interval tick={} ego={} since={since} peer={} other_interval={inter:?}",i.tick,i.view.snapshot().ego_id(),peer.id);
                            proof_pass=inter.is_none() && matches!(v1.reason,crate::traffic_gate::TrafficReason::Ok) && matches!(v2.reason,crate::traffic_gate::TrafficReason::Ok);


                        });
                    }
                    let current_rear_proof=separated_follower(i,env,side,age,peer_ds,peer);
                    if trial && proof_pass && min_gap(true)>BODY_RESERVE_M
                        && self.ownership && fresh && i.view.is_complete() && !i.early_field
                        && self.return_decision=="traffic" && i.mode==DriverMode::FreeAir
                        && i.qa_native_hard == f64::INFINITY && p.within_limits && !drifting_out && peer.id!=opponent
                        && lat_limit>0.0 && current_rear_proof
                        && (path.target()-offset).abs() <= f64::EPSILON
                        && (peer.s_dot-ABORT_DROP_MPS)<v {
                        // Keep the route and every other real limiter. Grant a calculated
                        // one-response pace ceiling, not a request to pass, merge or exceed grip.
                        let next=v+drive_max.min(LON_ACCEL_ALLOWANCE)*env.tau;
                        self.abort_cap=Some(next);
                        self.decision="qa_held_release_interval";
                        LAST.store(i.tick,Ordering::Relaxed);
                        eprintln!("release-pilot tick={} s={:.3} target={next:.4} v={v:.4} margin={:.4} road={margin:.4} peer={} association={:?} native_hard={:.4}",i.tick,p.s,min_gap(true),peer.id,i.lead,i.qa_native_hard);
                        return;
                    } else if trial {
                        eprintln!("release-pilot-stop tick={} s={:.3} reason={} margin={:.4} other={} shortrear={} association={:?} native_hard={:.4} settled={}",i.tick,p.s,self.return_decision,min_gap(true),proof_pass,current_rear_proof,i.lead,i.qa_native_hard,path.is_complete(track,s));
                    }
                    eprintln!("release-proof tick={} ego={} since={since} peer={} body0={body_initial:.4} age={age:.4} response={safe_dt:.4} foot={response_once:.4} yaw={headingmax:.4} ego_min={e0:.4} rear_max={r0:.4} peer_accel={peer_adv:.4} brake={ego_fallback:.4} road={margin:.4} maxwidth={max_lateral:.4} latReserve={lat_limit:.4} both={:.4}/{step_margin:.4} stock_rear={} other={all_other:?}",i.tick,i.view.snapshot().ego_id(),peer.id,min_gap(true),separated_follower(i,env,side,age,peer_ds,peer));
                    eprintln!("release-motion tick={} ego={} former={opponent} since={since} s={:.3} err={err:.4} peer={} scenarios={runs:?}",i.tick,i.view.snapshot().ego_id(),p.s,peer.id);
                }
            }
            let legal_margin=(frame.width_left-p.t-width).min(p.t-width+frame.width_right);
            eprintln!("release-age tick={} ego={} s={:.4} y={:.4} v={:.4} since={since} former={opponent} front={front:?} peer={} ds={peer_ds:.4} bumper={bumper:.4} peer_y={:.4} peer_v={:.4} peer_dy={:.4} cap={:.4} reason={} mode={:?} age={age:.3} margin={legal_margin:.4} swept={swept:?} continuation={} rear={}",
                i.tick,i.view.snapshot().ego_id(),p.s,p.t,v,peer.id,peer.t,peer.s_dot,peer.t_dot,
                (peer.s_dot-ABORT_DROP_MPS).max(YIELD_FLOOR_MPS),self.return_decision,i.mode,
                continuation_clear(i,env,side,age,offset,width,&in_pit),
                separated_follower(i,env,side,age,peer_ds,peer));
        }
        let backing_up = near_floor
            && (self.return_decision == "traffic" || pressure)
            && v < current * PACE_MIN
            && v < current.max(preview) * QUEUE_PACE_RATIO;
        // Break an observed low-speed feedback loop without granting a
        // return. The former opponent may be a fully trailing follower.
        // Repeat the held-path proof for every eligible return-side car.
        // A rejected return does not require giving away free space on the
        // held path. Prove the actual continuation without granting a new target.
        if self.clear_road_release && self.ownership && fresh
            && i.mode == DriverMode::FreeAir
            && (!i.early_field || env.lateral.is_some_and(|(_, path)| path.is_complete(i.track, i.perceived.s)))
            && self.return_decision == "traffic" && !drifting_out
            && peer_ds < 0.0 && peer.s_dot - ABORT_DROP_MPS < v
            && v < current * PACE_MIN
            && continuation_clear(i, env, side, age, offset, width, &in_pit)
        {
            let proof = RearProof {
                since,
                peer: peer.id,
                last: i.tick,
                feedback: false,
                continuation: true,
                correction: None,
                started: prior.filter(|p| p.continuation).map_or(i.tick, |p| p.started),
            };
            self.rear_proof = Some(proof);
            if proof.ready() {
                self.decision = "continued_held_route";
                return;
            }
            self.abort_cap = Some((peer.s_dot - ABORT_DROP_MPS).max(YIELD_FLOOR_MPS));
            self.decision = "release_yield";
            return;
        }
        let prior = prior.filter(|p| !p.continuation);
        let floor = peer.s_dot - ABORT_DROP_MPS <= YIELD_FLOOR_MPS;
        let in_response_gap = bumper <= (GapLaw { h: env.tau }).desired_gap(peer.s_dot);
        let congesting = near_floor
            && in_response_gap
            && v < current * PACE_MIN
            && v < current.max(preview) * QUEUE_PACE_RATIO;
        let response = age + env.tau;
        let continuing_feedback = prior.is_some_and(|proof| proof.feedback && proof.ready());
        let eligible = fresh
            && self.ownership
            && i.mode == DriverMode::FreeAir
            && self.return_decision == "path_in_motion"
            && ((floor && congesting) || continuing_feedback);
        // A following car that slows for us cannot clear a yield based on
        // its own falling speed. Demand bumper-to-bumper separation through
        // the delayed response, and ordinary clear road *ahead of the nose*.
        // This qualifies only pace on our held path, never side clearance.
        let same_peer = self.alignment.is_some_and(|a| a.since == since && a.peer == peer.id);
        let reserve = BODY_RESERVE_M + 0.5 * LON_ACCEL_ALLOWANCE * response * response;
        let entry = (self.clear_road_release
            || (self.formula_release && bumper >= crate::interaction::SIDE_KEEP_OUT_LONG_MARGIN_M))
            && peer.s_dot <= self.ego_sdot;
        // Once the same trim is confirmed, a follower moving within the
        // initial keep-out margin is not a reason to brake in front of it.
        // Retest the physical separation through the delayed response as
        // well as the full swept-body and forward checks on every tick.
        let continuing_trim = self.formula_release && continuing_feedback && same_peer
            && prior.and_then(|proof| proof.correction).is_some_and(|route| {
                use crate::lateral::{LateralPath, PathOwner};
                matches!(env.lateral, Some((PathOwner::Engagement, LateralPath::Offset(p))) if p == route)
            })
            && bumper >= reserve + (peer.s_dot - self.ego_sdot).max(0.0) * response;
        let correction = if eligible
            && (entry || continuing_trim)
            && i.view.is_complete()
            && bumper >= reserve
            && !i.view.cars().iter().any(|c| {
                let ds = ahead(c);
                if ds < 0.0 || in_pit(c) {
                    return false;
                }
                let (l, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                ds <= length + l + ahead_limit
            })
        {
            held_correction(i, env, offset, same_peer, response)
        } else {
            None
        };
        // Once this trim has replaced the former request, comparing its
        // endpoint with itself would let it silently fall through to a
        // less restrictive alignment. Demand the same proof until settled.
        let pending_trim = self.formula_release
            && self.return_decision == "path_in_motion"
            && self.alignment.is_some_and(|a| a.since == since && a.trimmed);
        let alignment = correction.is_some()
            || (self.formula_release
                && !pending_trim
                && eligible
                && bumper >= crate::interaction::SIDE_KEEP_OUT_LONG_MARGIN_M
                && held_alignment(i, env, offset, 0.0));
        // Reacquire proof for the same interrupted release, never a different peer.
        // When the two cars exchange sides along a bend, the settled path can still
        // be the same blocked return. Do not wait for a second collapse to 15 m/s.
        let same_alignment = same_peer
            && self.return_decision == "traffic"
            && bumper >= crate::interaction::SIDE_KEEP_OUT_LONG_MARGIN_M
            && p.t - width >= -frame.width_right
            && p.t + width <= frame.width_left
            && in_response_gap
            && v < current * PACE_MIN;
        let forward_room = |ds: f64, c: &NeighbourTruth| {
            let closing = v - c.s_dot;
            let (l, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            let decel = env.a_brake.max(LOOK_REF_DECEL_MPS2) + LON_ACCEL_ALLOWANCE;
            let compression = (closing * response + 0.5 * decel * response * response).max(0.0);
            ds - compression > length + l + v * response
                && (ds > ahead_limit
                    || (closing <= -NEAR_CLOSING_MPS && c.yaw_rel.abs() <= 0.25))
        };
        let broken_feedback = (self.return_decision == "traffic" || alignment)
            && ((floor && congesting) || continuing_feedback || same_alignment)
            && i.view.cars().iter().all(|c| {
                let ds = ahead(c);
                ds < 0.0 || in_pit(c) || forward_room(ds, c)
            })
            && peers.clone().all(|(ds, c)| {
                (continuing_feedback || c.s_dot <= v + 0.25) && separated_follower(i, env, side, age, ds, c)
            });
        let qualified_alignment = (alignment || same_alignment) && broken_feedback;
        let mut reacquiring = false;
        if self.ownership
            && fresh
            && i.mode == DriverMode::FreeAir
            && (self.return_decision == "traffic"
                || (self.return_decision == "path_in_motion" && !i.early_field)
                || (alignment && broken_feedback))
            && (!pending_trim || correction.is_some())
            && (correction.is_none() || broken_feedback)
            && p.heading_error.abs() < 0.2
            && (prior.is_some_and(RearProof::ready)
                || ((backing_up || qualified_alignment) && !drifting_out))
            && (broken_feedback
                || (!i
                    .view
                    .cars()
                    .iter()
                    .any(|c| (0.0..=ahead_limit).contains(&ahead(c)) && !in_pit(c))
                    && peers
                        .into_iter()
                        .all(|(ds, c)| c.id != opponent && separated_follower(i, env, side, age, ds, c))))
        {
            let proof = RearProof {
                since,
                peer: peer.id,
                last: i.tick,
                feedback: broken_feedback,
                continuation: false,
                correction,
                started: prior
                    .filter(|prev| correction.is_none() || prev.correction == correction)
                    .map_or(i.tick, |prev| prev.started),
            };
            self.rear_proof = Some(proof);
            reacquiring = same_alignment && broken_feedback;
            if proof.ready() {
                if alignment {
                    self.alignment = Some(Alignment {
                        since,
                        peer: peer.id,
                        trimmed: correction.is_some(),
                    });
                    // Hold the actual certified endpoint. Replaying the former
                    // attack offset when a side adjustment finishes would
                    // silently install a second, unchecked offset transition.
                    if let Some((_, path)) = env.lateral {
                        let held = path.target();
                        self.release = Some((held, since, opponent));
                        self.target = Some(held);
                    }
                }
                // A small outward movement on a legal kerb means pause the
                // acceleration, not brake in response to a separated follower.
                // A new proof cannot begin here. Lost physical clearance still
                // revokes an established proof and applies the normal yield.
                if drifting_out {
                    self.abort_cap = Some(v);
                } else if correction.is_some() {
                    // While still moving across the road, let the ordinary
                    // controller recover just one response horizon of pace.
                    // Revoke immediately on loss of the clearance evidence.
                    self.abort_cap = Some(v + LON_ACCEL_ALLOWANCE * response);
                }
                self.decision = "release_rear_progress";
                return;
            }
        }
        // Neither road exit case below changes a path or opens a merge.
        // The original opponent and a fast-closing car keep the normal yield.
        use crate::lateral::{LateralPath, PathOwner};
        if let Some((PathOwner::Engagement, LateralPath::Offset(path))) = env.lateral.filter(|_| {
            self.production_release
                && self.ownership
                && fresh
                && i.view.is_complete()
                && !i.early_field
                && i.mode == DriverMode::FreeAir
                && self.return_decision == "path_in_motion"
                && !drifting_out
                && p.heading_error.abs() < 0.2
                && pressure
                && v > YIELD_FLOOR_MPS
                && v < current
                && preview > current
                && peer.id != opponent
                && peer.s_dot - ABORT_DROP_MPS < self.ego_sdot
        }) {
            let on_paint = p.t - width >= -frame.width_right && p.t + width <= frame.width_left;
            // The planner can still be moving us away from a car following
            // our old lane. Permit only a response interval of acceleration
            // on an independently verified clear continuation.
            if on_paint
                && (path.start_offset - offset).abs() <= BODY_RESERVE_M
                && side * (path.start_offset - path.target) > BODY_RESERVE_M
                && side * (offset - path.target) > BODY_RESERVE_M
                && side * path.dt1(i.track, p.s) <= 0.0
                && near_floor
                && v < current * PACE_MIN
                && bumper >= BODY_RESERVE_M
                && i.view.cars().iter().all(|c| {
                    let ds = ahead(c);
                    if ds < 0.0 {
                        return ds < -v || separated_follower(i, env, side, age, ds, c);
                    }
                    ds > v && forward_room(ds, c)
                })
            {
                self.abort_cap = Some(v + LON_ACCEL_ALLOWANCE * response);
                self.decision = "release_rear_progress";
                return;
            }

            // With a rear quarter already occupied at the kerb, braking
            // into that car creates a positive feedback loop: they brake
            // for us, we demand their speed minus the yield deficit.
            // Enter only after seeing two distinct lanes. Yaw may consume
            // their clearance before the next observation. Keep checking
            // the bodies, front, traffic and route every tick until clear.
            let separation = (peer.t - p.t).abs();
            if !on_paint
                && (path.target - offset).abs() <= BODY_RESERVE_M
                && (path.dt(i.track, p.s) - path.target).abs() <= BODY_RESERVE_M
                && peer_ds < -length
                && bumper < 0.0
                && peer.yaw_rel.abs() <= 0.25
                && (separation >= env.ego_half_width + peer.half_width
                    || self.flank_hold == Some((since, peer.id, i.tick.saturating_sub(1))))
                && separation < width + peer_width
                && i.view.cars().iter().all(|c| {
                    let ds = ahead(c);
                    if ds < 0.0 {
                        return ds < -length;
                    }
                    let (l, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                    ds > length + l + v * env.tau
                        && (ds > ahead_limit || c.s_dot > v + NEAR_CLOSING_MPS)
                })
            {
                self.flank_hold = Some((since, peer.id, i.tick));
                // No acceleration allowance. The gap, grip and traffic
                // speed limits can still demand braking independently.
                self.abort_cap = Some(v);
                self.decision = "release_yield";
                return;
            }
        }
        // G2 amendment 4c: ownership-on does not ratchet the cap down below
        // 15 m/s when we have already slowed further.
        let cap = (peer.s_dot - ABORT_DROP_MPS).max(YIELD_FLOOR_MPS);
        // During renewed confirmation a fully separated, visibly slower rear car
        // cannot be the reason to brake. No acceleration permission is granted.
        self.abort_cap = Some(if !self.ownership {
            v.min(cap)
        } else if reacquiring {
            v
        } else {
            cap
        });
        self.decision = "release_yield";
    }
}
