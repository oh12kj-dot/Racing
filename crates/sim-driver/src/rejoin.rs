//! REJOIN-1 (Phase 5 Amendment 4 §4, `docs/rejoin.md`): the off-track rejoin.
//!
//! A per-driver state machine. It reads only the perceived self (station, offset, speed,
//! heading) and the delayed `TrafficView`, and acts only through the permitted controls: the
//! steering command and the Planner's absolute speed cap. Without an entry condition nothing
//! changes, so an on-track run is bitwise unchanged.

use sim_math::DetMath;
use crate::lateral::engagement_bounds;
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::traffic_gate::projected_half_extents;
use sim_line::{Corridor, Trajectory};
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

/// The rejoin state machine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rejoin {
    active: bool,
    clear_ticks: u32,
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
    /// Ticks since the episode started (drives the one-second position samples).
    age: u32,
    /// Sustained reversal detector for low-speed, edge-contained recovery.
    edge_weave: (i8, u8, u8, bool),
    assisted_steer: bool,
    pending_lane_handoff: bool,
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
    /// Fresh filtered body cues from the ordinary stabilisation channel.
    pub tactile: &'a PerceivedSelf,
    pub track: &'a Track,
    pub corridor: &'a Corridor,
    pub trajectory: &'a Trajectory,
    pub half_length: f64,
    pub half_width: f64,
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

#[derive(Clone, Copy)]
struct DampingProbe { center:bool, edge:bool, after:u64 }
fn damping_probe() -> DampingProbe {
    static OPT:std::sync::OnceLock<DampingProbe> = std::sync::OnceLock::new();
    *OPT.get_or_init(||DampingProbe {
        center:std::env::var_os("RACING_REJOIN_CENTER_DAMP").is_some(),
        edge:std::env::var_os("RACING_REJOIN_EDGE_DAMP").is_some(),
        after:std::env::var("RACING_REJOIN_DAMP_AFTER").ok().and_then(|x|x.parse().ok()).unwrap_or(0),
    })
}

fn lane_handoff_enabled()->bool {
    static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *ENABLED.get_or_init(||std::env::var_os("RACING_REJOIN_LANE_HANDOFF").is_some())
}

impl Rejoin {
    pub(crate) fn take_lane_handoff(&mut self)->bool {
        std::mem::take(&mut self.pending_lane_handoff)
    }

    /// Whether a rejoin is active.
    pub fn active(&self) -> bool {
        self.active
    }

    /// `(throttle ceiling, gate T blocked)` of the latest tick (read-only telemetry).
    pub fn telemetry(&self) -> (f64, bool) {
        (self.throttle_cap, self.last_blocked)
    }

    /// One tick. `cars` is the ego-relative TrafficView. `None` when no rejoin is active.
    pub fn update(
        &mut self,
        i: &RejoinInput<'_>,
        cars: impl Iterator<Item = PerceivedCar>,
    ) -> Option<RejoinCommand> {
        let p = i.perceived;
        let s = i.track.wrap_s(p.s);
        // Body yaw relative to the track tangent.
        let psi = wrap_angle(p.heading_error + i.trajectory.heading_offset_at(s));
        let (right, left) = i.corridor.limit_bounds(s);
        let (_, ext) = projected_half_extents(i.half_length, i.half_width, psi);
        // How far the innermost body point is beyond the limit: positive only when the whole
        // body is outside (a driver running wide is not "off the track").
        let d_in = (right - (p.t + ext)).max((p.t - ext) - left);
        if !self.active {
            let spun = p.heading_error.abs() > REJOIN_ENTRY_HEADING_RAD
                && p.speed < REJOIN_ENTRY_SPEED_MPS;
            if !(d_in > 0.0 || spun) {
                return None;
            }
            self.active = true;
            self.clear_ticks = 0;
            self.turn = 0.0;
            self.throttle_cap = REJOIN_TC_MAX;
            self.blocked_ticks = 0;
            self.commit_ticks = 0;
            self.was_blocked = false;
            self.age = 0;
            self.edge_weave = (0, 0, 0, false);
            self.assisted_steer=false;
            self.pending_lane_handoff=false;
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
                self.pending_lane_handoff=self.assisted_steer && lane_handoff_enabled();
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
        let mut edge_peer = false;
        let damping=damping_probe();
        let edge_candidate = (damping.edge || damping.center) && i.tick>=damping.after && self.age >= 6 * TICKS_PER_S_U32;
        let edge_target = clamp(p.t, lo + 0.20, hi - 0.20);
        for c in cars {
            if edge_candidate && c.ds.abs() < 130.0 && (c.t - p.t).abs() < 15.0 {
                let (cl,cw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
                let (pl, pw)=projected_half_extents(i.half_length,i.half_width,psi);
                let low=p.t.min(edge_target);
                let high=p.t.max(edge_target);
                edge_peer |= [0.,0.4,0.8,1.2,1.6].into_iter().any(|u| {
                    let x=c.ds+(c.s_dot-p.speed)*u;
                    let y=c.t+c.t_dot*u;
                    x.abs()<cl+pl+3.0+u*u && y>low-pw-cw-0.9-u*u && y<high+pw+cw+0.9+u*u
                });
            }
            nearby |= c.ds.abs() < 25.0 && (c.t - p.t).abs() < 8.0;
            let sum_hl = i.half_length + c.half_length;
            if c.ds <= sum_hl + 2.0 && -c.ds <= gate_distance_m(h, c.s_dot, p.speed) {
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
            self.last_blocked = false;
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
        let bearing = if far {
            world_bearing(i.track, s, p.t, psi, s_rj, t_aim)
        } else {
            wrap_angle((t_aim - p.t).datan2(ahead) - psi)
        };
        if bearing.abs() <= REJOIN_HYSTERESIS_BEARING_RAD || self.turn == 0.0 {
            self.turn = if bearing >= 0.0 { 1.0 } else { -1.0 };
        }
        // A bearing to the left (positive) needs a left (negative) steering command.
        let mut steer = if bearing.abs() > REJOIN_HYSTERESIS_BEARING_RAD {
            -self.turn
        } else {
            clamp(-bearing / REJOIN_FULL_LOCK_BEARING_RAD, -1.0, 1.0)
        };
        if edge_candidate {
            let road=i.track.frame_at(s);
            let edge=(road.width_left-p.t).min(road.width_right+p.t);
            let pavement=i.track.surface_at(TrackCoord::new(p.s,p.t));
            let edge_zone=damping.edge && (-1.10..=2.50).contains(&edge)
                && matches!(pavement,SurfaceKind::Asphalt|SurfaceKind::Kerb);
            let center_zone=damping.center && edge>=ext+0.65 && pavement==SurfaceKind::Asphalt;
            let near_edge=(edge_zone || center_zone)
                && (7.0..=11.5).contains(&p.speed) && psi.abs()<0.73 && road.curvature.abs()<0.004;
            let (last, flips, outside, on)=&mut self.edge_weave;
            if near_edge {
                *outside=0;
                let dir=if i.tactile.yaw_rate>0.35 {1} else if i.tactile.yaw_rate< -0.35 {-1} else {0};
                if dir!=0 {
                    if *last!=0 && *last!=dir {*flips=flips.saturating_add(1);}
                    *last=dir;
                }
                if *flips>=if center_zone {4}else{3} && !blocked && !edge_peer && !*on {
                    *on=true;
                    if std::env::var_os("RACING_SLOW_WEAVE_TRACE").is_some() {
                        eprintln!("DAMP_STEER {} {:.3} {:.3} {:.3} {:.3} center={center_zone}",i.tick,s,p.t,psi,p.yaw_rate);
                    }
                }
            } else {
                *outside=outside.saturating_add(1);
                if *outside>18 {*last=0;*flips=0;*on=false;}
            }
            // Same capped recovery, same exit rules and same destination side.
            // Do not use the aid into a peer or on loose/low-grip ground.
            if *on && near_edge && !blocked && !edge_peer {
                let fresh_psi=wrap_angle(i.tactile.heading_error+i.trajectory.heading_offset_at(i.tactile.s));
                let bearing=wrap_angle((edge_target-p.t).datan2(ahead)-fresh_psi);
                let rate=i.tactile.yaw_rate-p.speed*road.curvature;
                steer=clamp(-bearing/0.95+0.24*rate,-0.62,0.62);
                self.assisted_steer=true;
            }
        }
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
        let inward = -((p.t - 0.5*(left+right)).signum()) * psi.dsin() > 0.075;
        let mut crawl_power = GRAVEL_CRAWL_THROTTLE;
        if i.track.name() == "Aoyama Ring" && drive == Drive::Crawl {
            if d_in > 0.8 && !blocked && !nearby && inward {
                if self.crawl_aid_ticks==0 {
                    self.crawl_still_ticks=if p.speed.abs()<0.15 && i.rear_slip.abs()<0.24 {
                        self.crawl_still_ticks.saturating_add(1)
                    } else { 0 };
                    if self.crawl_still_ticks>=180 {
                        self.crawl_aid_ticks=1;
                    }
                }
                if (1..=1620).contains(&self.crawl_aid_ticks) {
                    let t=(self.crawl_aid_ticks-1) as f64/60.;
                    let raise=(t*0.0667).min(0.18);
                    let suppress=(p.speed.abs()/2.2).max(i.rear_slip.abs()/0.30).clamp(0.,1.);
                    crawl_power=GRAVEL_CRAWL_THROTTLE+raise*(1.-suppress);
                    self.crawl_aid_ticks+=1;
                }
            } else {
                self.crawl_still_ticks=0;
                // Stop immediately if the space ever becomes occupied.
                if self.crawl_aid_ticks>0 { self.crawl_aid_ticks=1621; }
            }
        } else {
            self.crawl_still_ticks=0;
            if self.crawl_aid_ticks>0 { self.crawl_aid_ticks=1621; }
        }
        Some(RejoinCommand {
            drive,
            gravel,
            overlap,
            settle: false,
            steer,
            speed_cap: REJOIN_SPEED_CAP_MPS,
            throttle_cap: self.throttle_cap,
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
                tactile: p,
                track: &fx.track,
                corridor: &fx.corridor,
                trajectory: &fx.trajectory,
                half_length: 2.4,
                half_width: 0.95,
                rear_slip: 0.0,
            },
            cars.iter().copied(),
        )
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
                tactile: p,
                track: &fx.track,
                corridor: &fx.corridor,
                trajectory: &fx.trajectory,
                half_length: 2.4,
                half_width: 0.95,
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
