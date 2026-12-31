//! Fixed driver specialties and their adjustments at each session entry point.

use crate::personas::PEOPLE;
use sim_core::DriverModel;

/// Stable ability identifiers. Append new IDs without changing existing values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Ability {
    Rain = 0,
    Qualifying = 1,
    Starts = 2,
    Tyres = 3,
}

use Ability::{Qualifying, Rain, Starts, Tyres};

/// Each person's strong and weak ability, indexed by roster pool number.
#[rustfmt::skip]
const ASSIGNMENT: [(Ability, Ability); PEOPLE] = [
    (Tyres, Starts), (Rain, Tyres), (Qualifying, Rain), // JPN
    (Qualifying, Tyres), (Rain, Starts), (Starts, Rain), (Tyres, Qualifying), // USA
    (Starts, Tyres), (Qualifying, Starts), (Rain, Qualifying), (Tyres, Rain), // DEU
    (Rain, Tyres), (Qualifying, Starts), (Starts, Qualifying), (Tyres, Rain), // FRA
    (Tyres, Starts), (Qualifying, Tyres), (Rain, Qualifying), (Starts, Rain), // ITA
    (Rain, Starts), (Qualifying, Rain), (Starts, Tyres), (Tyres, Qualifying), // ESP
    (Qualifying, Rain), (Starts, Tyres), (Tyres, Starts), // NOR
    (Tyres, Rain), (Starts, Qualifying), (Qualifying, Tyres), // SWE
    (Rain, Tyres), (Tyres, Qualifying), (Qualifying, Starts), // DNK
    (Starts, Tyres), (Tyres, Qualifying), (Qualifying, Rain), // FIN
    (Rain, Qualifying), (Qualifying, Tyres), (Tyres, Starts), // NLD
    (Tyres, Rain), (Qualifying, Starts), (Starts, Qualifying), // POL
    (Rain, Qualifying), (Qualifying, Tyres), (Tyres, Starts), // POR
    (Qualifying, Rain), (Rain, Starts), (Starts, Tyres), // KOR
    (Starts, Qualifying), (Tyres, Rain), (Rain, Tyres), // IND
    (Tyres, Starts), (Qualifying, Rain), (Rain, Tyres), // IRL
    (Starts, Qualifying), (Rain, Qualifying), (Rain, Starts), (Starts, Rain), // JPN NOR SWE DNK
    (Rain, Starts), (Starts, Rain), (Rain, Tyres), (Starts, Rain), // FIN NLD POL POR
    (Tyres, Qualifying), (Qualifying, Starts), (Starts, Qualifying), // KOR IND IRL
];

pub(crate) fn assignment(pool: usize) -> Option<(Ability, Ability)> {
    ASSIGNMENT.get(pool).copied()
}

/// Separate opt-in for the planned load reduction. A high tyre-management value
/// alone does not establish eligibility.
pub(crate) fn tyre_specialist(pool: usize) -> bool {
    matches!(assignment(pool), Some((Tyres, _)))
}

/// Adjust a decision model after applying the existing race and class modifiers.
pub(crate) fn apply_race(mut model: DriverModel, pool: usize, rain: bool) -> DriverModel {
    let Some((strong, weak)) = assignment(pool) else {
        return model;
    };

    if rain {
        if strong == Rain {
            model.wet_skill = 0.90;
        } else if weak == Rain {
            model.wet_skill = 0.20;
        }
        let wet_delta = model.wet_skill - 0.5;
        let slope = if wet_delta >= 0.0 { 0.30 } else { 0.40 };
        let drive_delta = (slope * wet_delta).clamp(-0.12, 0.12);
        model.braking_skill = (model.braking_skill + drive_delta).clamp(0.0, 1.0);
        model.cornering_skill = (model.cornering_skill + drive_delta).clamp(0.0, 1.0);
        model.error_rate = (model.error_rate * (1.0 - wet_delta)).clamp(0.0, 0.20);
    }

    if strong == Tyres {
        model.tyre_management = (model.tyre_management + 0.15).min(1.0);
    } else if weak == Tyres {
        model.tyre_management = (model.tyre_management - 0.15).max(0.0);
    }
    model
}

/// Adjust the copy used for a formal qualifying attack.
pub(crate) fn apply_attack(mut model: DriverModel, pool: usize) -> DriverModel {
    match assignment(pool) {
        Some((Qualifying, _)) => model.braking_skill = (model.braking_skill + 0.08).min(1.0),
        Some((_, Qualifying)) => model.braking_skill = (model.braking_skill - 0.08).max(0.0),
        _ => {}
    }
    model
}

/// Initial green-light release delay in seconds. The in-race model is read only.
pub(crate) fn start_reaction(model: &DriverModel, pool: usize) -> f64 {
    match assignment(pool) {
        Some((Starts, _)) => 0.15 + 0.03 * pool as f64 / (PEOPLE - 1) as f64,
        Some((_, Starts)) => 0.30 + 0.05 * pool as f64 / (PEOPLE - 1) as f64,
        _ => model.reaction_time,
    }
}

/// Add to the draw score only when there is no formal qualifying session.
pub(crate) fn grid_bonus(pool: usize) -> f64 {
    match assignment(pool) {
        Some((Qualifying, _)) => 0.03,
        Some((_, Qualifying)) => -0.03,
        _ => 0.0,
    }
}
