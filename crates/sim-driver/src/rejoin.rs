//! REJOIN-1 (Phase 5 Amendment 4 §4, `docs/rejoin.md`): the off-track rejoin.
//!
//! A per-driver state machine. It reads only the perceived self (station, offset, speed,
//! heading) and the delayed `TrafficView`, and acts only through the permitted controls: the
//! steering command and the Planner's absolute speed cap. Without an entry condition nothing
//! changes, so an on-track run is bitwise unchanged.

use crate::lateral::engagement_bounds;
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::traffic_gate::projected_half_extents;
use sim_line::{Corridor, Trajectory};
use sim_math::{clamp, wrap_angle};
use sim_track::Track;

/// A wheel corner this far beyond the point-wise limits starts the rejoin [m].
pub const REJOIN_ENTRY_BEYOND_M: f64 = 1.0;
/// A heading error above this at a low speed starts the rejoin [rad] (60°).
pub const REJOIN_ENTRY_HEADING_RAD: f64 = std::f64::consts::FRAC_PI_3;
/// The speed below which the heading condition applies [m/s].
pub const REJOIN_ENTRY_SPEED_MPS: f64 = 15.0;
/// Speed cap while rejoining [m/s].
pub const REJOIN_SPEED_CAP_MPS: f64 = 10.0;
/// Minimum distance ahead of the rejoin point [m]; it is at least `2 |Δt|`.
pub const REJOIN_AIM_MIN_M: f64 = 20.0;
/// A car within this distance behind blocks crossing back inside the limits [m].
pub const REJOIN_GATE_BEHIND_M: f64 = 150.0;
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

/// What the rejoin imposes this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RejoinCommand {
    /// Steering command in [-1, 1] (`ControlInput` convention: positive right).
    pub steer: f64,
    /// Speed cap [m/s].
    pub speed_cap: f64,
    /// Throttle ceiling (traction limit) in [0, 1].
    pub throttle_cap: f64,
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
    /// Number of rejoin episodes started (telemetry).
    pub episodes: u32,
    /// Gate T verdict of the latest tick (telemetry only; never read by the control law).
    last_blocked: bool,
}

/// The inputs of one rejoin tick.
pub(crate) struct RejoinInput<'a> {
    pub perceived: &'a PerceivedSelf,
    pub track: &'a Track,
    pub corridor: &'a Corridor,
    pub trajectory: &'a Trajectory,
    pub half_length: f64,
    pub half_width: f64,
    /// Largest driven (rear) wheel slip ratio, felt like the front lock of `lock_release`.
    pub rear_slip: f64,
}

impl Rejoin {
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
        if !self.active {
            let (_, ext) = projected_half_extents(i.half_length, i.half_width, psi);
            let beyond = (right - (p.t - ext)).max((p.t + ext) - left);
            let spun = p.heading_error.abs() > REJOIN_ENTRY_HEADING_RAD
                && p.speed < REJOIN_ENTRY_SPEED_MPS;
            if !(beyond > REJOIN_ENTRY_BEYOND_M || spun) {
                return None;
            }
            self.active = true;
            self.clear_ticks = 0;
            self.turn = 0.0;
            self.throttle_cap = REJOIN_TC_MAX;
            self.episodes = self.episodes.saturating_add(1);
        }
        // Exit: inside the limits and nearly aligned for 1 s.
        if p.within_limits && p.heading_error.abs() < REJOIN_EXIT_HEADING_RAD {
            self.clear_ticks += 1;
            if self.clear_ticks >= REJOIN_EXIT_TICKS {
                self.active = false;
                self.clear_ticks = 0;
                return None;
            }
        } else {
            self.clear_ticks = 0;
        }

        // The rejoin point: the nearest body-aware edge, ahead by max(20 m, 2 |Δt|).
        let (lo0, hi0) = engagement_bounds(i.corridor, s, i.half_width);
        let dt_edge = (lo0 - p.t).max(p.t - hi0).max(0.0);
        let ahead = REJOIN_AIM_MIN_M.max(2.0 * dt_edge);
        let s_rj = i.track.wrap_s(s + ahead);
        let (lo, hi) = engagement_bounds(i.corridor, s_rj, i.half_width);
        let outside = !p.within_limits;
        // Gate T: a car behind (or alongside) within 150 m keeps the ego outside.
        let blocked = outside
            && cars.into_iter().any(|c| {
                let sum_hl = i.half_length + c.half_length;
                c.ds >= -REJOIN_GATE_BEHIND_M && c.ds <= sum_hl + 2.0
            });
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

        // Bearing of the aim in the vehicle frame (positive left), with hysteresis behind.
        let bearing = wrap_angle((t_aim - p.t).atan2(ahead) - psi);
        if bearing.abs() <= REJOIN_HYSTERESIS_BEARING_RAD || self.turn == 0.0 {
            self.turn = if bearing >= 0.0 { 1.0 } else { -1.0 };
        }
        // A bearing to the left (positive) needs a left (negative) steering command.
        let steer = if bearing.abs() > REJOIN_HYSTERESIS_BEARING_RAD {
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
        Some(RejoinCommand {
            steer,
            speed_cap: REJOIN_SPEED_CAP_MPS,
            throttle_cap: self.throttle_cap,
            blocked,
        })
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
                perceived: p,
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
}
