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
fn a_dry_race_moves_only_tyre_management() {
    for class in [RaceClass::Gt3, RaceClass::Road, RaceClass::Mixed] {
        let off = by_person(&lineup(&resolved(class, false, false, false)));
        let on = by_person(&lineup(&resolved(class, false, true, false)));
        for (pool, model) in &on {
            // Mixed classes may share the people out differently; Road manners differ by class.
            let Some(before) = off.get(pool) else {
                continue;
            };
            if class == RaceClass::Mixed && model.error_rate != before.error_rate {
                continue;
            }
            let mut expected = *before;
            expected.tyre_management = model.tyre_management;
            assert_eq!(*model, expected, "{class:?} person {pool}");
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
