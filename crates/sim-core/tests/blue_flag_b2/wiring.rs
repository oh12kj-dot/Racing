//! Orchestration wiring for the B2 blue-flag fixtures (TASK-4-8).
//!
//! `sim-core` does not know the `sim-race` authority; this layer reads the World's
//! cars, advances `RaceTiming` and `BlueFlagAuthority` on the shared decision clock and
//! translates the authority's flags into `BlueFlagSignal`s for `World::set_blue_flags`.
//! The production authority values are fixed here as a named constant, before any
//! closed-loop run (`docs/phase-4-blue-flag-b2-hybrid.md`, "Production authority
//! values").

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

/// Timing plus authority for one World.
pub struct Wiring {
    /// Laps each car is credited with at the start of the fixture (a mid-race start).
    start_laps: Vec<u32>,
    timing: RaceTiming,
    authority: BlueFlagAuthority,
    /// Authority errors seen so far (each clears the batch for that tick).
    pub errors: Vec<(u64, BlueFlagError)>,
}

impl Wiring {
    /// `start_laps[i]` is the lap count car `i` is credited with at the start of the
    /// fixture, with its timing epoch already started: the fixtures begin mid-race,
    /// so a lapping situation does not need a hundred simulated seconds of laps first.
    pub fn new(world: &World, start_laps: Vec<u32>) -> Result<Wiring, BlueFlagError> {
        let n = world.vehicles().len();
        assert_eq!(start_laps.len(), n);
        Ok(Wiring {
            start_laps,
            timing: RaceTiming::new(world.track(), n),
            authority: BlueFlagAuthority::new(world.track(), n, PRODUCTION_BLUE_FLAG_CONFIG)?,
            errors: Vec::new(),
        })
    }

    /// Confirmed laps of `car`: the credited start laps plus the timing count.
    pub fn laps(&self, car: usize) -> u32 {
        self.start_laps[car] + self.timing.timer(car).laps_completed()
    }

    /// One decision tick (`world.sim_tick()` is the authority clock). The batch is
    /// indexed by the yielding car and carries `valid_tick == tick`.
    pub fn signals(&mut self, world: &World) -> Vec<Option<BlueFlagSignal>> {
        let tick = world.sim_tick();
        for (i, entry) in world.vehicles().iter().enumerate() {
            self.timing
                .update(i, world.track(), entry.coord.s, tick, TIMING_MAX_DS_M);
        }
        let cars: Vec<BlueFlagCar> = world
            .vehicles()
            .iter()
            .enumerate()
            .map(|(i, entry)| BlueFlagCar {
                confirmed_laps: self.laps(i),
                // The fixtures start mid-race: every timing epoch has started.
                timing_started: true,
                s: entry.coord.s,
                eligible: true,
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
