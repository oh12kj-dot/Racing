//! World-level engagement log (Phase 5, ADR-0009).
//!
//! Each driver holds its own [`EngagementBelief`], built only from its own delayed
//! perception. The log is **derived** from those read-only beliefs when asked for
//! (the World stores nothing and keeps no reference), for telemetry and the future
//! Director. It is never fed back to any driver, so one driver's intent cannot leak
//! to the other.

use crate::world::{VehicleId, World};
use sim_driver::EngagementBelief;

/// One driver's belief at the logged tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngagementLogEntry {
    /// The believing car.
    pub car: VehicleId,
    /// Its belief (role, opponent, phase, ...).
    pub belief: EngagementBelief,
}

/// All current engagement beliefs of the world, in [`VehicleId`] order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngagementLog {
    /// Simulation tick the log was derived at.
    pub sim_tick: u64,
    /// One entry per car that holds a belief.
    pub entries: Vec<EngagementLogEntry>,
}

impl EngagementLog {
    /// Derives the log from the drivers' read-only beliefs.
    pub fn derive(world: &World) -> EngagementLog {
        let entries = (0..world.vehicles().len())
            .filter_map(|i| {
                let car = VehicleId(i);
                world
                    .driver(car)
                    .and_then(|d| d.engagement())
                    .map(|belief| EngagementLogEntry { car, belief })
            })
            .collect();
        EngagementLog {
            sim_tick: world.sim_tick(),
            entries,
        }
    }

    /// The belief of `car`, if it holds one.
    pub fn belief_of(&self, car: VehicleId) -> Option<&EngagementBelief> {
        self.entries
            .iter()
            .find(|e| e.car == car)
            .map(|e| &e.belief)
    }
}
