//! The pit stop machine (Phase 6B, `docs/phase-6b-pits.md` section 4).
//!
//! Output is a speed cap, a steering aim in the bay and the box hold, which become controls
//! only. Without an instruction it is inert and nothing else in the Driver changes.

use crate::perception::{PerceivedCar, PerceivedSelf};
use sim_line::Trajectory;
use sim_math::wrap_angle;
use sim_track::Track;
use sim_vehicle::VehicleParams;

/// The bay path runs over this distance before and after the box [m].
const BAY_LENGTH_M: f64 = 20.0;
/// Planned deceleration into the box [m/s^2].
const BOX_DECEL_MPS2: f64 = 2.5;
/// The cap never falls below this before the car reaches the box, so it cannot stall short [m/s].
const BOX_CREEP_MPS: f64 = 1.0;
/// The car holds at this distance before the box [m].
const BOX_HOLD_D_M: f64 = 0.25;
/// Or when slower than `BOX_STOPPED_MPS` within this distance of the box [m].
const BOX_NEAR_M: f64 = 1.5;
const BOX_STOPPED_MPS: f64 = 0.3;
/// Speed cap while pulling out of the bay [m/s].
const LEAVE_CAP_MPS: f64 = 8.0;
/// The box cap acts within this distance before the box [m].
const BOX_CAP_RANGE_M: f64 = 200.0;
/// A car slower than this [m/s] ...
const PARKED_MPS: f64 = 0.5;
/// ... this close to the box line [m] is parked in a bay.
const PARKED_DT_M: f64 = 1.5;
/// Exit give-way (Amendment 2): the offset held off the line while a car is in the way [m] ...
const GIVE_WAY_OFFSET_M: f64 = 4.0;
/// ... for a car behind within this time gap [s] ...
const GIVE_WAY_GAP_S: f64 = 1.0;
/// ... or this distance, within which the car also lifts [m] ...
const GIVE_WAY_FLOOR_M: f64 = 25.0;
/// ... or closing to arrive within this time [s] ...
const GIVE_WAY_ARRIVE_S: f64 = 4.0;
/// ... or at most this far ahead [m] ...
const GIVE_WAY_AHEAD_M: f64 = 8.0;
/// ... on the merge side by at least this much; closer, the car has merged [m] ...
const GIVE_WAY_MERGED_DT_M: f64 = 1.5;
/// ... when the pit line this far ahead comes within the offset of it [s].
const GIVE_WAY_PREVIEW_S: f64 = 3.0;
/// Lifting: this much below the other car [m/s] ...
const GIVE_WAY_LIFT_MPS: f64 = 5.0;
/// ... never below this speed [m/s].
const GIVE_WAY_MIN_CAP_MPS: f64 = 15.0;
/// Pure-pursuit look-ahead: `max(MIN, v * TIME)`.
const AIM_MIN_M: f64 = 7.0;
const AIM_TIME_S: f64 = 0.6;

/// The race control's pit call for one car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitInstruction {
    /// The box station `s` [m].
    pub box_s: f64,
    /// The box's lateral offset from the fast lane [m].
    pub box_offset_m: f64,
    /// The crew has released the car.
    pub released: bool,
}

/// Phase of a pit stop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PitPhase {
    /// On the way to the box.
    #[default]
    Approach,
    /// Stationary in the box.
    Hold,
    /// Released, driving out.
    Leave,
}

/// One tick's command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PitCommand {
    /// Speed cap [m/s].
    pub(crate) speed_cap: Option<f64>,
    /// In the bay: the path [`PitMachine::steer_to`] pursues.
    pub(crate) bay_t: Option<BayAim>,
    /// Output the stationary-hold controls.
    pub(crate) hold: bool,
    /// The limiter's speed in its zone (Amendment 2): no throttle at or above it [m/s].
    pub(crate) limiter: Option<f64>,
}

/// What the exit give-way asks of this tick (Amendment 2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GiveWay {
    /// Scenario offset held off the line [m].
    pub(crate) offset: f64,
    /// Speed cap when lifting [m/s].
    pub(crate) cap: Option<f64>,
}

/// The throttle after the limiter.
#[inline]
pub(crate) fn limited_throttle(throttle: f64, speed: f64, limiter: Option<f64>) -> f64 {
    match limiter {
        Some(l) if speed >= l => 0.0,
        _ => throttle,
    }
}

/// Whether car `c` is in the way of merging, and the lift it asks for: `Some(cap)`.
/// `ego_t` is the car's own `t`, `path_ahead_t` the pit line's `t` at the preview.
fn merge_conflict(
    ego_t: f64,
    ego_v: f64,
    path_ahead_t: f64,
    c: &PerceivedCar,
) -> Option<Option<f64>> {
    let on_merge_side = ego_t - c.t >= GIVE_WAY_MERGED_DT_M;
    let reach = GIVE_WAY_FLOOR_M
        .max(c.s_dot.max(0.0) * GIVE_WAY_GAP_S)
        .max((c.s_dot - ego_v) * GIVE_WAY_ARRIVE_S);
    let in_gate = c.ds <= GIVE_WAY_AHEAD_M && c.ds >= -reach;
    let path_meets = path_ahead_t - c.t < GIVE_WAY_OFFSET_M;
    (on_merge_side && in_gate && path_meets).then(|| {
        (c.ds >= -GIVE_WAY_FLOOR_M).then(|| (c.s_dot - GIVE_WAY_LIFT_MPS).max(GIVE_WAY_MIN_CAP_MPS))
    })
}

/// The bay path of this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BayAim {
    /// Fast lane `t` at the car [m].
    lane_t: f64,
    /// Box offset [m].
    offset: f64,
    /// Distance from the car to the box along `s` [m]: positive before it.
    d: f64,
}

#[inline]
fn smoothstep(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl BayAim {
    /// Offset of the bay path at distance `d` before the box (negative: after it).
    fn offset_at(&self, d: f64) -> f64 {
        self.offset * smoothstep(1.0 - d.abs() / BAY_LENGTH_M)
    }
}

pub(crate) struct PitMachine {
    phase: Option<PitPhase>,
    /// `2 * wheelbase` over the maximum road wheel angle.
    steer_gain: f64,
}

impl PitMachine {
    pub(crate) fn new(params: &VehicleParams) -> PitMachine {
        PitMachine {
            phase: None,
            steer_gain: 2.0 * params.dimensions.wheelbase / params.steering.max_steer_angle,
        }
    }

    pub(crate) fn phase(&self) -> Option<PitPhase> {
        self.phase
    }

    /// One decision tick. `s` and `speed` are the driver's own position and speed.
    pub(crate) fn update(
        &mut self,
        instruction: Option<&PitInstruction>,
        track: &Track,
        s: f64,
        speed: f64,
    ) -> Option<PitCommand> {
        let Some(i) = instruction else {
            self.phase = None;
            return None;
        };
        let d = track.signed_delta_s(s, i.box_s);
        let lane_t = track.pit_lane().map_or(0.0, |p| p.lane_t);
        // Amendment 1: the limiter is an absolute speed in its zone, whatever raises the target.
        let limiter = track
            .pit_lane()
            .filter(|p| p.in_cap_zone(s, track.length()))
            .map(|p| p.cap_mps);
        let capped = |c: Option<f64>| match (c, limiter) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let mut phase = self.phase.unwrap_or_default();
        if phase == PitPhase::Approach
            && d.abs() <= BOX_NEAR_M * 4.0
            && (d <= BOX_HOLD_D_M || (speed < BOX_STOPPED_MPS && d.abs() <= BOX_NEAR_M))
        {
            phase = PitPhase::Hold;
        }
        if phase == PitPhase::Hold && i.released {
            phase = PitPhase::Leave;
        }
        self.phase = Some(phase);
        let aim = BayAim {
            lane_t,
            offset: i.box_offset_m,
            d,
        };
        Some(match phase {
            PitPhase::Approach => PitCommand {
                speed_cap: capped((0.0..BOX_CAP_RANGE_M).contains(&d).then(|| {
                    (2.0 * BOX_DECEL_MPS2 * d.max(0.0))
                        .sqrt()
                        .max(BOX_CREEP_MPS)
                })),
                bay_t: (0.0..=BAY_LENGTH_M).contains(&d).then_some(aim),
                hold: false,
                limiter,
            },
            PitPhase::Hold => PitCommand {
                speed_cap: Some(0.0),
                bay_t: None,
                hold: true,
                limiter,
            },
            PitPhase::Leave => {
                let in_bay = d < 0.0 && -d <= BAY_LENGTH_M;
                PitCommand {
                    speed_cap: capped(in_bay.then_some(LEAVE_CAP_MPS)),
                    bay_t: in_bay.then_some(aim),
                    hold: false,
                    limiter,
                }
            }
        })
    }

    /// The exit give-way of this tick (Amendment 2): `None` unless a car is in the way of the
    /// merge. Perception only; it acts through the scenario offset and the speed cap.
    pub(crate) fn give_way(
        &self,
        cars: impl Iterator<Item = PerceivedCar>,
        track: &Track,
        trajectory: &Trajectory,
        p: &PerceivedSelf,
    ) -> Option<GiveWay> {
        if self.phase != Some(PitPhase::Leave) {
            return None;
        }
        let def = track.pit_lane()?;
        if track.signed_delta_s(def.limit_end_s, p.s) < 0.0 {
            return None;
        }
        // Until the offset fits inside the white line the road is apart from the track.
        let s_now = track.wrap_s(p.s);
        if trajectory.t_at(s_now) + GIVE_WAY_OFFSET_M > track.frame_at(s_now).width_left {
            return None;
        }
        let path_ahead_t =
            trajectory.t_at(track.wrap_s(p.s + p.speed.max(0.0) * GIVE_WAY_PREVIEW_S));
        let mut out = None;
        for c in cars {
            if let Some(lift) = merge_conflict(p.t, p.speed, path_ahead_t, &c) {
                let g = out.get_or_insert(GiveWay {
                    offset: GIVE_WAY_OFFSET_M,
                    cap: None,
                });
                g.cap = match (g.cap, lift) {
                    (Some(a), Some(b)) => Some(f64::min(a, b)),
                    (a, b) => a.or(b),
                };
            }
        }
        out
    }

    /// Whether a perceived car stands in a pit bay (Amendment 1): a driver pulling in or out does
    /// not brake for it, the bays are laid out to clear it.
    pub(crate) fn parked_in_bay(track: &Track, t: f64, s_dot: f64) -> bool {
        track
            .pit_lane()
            .is_some_and(|p| s_dot.abs() < PARKED_MPS && (t - p.box_t).abs() <= PARKED_DT_M)
    }

    /// The steering command that pursues the bay path. `psi` is the body yaw from the tangent.
    pub(crate) fn steer_to(&self, aim: BayAim, p: &PerceivedSelf, psi: f64) -> f64 {
        let ahead = AIM_MIN_M.max(p.speed.max(0.0) * AIM_TIME_S);
        let d_aim = aim.d - ahead;
        // Before the box the path ends at the box line; pursuing past it stays on it.
        let approach = aim.d >= 0.0;
        let off = if approach && d_aim < 0.0 {
            aim.offset
        } else {
            aim.offset_at(d_aim)
        };
        let alpha = wrap_angle((aim.lane_t + off - p.t).atan2(ahead) - psi);
        // A bearing to the left (positive) needs a left (negative) steering command.
        (-self.steer_gain * alpha.sin() / ahead).clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bay_path_ends_on_the_box_and_starts_on_the_lane() {
        let a = BayAim {
            lane_t: 15.0,
            offset: 5.0,
            d: 0.0,
        };
        assert_eq!(a.offset_at(0.0), 5.0);
        assert_eq!(a.offset_at(BAY_LENGTH_M), 0.0);
        assert_eq!(a.offset_at(-BAY_LENGTH_M), 0.0);
        assert!(a.offset_at(10.4) < 2.6, "clears the neighbouring car's bay");
    }

    fn car(ds: f64, t: f64, s_dot: f64) -> PerceivedCar {
        PerceivedCar {
            id: 1,
            ds,
            t,
            s_dot,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.3,
            half_width: 1.0,
        }
    }

    #[test]
    fn a_car_on_the_line_behind_stops_the_merge_and_a_close_one_makes_it_lift() {
        // 40 m behind at 50 m/s: within 1 s, no lift.
        assert_eq!(
            merge_conflict(-1.0, 45.0, -5.0, &car(-40.0, -6.5, 50.0)),
            Some(None)
        );
        // 10 m behind: lift to 5 below it.
        assert_eq!(
            merge_conflict(-1.0, 45.0, -5.0, &car(-10.0, -6.5, 50.0)),
            Some(Some(45.0))
        );
        // Alongside and a slow car: the cap has a floor.
        assert_eq!(
            merge_conflict(-1.0, 45.0, -5.0, &car(5.0, -6.5, 10.0)),
            Some(Some(GIVE_WAY_MIN_CAP_MPS))
        );
    }

    #[test]
    fn no_conflict_past_the_gate_or_once_merged_or_on_the_other_side_or_far_from_the_path() {
        // More than the time gap behind.
        assert_eq!(
            merge_conflict(-1.0, 45.0, -5.0, &car(-60.0, -6.5, 50.0)),
            None
        );
        // ... unless it arrives within 4 s: 60 m behind, closing at 25 m/s.
        assert_eq!(
            merge_conflict(-1.0, 25.0, -5.0, &car(-60.0, -6.5, 50.0)),
            Some(None)
        );
        // Clear ahead.
        assert_eq!(
            merge_conflict(-1.0, 45.0, -5.0, &car(9.0, -6.5, 50.0)),
            None
        );
        // The car is merged: the other car follows it.
        assert_eq!(
            merge_conflict(-5.5, 45.0, -6.0, &car(-10.0, -6.5, 50.0)),
            None
        );
        // On the far side of the merge.
        assert_eq!(
            merge_conflict(-1.0, 45.0, -5.0, &car(-10.0, 3.0, 50.0)),
            None
        );
        // The pit line stays well away from it for the preview.
        assert_eq!(
            merge_conflict(10.0, 45.0, 5.0, &car(-10.0, -6.5, 50.0)),
            None
        );
    }

    #[test]
    fn the_limiter_cuts_the_throttle_at_its_speed_and_only_there() {
        assert_eq!(limited_throttle(0.7, 15.99, Some(16.0)), 0.7);
        assert_eq!(limited_throttle(0.7, 16.0, Some(16.0)), 0.0);
        assert_eq!(limited_throttle(0.7, 30.0, None), 0.7);
    }
}
