use sim_core::DriverModel;
use sim_session::personas;

// Test the calculations while production entry points are being developed separately.
#[path = "../src/abilities.rs"]
mod abilities;

use abilities::Ability::{Qualifying, Rain, Starts, Tyres};
use abilities::{
    apply_attack, apply_race, assignment, grid_bonus, start_reaction, tyre_specialist,
};

#[test]
fn abilities_are_balanced_across_the_fixed_roster() {
    // Pool indices use the country order of the roster in personas.rs.
    let countries = [
        [0, 1, 2, 53],
        [3, 4, 5, 6],
        [7, 8, 9, 10],
        [11, 12, 13, 14],
        [15, 16, 17, 18],
        [19, 20, 21, 22],
        [23, 24, 25, 54],
        [26, 27, 28, 55],
        [29, 30, 31, 56],
        [32, 33, 34, 57],
        [35, 36, 37, 58],
        [38, 39, 40, 59],
        [41, 42, 43, 60],
        [44, 45, 46, 61],
        [47, 48, 49, 62],
        [50, 51, 52, 63],
    ];
    assert_eq!(
        [Rain as u8, Qualifying as u8, Starts as u8, Tyres as u8],
        [0, 1, 2, 3]
    );
    let mut seen = [false; personas::PEOPLE];
    for country in countries {
        let mut strengths = [0; 4];
        let mut weaknesses = [0; 4];
        for pool in country {
            assert!(!seen[pool], "duplicate pool {pool}");
            seen[pool] = true;
            let (strong, weak) = assignment(pool).unwrap();
            assert_ne!(strong, weak, "pool {pool}");
            strengths[strong as usize] += 1;
            weaknesses[weak as usize] += 1;
            assert_eq!(tyre_specialist(pool), strong == Tyres);
            let kind = &personas::TYPES[personas::ASSIGNMENT[pool] as usize];
            if kind.key == "tyre_whisperer" {
                assert_ne!(weak, Tyres, "pool {pool}");
            }
        }
        assert_eq!(strengths, [1; 4], "{country:?}");
        assert_eq!(weaknesses, [1; 4], "{country:?}");
    }
    assert_eq!(seen, [true; personas::PEOPLE]);
}

#[test]
fn rain_abilities_change_only_the_wet_race_model() {
    let model = DriverModel {
        error_rate: 0.10,
        ..DriverModel::balanced()
    };
    assert_eq!(apply_race(model, 4, false), model);
    assert_eq!(apply_race(model, 5, false), model);
    for (pool, wet_skill, skill, error) in [(4, 0.90, 0.62, 0.06), (5, 0.20, 0.38, 0.13)] {
        let mut result = apply_race(model, pool, true);
        assert_eq!(result.wet_skill, wet_skill);
        assert!((result.error_rate - error).abs() < 1e-12);
        result.error_rate = model.error_rate;
        assert_eq!(
            result,
            DriverModel {
                wet_skill,
                braking_skill: skill,
                cornering_skill: skill,
                ..model
            }
        );
    }

    let ordinary = DriverModel {
        wet_skill: 0.75,
        ..model
    };
    assert_eq!(
        apply_race(ordinary, 13, true),
        DriverModel {
            braking_skill: 0.575,
            cornering_skill: 0.575,
            error_rate: 0.10 * 0.75,
            ..ordinary
        }
    );
    assert_eq!(apply_race(model, 13, true), model);
}

#[test]
fn qualifying_abilities_are_applied_to_the_attack_and_grid_separately() {
    let model = DriverModel::balanced();
    for (pool, factor, bonus) in [(8, 0.58, 0.03), (9, 0.42, -0.03), (4, 0.5, 0.0)] {
        assert_eq!(apply_race(model, pool, false), model);
        assert_eq!(grid_bonus(pool), bonus);
        assert_eq!(
            apply_attack(model, pool),
            DriverModel {
                braking_skill: factor,
                ..model
            }
        );
    }
    assert_eq!(
        apply_attack(
            DriverModel {
                braking_skill: 0.96,
                ..model
            },
            8
        )
        .braking_skill,
        1.0
    );
    assert_eq!(
        apply_attack(
            DriverModel {
                braking_skill: 0.04,
                ..model
            },
            9
        )
        .braking_skill,
        0.0
    );
}

#[test]
fn start_abilities_use_pool_order_and_preserve_the_race_reaction_time() {
    let model = DriverModel {
        reaction_time: 0.27,
        ..DriverModel::balanced()
    };
    let strong = start_reaction(&model, 63);
    let weak = start_reaction(&model, 0);
    assert_eq!(strong, 0.18);
    assert_eq!(weak, 0.30);
    assert!((weak - strong) >= 0.12);
    assert!((start_reaction(&model, 5) - 0.1523809523809524).abs() < 1e-12);
    assert!((start_reaction(&model, 62) - 0.3492063492063492).abs() < 1e-12);
    assert_eq!(start_reaction(&model, 6), model.reaction_time);
    assert_eq!(
        apply_race(model, 4, false).reaction_time,
        model.reaction_time
    );
    assert_eq!(
        apply_race(model, 5, false).reaction_time,
        model.reaction_time
    );
}

#[test]
fn tyre_abilities_change_only_management_in_a_dry_race() {
    let model = DriverModel::balanced();
    for (pool, management) in [(6, 0.65), (3, 0.35), (4, 0.50)] {
        assert_eq!(
            apply_race(model, pool, false),
            DriverModel {
                tyre_management: management,
                ..model
            }
        );
    }
    let high = DriverModel {
        tyre_management: 0.95,
        ..model
    };
    let low = DriverModel {
        tyre_management: 0.05,
        ..model
    };
    assert_eq!(apply_race(high, 6, false).tyre_management, 1.0);
    assert_eq!(apply_race(low, 3, false).tyre_management, 0.0);
    assert_eq!(apply_race(high, 4, false), high);
    assert!(!tyre_specialist(4));
}

#[test]
fn abilities_produce_valid_models_repeatably() {
    let high = DriverModel {
        braking_skill: 0.98,
        cornering_skill: 0.97,
        ..DriverModel::balanced()
    };
    let low = DriverModel {
        braking_skill: 0.01,
        cornering_skill: 0.02,
        ..high
    };
    let strong = apply_race(high, 4, true);
    let weak = apply_race(low, 5, true);
    assert_eq!((strong.braking_skill, strong.cornering_skill), (1.0, 1.0));
    assert_eq!((weak.braking_skill, weak.cornering_skill), (0.0, 0.0));
    assert_eq!(strong.error_rate, 0.20);
    assert_eq!(weak.error_rate, 0.20);
    for (pool, model) in personas::people().into_iter().enumerate() {
        for rain in [false, true] {
            let adjusted = apply_race(model, pool, rain);
            adjusted.validate().unwrap();
            assert_eq!(adjusted, apply_race(model, pool, rain));
        }
        apply_attack(model, pool).validate().unwrap();
        assert!((0.15..=0.35).contains(&start_reaction(&model, pool)));
    }
}

#[test]
fn abilities_are_neutral_for_an_unknown_pool() {
    let model = DriverModel::balanced();
    for pool in [personas::PEOPLE, usize::MAX] {
        assert_eq!(assignment(pool), None);
        assert!(!tyre_specialist(pool));
        assert_eq!(apply_race(model, pool, true), model);
        assert_eq!(apply_race(model, pool, false), model);
        assert_eq!(apply_attack(model, pool), model);
        assert_eq!(start_reaction(&model, pool), model.reaction_time);
        assert_eq!(grid_bonus(pool), 0.0);
    }
}
