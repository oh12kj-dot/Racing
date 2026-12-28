//! Final longitudinal decision, independent of the car class, weather, and steering owner.
//!
//! Each actual constraint is submitted once. An exact tie keeps the first real
//! cause, including its observed car when known. A neighbour that was merely
//! looked at must not be reported as the cause of a curve or a flag limit.

use crate::planner::TargetRestriction;
use sim_math::clamp;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cause {
    pub restriction: TargetRestriction,
    pub peer: Option<u32>,
}

#[derive(Clone, Copy)]
struct Bound {
    speed: f64,
    cause: Cause,
}

impl Bound {
    fn add(&mut self, speed: f64, restriction: TargetRestriction, peer: Option<u32>) {
        // The numerical min is deliberately separate from the deterministic
        // tie owner. In particular both signed zeroes compare equal.
        if speed.is_finite() && (speed < self.speed || self.speed.is_nan()) {
            self.cause = Cause { restriction, peer };
        }
        self.speed = self.speed.min(speed);
    }
}

/// The commanded speed and the legacy road/explicit-cap reference used by the
/// pedal controller. Explicit caps may themselves come from queue, blue flag,
/// or another traffic policy; "free" must not be read as a traffic-free world.
/// The following/hard interaction and driver mistake caps affect only command.
#[derive(Clone)]
pub(crate) struct PaceDecision {
    ceiling: f64,
    command: Bound,
    free: f64,
}

impl PaceDecision {
    pub fn new(profile: f64) -> Self {
        Self {
            ceiling: profile,
            command: Bound {
                speed: profile,
                cause: if profile.is_finite() {
                    Cause {
                        restriction: TargetRestriction::Profile,
                        peer: None,
                    }
                } else {
                    Cause::default()
                },
            },
            free: profile,
        }
    }

    pub fn shared(&mut self, restriction: TargetRestriction, speed: f64) {
        self.free = self.free.min(speed);
        self.command.add(speed, restriction, None);
    }

    pub fn commanded(&mut self, restriction: TargetRestriction, speed: f64, peer: Option<u32>) {
        self.command.add(speed, restriction, peer);
    }

    pub fn finish(self) -> (f64, f64, Cause) {
        let raw = self.command.speed;
        let command = clamp(raw, 0.0, self.ceiling);
        let cause = if raw < 0.0 {
            Cause {
                restriction: TargetRestriction::ZeroFloor,
                peer: None,
            }
        } else if command.is_finite() {
            self.command.cause
        } else {
            Cause::default()
        };
        (command, clamp(self.free, 0.0, self.ceiling), cause)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TargetRestriction as R;

    #[test]
    fn exact_tie_keeps_first_cause_and_its_car() {
        let mut d = PaceDecision::new(71.0);
        d.commanded(R::TrafficSafety, 32.0, Some(14));
        d.commanded(R::FollowingGap, 32.0, Some(8));
        d.commanded(R::StartYield, 35.0, Some(2));
        assert_eq!(
            d.finish(),
            (
                32.0,
                71.0,
                Cause {
                    restriction: R::TrafficSafety,
                    peer: Some(14)
                }
            )
        );
    }

    #[test]
    fn road_and_flag_do_not_inherit_the_last_opponent() {
        let mut d = PaceDecision::new(70.0);
        d.commanded(R::TrafficSafety, 49.0, Some(3));
        d.shared(R::PitSpeed, 16.0);
        assert_eq!(
            d.finish(),
            (
                16.0,
                16.0,
                Cause {
                    restriction: R::PitSpeed,
                    peer: None
                }
            )
        );
    }

    #[test]
    fn disabled_bound_nan_and_zero_floor_have_no_opponent() {
        let mut d = PaceDecision::new(f64::INFINITY);
        d.commanded(R::TrafficSafety, f64::NAN, Some(4));
        d.commanded(R::FollowingGap, f64::INFINITY, None);
        assert_eq!(d.finish().2, Cause::default());
        let mut d = PaceDecision::new(60.0);
        d.commanded(R::StartYield, -1.0, Some(9));
        assert_eq!(
            d.finish(),
            (
                0.0,
                60.0,
                Cause {
                    restriction: R::ZeroFloor,
                    peer: None
                }
            )
        );
    }

    #[test]
    fn different_nearest_and_most_restrictive_peers_report_the_actual_winner() {
        let mut d = PaceDecision::new(65.0);
        d.commanded(R::TrafficSafety, 36.0, Some(19));
        d.commanded(R::FollowingGap, 42.0, Some(7));
        assert_eq!(
            d.finish().2,
            Cause {
                restriction: R::TrafficSafety,
                peer: Some(19)
            }
        );
    }

    #[test]
    fn signed_zero_tie_preserves_numerical_min_and_first_owner() {
        let mut d = PaceDecision::new(40.0);
        d.commanded(R::TrafficSafety, 0.0, Some(5));
        d.commanded(R::FollowingGap, -0.0, Some(6));
        let (v, _, cause) = d.finish();
        let old = clamp(40.0_f64.min(0.0).min(-0.0), 0.0, 40.0);
        assert_eq!(v.to_bits(), old.to_bits());
        assert_eq!(
            cause,
            Cause {
                restriction: R::TrafficSafety,
                peer: Some(5)
            }
        );
    }

    #[test]
    fn nonfinite_legacy_missing_bound_preserves_infinity_not_a_nan_command() {
        let mut d = PaceDecision::new(f64::NAN);
        d.shared(R::Pace, f64::NAN);
        d.commanded(R::TrafficSafety, f64::NAN, None);
        d.commanded(R::FollowingGap, f64::NAN, None);
        d.commanded(R::StaleTraffic, f64::INFINITY, None);
        let (v, _, cause) = d.finish();
        assert_eq!(v, f64::INFINITY);
        assert_eq!(cause, Cause::default());
    }

    #[test]
    fn independent_reference_covers_order_ties_and_missing_caps() {
        let classes = [
            R::Profile,
            R::CornerMargin,
            R::BrakingHorizon,
            R::TrafficSafety,
            R::FollowingGap,
            R::StartYield,
            R::PitSpeed,
            R::EntryScrub,
        ];
        let mut rng = 731297u64;
        for _ in 0..2048 {
            let mut speeds = [0.0; 8];
            speeds[0] = 71.3;
            for v in &mut speeds[1..] {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                *v = match (rng >> 57) % 8 {
                    0 => f64::INFINITY,
                    1 => -1.0,
                    2 => 0.0,
                    3 => 12.0,
                    4 => 34.0,
                    5 => 71.3,
                    _ => 0.73 * ((rng >> 32) % 190) as f64,
                };
            }
            let mut d = PaceDecision::new(speeds[0]);
            for i in 1..speeds.len() {
                match i {
                    1 | 2 | 6 => d.shared(classes[i], speeds[i]),
                    _ => d.commanded(classes[i], speeds[i], Some(i as u32)),
                }
            }
            let (v, free, cause) = d.finish();
            let raw = speeds.into_iter().fold(f64::INFINITY, f64::min);
            let winner = speeds.iter().position(|&s| s == raw).unwrap();
            let expected = if raw < 0.0 {
                R::ZeroFloor
            } else {
                classes[winner]
            };
            let peer = (raw >= 0.0 && matches!(winner, 3 | 4 | 5 | 7)).then_some(winner as u32);
            assert_eq!(v.to_bits(), clamp(raw, 0.0, speeds[0]).to_bits());
            assert_eq!(
                free.to_bits(),
                clamp(
                    speeds[0].min(speeds[1]).min(speeds[2]).min(speeds[6]),
                    0.0,
                    speeds[0]
                )
                .to_bits()
            );
            assert_eq!(
                cause,
                Cause {
                    restriction: expected,
                    peer
                }
            );
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
