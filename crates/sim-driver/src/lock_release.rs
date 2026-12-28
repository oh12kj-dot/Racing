//! Front-lock release (`docs/phase-4-lock-release.md`, Opus contract APPROVED 2026-10-25).
//!
//! A driver feels a front lock-up through the seat and the steering and lifts the
//! brake. The cue is the **true** front slip ratio `max(|κ_FL|, |κ_FR|)` read from the
//! vehicle state (read-only, like `grip_usage_max`), delivered after a fixed tactile
//! delay of [`LOCK_FEEL_DELAY_TICKS`] Driver ticks (50 ms). No RNG; the output is a
//! brake pedal value only (CLAUDE.md §5.1).
//!
//! While the **perceived** slip is above [`LOCK_SLIP_THRESHOLD`] and the perceived speed
//! is above [`LOCK_RELEASE_MIN_SPEED`], the pedal is scaled by [`LOCK_RELEASE_FACTOR`].
//! The release is applied to the finished Controller output (after every brake cap and
//! rate limit) and is **not** fed back into the Controller's rate-limiter state, so it
//! never compounds and it can only lower the brake.

/// Perceived front |slip ratio| above which the driver releases (≈1.5× the peak
/// ≈0.10 measured on normal laps). Fixed before the confirmation runs; not tuned.
pub(crate) const LOCK_SLIP_THRESHOLD: f64 = 0.15;
/// Pedal scale while releasing.
pub(crate) const LOCK_RELEASE_FACTOR: f64 = 0.70;
/// Speed floor [m/s]: below it a "lock" is just a stopping wheel and is ignored.
pub(crate) const LOCK_RELEASE_MIN_SPEED: f64 = 8.0;
/// Tactile delay in Driver ticks (3 x 1/60 s = 50 ms).
pub(crate) const LOCK_FEEL_DELAY_TICKS: usize = 3;

/// Pure release rule on already-perceived inputs. Never returns more than `brake`
/// (for `brake >= 0`; a non-positive pedal is returned unchanged).
pub(crate) fn release_brake(perceived_slip: f64, perceived_speed: f64, brake: f64) -> f64 {
    if perceived_slip > LOCK_SLIP_THRESHOLD && perceived_speed > LOCK_RELEASE_MIN_SPEED {
        brake.min(LOCK_RELEASE_FACTOR * brake)
    } else {
        brake
    }
}

/// Racecraft v2 (contract 3.5 G): the car comes round from this sideslip [rad] (1.3 degrees);
/// straight braking stays near 0.005.
const REAR_TURN_RAD: f64 = 0.023;

/// The rear rule: the front rule, but only while the car comes round (`sideslip`). A locked rear
/// axle turns the car within a second; a car that still runs straight stops shortest with the
/// whole brake.
pub(crate) fn release_rear(
    perceived_slip: f64,
    sideslip: f64,
    perceived_speed: f64,
    brake: f64,
) -> f64 {
    if sideslip.abs() < REAR_TURN_RAD {
        brake
    } else {
        release_brake(perceived_slip, perceived_speed, brake)
    }
}

/// Racecraft v2 (contract 3.5 G): a slide from this sideslip on [rad] (some GT3 cars corner at
/// 0.45, but without wheelspin) ...
pub(crate) const SLIDE_RAD: f64 = 0.20;
/// ... held on the throttle: the rear wheels spin by more than this.
pub(crate) const SLIDE_SPIN: f64 = 0.10;
/// Pedal scale while the driver eases off.
pub(crate) const SLIDE_LIFT: f64 = 0.30;

/// The throttle counterpart of [`release_rear`]: wheels that spin in a slide have no side force
/// left, so the driver eases off until they grip. Never more than `throttle`.
pub(crate) fn ease_throttle(perceived_spin: f64, sideslip: f64, throttle: f64) -> f64 {
    if perceived_spin > SLIDE_SPIN && sideslip.abs() > SLIDE_RAD {
        throttle.min(SLIDE_LIFT * throttle)
    } else {
        throttle
    }
}

/// Delay line (ring buffer) + release rule. Deterministic, no RNG.
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct LockRelease {
    /// `ring[head]` is the newest sample, `ring[(head + N - k) % N]` the one pushed `k`
    /// ticks ago; zero-initialised so no release fires before history exists.
    ring: [f64; LOCK_FEEL_DELAY_TICKS + 1],
    head: usize,
}

impl LockRelease {
    pub(crate) fn new() -> LockRelease {
        LockRelease {
            ring: [0.0; LOCK_FEEL_DELAY_TICKS + 1],
            head: 0,
        }
    }

    /// Push this tick's true front slip, then apply the release using the slip pushed
    /// [`LOCK_FEEL_DELAY_TICKS`] ticks earlier. Returns the (possibly lowered) brake.
    pub(crate) fn apply(&mut self, true_front_slip: f64, perceived_speed: f64, brake: f64) -> f64 {
        release_brake(self.feel(true_front_slip), perceived_speed, brake)
    }

    /// Push this tick's true slip and return the slip felt now.
    pub(crate) fn feel(&mut self, true_slip: f64) -> f64 {
        let n = self.ring.len();
        self.head = (self.head + 1) % n;
        self.ring[self.head] = true_slip;
        // The sample written `LOCK_FEEL_DELAY_TICKS` pushes ago (this tick is age 0).
        self.ring[(self.head + n - LOCK_FEEL_DELAY_TICKS) % n]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: f64 = 30.0;

    #[test]
    fn inactive_at_zero_slip() {
        let mut lr = LockRelease::new();
        for k in 0..20 {
            let b = 0.1 + 0.04 * k as f64;
            assert_eq!(lr.apply(0.0, V, b).to_bits(), b.to_bits());
        }
    }

    #[test]
    fn threshold_boundary_is_strict() {
        // Exactly at the threshold: inactive. Just above: active.
        assert_eq!(release_brake(LOCK_SLIP_THRESHOLD, V, 0.8), 0.8);
        let just_above = f64::from_bits(LOCK_SLIP_THRESHOLD.to_bits() + 1);
        assert!((release_brake(just_above, V, 0.8) - 0.56).abs() < 1e-12);
        // Just below: inactive.
        assert_eq!(release_brake(0.149, V, 0.8), 0.8);
    }

    #[test]
    fn speed_floor_boundary_is_strict() {
        assert_eq!(release_brake(1.0, LOCK_RELEASE_MIN_SPEED, 0.8), 0.8);
        assert_eq!(release_brake(1.0, 5.0, 0.8), 0.8);
        assert_eq!(release_brake(1.0, -3.0, 0.8), 0.8);
        let just_above = f64::from_bits(LOCK_RELEASE_MIN_SPEED.to_bits() + 1);
        assert!((release_brake(1.0, just_above, 0.8) - 0.56).abs() < 1e-12);
    }

    #[test]
    fn delay_is_exactly_three_driver_ticks() {
        let mut lr = LockRelease::new();
        // Slip spike appears on tick 0 and persists for only that one tick.
        let slips = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let out: Vec<f64> = slips.iter().map(|&s| lr.apply(s, V, 1.0)).collect();
        // Released exactly on tick 3 (= 0 + delay); not before, not after.
        for (k, &o) in out.iter().enumerate() {
            if k == LOCK_FEEL_DELAY_TICKS {
                assert!((o - LOCK_RELEASE_FACTOR).abs() < 1e-12, "tick {k}: {o}");
            } else {
                assert_eq!(o, 1.0, "tick {k}");
            }
        }
    }

    #[test]
    fn release_ends_exactly_delay_ticks_after_slip_clears() {
        let mut lr = LockRelease::new();
        // Slip high on ticks 2..=5, low afterwards.
        let slip = |k: usize| if (2..=5).contains(&k) { 0.9 } else { 0.0 };
        let released: Vec<bool> = (0..12).map(|k| lr.apply(slip(k), V, 1.0) < 1.0).collect();
        let expected: Vec<bool> = (0..12).map(|k| (5..=8).contains(&k)).collect();
        assert_eq!(released, expected);
    }

    #[test]
    fn not_compounding_under_sustained_slip() {
        let mut lr = LockRelease::new();
        // Sustained lock with a constant pedal: output stays at 0.70 x pedal forever.
        for k in 0..100 {
            let out = lr.apply(1.0, V, 0.9);
            if k >= LOCK_FEEL_DELAY_TICKS {
                assert!((out - 0.63).abs() < 1e-12, "tick {k}: {out}");
            }
        }
    }

    #[test]
    fn the_throttle_is_eased_only_in_a_slide_with_spinning_wheels() {
        let full = 0.5;
        // A slide without wheelspin, and wheelspin while the car runs straight, stay as they are.
        assert_eq!(ease_throttle(0.0, 0.45, full), full);
        assert_eq!(ease_throttle(0.3, 0.05, full), full);
        for side in [-0.45, 0.45] {
            assert_eq!(ease_throttle(0.2, side, full), SLIDE_LIFT * full);
        }
        // The braking slip of a locked wheel is negative: never the throttle's.
        assert_eq!(ease_throttle(-1.0, 0.45, full), full);
        assert_eq!(ease_throttle(0.2, 0.45, 0.0), 0.0);
    }

    #[test]
    fn the_rear_rule_releases_only_while_the_car_comes_round() {
        for turn in [0.024, -0.3] {
            assert_eq!(release_rear(0.15, turn, V, 0.8), 0.8);
            assert!((release_rear(0.20, turn, V, 0.8) - 0.56).abs() < 1e-12);
            assert_eq!(release_rear(1.0, turn, LOCK_RELEASE_MIN_SPEED, 0.8), 0.8);
            assert_eq!(release_rear(1.0, turn, V, 0.0), 0.0);
        }
        assert_eq!(release_rear(1.0, 0.022, V, 0.8), 0.8);
    }

    #[test]
    fn only_ever_lowers_the_brake() {
        let mut lr = LockRelease::new();
        for k in 0..400 {
            let slip = if k % 7 < 3 {
                0.6
            } else {
                0.05 * (k % 5) as f64
            };
            let speed = [2.0, 8.0, 8.5, 40.0][k % 4];
            for b in [0.0, 1e-9, 0.2, 0.5, 1.0] {
                let out = lr.apply(slip, speed, b);
                assert!(out <= b, "raised {b} -> {out}");
                assert!(out >= 0.0);
                assert!(out == b || (out - LOCK_RELEASE_FACTOR * b).abs() < 1e-15);
            }
        }
    }

    #[test]
    fn deterministic_for_identical_input_streams() {
        let run = || {
            let mut lr = LockRelease::new();
            (0..300)
                .map(|k| {
                    lr.apply(0.3 * ((k * 13) % 7) as f64 / 6.0, 20.0, 0.8)
                        .to_bits()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
