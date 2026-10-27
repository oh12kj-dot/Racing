//! Orchestration wiring of the B2 blue-flag fixtures (TASK-4-8): timing plus authority, with
//! one addition: the fixture may have
//! more cars than the World holds on a given tick, because a hazard car is spawned when a
//! machine event happens. The authority has a fixed car count, so the cars that do not
//! exist yet and the hazard cars themselves are reported to it as **ineligible ghosts**
//! (constant station, zero laps): the authority never uses an ineligible car as a passer
//! or a yielder, and a hazard car is not a race participant. The batch handed to the World
//! has one entry per car the World holds.

use sim_core::{BlueFlagSignal, World};
use sim_race::{BlueFlagAuthority, BlueFlagCar, BlueFlagConfig, BlueFlagError, RaceTiming};

/// Production authority values (engineering choices, not tuned).
pub const PRODUCTION_BLUE_FLAG_CONFIG: BlueFlagConfig = BlueFlagConfig {
    approach_m: 300.0,
    retention_m: 400.0,
    release_clearance_m: 20.0,
    max_progress_m: 100.0,
};

/// Largest per-tick movement `RaceTiming` accepts before it resynchronises [m].
const TIMING_MAX_DS_M: f64 = 5.0;

pub struct WiringV5 {
    /// Laps each race car is credited with at the start; cars at or beyond its length are
    /// ghosts.
    start_laps: Vec<u32>,
    /// Number of identities the authority tracks (race cars plus the hazard).
    total: usize,
    timing: RaceTiming,
    authority: BlueFlagAuthority,
    /// Authority errors seen so far (each clears the batch for that tick).
    pub errors: Vec<(u64, BlueFlagError)>,
}

impl WiringV5 {
    /// `start_laps[i]` is the lap credit of race car `i`; `total` is the number of
    /// identities (race cars plus hazard cars that may appear), `total >= start_laps.len()`.
    pub fn new(
        world: &World,
        start_laps: Vec<u32>,
        total: usize,
    ) -> Result<WiringV5, BlueFlagError> {
        assert!(total >= start_laps.len() && total >= world.vehicles().len());
        Ok(WiringV5 {
            start_laps,
            total,
            timing: RaceTiming::new(world.track(), total),
            authority: BlueFlagAuthority::new(world.track(), total, PRODUCTION_BLUE_FLAG_CONFIG)?,
            errors: Vec::new(),
        })
    }

    /// Confirmed laps of race car `car`: the credited start laps plus the timing count.
    pub fn laps(&self, car: usize) -> u32 {
        self.start_laps.get(car).copied().unwrap_or(0) + self.timing.timer(car).laps_completed()
    }

    fn is_race_car(&self, i: usize) -> bool {
        i < self.start_laps.len()
    }

    /// One decision tick (`world.sim_tick()` is the authority clock). The batch has one
    /// entry per car the World holds and carries `valid_tick == tick`.
    pub fn signals(&mut self, world: &World) -> Vec<Option<BlueFlagSignal>> {
        let tick = world.sim_tick();
        let held = world.vehicles().len();
        for (i, entry) in world.vehicles().iter().enumerate() {
            if self.is_race_car(i) {
                self.timing
                    .update(i, world.track(), entry.coord.s, tick, TIMING_MAX_DS_M);
            }
        }
        let cars: Vec<BlueFlagCar> = (0..self.total)
            .map(|i| match world.vehicles().get(i) {
                Some(entry) if self.is_race_car(i) => BlueFlagCar {
                    confirmed_laps: self.laps(i),
                    // The fixtures start mid-race: every timing epoch has started.
                    timing_started: true,
                    s: entry.coord.s,
                    eligible: true,
                },
                _ => BlueFlagCar {
                    confirmed_laps: 0,
                    timing_started: true,
                    s: 0.0,
                    eligible: false,
                },
            })
            .collect();
        let result = if tick == 1 {
            // Reconcile the initial physical projection (a few 1e-10 m backward for the
            // held car) explicitly, as the B1 transport test does.
            self.authority.reanchor(tick, &cars)
        } else {
            self.authority.update(tick, &cars).map(|_| ())
        };
        if let Err(e) = result {
            self.errors.push((tick, e));
        }
        self.authority
            .flags()
            .iter()
            .take(held)
            .map(|flag| {
                flag.map(|f| BlueFlagSignal {
                    passer: u32::try_from(f.passer).expect("passer index fits u32"),
                    episode: f.episode,
                    issue_tick: f.issue_tick,
                    valid_tick: tick,
                })
            })
            .collect()
    }
}
