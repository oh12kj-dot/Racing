//! Driver abilities at the session's entry points: what the screen lists is what the cars drive,
//! and each ability reaches only its own occasion.

use sim_core::{DriverModel, VehicleId};
use sim_session::race_setup::{self, MixPair, RaceClass, RaceSetup, Resolved};
use sim_session::{persona_lineup, Pb2Config, RaceSession, Seat};
use std::collections::BTreeMap;

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const GT: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const FORMULA: &str = include_str!("../../../assets/vehicles/formula_x.spec.json");
const ROSTER: u64 = 31;
const SEED: u64 = 0x6C0A_0051;

fn resolved(class: RaceClass, rain: bool, abilities: bool, qualifying: bool) -> Resolved {
    let mut setup = RaceSetup {
        class,
        mix: MixPair::Gt3Road,
        abilities,
        qualifying,
        ..RaceSetup::default()
    };
    setup.conditions.rain = rain;
    let mut race = race_setup::resolve(&setup, SEED).expect("a race that can be run");
    race.config.personas = Some(ROSTER);
    race
}

fn lineup(race: &Resolved) -> Vec<Seat> {
    persona_lineup(&race.config, Some(race), SEED).expect("personas are on")
}

fn by_person(seats: &[Seat]) -> BTreeMap<usize, DriverModel> {
    seats.iter().map(|s| (s.pool, s.model)).collect()
}

#[test]
fn every_class_drives_the_listed_abilities() {
    for class in [
        RaceClass::Gt3,
        RaceClass::Formula,
        RaceClass::Road,
        RaceClass::Mixed,
    ] {
        for rain in [false, true] {
            let race = resolved(class, rain, true, false);
            let spec = if class == RaceClass::Formula {
                FORMULA
            } else {
                GT
            };
            let session = RaceSession::new_from_resolved(TRACK, spec, PIT, SEED, &race)
                .expect("the race builds");
            for (car, seat) in lineup(&race).iter().enumerate() {
                let driver = session.world().driver(VehicleId(car)).expect("a driver");
                assert_eq!(
                    *driver.model(),
                    seat.model,
                    "{class:?} rain {rain} car {car}"
                );
            }
        }
    }
}

#[test]
fn a_dry_race_leaves_the_driving_alone() {
    for class in [RaceClass::Gt3, RaceClass::Formula, RaceClass::Road] {
        let off = by_person(&lineup(&resolved(class, false, false, false)));
        let on = by_person(&lineup(&resolved(class, false, true, false)));
        assert_eq!(off, on, "{class:?}");
    }
}

/// Each car's tyre wear coefficient by the person in it.
fn wear_by_person(race: &Resolved) -> BTreeMap<usize, f64> {
    let spec = if race.class == RaceClass::Formula {
        FORMULA
    } else {
        GT
    };
    let session = RaceSession::new_from_resolved(TRACK, spec, PIT, SEED, race).expect("builds");
    lineup(race)
        .iter()
        .zip(session.world().vehicles())
        .map(|(seat, e)| {
            let tyre = e.vehicle.compound().expect("tyres are on");
            (seat.pool, tyre.k_wear_per_j)
        })
        .collect()
}

#[test]
fn the_tyre_ability_reaches_the_cars_tyres() {
    for class in [RaceClass::Gt3, RaceClass::Formula, RaceClass::Road] {
        for strategy in [false, true] {
            if strategy && class == RaceClass::Road {
                continue;
            }
            let race = |abilities| {
                let mut setup = RaceSetup {
                    class,
                    abilities,
                    strategy_v2: strategy,
                    qualifying: true,
                    ..RaceSetup::default()
                };
                setup.laps = if strategy { 8 } else { 5 };
                let mut race = race_setup::resolve(&setup, SEED).expect("resolves");
                race.config.personas = Some(ROSTER);
                race
            };
            let (off, on) = (wear_by_person(&race(false)), wear_by_person(&race(true)));
            let mut changed = [0, 0];
            for (pool, k) in &on {
                let ratio = k / off[pool];
                if (ratio - 0.85).abs() < 1e-9 {
                    changed[0] += 1;
                } else if (ratio - 1.15).abs() < 1e-9 {
                    changed[1] += 1;
                } else {
                    assert_eq!(*k, off[pool], "{class:?} person {pool}");
                }
            }
            assert!(changed[0] > 0 && changed[1] > 0, "{class:?} {changed:?}");
        }
    }
}

#[test]
fn a_formal_qualifying_session_keeps_the_cars_and_their_drivers() {
    let off = lineup(&resolved(RaceClass::Gt3, false, false, true));
    let on = lineup(&resolved(RaceClass::Gt3, false, true, true));
    let people = |seats: &[Seat]| seats.iter().map(|s| s.pool).collect::<Vec<_>>();
    assert_eq!(people(&off), people(&on));
}

#[test]
fn without_a_session_the_draw_keeps_the_same_people() {
    let off = lineup(&resolved(RaceClass::Gt3, false, false, false));
    let on = lineup(&resolved(RaceClass::Gt3, false, true, false));
    let people = |seats: &[Seat]| {
        let mut v = seats.iter().map(|s| s.pool).collect::<Vec<_>>();
        v.sort_unstable();
        v
    };
    assert_eq!(people(&off), people(&on));
}

#[test]
fn abilities_without_personas_change_nothing() {
    let run = |abilities: bool| {
        let config = Pb2Config {
            abilities,
            ..Pb2Config::app_gt3(true, 5).with_desktop_pits()
        };
        let mut race = RaceSession::new_with_config(
            TRACK,
            GT,
            PIT,
            SEED,
            sim_session::StrategyArm::All,
            &config,
        )
        .expect("the race builds");
        race.step(600);
        format!("{:?}", race.car_status())
    };
    assert_eq!(run(false), run(true));
}
