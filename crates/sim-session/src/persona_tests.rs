use super::*;
use race_setup::{resolve, RaceClass, RaceSetup};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const GT3: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const FORMULA: &str = include_str!("../../../assets/vehicles/formula_x.spec.json");

fn models_of(s: &RaceSession) -> Vec<DriverModel> {
    (0..s.world().vehicles().len())
        .map(|i| s.world().driver(VehicleId(i)).unwrap().model().clone())
        .collect()
}

fn of_seats(seats: Vec<Seat>) -> Vec<DriverModel> {
    seats.into_iter().map(|s| s.model).collect()
}

#[test]
fn equal_seeds_are_the_usual_qualifying_of_the_drawn_people() {
    let people = personas::people();
    for seed in [1, 42, 1_812_594_824] {
        let drawn: Vec<DriverModel> = personas::draw(seed)
            .iter()
            .map(|&p| people[p].clone())
            .collect();
        let usual = seeded_field(&Rng::from_seed(seed), drawn);
        let seated: Vec<DriverModel> = personas::seated(CARS, seed, seed, true)
            .into_iter()
            .map(|(_, m)| m)
            .collect();
        assert_eq!(seated, usual, "seed {seed}");
    }
}

#[test]
fn a_roster_seed_keeps_people_in_their_cars_while_form_follows_the_race() {
    let (a, b) = (
        personas::seated(CARS, 7, 99, true),
        personas::seated(CARS, 8, 99, true),
    );
    let who = |v: &[(usize, DriverModel)]| v.iter().map(|d| d.0).collect::<Vec<_>>();
    assert_eq!(who(&a), who(&b));
    assert!(a.iter().zip(&b).any(|(x, y)| x.1 != y.1));
}

#[test]
fn personas_off_has_no_lineup() {
    assert_eq!(persona_lineup(&Pb2Config::app(false, 5), None, 1), None);
}

#[test]
fn the_lineup_is_what_the_cars_of_a_preset_race_are_given() {
    for (mut config, spec) in [
        (Pb2Config::app(false, 5).with_desktop_pits(), FORMULA),
        (Pb2Config::app_gt3(true, 5).with_desktop_pits(), GT3),
        (Pb2Config::app_road_laps(5), GT3),
    ] {
        let road = config.spectator_road;
        config.personas = Some(31);
        let s = RaceSession::new_with_config(TRACK, spec, PIT, 5, StrategyArm::All, &config)
            .unwrap();
        let seats = persona_lineup(&config, None, 5).unwrap();
        let mut who: Vec<usize> = seats.iter().map(|s| s.pool).collect();
        assert_eq!(models_of(&s), of_seats(seats), "road {road}");
        who.sort_unstable();
        let mut drawn = personas::draw(31).to_vec();
        drawn.sort_unstable();
        assert_eq!(who, drawn);
    }
}

#[test]
fn the_lineup_is_what_the_cars_of_a_chosen_race_are_given() {
    for (class, field_size, spec) in [
        (RaceClass::Gt3, 10, GT3),
        (RaceClass::Road, 24, GT3),
        (RaceClass::Mixed, 24, GT3),
    ] {
        let setup = RaceSetup {
            class,
            field_size,
            ..RaceSetup::default()
        };
        let mut race = resolve(&setup, 5).unwrap();
        race.config.personas = Some(31);
        let s = RaceSession::new_from_resolved(TRACK, spec, PIT, 5, &race).unwrap();
        let seats = persona_lineup(&race.config, Some(&race), 5).unwrap();
        assert_eq!(seats.len(), field_size as usize, "{class:?}");
        assert_eq!(models_of(&s), of_seats(seats), "{class:?}");
    }
}
