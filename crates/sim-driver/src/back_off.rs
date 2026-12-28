//! Racecraft v2 (`docs/driving/DESIGN-CONTRACT.md` 3.5 F): a car boxed in behind a car that does not
//! move backs up a little, so that it has the room to steer round it.
//!
//! Reached only while a car is flagged and with the switch on. It acts through the pedals and the gear.

use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::traffic_gate::projected_half_extents;
use sim_line::Corridor;
use sim_track::Track;

/// The ego stands below this speed [m/s] ...
const STANDING_MPS: f64 = 0.2;
/// ... for this long before it backs up [ticks] (5 s).
const WAIT_TICKS: u32 = 300;
/// It is boxed in with less than this to the car ahead [m].
const BOXED_M: f64 = 4.5;
/// It backs up until it has this much room ahead [m].
const ENOUGH_M: f64 = 7.0;
/// It starts only with this much room behind [m] ...
const REAR_START_M: f64 = 2.5;
/// ... and keeps this much [m].
const REAR_KEEP_M: f64 = 1.0;
/// A car behind is taken where it will be after this long [s].
const REAR_LOOK_S: f64 = 3.0;
/// Lateral margin of "in the way" [m].
const SIDE_M: f64 = 0.3;
/// Reversing speed [m/s].
const REVERSE_MPS: f64 = 1.2;
const REVERSE_TICKS: u32 = 720;
const STOP_TICKS: u32 = 45;

/// What the car does with its pedals and gear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BackOffCommand {
    /// Reverse with this throttle, the wheels straight.
    Reverse(f64),
    /// Brake to a standstill before first gear.
    Stop,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Idle,
    Reversing(u32),
    Stopping(u32),
}

/// The state of one car.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BackOff {
    stood: u32,
    phase: Phase,
}

pub(crate) struct BackOffInput<'a> {
    pub track: &'a Track,
    pub corridor: &'a Corridor,
    /// The short-delay own state.
    pub own: &'a PerceivedSelf,
    /// Yaw to the track [rad].
    pub psi: f64,
    pub half_length: f64,
    pub half_width: f64,
}

impl BackOff {
    pub(crate) fn reset(&mut self) {
        *self = BackOff::default();
    }

    /// One tick. `obstacle(id)`: the car is flagged or has stood for long.
    pub(crate) fn step(
        &mut self,
        i: &BackOffInput<'_>,
        cars: impl Iterator<Item = PerceivedCar>,
        obstacle: impl Fn(u32) -> bool,
    ) -> Option<BackOffCommand> {
        self.stood = if i.own.speed.abs() < STANDING_MPS {
            self.stood.saturating_add(1)
        } else {
            0
        };
        if self.phase == Phase::Idle && self.stood < WAIT_TICKS {
            return None;
        }
        let (hl, hw) = projected_half_extents(i.half_length, i.half_width, i.psi);
        let (mut front, mut rear) = (f64::INFINITY, f64::INFINITY);
        let mut boxed = false;
        for c in cars {
            let (chl, chw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            if (c.t - i.own.t).abs() >= hw + chw + SIDE_M {
                continue;
            }
            let gap = c.ds.abs() - hl - chl;
            if c.ds > 0.0 {
                if gap < front {
                    front = gap;
                    boxed = obstacle(c.id);
                }
            } else {
                rear = rear.min(gap - REAR_LOOK_S * c.s_dot.max(0.0));
            }
        }
        let (r, l) = i.corridor.limit_bounds(i.track.wrap_s(i.own.s));
        let inside = r + hw <= i.own.t && i.own.t <= l - hw;
        match self.phase {
            Phase::Idle => {
                if boxed && front < BOXED_M && rear >= REAR_START_M && inside {
                    self.phase = Phase::Reversing(REVERSE_TICKS);
                }
            }
            Phase::Reversing(left) => {
                self.phase = if left == 0 || front >= ENOUGH_M || rear < REAR_KEEP_M || !inside {
                    Phase::Stopping(STOP_TICKS)
                } else {
                    Phase::Reversing(left - 1)
                };
            }
            Phase::Stopping(left) => {
                self.phase = if left == 0 {
                    self.stood = 0;
                    Phase::Idle
                } else {
                    Phase::Stopping(left - 1)
                };
            }
        }
        match self.phase {
            Phase::Idle => None,
            Phase::Reversing(_) => Some(BackOffCommand::Reverse(
                ((REVERSE_MPS + i.own.speed) * 0.35).clamp(0.0, 0.30),
            )),
            Phase::Stopping(_) => Some(BackOffCommand::Stop),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_track::load_track;

    const HL: f64 = 2.35;
    const HW: f64 = 1.0;

    fn car(id: u32, gap: f64, t: f64, s_dot: f64) -> PerceivedCar {
        PerceivedCar {
            id,
            ds: gap + 2.0 * HL * gap.signum(),
            t,
            s_dot,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: HL,
            half_width: HW,
        }
    }

    /// Ticks spent reversing and the distance covered, with the ego moving as told: it reaches
    /// 1.2 m/s at once and stops at once. `cars(back)` is what it sees after `back` metres.
    fn run(t: f64, obstacle: bool, cars: impl Fn(f64) -> Vec<PerceivedCar>) -> (u32, f64) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let track = load_track(path).expect("bundled circuit loads");
        let corridor = Corridor::from_track(&track, 2.0, HW, 0.20);
        let mut b = BackOff::default();
        let (mut ticks, mut back, mut speed) = (0, 0.0, 0.0);
        for _ in 0..1500 {
            let own = PerceivedSelf {
                s: 500.0 - back,
                t,
                speed,
                heading_error: 0.0,
                sideslip: 0.0,
                yaw_rate: 0.0,
                grip_usage_max: 0.0,
                within_limits: true,
            };
            let i = BackOffInput {
                track: &track,
                corridor: &corridor,
                own: &own,
                psi: 0.0,
                half_length: HL,
                half_width: HW,
            };
            speed = match b.step(&i, cars(back).into_iter(), |_| obstacle) {
                Some(BackOffCommand::Reverse(throttle)) => {
                    assert!((0.0..=0.30).contains(&throttle));
                    ticks += 1;
                    -REVERSE_MPS
                }
                _ => 0.0,
            };
            back -= speed * crate::SIM_DT;
        }
        (ticks, back)
    }

    #[test]
    fn a_boxed_in_car_backs_up_until_it_can_steer_round() {
        let (_, back) = run(0.0, true, |b| vec![car(1, 1.0 + b, 0.3, 0.0)]);
        assert!((5.9..6.3).contains(&back), "to 7 m of room: {back}");
    }

    #[test]
    fn it_never_backs_into_the_car_behind() {
        // 1 m keeps clear at the end; under 2.5 m it does not start.
        let behind = |room: f64| {
            run(0.0, true, move |b| {
                vec![car(1, 1.0 + b, 0.0, 0.0), car(2, -(room - b), 0.0, 0.0)]
            })
        };
        let (_, back) = behind(3.5);
        assert!((2.4..2.6).contains(&back), "stops 1 m short: {back}");
        assert_eq!(behind(2.4).0, 0);
        // A car that comes up from behind counts where it will be in 3 s.
        let comes = run(0.0, true, |b| {
            vec![car(1, 1.0 + b, 0.0, 0.0), car(2, -30.0, 0.0, 12.0)]
        });
        assert_eq!(comes.0, 0);
    }

    #[test]
    fn it_waits_when_the_way_or_the_reason_is_not_there() {
        // The car ahead has only just stopped; there is room ahead; it is beside; the ego is on the
        // shoulder, where the rejoin decides.
        assert_eq!(run(0.0, false, |b| vec![car(1, 1.0 + b, 0.0, 0.0)]).0, 0);
        assert_eq!(run(0.0, true, |b| vec![car(1, 6.0 + b, 0.0, 0.0)]).0, 0);
        assert_eq!(run(0.0, true, |b| vec![car(1, 1.0 + b, 2.5, 0.0)]).0, 0);
        assert_eq!(run(9.0, true, |b| vec![car(1, 1.0 + b, 9.0, 0.0)]).0, 0);
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
