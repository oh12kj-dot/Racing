//! A1 (`docs/attack-defence-contract.md` 2.2): the follower's look. A car in Pressure, in the tow of a car ahead on a
//! straight before a heavy braking zone, moves once to the inside of the next corner by `a = lerp(0.4, 0.9,
//! overtaking_skill)` m (still in the leader's path), holds it for [`T_LOOK_HOLD_S`] and is back on its line before the
//! leader's braking point less the set-up window. The times are worked back from that deadline (registered design
//! values): `s_ret = s_brake - v (T_SETUP_S + 0.5) - l(v)`, `s_out = s_ret - v T_LOOK_HOLD_S - l(v)`. It never
//! starts late. It produces only a lateral target offset and draws no random number.
//!
//! Modes: 0 off, 1 dry, 2 original look, 3 a visible pursuit look with held-up pace evidence.

use crate::attack::{braking_ahead, braking_zone_key, corner_ahead, KAPPA_STRAIGHT};
use crate::engagement::T_SETUP_S;
use crate::lateral::ENGAGEMENT_LIMIT_MARGIN_M;
use crate::ownership::heavy_zone_ahead;
use crate::perception::PerceivedCar;
use crate::planner::offset_transition_length;
use crate::traffic_gate::projected_half_extents;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::Track;

/// How long the look is held after the move out [s].
pub const T_LOOK_HOLD_S: f64 = 1.5;
/// The look needs this long in the tow first [s].
const WAKE_MIN_S: f64 = 1.0;
/// The leader is "ahead in the tow" within this time gap (bumper to bumper) [s].
const TOW_GAP_S: f64 = 0.6;
/// Lateral slack for "in the leader's path" beyond the two half widths [m].
const IN_PATH_SLACK_M: f64 = 0.5;
/// Cars this close along the track (other than the leader) beside the move make it unsafe [m].
const TRAFFIC_SPAN_M: f64 = 40.0;
/// A start later than this past `s_out` is not made [s].
const LATE_START_S: f64 = 0.5;
const EVENTS_MAX: usize = 512;

/// One look event, for attribution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookEvent {
    /// 0 started (or, in dry mode, would have started), 1 returned at `s_ret`, 2 released early (blocked, the
    /// engagement moved on), 3 the return was late (the path was not complete at `s_ret`).
    pub kind: u8,
    /// Sim tick.
    pub tick: u64,
    /// The leader.
    pub opponent: u32,
    /// Station [m] and speed [m/s].
    pub s: f64,
    /// Speed [m/s].
    pub v: f64,
    /// The offset asked for [m].
    pub offset: f64,
    /// Distance to the zone's braking point [m].
    pub d_brake: f64,
}

/// Counters of one driver.
#[derive(Clone, Debug, Default)]
pub struct LookCounters {
    /// Looks started (mode 2) or that would have started (mode 1).
    pub started: u32,
    /// Returns at `s_ret`.
    pub returned: u32,
    /// Early releases.
    pub released_early: u32,
    /// Returns whose path was not complete at `s_ret` (A1-1 risk).
    pub late_return: u32,
    /// Refusals: [not_pressure, not_straight, no_zone, no_leader, no_wake, no_room, traffic, too_late, not_yet].
    pub refused: [u32; 9],
    /// Zones seen in Pressure with the conditions met (K7).
    pub events: Vec<LookEvent>,
}

#[derive(Clone, Copy, Debug)]
struct Active {
    opponent: u32,
    offset: f64,
    /// The station where the return starts.
    s_ret: f64,
    /// The planner's transition length of the move out [m].
    l_out: f64,
    /// Distance travelled since the start [m].
    travelled: f64,
    brake_s: f64,
}

/// The follower's look (per driver).
#[derive(Clone, Debug, Default)]
pub(crate) struct Look {
    mode: u8,
    active: Option<Active>,
    done_key: Option<i64>,
    wake_ticks: u32,
    wake_opp: Option<u32>,
    pub counters: LookCounters,
}

pub(crate) struct LookInput<'a> {
    pub tick: u64,
    pub track: &'a Track,
    pub trajectory: &'a Trajectory,
    pub corridor: &'a Corridor,
    pub profile: &'a SpeedProfile,
    pub s: f64,
    pub t: f64,
    pub v: f64,
    pub dt: f64,
    pub ego_half_length: f64,
    pub ego_half_width: f64,
    pub pace_surplus: f64,
    pub overtaking_skill: f64,
    pub reaction_time: f64,
    pub envelope: &'a PerformanceEnvelope,
    /// The engagement's Pressure opponent (`None` outside Pressure).
    pub pressure_opponent: Option<u32>,
    /// Avoidance, yielding, pit, retirement, hazard, an attack, a rejoin: no look.
    pub blocked: bool,
    pub cars: &'a [PerceivedCar],
    pub apex_end: bool,
}

impl Look {
    pub(crate) fn set_mode(&mut self, mode: u8) {
        self.mode = mode;
    }

    pub(crate) fn mode(&self) -> u8 {
        self.mode
    }

    fn record(&mut self, kind: u8, i: &LookInput<'_>, opponent: u32, offset: f64, d_brake: f64) {
        if self.counters.events.len() < EVENTS_MAX {
            self.counters.events.push(LookEvent { kind, tick: i.tick, opponent, s: i.s, v: i.v, offset, d_brake });
        }
    }

    /// One tick: the lateral target offset the look asks for, if any.
    pub(crate) fn step(&mut self, i: &LookInput<'_>) -> Option<f64> {
        if self.mode == 0 {
            return None;
        }
        let track = i.track;
        let v = i.v.max(1.0);
        let s = track.wrap_s(i.s);
        if let Some(mut a) = self.active {
            a.travelled += v * i.dt;
            let still = i.pressure_opponent == Some(a.opponent);
            if i.blocked || !still {
                self.active = None;
                self.counters.released_early += 1;
                self.record(2, i, a.opponent, a.offset, track.signed_delta_s(s, a.brake_s));
                return None;
            }
            if track.signed_delta_s(s, a.s_ret) <= 0.0 {
                self.active = None;
                self.counters.returned += 1;
                self.record(1, i, a.opponent, a.offset, track.signed_delta_s(s, a.brake_s));
                if a.travelled < a.l_out {
                    self.counters.late_return += 1;
                    self.record(3, i, a.opponent, a.offset, track.signed_delta_s(s, a.brake_s));
                }
                return None;
            }
            self.active = Some(a);
            return Some(a.offset);
        }
        // The tow: the leader is the engagement's Pressure opponent, ahead within the tow gap and in the path.
        let Some(opp) = i.pressure_opponent else {
            self.wake_ticks = 0;
            self.wake_opp = None;
            self.counters.refused[0] += 1;
            return None;
        };
        let (_, own_hw) = projected_half_extents(i.ego_half_length, i.ego_half_width, 0.0);
        let leader = i.cars.iter().find(|c| c.id == opp && c.ds > 0.0).filter(|c| {
            let gap = c.ds - c.half_length - i.ego_half_length;
            let (_, c_hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            gap <= TOW_GAP_S * v && (c.t - i.t).abs() < own_hw + c_hw + IN_PATH_SLACK_M
        });
        if leader.is_none() {
            self.wake_ticks = 0;
            self.counters.refused[3] += 1;
            return None;
        }
        if self.wake_opp != Some(opp) {
            self.wake_opp = Some(opp);
            self.wake_ticks = 0;
        }
        self.wake_ticks = self.wake_ticks.saturating_add(1);
        let leader = leader.unwrap();
        if i.blocked {
            return None;
        }
        if i.trajectory.curvature_at(s).abs() >= KAPPA_STRAIGHT {
            self.counters.refused[1] += 1;
            return None;
        }
        let zone = if self.mode == 3 {
            let ahead = braking_ahead(track, i.profile, s);
            if ahead.in_zone { None } else { ahead.start.zip(ahead.end) }
        } else {
            heavy_zone_ahead(track, i.profile, s, i.apex_end)
        };
        let Some((d0, d1)) = zone else {
            self.counters.refused[2] += 1;
            return None;
        };
        let key = braking_zone_key(track, i.profile, s + d0);
        if self.done_key == Some(key) {
            return None;
        }
        let looking_for_room = self.mode == 3;
        let a_mag = if looking_for_room {
            // The driver moves enough to see past the lead, but stays within its lateral
            // path and under normal following control. No move from mere proximity.
            let bumper_gap = leader.ds - i.ego_half_length - leader.half_length;
            if i.pace_surplus < 2.0 || bumper_gap < 5.0 || v < 32.0 || v - leader.s_dot < 0.25
                || leader.yaw_rel.abs() > 0.08 || leader.t_dot.abs() > 0.35
            {
                return None;
            }
            0.8 + 0.45 * i.overtaking_skill.clamp(0.0, 1.0)
        } else {
            0.4 + 0.5 * i.overtaking_skill.clamp(0.0, 1.0)
        };
        let l = offset_transition_length(a_mag, v, i.reaction_time, i.envelope);
        let d_ret = d0 - v * (T_SETUP_S + 0.5) - l;
        let hold = if looking_for_room { 0.85 } else { T_LOOK_HOLD_S };
        let d_out = d_ret - v * hold - l;
        let early_window = if looking_for_room { 0.7 * v } else { 0.0 };
        if d_out > early_window {
            self.counters.refused[8] += 1;
            return None;
        }
        if d_out < -LATE_START_S * v || d_ret <= 0.0 {
            self.done_key = Some(key);
            self.counters.refused[7] += 1;
            return None;
        }
        if (self.wake_ticks as f64) * i.dt < WAKE_MIN_S {
            self.counters.refused[4] += 1;
            return None;
        }
        if looking_for_room {
            // Don't compound a larger steering transition already built into the
            // base racing line. Check the full out/hold/return span in track coordinates.
            let q0 = i.trajectory.t_at(s);
            let span = d_ret + l;
            let samples = (span / 10.0).ceil().max(1.0) as usize;
            if (1..=samples).any(|j| {
                let st = track.wrap_s(s + span * j as f64 / samples as f64);
                (i.trajectory.t_at(st) - q0).abs() > 1.25
            }) {
                return None;
            }
        }
        let corner = corner_ahead(track, i.trajectory, s, d0, d1);
        let sign = if corner.inside_sign < 0.0 { -1.0 } else { 1.0 };
        // Room: the inside limit along the move, less the body and the margin.
        let q_l = leader.t - i.trajectory.t_at(track.wrap_s(s + leader.ds));
        let q_e = i.t - i.trajectory.t_at(s);
        let target = if looking_for_room {
            let lateral = q_e + sign * a_mag;
            // A second car in the wake must not turn a visibility look into an
            // uncommitted pass. The engagement still owns all real overtakes.
            if (lateral - q_l).abs() > own_hw + leader.half_width - 0.30 {
                return None;
            }
            lateral
        } else {
            q_l + sign * a_mag
        };
        let mut room = f64::INFINITY;
        let mut x = 0.0;
        while x <= d_ret.max(0.0) {
            let e = track.wrap_s(s + x);
            let (right, left) = i.corridor.limit_bounds(e);
            let bound = if sign > 0.0 { left } else { right };
            room = room.min(sign * (bound - i.trajectory.t_at(e)));
            x += 20.0;
        }
        if sign * target > room - (i.ego_half_width + ENGAGEMENT_LIMIT_MARGIN_M) {
            self.counters.refused[5] += 1;
            return None;
        }
        // Traffic: nobody but the leader beside the move.
        let lo = q_e.min(target) - 2.0 * i.ego_half_width - 0.6;
        let hi = q_e.max(target) + 2.0 * i.ego_half_width + 0.6;
        let busy = i.cars.iter().any(|c| {
            c.id != opp && c.ds.abs() < TRAFFIC_SPAN_M && {
                let q_c = c.t - i.trajectory.t_at(track.wrap_s(s + c.ds));
                q_c >= lo && q_c <= hi
            }
        });
        if busy {
            self.counters.refused[6] += 1;
            return None;
        }
        self.done_key = Some(key);
        self.counters.started += 1;
        self.record(0, i, opp, target, d0);
        if self.mode < 2 {
            return None;
        }
        self.active = Some(Active {
            opponent: opp,
            offset: target,
            s_ret: track.wrap_s(s + d_ret),
            l_out: l,
            travelled: 0.0,
            brake_s: track.wrap_s(s + d0),
        });
        Some(target)
    }
}
