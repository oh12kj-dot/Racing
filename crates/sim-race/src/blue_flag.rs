//! Deterministic, snapshot-only blue flag authority. No Driver yielding policy.

use sim_track::{line_crossing, LapCrossing, Track};

/// Caller-selected distances in metres; no production defaults are implied.
#[derive(Clone, Copy, Debug)]
pub struct BlueFlagConfig {
    /// Inclusive issuance distance behind the yielding car.
    pub approach_m: f64,
    /// Inclusive retained distance behind the yielding car.
    pub retention_m: f64,
    /// Inclusive completion clearance ahead of the yielding car.
    pub release_clearance_m: f64,
    /// Maximum absolute geometric movement per accepted update.
    pub max_progress_m: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> BlueFlagConfig {
        BlueFlagConfig {
            approach_m: 100.0,
            retention_m: 150.0,
            release_clearance_m: 20.0,
            max_progress_m: 100.0,
        }
    }
    fn car(laps: u32, s: f64) -> BlueFlagCar {
        BlueFlagCar {
            confirmed_laps: laps,
            timing_started: true,
            s,
            eligible: true,
        }
    }
    fn authority(n: usize) -> BlueFlagAuthority {
        BlueFlagAuthority::with_geometry(1000.0, 0.0, n, config()).unwrap()
    }
    fn issued(cars: &[BlueFlagCar]) -> BlueFlagAuthority {
        let mut a = authority(cars.len());
        assert!(a.update(0, cars).unwrap().iter().all(Option::is_none));
        a.update(1, cars).unwrap();
        a
    }

    #[test]
    fn detection_boundaries_and_deficits() {
        for (laps, p, y, expected) in [
            (1, 190.0, 200.0, true),
            (2, 190.0, 200.0, true),
            (1, 100.0, 200.0, true),
            (1, 99.999, 200.0, false),
            (1, 200.0, 200.0, false),
            (1, 700.0, 200.0, false),
        ] {
            let a = issued(&[car(laps, p), car(0, y)]);
            assert_eq!(a.flags()[1].is_some(), expected);
            if expected {
                assert_eq!(a.active[1].unwrap().k, i64::from(laps));
            }
        }
        assert!(issued(&[car(0, 990.0), car(1, 10.0)])
            .flags()
            .iter()
            .all(Option::is_none));
        assert_eq!(
            issued(&[car(1, 990.0), car(1, 10.0)]).active[1].unwrap().k,
            1
        );
    }

    #[test]
    fn a_faster_class_is_announced_whatever_the_laps() {
        let run = |fast: u8, slow: u8, p_laps, y_laps, step| {
            let at = |tick: f64| [car(p_laps, 150.0 + step * tick), car(y_laps, 200.0 + tick)];
            let flag = |between| {
                let mut a = authority(2);
                a.set_class_pace(vec![fast, slow], between);
                a.update(0, &at(0.0)).unwrap();
                a.update(1, &at(1.0)).unwrap();
                a.flags()[1].map(|f| f.passer)
            };
            (flag(false), flag(true))
        };
        assert_eq!(run(1, 0, 0, 0, 2.0), (None, Some(0)), "same lap");
        assert_eq!(
            run(1, 0, 0, 1, 2.0),
            (None, Some(0)),
            "a lap down after a stop"
        );
        assert_eq!(run(1, 0, 0, 0, 1.0), (None, None), "not closing");
        assert_eq!(run(0, 0, 0, 0, 2.0), (None, None), "one class");
        assert_eq!(
            run(0, 1, 1, 0, 2.0),
            (None, None),
            "a slower class a lap ahead"
        );
        assert_eq!(
            run(1, 1, 1, 0, 2.0),
            (Some(0), None),
            "lapped by its own class"
        );

        // A car of the faster class right behind does not hide the one of its own class that laps it.
        let cars = |t: f64| {
            [
                car(1, 160.0 + 2.0 * t),
                car(1, 140.0 + 2.0 * t),
                car(0, 200.0 + t),
            ]
        };
        for (between, passer) in [(false, 1), (true, 0)] {
            let mut a = authority(3);
            a.set_class_pace(vec![1, 0, 0], between);
            a.update(0, &cars(0.0)).unwrap();
            a.update(1, &cars(1.0)).unwrap();
            assert_eq!(a.flags()[2].unwrap().passer, passer);
        }

        // Past and caught again: announced again.
        let mut a = authority(2);
        a.set_class_pace(vec![1, 0], true);
        let two = [
            (150.0, 200.0),
            (160.0, 201.0),
            (225.0, 202.0),
            (226.0, 270.0),
            (236.0, 271.0),
        ];
        for (tick, (p, y)) in two.into_iter().enumerate() {
            a.update(tick as u64, &[car(0, p), car(0, y)]).unwrap();
        }
        assert_eq!(a.flags()[1].unwrap().episode, 2);
    }

    #[test]
    fn nonzero_sf_rotation_ties_and_latching() {
        let cars = [car(1, 190.0), car(1, 190.0), car(0, 200.0)];
        let mut a = issued(&cars);
        assert_eq!(a.flags()[2].unwrap().passer, 0);
        let original = a.flags()[2];
        a.update(2, &[car(1, 190.0), car(1, 195.0), car(0, 200.0)])
            .unwrap();
        assert_eq!(a.flags()[2], original);
        let rotated: Vec<_> = cars
            .iter()
            .map(|c| car(c.confirmed_laps, (c.s + 300.0) % 1000.0))
            .collect();
        let mut b = BlueFlagAuthority::with_geometry(1000.0, 300.0, 3, config()).unwrap();
        b.update(0, &rotated).unwrap();
        b.update(1, &rotated).unwrap();
        assert_eq!(b.flags(), issued(&cars).flags());
    }

    #[test]
    fn clearance_and_retention_are_inclusive() {
        let mut a = issued(&[car(1, 190.0), car(0, 200.0)]);
        let flag = a.flags()[1];
        for (tick, s) in [(2, 200.0), (3, 219.0)] {
            a.update(tick, &[car(1, s), car(0, 200.0)]).unwrap();
            assert_eq!(a.flags()[1], flag);
        }
        a.update(4, &[car(1, 220.0), car(0, 200.0)]).unwrap();
        assert_eq!(a.flags()[1], None);
        assert_eq!(a.completed[1], Some(1));
        let mut b = issued(&[car(1, 100.0), car(0, 200.0)]);
        b.update(2, &[car(1, 100.0), car(0, 250.0)]).unwrap();
        assert!(b.flags()[1].is_some());
        b.update(3, &[car(1, 100.0), car(0, 250.001)]).unwrap();
        assert_eq!(b.flags()[1], None);
        b.update(4, &[car(1, 200.0), car(0, 250.001)]).unwrap();
        assert_eq!(b.flags()[1].unwrap().episode, 2);
    }

    #[test]
    fn completion_survives_time_eligibility_and_reanchor() {
        let mut a = issued(&[car(1, 190.0), car(0, 200.0)]);
        a.update(2, &[car(1, 220.0), car(0, 200.0)]).unwrap();
        let mut cars = [car(1, 190.0), car(0, 200.0)];
        cars[0].eligible = false;
        a.reanchor(1_000_000, &cars).unwrap();
        cars[0].eligible = true;
        a.update(1_000_001, &cars).unwrap();
        assert_eq!(a.flags()[1], None);
        cars[0].confirmed_laps = 2;
        a.reanchor(1_000_002, &cars).unwrap();
        a.update(1_000_003, &cars).unwrap();
        assert_eq!(a.flags()[1].unwrap().episode, 2);
        assert_eq!(a.completed.len(), 4);
    }

    #[test]
    fn cancellation_has_no_same_tick_replacement_or_completion() {
        for reverse in [false, true] {
            let mut a = issued(&[car(1, 190.0), car(1, 180.0), car(0, 200.0)]);
            let mut cars = [car(1, 190.0), car(1, 180.0), car(0, 200.0)];
            if reverse {
                cars[0].s = 189.0;
            } else {
                cars[0].eligible = false;
            }
            a.update(2, &cars).unwrap();
            assert_eq!(a.flags()[2], None);
            assert_eq!(a.completed[2], None);
            a.update(3, &cars).unwrap();
            assert_eq!(a.flags()[2].unwrap().passer, 1);
        }
    }

    #[test]
    fn reverse_sf_recovery_and_outlap_are_valid() {
        let mut a = BlueFlagAuthority::with_geometry(1000.0, 300.0, 2, config()).unwrap();
        a.update(0, &[car(1, 310.0), car(0, 320.0)]).unwrap();
        a.update(1, &[car(1, 310.0), car(0, 320.0)]).unwrap();
        a.update(2, &[car(1, 290.0), car(0, 320.0)]).unwrap();
        assert_eq!(a.flags()[1], None);
        a.update(3, &[car(1, 300.0), car(0, 320.0)]).unwrap();
        assert_eq!(a.flags()[1], None);
        a.update(4, &[car(1, 310.0), car(0, 320.0)]).unwrap();
        assert_eq!(a.flags()[1].unwrap().episode, 2);
        let mut b = authority(1);
        b.update(0, &[car(0, 990.0)]).unwrap();
        b.update(1, &[car(0, 10.0)]).unwrap();
        b.update(2, &[car(0, 990.0)]).unwrap();
        b.update(3, &[car(0, 10.0)]).unwrap();
    }

    #[test]
    fn malformed_batch_is_atomic_and_corrected_tick_can_retry() {
        let initial = [car(1, 190.0), car(0, 200.0), car(0, 400.0)];
        let mut a = issued(&initial);
        let mut bad = [car(1, 220.0), car(0, 200.0), car(0, f64::NAN)];
        assert_eq!(a.update(2, &bad), Err(BlueFlagError::Coordinate(2)));
        assert!(a.flags().iter().all(Option::is_none));
        assert_eq!(a.last_tick, Some(1));
        assert_eq!(a.completed[1], None);
        assert_eq!(a.episode, 1);
        assert_eq!(a.observations[0].car.s, 190.0);
        bad[2].s = 400.0;
        a.update(2, &bad).unwrap();
        assert_eq!(a.episode, 1); // passer is already ahead; no stale resurrection
        a.reanchor(3, &initial).unwrap();
        a.update(4, &initial).unwrap();
        assert_eq!(a.flags()[1].unwrap().episode, 2);
    }

    #[test]
    fn coordinates_counts_ticks_and_reanchor_fail_closed() {
        for value in [-1.0, 1000.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut a = issued(&[car(1, 190.0), car(0, 200.0)]);
            assert_eq!(
                a.update(2, &[car(1, value), car(0, 200.0)]),
                Err(BlueFlagError::Coordinate(0))
            );
            assert!(a.flags().iter().all(Option::is_none));
        }
        let mut a = issued(&[car(1, 190.0), car(0, 200.0)]);
        assert_eq!(a.update(2, &[]), Err(BlueFlagError::Count));
        assert_eq!(
            a.update(1, &[car(1, 190.0), car(0, 200.0)]),
            Err(BlueFlagError::Tick)
        );
        assert_eq!(
            a.reanchor(2, &[car(0, 190.0), car(0, 200.0)]),
            Err(BlueFlagError::LapRollback(0))
        );
        assert_eq!(a.last_tick, Some(1));
        a.reanchor(2, &[car(3, 700.0), car(0, 200.0)]).unwrap();
        assert!(a.flags().iter().all(Option::is_none));
    }

    #[test]
    fn progress_and_lap_validation() {
        for (s, expected) in [
            (290.0, None),
            (90.0, None),
            (290.001, Some(BlueFlagError::Progress(0))),
            (89.999, Some(BlueFlagError::Progress(0))),
            (690.0, Some(BlueFlagError::Progress(0))),
        ] {
            let mut a = authority(1);
            a.update(0, &[car(1, 190.0)]).unwrap();
            assert_eq!(a.update(1, &[car(1, s)]).err(), expected);
        }
        for (laps, s, expected) in [
            (2, 10.0, None),
            (1, 10.0, None),
            (3, 10.0, Some(BlueFlagError::LapIncrement(0))),
            (0, 10.0, Some(BlueFlagError::LapRollback(0))),
            (2, 995.0, Some(BlueFlagError::LapIncrement(0))),
        ] {
            let mut a = authority(1);
            a.update(0, &[car(1, 990.0)]).unwrap();
            assert_eq!(a.update(1, &[car(laps, s)]).err(), expected);
        }
    }

    #[test]
    fn construction_and_checked_overflow() {
        assert!(matches!(
            BlueFlagAuthority::with_geometry(1000.0, 0.0, 0, config()),
            Err(BlueFlagError::Configuration)
        ));
        assert!(matches!(
            BlueFlagAuthority::with_geometry(1000.0, 0.0, usize::MAX, config()),
            Err(BlueFlagError::Arithmetic)
        ));
        for c in [
            BlueFlagConfig {
                approach_m: 0.0,
                ..config()
            },
            BlueFlagConfig {
                retention_m: 100.0,
                ..config()
            },
            BlueFlagConfig {
                retention_m: 500.0,
                ..config()
            },
            BlueFlagConfig {
                max_progress_m: 500.0,
                ..config()
            },
            BlueFlagConfig {
                release_clearance_m: f64::NAN,
                ..config()
            },
        ] {
            assert!(matches!(
                BlueFlagAuthority::with_geometry(1000.0, 0.0, 2, c),
                Err(BlueFlagError::Configuration)
            ));
        }
        let cars = [car(1, 190.0), car(0, 200.0)];
        let mut a = authority(2);
        a.update(0, &cars).unwrap();
        a.episode = u64::MAX;
        assert_eq!(a.update(1, &cars), Err(BlueFlagError::EpisodeOverflow));
        assert_eq!(a.last_tick, Some(0));
        a.episode = 0;
        // Explicitly exercise nonfinite derived travel without a speculative input patch.
        a.observations[0].travel = f64::INFINITY;
        assert_eq!(a.update(1, &cars), Err(BlueFlagError::Arithmetic));
    }

    #[test]
    fn replay_is_exact() {
        let mut a = authority(2);
        let mut b = authority(2);
        for tick in 0..2000 {
            let cars = [car(1, 190.0), car(0, 200.0)];
            assert_eq!(a.update(tick, &cars), b.update(tick, &cars));
        }
        assert_eq!(a.completed.len(), 4);
        assert_eq!(a.episode, 1);
    }

    #[test]
    fn timing_provenance_validation_and_reanchor() {
        let mut unstarted = car(0, 990.0);
        unstarted.timing_started = false;
        let mut a = authority(1);
        a.update(0, &[unstarted]).unwrap();
        let started = car(0, 10.0);
        a.update(1, &[started]).unwrap();
        assert_eq!(
            a.update(2, &[unstarted]),
            Err(BlueFlagError::TimingProvenance(0))
        );
        assert_eq!(
            a.reanchor(2, &[unstarted]),
            Err(BlueFlagError::TimingProvenance(0))
        );
        let mut b = authority(1);
        let mut bad = car(1, 200.0);
        bad.timing_started = false;
        assert_eq!(b.update(0, &[bad]), Err(BlueFlagError::TimingProvenance(0)));
        unstarted.s = 190.0;
        b.update(0, &[unstarted]).unwrap();
        assert_eq!(
            b.update(1, &[car(0, 200.0)]),
            Err(BlueFlagError::TimingProvenance(0))
        );
        b.reanchor(1, &[car(2, 200.0)]).unwrap();
        assert!(b.flags().iter().all(Option::is_none));
        let mut c = authority(1);
        unstarted.s = 1.0;
        c.update(0, &[unstarted]).unwrap();
        c.update(1, &[car(0, 0.0)]).unwrap(); // backward resync on line is permitted
    }
}

/// Stable car-indexed snapshot supplied after RaceTiming updates.
#[derive(Clone, Copy, Debug)]
pub struct BlueFlagCar {
    /// Confirmed count from `RaceTiming::timer(i).laps_completed()`.
    pub confirmed_laps: u32,
    /// Existing timing epoch state from `LapTimer::has_started()`.
    pub timing_started: bool,
    /// Canonical track coordinate in `[0, length)`.
    pub s: f64,
    /// Green, released, neither retired nor checkered.
    pub eligible: bool,
}

/// Discrete authority signal, indexed by yielding car in the output slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlueFlag {
    /// Stable index of the latched passer.
    pub passer: usize,
    /// Globally increasing authority-lifetime identity, starting at one.
    pub episode: u64,
    /// Accepted tick at issuance; unchanged on refresh.
    pub issue_tick: u64,
}

/// Invalid batches clear flags without advancing accepted observations/history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlueFlagError {
    /// Invalid geometry, distance configuration or zero car count.
    Configuration,
    /// Snapshot length differs from fixed identity count.
    Count,
    /// Tick does not exceed the last accepted tick.
    Tick,
    /// Nonfinite or noncanonical coordinate for this car.
    Coordinate(usize),
    /// Confirmed laps decreased for this car.
    LapRollback(usize),
    /// Lap increment is inconsistent with a forward S/F crossing.
    LapIncrement(usize),
    /// Inconsistent or regressed timing-epoch provenance for this car.
    TimingProvenance(usize),
    /// Geometric movement exceeds the update bound.
    Progress(usize),
    /// Nonfinite derived arithmetic or unrepresentable allocation size.
    Arithmetic,
    /// Episode allocation would repeat or overflow an identity.
    EpisodeOverflow,
}

#[derive(Clone, Copy)]
struct Observation {
    car: BlueFlagCar,
    travel: f64,
    highwater: f64,
}

#[derive(Clone, Copy)]
struct Active {
    flag: BlueFlag,
    k: i64,
    q: f64,
}

/// Race-owned detection, with fixed O(N²) completed-pair history.
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct BlueFlagAuthority {
    length: f64,
    sf: f64,
    config: BlueFlagConfig,
    last_tick: Option<u64>,
    observations: Vec<Observation>,
    active: Vec<Option<Active>>,
    flags: Vec<Option<BlueFlag>>,
    completed: Vec<Option<i64>>,
    episode: u64,
    class_pace: Vec<u8>,
    between_classes: bool,
}

impl BlueFlagAuthority {
    /// Construct for immutable track geometry and stable positive car count.
    pub fn new(
        track: &Track,
        car_count: usize,
        config: BlueFlagConfig,
    ) -> Result<Self, BlueFlagError> {
        Self::with_geometry(track.length(), track.start_finish_s(), car_count, config)
    }

    fn with_geometry(
        length: f64,
        sf: f64,
        n: usize,
        c: BlueFlagConfig,
    ) -> Result<Self, BlueFlagError> {
        if !length.is_finite()
            || length <= 0.0
            || !sf.is_finite()
            || !(0.0..length).contains(&sf)
            || n == 0
            || ![
                c.approach_m,
                c.retention_m,
                c.release_clearance_m,
                c.max_progress_m,
            ]
            .iter()
            .all(|v| v.is_finite())
            || !(0.0 < c.approach_m && c.approach_m < c.retention_m && c.retention_m < length / 2.0)
            || !(0.0 < c.release_clearance_m && c.release_clearance_m < length / 2.0)
            || !(0.0 < c.max_progress_m && c.max_progress_m < length / 2.0)
        {
            return Err(BlueFlagError::Configuration);
        }
        let pairs = n.checked_mul(n).ok_or(BlueFlagError::Arithmetic)?;
        let mut completed = Vec::new();
        completed
            .try_reserve_exact(pairs)
            .map_err(|_| BlueFlagError::Arithmetic)?;
        completed.resize(pairs, None);
        let blank = Observation {
            car: BlueFlagCar {
                confirmed_laps: 0,
                timing_started: false,
                s: 0.0,
                eligible: false,
            },
            travel: 0.0,
            highwater: 0.0,
        };
        Ok(Self {
            length,
            sf,
            config: c,
            last_tick: None,
            observations: vec![blank; n],
            active: vec![None; n],
            flags: vec![None; n],
            completed,
            episode: 0,
            class_pace: vec![0; n],
            between_classes: false,
        })
    }

    /// The pace of every car's class, higher is faster; equal for a race of one class. This
    /// authority then announces cars of the same class only or, with `between_classes`, those of a
    /// faster class only, whenever they are closing in, on any lap. A car has one flag from each,
    /// so neither hides the other.
    pub fn set_class_pace(&mut self, pace: Vec<u8>, between_classes: bool) {
        assert_eq!(pace.len(), self.class_pace.len(), "one entry per car");
        self.class_pace = pace;
        self.between_classes = between_classes;
    }

    /// Current externally visible car-indexed flags.
    pub fn flags(&self) -> &[Option<BlueFlag>] {
        &self.flags
    }

    fn clear(&mut self) {
        self.active.fill(None);
        self.flags.fill(None);
    }

    fn signed(&self, from: f64, to: f64) -> f64 {
        sim_math::signed_delta_periodic(from, to, self.length)
    }

    fn validate(
        &self,
        tick: u64,
        cars: &[BlueFlagCar],
        anchor: bool,
    ) -> Result<(Vec<Observation>, Vec<f64>), BlueFlagError> {
        if cars.len() != self.flags.len() {
            return Err(BlueFlagError::Count);
        }
        if self.last_tick.is_some_and(|last| tick <= last) {
            return Err(BlueFlagError::Tick);
        }
        let mut observations = Vec::with_capacity(cars.len());
        let mut deltas = Vec::with_capacity(cars.len());
        for (i, &car) in cars.iter().enumerate() {
            if !car.s.is_finite() || !(0.0..self.length).contains(&car.s) {
                return Err(BlueFlagError::Coordinate(i));
            }
            let prev = self.observations[i];
            if self.last_tick.is_some() && car.confirmed_laps < prev.car.confirmed_laps {
                return Err(BlueFlagError::LapRollback(i));
            }
            if (!car.timing_started && car.confirmed_laps > 0)
                || (self.last_tick.is_some() && prev.car.timing_started && !car.timing_started)
            {
                return Err(BlueFlagError::TimingProvenance(i));
            }
            let (delta, travel, highwater) = if anchor || self.last_tick.is_none() {
                (0.0, 0.0, 0.0)
            } else {
                let delta = self.signed(prev.car.s, car.s);
                if delta.abs() > self.config.max_progress_m {
                    return Err(BlueFlagError::Progress(i));
                }
                let increment = car.confirmed_laps - prev.car.confirmed_laps;
                let rel = self.signed(self.sf, prev.car.s);
                let forward = line_crossing(rel, delta) == LapCrossing::Forward;
                if !prev.car.timing_started
                    && car.timing_started
                    && (car.confirmed_laps != 0
                        || prev.car.confirmed_laps != 0
                        || !(self.signed(self.sf, car.s).abs() <= 1e-6 || forward))
                {
                    return Err(BlueFlagError::TimingProvenance(i));
                }
                if increment > 1 || (increment == 1 && !forward) {
                    return Err(BlueFlagError::LapIncrement(i));
                }
                let travel = prev.travel + delta;
                (delta, travel, prev.highwater.max(travel))
            };
            if !delta.is_finite() || !travel.is_finite() || !highwater.is_finite() {
                return Err(BlueFlagError::Arithmetic);
            }
            observations.push(Observation {
                car,
                travel,
                highwater,
            });
            deltas.push(delta);
        }
        Ok((observations, deltas))
    }

    /// Reconcile a discontinuity explicitly; preserve suppression and episode IDs.
    pub fn reanchor(&mut self, tick: u64, cars: &[BlueFlagCar]) -> Result<(), BlueFlagError> {
        let result = self.validate(tick, cars, true);
        self.clear();
        let (observations, _) = result?;
        self.observations = observations;
        self.last_tick = Some(tick);
        Ok(())
    }

    /// Validate an atomic batch, then refresh, complete, cancel or issue flags.
    /// First update anchors only. Every error immediately clears active flags.
    pub fn update(
        &mut self,
        tick: u64,
        cars: &[BlueFlagCar],
    ) -> Result<&[Option<BlueFlag>], BlueFlagError> {
        match self.advance(tick, cars) {
            Ok(()) => Ok(&self.flags),
            Err(error) => {
                self.clear();
                Err(error)
            }
        }
    }

    fn advance(&mut self, tick: u64, cars: &[BlueFlagCar]) -> Result<(), BlueFlagError> {
        let (observations, deltas) = self.validate(tick, cars, false)?;
        if self.last_tick.is_none() {
            self.observations = observations;
            self.last_tick = Some(tick);
            return Ok(());
        }
        let n = cars.len();
        let mut active = self.active.clone();
        let mut completed = self.completed.clone();
        let mut episode = self.episode;
        for y in 0..n {
            if let Some(mut a) = active[y] {
                let p = a.flag.passer;
                if !cars[p].eligible || !cars[y].eligible || deltas[p] < 0.0 || deltas[y] < 0.0 {
                    active[y] = None;
                    continue;
                }
                a.q += deltas[p] - deltas[y];
                if !a.q.is_finite() {
                    return Err(BlueFlagError::Arithmetic);
                }
                if a.q >= self.config.release_clearance_m {
                    let slot = &mut completed[p * n + y];
                    *slot = Some(slot.map_or(a.k, |old| old.max(a.k)));
                    active[y] = None;
                } else if a.q < -self.config.retention_m {
                    active[y] = None;
                } else {
                    active[y] = Some(a);
                }
                continue;
            }
            let ready = |i: usize| {
                cars[i].eligible
                    && cars[i].timing_started
                    && observations[i].travel >= observations[i].highwater
            };
            if !ready(y) {
                continue;
            }
            let ry = sim_math::wrap_periodic(cars[y].s - self.sf, self.length);
            let mut best: Option<(usize, f64, i64)> = None;
            for p in 0..n {
                if p == y || !ready(p) {
                    continue;
                }
                let gap = sim_math::wrap_periodic(cars[y].s - cars[p].s, self.length);
                if gap <= 0.0 || gap > self.config.approach_m {
                    continue;
                }
                let rp = sim_math::wrap_periodic(cars[p].s - self.sf, self.length);
                let k = i64::from(cars[p].confirmed_laps) - i64::from(cars[y].confirmed_laps)
                    + i64::from(rp > ry);
                match self.class_pace[p].cmp(&self.class_pace[y]) {
                    // The classes meet lap after lap: every approach counts, whoever is ahead.
                    std::cmp::Ordering::Greater
                        if self.between_classes && deltas[p] > deltas[y] => {}
                    std::cmp::Ordering::Equal
                        if !self.between_classes
                            && k >= 1
                            && completed[p * n + y].is_none_or(|old| k > old) => {}
                    _ => continue,
                }
                if best.is_none_or(|(_, old_gap, _)| gap < old_gap) {
                    best = Some((p, gap, k));
                }
            }
            if let Some((passer, gap, k)) = best {
                episode = episode
                    .checked_add(1)
                    .ok_or(BlueFlagError::EpisodeOverflow)?;
                active[y] = Some(Active {
                    flag: BlueFlag {
                        passer,
                        episode,
                        issue_tick: tick,
                    },
                    k,
                    q: -gap,
                });
            }
        }
        self.observations = observations;
        self.active = active;
        self.completed = completed;
        self.episode = episode;
        self.last_tick = Some(tick);
        for (flag, active) in self.flags.iter_mut().zip(&self.active) {
            *flag = active.map(|a| a.flag);
        }
        Ok(())
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
