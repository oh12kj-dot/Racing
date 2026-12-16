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
fn held_alignment(i: &EngagementInput<'_>, env: &AttackEnv<'_>, offset: f64) -> bool {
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
    let span = remaining + super::HOLD_PROBE_M;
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
        if self.diag_release_ego == Some(9)
            && (5258..=5276).contains(&i.tick)
            && std::env::var_os("RACING_TRACE_RELEASE_EXTEND").is_some()
        {
            if let Some((_, crate::lateral::LateralPath::Offset(path))) = env.lateral {
                let p = i.perceived;
                let left = path.l_trans - i.track.signed_delta_s(path.start_s, p.s);
                let actual_decision = self.return_decision;
                for (label, advance, gain) in [
                    ("native", 0.0, 0.0),
                    ("pulse", 0.06125, 0.35),
                ] {
                    let perceived = crate::perception::PerceivedSelf {
                        s: i.track.wrap_s(p.s + advance),
                        speed: v + gain,
                        ..*p
                    };
                    let trial_i = EngagementInput { perceived: &perceived, attack: None, ..*i };
                    let accepted = self.checked_return(&trial_i, env);
                    eprintln!(
                        "release_extension,{},{},{},{},{},{},{},{}",
                        i.tick, label, left - advance, perceived.speed, offset,
                        accepted, self.return_decision, actual_decision,
                    );
                }
                self.return_decision = actual_decision;
            }
        }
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
                && c.s_dot <= self.ego_sdot + 0.1
            {
                let (l, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let closing = (c.s_dot - self.ego_sdot).max(0.0);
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
        let (peer_length, _) =
            projected_half_extents(peer.half_length, peer.half_width, peer.yaw_rel);
        let bumper = -peer_ds - length - peer_length;
        let pressure = bumper
            <= GapLaw {
                h: PRESSURE_H_BASE_S,
            }
            .desired_gap(peer.s_dot);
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
        let alignment = self.formula_release
            // Side-by-side clearance still owns any car overlapping our
            // existing footprint, including the look-ahead buffer.
            && bumper >= crate::interaction::SIDE_KEEP_OUT_LONG_MARGIN_M
            && fresh
            && self.ownership
            && i.mode == DriverMode::FreeAir
            && self.return_decision == "path_in_motion"
            && ((floor && congesting) || continuing_feedback)
            && held_alignment(i, env, offset);
        // Reacquire proof for the same interrupted release, never a different peer.
        // When the two cars exchange sides along a bend, the settled path can still
        // be the same blocked return. Do not wait for a second collapse to 15 m/s.
        let same_alignment = self.alignment_pair == Some((since, peer.id))
            && self.return_decision == "traffic"
            && bumper >= crate::interaction::SIDE_KEEP_OUT_LONG_MARGIN_M
            && p.t - width >= -frame.width_right
            && p.t + width <= frame.width_left
            && in_response_gap
            && v < current * PACE_MIN;
        let broken_feedback = (self.return_decision == "traffic" || alignment)
            && ((floor && congesting) || continuing_feedback || same_alignment)
            && i.view.cars().iter().all(|c| {
                let ds = ahead(c);
                if ds < 0.0 || in_pit(c) {
                    return true;
                }
                let (l, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let closing = v - c.s_dot;
                let decel = env.a_brake.max(LOOK_REF_DECEL_MPS2) + LON_ACCEL_ALLOWANCE;
                let compression = (closing * response + 0.5 * decel * response * response).max(0.0);
                ds - compression > length + l + v * response
                    && (ds > ahead_limit
                        || (closing <= -NEAR_CLOSING_MPS && c.yaw_rel.abs() <= 0.25))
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
                        .clone()
                        .into_iter()
                        .all(|(ds, c)| c.id != opponent && separated_follower(i, env, side, age, ds, c))))
        {
            let proof = RearProof {
                since,
                peer: peer.id,
                last: i.tick,
                feedback: broken_feedback,
                continuation: false,
                started: prior.map_or(i.tick, |prev| prev.started),
            };
            self.rear_proof = Some(proof);
            reacquiring = same_alignment && broken_feedback;
            if proof.ready() {
                if alignment {
                    self.alignment_pair = Some((since, peer.id));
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
                }
                self.decision = "release_rear_progress";
                return;
            }
        }
        let extend=self.diag_release_ego.is_some_and(|_| std::env::var_os("RACING_TRACE_RELEASE_EXTEND").is_some());
        let focus=self.diag_release_ego.is_some_and(|ego| {
            if extend { matches!((ego,i.tick),(9,5258..=5276)) }
            else if std::env::var_os("RACING_TRACE_RELEASE_FOCUS").is_some() {
                matches!((ego,i.tick),(9,5334..=5376)|(20,5508..=5556)|(20,5970..=6030))
            } else { matches!(ego,9|14|20) }
        });
        if focus && (4800..6400).contains(&i.tick) && v<23.
            && (std::env::var_os("RACING_TRACE_RELEASE_IDENTITY").is_none()
                || std::env::var_os("RACING_TRACE_RELEASE_FOCUS").is_some())
        {
            if let Some((owner,crate::lateral::LateralPath::Offset(path)))=env.lateral {
                use crate::lateral::LateralPath;
                let ego=self.diag_release_ego.unwrap();
                let s0=i.track.wrap_s(p.s);
                let actual=LateralPath::Offset(path);
                let end=i.track.wrap_s(path.start_s+path.l_trans);
                let left=i.track.signed_delta_s(s0,end);
                let raw=|s|env.trajectory.t_at(s)+actual.dt(i.track,s);
                let clipped=clamp_target(env.corridor,Some(env.ego_half_width),s0,raw(s0));
                let error_raw=p.t-raw(s0);
                let error_clip=p.t-clipped;
                let inspect=|s:f64| {
                    let c=i.track.frame_at(s);
                    let psi=(env.trajectory.heading_offset_at(s).dtan()+actual.dt1(i.track,s)).datan();
                    let (l,w)=projected_half_extents(env.ego_half_length,env.ego_half_width,psi);
                    let k=actual.kappa_path(i.track,env.trajectory,s);
                    let (white_lo,white_hi)=env.corridor.white_bounds(s);
                    let (road_lo,road_hi)=env.corridor.limit_bounds(s);
                    [s,raw(s),clamp_target(env.corridor,Some(env.ego_half_width),s,raw(s)),
                        l,w.max(width),white_lo,white_hi,road_lo,road_hi,k,
                        i.speed_profile.v_at(s),env.envelope.drive_accel(v,0.,1.,k),
                        0.95*env.envelope.max_lat_accel(v,0.,1.,k.signum()),
                        c.width_left,c.width_right]
                };
                let normal_span=left.max(0.)+super::HOLD_PROBE_M;
                // Inspect the already-owned constant part beyond the endpoint,
                // not a trajectory or speed grant. A caller still has to distinguish
                // the live completed authority from a hypothetical continuation.
                let span=if extend {
                    normal_span.max(v*(age+env.tau+env.reaction_time.max(MIN_PREVIEW_S))+3.)
                } else { normal_span };
                let n=span.ceil() as usize;
                let full=(0..=n).map(|j|inspect(i.track.wrap_s(p.s+span*j as f64/n.max(1) as f64)))
                    .collect::<Vec<_>>();
                let current=path.dt(i.track,s0);
                let all_peers = i.view.cars().iter().filter(|q|ahead(q).abs()<=45. || q.id==peer.id)
                    .filter(|q|!in_pit(q)).map(|c| (c.id+1,ahead(c),c.t,c.s_dot,c.t_dot,c.yaw_rel,c.half_length,c.half_width,
                        separated_follower(i,env,side,age,ahead(c),c))).collect::<Vec<_>>();
                eprintln!("release_full,{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:?},{:?},{:?},{:?}",
                    i.tick,ego+1,s0,p.t,v,offset,env.scenario_offset,current,path.target,left,error_raw,error_clip,
                    env.a_brake,env.tau,env.reaction_time,age,owner,
                    [drifting_out,holding_clear,alignment,fresh,i.early_field,
                    held_alignment(i,env,offset),continuation_clear(i,env,side,age,offset,width,&in_pit),
                    self.return_decision=="path_in_motion"],
                    (peer.id+1,opponent+1,i.mode,(peer.s_dot-ABORT_DROP_MPS).max(YIELD_FLOOR_MPS),
                    p.sideslip,p.heading_error,all_peers),full);
            }
        }
        if focus && (4920..6400).contains(&i.tick) && v<23.
            && std::env::var_os("RACING_TRACE_RELEASE_IDENTITY").is_some()
        {
            if let Some((owner,crate::lateral::LateralPath::Offset(path)))=env.lateral {
                let ego=self.diag_release_ego.unwrap();
                let s0=i.track.wrap_s(p.s);
                let response=age+env.tau+env.reaction_time;
                let runway=look_ahead(p.speed).max(p.speed*response);
                let nearby=i.view.cars().iter().filter_map(|q| {
                    let ds=ahead(q);
                    let gap=runway+env.ego_half_length+q.half_length;
                    if in_pit(q) { return None; }
                    let closing=if ds>=0. { (p.speed-q.s_dot).max(0.) } else {(q.s_dot-p.speed).max(0.)};
                    let reserve=if ds>=0. {ds-gap-closing*response-0.5*LON_ACCEL_ALLOWANCE*response*response}
                                else {-ds-gap-closing*response};
                    (reserve<0.).then(|| (q.id+1,ds,q.t,closing,reserve,
                        separated_follower(i,env,side,age,ds,q)))
                }).collect::<Vec<_>>();
                eprintln!("identity_release,{},{},{},{},{},{},{},{},{},{},{},{},{:?},{:?},{:?}",
                    i.tick,ego+1,s0,v,offset,path.start_offset,path.target,path.dt(i.track,s0),
                    i.track.signed_delta_s(s0,i.track.wrap_s(path.start_s+path.l_trans)),
                    peer.id+1,runway,response,owner,
                    [held_alignment(i,env,offset),held_alignment(i,env,path.target),
                    continuation_clear(i,env,side,age,offset,width,&in_pit),
                    continuation_clear(i,env,side,age,path.target,width,&in_pit)],
                    nearby);
            }
        }
        // G2 amendment 4c: ownership-on does not ratchet the cap down below
        // 15 m/s when we have already slowed further.
        if let Some(ego)=self.diag_release_ego.filter(|_| {
            (4500..6750).contains(&i.tick) && i.tick%6==0
            && self.return_decision=="path_in_motion" && v<27.
        }) {
            let route=env.lateral.map(|(owner,path)| {
                let s0=i.track.wrap_s(p.s);
                let raw=|s|env.trajectory.t_at(s)+path.dt(i.track,s);
                let actual=|s|clamp_target(env.corridor,Some(env.ego_half_width),s,raw(s));
                let error=p.t-actual(s0);
                let react=age+env.reaction_time.max(MIN_PREVIEW_S);
                let own_age=(env.reaction_time/SIM_DT).ceil()*SIM_DT;
                let geom=(0..=8).map(|k| {
                    let dt=react*f64::from(k)/8.;
                    let s=i.track.wrap_s(s0+v*(own_age+dt));
                    let part=actual(s)+error;
                    let nominal=raw(s)+error;
                    let psi=(env.trajectory.heading_offset_at(s).dtan()+path.dt1(i.track,s)).datan();
                    let (hu,wu)=projected_half_extents(env.ego_half_length,env.ego_half_width,psi);
                    let (lo,hi)=env.corridor.white_bounds(s);
                    let lim=env.corridor.limit_bounds(s);
                    [dt,s,part,nominal,hu,wu,lo,hi,lim.0,lim.1]
                }).collect::<Vec<_>>();
                (owner, path.target(), path.dt(i.track,s0), path.is_complete(i.track,s0),
                    held_alignment(i,env,offset),continuation_clear(i,env,side,age,offset,width,&in_pit),age,own_age,geom)
            });
            let actual=peers.clone().map(|(ds,c)| {
                (c.id+1,ds,c.t,c.s_dot,c.t_dot,c.yaw_rel,c.half_length,c.half_width,separated_follower(i,env,side,age,ds,c))
            }).collect::<Vec<_>>();
            let front=i.view.cars().iter().filter(|c|ahead(c)>=0.&&ahead(c)<ahead_limit)
                .map(|c|(c.id+1,ahead(c),c.t,c.s_dot,c.t_dot,c.yaw_rel,c.half_length,c.half_width)).collect::<Vec<_>>();
            eprintln!("move_rel,{},{},{},{},{},{},{},{},{},{:?},{:?},{:?},{:?},{:?},{:?},{:?}",
                i.tick,ego+1,opponent+1,peer.id+1,p.s,p.t,v,peer.s_dot,
                (peer.s_dot-ABORT_DROP_MPS).max(YIELD_FLOOR_MPS),i.mode,
                i.lead.map(|x|x+1),[fresh,i.early_field,self.clear_road_release,holding_clear,
                backing_up,drifting_out,alignment,broken_feedback,in_response_gap],
                route,actual,front,self.rear_proof);
        }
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
