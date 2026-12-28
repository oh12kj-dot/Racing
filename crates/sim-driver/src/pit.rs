//! The pit stop machine (Phase 6B, `docs/phase-6b-pit-procedure.md` sections 6-7).
//!
//! Output is a speed cap, a steering aim in the box area and the box hold, which become controls
//! only. Without an instruction it is inert and nothing else in the Driver changes.

use crate::perception::{PerceivedCar, PerceivedSelf};
use sim_line::Trajectory;
use sim_math::wrap_angle;
use sim_math::DetMath;
use sim_track::{pit::BAY_HANDBACK_LATERAL_M, BoxClass, Track};
use sim_vehicle::VehicleParams;

/// The bay path runs over this distance before and after the box [m].
const BAY_LENGTH_M: f64 = 20.0;
/// Planned deceleration into the box [m/s^2].
const BOX_DECEL_MPS2: f64 = 2.5;
/// The cap never falls below this before the car reaches the box, so it cannot stall short [m/s].
const BOX_CREEP_MPS: f64 = 1.0;
/// The car holds at this distance before the box [m].
const BOX_HOLD_D_M: f64 = 0.25;
/// Slower than this [m/s] ...
const BOX_STOPPED_MPS: f64 = 0.3;
/// ... for this long, inside the box, is a stop [ticks].
const STOP_DWELL_TICKS: u32 = 60;
/// Speed cap at the turn-in, `d` <= the bay length [m/s].
const TURN_IN_CAP_MPS: f64 = 6.0;
/// Speed cap past the box line, not stopped [m/s].
const PAST_LINE_CAP_MPS: f64 = 1.5;
/// Past the box by more than this the car gives up the stop [m].
const PAST_LINE_M: f64 = 5.0;
/// Speed cap while pulling out of the bay [m/s].
const LEAVE_CAP_MPS: f64 = 8.0;
/// The box cap acts within this distance before the box [m].
const BOX_CAP_RANGE_M: f64 = 200.0;
/// ... and this of the tangent [rad] ...
const HANDBACK_PSI_RAD: f64 = 0.07;
/// ... for this long [ticks] ...
const HANDBACK_TICKS: u32 = 15;
/// ... or this far past the box [m].
const HANDBACK_D_M: f64 = 45.0;
/// A car slower than this [m/s] ...
const PARKED_MPS: f64 = 0.5;
/// ... this close to the box line [m] is parked in a bay.
const PARKED_DT_M: f64 = 2.5;
/// It is disregarded only when the path clears it by this much [m] ...
const PARKED_CLEARANCE_M: f64 = 0.25;
/// ... over this preview at most [s] ...
const PARKED_PREVIEW_S: f64 = 2.0;
/// ... and the present overlap counts within this distance of the bodies overlapping [m] ...
const PARKED_NEAR_M: f64 = 1.0;
/// ... and on the bay path the path itself decides, if the car is this close to it [m].
const PARKED_ON_PATH_M: f64 = 0.5;
/// Lane bypass: slower than this [m/s] ...
const BYPASS_SLOW_MPS: f64 = 1.0;
/// ... for this long [ticks] ...
const BYPASS_WAIT_TICKS: u32 = 300;
/// ... behind a car slower than this [m/s] ...
const BYPASS_STANDING_MPS: f64 = 0.5;
/// ... within this distance [m].
const BYPASS_RANGE_M: f64 = 25.0;
/// A car on the lane stands off from a standing car in its way, to have room to pass it: within
/// this range [m] ...
const STAND_OFF_RANGE_M: f64 = 60.0;
/// ... this bumper gap [m] ...
const STAND_OFF_GAP_M: f64 = 8.0;
/// ... planned at this rate [m/s^2].
const STAND_OFF_DECEL_MPS2: f64 = 2.5;
/// Lateral margin to the standing car [m].
const BYPASS_MARGIN_M: f64 = 0.6;
/// Lateral overlap margin of the trigger [m].
const BYPASS_TRIGGER_M: f64 = 0.5;
/// Speed cap while bypassing [m/s] ...
const BYPASS_CAP_MPS: f64 = 8.0;
/// ... and until the car is beside the standing car's line [m/s].
const BYPASS_TURN_CAP_MPS: f64 = 3.0;
/// Beside it: this lateral clearance [m].
const BYPASS_BESIDE_M: f64 = 0.25;
/// The latched car counts as driving off at this speed [m/s] (contract section 16.2).
const BYPASS_RELEASE_MPS: f64 = 1.0;
/// The bypass ends this far past the standing car, beyond the half lengths [m].
const BYPASS_CLEAR_M: f64 = 2.0;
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
/// Sampling of the path along the give-way's preview [m].
const GIVE_WAY_SAMPLE_M: f64 = 10.0;
/// Section 18: the give-way offset fits the least room over this many seconds of road ahead
/// (the 3 s preview plus a transition of about 3 s at race speed).
const GIVE_WAY_ROOM_REACH_S: f64 = 6.0;
/// A give-way holding when the call ends goes on for at most this long [ticks] (Amendment 1 of
/// the procedure contract).
const GIVE_WAY_AFTER_CALL_TICKS: u32 = 1200;
/// Overtaking v3 S4 (F1b): a car this far ahead of the ego beyond the half lengths no longer
/// blocks the return to the line [m] ...
const RETURN_AHEAD_MARGIN_M: f64 = 2.0;
/// ... and a car behind blocks it when it would be alongside within this time [s].
const RETURN_TIME_S: f64 = GIVE_WAY_PREVIEW_S;
/// ... and only a car whose body comes within this of the line the return goes to [m].
const RETURN_SIDE_MARGIN_M: f64 = 0.5;
/// ... and the offset keeps the bodies of a blocking car and the ego this far apart [m] (the
/// corridor's side clearance).
const RETURN_CLEARANCE_M: f64 = 0.6;
/// Bay tracker look-ahead: `max(MIN, v * TIME)`.
const AIM_MIN_M: f64 = 4.0;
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

/// A called car that is still on the track, on its way to the pit entry.
pub(crate) fn before_the_entry(call: &PitInstruction, track: &Track, s: f64) -> bool {
    !call.released
        && track
            .pit_lane()
            .is_some_and(|p| track.signed_delta_s(track.wrap_s(s), p.entry_start_s) > 0.0)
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
    /// In the tracker's stretches: the path [`PitMachine::steer_to`] pursues.
    pub(crate) bay_t: Option<BayAim>,
    /// Output the stationary-hold controls.
    pub(crate) hold: bool,
    /// The limiter's speed in its zone (Amendment 2): no throttle at or above it [m/s].
    pub(crate) limiter: Option<f64>,
    /// The box area (contract section 6): REJOIN is off.
    pub(crate) box_area: bool,
}

/// What the exit give-way or the lane bypass asks of this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GiveWay {
    /// Scenario offset [m].
    pub(crate) offset: f64,
    /// Speed cap [m/s].
    pub(crate) cap: Option<f64>,
}

/// The lane bypass's command of this tick (section 7.4): the tracker pursues `target_t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bypass {
    /// The `t` to pursue [m], when steering past or back.
    pub(crate) target_t: Option<f64>,
    /// Speed cap [m/s].
    pub(crate) cap: f64,
}

/// The throttle after the limiter.
#[inline]
pub(crate) fn limited_throttle(throttle: f64, speed: f64, limiter: Option<f64>) -> f64 {
    match limiter {
        Some(l) if speed >= l => 0.0,
        _ => throttle,
    }
}

/// The speed cap of the approach at distance `d` before the box (section 7.1).
fn approach_cap(d: f64) -> Option<f64> {
    if d < 0.0 {
        return Some(PAST_LINE_CAP_MPS);
    }
    if d <= BAY_LENGTH_M {
        return Some(
            (2.0 * BOX_DECEL_MPS2 * d)
                .sqrt()
                .min(TURN_IN_CAP_MPS)
                .max(BOX_CREEP_MPS),
        );
    }
    (d < BOX_CAP_RANGE_M).then(|| {
        (TURN_IN_CAP_MPS * TURN_IN_CAP_MPS + 2.0 * BOX_DECEL_MPS2 * (d - BAY_LENGTH_M)).sqrt()
    })
}

/// Existing sprint-service cap, including the run up to the pit lane.
fn sprint_service_cap(d: f64) -> Option<f64> {
    const TURN_MPS: f64 = 7.0;
    const DECEL: f64 = 3.0;
    if d <= BAY_LENGTH_M {
        Some((2.0 * DECEL * d).sqrt().min(TURN_MPS).max(BOX_CREEP_MPS))
    } else {
        (d < BOX_CAP_RANGE_M).then(|| (TURN_MPS.powi(2) + 2.0 * DECEL * (d - BAY_LENGTH_M)).sqrt())
    }
}

/// Admit the faster parking line only from the legal limiter lane, not from the
/// high-speed entry road or on-track approach. Fade in with position after the
/// limiter line and as the car moves from the inside edge into the lane.
fn bay_approach_weight(p: &sim_track::PitLaneDef, s: f64, t: f64, d: f64, length: f64) -> f64 {
    if d >= 60.0 || !p.in_limit_zone(s, length) {
        return 0.0;
    }
    let from_limit = (s - p.limit_start_s).rem_euclid(length);
    let toward_box = (t - p.lane_t) * (p.box_t - p.lane_t).signum();
    let across = (toward_box + p.lane_half_width) / (0.65 * p.lane_half_width).max(0.1);
    smoothstep(from_limit / 10.0) * smoothstep(across) * smoothstep((60.0 - d) / 8.0)
}

/// Upper bound on planar curvature of the existing smoothstep bay offset:
/// |t''| <= 6|offset|/L², with planar curvature <= |t''|. Limit lateral
/// acceleration on both dry and wet, leaving room for braking or acceleration.
fn bay_turn_speed_limit(offset_m: f64) -> f64 {
    const TURN_MAX_MPS: f64 = 8.8;
    const TURN_LAT_MPS2: f64 = 5.5;
    let kappa_bound = 6.0 * offset_m.abs() / BAY_LENGTH_M.powi(2);
    if kappa_bound > 0.0 {
        (TURN_LAT_MPS2 / kappa_bound).sqrt().min(TURN_MAX_MPS)
    } else {
        TURN_MAX_MPS
    }
}

/// Remove the below-30 km/h plateau only once the released car is moving out
/// along its bay path. The initial launch, wrong-way/poorly tracked motions, old
/// acceleration closer to the lane, and all external limits remain unchanged.
fn brisk_bay_departure_cap(old: f64, aim: BayAim, t: f64, psi: f64) -> f64 {
    let advanced = smoothstep((-aim.d - 4.0) / 6.0);
    let path_error = (t - (aim.lane_t + aim.path_offset(aim.d))).abs();
    let on_path = smoothstep((0.9 - path_error) / 0.5);
    let aligned = smoothstep((0.55 - psi.abs()) / 0.22);
    let shaped = LEAVE_CAP_MPS
        + (bay_turn_speed_limit(aim.offset) - LEAVE_CAP_MPS).max(0.0)
            * advanced
            * on_path
            * aligned;
    old.max(shaped)
}

/// Approach preview for the tyre-only sprint service. Hold more lane speed until
/// the actual bay turn, make the one braking move through the turn, and keep the
/// original final three metres of stopping control (including crawl and box hold).
fn brisk_approach_cap(d: f64, offset_m: f64) -> Option<f64> {
    const FINAL_M: f64 = 3.0;
    const FINAL_DECEL: f64 = 3.0;
    const APPROACH_DECEL: f64 = 3.8;
    if d >= BOX_CAP_RANGE_M {
        return None;
    }
    let turn_mps = bay_turn_speed_limit(offset_m);
    if d <= BAY_LENGTH_M {
        let v2 = 2.0 * (FINAL_DECEL * d.min(FINAL_M) + APPROACH_DECEL * (d - FINAL_M).max(0.0));
        Some(v2.sqrt().min(turn_mps).max(BOX_CREEP_MPS))
    } else {
        Some((turn_mps.powi(2) + 2.0 * APPROACH_DECEL * (d - BAY_LENGTH_M)).sqrt())
    }
}

/// The pit line's lowest `t` from `s` to `reach` metres ahead: the side the merge goes to.
fn path_lowest_t(track: &Track, trajectory: &Trajectory, s: f64, reach: f64) -> f64 {
    let mut lowest = trajectory.t_at(track.wrap_s(s + reach));
    let mut d = 0.0;
    while d < reach {
        lowest = lowest.min(trajectory.t_at(track.wrap_s(s + d)));
        d += GIVE_WAY_SAMPLE_M;
    }
    lowest
}

/// The least room left of the line, `width_left - line_t`, from `s` to `reach` metres ahead
/// (section 18).
fn path_least_room(track: &Track, trajectory: &Trajectory, s: f64, reach: f64) -> f64 {
    let room_at = |x: f64| {
        let s = track.wrap_s(x);
        track.frame_at(s).width_left - trajectory.t_at(s)
    };
    let mut least = room_at(s + reach);
    let mut d = 0.0;
    while d < reach {
        least = least.min(room_at(s + d));
        d += GIVE_WAY_SAMPLE_M;
    }
    least
}

/// Whether car `c` is in the way of merging, and the lift it asks for: `Some(cap)`.
/// `ego_t` is the car's own `t`, `path_lowest_t` the pit line's lowest `t` over the preview.
fn merge_conflict(
    ego_t: f64,
    ego_v: f64,
    path_lowest_t: f64,
    c: &PerceivedCar,
) -> Option<Option<f64>> {
    let on_merge_side = ego_t - c.t >= GIVE_WAY_MERGED_DT_M;
    let reach = GIVE_WAY_FLOOR_M
        .max(c.s_dot.max(0.0) * GIVE_WAY_GAP_S)
        .max((c.s_dot - ego_v) * GIVE_WAY_ARRIVE_S);
    let in_gate = c.ds <= GIVE_WAY_AHEAD_M && c.ds >= -reach;
    let path_meets = path_lowest_t - c.t < GIVE_WAY_OFFSET_M;
    (on_merge_side && in_gate && path_meets).then(|| {
        (c.ds >= -GIVE_WAY_FLOOR_M).then(|| (c.s_dot - GIVE_WAY_LIFT_MPS).max(GIVE_WAY_MIN_CAP_MPS))
    })
}

/// Section 7.3: whether a perceived car parked in a bay can be disregarded by a driver at
/// `(ego_t, v, psi)`: only when his own predicted path clears it. Along the lane the lateral
/// tests look at the time the bodies would overlap.
pub(crate) fn parked_clear(
    box_t: f64,
    c: &PerceivedCar,
    (ego_t, v, psi): (f64, f64, f64),
    (ego_half_length, ego_half_width): (f64, f64),
) -> bool {
    if c.s_dot.abs() >= PARKED_MPS || (c.t - box_t).abs() > PARKED_DT_M {
        return false;
    }
    let need = ego_half_width + c.half_width + PARKED_CLEARANCE_M;
    let reach = ego_half_length + c.half_length;
    if c.ds.abs() < reach + PARKED_NEAR_M && (c.t - ego_t).abs() < need {
        return false;
    }
    if c.ds > 0.0 {
        let time = PARKED_PREVIEW_S.min((c.ds - reach).max(0.0) / v.max(0.5));
        let ahead_t = ego_t + v * psi.dsin() * time;
        if (c.t - ahead_t).abs() < need {
            return false;
        }
    }
    true
}

/// The bypass target of section 7.4: `t` beside standing car `c`, on its lower-`t` side when
/// `below`.
fn bypass_target_t(
    c: &PerceivedCar,
    lane_t: f64,
    lane_half_width: f64,
    box_t: f64,
    bay_half_width: f64,
    ego_half_width: f64,
    below: bool,
) -> f64 {
    let away = ego_half_width + c.half_width + BYPASS_MARGIN_M;
    let raw = if below { c.t - away } else { c.t + away };
    raw.clamp(
        lane_t - lane_half_width + ego_half_width,
        box_t + bay_half_width - ego_half_width,
    )
}

/// The side of the bypass of standing car `c` (`true`: its lower-`t` side), fixed at the latch
/// (6B Open 1 and 8, `docs/phase-6b-pit-procedure.md` section 17.1). The usual side unless its
/// clamped target leaves the bodies less than `BYPASS_BESIDE_M` apart, then the other side if
/// that one does not; `None` when neither does (no bypass: the stand-off holds the car).
fn bypass_side(
    c: &PerceivedCar,
    lane_t: f64,
    lane_half_width: f64,
    box_t: f64,
    bay_half_width: f64,
    ego_half_width: f64,
) -> Option<bool> {
    let usual = c.t >= lane_t - 0.5;
    let need = ego_half_width + c.half_width + BYPASS_BESIDE_M;
    [usual, !usual].into_iter().find(|&below| {
        let t = bypass_target_t(
            c,
            lane_t,
            lane_half_width,
            box_t,
            bay_half_width,
            ego_half_width,
            below,
        );
        (t - c.t).abs() >= need
    })
}

/// The way back to the lane (section 17.2, 6B Open 7): toward `lane_t`, but not closer than
/// `BYPASS_BESIDE_M` between the bodies to `left`, the car the latch let go of, while it is
/// still alongside (centres within the half lengths plus `BYPASS_CLEAR_M`) on the lane's side;
/// never back past the car's own `t`.
fn way_back_t(
    t: f64,
    lane_t: f64,
    left: Option<&PerceivedCar>,
    ego_half_length: f64,
    ego_half_width: f64,
) -> f64 {
    let Some(c) = left else {
        return lane_t;
    };
    let dir = lane_t - t;
    if c.ds.abs() > ego_half_length + c.half_length + BYPASS_CLEAR_M || (c.t - t) * dir <= 0.0 {
        return lane_t;
    }
    let need = ego_half_width + c.half_width + BYPASS_BESIDE_M;
    if dir > 0.0 {
        lane_t.min(c.t - need).max(t)
    } else {
        lane_t.max(c.t + need).min(t)
    }
}

/// The path the tracker pursues this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BayAim {
    /// Fast lane `t` at the car [m].
    lane_t: f64,
    /// Box offset [m].
    offset: f64,
    /// Distance from the car to the box along `s` [m]: positive before it.
    d: f64,
    /// Whether the car is leaving.
    leaving: bool,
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

    /// The bay path's offset at the car, for this stop's phase.
    fn path_offset(&self, d: f64) -> f64 {
        if self.leaving && self.d >= 0.0 {
            self.offset
        } else {
            self.offset_at(d)
        }
    }

    /// The aim's offset at look-ahead `ahead`.
    fn aim_offset(&self, ahead: f64) -> f64 {
        let d_aim = self.d - ahead;
        if self.leaving {
            // Released before the box: straight for the lane.
            if self.d >= 0.0 {
                0.0
            } else {
                self.offset_at(d_aim)
            }
        } else if d_aim < 0.0 {
            // Before the box the path ends at the box line; pursuing past it stays on it.
            self.offset
        } else {
            self.offset_at(d_aim)
        }
    }
}

#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct PitMachine {
    pub(crate) brisk_service: bool,
    phase: Option<PitPhase>,
    /// `2 * wheelbase` over the maximum road wheel angle.
    steer_gain: f64,
    slow_ticks: u32,
    converged_ticks: u32,
    handed_back: bool,
    bypass_wait: u32,
    bypass_on: Option<u32>,
    /// The side of the latched car's bypass, fixed at the latch (`bypass_side`).
    bypass_below: bool,
    /// The car the last latch let go of, checked on the way back to the lane (section 17.2).
    bypass_left: Option<u32>,
    bypass_back: bool,
    last_aim: Option<BayAim>,
    give_way_held: bool,
    after_call_ticks: u32,
    /// The give-way's offset of the previous tick (S4 F1b), 0 when none.
    last_give_way_offset: f64,
}

impl PitMachine {
    pub(crate) fn new(params: &VehicleParams) -> PitMachine {
        PitMachine {
            brisk_service: false,
            phase: None,
            steer_gain: 2.0 * params.dimensions.wheelbase / params.steering.max_steer_angle,
            slow_ticks: 0,
            converged_ticks: 0,
            handed_back: false,
            bypass_wait: 0,
            bypass_on: None,
            bypass_below: false,
            bypass_left: None,
            bypass_back: false,
            last_aim: None,
            give_way_held: false,
            after_call_ticks: 0,
            last_give_way_offset: 0.0,
        }
    }

    pub(crate) fn phase(&self) -> Option<PitPhase> {
        self.phase
    }

    /// One decision tick. `s`, `t`, `speed` and `psi` (from the tangent) are the driver's own.
    pub(crate) fn update(
        &mut self,
        instruction: Option<&PitInstruction>,
        track: &Track,
        (s, t, speed, psi): (f64, f64, f64, f64),
    ) -> Option<PitCommand> {
        let Some(i) = instruction else {
            if self.phase.is_some() {
                self.after_call_ticks = if self.give_way_held {
                    GIVE_WAY_AFTER_CALL_TICKS
                } else {
                    0
                };
            }
            self.give_way_held = false;
            self.phase = None;
            self.slow_ticks = 0;
            self.converged_ticks = 0;
            self.handed_back = false;
            self.bypass_wait = 0;
            self.bypass_on = None;
            self.bypass_back = false;
            self.last_aim = None;
            return None;
        };
        self.after_call_ticks = 0;
        let d = track.signed_delta_s(s, i.box_s);
        let def = track.pit_lane();
        let lane_t = def.map_or(0.0, |p| p.lane_t);
        let class = def.map_or(BoxClass::Outside, |p| {
            p.box_class(s, t, i.box_s, track.length())
        });
        // Amendment 1: the limiter is an absolute speed in its zone, whatever raises the target.
        let limiter = def
            .filter(|p| p.in_cap_zone(s, track.length()))
            .map(|p| p.cap_mps);
        let capped = |c: Option<f64>| match (c, limiter) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if self.phase.is_none() {
            // A new call: nothing of an earlier give-way carries into it (S4 F1b).
            self.last_give_way_offset = 0.0;
        }
        let mut phase = self.phase.unwrap_or_default();
        if phase == PitPhase::Approach {
            self.slow_ticks = if speed.abs() < BOX_STOPPED_MPS {
                self.slow_ticks + 1
            } else {
                0
            };
            if i.released || d < -PAST_LINE_M {
                phase = PitPhase::Leave;
            } else if class != BoxClass::Outside
                && (d <= BOX_HOLD_D_M || self.slow_ticks >= STOP_DWELL_TICKS)
            {
                phase = PitPhase::Hold;
            }
        } else if phase == PitPhase::Hold && i.released {
            phase = PitPhase::Leave;
        }
        self.phase = Some(phase);
        let aim = BayAim {
            lane_t,
            offset: i.box_offset_m,
            d,
            leaving: phase == PitPhase::Leave,
        };
        let cmd = match phase {
            PitPhase::Approach => {
                let in_area = (-PAST_LINE_M..=BAY_LENGTH_M).contains(&d);
                PitCommand {
                    speed_cap: capped(if self.brisk_service && d >= 0.0 {
                        let old = sprint_service_cap(d);
                        let w =
                            def.map_or(0.0, |p| bay_approach_weight(p, s, t, d, track.length()));
                        if w > 0.0 {
                            old.zip(brisk_approach_cap(d, i.box_offset_m))
                                .map(|(a, b)| a + w * (b - a))
                        } else {
                            old
                        }
                    } else {
                        approach_cap(d)
                    }),
                    bay_t: in_area.then_some(aim),
                    hold: false,
                    limiter,
                    box_area: in_area,
                }
            }
            PitPhase::Hold => PitCommand {
                speed_cap: Some(0.0),
                bay_t: None,
                hold: true,
                limiter,
                box_area: true,
            },
            PitPhase::Leave => {
                if !self.handed_back {
                    let near = (t - lane_t).abs() <= BAY_HANDBACK_LATERAL_M
                        && psi.abs() <= HANDBACK_PSI_RAD;
                    self.converged_ticks = if near { self.converged_ticks + 1 } else { 0 };
                    if self.converged_ticks >= HANDBACK_TICKS
                        || d < -HANDBACK_D_M
                        || self.bypass_on.is_some()
                    {
                        self.handed_back = true;
                    }
                }
                let area = !self.handed_back;
                let cap = area.then(|| {
                    let old = if self.brisk_service
                        && d < -10.0
                        && psi.abs() < 0.24
                        && (t - lane_t).abs() < 2.0
                    {
                        LEAVE_CAP_MPS + 2.0 * smoothstep((2.0 - (t - lane_t).abs()) / 1.6)
                    } else {
                        LEAVE_CAP_MPS
                    };
                    if self.brisk_service {
                        brisk_bay_departure_cap(old, aim, t, psi)
                    } else {
                        old
                    }
                });
                PitCommand {
                    speed_cap: capped(cap),
                    bay_t: area.then_some(aim),
                    hold: false,
                    limiter,
                    box_area: area,
                }
            }
        };
        self.last_aim = cmd.bay_t;
        Some(cmd)
    }

    pub(crate) fn give_way_status(&self) -> (bool, u32) {
        (self.give_way_held, self.after_call_ticks)
    }

    /// Whether a give-way is going on after the call has ended (then the Driver must ask).
    pub(crate) fn give_way_after_call(&self) -> bool {
        self.after_call_ticks > 0
    }

    /// The exit give-way of this tick (Amendment 2): `None` unless a car is in the way of the
    /// merge. Perception only; it acts through the scenario offset and the speed cap.
    ///
    /// `return_check` (overtaking v3 S4, F1b, `docs/overtaking-v3-s4.md`): when the give-way
    /// lets go, the previous offset is kept while a car on the return side is alongside or would
    /// be within the return. `false` is bitwise the give-way before.
    pub(crate) fn give_way(
        &mut self,
        cars: impl Iterator<Item = PerceivedCar>,
        track: &Track,
        trajectory: &Trajectory,
        p: &PerceivedSelf,
        return_check: Option<(f64, f64)>,
    ) -> Option<GiveWay> {
        let out = match return_check {
            None => self.give_way_now(cars, track, trajectory, p),
            Some(ego_half) => {
                let cars: Vec<PerceivedCar> = cars.collect();
                let base = self.give_way_now(cars.iter().copied(), track, trajectory, p);
                let out =
                    self.return_guard(cars.iter().copied(), track, trajectory, p, ego_half, base);
                self.last_give_way_offset = out.map_or(0.0, |g| g.offset);
                out
            }
        };
        self.give_way_held = out.is_some();
        // After the call: until no conflict remains, or the time is up.
        if self.after_call_ticks > 0 {
            self.after_call_ticks = if out.is_some() {
                self.after_call_ticks - 1
            } else {
                0
            };
        }
        out
    }

    fn give_way_now(
        &self,
        cars: impl Iterator<Item = PerceivedCar>,
        track: &Track,
        trajectory: &Trajectory,
        p: &PerceivedSelf,
    ) -> Option<GiveWay> {
        if self.phase != Some(PitPhase::Leave) && self.after_call_ticks == 0 {
            return None;
        }
        let def = track.pit_lane()?;
        if track.signed_delta_s(def.limit_end_s, p.s) < 0.0 {
            return None;
        }
        // Until the offset fits inside the white line the road is apart from the track. Past the
        // road the track is the road: the line may come near the white line, and the offset
        // narrows to what fits (contract section 16.1).
        let s_now = track.wrap_s(p.s);
        let room = track.frame_at(s_now).width_left - trajectory.t_at(s_now);
        if room < GIVE_WAY_OFFSET_M && def.on_road(s_now, track.length()) {
            return None;
        }
        let preview = p.speed.max(0.0) * GIVE_WAY_PREVIEW_S;
        // Section 18: the offset is driven as one transition, which the Planner does not
        // re-target, so it fits the narrowest room over the preview and the transition's own
        // length (`GIVE_WAY_ROOM_REACH_S`), not just the room here: a give-way started before a
        // corner otherwise holds line + 4 m through it, and a room shrinking tick by tick starts
        // a transition at its first small step.
        let room = room.min(path_least_room(
            track,
            trajectory,
            s_now,
            p.speed.max(0.0) * GIVE_WAY_ROOM_REACH_S,
        ));
        let path_lowest = path_lowest_t(track, trajectory, s_now, preview);
        let mut out = None;
        for c in cars {
            if let Some(lift) = merge_conflict(p.t, p.speed, path_lowest, &c) {
                let g = out.get_or_insert(GiveWay {
                    offset: room.clamp(0.0, GIVE_WAY_OFFSET_M),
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

    /// S4 F1b (`docs/overtaking-v3-s4.md`, fix 2): while a car blocks the return, the offset is
    /// at least side by side with it (limited by the room here) and the car lifts for it; when
    /// the give-way has let go, the previous offset (narrowed to the room ahead) is kept as well.
    /// `base` is the give-way of this tick.
    fn return_guard(
        &self,
        cars: impl Iterator<Item = PerceivedCar>,
        track: &Track,
        trajectory: &Trajectory,
        p: &PerceivedSelf,
        (ego_half_length, ego_half_width): (f64, f64),
        base: Option<GiveWay>,
    ) -> Option<GiveWay> {
        if base.is_none() && self.last_give_way_offset <= 0.0 {
            return None;
        }
        let v = p.speed.max(0.0);
        let s_now = track.wrap_s(p.s);
        let line_t = trajectory.t_at(s_now);
        // The line the return goes to: its lowest `t` over the return.
        let target_lowest = path_lowest_t(track, trajectory, s_now, v * RETURN_TIME_S);
        let (mut floor, mut cap) = (f64::NEG_INFINITY, None::<f64>);
        for c in cars {
            let hl = ego_half_length + c.half_length;
            let need = c.t + c.half_width + ego_half_width;
            let blocks = p.t - c.t >= GIVE_WAY_MERGED_DT_M
                && need + RETURN_SIDE_MARGIN_M > target_lowest
                && c.ds <= hl + RETURN_AHEAD_MARGIN_M
                && c.ds >= -(hl + RETURN_AHEAD_MARGIN_M + (c.s_dot - v).max(0.0) * RETURN_TIME_S);
            if blocks {
                floor = floor.max(need + RETURN_CLEARANCE_M - line_t);
                let lift = (c.s_dot - GIVE_WAY_LIFT_MPS).max(GIVE_WAY_MIN_CAP_MPS);
                cap = Some(cap.map_or(lift, |x| x.min(lift)));
            }
        }
        if cap.is_none() {
            return base;
        }
        let room_here = track.frame_at(s_now).width_left - line_t;
        let offset = match base {
            Some(g) => g.offset,
            None => (room_here.min(path_least_room(
                track,
                trajectory,
                s_now,
                v * GIVE_WAY_ROOM_REACH_S,
            )))
            .clamp(0.0, self.last_give_way_offset),
        };
        let cap = match base.and_then(|g| g.cap) {
            Some(a) => cap.map(|b| a.min(b)),
            None => cap,
        };
        Some(GiveWay {
            offset: offset.max(floor.min(room_here)).max(0.0),
            cap,
        })
    }

    /// The lane bypass of this tick (section 7.4). Latched on the standing car.
    pub(crate) fn bypass(
        &mut self,
        cars: impl Iterator<Item = PerceivedCar>,
        track: &Track,
        instruction: Option<&PitInstruction>,
        p: &PerceivedSelf,
        ego_half_length: f64,
        ego_half_width: f64,
    ) -> Option<Bypass> {
        let (i, def) = (instruction?, track.pit_lane()?);
        let d = track.signed_delta_s(p.s, i.box_s);
        let phase = self.phase?;
        // The box area owns the car from the turn-in on.
        if phase == PitPhase::Hold || (phase == PitPhase::Approach && d <= BAY_LENGTH_M) {
            self.bypass_on = None;
            self.bypass_left = None;
            self.bypass_back = false;
            self.bypass_wait = 0;
            return None;
        }
        let length = track.length();
        let eligible = def.in_limit_zone(track.wrap_s(p.s), length);
        // Section 19 (6B Open 9): a bypass may also start on the exit road, where the
        // Controller's avoidance finds no side of a car standing on the pit road (it is beyond
        // the track's limits). There the strip at the standing car bounds it.
        let on_exit = |s: f64| {
            let d = track.signed_delta_s(def.limit_end_s, s);
            d > 0.0 && d <= track.signed_delta_s(def.limit_end_s, def.exit_end_s)
        };
        let may_start = eligible || on_exit(p.s);
        // The strip at `s`: its centre, half width and upper bound (the zone's as before).
        let strip = |s: f64| {
            if !on_exit(s) || def.in_limit_zone(track.wrap_s(s), length) {
                return (
                    def.lane_t,
                    def.lane_half_width,
                    def.box_t,
                    def.bay_half_width,
                );
            }
            let c = def.road_center_t(s, length).unwrap_or(def.lane_t);
            let hi = def.left_bound(s, length).unwrap_or(c + def.lane_half_width);
            (c, def.lane_half_width, hi, 0.0)
        };
        // In the way of: in the zone the lane's line, as before; on the exit road, where the
        // strip bends back to the track, the car's own path.
        let in_way_t = if eligible { def.lane_t } else { p.t };
        self.bypass_wait = if may_start && p.speed.abs() < BYPASS_SLOW_MPS {
            self.bypass_wait.saturating_add(1)
        } else {
            0
        };
        let mut chosen: Option<PerceivedCar> = None;
        let mut latched: Option<PerceivedCar> = None;
        let mut left: Option<PerceivedCar> = None;
        let mut stand_off: Option<PerceivedCar> = None;
        for c in cars {
            if self.bypass_on == Some(c.id) {
                latched = Some(c);
            }
            if self.bypass_left == Some(c.id) {
                left = Some(c);
            }
            let in_way = c.ds > 0.0
                && c.ds <= BYPASS_RANGE_M
                && c.s_dot.abs() < BYPASS_STANDING_MPS
                && (c.t - in_way_t).abs() < ego_half_width + c.half_width + BYPASS_TRIGGER_M;
            if in_way && chosen.is_none_or(|b| c.ds < b.ds) {
                chosen = Some(c);
            }
            let in_lane_ahead = c.ds > 0.0
                && c.ds <= STAND_OFF_RANGE_M
                && c.s_dot.abs() < BYPASS_STANDING_MPS
                && (c.t - in_way_t).abs() < ego_half_width + c.half_width + BYPASS_TRIGGER_M;
            if in_lane_ahead && stand_off.is_none_or(|b: PerceivedCar| c.ds < b.ds) {
                stand_off = Some(c);
            }
        }
        match latched {
            // Past the zone a moving latched car is let go of wherever it is: it is ordinary
            // traffic there, which the Controller assesses (section 17.3, 6B Open 8).
            Some(c)
                if c.ds < -(ego_half_length + c.half_length + BYPASS_CLEAR_M)
                    || (c.s_dot.abs() >= BYPASS_RELEASE_MPS
                        && (c.ds > ego_half_length + c.half_length || !eligible)) =>
            {
                self.bypass_on = None;
                self.bypass_left = Some(c.id);
                left = Some(c);
                self.bypass_back = true;
                self.bypass_wait = 0;
                latched = None;
            }
            None if self.bypass_on.is_some() => {
                self.bypass_on = None;
                self.bypass_back = true;
            }
            _ => {}
        }
        // The way back to the lane means nothing past the zone: the Controller has the car there.
        // A latch does not end there: the standing car may be just past the zone's end
        // (contract section 16.7).
        if !eligible {
            self.bypass_back = false;
        }
        if !self.bypass_back {
            self.bypass_left = None;
        }
        if self.bypass_on.is_none() && may_start && self.bypass_wait >= BYPASS_WAIT_TICKS {
            let side = chosen.and_then(|c| {
                let (lane_t, half, top, bay) = strip(p.s + c.ds);
                bypass_side(&c, lane_t, half, top, bay, ego_half_width).map(|below| (c, below))
            });
            if let Some((c, below)) = side {
                self.bypass_on = Some(c.id);
                self.bypass_below = below;
                self.bypass_left = None;
                latched = Some(c);
                self.bypass_back = false;
            }
        }
        if let Some(c) = latched {
            let (lane_t, half, top, bay) = strip(p.s + c.ds);
            let target_t = bypass_target_t(
                &c,
                lane_t,
                half,
                top,
                bay,
                ego_half_width,
                self.bypass_below,
            );
            let beside = (p.t - c.t).abs() >= ego_half_width + c.half_width + BYPASS_BESIDE_M;
            return Some(Bypass {
                target_t: Some(target_t),
                cap: if beside {
                    BYPASS_CAP_MPS
                } else {
                    BYPASS_TURN_CAP_MPS
                },
            });
        }
        // Past it: back to the lane before the Controller takes the car again.
        if self.bypass_back {
            if (p.t - def.lane_t).abs() <= BAY_HANDBACK_LATERAL_M {
                self.bypass_back = false;
                self.bypass_left = None;
                return None;
            }
            let target_t = way_back_t(
                p.t,
                def.lane_t,
                left.as_ref(),
                ego_half_length,
                ego_half_width,
            );
            return Some(Bypass {
                target_t: Some(target_t),
                cap: BYPASS_CAP_MPS,
            });
        }
        // Room to pass, should the car ahead not move.
        stand_off.filter(|_| may_start).map(|c| {
            let gap = c.ds - (ego_half_length + c.half_length) - STAND_OFF_GAP_M;
            Bypass {
                target_t: None,
                cap: (2.0 * STAND_OFF_DECEL_MPS2 * gap.max(0.0)).sqrt(),
            }
        })
    }

    /// Section 7.3 on the bay path: while the car is on it, the path decides whether a parked
    /// car at `c` can be disregarded. `None` when the tracker does not own the car.
    pub(crate) fn path_clears(
        &self,
        c: &PerceivedCar,
        ego_t: f64,
        (ego_half_length, ego_half_width): (f64, f64),
    ) -> Option<bool> {
        let aim = self.last_aim?;
        let deviation = ego_t - (aim.lane_t + aim.path_offset(aim.d));
        if c.s_dot.abs() >= PARKED_MPS || deviation.abs() > PARKED_ON_PATH_M {
            return None;
        }
        // The station range of the car's centre while the bodies overlap, about the box.
        let reach = ego_half_length + c.half_length;
        let at_car = aim.d - c.ds;
        let nearest = if at_car.abs() <= reach {
            0.0
        } else {
            at_car.abs() - reach
        };
        // The car's own deviation toward the parked car counts (section 17.1, 6B Open 1).
        let worst_t = aim.lane_t + aim.offset_at(nearest) + deviation.max(0.0);
        let need = ego_half_width + c.half_width + PARKED_CLEARANCE_M;
        Some(c.t - worst_t >= need)
    }

    /// The car the bypass is latched on: it is passed by eye.
    pub(crate) fn bypass_id(&self) -> Option<u32> {
        self.bypass_on
    }

    /// The steering command that pursues the lateral position `target_t`.
    pub(crate) fn steer_to_t(&self, target_t: f64, p: &PerceivedSelf, psi: f64) -> f64 {
        let ahead = AIM_MIN_M.max(p.speed.max(0.0) * AIM_TIME_S);
        let alpha = wrap_angle((target_t - p.t).datan2(ahead) - psi);
        (-self.steer_gain * alpha.dsin() / ahead).clamp(-1.0, 1.0)
    }

    /// The steering command that pursues the bay path. `psi` is the body yaw from the tangent.
    pub(crate) fn steer_to(&self, aim: BayAim, p: &PerceivedSelf, psi: f64) -> f64 {
        let ahead = AIM_MIN_M.max(p.speed.max(0.0) * AIM_TIME_S);
        let off = aim.aim_offset(ahead);
        let alpha = wrap_angle((aim.lane_t + off - p.t).datan2(ahead) - psi);
        // A bearing to the left (positive) needs a left (negative) steering command.
        (-self.steer_gain * alpha.dsin() / ahead).clamp(-1.0, 1.0)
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
            leaving: false,
        };
        assert_eq!(a.offset_at(0.0), 5.0);
        assert_eq!(a.offset_at(BAY_LENGTH_M), 0.0);
        assert_eq!(a.offset_at(-BAY_LENGTH_M), 0.0);
        assert!(a.offset_at(10.4) < 2.6, "clears the neighbouring car's bay");
    }

    #[test]
    fn released_before_the_box_the_aim_is_the_lane() {
        let a = BayAim {
            lane_t: 15.0,
            offset: 5.0,
            d: 2.0,
            leaving: true,
        };
        assert_eq!(a.aim_offset(4.0), 0.0);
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
    fn approach_caps_follow_the_contract() {
        assert_eq!(approach_cap(-1.0), Some(PAST_LINE_CAP_MPS));
        assert_eq!(approach_cap(20.0), Some(TURN_IN_CAP_MPS));
        assert_eq!(approach_cap(0.0), Some(BOX_CREEP_MPS));
        let v = approach_cap(40.0).unwrap();
        assert!((v - (36.0_f64 + 5.0 * 20.0).sqrt()).abs() < 1e-12);
        assert_eq!(approach_cap(500.0), None);
    }

    #[test]
    fn brisk_bay_keeps_crawl_and_builds_pace_only_with_distance() {
        const OFFSET_M: f64 = 5.0;
        let mut previous = 0.0;
        for i in 0..400 {
            let d = i as f64 * 0.5;
            let v = brisk_approach_cap(d, OFFSET_M).unwrap();
            assert!(v >= BOX_CREEP_MPS && v >= previous, "d={d} v={v}");
            previous = v;
        }
        for d in [0.0, 0.3, 1.0, 2.0, 3.0] {
            assert_eq!(
                brisk_approach_cap(d, OFFSET_M),
                Some((2.0_f64 * 3.0 * d).sqrt().max(BOX_CREEP_MPS))
            );
        }
        let at_turn = brisk_approach_cap(BAY_LENGTH_M, OFFSET_M).unwrap();
        assert!(at_turn > 8.5 && at_turn <= 8.8);
        let wider = brisk_approach_cap(BAY_LENGTH_M, 6.0).unwrap();
        assert!(wider < at_turn, "wider move gives up turn speed");
        let next = brisk_approach_cap(BAY_LENGTH_M + 1.0e-6, OFFSET_M).unwrap();
        assert!((next - at_turn).abs() < 1.0e-5);
        assert_eq!(brisk_approach_cap(BOX_CAP_RANGE_M, OFFSET_M), None);
    }

    #[test]
    fn faster_parking_is_inert_on_track_and_blends_inside_the_limiter_lane() {
        let track = pit_track();
        let p = track.pit_lane().unwrap();
        let len = track.length();
        let line = p.limit_start_s;
        let w = |s, t, d| bay_approach_weight(p, s, t, d, len);
        assert_eq!(w(line - 1.0, p.lane_t, 45.0), 0.0);
        assert_eq!(w(line + 15.0, 0.0, 45.0), 0.0);
        assert_eq!(w(line + 15.0, p.lane_t, 60.0), 0.0);
        assert_eq!(w(line, p.lane_t, 45.0), 0.0);
        assert_eq!(w(line + 5.0, p.lane_t, 45.0), 0.5);
        assert_eq!(w(line + 10.0, p.lane_t, 45.0), 1.0);
        assert_eq!(w(line + 10.0, p.box_t, 2.0), 1.0);
        assert_eq!(w(line + 10.0, p.lane_t, 56.0), 0.5);
        for d in [0.0, 0.3, 1.0, 2.0, 3.0] {
            assert_eq!(
                brisk_approach_cap(d, p.box_t - p.lane_t),
                sprint_service_cap(d)
            );
        }
    }

    #[test]
    fn brisk_departure_only_lifts_the_local_plateau_after_release_motion() {
        let a = BayAim {
            lane_t: 15.0,
            offset: 5.0,
            d: -2.0,
            leaving: true,
        };
        assert_eq!(brisk_bay_departure_cap(8.0, a, 20.0, 0.0), 8.0);
        let a = BayAim { d: -10.0, ..a };
        assert!(brisk_bay_departure_cap(8.0, a, 17.5, 0.0) > 30.0 / 3.6);
        assert_eq!(brisk_bay_departure_cap(8.0, a, 19.0, 0.0), 8.0);
        assert_eq!(brisk_bay_departure_cap(8.0, a, 17.5, 0.65), 8.0);
        assert_eq!(brisk_bay_departure_cap(9.7, a, 17.5, 0.0), 9.7);
    }

    #[test]
    fn a_parked_car_is_ignored_on_a_clearing_path_and_seen_on_a_converging_one() {
        let size = (2.36, 1.0);
        // Lane car passing a parked car at t 20.
        assert!(parked_clear(
            20.0,
            &car(8.0, 20.0, 0.0),
            (15.0, 8.0, 0.0),
            size
        ));
        // Swinging towards it: 0.25 rad at 9 m/s.
        assert!(!parked_clear(
            20.0,
            &car(9.0, 20.0, 0.0),
            (17.0, 9.0, 0.25),
            size
        ));
        // Bodies about to overlap with too little across.
        assert!(!parked_clear(
            20.0,
            &car(2.0, 20.0, 0.0),
            (18.0, 3.0, 0.0),
            size
        ));
        // A moving car is never disregarded.
        assert!(!parked_clear(
            20.0,
            &car(8.0, 20.0, 3.0),
            (15.0, 8.0, 0.0),
            size
        ));
        // Off the box line: not parked in a bay.
        assert!(!parked_clear(
            20.0,
            &car(8.0, 15.0, 0.0),
            (10.0, 8.0, 0.0),
            size
        ));
        // Behind and clear across.
        assert!(parked_clear(
            20.0,
            &car(-3.0, 20.0, 0.0),
            (15.0, 8.0, 0.3),
            size
        ));
    }

    #[test]
    fn the_bypass_side_and_the_clamp() {
        // On the lane line: to the right, by the widths and the margin.
        let t = bypass_target_t(&car(10.0, 15.0, 0.0), 15.0, 3.5, 20.0, 2.5, 1.0, true);
        // 15 - 2.6 = 12.4, clamped to the lane's right edge plus the half width.
        assert!((t - 12.5).abs() < 1e-12);
        // Standing at t 11.5: to the left.
        let t = bypass_target_t(&car(10.0, 12.0, 0.0), 15.0, 3.5, 20.0, 2.5, 1.0, false);
        assert!((t - 14.6).abs() < 1e-12);
        // Clamped to the lane's right edge plus the half width.
        let t = bypass_target_t(&car(10.0, 14.6, 0.0), 15.0, 3.5, 20.0, 2.5, 1.0, true);
        assert!((t - 12.5).abs() < 1e-12);
        // Section 17.1: that clamped side leaves 0.1 m between the bodies, so the other side.
        assert_eq!(
            bypass_side(&car(10.0, 14.6, 0.0), 15.0, 3.5, 20.0, 2.5, 1.0),
            Some(false)
        );
        assert_eq!(
            bypass_side(&car(10.0, 15.0, 0.0), 15.0, 3.5, 20.0, 2.5, 1.0),
            Some(true)
        );
        assert_eq!(
            bypass_side(&car(10.0, 12.0, 0.0), 15.0, 3.5, 20.0, 2.5, 1.0),
            Some(false)
        );
        // No room either side: no bypass.
        assert_eq!(
            bypass_side(&car(10.0, 14.6, 0.0), 15.0, 1.5, 15.5, 1.0, 1.0),
            None
        );
    }

    #[test]
    fn the_way_back_keeps_clear_of_the_car_it_let_go_of() {
        // Ego at t 12.5 going back to the lane at 15; the car let go of stands beside at 14.6.
        let c = car(0.0, 14.6, 3.0);
        let need = 1.0 + c.half_width + BYPASS_BESIDE_M;
        let aim = way_back_t(12.5, 15.0, Some(&c), 2.5, 1.0);
        assert!((aim - 12.5_f64.max(14.6 - need)).abs() < 1e-12, "{aim}");
        assert!(aim <= 14.6 - need + 1e-12 || aim == 12.5);
        // Ahead past the alongside range, on the far side, or none: the lane.
        let far = car(2.5 + c.half_length + BYPASS_CLEAR_M + 0.1, 14.6, 3.0);
        assert_eq!(way_back_t(12.5, 15.0, Some(&far), 2.5, 1.0), 15.0);
        assert_eq!(
            way_back_t(12.5, 15.0, Some(&car(0.0, 10.0, 3.0)), 2.5, 1.0),
            15.0
        );
        assert_eq!(way_back_t(12.5, 15.0, None, 2.5, 1.0), 15.0);
        // Already nearer than that: holds its own t.
        assert_eq!(way_back_t(13.5, 15.0, Some(&c), 2.5, 1.0), 13.5);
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

    fn pit_track() -> Track {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks");
        let mut t = sim_track::load_track(dir.join("aoyama_ring.track.json")).unwrap();
        let def = sim_track::PitLaneDef::from_json_str(
            &std::fs::read_to_string(dir.join("aoyama_ring.pit.json")).unwrap(),
        )
        .unwrap();
        t.attach_pit_lane(def);
        t
    }

    fn machine() -> PitMachine {
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .unwrap();
        PitMachine::new(&params)
    }

    const BOX_S: f64 = 3895.0;

    fn call(released: bool) -> PitInstruction {
        PitInstruction {
            box_s: BOX_S,
            box_offset_m: 5.0,
            released,
        }
    }

    #[test]
    fn a_called_car_is_before_the_entry_only_on_the_way_to_it() {
        let t = pit_track();
        let entry = t.pit_lane().unwrap().entry_start_s;
        let len = t.length();
        let before = |s: f64| before_the_entry(&call(false), &t, s);
        assert!(before(entry - 300.0));
        assert!(before(entry - 0.1));
        // At the entry and inside it the pit line leads.
        assert!(!before(entry));
        assert!(!before(entry + 0.1));
        assert!(!before(BOX_S));
        // A station of any lap, not only of the first.
        assert!(before(entry - 0.1 + len));
        assert!(!before(entry + 0.1 + len));
        assert!(before(entry - 0.1 - len));
        // A released car leaves the pits: never on its way in.
        assert!(!before_the_entry(&call(true), &t, entry - 300.0));
    }

    #[test]
    fn without_a_pit_lane_no_car_is_before_the_entry() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks");
        let t = sim_track::load_track(dir.join("aoyama_ring.track.json")).unwrap();
        assert!(t.pit_lane().is_none());
        assert!(!before_the_entry(&call(false), &t, 3000.0));
    }

    #[test]
    fn hold_needs_the_box_across_as_well_as_along() {
        let t = pit_track();
        let mut m = machine();
        // At the line, on the lane's edge: no stop.
        m.update(Some(&call(false)), &t, (BOX_S, 17.1, 1.0, 0.0));
        assert_eq!(m.phase(), Some(PitPhase::Approach));
        // In the box: a stop.
        m.update(Some(&call(false)), &t, (BOX_S, 20.0, 1.0, 0.0));
        assert_eq!(m.phase(), Some(PitPhase::Hold));
        // Displaced, it stays: race control decides.
        m.update(Some(&call(false)), &t, (BOX_S + 3.0, 16.0, 0.0, 0.0));
        assert_eq!(m.phase(), Some(PitPhase::Hold));
        m.update(Some(&call(true)), &t, (BOX_S + 3.0, 16.0, 0.0, 0.0));
        assert_eq!(m.phase(), Some(PitPhase::Leave));
    }

    #[test]
    fn a_stop_short_of_the_line_needs_the_full_dwell() {
        let t = pit_track();
        let mut m = machine();
        for _ in 0..59 {
            m.update(Some(&call(false)), &t, (BOX_S - 3.0, 20.0, 0.1, 0.0));
        }
        assert_eq!(m.phase(), Some(PitPhase::Approach));
        m.update(Some(&call(false)), &t, (BOX_S - 3.0, 20.0, 0.1, 0.0));
        assert_eq!(m.phase(), Some(PitPhase::Hold));
    }

    #[test]
    fn past_the_line_the_car_gives_up_and_the_hand_back_needs_convergence() {
        let t = pit_track();
        let mut m = machine();
        let c = m
            .update(Some(&call(false)), &t, (BOX_S + 5.1, 16.0, 1.0, 0.0))
            .unwrap();
        assert_eq!(m.phase(), Some(PitPhase::Leave));
        assert!(c.box_area && c.bay_t.is_some());
        // Off the lane: the tracker keeps it.
        for _ in 0..30 {
            let c = m
                .update(Some(&call(true)), &t, (BOX_S + 8.0, 17.0, 5.0, 0.0))
                .unwrap();
            assert!(c.box_area);
        }
        // On the lane, straight: 15 ticks.
        for k in 0..15 {
            let c = m
                .update(Some(&call(true)), &t, (BOX_S + 9.0, 15.0, 5.0, 0.0))
                .unwrap();
            assert_eq!(c.box_area, k < 14, "tick {k}");
        }
    }

    #[test]
    fn the_bypass_waits_its_full_time_and_ends_past_the_car() {
        let t = pit_track();
        let mut m = machine();
        let s0 = BOX_S - 60.0;
        let i = call(false);
        let mut p = PerceivedSelf::zeroed();
        p.s = s0;
        p.t = 15.0;
        let dead = car(14.0, 15.0, 0.0);
        let step = |m: &mut PitMachine, p: &PerceivedSelf, c: PerceivedCar| {
            m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
            m.bypass(std::iter::once(c), &t, Some(&i), p, 2.36, 1.0)
        };
        for k in 0..299 {
            let b = step(&mut m, &p, dead).unwrap();
            assert_eq!(b.target_t, None, "tick {k}: stand-off only");
        }
        let b = step(&mut m, &p, dead).unwrap();
        assert_eq!(b.target_t, Some(12.5));
        assert_eq!(b.cap, BYPASS_TURN_CAP_MPS);
        assert_eq!(m.bypass_id(), Some(1));
        // Beside it: the higher cap.
        p.t = 12.5;
        let b = step(&mut m, &p, car(0.0, 15.0, 0.0)).unwrap();
        assert_eq!(b.cap, BYPASS_CAP_MPS);
        // Past it: back to the lane, then nothing.
        let b = step(&mut m, &p, car(-7.0, 15.0, 0.0)).unwrap();
        assert_eq!(b.target_t, Some(15.0));
        assert_eq!(m.bypass_id(), None);
        p.t = 15.0;
        assert_eq!(step(&mut m, &p, car(-9.0, 15.0, 0.0)), None);
    }

    #[test]
    fn the_stand_off_keeps_room_behind_a_standing_car_only() {
        let t = pit_track();
        let mut m = machine();
        let i = call(false);
        let mut p = PerceivedSelf::zeroed();
        p.s = BOX_S - 100.0;
        p.t = 15.0;
        p.speed = 10.0;
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        let b = m
            .bypass(
                std::iter::once(car(30.0, 15.0, 0.0)),
                &t,
                Some(&i),
                &p,
                2.36,
                1.0,
            )
            .unwrap();
        let gap: f64 = 30.0 - (2.36 + 2.3) - 8.0;
        assert!((b.cap - (2.0 * 2.5 * gap).sqrt()).abs() < 1e-12);
        // Moving, or in its bay: none.
        assert_eq!(
            m.bypass(
                std::iter::once(car(30.0, 15.0, 5.0)),
                &t,
                Some(&i),
                &p,
                2.36,
                1.0
            ),
            None
        );
        assert_eq!(
            m.bypass(
                std::iter::once(car(30.0, 20.0, 0.0)),
                &t,
                Some(&i),
                &p,
                2.36,
                1.0
            ),
            None
        );
    }

    #[test]
    fn on_the_bay_path_the_path_decides_about_a_parked_car() {
        let t = pit_track();
        let mut m = machine();
        let size = (2.36, 1.0);
        // Leaving box k, 8.6 m past it, on the path; the neighbour 15 m on at t 19.86.
        let d_past = 8.6;
        let path_t = 15.0 + 5.0 * smoothstep(1.0 - d_past / BAY_LENGTH_M);
        m.update(Some(&call(true)), &t, (BOX_S + 1.0, 20.0, 0.0, 0.0));
        m.update(Some(&call(true)), &t, (BOX_S + d_past, path_t, 0.0, 0.0));
        assert_eq!(
            m.path_clears(&car(15.0 - d_past, 19.86, 0.0), path_t, size),
            Some(true)
        );
        // A neighbour intruding into the bay is seen.
        assert_eq!(
            m.path_clears(&car(15.0 - d_past - 2.7, 19.0, 0.0), path_t, size),
            Some(false)
        );
        // Off the path: the path does not decide.
        assert_eq!(
            m.path_clears(&car(6.4, 19.86, 0.0), path_t + 1.0, size),
            None
        ); // Section 17.1: the car's own deviation toward the parked car counts. The nearest
           // parked car that the path clears is not cleared from 0.4 m off the path toward it,
           // and still is from 0.4 m off it the other way.
        let ds = 15.0 - d_past;
        let edge = (0..400)
            .map(|k| 17.0 + 0.01 * f64::from(k))
            .find(|&ct| m.path_clears(&car(ds, ct, 0.0), path_t, size) == Some(true))
            .expect("some t clears");
        assert_eq!(
            m.path_clears(&car(ds, edge, 0.0), path_t + 0.4, size),
            Some(false)
        );
        assert_eq!(
            m.path_clears(&car(ds, edge, 0.0), path_t - 0.4, size),
            Some(true)
        );
    }

    #[test]
    fn the_give_way_looks_along_the_whole_path() {
        let t = pit_track();
        // Rising t: the lowest is here, though the end of the preview is far from the line.
        let rising = Trajectory::linear_for_test(&t, 2.0, 0.05);
        let here = rising.t_at(500.0);
        assert!((path_lowest_t(&t, &rising, 500.0, 174.0) - here).abs() < 1e-6);
        assert!(rising.t_at(674.0) - here > GIVE_WAY_OFFSET_M);
        // Falling t: the end of the preview, between samples too.
        let falling = Trajectory::linear_for_test(&t, 2.0, -0.05);
        let end = falling.t_at(674.0);
        assert!((path_lowest_t(&t, &falling, 500.0, 174.0) - end).abs() < 1e-6);
        // The other car 6 m behind on the path: a conflict while the end has left it.
        let c = car(-6.0, here, 65.0);
        assert!(merge_conflict(here + 4.0, 58.0, here, &c).is_some());
        assert!(merge_conflict(here + 4.0, 58.0, rising.t_at(674.0), &c).is_none());
    }

    #[test]
    fn a_give_way_holding_at_the_end_of_the_call_goes_on_until_clear_or_time_up() {
        let t = pit_track();
        let i = call(true);
        let tr = &Trajectory::linear_for_test(&t, 2.0, 0.0);
        let mut p = PerceivedSelf::zeroed();
        p.s = 815.0;
        p.t = tr.t_at(815.0) + 4.0;
        p.speed = 58.0;
        let behind = car(-6.0, tr.t_at(815.0), 65.0);
        // Holding under the call.
        let mut m = machine();
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        assert!(m
            .give_way(std::iter::once(behind), &t, tr, &p, None)
            .is_some());
        // The call ends: it goes on.
        m.update(None, &t, (p.s, p.t, p.speed, 0.0));
        assert!(m.give_way_after_call());
        assert!(m
            .give_way(std::iter::once(behind), &t, tr, &p, None)
            .is_some());
        // Clear: it ends, and does not come back.
        m.update(None, &t, (p.s, p.t, p.speed, 0.0));
        assert!(m.give_way(std::iter::empty(), &t, tr, &p, None).is_none());
        assert!(!m.give_way_after_call());
        // Time up with a train: at most the bound.
        let mut m = machine();
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        m.give_way(std::iter::once(behind), &t, tr, &p, None);
        m.update(None, &t, (p.s, p.t, p.speed, 0.0));
        for _ in 0..GIVE_WAY_AFTER_CALL_TICKS {
            assert!(m.give_way_after_call());
            m.give_way(std::iter::once(behind), &t, tr, &p, None);
        }
        assert!(!m.give_way_after_call());
        // Not holding at the end of the call: nothing after it.
        let mut m = machine();
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        m.update(None, &t, (p.s, p.t, p.speed, 0.0));
        assert!(!m.give_way_after_call());
    }

    /// A car 6.9 m ahead on the track, and the driver wide of it, at `s`.
    fn wide_of_a_car_ahead(
        t: &Track,
        s: f64,
        room: f64,
    ) -> (Trajectory, PerceivedSelf, PerceivedCar) {
        let w = t.frame_at(s).width_left;
        let tr = Trajectory::linear_for_test(t, 2.0, (w - room) / s);
        let mut p = PerceivedSelf::zeroed();
        p.s = s;
        p.t = w;
        p.speed = 50.0;
        (tr, p, car(6.9, w - 5.0, 52.0))
    }

    #[test]
    fn past_the_road_a_line_near_the_white_line_narrows_the_give_way_and_does_not_end_it() {
        let t = pit_track();
        let i = call(true);
        let (tr, p, c) = wide_of_a_car_ahead(&t, 1023.0, 2.0);
        let mut m = machine();
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        let g = m.give_way(std::iter::once(c), &t, &tr, &p, None).unwrap();
        // Section 18: the line comes nearer the white line ahead, so the offset is the least
        // room over 6 s of road (`GIVE_WAY_ROOM_REACH_S`), below the 2 m here.
        let least = path_least_room(&t, &tr, p.s, p.speed * GIVE_WAY_ROOM_REACH_S);
        assert!(
            least < 2.0 && (g.offset - least).abs() < 1e-9,
            "offset {}",
            g.offset
        );
        assert_eq!(g.cap, Some(47.0));
        // After the call as well: it stays held, and the conflict's end still ends it.
        m.update(None, &t, (p.s, p.t, p.speed, 0.0));
        assert!(m.give_way_after_call());
        assert!(m.give_way(std::iter::once(c), &t, &tr, &p, None).is_some());
        assert!(m.give_way_after_call());
        let clear = car(8.1, c.t, 52.0);
        assert!(m
            .give_way(std::iter::once(clear), &t, &tr, &p, None)
            .is_none());
        assert!(!m.give_way_after_call());
    }

    #[test]
    fn with_more_room_than_the_offset_the_give_way_is_as_before_and_with_none_it_keeps_the_line() {
        let t = pit_track();
        let i = call(true);
        let (tr, p, c) = wide_of_a_car_ahead(&t, 1023.0, 5.0);
        let mut m = machine();
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        let g = m.give_way(std::iter::once(c), &t, &tr, &p, None).unwrap();
        assert_eq!(g.offset, GIVE_WAY_OFFSET_M);
        // The line beyond the white line: no offset at all, never a negative one.
        let (tr, mut p, c) = wide_of_a_car_ahead(&t, 1023.0, -1.0);
        p.t += 1.0;
        let c = car(c.ds, c.t + 4.0, c.s_dot);
        let g = m.give_way(std::iter::once(c), &t, &tr, &p, None).unwrap();
        assert_eq!(g.offset, 0.0);
    }

    /// S4 row 2 (`docs/overtaking-v3-s4.md`): on the exit road the give-way lets go (no room for
    /// its offset); with the return check the offset is kept while the return is blocked.
    #[test]
    fn s4_the_return_waits_for_a_car_alongside_or_closing() {
        let t = pit_track();
        let i = call(true);
        // in the limit zone, where the give-way gives nothing
        let tr = Trajectory::linear_for_test(&t, 2.0, 0.0);
        let mut p = PerceivedSelf::zeroed();
        p.s = BOX_S - 40.0;
        p.t = 2.0;
        p.speed = 50.0;
        let half = Some((2.3, 1.0));
        let w = p.t;
        let held = |c: PerceivedCar, check: Option<(f64, f64)>| {
            let mut m = machine();
            m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
            m.last_give_way_offset = 2.0;
            m.give_way(std::iter::once(c), &t, &tr, &p, check)
        };
        let room = (t.frame_at(p.s).width_left - tr.t_at(p.s)).min(path_least_room(
            &t,
            &tr,
            p.s,
            p.speed * GIVE_WAY_ROOM_REACH_S,
        ));
        assert!(room > 0.5, "room {room}");
        // alongside on the return side, 2.5 m away
        let g = held(car(0.0, w - 2.5, 50.0), half).expect("alongside holds");
        // fix 2: at least side by side with it (0.6 m between the bodies), and a lift for it
        let floor = (w - 2.5) + 1.0 + 1.0 + 0.6 - tr.t_at(p.s);
        assert!(
            (g.offset - room.clamp(0.0, 2.0).max(floor)).abs() < 1e-12,
            "offset {}",
            g.offset
        );
        assert_eq!(g.cap, Some(45.0));
        // 20 m behind, closing at 8 m/s
        assert!(held(car(-20.0, w - 2.5, 58.0), half).is_some());
        // released: entirely ahead, behind and not closing, on the far side, far from the line
        assert!(held(car(7.0, w - 2.5, 50.0), half).is_none());
        assert!(held(car(-20.0, w - 2.5, 50.0), half).is_none());
        assert!(held(car(0.0, w + 2.5, 50.0), half).is_none());
        assert!(held(car(0.0, w - 6.0, 50.0), half).is_none());
        // switch off: as before
        assert!(held(car(0.0, w - 2.5, 50.0), None).is_none());
        // after the call: the hold counts as holding, bounded by the 20 s
        let mut m = machine();
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        m.last_give_way_offset = 2.0;
        let c = car(0.0, w - 2.5, 50.0);
        assert!(m.give_way(std::iter::once(c), &t, &tr, &p, half).is_some());
        m.update(None, &t, (p.s, p.t, p.speed, 0.0));
        for _ in 0..GIVE_WAY_AFTER_CALL_TICKS {
            assert!(m.give_way_after_call());
            assert!(m.give_way(std::iter::once(c), &t, &tr, &p, half).is_some());
        }
        assert!(!m.give_way_after_call());
        // a new call starts with nothing held
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        assert!(m.give_way(std::iter::once(c), &t, &tr, &p, half).is_none());
    }

    #[test]
    fn on_the_exit_road_the_white_line_still_keeps_the_give_way_off() {
        let t = pit_track();
        let i = call(true);
        let (tr, p, c) = wide_of_a_car_ahead(&t, 300.0, 2.0);
        let mut m = machine();
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        assert!(m.give_way(std::iter::once(c), &t, &tr, &p, None).is_none());
    }

    /// Latches a machine in `Leave` on a standing car 14 m ahead, at `s` in the zone.
    fn latched_in_leave(t: &Track, s: f64) -> (PitMachine, PerceivedSelf, PitInstruction) {
        let mut m = machine();
        let i = call(true);
        let mut p = PerceivedSelf::zeroed();
        p.s = s;
        p.t = 15.0;
        for _ in 0..300 {
            m.update(Some(&i), t, (p.s, p.t, p.speed, 0.0));
            m.bypass(
                std::iter::once(car(14.0, 15.0, 0.0)),
                t,
                Some(&i),
                &p,
                2.36,
                1.0,
            );
        }
        assert_eq!(m.bypass_id(), Some(1));
        (m, p, i)
    }

    #[test]
    fn the_bypass_lets_go_of_a_car_that_drives_off_ahead_and_returns_to_the_lane() {
        let t = pit_track();
        let (mut m, mut p, i) = latched_in_leave(&t, 100.0);
        p.t = 12.5;
        p.speed = 3.0;
        // Moving, but below the release speed: still latched.
        let slow = car(14.0, 15.0, 0.9);
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        m.bypass(std::iter::once(slow), &t, Some(&i), &p, 2.36, 1.0);
        assert_eq!(m.bypass_id(), Some(1));
        // Driving off ahead: let go, and back to the lane.
        let gone = car(14.0, 15.0, 5.0);
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        let b = m
            .bypass(std::iter::once(gone), &t, Some(&i), &p, 2.36, 1.0)
            .unwrap();
        assert_eq!(m.bypass_id(), None);
        assert_eq!(b.target_t, Some(15.0));
    }

    #[test]
    fn the_bypass_holds_its_side_of_a_car_moving_while_alongside() {
        let t = pit_track();
        let (mut m, mut p, i) = latched_in_leave(&t, 100.0);
        p.t = 12.5;
        let alongside = car(1.0, 15.0, 5.0);
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        let b = m
            .bypass(std::iter::once(alongside), &t, Some(&i), &p, 2.36, 1.0)
            .unwrap();
        assert_eq!(m.bypass_id(), Some(1));
        assert_eq!(b.target_t, Some(12.5));
    }

    #[test]
    fn past_the_zone_the_latch_stays_on_a_standing_car_but_the_way_back_ends() {
        let t = pit_track();
        // Latched, the standing car still ahead, just past the zone's end.
        let (mut m, mut p, i) = latched_in_leave(&t, 100.0);
        p.t = 12.5;
        p.s = 121.0;
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        let c = car(14.0, 15.0, 0.0);
        assert!(m
            .bypass(std::iter::once(c), &t, Some(&i), &p, 2.36, 1.0)
            .is_some());
        assert_eq!(m.bypass_id(), Some(c.id));
        // Passed there: the latch ends, and no way back to the lane follows it.
        let past = car(-7.0, 15.0, 0.0);
        assert_eq!(
            m.bypass(std::iter::once(past), &t, Some(&i), &p, 2.36, 1.0),
            None
        );
        assert_eq!(m.bypass_id(), None);
        // On the way back to the lane.
        let (mut m, mut p, i) = latched_in_leave(&t, 100.0);
        p.t = 12.5;
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        let b = m.bypass(std::iter::once(past), &t, Some(&i), &p, 2.36, 1.0);
        assert_eq!(b.unwrap().target_t, Some(15.0));
        p.s = 121.0;
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        assert_eq!(
            m.bypass(std::iter::once(past), &t, Some(&i), &p, 2.36, 1.0),
            None
        );
    }

    #[test]
    fn past_the_zone_a_car_moving_alongside_is_let_go_of_and_the_side_stays_fixed() {
        let t = pit_track();
        // Section 17.3: inside the zone the latch holds a car moving alongside (as before)...
        let (mut m, mut p, i) = latched_in_leave(&t, 100.0);
        p.t = 12.5;
        // ...and its side stays the latch's even when the car's t moves below the usual
        // threshold (14.5): the target does not flip across it.
        let drifted = car(1.0, 14.0, 0.0);
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        let b = m
            .bypass(std::iter::once(drifted), &t, Some(&i), &p, 2.36, 1.0)
            .unwrap();
        assert_eq!(m.bypass_id(), Some(1));
        assert!(b.target_t.unwrap() < 14.0, "same side: {:?}", b.target_t);
        // Past the zone the same car moving alongside is let go of at once.
        p.s = 121.0;
        m.update(Some(&i), &t, (p.s, p.t, p.speed, 0.0));
        let alongside = car(1.0, 15.0, 5.0);
        assert_eq!(
            m.bypass(std::iter::once(alongside), &t, Some(&i), &p, 2.36, 1.0),
            None
        );
        assert_eq!(m.bypass_id(), None);
    }

    #[test]
    fn the_limiter_cuts_the_throttle_at_its_speed_and_only_there() {
        assert_eq!(limited_throttle(0.7, 15.99, Some(16.0)), 0.7);
        assert_eq!(limited_throttle(0.7, 16.0, Some(16.0)), 0.0);
        assert_eq!(limited_throttle(0.7, 30.0, None), 0.7);
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
