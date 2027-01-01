//! Qualifying: every car of a race does one timed lap alone, in the same simulation as the race,
//! and the times set the grid (`docs/qualifying/2026-12-29/DESIGN-CONTRACT.md`).
//!
//! A car keeps its number, model and driver; only its place on the grid changes.

use crate::mixed::ClassPart;
use crate::race_setup::{LengthRules, MixedGrid, RaceClass, Resolved};
use crate::{
    abilities, race_drivers, Pb2Config, PitCallPolicy, RaceSession, SessionError, StrategyArm,
};
use sim_math::Rng;
use sim_track::course_rules::CourseRules;
use std::sync::atomic::{AtomicUsize, Ordering};

const FORMULA_SPEC: &str = include_str!("../../../assets/vehicles/formula_x.spec.json");
/// Most sim ticks of an attack: ten minutes.
const TICK_LIMIT: u64 = 36_000;

/// What an attack is run on: the same files and switches as the race.
#[derive(Clone, Copy, Debug)]
pub struct Course<'a> {
    /// Track definition.
    pub track: &'a str,
    /// The spec the race is built with.
    pub spec: &'a str,
    /// Pit lane definition.
    pub pit: &'a str,
    /// Venue walls, where the race has them.
    pub venue: Option<&'a str>,
    /// Severe contacts have consequences.
    pub contact_damage: bool,
    /// The measured values of a circuit other than the default one; `None` on the default.
    pub rules: Option<&'a CourseRules>,
}

/// The result of one car's attack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Attack {
    /// The timed lap in sim ticks; `None` without a time.
    pub lap_ticks: Option<u64>,
    /// Its three sectors, zero without a time.
    pub sector_ticks: [u64; 3],
}

/// The class `car` of `race` belongs to.
fn part_of(race: &Resolved, car: usize) -> &ClassPart {
    race.parts
        .iter()
        .find(|p| p.cars.contains(&car))
        .expect("every car has a class")
}

/// The one-car race in which `car` of `race` qualifies. `seed` is the race's.
fn entrant(race: &Resolved, seed: u64, car: usize) -> Resolved {
    let part = part_of(race, car);
    let class = part.class;
    // The driver as in the race: form of the day, persona and road seat are the race's.
    let mixed = (race.class == RaceClass::Mixed).then_some(race);
    // The race's adjustments are for the race; the attack has its own.
    let base = Pb2Config {
        abilities: false,
        ..race.config
    };
    let mut driver = race_drivers(&base, seed, race.field.len(), mixed)[car];
    if race.config.abilities && race.config.personas.is_some() {
        driver.1 = abilities::apply_attack(driver.1, driver.0);
    }
    let mut config = part.config;
    config.personas = race.config.personas;
    config.follow_gap_dr = race.config.follow_gap_dr;
    config.follow_gap_geom = race.config.follow_gap_geom;
    config.total_laps = 2;
    config.length_rules = LengthRules::AnyLength;
    config.pit_call_policy = PitCallPolicy::Disabled;
    config.strategy_v2 = false;
    config.incident_log = false;
    config.stewards = false;
    let fuel = match class {
        RaceClass::Road => sim_core::ConsumablesConfig::road_summer(),
        _ => sim_core::ConsumablesConfig::race_default(),
    }
    .start_fuel_kg
    .expect("every race has a fuel load");
    Resolved {
        class,
        config,
        field: vec![race.field[car]],
        parts: vec![ClassPart {
            class,
            cars: 0..1,
            config,
            laps: 2,
        }],
        arm: StrategyArm::None,
        start_fuel_kg: vec![fuel],
        wear: None,
        start_tyre_wear: 0.0,
        skill: race.skill,
        stop_lap: None,
        initial_compounds: None,
        strategy_catalog: None,
        course_strategy: race.course_strategy,
        grid: None,
        attack_driver: Some(driver),
    }
}

/// Runs the attack of `car`: an out-lap, then the timed lap. Attacks share nothing and may run
/// side by side.
pub fn attack(
    course: &Course,
    race: &Resolved,
    seed: u64,
    car: usize,
) -> Result<Attack, SessionError> {
    let one = entrant(race, seed, car);
    let spec = match one.class {
        RaceClass::Formula => FORMULA_SPEC,
        _ => course.spec,
    };
    // A draw of its own for every car.
    let own = Rng::from_seed(seed)
        .derive("qualifying")
        .derive(&car.to_string())
        .next_u64();
    let mut session = match course.rules {
        Some(rules) => {
            RaceSession::new_attack_on_course(course.track, spec, course.pit, own, &one, rules)?
        }
        None => RaceSession::new_from_resolved(course.track, spec, course.pit, own, &one)?,
    };
    if course.contact_damage {
        session.configure_contact_consequence(true);
    }
    if let Some(venue) = course.venue {
        session
            .configure_venue_walls(venue)
            .map_err(SessionError::Pit)?;
    }
    for _ in 0..TICK_LIMIT {
        session.step(1);
        if session.rc.is_retired(0) {
            break;
        }
        let timer = session.wiring.timing.timer(0);
        // The launch crossing, the out-lap, the timed lap.
        if timer.laps_completed() >= 3 {
            let Some(lap) = timer.last_lap().filter(|l| l.is_timed) else {
                break;
            };
            let mut sector_ticks = [0; 3];
            for s in &lap.sectors {
                sector_ticks[s.sector.min(2)] += s.ticks;
            }
            return Ok(Attack {
                lap_ticks: Some(lap.ticks),
                sector_ticks,
            });
        }
    }
    Ok(Attack::default())
}

/// The attacks of every car of `race`, on up to `threads` threads.
pub fn run(
    course: &Course,
    race: &Resolved,
    seed: u64,
    threads: usize,
) -> Result<Vec<Attack>, SessionError> {
    let n = race.field.len();
    let next = AtomicUsize::new(0);
    let mut results: Vec<(usize, Result<Attack, SessionError>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.clamp(1, n))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let car = next.fetch_add(1, Ordering::Relaxed);
                        if car >= n {
                            return done;
                        }
                        done.push((car, attack(course, race, seed, car)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("an attack does not panic"))
            .collect()
    });
    results.sort_by_key(|r| r.0);
    results.into_iter().map(|r| r.1).collect()
}

/// The grid of the times: `grid[car]` is the position of the car, pole 0. The one place where the
/// rule is: fastest first within a class, equal times and cars without a time by car number, those
/// without a time last; the classes of a mixed race in the order of `mixed_grid`.
pub fn grid(race: &Resolved, lap_ticks: &[Option<u64>], mixed_grid: MixedGrid) -> Vec<u32> {
    let mut parts: Vec<&ClassPart> = race.parts.iter().collect();
    if mixed_grid == MixedGrid::SlowFirst {
        parts.reverse();
    }
    let mut grid = vec![0; race.field.len()];
    let mut at = 0;
    for part in parts {
        let mut cars: Vec<usize> = part.cars.clone().collect();
        cars.sort_by_key(|&c| (lap_ticks[c].unwrap_or(u64::MAX), c));
        for car in cars {
            grid[car] = at;
            at += 1;
        }
    }
    grid
}

#[cfg(test)]
mod tests {
    #[test]
    fn abilities_reach_the_attack_and_the_start_signal_separately() {
        let mut setup = crate::race_setup::RaceSetup {
            qualifying: true,
            ..Default::default()
        };
        setup.conditions.rain = true;
        let mut off = crate::race_setup::resolve(&setup, 7).unwrap();
        setup.abilities = true;
        let mut on = crate::race_setup::resolve(&setup, 7).unwrap();
        (off.config.personas, on.config.personas) = (Some(31), Some(31));
        let drivers =
            |race: &super::Resolved| crate::race_drivers(&race.config, 7, race.field.len(), None);
        let (plain, adjusted) = (drivers(&off), drivers(&on));
        let reactions = crate::start_reactions(&on.config, &adjusted);
        for car in 0..on.field.len() {
            let pool = plain[car].0;
            assert_eq!(pool, adjusted[car].0);
            // The attack takes the qualifying ability and none of the race's.
            let attack = super::entrant(&on, 7, car).attack_driver.unwrap().1;
            assert_eq!(attack, crate::abilities::apply_attack(plain[car].1, pool));
            // The start signal reads the ability; the car keeps its own reaction time.
            assert_eq!(adjusted[car].1.reaction_time, plain[car].1.reaction_time);
            assert_eq!(
                reactions[car],
                crate::abilities::start_reaction(&plain[car].1, pool)
            );
        }
        assert_eq!(
            crate::start_reactions(&off.config, &plain),
            plain.iter().map(|d| d.1.reaction_time).collect::<Vec<_>>()
        );
    }

    use super::*;
    use crate::race_setup::{resolve, resolve_qualified, RaceSetup};

    const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
    const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
    const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
    const COURSE: Course = Course {
        track: TRACK,
        spec: SPEC,
        pit: PIT,
        venue: None,
        contact_damage: false,
        rules: None,
    };

    fn setup(class: RaceClass, cars: u32) -> RaceSetup {
        RaceSetup {
            class,
            field_size: cars,
            qualifying: true,
            ..RaceSetup::default()
        }
    }

    /// The app builds a race led by Formula cars with their spec, road cars' attacks included.
    #[test]
    fn road_cars_qualify_beside_formula_cars() {
        let s = RaceSetup {
            mix: crate::mixed::MixPair::FormulaRoad,
            ..setup(RaceClass::Mixed, 2)
        };
        let race = resolve(&s, 3).unwrap();
        let course = Course {
            spec: FORMULA_SPEC,
            ..COURSE
        };
        let attacks = run(&course, &race, 3, 2).unwrap();
        assert!(attacks.iter().all(|a| a.lap_ticks.is_some()));
    }

    #[test]
    fn qualifying_is_timed_and_the_same_side_by_side_and_in_turn() {
        let race = resolve(&setup(RaceClass::Gt3, 2), 7).unwrap();
        let side = run(&COURSE, &race, 7, 2).unwrap();
        let turn = run(&COURSE, &race, 7, 1).unwrap();
        assert_eq!(side, turn);
        for a in &side {
            let lap = a.lap_ticks.expect("a lone car gets round");
            assert_eq!(a.sector_ticks.iter().sum::<u64>(), lap);
        }
    }

    #[test]
    fn qualifying_orders_by_time_with_no_time_last() {
        let race = resolve(&setup(RaceClass::Gt3, 4), 1).unwrap();
        let times = [Some(30), None, Some(10), Some(30)];
        assert_eq!(grid(&race, &times, MixedGrid::Qualifying), [1, 3, 0, 2]);
    }

    #[test]
    fn qualifying_keeps_classes_apart_and_can_put_the_slower_in_front() {
        let race = resolve(&setup(RaceClass::Mixed, 5), 1).unwrap();
        let times = [Some(30), Some(10), Some(20), Some(90), Some(80)];
        assert_eq!(grid(&race, &times, MixedGrid::Qualifying), [2, 0, 1, 4, 3]);
        assert_eq!(grid(&race, &times, MixedGrid::SlowFirst), [4, 2, 3, 1, 0]);
    }

    #[test]
    fn qualifying_moves_only_the_places_and_off_ignores_the_grid() {
        let on = setup(RaceClass::Road, 4);
        let off = RaceSetup {
            qualifying: false,
            mixed_grid: MixedGrid::SlowFirst,
            ..on
        };
        let usual = resolve(&off, 3).unwrap();
        assert_eq!(resolve_qualified(&off, 3, &[3, 2, 1, 0]).unwrap(), usual);
        let moved = resolve_qualified(&on, 3, &[3, 2, 1, 0]).unwrap();
        assert_eq!(moved.field, usual.field);
        assert_eq!(moved.grid.as_deref(), Some(&[3, 2, 1, 0][..]));
        assert!(resolve_qualified(&on, 3, &[0, 0, 1, 2]).is_err());
    }

    #[test]
    fn qualifying_grid_places_the_cars_of_a_race() {
        for (class, cars) in [(RaceClass::Gt3, 3), (RaceClass::Mixed, 4)] {
            let mut s = setup(class, cars);
            s.mixed_grid = MixedGrid::SlowFirst;
            let plain = resolve(&s, 5).unwrap();
            let grid: Vec<u32> = (0..cars).rev().collect();
            let moved = resolve_qualified(&s, 5, &grid).unwrap();
            let build = |r: &Resolved| {
                RaceSession::new_from_resolved(TRACK, SPEC, PIT, 5, r)
                    .unwrap()
                    .classification()
            };
            let (usual, qualified) = (build(&plain), build(&moved));
            assert_eq!(usual, (0..cars as usize).collect::<Vec<_>>());
            assert_eq!(qualified, (0..cars as usize).rev().collect::<Vec<_>>());
        }
    }
}
