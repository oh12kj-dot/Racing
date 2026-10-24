//! Orchestration wiring of Stage C: the `WiringV5` authority orchestration of the v7
//! fixtures (`blue_flag_b2/wiring_v5.rs`) for a race that starts on the grid
//! (see `identity::WIRING`).
//!
//! `sim-core` does not know the `sim-race` authority; this layer reads the World's cars,
//! advances `RaceTiming` and `BlueFlagAuthority` on the shared decision clock and
//! translates the authority's flags into `BlueFlagSignal`s for `World::set_blue_flags`.

use super::identity as id;
use sim_core::{BlueFlagSignal, World};
use sim_race::{
    BlueFlagAuthority, BlueFlagCar, BlueFlagConfig, BlueFlagError, RaceControl, RaceState,
    RaceTiming,
};

/// Largest per-tick movement `RaceTiming` accepts before it resynchronises [m].
const TIMING_MAX_DS_M: f64 = 5.0;

pub const BLUE_FLAG_CONFIG: BlueFlagConfig = BlueFlagConfig {
    approach_m: id::APPROACH_M,
    retention_m: id::RETENTION_M,
    release_clearance_m: id::RELEASE_CLEARANCE_M,
    max_progress_m: id::MAX_PROGRESS_M,
};

pub struct StageCWiring {
    timing: RaceTiming,
    authority: BlueFlagAuthority,
    /// Authority errors seen so far (each clears the batch for that tick).
    pub errors: Vec<(u64, BlueFlagError)>,
}

impl StageCWiring {
    pub fn new(world: &World) -> Result<StageCWiring, BlueFlagError> {
        let n = world.vehicles().len();
        Ok(StageCWiring {
            timing: RaceTiming::new(world.track(), n),
            authority: BlueFlagAuthority::new(world.track(), n, BLUE_FLAG_CONFIG)?,
            errors: Vec::new(),
        })
    }

    /// Confirmed laps of `car` from the race timing.
    pub fn laps(&self, car: usize) -> u32 {
        self.timing.timer(car).laps_completed()
    }

    /// One decision tick (`world.sim_tick()` is the authority clock). The batch has one
    /// entry per car and carries `valid_tick == tick`.
    pub fn signals(&mut self, world: &World, rc: &RaceControl) -> Vec<Option<BlueFlagSignal>> {
        let tick = world.sim_tick();
        for (i, entry) in world.vehicles().iter().enumerate() {
            self.timing
                .update(i, world.track(), entry.coord.s, tick, TIMING_MAX_DS_M);
        }
        let green = rc.state() == RaceState::Green;
        let cars: Vec<BlueFlagCar> = world
            .vehicles()
            .iter()
            .enumerate()
            .map(|(i, entry)| BlueFlagCar {
                confirmed_laps: self.laps(i),
                timing_started: self.timing.timer(i).has_started(),
                s: entry.coord.s,
                // Green, released, neither retired nor checkered.
                eligible: green && !rc.is_held(i),
            })
            .collect();
        let result = if tick == 1 {
            // Reconcile the initial physical projection explicitly, as the v7 wiring does.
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
