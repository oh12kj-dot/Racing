//! A1 (`docs/attack-defence-contract.md` 2.2): the follower's look. A car in Pressure, in the tow of a car ahead on a
//! straight before a heavy braking zone, moves once to the inside of the next corner by `a = lerp(0.4, 0.9,
//! overtaking_skill)` m (still in the leader's path), holds it for [`T_LOOK_HOLD_S`] and is back on its line before the
//! leader's braking point less the set-up window. The times are worked back from that deadline (registered design
//! values): `s_ret = s_brake - v (T_SETUP_S + 0.5) - l(v)`, `s_out = s_ret - v T_LOOK_HOLD_S - l(v)`. It never
//! starts late. It produces only a lateral target offset and draws no random number.
//!
//! Modes: 0 off (no code runs, bitwise), 1 dry (evaluates and records, never acts), 2 on,
//! 3 GT3 tactical look after sustained following.

use crate::attack::{braking_ahead, braking_zone_key, corner_ahead, decreasing, KAPPA_STRAIGHT};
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
const GT3_TACTICAL_MODE: u8 = 3;
const TACTICAL_WAKE_S: f64 = 6.0;
const TACTICAL_HOLD_S: f64 = 0.45;
const TACTICAL_SPEED_DELTA_MPS: f64 = 2.0;
const TACTICAL_MIN_GAP_M: f64 = 5.0;
// Use the small end of the normal look range to stay close to the tow.
const TACTICAL_OFFSET_M: f64 = 0.4;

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
    tactical_done: bool,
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
            self.counters.events.push(LookEvent {
                kind,
                tick: i.tick,
                opponent,
                s: i.s,
                v: i.v,
                offset,
                d_brake,
            });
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
            let unsafe_tactical =
                self.mode == GT3_TACTICAL_MODE && !Self::tactical_clear(i, s, a.opponent, a.offset);
            if i.blocked || !still || unsafe_tactical {
                self.active = None;
                self.counters.released_early += 1;
                self.record(
                    2,
                    i,
                    a.opponent,
                    a.offset,
                    track.signed_delta_s(s, a.brake_s),
                );
                return None;
            }
            if track.signed_delta_s(s, a.s_ret) <= 0.0 {
                self.active = None;
                self.counters.returned += 1;
                self.record(
                    1,
                    i,
                    a.opponent,
                    a.offset,
                    track.signed_delta_s(s, a.brake_s),
                );
                if a.travelled < a.l_out {
                    self.counters.late_return += 1;
                    self.record(
                        3,
                        i,
                        a.opponent,
                        a.offset,
                        track.signed_delta_s(s, a.brake_s),
                    );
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
            self.tactical_done = false;
            self.counters.refused[0] += 1;
            return None;
        };
        let (_, own_hw) = projected_half_extents(i.ego_half_length, i.ego_half_width, 0.0);
        let leader = i
            .cars
            .iter()
            .find(|c| c.id == opp && c.ds > 0.0)
            .filter(|c| {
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
            self.tactical_done = false;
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
        if self.mode == GT3_TACTICAL_MODE {
            return self.tactical_step(i, s, v, leader);
        }
        let Some((d0, d1)) = heavy_zone_ahead(track, i.profile, s, i.apex_end) else {
            self.counters.refused[2] += 1;
            return None;
        };
        let key = braking_zone_key(track, i.profile, s + d0);
        if self.done_key == Some(key) {
            return None;
        }
        let a_mag = 0.4 + 0.5 * i.overtaking_skill.clamp(0.0, 1.0);
        let l = offset_transition_length(a_mag, v, i.reaction_time, i.envelope);
        let d_ret = d0 - v * (T_SETUP_S + 0.5) - l;
        let d_out = d_ret - v * T_LOOK_HOLD_S - l;
        if d_out > 0.0 {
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
        let corner = corner_ahead(track, i.trajectory, s, d0, d1);
        let sign = if corner.inside_sign < 0.0 { -1.0 } else { 1.0 };
        // Room: the inside limit along the move, less the body and the margin.
        let q_l = leader.t - i.trajectory.t_at(track.wrap_s(s + leader.ds));
        let target = q_l + sign * a_mag;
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
        let q_e = i.t - i.trajectory.t_at(s);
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

    fn tactical_step(
        &mut self,
        i: &LookInput<'_>,
        s: f64,
        v: f64,
        leader: &PerceivedCar,
    ) -> Option<f64> {
        if self.tactical_done
            || f64::from(self.wake_ticks) * i.dt < TACTICAL_WAKE_S
            // Preserve a closing run for the attack state machine. Moving
            // the lateral path during a run blocks the commit check.
            || !(0.0..=TACTICAL_SPEED_DELTA_MPS).contains(&(leader.s_dot - i.v))
        {
            return None;
        }
        let track = i.track;
        let ahead = braking_ahead(track, i.profile, s);
        let (d_brake, d_end) = (ahead.start?, ahead.end?);
        if ahead.in_zone {
            return None;
        }
        let q_e = i.t - i.trajectory.t_at(s);
        let q_l = leader.t - i.trajectory.t_at(track.wrap_s(s + leader.ds));
        let corner = corner_ahead(track, i.trajectory, s, d_brake, d_end);
        let first_sign = if corner.inside_sign < 0.0 { -1.0 } else { 1.0 };
        let anticipated_v = v + 8.0;
        for sign in [first_sign, -first_sign] {
            let target = sign * TACTICAL_OFFSET_M;
            if (target - q_l).abs() <= (q_e - q_l).abs()
                || sign * (target - q_e) <= 0.0
                || !Self::tactical_clear(i, s, leader.id, target)
            {
                continue;
            }
            let l_out =
                offset_transition_length(target - q_e, anticipated_v, i.reaction_time, i.envelope);
            let l_back =
                offset_transition_length(target, anticipated_v, i.reaction_time, i.envelope);
            let d_ret = l_out + anticipated_v * TACTICAL_HOLD_S;
            let d_finish = d_ret + l_back;
            if d_finish + anticipated_v * (T_SETUP_S + 0.5) + leader.ds + 5.0 > d_brake
                || !Self::tactical_fits(i, s, d_finish, q_e, target)
            {
                continue;
            }
            self.tactical_done = true;
            self.counters.started += 1;
            self.record(0, i, leader.id, target, d_brake);
            self.active = Some(Active {
                opponent: leader.id,
                offset: target,
                s_ret: track.wrap_s(s + d_ret),
                l_out,
                travelled: 0.0,
                brake_s: track.wrap_s(s + d_brake),
            });
            return Some(target);
        }
        None
    }

    fn tactical_fits(i: &LookInput<'_>, s: f64, distance: f64, current: f64, target: f64) -> bool {
        let width = i.ego_half_width + ENGAGEMENT_LIMIT_MARGIN_M;
        let lo = current.min(target).min(0.0) - width;
        let hi = current.max(target).max(0.0) + width;
        let steps = (distance / 5.0).ceil() as usize;
        (0..=steps).all(|k| {
            let station = i.track.wrap_s(s + (5.0 * k as f64).min(distance));
            let (right, left) = i.corridor.limit_bounds(station);
            let reference = i.trajectory.t_at(station);
            i.trajectory.curvature_at(station).abs() < KAPPA_STRAIGHT
                && !decreasing(i.track, i.profile, station)
                && reference + lo >= right
                && reference + hi <= left
        })
    }

    fn tactical_clear(i: &LookInput<'_>, s: f64, opponent: u32, target: f64) -> bool {
        let current = i.t - i.trajectory.t_at(s);
        let lo = current.min(target).min(0.0) - i.ego_half_width - 0.6;
        let hi = current.max(target).max(0.0) + i.ego_half_width + 0.6;
        let mut leader_clear = false;
        for car in i.cars {
            let (half_length, half_width) =
                projected_half_extents(car.half_length, car.half_width, car.yaw_rel);
            if car.id == opponent {
                let gap = car.ds - half_length - i.ego_half_length;
                let closing = (i.v - car.s_dot).max(0.0);
                leader_clear = gap - closing >= TACTICAL_MIN_GAP_M;
            } else {
                let station = i.track.wrap_s(s + car.ds);
                let q = car.t - i.trajectory.t_at(station);
                let reach = half_width + car.t_dot.abs();
                // Keep 15 m clear behind throughout a five-second approach.
                // A receding car should not enlarge the exclusion distance.
                let near = if car.ds < 0.0 {
                    -car.ds <= 15.0 + 5.0 * (car.s_dot - i.v).max(0.0)
                } else {
                    car.ds < TRAFFIC_SPAN_M + (car.s_dot - i.v).abs()
                };
                if near && q + reach >= lo && q - reach <= hi {
                    return false;
                }
            }
        }
        leader_clear
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_vehicle::VehicleParams;

    #[test]
    fn tactical_look_checks_traffic_and_starts_once_per_pressure_episode() {
        let track = sim_track::load_track(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .unwrap();
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .unwrap();
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        let leader = PerceivedCar {
            id: 1,
            ds: 13.0,
            t: 0.0,
            s_dot: 20.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.0,
            half_width: 0.9,
        };
        let mut cars = [
            leader,
            PerceivedCar {
                id: 2,
                ds: -12.0,
                ..leader
            },
        ];
        let step = |look: &mut Look, s, cars: &[PerceivedCar]| {
            look.step(&LookInput {
                tick: 0,
                track: &track,
                trajectory: &trajectory,
                corridor: &corridor,
                profile: &profile,
                s,
                t: trajectory.t_at(s),
                v: 20.0,
                dt: 0.05,
                ego_half_length: 2.0,
                ego_half_width: 0.9,
                overtaking_skill: 0.5,
                reaction_time: 0.25,
                envelope: &envelope,
                pressure_opponent: Some(1),
                blocked: false,
                cars,
                apex_end: false,
            })
        };
        let mut look = Look {
            mode: GT3_TACTICAL_MODE,
            wake_ticks: 120,
            wake_opp: Some(1),
            ..Look::default()
        };
        let s = (0..(track.length() / 5.0) as usize)
            .map(|k| 5.0 * k as f64)
            .find(|&s| {
                let mut probe = look.clone();
                let leader = PerceivedCar {
                    t: trajectory.t_at(track.wrap_s(s + 13.0)),
                    ..leader
                };
                step(&mut probe, s, &[leader]).is_some()
            })
            .expect("a straight long enough for a tactical look");
        cars[0].t = trajectory.t_at(track.wrap_s(s + cars[0].ds));
        cars[1].t = trajectory.t_at(track.wrap_s(s + cars[1].ds));
        let rear = PerceivedCar {
            ds: -35.0,
            t: trajectory.t_at(track.wrap_s(s - 35.0)),
            ..cars[1]
        };
        assert!(step(&mut look.clone(), s, &[cars[0], rear]).is_some());
        assert_eq!(
            step(
                &mut look.clone(),
                s,
                &[
                    cars[0],
                    PerceivedCar {
                        s_dot: 24.0,
                        ..rear
                    }
                ]
            ),
            None
        );
        assert_eq!(
            step(
                &mut look.clone(),
                s,
                &[
                    cars[0],
                    PerceivedCar {
                        s_dot: 25.0,
                        ..rear
                    }
                ]
            ),
            None
        );
        let mut early = look.clone();
        assert_eq!(
            step(
                &mut look.clone(),
                s,
                &[PerceivedCar {
                    s_dot: 19.5,
                    ..cars[0]
                }]
            ),
            None
        );
        early.wake_ticks = 118;
        assert_eq!(step(&mut early, s, &cars[..1]), None);
        assert_eq!(step(&mut look, s, &cars), None);
        assert_eq!(
            step(&mut look, s, &cars[..1]).unwrap().abs(),
            TACTICAL_OFFSET_M
        );
        assert_eq!(step(&mut look, s, &cars), None);
        assert_eq!(look.counters.released_early, 1);
        assert_eq!(step(&mut look, s, &cars[..1]), None);
        assert_eq!(look.counters.started, 1);
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
