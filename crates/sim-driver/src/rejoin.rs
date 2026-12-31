//! REJOIN-1 (Phase 5 Amendment 4 §4, `docs/rejoin.md`): the off-track rejoin.
//!
//! A per-driver state machine. It reads the perceived self, the driver's own flag,
//! tactile divider contact, and the delayed `TrafficView`. It acts via normal driving
//! controls, never a pose correction. Without an entry condition nothing changes.

use crate::lateral::engagement_bounds;
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::traffic_gate::projected_half_extents;
use sim_line::{Corridor, Trajectory};
use sim_math::DetMath;
use sim_math::{clamp, wrap_angle};
use sim_track::{SurfaceKind, Track, TrackCoord};

/// Amendment 6 (`docs/rejoin-fix.md` 13.2, 13.5): beyond this body-aware distance from the edge the bearing is taken in the
/// world, to an aim `2 REJOIN_FAR_M` ahead [m].
pub const REJOIN_FAR_M: f64 = 30.0;

/// Settle regime (docs/rejoin-fix.md 3.2): above this speed the ordinary Controller steers
/// and the rejoin only lifts and brakes lightly [m/s].
pub const REJOIN_SETTLE_SPEED_MPS: f64 = 15.0;
/// Brake ceiling while settling (about 0.4 g, leaving lateral grip on grass).
pub const REJOIN_SETTLE_BRAKE_MAX: f64 = 0.30;
/// A heading error above this at a low speed starts the rejoin [rad] (60°).
pub const REJOIN_ENTRY_HEADING_RAD: f64 = std::f64::consts::FRAC_PI_3;
/// The speed below which the heading condition applies [m/s].
pub const REJOIN_ENTRY_SPEED_MPS: f64 = 15.0;
/// Speed cap while rejoining [m/s].
pub const REJOIN_SPEED_CAP_MPS: f64 = 10.0;
/// Minimum distance ahead of the rejoin point [m]; it is at least `2 |Δt|`.
pub const REJOIN_AIM_MIN_M: f64 = 20.0;
/// Upper bound of the distance behind within which a car blocks crossing back [m].
pub const REJOIN_GATE_BEHIND_M: f64 = 150.0;
/// Floor of the rejoin-back gate: a car this close behind always blocks [m].
pub const REJOIN_GATE_FLOOR_M: f64 = 25.0;
/// Time gap demanded at the start of an episode [s] ...
pub const REJOIN_GATE_GAP_S: f64 = 3.0;
/// ... falling linearly to this gap [s] ...
pub const REJOIN_GATE_GAP_MIN_S: f64 = 1.0;
/// ... between these times blocked in the episode [s].
pub const REJOIN_GATE_RAMP_FROM_S: f64 = 5.0;
pub const REJOIN_GATE_RAMP_TO_S: f64 = 25.0;
/// After the gate opens only the floor blocks for this many ticks (3 s).
pub const REJOIN_GATE_COMMIT_TICKS: u32 = 180;
/// Decision ticks per second (the fixed time step).
const TICKS_PER_S: f64 = 60.0;
const TICKS_PER_S_U32: u32 = 60;
/// While blocked, the aim lies this far beyond the limit edge, over the half width [m].
pub const REJOIN_HOLD_OUTSIDE_M: f64 = 1.0;
/// The bearing that gives full lock [rad] (30°).
pub const REJOIN_FULL_LOCK_BEARING_RAD: f64 = std::f64::consts::FRAC_PI_6;
/// Beyond this bearing the previous turn direction is kept [rad] (170°).
pub const REJOIN_HYSTERESIS_BEARING_RAD: f64 = 170.0 * std::f64::consts::PI / 180.0;
/// Exit: inside the limits with the heading error below this [rad] (15°) ...
pub const REJOIN_EXIT_HEADING_RAD: f64 = 15.0 * std::f64::consts::PI / 180.0;
/// ... for this many ticks (1 s).
pub const REJOIN_EXIT_TICKS: u32 = 60;
/// Rear wheelspin traction limit while rejoining: above this driven-wheel slip ratio the
/// throttle ceiling falls by `REJOIN_TC_DOWN` per tick, below it it recovers by
/// `REJOIN_TC_UP` up to `REJOIN_TC_MAX` (a low-grip run-off spins the rear wheels at the
/// Controller's launch throttle, which takes all lateral grip).
pub const REJOIN_TC_SLIP: f64 = 1.0;
const REJOIN_TC_DOWN: f64 = 0.05;
const REJOIN_TC_UP: f64 = 0.01;
const REJOIN_TC_MAX: f64 = 0.5;
const REJOIN_TC_MIN: f64 = 0.05;
/// Clutch ceiling while rejoining (`0` engaged): the Controller's launch bite (0.6) passes
/// too little torque against a run-off's rolling resistance, so the car stalls in place.
pub const REJOIN_CLUTCH_MAX: f64 = 0.3;

// ---- Gravel law (docs/rejoin-fix.md section 10.2-10.3) --------------------------------
/// Roll state (gravel, `3 <= v <= 15`): throttle below this speed, none at or above [m/s].
pub const GRAVEL_ROLL_THROTTLE_BELOW_MPS: f64 = 10.0;
/// Roll state throttle (the first-run record's command: throttle 0.5 at clutch 0.3).
pub const GRAVEL_ROLL_THROTTLE: f64 = 0.5;
/// Below this speed on gravel the Low state applies (and Crawl may start) [m/s].
pub const GRAVEL_LOW_SPEED_MPS: f64 = 3.0;
/// Crawl starts when the car travelled less than this over the last `GRAVEL_STUCK_WINDOW_S` [m].
pub const GRAVEL_STUCK_TRAVEL_M: f64 = 2.0;
/// The stuck window [s] (sampled once a second).
pub const GRAVEL_STUCK_WINDOW_S: usize = 10;
/// Crawl: fixed throttle.
pub const GRAVEL_CRAWL_THROTTLE: f64 = 0.32;
/// Crawl: steering magnitude limit.
pub const GRAVEL_CRAWL_STEER_MAX: f64 = 0.15;
/// Crawl lasts at most this many ticks (30 s).
pub const GRAVEL_CRAWL_TICKS: u32 = 1800;
/// A Crawl that covered less than this in its 30 s ends Beached [m].
pub const GRAVEL_CRAWL_MIN_TRAVEL_M: f64 = 10.0;
/// Beached requires the innermost body point at least this far beyond the limit [m].
pub const GRAVEL_BEACHED_D_IN_M: f64 = 0.3;
/// A perceived car overlapping laterally within this distance ahead allows braking [m].
pub const GRAVEL_BRAKE_EXCEPTION_M: f64 = 15.0;
/// Position samples kept (one per second): the oldest is 10 to 11 s old.
const HIST_N: usize = GRAVEL_STUCK_WINDOW_S + 1;

/// How the throttle, gear and clutch are commanded this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Drive {
    /// REJOIN-1 law (traction limit, clutch ceiling) or, with `settle`, lift and brake.
    Law,
    /// Gravel Roll: gear 1, clutch 0.3, throttle 0.5 below 10 m/s, 0 above.
    Roll,
    /// Gravel Crawl: gear 1, clutch 0, fixed throttle, steering limited.
    Crawl,
    /// Back away from an obstruction; brake before returning to first.
    BackOut,
    Arrest,
    /// Stay braked at a confirmed divider until the complete manoeuvre has room.
    WaitForGap,
    /// A settled rollover in protected runoff cannot be driven back to the track.
    ParkOverturned,
    /// Latched end state: throttle 0, brake 1, steer 0, gear 1.
    Beached,
}

/// Read-only record of a Beached car (the 6B DNF input; classification is not done here).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeachedInfo {
    /// Decision tick at which the car latched Beached.
    pub tick: u64,
    /// Decision tick at which the episode's first Crawl began.
    pub first_crawl_tick: u64,
    /// The driver's perceived grip `g_plan` at the first Crawl (`None` without a belief).
    pub grip_at_first_crawl: Option<f64>,
}

/// What the rejoin imposes this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RejoinCommand {
    /// Throttle / gear / clutch mode (gravel law).
    pub drive: Drive,
    /// The driver's centre is on gravel: the brake is zero unless `overlap`.
    pub gravel: bool,
    /// A perceived car overlaps laterally within 15 m ahead: the Planner's brake is allowed.
    pub overlap: bool,
    /// Settle regime: the ordinary Controller keeps the steering and the clutch, the rejoin
    /// sets no speed cap, the throttle is lifted and the brake is limited. `steer`,
    /// `speed_cap` and `blocked` carry no meaning then.
    pub settle: bool,
    /// Steering command in [-1, 1] (`ControlInput` convention: positive right).
    pub steer: f64,
    /// Speed cap [m/s].
    pub speed_cap: f64,
    /// Throttle ceiling (traction limit) in [0, 1].
    pub throttle_cap: f64,
    /// Applied throttle while powered crawl is active.
    pub crawl_power: f64,
    /// Crossing back is held by gate T.
    pub blocked: bool,
}

/// Recognizes the stuck feedback oscillation itself. A single sign-late
/// correction is expected after transient slip; it does not change authority.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct AttitudeCycle {
    mismatch_sign: i8,
    mismatch_ticks: u8,
    last_sign: i8,
    last_epoch: u32,
    bouts: u8,
    proven: bool,
}
impl AttitudeCycle {
    fn observe(&mut self, age: u32, old: f64, short: Option<f64>) -> bool {
        let Some(fresh) = short else {
            *self = Self::default();
            return false;
        };
        if self.proven {
            return true;
        }
        if age.saturating_sub(self.last_epoch) > 115 {
            self.last_sign = 0;
            self.bouts = 0;
        }
        // An adverse delivered command above one tenth of available
        // steering already matters. Require the current sensed heading
        // itself to be clear (.10rad) independently of command scaling.
        let s = if old.abs() >= 0.10 * REJOIN_FULL_LOCK_BEARING_RAD
            && fresh.abs() >= 0.10
            && old * fresh < 0.
        {
            if fresh > 0. {
                1
            } else {
                -1
            }
        } else {
            0
        };
        self.mismatch_ticks = if s == 0 {
            0
        } else if s == self.mismatch_sign {
            self.mismatch_ticks.saturating_add(1)
        } else {
            1
        };
        self.mismatch_sign = s;
        if s != 0 && self.mismatch_ticks == 7 {
            if s != self.last_sign {
                self.last_sign = s;
                self.last_epoch = age;
                self.bouts = self.bouts.saturating_add(1);
            }
            self.proven = self.bouts >= 4;
        }
        self.proven
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ReverseSpace {
    Runoff,
    Shoulder,
    Divider,
}

const REVERSE_TICKS: u32 = 240;
const ARREST_TICKS: u32 = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum BackOut {
    #[default]
    Ready,
    Moving {
        remaining: u32,
        steer: f64,
        space: ReverseSpace,
    },
    Arrest {
        remaining: u32,
        divider: bool,
    },
    Done,
}

/// About 143 degrees from the local road normal, not a banked or merely side-on car.
pub(crate) const OVERTURN_UP_DOT: f64 = -0.80;

/// Own-car attitude and motion, with the entire chassis clear of the racing surface.
#[derive(Clone, Copy)]
pub(crate) struct OverturnSample {
    pub(crate) up_dot_ground: f64,
    pub(crate) angular_speed_sq: f64,
    pub(crate) speed_sq: f64,
    pub(crate) vertical_speed: f64,
}

/// Keep attempting ordinary recovery through a transient roll. Only a car that
/// stays on its roof in the runoff can give up, and only after braking to rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct OverturnWatch {
    enabled: bool,
    roof_ticks: u8,
    parked_ticks: u8,
    retire: bool,
}

impl OverturnWatch {
    fn observe(&mut self, sample: Option<OverturnSample>) -> bool {
        const ROOF_TICKS: u8 = 60;
        const PARK_TICKS: u8 = 30;
        if !self.enabled {
            return false;
        }
        if self.retire {
            return true;
        }
        let Some(s) = sample.filter(|s| s.up_dot_ground <= OVERTURN_UP_DOT) else {
            self.roof_ticks = 0;
            self.parked_ticks = 0;
            return false;
        };
        if self.roof_ticks < ROOF_TICKS {
            if s.angular_speed_sq <= 0.70 * 0.70 && s.vertical_speed.abs() <= 0.40 {
                self.roof_ticks += 1;
            } else {
                self.roof_ticks = 0;
            }
        }
        if self.roof_ticks < ROOF_TICKS {
            return false;
        }
        let stopped = s.speed_sq <= 0.12 * 0.12 && s.angular_speed_sq <= 0.12 * 0.12;
        self.parked_ticks = if stopped { self.parked_ticks + 1 } else { 0 };
        self.retire = self.parked_ticks >= PARK_TICKS;
        true
    }
}

/// The rejoin state machine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rejoin {
    active: bool,
    pub(crate) close_runoff_escape: bool,
    /// Racecraft v2: a car that stands is not one that comes. Two cars that spun together waited
    /// for each other for good.
    pub(crate) standing_does_not_come: bool,
    pub(crate) divider_flagged: bool,
    pub(crate) divider_contact: bool,
    overturn: OverturnWatch,
    divider_ticks: u32,
    back_out: BackOut,
    turn_origin: Option<(f64, u32)>,
    clear_ticks: u32,
    attitude_cycle: AttitudeCycle,
    /// Turn direction kept while the aim is behind (`+1` left, `-1` right, `0` none yet).
    turn: f64,
    /// Current throttle ceiling of the traction limit.
    throttle_cap: f64,
    /// Ticks the rejoin-back gate has blocked in this episode (monotone, never reset).
    blocked_ticks: u32,
    /// Ticks left in which only the gate floor blocks (after the gate opened).
    commit_ticks: u32,
    /// The gate blocked on the previous tick.
    was_blocked: bool,
    /// Number of rejoin episodes started (telemetry).
    pub episodes: u32,
    /// Gate T verdict of the latest tick (telemetry only; never read by the control law).
    last_blocked: bool,
    last_command_cap: f64,
    /// Ticks since the episode started (drives the one-second position samples).
    age: u32,
    /// Track positions `(s, t)` sampled once a second (ring).
    hist: [(f64, f64); HIST_N],
    /// Crawl in progress.
    crawling: bool,
    /// Ticks the current Crawl has run.
    crawl_ticks: u32,
    /// Consecutive slow and low-slip powered-crawl ticks.
    crawl_still_ticks: u32,
    /// One bounded launch aid within a recovery episode; zero when not attempted.
    crawl_aid_ticks: u32,
    /// Position at the start of the current Crawl.
    crawl_from: (f64, f64),
    /// Crawls started in this episode.
    pub crawls: u32,
    /// Tick and perceived grip of the episode's first Crawl.
    first_crawl: Option<(u64, Option<f64>)>,
    /// Latched Beached state (never reset).
    beached: Option<BeachedInfo>,
}

/// The inputs of one rejoin tick.
pub(crate) struct RejoinInput<'a> {
    /// Absolute decision tick (telemetry stamps only).
    pub tick: u64,
    /// The driver's perceived grip `g_plan` (stamped on the first Crawl; never read by a law).
    pub grip: Option<f64>,
    pub perceived: &'a PerceivedSelf,
    pub track: &'a Track,
    pub corridor: &'a Corridor,
    pub trajectory: &'a Trajectory,
    pub half_length: f64,
    pub half_width: f64,
    /// The body centre ahead of the centre of gravity along the car's own axis [m].
    pub center_x: f64,
    /// Largest driven (rear) wheel slip ratio, felt like the front lock of `lock_release`.
    pub rear_slip: f64,
}

/// The time gap demanded after `tau` seconds blocked in the episode [s].
pub(crate) fn gate_gap_s(tau: f64) -> f64 {
    if tau <= REJOIN_GATE_RAMP_FROM_S {
        REJOIN_GATE_GAP_S
    } else if tau >= REJOIN_GATE_RAMP_TO_S {
        REJOIN_GATE_GAP_MIN_S
    } else {
        let f = (tau - REJOIN_GATE_RAMP_FROM_S) / (REJOIN_GATE_RAMP_TO_S - REJOIN_GATE_RAMP_FROM_S);
        REJOIN_GATE_GAP_S + f * (REJOIN_GATE_GAP_MIN_S - REJOIN_GATE_GAP_S)
    }
}

/// Amendment 6: the bearing (positive left) from the car at `(s, t)` with yaw `psi` to the
/// track point `(s_aim, t_aim)`, both placed in the world, the heading being the tangent at `s`
/// turned by `psi`.
pub(crate) fn world_bearing(
    track: &Track,
    s: f64,
    t: f64,
    psi: f64,
    s_aim: f64,
    t_aim: f64,
) -> f64 {
    let f = track.frame_at(s);
    let d = track.track_to_world(TrackCoord::new(s_aim, t_aim))
        - track.track_to_world(TrackCoord::new(s, t));
    let (sp, cp) = (psi.dsin(), psi.dcos());
    let fwd = f.tangent * cp + f.lateral * sp;
    let lat = f.lateral * cp + f.tangent * (-sp);
    d.dot(lat).datan2(d.dot(fwd))
}

/// How far behind a car blocks the ego: `min(150, 25 + h * max(s_dot - v, 0))` [m].
pub(crate) fn gate_distance_m(h: f64, s_dot: f64, v: f64) -> f64 {
    (REJOIN_GATE_FLOOR_M + h * (s_dot - v).max(0.0)).min(REJOIN_GATE_BEHIND_M)
}

impl Rejoin {
    /// Whether a rejoin is active.
    pub fn active(&self) -> bool {
        self.active
    }

    /// `(throttle ceiling, gate T blocked)` of the latest tick (read-only telemetry).
    pub fn telemetry(&self) -> (f64, bool) {
        (self.last_command_cap, self.last_blocked)
    }

    pub(crate) fn enable_overturn_retirement(&mut self) {
        self.overturn.enabled = true;
    }

    pub(crate) fn watches_overturn(&self) -> bool {
        self.overturn.enabled && self.active
    }

    pub(crate) fn overturned_at_rest(&self) -> bool {
        self.overturn.retire
    }

    pub(crate) fn park_overturned(
        &mut self,
        sample: Option<OverturnSample>,
        gravel: bool,
    ) -> Option<RejoinCommand> {
        if !self.overturn.observe(sample) {
            return None;
        }
        self.last_blocked = false;
        self.last_command_cap = 0.0;
        Some(RejoinCommand {
            drive: Drive::ParkOverturned,
            gravel,
            overlap: false,
            settle: false,
            steer: 0.0,
            speed_cap: 0.0,
            throttle_cap: 0.0,
            crawl_power: 0.0,
            blocked: false,
        })
    }

    /// One tick. `cars` is the ego-relative TrafficView. `None` when no rejoin is active.
    #[cfg(test)]
    pub fn update(
        &mut self,
        i: &RejoinInput<'_>,
        cars: impl Iterator<Item = PerceivedCar>,
    ) -> Option<RejoinCommand> {
        self.update_attitude(i, cars, None)
    }

    pub(crate) fn update_attitude(
        &mut self,
        i: &RejoinInput<'_>,
        cars: impl Iterator<Item = PerceivedCar>,
        short: Option<&PerceivedSelf>,
    ) -> Option<RejoinCommand> {
        let p = i.perceived;
        let s = i.track.wrap_s(p.s);
        // Body yaw relative to the track tangent.
        let psi = wrap_angle(p.heading_error + i.trajectory.heading_offset_at(s));
        let (right, left) = i.corridor.limit_bounds(s);
        let (_, ext) = projected_half_extents(i.half_length, i.half_width, psi);
        // The centre of the body. The position is the centre of gravity, and on several cars
        // the nose reaches further from it than the tail does (stage 1b of the driving rework).
        let body_s = i.track.wrap_s(s + i.center_x * psi.dcos());
        let body_t = p.t + i.center_x * psi.dsin();
        // How far the innermost body point is beyond the limit: positive only when the whole
        // body is outside (a driver running wide is not "off the track").
        let d_in = (right - (body_t + ext)).max((body_t - ext) - left);
        if !self.active {
            let spun = p.heading_error.abs() > REJOIN_ENTRY_HEADING_RAD
                && p.speed < REJOIN_ENTRY_SPEED_MPS;
            if !(d_in > 0.0 || spun) {
                return None;
            }
            self.active = true;
            self.clear_ticks = 0;
            self.attitude_cycle = AttitudeCycle::default();
            self.turn = 0.0;
            self.throttle_cap = REJOIN_TC_MAX;
            self.blocked_ticks = 0;
            self.commit_ticks = 0;
            self.was_blocked = false;
            self.back_out = BackOut::Ready;
            self.divider_ticks = 0;
            self.turn_origin = None;
            self.age = 0;
            self.crawling = false;
            self.crawl_ticks = 0;
            self.crawl_still_ticks = 0;
            self.crawl_aid_ticks = 0;
            self.crawls = 0;
            self.first_crawl = None;
            self.episodes = self.episodes.saturating_add(1);
        }
        // Beached is latched until the finish: controls only, no retry (section 10.3).
        if self.beached.is_some() {
            self.last_blocked = false;
            return Some(RejoinCommand::beached());
        }
        let settle = p.speed > REJOIN_SETTLE_SPEED_MPS;
        // Abort: a wheel is back inside the limits while settling; it was a wide run.
        if settle && d_in <= 0.0 {
            self.end_episode();
            return None;
        }
        // Exit: inside the limits and nearly aligned for 1 s.
        if p.within_limits && p.heading_error.abs() < REJOIN_EXIT_HEADING_RAD {
            self.clear_ticks += 1;
            if self.clear_ticks >= REJOIN_EXIT_TICKS {
                self.end_episode();
                return None;
            }
        } else {
            self.clear_ticks = 0;
        }

        // The rejoin point: the nearest body-aware edge, ahead by max(20 m, 2 |Δt|).
        let (lo0, hi0) = engagement_bounds(i.corridor, s, i.half_width);
        let dt_edge = (lo0 - p.t).max(p.t - hi0).max(0.0);
        // Amendment 6: far off, the aim is 60 m ahead (the near law's value at 30 m).
        let far = dt_edge > REJOIN_FAR_M;
        let ahead = if far {
            2.0 * REJOIN_FAR_M
        } else {
            REJOIN_AIM_MIN_M.max(2.0 * dt_edge)
        };
        let s_rj = i.track.wrap_s(s + ahead);
        let (lo, hi) = engagement_bounds(i.corridor, s_rj, i.half_width);
        let outside = !p.within_limits;
        // Gate T (Return only, so a car never steers outward at speed): a car behind (or
        // alongside) within a time gap, bounded in time, keeps the ego outside. The same
        // pass finds a car overlapping laterally within 15 m ahead (gravel brake exception).
        let tau = f64::from(self.blocked_ticks) / TICKS_PER_S;
        let h = if self.commit_ticks > 0 {
            0.0
        } else {
            gate_gap_s(tau)
        };
        let mut gate_hit = false;
        let mut overlap = false;
        let mut nearby = false;
        let mut positive_t_busy = false;
        let mut negative_t_busy = false;
        let mut room_behind = short.is_some();
        let mut shoulder_clear = short.is_some();
        // Reserve the remaining reverse time plus arrest, sight delay and a
        // forward turn. Do not start or continue on a held/dead-reckoned view.
        let divider_horizon = match self.back_out {
            BackOut::Ready if self.divider_contact => 4.0 + f64::from(REVERSE_TICKS) / TICKS_PER_S,
            BackOut::Moving {
                space: ReverseSpace::Divider,
                remaining,
                ..
            } => 4.0 + f64::from(remaining) / TICKS_PER_S,
            BackOut::Arrest { divider: true, .. } => 4.0,
            _ => 0.0,
        };
        let mut divider_clear = self.divider_flagged && short.is_some() && divider_horizon > 0.0;
        let mut fast_attitude_clear = true;
        for c in cars {
            // Include the other side of the track and immediate closing traffic.
            let closing = (-c.ds.signum() * c.s_dot).max(0.0);
            let sum_hl = i.half_length + c.half_length;
            let standing =
                self.standing_does_not_come && c.s_dot.abs() < 0.5 && c.t_dot.abs() < 0.5;
            // Past a standing car the turn needs the room of its own sweep.
            let standing_clear = standing && c.ds.abs() > sum_hl + 3.0;
            room_behind &= c.ds.abs() > 20.0 + 2.5 * closing;
            if divider_clear && !standing_clear {
                // Entire width, either direction, with a 40 m buffer and
                // 4 m/s² acceleration allowance. Never assume others will yield.
                let h = divider_horizon;
                divider_clear = c.ds.abs() > 40.0 + h * closing + 2.0 * h * h;
            }
            if self.close_runoff_escape {
                // The fallback may reach the outer paved shoulder. Reserve the full
                // reverse/brake manoeuvre and time for the approaching driver to see us.
                shoulder_clear &= c.ds.abs() > 40.0 + 5.5 * closing;
            }
            if short.is_some() && (c.t - p.t).abs() < 7.0 {
                let reach = 25.0
                    + if c.ds < 0. {
                        1.7 * (c.s_dot - p.speed).max(0.)
                    } else {
                        1.7 * (p.speed - c.s_dot).max(0.)
                    };
                fast_attitude_clear &= c.ds.abs() > reach;
            }
            nearby |= c.ds.abs() < 25.0 && (c.t - p.t).abs() < 8.0;
            // When facing backwards the nose sweeps towards decreasing s.
            let dt = c.t - p.t;
            if c.ds <= c.half_length
                && -c.ds <= sum_hl + 3.0
                && dt.abs() <= i.half_width + c.half_width + 2.0
            {
                positive_t_busy |= dt >= 0.0;
                negative_t_busy |= dt <= 0.0;
            }
            if c.ds <= sum_hl + 2.0
                && -c.ds <= gate_distance_m(h, c.s_dot, p.speed)
                && !(standing_clear && c.ds < 0.0)
            {
                gate_hit = true;
            }
            if c.ds > 0.0
                && c.ds - sum_hl <= GRAVEL_BRAKE_EXCEPTION_M
                && (c.t - p.t).abs() < i.half_width + c.half_width
            {
                overlap = true;
            }
        }
        let blocked = !settle && outside && gate_hit;
        if blocked {
            self.blocked_ticks = self.blocked_ticks.saturating_add(1);
            self.commit_ticks = 0;
        } else if !settle && self.was_blocked {
            self.commit_ticks = REJOIN_GATE_COMMIT_TICKS;
        } else if self.commit_ticks > 0 {
            self.commit_ticks -= 1;
        }
        self.was_blocked = blocked;
        let t_aim = if blocked {
            let (r_rj, l_rj) = i.corridor.limit_bounds(s_rj);
            let hold = i.half_width + REJOIN_HOLD_OUTSIDE_M;
            if p.t < 0.5 * (r_rj + l_rj) {
                r_rj - hold
            } else {
                l_rj + hold
            }
        } else {
            clamp(p.t, lo, hi)
        };

        // Gravel law (section 10.2): the surface under the driver's own centre.
        let gravel = i.track.surface_at(TrackCoord::new(p.s, p.t)) == SurfaceKind::Gravel;
        // One position sample a second, for the stuck test.
        let pos = (p.s, p.t);
        if self.age % TICKS_PER_S_U32 == 0 {
            self.hist[(self.age / TICKS_PER_S_U32) as usize % HIST_N] = pos;
        }
        self.age = self.age.saturating_add(1);

        if settle {
            self.attitude_cycle = AttitudeCycle::default();
            self.last_blocked = false;
            self.last_command_cap = 0.0;
            return Some(RejoinCommand {
                drive: Drive::Law,
                gravel,
                overlap,
                settle: true,
                steer: 0.0,
                speed_cap: REJOIN_SPEED_CAP_MPS,
                throttle_cap: 0.0,
                crawl_power: GRAVEL_CRAWL_THROTTLE,
                blocked: false,
            });
        }

        // Bearing of the aim in the vehicle frame (positive left), with hysteresis behind.
        // Keep the existing road target/epoch, and only compare it to
        // the short proprioceptive body attitude in the SAME road frame.
        // Restrict this to low-speed, settled, fully supported asphalt,
        // with no traffic pressure that could make early hand-back unsafe.
        let short_yaw = short.and_then(|q| {
            if far
                || blocked
                || outside
                || gravel
                || !fast_attitude_clear
                || !q.within_limits
                || self.age < 45
                || !(6.5..=11.0).contains(&q.speed)
                || psi.abs() > 0.72
                || i.track.surface_at(TrackCoord::new(q.s, q.t)) != SurfaceKind::Asphalt
            {
                return None;
            }
            let ss = i.track.wrap_s(q.s);
            let body = wrap_angle(q.heading_error + i.trajectory.heading_offset_at(ss));
            let (_, half) = projected_half_extents(i.half_length, i.half_width, body);
            let (r, l) = i.corridor.limit_bounds(ss);
            if q.t - half < r + 0.45
                || q.t + half > l - 0.45
                || body.abs() > 0.72
                || q.sideslip.abs() > 0.25
            {
                return None;
            }
            let at = i.track.frame_at(ss);
            let ref_frame = i.track.frame_at(s);
            let v = at.tangent * body.dcos() + at.lateral * body.dsin();
            Some(v.dot(ref_frame.lateral).datan2(v.dot(ref_frame.tangent)))
        });
        let target = (t_aim - p.t).datan2(ahead);
        let comparing = short_yaw
            .filter(|_| (t_aim - p.t).abs() <= 0.10)
            .map(|a| wrap_angle(a - target));
        let proven = self
            .attitude_cycle
            .observe(self.age, wrap_angle(psi - target), comparing);
        let control_yaw = if proven {
            short_yaw.unwrap_or(psi)
        } else {
            psi
        };
        let bearing = if far {
            world_bearing(i.track, s, p.t, psi, s_rj, t_aim)
        } else {
            wrap_angle((t_aim - p.t).datan2(ahead) - control_yaw)
        };
        if bearing.abs() > REJOIN_HYSTERESIS_BEARING_RAD
            && !outside
            && p.speed.abs() < 3.0
            && positive_t_busy != negative_t_busy
        {
            // Facing backwards, a left turn sweeps the nose towards negative t.
            self.turn = if positive_t_busy { 1.0 } else { -1.0 };
        } else if bearing.abs() <= REJOIN_HYSTERESIS_BEARING_RAD || self.turn == 0.0 {
            self.turn = if bearing >= 0.0 { 1.0 } else { -1.0 };
        }
        // A bearing to the left (positive) needs a left (negative) steering command.
        let mut steer = if bearing.abs() > REJOIN_HYSTERESIS_BEARING_RAD {
            -self.turn
        } else {
            clamp(-bearing / REJOIN_FULL_LOCK_BEARING_RAD, -1.0, 1.0)
        };
        self.throttle_cap = if i.rear_slip > REJOIN_TC_SLIP {
            (self.throttle_cap - REJOIN_TC_DOWN).max(REJOIN_TC_MIN)
        } else {
            (self.throttle_cap + REJOIN_TC_UP).min(REJOIN_TC_MAX)
        };
        self.last_blocked = blocked;

        // State selection on gravel; off gravel the REJOIN-1 law applies unchanged.
        let mut drive = Drive::Law;
        if gravel {
            if !self.crawling && p.speed < GRAVEL_LOW_SPEED_MPS && self.stuck(i.track, pos) {
                self.crawling = true;
                self.crawl_ticks = 0;
                self.crawl_from = pos;
                self.crawls = self.crawls.saturating_add(1);
                if self.first_crawl.is_none() {
                    self.first_crawl = Some((i.tick, i.grip));
                }
            }
            if self.crawling {
                if p.speed >= GRAVEL_LOW_SPEED_MPS {
                    // Moving again: Roll.
                    self.crawling = false;
                } else if self.crawl_ticks >= GRAVEL_CRAWL_TICKS {
                    self.crawling = false;
                    let covered = travel(i.track, self.crawl_from, pos);
                    // Section 12.4 (b): a second Crawl that covered under 10 m beaches at
                    // any `d_in`; a first one still needs the body clearly outside.
                    let beach = ((covered < GRAVEL_CRAWL_MIN_TRAVEL_M || self.crawls >= 2)
                        && d_in > GRAVEL_BEACHED_D_IN_M)
                        || (covered < GRAVEL_CRAWL_MIN_TRAVEL_M && self.crawls >= 2);
                    if beach {
                        let (first_tick, grip) = self.first_crawl.unwrap_or((i.tick, i.grip));
                        self.beached = Some(BeachedInfo {
                            tick: i.tick,
                            first_crawl_tick: first_tick,
                            grip_at_first_crawl: grip,
                        });
                        return Some(RejoinCommand::beached());
                    }
                } else {
                    self.crawl_ticks += 1;
                }
            }
            if self.crawling {
                drive = Drive::Crawl;
                steer = clamp(steer, -GRAVEL_CRAWL_STEER_MAX, GRAVEL_CRAWL_STEER_MAX);
            } else if p.speed >= GRAVEL_LOW_SPEED_MPS {
                drive = Drive::Roll;
            }
        } else {
            self.crawling = false;
        }
        // Unlike a permanent throttle increase, this only addresses an observed
        // low-slip standstill in Crawl, not a moving or spinning car. Leave all
        // normal running, track occupancy, and traffic decisions unchanged.
        let inward = -((p.t - 0.5 * (left + right)).signum()) * psi.dsin() > 0.075;
        let mut crawl_power = GRAVEL_CRAWL_THROTTLE;
        if i.track.name() == "Aoyama Ring" && drive == Drive::Crawl {
            if d_in > 0.8 && !blocked && !nearby && inward {
                if self.crawl_aid_ticks == 0 {
                    self.crawl_still_ticks = if p.speed.abs() < 0.15 && i.rear_slip.abs() < 0.24 {
                        self.crawl_still_ticks.saturating_add(1)
                    } else {
                        0
                    };
                    if self.crawl_still_ticks >= 180 {
                        self.crawl_aid_ticks = 1;
                    }
                }
                if (1..=1620).contains(&self.crawl_aid_ticks) {
                    let t = (self.crawl_aid_ticks - 1) as f64 / 60.;
                    let raise = (t * 0.0667).min(0.18);
                    let suppress = (p.speed.abs() / 2.2)
                        .max(i.rear_slip.abs() / 0.30)
                        .clamp(0., 1.);
                    crawl_power = GRAVEL_CRAWL_THROTTLE + raise * (1. - suppress);
                    self.crawl_aid_ticks += 1;
                }
            } else {
                self.crawl_still_ticks = 0;
                // Stop immediately if the space ever becomes occupied.
                if self.crawl_aid_ticks > 0 {
                    self.crawl_aid_ticks = 1621;
                }
            }
        } else {
            self.crawl_still_ticks = 0;
            if self.crawl_aid_ticks > 0 {
                self.crawl_aid_ticks = 1621;
            }
        }
        let mut throttle_cap = self.throttle_cap;
        if matches!(drive, Drive::Law | Drive::Roll) && !blocked && !overlap {
            // Limit acceleration during the turn back toward the road. Keep full
            // launch torque below 4 m/s and restore it as the car straightens.
            let speed_weight = ((p.speed - 4.0) / 2.0).clamp(0.0, 1.0);
            let bearing_weight = ((bearing.abs() - 0.35) / 0.65).clamp(0.0, 1.0);
            let yaw_weight = ((p.yaw_rate.abs() - 0.3) / 0.6).clamp(0.0, 1.0);
            let turning_cap = REJOIN_TC_MAX
                - (REJOIN_TC_MAX - 0.1) * speed_weight * bearing_weight.max(yaw_weight);
            throttle_cap = throttle_cap.min(turning_cap);
        }
        // With a blocked nose there is no forward turning radius. Default
        // recovery needs space off-track. The distinct, flagged divider case
        // below needs physical contact and an empty section before backing up.
        let side = (p.t - 0.5 * (left + right)).signum();
        let body_outside = if i.center_x == 0.0 {
            outside
        } else {
            !i.track.is_within_limits(TrackCoord::new(body_s, body_t))
        };
        let clear = room_behind && !blocked && !gravel && body_outside && !overlap;
        let f = i.track.frame_at(s);
        let (wr, wl) = (-f.width_right, f.width_left);
        let margin = (wr - body_t - ext).max(body_t - ext - wl);
        // At most one more manoeuvre, never an oscillating retry. Require a
        // standstill, a new traffic check and measurable rotation toward the
        // tangent after the preceding forward leg, with at least 8 s between starts.
        let first = self.back_out == BackOut::Ready;
        let second = self.back_out == BackOut::Done
            && self.turn_origin.is_some_and(|(yaw, age)| {
                self.age >= age + 480
                    && yaw.signum() == psi.signum()
                    && yaw.abs() - psi.abs() >= 0.25
            });
        let outside_heading = side * psi.dsin();
        let ordinary_room = d_in > 0.15 && margin > 1.0 && outside_heading > 0.8;
        // At a narrow divider the nose meets the wall while the centre
        // remains *inside* the paint. Require a near-square, settled impact;
        // a brake hold replaces pushing the nose into the wall. Only one
        // three-point turn is allowed in this incident, with no retry.
        // On a radius >= 100 m the tangent departs by < 0.25 m over 7 m.
        let supported = divider_horizon > 0.0
            && !outside
            && f.curvature.abs() <= 0.01
            && matches!(
                i.track.surface_at(TrackCoord::new(s, p.t)),
                SurfaceKind::Asphalt | SurfaceKind::Kerb
            );
        let near_edge = (body_t - 0.5 * (wl + wr)).abs() >= 0.5 * (wl - wr) - 0.6;
        let settled = short.is_some_and(|q| q.speed.abs() < 0.12 && q.yaw_rate.abs() < 0.12);
        let pinned =
            first && self.divider_contact && supported && near_edge && outside_heading > 0.95;
        let protected = supported && divider_clear && !gate_hit && !overlap;
        self.divider_ticks = if pinned && settled {
            self.divider_ticks.saturating_add(1)
        } else {
            0
        };
        if pinned {
            if self.divider_ticks >= 90 && protected {
                self.back_out = BackOut::Moving {
                    remaining: REVERSE_TICKS,
                    steer: -side,
                    space: ReverseSpace::Divider,
                };
                self.turn_origin = None;
            } else {
                drive = Drive::WaitForGap;
                steer = 0.0;
                throttle_cap = 0.0;
            }
        }
        // A long car can reach a wall before its whole body clears a narrow shoulder.
        // A retry still requires the existing measurable rotation and fresh gap.
        let shoulder = self.close_runoff_escape
            && (first || second)
            && !ordinary_room
            && shoulder_clear
            && (-0.25..=1.0).contains(&margin)
            && outside_heading > 0.50
            && i.track.surface_at(TrackCoord::new(body_s, body_t)) == SurfaceKind::Grass;
        if (first || second)
            && clear
            && (ordinary_room || shoulder)
            && self.stuck(i.track, pos)
            && short.is_some_and(|q| q.speed.abs() < 0.12 && q.yaw_rate.abs() < 0.12)
        {
            self.turn_origin = first.then_some((psi, self.age));
            let space = if shoulder {
                ReverseSpace::Shoulder
            } else {
                ReverseSpace::Runoff
            };
            self.back_out = BackOut::Moving {
                remaining: REVERSE_TICKS,
                steer: -side,
                space,
            };
        }
        if let BackOut::Moving {
            remaining,
            steer: lock,
            space,
        } = self.back_out
        {
            let v = short.map_or(0.0, |q| -q.speed);
            // Reserve body clearance, 250 ms sensing and 4 m/s² braking.
            let stopping = 0.32 + 0.25 * v.max(0.0) + 0.125 * v * v;
            let divider = space == ReverseSpace::Divider;
            let room = match space {
                ReverseSpace::Runoff => clear && margin >= stopping,
                ReverseSpace::Shoulder => shoulder_clear && clear && margin + 2.25 >= stopping,
                ReverseSpace::Divider => {
                    // Stay entirely on the original half even as the tail swings.
                    // Project the whole swept radius, not a zero-yaw footprint.
                    let radius = i.half_length.dhypot(i.half_width);
                    protected
                        && side == -lock
                        && short.is_some_and(|q| side * (q.t - 0.5 * (wl + wr)) > radius + stopping)
                }
            };
            let min_outward = if divider { 0.55 } else { 0.35 };
            if !room || remaining == 0 || outside_heading < min_outward || v > 1.6 {
                if !clear {
                    self.turn_origin = None;
                }
                self.back_out = BackOut::Arrest {
                    remaining: ARREST_TICKS,
                    divider,
                };
            } else {
                self.back_out = BackOut::Moving {
                    remaining: remaining - 1,
                    steer: lock,
                    space,
                };
                steer = lock;
                drive = Drive::BackOut;
                throttle_cap = ((1.1 - v) * 0.35).clamp(0.0, 0.30);
            }
        }
        if let BackOut::Arrest { remaining, divider } = self.back_out {
            steer = 0.0;
            drive = Drive::Arrest;
            throttle_cap = 0.0;
            // A new threat or stale observation during an exposed manoeuvre
            // keeps the car braked. Resume only after a fresh gap and standstill.
            if remaining > 1 {
                self.back_out = BackOut::Arrest {
                    remaining: remaining - 1,
                    divider,
                };
            } else if !divider || (protected && settled) {
                self.back_out = BackOut::Done;
            }
        }
        self.last_command_cap = throttle_cap;
        Some(RejoinCommand {
            drive,
            gravel,
            overlap,
            settle: false,
            steer,
            speed_cap: REJOIN_SPEED_CAP_MPS,
            throttle_cap,
            crawl_power,
            blocked,
        })
    }

    /// Travelled less than 2 m over the last 10 s (the oldest sample is 10 to 11 s old).
    fn stuck(&self, track: &Track, pos: (f64, f64)) -> bool {
        if self.age < HIST_N as u32 * TICKS_PER_S_U32 {
            return false;
        }
        // `age` was advanced after the latest sample, so the latest has index (age-1)/60.
        let latest = ((self.age - 1) / TICKS_PER_S_U32) as usize;
        let oldest = self.hist[(latest + 1) % HIST_N];
        travel(track, oldest, pos) < GRAVEL_STUCK_TRAVEL_M
    }

    /// Ends the episode; the counters and the Beached latch stay.
    pub(crate) fn end_episode(&mut self) {
        self.active = false;
        self.attitude_cycle = AttitudeCycle::default();
        self.clear_ticks = 0;
        self.crawling = false;
    }

    /// The Beached record (read-only telemetry; the 6B DNF input).
    pub fn beached(&self) -> Option<BeachedInfo> {
        self.beached
    }
}

/// Roll throttle (docs/rejoin-fix.md 12.4 a): 0.5 below 10 m/s, limited by the traction ceiling
/// (wheelspin takes the lateral grip); none at or above 10 m/s.
pub(crate) fn roll_throttle(speed: f64, throttle_cap: f64) -> f64 {
    if speed < GRAVEL_ROLL_THROTTLE_BELOW_MPS {
        GRAVEL_ROLL_THROTTLE.min(throttle_cap)
    } else {
        0.0
    }
}

/// Planar distance between two track positions `(s, t)` [m].
fn travel(track: &Track, a: (f64, f64), b: (f64, f64)) -> f64 {
    track.signed_delta_s(a.0, b.0).dhypot(b.1 - a.1)
}

impl RejoinCommand {
    /// The latched end state: throttle 0, brake 1, steer 0, gear 1.
    fn beached() -> Self {
        Self {
            drive: Drive::Beached,
            gravel: true,
            overlap: false,
            settle: false,
            steer: 0.0,
            speed_cap: REJOIN_SPEED_CAP_MPS,
            throttle_cap: 0.0,
            crawl_power: GRAVEL_CRAWL_THROTTLE,
            blocked: false,
        }
    }
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::*;
    use sim_track::load_track;
    use sim_vehicle::VehicleParams;

    struct Fx {
        track: Track,
        corridor: Corridor,
        trajectory: Trajectory,
    }

    fn fx() -> Fx {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let track = load_track(path).expect("bundled circuit loads");
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("gt_proto_a loads");
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        Fx {
            track,
            corridor,
            trajectory,
        }
    }

    #[test]
    fn requiring_a_settled_roof_then_stationary_brake_hold() {
        let idle = OverturnSample {
            up_dot_ground: -0.97,
            angular_speed_sq: 0.01,
            speed_sq: 0.01,
            vertical_speed: 0.02,
        };
        let mut watch = OverturnWatch::default();
        assert!(!watch.observe(Some(idle)), "disabled");
        watch.enabled = true;
        for _ in 0..90 {
            let tumbling = OverturnSample {
                angular_speed_sq: 1.3,
                ..idle
            };
            let airborne = OverturnSample {
                vertical_speed: 0.6,
                ..idle
            };
            assert!(!watch.observe(Some(tumbling)));
            assert!(!watch.observe(Some(airborne)));
        }
        for _ in 0..55 {
            assert!(!watch.observe(Some(idle)));
        }
        assert!(
            !watch.observe(None),
            "lost footprint clearance resets the witness"
        );
        let sliding = OverturnSample {
            speed_sq: 5.0,
            ..idle
        };
        for i in 0..70 {
            assert_eq!(watch.observe(Some(sliding)), i >= 59);
            assert!(!watch.retire, "braking in a slide is not retirement");
        }
        for i in 0..30 {
            assert!(watch.observe(Some(idle)));
            assert_eq!(watch.retire, i == 29);
        }
    }

    #[test]
    fn repeated_wrong_direction_is_not_a_transient_recovery() {
        let mut c = AttitudeCycle::default();
        for k in 0..230 {
            assert!(!c.observe(k, -0.2, Some(0.24)));
        }
        assert!(!c.observe(230, 0.2, None));
        for (j, sign) in [1., -1., 1., -1.].into_iter().enumerate() {
            for n in 0..7 {
                let got = c.observe((300 + j * 60 + n) as u32, -0.2 * sign, Some(0.24 * sign));
                assert_eq!(got, j == 3 && n == 6);
            }
        }
        assert!(c.observe(490, 0.05, Some(0.04)));
        assert!(!c.observe(491, 0.05, None));
        assert!(!c.observe(492, -0.2, Some(0.24)));
    }

    #[test]
    fn short_attitude_changes_only_steering_with_road_and_traffic_room() {
        let f = fx();
        let station = 320.;
        let delayed = self_at(
            &f,
            station,
            0.,
            9.6,
            0.25 - f.trajectory.heading_offset_at(station),
        );
        let short = self_at(
            &f,
            station + 2.,
            0.,
            9.6,
            -0.20 - f.trajectory.heading_offset_at(station + 2.),
        );
        let i = RejoinInput {
            tick: 0,
            grip: None,
            perceived: &delayed,
            track: &f.track,
            corridor: &f.corridor,
            trajectory: &f.trajectory,
            half_length: 2.4,
            half_width: 0.95,
            center_x: 0.0,
            rear_slip: 0.0,
        };
        let run = |short: Option<&PerceivedSelf>, cars: Vec<PerceivedCar>| {
            let mut r = Rejoin {
                active: true,
                age: 200,
                attitude_cycle: AttitudeCycle {
                    proven: true,
                    ..Default::default()
                },
                ..Rejoin::default()
            };
            let cmd = r
                .update_attitude(&i, cars.into_iter(), short)
                .expect("owned recovery");
            (cmd, r.clear_ticks)
        };
        let (baseline, clear) = run(None, vec![]);
        let (fixed, clear_short) = run(Some(&short), vec![]);
        assert!(baseline.steer > 0. && fixed.steer < 0.);
        assert_eq!(fixed.throttle_cap, baseline.throttle_cap);
        assert_eq!(fixed.speed_cap, baseline.speed_cap);
        assert_eq!(fixed.drive, baseline.drive);
        assert_eq!(clear_short, clear);
        let approaching = PerceivedCar {
            id: 1,
            ds: -34.,
            t: 0.1,
            s_dot: 42.,
            t_dot: 0.,
            yaw_rel: 0.,
            half_length: 2.4,
            half_width: 1.0,
        };
        assert_eq!(run(Some(&short), vec![approaching]).0.steer, baseline.steer);
        let edge = PerceivedSelf { t: 8.0, ..short };
        assert_eq!(run(Some(&edge), vec![]).0.steer, baseline.steer);
        let slip = PerceivedSelf {
            sideslip: 0.30,
            ..short
        };
        assert_eq!(run(Some(&slip), vec![]).0.steer, baseline.steer);
        assert!(Rejoin::default()
            .update_attitude(&i, std::iter::empty(), Some(&short))
            .is_none());
    }

    /// Amendment 6: the world bearing points at the aim. On a near-straight station close to
    /// the track it equals the flat-frame bearing; far outside the tightest corner a 1 m step
    /// along it closes 1 m on the aim, where the flat-frame bearing does not.
    #[test]
    fn the_far_bearing_points_at_the_aim_in_the_world() {
        let fx = fx();
        let tr = &fx.track;
        let len = tr.length();
        let stations: Vec<f64> = (0..(len as usize)).map(|k| k as f64).collect();
        let k_of = |s: f64| tr.frame_at(s).curvature;
        let straight = *stations
            .iter()
            .min_by(|a, b| k_of(**a).abs().total_cmp(&k_of(**b).abs()))
            .unwrap();
        let tight = *stations
            .iter()
            .max_by(|a, b| k_of(**a).abs().total_cmp(&k_of(**b).abs()))
            .unwrap();
        // Near and straight: the flat bearing.
        for psi in [-0.6, 0.0, 0.4] {
            let (t, s_aim, t_aim) = (-6.0, tr.wrap_s(straight + 20.0), -2.0);
            let flat = wrap_angle((t_aim - t).datan2(20.0) - psi);
            let w = world_bearing(tr, straight, t, psi, s_aim, t_aim);
            assert!((w - flat).abs() < 0.02, "psi {psi}: world {w} flat {flat}");
        }
        // Far outside the tightest corner (kappa t = -4).
        let kappa = k_of(tight);
        let t = -4.0 / kappa;
        let (s_aim, t_aim) = (tr.wrap_s(tight + 60.0), 0.0);
        let p = tr.track_to_world(TrackCoord::new(tight, t));
        let a = tr.track_to_world(TrackCoord::new(s_aim, t_aim));
        let f = tr.frame_at(tight);
        let step_along = |psi: f64, b: f64| {
            let h = psi + b;
            p + (f.tangent * h.dcos() + f.lateral * h.dsin()) * 1.0
        };
        for psi in [-2.5, -1.0, 0.0, 1.0, 3.0] {
            let b = world_bearing(tr, tight, t, psi, s_aim, t_aim);
            let closed = (a - p).length() - (a - step_along(psi, b)).length();
            assert!(closed > 0.999, "psi {psi}: closes {closed} m");
            let flat = wrap_angle((t_aim - t).datan2(60.0) - psi);
            let closed_flat = (a - p).length() - (a - step_along(psi, flat)).length();
            assert!(
                closed_flat < 0.99,
                "the flat bearing misses here: {closed_flat}"
            );
        }
    }

    fn self_at(fx: &Fx, s: f64, t: f64, speed: f64, heading_error: f64) -> PerceivedSelf {
        PerceivedSelf {
            s,
            t,
            speed,
            heading_error,
            within_limits: fx.track.is_within_limits(sim_track::TrackCoord::new(s, t)),
            ..PerceivedSelf::zeroed()
        }
    }

    fn step(
        fx: &Fx,
        r: &mut Rejoin,
        p: &PerceivedSelf,
        cars: &[PerceivedCar],
    ) -> Option<RejoinCommand> {
        r.update(
            &RejoinInput {
                tick: 0,
                grip: None,
                perceived: p,
                track: &fx.track,
                corridor: &fx.corridor,
                trajectory: &fx.trajectory,
                half_length: 2.4,
                half_width: 0.95,
                center_x: 0.0,
                rear_slip: 0.0,
            },
            cars.iter().copied(),
        )
    }

    #[test]
    fn divider_recovery_needs_sustained_contact_and_space_on_both_sides() {
        let f = fx();
        let s = 165.58;
        let p = self_at(&f, s, 6.94, 0.0, 1.646 - f.trajectory.heading_offset_at(s));
        let i = RejoinInput {
            tick: 0,
            grip: None,
            perceived: &p,
            track: &f.track,
            corridor: &f.corridor,
            trajectory: &f.trajectory,
            half_length: 2.245,
            half_width: 1.022,
            center_x: 0.0,
            rear_slip: 0.0,
        };
        let mut r = Rejoin::default();
        let clear = |r: &mut Rejoin| r.update_attitude(&i, std::iter::empty(), Some(&p)).unwrap();
        for _ in 0..150 {
            assert_eq!(clear(&mut r).drive, Drive::Law, "not touching a divider");
        }
        r.divider_flagged = true;
        r.divider_contact = true;
        for _ in 0..89 {
            assert_eq!(clear(&mut r).drive, Drive::WaitForGap, "still settling");
        }
        let almost = r;
        r.divider_contact = false;
        assert_eq!(clear(&mut r).drive, Drive::Law, "contact lost");
        r.divider_contact = true;
        assert_eq!(clear(&mut r).drive, Drive::WaitForGap, "must qualify again");
        let peer = PerceivedCar {
            id: 7,
            ds: -240.0,
            t: -5.0,
            s_dot: 60.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 1.0,
        };
        r = almost;
        for traffic in [
            peer,
            PerceivedCar {
                ds: 4.0,
                s_dot: 0.0,
                ..peer
            },
            PerceivedCar {
                ds: 125.0,
                s_dot: -12.0,
                ..peer
            },
        ] {
            let held = r
                .update_attitude(&i, [traffic].into_iter(), Some(&p))
                .unwrap();
            assert_eq!(held.drive, Drive::WaitForGap);
            assert_eq!(held.throttle_cap, 0.0);
        }
        // Racecraft v2: a car that stands behind, clear of the turn, is not one that comes (two cars
        // that spun together waited for each other for good); one that rolls up still is.
        let stood = |v2: bool, ds: f64, s_dot: f64| {
            let mut r = almost;
            r.standing_does_not_come = v2;
            let c = PerceivedCar { ds, s_dot, ..peer };
            r.update_attitude(&i, [c].into_iter(), Some(&p))
                .unwrap()
                .drive
        };
        assert_eq!(stood(true, -12.3, 0.0), Drive::BackOut);
        assert_eq!(stood(false, -12.3, 0.0), Drive::WaitForGap);
        assert_eq!(stood(true, -12.3, 2.0), Drive::WaitForGap);
        assert_eq!(stood(true, -7.0, 0.0), Drive::WaitForGap);
        let mut stale = almost;
        assert_eq!(
            stale
                .update_attitude(&i, std::iter::empty(), None)
                .unwrap()
                .drive,
            Drive::WaitForGap,
            "missing fresh view"
        );
        let reversing = clear(&mut r);
        assert_eq!(reversing.drive, Drive::BackOut);
        assert!(reversing.steer < 0.0 && reversing.throttle_cap > 0.0);
        let mut obstructed = r;
        for _ in 0..45 {
            assert_eq!(
                obstructed
                    .update_attitude(&i, [peer].into_iter(), Some(&p))
                    .unwrap()
                    .drive,
                Drive::Arrest
            );
        }
        assert_eq!(clear(&mut obstructed).drive, Drive::Arrest);
        assert_eq!(clear(&mut obstructed).drive, Drive::Law);
        let mut unflagged = r;
        unflagged.divider_flagged = false;
        assert_eq!(clear(&mut unflagged).drive, Drive::Arrest);
        let mut fast = r;
        let overspeed = PerceivedSelf { speed: -1.65, ..p };
        assert_eq!(
            fast.update_attitude(&i, std::iter::empty(), Some(&overspeed))
                .unwrap()
                .drive,
            Drive::Arrest
        );
        let mut edge = r;
        let close = PerceivedSelf {
            t: 3.0,
            speed: -1.0,
            ..p
        };
        assert_eq!(
            edge.update_attitude(&i, std::iter::empty(), Some(&close))
                .unwrap()
                .drive,
            Drive::Arrest
        );
        assert_eq!(
            r.update_attitude(&i, std::iter::empty(), None)
                .unwrap()
                .drive,
            Drive::Arrest
        );
        for _ in 0..660 {
            assert_ne!(clear(&mut r).drive, Drive::BackOut, "only one attempt");
        }
    }

    #[test]
    fn shoulder_reverse_requires_a_protected_gap_for_the_entire_manoeuvre() {
        let f = fx();
        let s = 3296.63;
        let p = self_at(&f, s, 9.928, 0.0, 2.255 - f.trajectory.heading_offset_at(s));
        let i = RejoinInput {
            tick: 0,
            grip: None,
            perceived: &p,
            track: &f.track,
            corridor: &f.corridor,
            trajectory: &f.trajectory,
            half_length: 2.70,
            half_width: 0.95,
            center_x: 0.0,
            rear_slip: 0.0,
        };
        let approaching = PerceivedCar {
            id: 2,
            ds: -300.0,
            t: 0.0,
            s_dot: 60.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.5,
            half_width: 1.0,
        };
        let mut r = Rejoin {
            close_runoff_escape: true,
            ..Rejoin::default()
        };
        for _ in 0..900 {
            assert_ne!(
                r.update_attitude(&i, [approaching].into_iter(), Some(&p))
                    .unwrap()
                    .drive,
                Drive::BackOut
            );
        }
        assert_eq!(
            r.update_attitude(&i, std::iter::empty(), Some(&p))
                .unwrap()
                .drive,
            Drive::BackOut
        );
        assert_eq!(
            r.update_attitude(&i, [approaching].into_iter(), Some(&p))
                .unwrap()
                .drive,
            Drive::Arrest
        );
    }

    #[test]
    fn back_out_requires_immobility_fresh_rear_space_and_road_clearance() {
        let f = fx();
        let s = 3362.0;
        let facing = |t, yaw| self_at(&f, s, t, 0.0, yaw - f.trajectory.heading_offset_at(s));
        let stalled = facing(10.14, 1.67);
        let run = |r: &mut Rejoin, p: &PerceivedSelf, fresh: bool, traffic: &[PerceivedCar]| {
            let i = RejoinInput {
                tick: 0,
                grip: None,
                perceived: p,
                track: &f.track,
                corridor: &f.corridor,
                trajectory: &f.trajectory,
                half_length: 2.5,
                half_width: 1.0,
                center_x: 0.0,
                rear_slip: 0.0,
            };
            r.update_attitude(&i, traffic.iter().copied(), fresh.then_some(p))
                .unwrap()
                .drive
        };
        let closing = PerceivedCar {
            id: 14,
            ds: -105.0,
            t: 0.0,
            s_dot: 60.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.5,
            half_width: 1.0,
        };
        for p in [facing(0.0, 1.67), facing(8.0, 1.67), facing(10.14, -1.67)] {
            let mut r = Rejoin::default();
            for _ in 0..900 {
                assert_ne!(run(&mut r, &p, true, &[]), Drive::BackOut);
            }
        }
        let mut r = Rejoin::default();
        for _ in 0..659 {
            assert_ne!(run(&mut r, &stalled, true, &[]), Drive::BackOut);
        }
        assert_ne!(run(&mut r, &stalled, false, &[]), Drive::BackOut);
        let mut clear = r;
        assert_ne!(run(&mut r, &stalled, true, &[closing]), Drive::BackOut);
        assert_eq!(run(&mut clear, &stalled, true, &[]), Drive::BackOut);
        let mut stale = clear;
        assert_eq!(run(&mut stale, &stalled, false, &[]), Drive::Arrest);
        let mut edge = clear;
        assert_eq!(run(&mut edge, &facing(8.7, 1.55), true, &[]), Drive::Arrest);
        let mut occupied = clear;
        let near = PerceivedCar {
            ds: 10.0,
            s_dot: 0.0,
            ..closing
        };
        assert_eq!(run(&mut occupied, &stalled, true, &[near]), Drive::Arrest);
        for _ in 0..1200 {
            assert_ne!(run(&mut occupied, &stalled, true, &[]), Drive::BackOut);
        }
        // A jammed gearbox must not cause an infinite reverse or repeated rocking.
        let mut reverse_ticks = 1;
        for _ in 0..1800 {
            reverse_ticks += u32::from(run(&mut clear, &stalled, true, &[]) == Drive::BackOut);
        }
        assert_eq!(reverse_ticks, 240);
    }

    /// The room behind a stopped car is judged from its body, not from the centre of gravity:
    /// nose to the wall, the reverse starts at the same body position whatever the box offset;
    /// tail to the wall, the way out is forwards.
    #[test]
    fn the_reverse_is_judged_from_the_body_for_every_box_offset() {
        let f = fx();
        let s = 3362.0;
        let starts = |body_t: f64, yaw: f64, center_x: f64| {
            // The perceived position is the centre of gravity of the same standing body.
            let p = self_at(
                &f,
                s - center_x * yaw.dcos(),
                body_t - center_x * yaw.dsin(),
                0.0,
                yaw - f.trajectory.heading_offset_at(s),
            );
            let i = RejoinInput {
                tick: 0,
                grip: None,
                perceived: &p,
                track: &f.track,
                corridor: &f.corridor,
                trajectory: &f.trajectory,
                half_length: 2.5,
                half_width: 1.0,
                center_x,
                rear_slip: 0.0,
            };
            let mut r = Rejoin::default();
            (0..700).any(|_| {
                r.update_attitude(&i, std::iter::empty(), Some(&p))
                    .is_some_and(|c| c.drive == Drive::BackOut)
            })
        };
        let edge = (0..300)
            .map(|k| 8.0 + 0.01 * f64::from(k))
            .find(|&t| starts(t, 1.67, 0.0))
            .expect("a centred body starts to reverse somewhere");
        // Formula, GT3 (nose and tail heavy) and road cars.
        for center_x in [0.366, 0.36, 0.195, -0.109, 0.432, -0.363] {
            assert!(starts(edge + 0.03, 1.67, center_x), "nose in, {center_x}");
            assert!(!starts(edge - 0.03, 1.67, center_x), "no room, {center_x}");
            assert!(!starts(edge + 1.0, -1.67, center_x), "tail in, {center_x}");
        }
    }

    #[test]
    fn on_the_racing_line_nothing_starts() {
        let fx = fx();
        let mut r = Rejoin::default();
        for k in 0..200 {
            let s = k as f64 * 20.0;
            let p = self_at(&fx, s, fx.trajectory.t_at(s), 50.0, 0.0);
            assert_eq!(step(&fx, &mut r, &p, &[]), None, "s {s}");
        }
        assert_eq!(r, Rejoin::default(), "no state change on track");
        // A large heading error at speed is not the low-speed spin condition.
        let p = self_at(&fx, 100.0, fx.trajectory.t_at(100.0), 30.0, 1.2);
        assert_eq!(step(&fx, &mut r, &p, &[]), None);
    }

    #[test]
    fn outside_the_limits_it_steers_back_and_caps_the_speed() {
        let fx = fx();
        let s = 360.0;
        let (right, _) = fx.corridor.limit_bounds(s);
        let mut r = Rejoin::default();
        // 10 m outside on the right, aligned: the aim is to the left, a left (negative) steer.
        let p = self_at(&fx, s, right - 10.0, 0.0, 0.0);
        let c = step(&fx, &mut r, &p, &[]).expect("starts");
        assert!(
            c.steer < 0.0 && c.speed_cap == REJOIN_SPEED_CAP_MPS && !c.blocked,
            "{c:?}"
        );
        assert_eq!(r.episodes, 1);
    }

    #[test]
    fn behind_the_aim_the_turn_direction_is_held() {
        let fx = fx();
        let s = 360.0;
        let (right, _) = fx.corridor.limit_bounds(s);
        let mut r = Rejoin::default();
        // Facing backwards (the aim almost dead astern): one direction, kept as the bearing
        // crosses +-180 deg, so the lock does not alternate.
        let traj = fx.trajectory.heading_offset_at(s);
        let mut first = None;
        for k in 0..20 {
            let psi = std::f64::consts::PI - 0.1 + 0.01 * k as f64;
            let p = self_at(&fx, s, right - 10.0, 0.0, wrap_angle(psi - traj));
            let c = step(&fx, &mut r, &p, &[]).unwrap();
            let sign = c.steer.signum();
            assert_eq!(c.steer.abs(), 1.0);
            assert_eq!(*first.get_or_insert(sign), sign, "k {k}");
        }
    }

    #[test]
    fn reversed_crawl_turns_away_from_one_sided_traffic() {
        let fx = fx();
        let s = 198.5;
        let yaw = wrap_angle(3.10 - fx.trajectory.heading_offset_at(s));
        let p = self_at(&fx, s, 0.0, 1.0, yaw);
        let left = PerceivedCar {
            id: 16,
            ds: -6.0,
            t: 2.2,
            s_dot: 1.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.95,
        };
        let right = PerceivedCar {
            id: 17,
            t: -2.2,
            ..left
        };
        let mut r = Rejoin::default();
        assert_eq!(step(&fx, &mut r, &p, &[]).unwrap().steer, 1.0);
        assert_eq!(step(&fx, &mut r, &p, &[left]).unwrap().steer, -1.0);
        assert_eq!(step(&fx, &mut r, &p, &[left, right]).unwrap().steer, -1.0);
        assert_eq!(step(&fx, &mut r, &p, &[]).unwrap().steer, -1.0);
        let fast = self_at(&fx, s, 0.0, 3.0, yaw);
        assert_eq!(step(&fx, &mut r, &fast, &[right]).unwrap().steer, -1.0);
        assert_eq!(step(&fx, &mut r, &p, &[right]).unwrap().steer, 1.0);
        let adjacent = PerceivedCar { ds: 0.1, ..left };
        assert_eq!(step(&fx, &mut r, &p, &[adjacent]).unwrap().steer, -1.0);
        let adjacent = PerceivedCar { ds: 0.1, ..right };
        assert_eq!(step(&fx, &mut r, &p, &[adjacent]).unwrap().steer, 1.0);
    }

    /// A car aligned with the track tangent (body yaw 0) on the right, whose outermost
    /// corner is `beyond` metres past the right limit at `s`.
    fn right_corner_beyond(fx: &Fx, s: f64, beyond: f64, speed: f64) -> PerceivedSelf {
        let (right, _) = fx.corridor.limit_bounds(s);
        let t = right + 0.95 - beyond;
        self_at(fx, s, t, speed, -fx.trajectory.heading_offset_at(s))
    }

    #[test]
    fn u1_a_corner_beyond_the_limit_with_a_wheel_inside_does_not_start() {
        let fx = fx();
        let s = 360.0;
        for beyond in [0.06, 0.9, 1.5] {
            let mut r = Rejoin::default();
            let p = right_corner_beyond(&fx, s, beyond, 28.0);
            assert_eq!(step(&fx, &mut r, &p, &[]), None, "beyond {beyond}");
            assert_eq!(r, Rejoin::default(), "no state change at {beyond}");
        }
        // The whole body (innermost point) beyond the limit starts it.
        let mut r = Rejoin::default();
        let p = right_corner_beyond(&fx, s, 2.5, 28.0);
        assert!(step(&fx, &mut r, &p, &[]).is_some());
        assert_eq!(r.episodes, 1);
        // Just inside the whole-body boundary (innermost point 0.05 m inside): no start.
        let mut r = Rejoin::default();
        let p = right_corner_beyond(&fx, s, 1.85, 28.0);
        assert_eq!(step(&fx, &mut r, &p, &[]), None);
    }

    #[test]
    fn u2_settle_above_15_mps_has_no_steer_then_return_steers() {
        let fx = fx();
        let s = 360.0;
        let mut r = Rejoin::default();
        let p = right_corner_beyond(&fx, s, 3.0, 28.0);
        let c = step(&fx, &mut r, &p, &[]).expect("starts");
        assert!(c.settle && c.throttle_cap == 0.0, "{c:?}");
        // Still settling one tick later.
        assert!(step(&fx, &mut r, &p, &[]).unwrap().settle);
        // Slower than 15 m/s: the bearing law steers back (left, negative) and caps the speed.
        let p = right_corner_beyond(&fx, s, 3.0, 14.0);
        let c = step(&fx, &mut r, &p, &[]).unwrap();
        assert!(
            !c.settle && c.steer < 0.0 && c.speed_cap == REJOIN_SPEED_CAP_MPS,
            "{c:?}"
        );
    }

    #[test]
    fn u2_a_wheel_back_inside_while_settling_ends_the_episode() {
        let fx = fx();
        let s = 360.0;
        let mut r = Rejoin::default();
        let p = right_corner_beyond(&fx, s, 3.0, 28.0);
        assert!(step(&fx, &mut r, &p, &[]).is_some());
        let p = right_corner_beyond(&fx, s, 1.5, 28.0);
        assert_eq!(step(&fx, &mut r, &p, &[]), None);
        assert!(!r.active());
        assert_eq!(r.episodes, 1);
    }

    #[test]
    fn u3_gate_distance_is_a_time_gap_with_a_bound() {
        // v 10 m/s: s_dot 50 / 20 at tau 0 and 25 s; the commit window has only the floor.
        let h0 = gate_gap_s(0.0);
        let h25 = gate_gap_s(25.0);
        assert_eq!((h0, h25), (3.0, 1.0));
        assert_eq!(gate_distance_m(h0, 50.0, 10.0), 145.0);
        assert_eq!(gate_distance_m(h0, 20.0, 10.0), 55.0);
        assert_eq!(gate_distance_m(h25, 50.0, 10.0), 65.0);
        assert_eq!(gate_distance_m(h25, 20.0, 10.0), 35.0);
        assert_eq!(gate_distance_m(0.0, 50.0, 10.0), 25.0);
        // The bound: a very fast car never asks for more than 150 m.
        assert_eq!(gate_distance_m(h0, 90.0, 0.0), 150.0);
        // The ramp is linear between 5 s and 25 s and flat outside.
        assert_eq!(gate_gap_s(5.0), 3.0);
        assert!((gate_gap_s(15.0) - 2.0).abs() < 1e-12);
        assert_eq!(gate_gap_s(100.0), 1.0);
    }

    #[test]
    fn u3_blocking_is_bounded_in_time_and_the_commit_window_holds_the_floor() {
        let fx = fx();
        let s = 360.0;
        let (right, _) = fx.corridor.limit_bounds(s);
        let mut r = Rejoin::default();
        let p = self_at(&fx, s, right - 10.0, 10.0, 0.0);
        let car = |ds: f64| PerceivedCar {
            id: 1,
            ds,
            t: 0.0,
            s_dot: 50.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.95,
        };
        // A car 100 m behind at 50 m/s blocks until h(tau) < 1.875, i.e. tau 16.25 s.
        let mut n = 0u32;
        while step(&fx, &mut r, &p, &[car(-100.0)]).unwrap().blocked {
            n += 1;
            assert!(n < 3000, "never opens");
        }
        assert!((974..=977).contains(&n), "opened after {n} ticks");
        // Commit: 3 s in which a car 30 m behind (above the 25 m floor) does not block ...
        for k in 0..REJOIN_GATE_COMMIT_TICKS {
            assert!(
                !step(&fx, &mut r, &p, &[car(-30.0)]).unwrap().blocked,
                "k {k}"
            );
        }
        // ... and afterwards the time gap applies again (h about 1.9 s: about 100 m).
        assert!(step(&fx, &mut r, &p, &[car(-30.0)]).unwrap().blocked);
        // The floor always blocks, also inside the commit window.
        let mut r = Rejoin::default();
        assert!(step(&fx, &mut r, &p, &[car(-20.0)]).unwrap().blocked);
    }

    #[test]
    fn a_car_behind_keeps_the_ego_outside() {
        let fx = fx();
        let s = 360.0;
        let (right, _) = fx.corridor.limit_bounds(s);
        let mut r = Rejoin::default();
        let p = self_at(&fx, s, right - 10.0, 0.0, 0.0);
        let behind = PerceivedCar {
            id: 1,
            ds: -100.0,
            t: 0.0,
            s_dot: 50.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.95,
        };
        assert!(step(&fx, &mut r, &p, &[behind]).unwrap().blocked);
        // 160 m back is beyond the gate.
        let far = PerceivedCar {
            ds: -160.0,
            ..behind
        };
        assert!(!step(&fx, &mut r, &p, &[far]).unwrap().blocked);
    }

    // ---- Gravel law (section 10): state selection, Crawl timing, Beached latch -----------

    const GRAVEL_S: f64 = 2392.0;

    /// Centre 6 m beyond the right limit on the gravel run-off, aligned with the track.
    fn on_gravel(fx: &Fx, speed: f64) -> PerceivedSelf {
        let (right, _) = fx.corridor.limit_bounds(GRAVEL_S);
        let p = self_at(
            fx,
            GRAVEL_S,
            right - 6.0,
            speed,
            -fx.trajectory.heading_offset_at(GRAVEL_S),
        );
        assert_eq!(
            fx.track.surface_at(sim_track::TrackCoord::new(p.s, p.t)),
            SurfaceKind::Gravel
        );
        p
    }

    fn step_at(fx: &Fx, r: &mut Rejoin, p: &PerceivedSelf, tick: u64) -> Option<RejoinCommand> {
        r.update(
            &RejoinInput {
                tick,
                grip: Some(0.8),
                perceived: p,
                track: &fx.track,
                corridor: &fx.corridor,
                trajectory: &fx.trajectory,
                half_length: 2.4,
                half_width: 0.95,
                center_x: 0.0,
                rear_slip: 0.0,
            },
            std::iter::empty(),
        )
    }

    /// Steps a stationary car on gravel until the first Crawl command; returns the tick.
    fn until_crawl(fx: &Fx, r: &mut Rejoin, p: &PerceivedSelf) -> u64 {
        for k in 0..2000u64 {
            let c = step_at(fx, r, p, k).unwrap();
            if c.drive == Drive::Crawl {
                return k;
            }
        }
        panic!("no Crawl");
    }

    #[test]
    fn gravel_state_follows_surface_and_speed() {
        let fx = fx();
        // Gravel: Settle above 15, Roll for 3..=15, Low (REJOIN-1 law) below 3.
        for (v, settle, drive) in [
            (20.0, true, Drive::Law),
            (12.0, false, Drive::Roll),
            (3.0, false, Drive::Roll),
            (2.9, false, Drive::Law),
            (0.0, false, Drive::Law),
        ] {
            let mut r = Rejoin::default();
            let c = step_at(&fx, &mut r, &on_gravel(&fx, v), 0).unwrap();
            assert!(
                c.gravel && c.settle == settle && c.drive == drive,
                "v {v}: {c:?}"
            );
        }
        // Off gravel (grass at s 2340): none of it fires, the REJOIN-1 law applies at any speed.
        let (right, _) = fx.corridor.limit_bounds(2340.0);
        for v in [12.0, 3.0, 0.0] {
            let mut r = Rejoin::default();
            let p = self_at(&fx, 2340.0, right - 8.0, v, 0.0);
            assert_ne!(
                fx.track.surface_at(sim_track::TrackCoord::new(p.s, p.t)),
                SurfaceKind::Gravel
            );
            let c = step_at(&fx, &mut r, &p, 0).unwrap();
            assert!(!c.gravel && c.drive == Drive::Law, "v {v}: {c:?}");
        }
        // A long stationary spell off gravel never Crawls and never beaches.
        let mut r = Rejoin::default();
        let p = self_at(&fx, 2340.0, right - 8.0, 0.0, 0.0);
        for k in 0..4000u64 {
            let c = step_at(&fx, &mut r, &p, k).unwrap();
            assert_eq!(c.drive, Drive::Law);
        }
        assert_eq!((r.crawls, r.beached()), (0, None));
    }

    #[test]
    fn crawl_starts_after_ten_stuck_seconds_and_a_stuck_crawl_beaches() {
        let fx = fx();
        let p = on_gravel(&fx, 0.02);
        let mut r = Rejoin::default();
        let k0 = until_crawl(&fx, &mut r, &p);
        // Not before 10 s of data (660 ticks of samples), not much later either.
        assert!((600..=700).contains(&k0), "Crawl began at tick {k0}");
        assert_eq!(r.crawls, 1);
        let c = step_at(&fx, &mut r, &p, k0 + 1).unwrap();
        assert!(
            c.drive == Drive::Crawl && c.steer.abs() <= GRAVEL_CRAWL_STEER_MAX,
            "{c:?}"
        );
        // 30 s later with nothing covered (under 10 m) and the body fully outside: Beached.
        let mut last = None;
        for k in k0 + 2..k0 + 2 + u64::from(GRAVEL_CRAWL_TICKS) + 5 {
            let c = step_at(&fx, &mut r, &p, k).unwrap();
            if c.drive == Drive::Beached {
                last = Some(k);
                break;
            }
            assert_eq!(c.drive, Drive::Crawl, "tick {k}");
        }
        let kb = last.expect("beached");
        assert!(
            (k0 + u64::from(GRAVEL_CRAWL_TICKS)..=k0 + u64::from(GRAVEL_CRAWL_TICKS) + 4)
                .contains(&kb)
        );
        let b = r.beached().unwrap();
        assert_eq!(
            (b.first_crawl_tick, b.tick, b.grip_at_first_crawl),
            (k0, kb, Some(0.8))
        );
        // Latched: controls stay Beached whatever the car then reports, also at speed and
        // inside the limits; `active` stays true and no new episode starts.
        let (right, _) = fx.corridor.limit_bounds(360.0);
        let inside = self_at(&fx, 360.0, right + 3.0, 30.0, 0.0);
        for k in 0..300 {
            let c = step_at(&fx, &mut r, &inside, kb + 1 + k).unwrap();
            assert!(
                c.drive == Drive::Beached && c.steer == 0.0 && c.throttle_cap == 0.0,
                "{c:?}"
            );
        }
        assert!(r.active() && r.episodes == 1 && r.beached().unwrap().tick == kb);
    }

    /// The bundled circuit under another name: nothing else differs.
    fn fx_named(name: &str) -> Fx {
        let mut def = sim_track::track_from_json_str(include_str!(
            "../../../assets/tracks/aoyama_ring.track.json"
        ))
        .expect("bundled circuit loads");
        def.name = name.into();
        Fx {
            track: Track::build(&def).expect("builds"),
            ..fx()
        }
    }

    const NAMES: [&str; 2] = ["Aoyama Ring", "Other Ring"];

    /// A car standing on the gravel, nose towards the road, in its first Crawl tick.
    fn standing_crawl(fx: &Fx) -> (Rejoin, PerceivedSelf) {
        let mut p = on_gravel(fx, 0.02);
        p.heading_error += 0.3;
        let mut r = Rejoin::default();
        until_crawl(fx, &mut r, &p);
        (r, p)
    }

    fn crawl_step(
        fx: &Fx,
        r: &mut Rejoin,
        p: &PerceivedSelf,
        rear_slip: f64,
        cars: &[PerceivedCar],
    ) -> RejoinCommand {
        let c = r
            .update(
                &RejoinInput {
                    tick: 1000,
                    grip: Some(0.8),
                    perceived: p,
                    track: &fx.track,
                    corridor: &fx.corridor,
                    trajectory: &fx.trajectory,
                    half_length: 2.4,
                    half_width: 0.95,
                    center_x: 0.0,
                    rear_slip,
                },
                cars.iter().copied(),
            )
            .unwrap();
        assert_eq!(c.drive, Drive::Crawl);
        c
    }

    /// Steps the standing Crawl until the aid runs.
    fn until_aid(fx: &Fx, r: &mut Rejoin, p: &PerceivedSelf) {
        for _ in 0..400 {
            if crawl_step(fx, r, p, 0.0, &[]).crawl_power > GRAVEL_CRAWL_THROTTLE {
                return;
            }
        }
        panic!("no crawl aid on {:?}", fx.track.name());
    }

    #[test]
    fn crawl_aid_starts_after_three_still_seconds_on_any_course() {
        for name in NAMES {
            let fx = fx_named(name);
            let (mut r, p) = standing_crawl(&fx);
            // `standing_crawl` has run the first of the 180 ticks; the raise is zero on the 180th.
            for k in 2..=180 {
                let c = crawl_step(&fx, &mut r, &p, 0.0, &[]);
                assert_eq!(c.crawl_power, GRAVEL_CRAWL_THROTTLE, "{name}, tick {k}");
            }
            let mut last = GRAVEL_CRAWL_THROTTLE;
            for k in 0..200 {
                let c = crawl_step(&fx, &mut r, &p, 0.0, &[]);
                assert!(c.crawl_power >= last, "{name}, aid tick {k}: {c:?}");
                assert!(c.crawl_power <= GRAVEL_CRAWL_THROTTLE + 0.18);
                last = c.crawl_power;
            }
            assert!(last > GRAVEL_CRAWL_THROTTLE + 0.15, "{name}: {last}");
        }
    }

    #[test]
    fn crawl_aid_ends_for_good_when_a_car_comes_near_or_blocks() {
        let near = PerceivedCar {
            id: 1,
            ds: 20.0,
            t: 0.0,
            s_dot: 0.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.95,
        };
        for name in NAMES {
            let fx = fx_named(name);
            for ahead in [true, false] {
                let (mut r, p) = standing_crawl(&fx);
                until_aid(&fx, &mut r, &p);
                // Ahead beside it (near, not blocking), or coming from behind on the road (blocking).
                let car = if ahead {
                    PerceivedCar {
                        t: p.t + 5.0,
                        ..near
                    }
                } else {
                    PerceivedCar {
                        ds: -40.0,
                        t: p.t + 10.0,
                        s_dot: 40.0,
                        ..near
                    }
                };
                let c = crawl_step(&fx, &mut r, &p, 0.0, &[car]);
                assert_eq!(c.blocked, !ahead, "{name}");
                assert_eq!(c.crawl_power, GRAVEL_CRAWL_THROTTLE, "{name}");
                for _ in 0..300 {
                    let c = crawl_step(&fx, &mut r, &p, 0.0, &[]);
                    assert_eq!(
                        c.crawl_power, GRAVEL_CRAWL_THROTTLE,
                        "{name}: started again"
                    );
                }
            }
        }
    }

    #[test]
    fn crawl_aid_gives_way_to_wheelspin_and_never_starts_with_it() {
        for name in NAMES {
            let fx = fx_named(name);
            let (mut r, p) = standing_crawl(&fx);
            for _ in 0..400 {
                let c = crawl_step(&fx, &mut r, &p, 0.24, &[]);
                assert_eq!(c.crawl_power, GRAVEL_CRAWL_THROTTLE, "{name}");
            }
            let (mut r, p) = standing_crawl(&fx);
            until_aid(&fx, &mut r, &p);
            for _ in 0..60 {
                crawl_step(&fx, &mut r, &p, 0.0, &[]);
            }
            let free = r.power_at_slip(&fx, &p, 0.0);
            let slipping = r.power_at_slip(&fx, &p, 0.15);
            let spinning = r.power_at_slip(&fx, &p, 0.30);
            assert!(free > slipping && slipping > spinning, "{name}");
            assert_eq!(spinning, GRAVEL_CRAWL_THROTTLE, "{name}");
        }
    }

    impl Rejoin {
        /// The Crawl power of this tick at one slip, with the aid's clock put back afterwards.
        fn power_at_slip(&mut self, fx: &Fx, p: &PerceivedSelf, rear_slip: f64) -> f64 {
            let at = self.crawl_aid_ticks;
            let power = crawl_step(fx, self, p, rear_slip, &[]).crawl_power;
            self.crawl_aid_ticks = at;
            power
        }
    }

    #[test]
    fn crawl_aid_runs_for_1620_ticks() {
        for name in NAMES {
            let fx = fx_named(name);
            let (mut r, mut p) = standing_crawl(&fx);
            until_aid(&fx, &mut r, &p);
            p.speed = 0.0;
            r.crawl_aid_ticks = 1620;
            r.crawl_ticks = 0;
            let c = crawl_step(&fx, &mut r, &p, 0.0, &[]);
            assert_eq!(c.crawl_power, GRAVEL_CRAWL_THROTTLE + 0.18, "{name}");
            for _ in 0..300 {
                let c = crawl_step(&fx, &mut r, &p, 0.0, &[]);
                assert_eq!(c.crawl_power, GRAVEL_CRAWL_THROTTLE, "{name}");
            }
        }
    }

    #[test]
    fn a_crawl_that_gets_moving_is_not_beached_but_a_second_one_that_does_not_is() {
        let fx = fx();
        let mut p = on_gravel(&fx, 0.02);
        let mut r = Rejoin::default();
        let k0 = until_crawl(&fx, &mut r, &p);
        // The car creeps 1.2 m/s (below 3 m/s) for the whole Crawl: 36 m, over the 10 m bar.
        let mut k = k0 + 1;
        for _ in 0..GRAVEL_CRAWL_TICKS {
            p.s += 0.02;
            let c = step_at(&fx, &mut r, &p, k).unwrap();
            k += 1;
            if c.drive != Drive::Crawl {
                break;
            }
        }
        assert!(r.beached().is_none());
        // It stops again: a second Crawl, which ends Beached when it covers nothing.
        let kb = loop {
            let c = step_at(&fx, &mut r, &p, k).unwrap();
            k += 1;
            if c.drive == Drive::Beached {
                break k;
            }
            assert!(k < 20_000, "never beached");
        };
        assert_eq!(r.crawls, 2, "beached at tick {kb}");
        // Moving again at 3 m/s or more ends a Crawl into Roll, and nothing is latched.
        let mut r = Rejoin::default();
        let p = on_gravel(&fx, 0.02);
        let k0 = until_crawl(&fx, &mut r, &p);
        let fast = on_gravel(&fx, 3.5);
        let c = step_at(&fx, &mut r, &fast, k0 + 1).unwrap();
        assert!(c.drive == Drive::Roll && r.beached().is_none());
    }

    #[test]
    fn turning_rejoin_preserves_launch_and_limits_acceleration_until_aligned() {
        let fx = fx();
        let mut rejoin = Rejoin::default();
        let mut control = |speed, heading_error, yaw_rate, rear_slip| {
            let mut p = self_at(&fx, 360.0, 0.0, speed, heading_error);
            p.yaw_rate = yaw_rate;
            let cmd = rejoin
                .update(
                    &RejoinInput {
                        tick: 0,
                        grip: None,
                        perceived: &p,
                        track: &fx.track,
                        corridor: &fx.corridor,
                        trajectory: &fx.trajectory,
                        half_length: 2.4,
                        half_width: 0.95,
                        center_x: 0.0,
                        rear_slip,
                    },
                    std::iter::empty(),
                )
                .unwrap();
            assert_eq!(rejoin.telemetry(), (cmd.throttle_cap, cmd.blocked));
            cmd
        };
        let launch = control(1.4, 1.32, -1.14, 0.0);
        assert_eq!(launch.drive, Drive::Law);
        assert_eq!(launch.throttle_cap, 0.5);
        assert_eq!(control(4.0, 1.32, -1.14, 0.0).throttle_cap, 0.5);
        assert!((control(5.0, 1.32, -1.14, 0.0).throttle_cap - 0.3).abs() < 1e-12);
        assert!((control(6.52, 1.32, 0.0, 0.0).throttle_cap - 0.1).abs() < 1e-12);
        let aligned = -fx.trajectory.heading_offset_at(360.0);
        assert!((control(6.52, aligned, -1.14, 0.0).throttle_cap - 0.1).abs() < 1e-12);
        assert_eq!(control(6.52, aligned, 0.0, 0.0).throttle_cap, 0.5);
        let mut spinning = launch;
        for _ in 0..10 {
            spinning = control(6.52, 1.32, -1.14, 2.0);
        }
        assert_eq!(spinning.throttle_cap, REJOIN_TC_MIN);
    }

    #[test]
    fn turning_roll_keeps_its_traction_ceiling_while_blocked() {
        let fx = fx();
        let p = PerceivedSelf {
            yaw_rate: -1.14,
            ..on_gravel(&fx, 6.52)
        };
        let behind = PerceivedCar {
            id: 1,
            ds: -20.0,
            t: 0.0,
            s_dot: 50.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.95,
        };
        let mut rejoin = Rejoin::default();
        let waiting = step(&fx, &mut rejoin, &p, &[behind]).unwrap();
        assert!(waiting.blocked);
        assert_eq!(waiting.drive, Drive::Roll);
        assert_eq!(waiting.throttle_cap, REJOIN_TC_MAX);
        let clear = step(&fx, &mut rejoin, &p, &[]).unwrap();
        assert!(!clear.blocked);
        assert_eq!(clear.drive, Drive::Roll);
        assert!((clear.throttle_cap - 0.1).abs() < 1e-12);
    }

    #[test]
    fn roll_throttle_respects_the_traction_ceiling() {
        assert_eq!(roll_throttle(5.0, 0.5), 0.5);
        assert_eq!(roll_throttle(5.0, 0.05), 0.05);
        assert_eq!(roll_throttle(12.0, 0.5), 0.0);
    }

    #[test]
    fn a_body_not_fully_outside_beaches_only_after_a_second_stuck_crawl() {
        let fx = fx();
        // Centre 1.2 m beyond the limit on gravel, aligned: the innermost point is 0.25 m
        // beyond it (the limit is the gravel edge), within the 0.3 m band.
        let (right, _) = fx.corridor.limit_bounds(GRAVEL_S);
        let p = self_at(
            &fx,
            GRAVEL_S,
            right - 1.2,
            0.02,
            -fx.trajectory.heading_offset_at(GRAVEL_S),
        );
        assert_eq!(
            fx.track.surface_at(sim_track::TrackCoord::new(p.s, p.t)),
            SurfaceKind::Gravel
        );
        let mut r = Rejoin::default();
        let mut crawls_at_latch = None;
        for k in 0..6000u64 {
            let _ = step_at(&fx, &mut r, &p, k);
            if r.beached().is_some() {
                crawls_at_latch = Some(r.crawls);
                break;
            }
        }
        // The end of the first Crawl does not beach; the end of the second does.
        assert_eq!(crawls_at_latch, Some(2));
        // Moved 0.25 m further out, the first stuck Crawl beaches.
        let p = self_at(
            &fx,
            GRAVEL_S,
            right - 1.5,
            0.02,
            -fx.trajectory.heading_offset_at(GRAVEL_S),
        );
        let mut r = Rejoin::default();
        let mut crawls_at_latch = None;
        for k in 0..6000u64 {
            let _ = step_at(&fx, &mut r, &p, k);
            if r.beached().is_some() {
                crawls_at_latch = Some(r.crawls);
                break;
            }
        }
        assert_eq!(crawls_at_latch, Some(1));
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
