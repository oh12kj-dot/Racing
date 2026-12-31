//! The driving takes no decision from a course's name or from where its arc length starts
//! (`docs/driving/2026-12-31/DESIGN-CONTRACT.md`).
use sim_core::{rng::driver_rng, RacingLine, VehicleId, World};
use sim_driver::{DriverModel, LateralPath};
use sim_math::Rng;
use sim_race::GridSpec;
use sim_session::race_setup::*;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use sim_track::surface::SurfaceCondition;
use sim_track::Track;
use sim_vehicle::VehicleParams;

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const GT: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const FORMULA: &str = include_str!("../../../assets/vehicles/formula_x.spec.json");

fn renamed() -> String {
    const FIELD: &str = r#""name": "Aoyama Ring""#;
    assert_eq!(TRACK.matches(FIELD).count(), 1);
    TRACK.replace(FIELD, r#""name": "Other Ring""#)
}

fn setup(class: RaceClass, mix: MixPair, rain: bool) -> RaceSetup {
    let mut setup = RaceSetup {
        class,
        mix,
        laps: 5,
        pit: PitChoice::None,
        field_size: CARS as u32,
        ..RaceSetup::default()
    };
    setup.conditions.rain = rain;
    setup
}

fn session(track: &str, setup: &RaceSetup) -> RaceSession {
    let race = resolve(setup, 42).unwrap_or_else(|r| panic!("{}", r.text()));
    let spec = if setup.class == RaceClass::Formula {
        FORMULA
    } else {
        GT
    };
    RaceSession::new_from_resolved(track, spec, PIT, 42, &race).expect("race")
}

/// What a car decided on this tick, for the message.
fn decided(world: &World, i: usize) -> String {
    let id = VehicleId(i);
    let driver = world.driver(id).unwrap();
    format!(
        "{:?} {:?} {:?} {:?} {:?} {:?}",
        world.vehicles()[i].coord,
        world.last_tick_inputs()[i],
        driver.plan(),
        driver.racecraft_trace(),
        driver.start_yield_debug(),
        (driver.rejoin_status(), driver.rejoin_crawls()),
    )
}

/// The numbers are compared by value, every plan with its whole grid lane.
fn same_decisions(a: &World, b: &World, i: usize) -> bool {
    let id = VehicleId(i);
    let (x, y) = (a.driver(id).unwrap(), b.driver(id).unwrap());
    a.vehicles()[i].coord == b.vehicles()[i].coord
        && a.last_tick_inputs()[i] == b.last_tick_inputs()[i]
        && x.plan().offset == y.plan().offset
        && x.plan().v_target == y.plan().v_target
        && x.plan().safe_v == y.plan().safe_v
        && x.start_yield_debug() == y.start_yield_debug()
        && x.rejoin_status() == y.rejoin_status()
        && x.rejoin_crawls() == y.rejoin_crawls()
        // As text: the trace holds NaN, which is not equal to itself.
        && format!("{:?}", x.racecraft_trace()) == format!("{:?}", y.racecraft_trace())
}

fn same_under_another_name(setup: &RaceSetup, seconds: u64) {
    let (mut a, mut b) = (session(TRACK, setup), session(&renamed(), setup));
    assert_ne!(a.world().track().name(), b.world().track().name());
    loop {
        a.step(1);
        b.step(1);
        for i in 0..a.cars() {
            if !same_decisions(a.world(), b.world(), i) {
                panic!(
                    "tick {} car {i}:\n{}\n{}",
                    a.sim_tick() - a.green_tick().unwrap_or(0),
                    decided(a.world(), i),
                    decided(b.world(), i)
                );
            }
        }
        let green = a.green_tick();
        assert_eq!(green, b.green_tick());
        if green.is_some_and(|g| a.sim_tick() - g >= 60 * seconds) {
            break;
        }
    }
}

#[test]
fn renaming_the_course_changes_nothing_for_gt3() {
    same_under_another_name(&setup(RaceClass::Gt3, MixPair::Gt3Road, false), 60);
}

#[test]
fn renaming_the_course_changes_nothing_for_formula() {
    same_under_another_name(&setup(RaceClass::Formula, MixPair::Gt3Road, false), 25);
}

#[test]
fn renaming_the_course_changes_nothing_for_road() {
    same_under_another_name(&setup(RaceClass::Road, MixPair::Gt3Road, false), 25);
}

#[test]
fn renaming_the_course_changes_nothing_for_a_mixed_race() {
    let mixed = setup(RaceClass::Mixed, MixPair::FormulaGt3Road, false);
    same_under_another_name(&mixed, 60);
}

/// The first grid lane of every car: `R` follows the line from the slot, `P` holds the column of a
/// grid laid beside the racing line, `C` that of a grid laid beside the centre.
fn grid_lanes(s: &mut RaceSession) -> String {
    let mut kinds = vec![None; s.cars()];
    while kinds.contains(&None) {
        s.step(1);
        let since_green = s.green_tick().map_or(0, |g| s.sim_tick() - g);
        assert!(since_green < 120, "cars without a grid lane: {kinds:?}");
        for (i, kind) in kinds.iter_mut().enumerate().filter(|(_, k)| k.is_none()) {
            let plan = s.world().driver(VehicleId(i)).unwrap().plan();
            let Some(LateralPath::Lane(lane)) = plan.offset.map(|o| o.lateral) else {
                continue;
            };
            // The flag is not public.
            let text = format!("{lane:?}");
            assert!(text.contains("paired_start: "), "{text}");
            *kind = Some(if !text.contains("paired_start: true") {
                'R'
            } else if (lane.t_lane.abs() - 2.117).abs() < 0.02 {
                'C'
            } else {
                'P'
            });
        }
    }
    kinds.into_iter().flatten().collect()
}

/// Which grid lane each race of the bundled circuit uses is part of its accepted result.
#[test]
fn every_preset_keeps_its_kind_of_grid_lane() {
    let gt3 = |laps| Pb2Config::app_gt3(true, laps).with_desktop_pits();
    let wet = |config: Pb2Config| Pb2Config {
        surface_condition: SurfaceCondition::LightRainWithWets,
        ..config
    };
    for (name, config, kind) in [
        ("legacy", Pb2Config::default(), None),
        (
            "app5",
            Pb2Config::app(true, 5).with_desktop_pits(),
            Some('R'),
        ),
        ("gt3_5", gt3(5), Some('P')),
        ("gt3_8", gt3(8), Some('P')),
        ("gt3_5_rain", wet(gt3(5)), Some('P')),
        ("road", Pb2Config::app_road(), Some('P')),
        ("road_rain", wet(Pb2Config::app_road()), Some('R')),
    ] {
        let mut s = RaceSession::new_with_config(TRACK, GT, PIT, 42, StrategyArm::All, &config)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let Some(kind) = kind else {
            assert!(!config.start_lanes, "{name} has no grid lanes");
            continue;
        };
        assert_eq!(grid_lanes(&mut s), kind.to_string().repeat(CARS), "{name}");
    }
    for rain in [false, true] {
        let mut s = session(TRACK, &setup(RaceClass::Formula, MixPair::Gt3Road, rain));
        assert_eq!(grid_lanes(&mut s), "C".repeat(CARS), "formula, rain {rain}");

        let mixed = setup(RaceClass::Mixed, MixPair::FormulaGt3Road, rain);
        let field = resolve(&mixed, 42).unwrap_or_else(|r| panic!("{}", r.text()));
        let lanes = grid_lanes(&mut session(TRACK, &mixed));
        for (i, (kind, car)) in lanes.chars().zip(&field.field).enumerate() {
            let expected = match car.class {
                RaceClass::Formula => kind == 'C',
                RaceClass::Road if rain => kind == 'R',
                _ => kind != 'R',
            };
            assert!(
                expected,
                "mixed, rain {rain}, car {i} {:?}: {lanes}",
                car.class
            );
        }
    }
}

/// The circuit with its arc length starting at control point `k`, the line at the same place.
fn shifted(k: usize) -> Track {
    let mut def = sim_track::track_from_json_str(TRACK).unwrap();
    let first = def.centerline[0];
    def.centerline.rotate_left(k);
    def.sections.rotate_left(k);
    if k > 0 {
        let origin = Track::build(&def).unwrap();
        def.start_finish = origin.world_to_track(first, None).s / origin.length();
    }
    let mut track = Track::build(&def).unwrap();
    track.set_start_turn_exit_m(280.0);
    track
}

/// How far from the line [m] the grid column of each of twelve GT3 cars ended: it first compared its
/// options among the others, or left its grid lane.
fn start_of_racing(track: Track) -> Vec<f64> {
    const N: usize = 12;
    let car = VehicleParams::from_json_str(GT).unwrap();
    let mut w = World::new(track);
    let line = RacingLine::generate(w.track(), &car, RacingLine::DEFAULT_STEP_M);
    w.attach_racing_line(line);
    let slots = {
        let (track, line) = (w.track(), w.racing_line().unwrap());
        let spec = GridSpec {
            n: N,
            car_length: car.dimensions.length,
            car_width: car.dimensions.width,
            d_lat: 2.117,
            start_finish_s: track.start_finish_s(),
        };
        sim_race::build_grid_with_row_spacing(
            track,
            spec,
            Some(16.0),
            |s| line.trajectory().t_at(s),
            |s| line.corridor().white_bounds(s),
        )
        .unwrap()
    };
    let race = Rng::from_seed(42);
    let model = DriverModel {
        error_rate: 0.0,
        ..DriverModel::balanced()
    };
    for (i, slot) in slots.iter().enumerate() {
        let rng = driver_rng(&race, VehicleId(i));
        w.spawn_with_driver(car.clone(), slot.s, slot.t, model, rng)
            .unwrap();
    }
    Pb2Config::app_gt3(true, 5).apply_world_settings(&mut w);
    w.set_green_pass_preparation(true);
    let mut seen = vec![f64::NAN; N];
    for _ in 0..60 * 20 {
        w.step_sim_tick();
        let line = w.track().start_finish_s();
        for (i, seen) in seen.iter_mut().enumerate() {
            let driver = w.driver(VehicleId(i)).unwrap();
            let from_line = w.track().signed_delta_s(line, w.vehicles()[i].coord.s);
            let in_lane = matches!(
                driver.plan().offset.map(|o| o.lateral),
                Some(LateralPath::Lane(_))
            );
            let racing = driver.racecraft_trace().options > 0;
            if seen.is_nan() && from_line > 0.0 && (racing || !in_lane) {
                *seen = from_line;
            }
        }
    }
    seen
}

/// Contract test b2: 3 m is less than two decision ticks of the cars at that place.
#[test]
fn the_field_starts_racing_at_the_same_place_for_any_arc_length_origin() {
    let base = start_of_racing(shifted(0));
    assert!(
        base.iter().all(|at| (270.0..320.0).contains(at)),
        "the bundled circuit itself: {base:?}"
    );
    for k in [334, 168] {
        let other = start_of_racing(shifted(k));
        let same = base.iter().zip(&other).all(|(a, b)| (a - b).abs() <= 3.0);
        assert!(same, "k {k}:\n{base:?}\n{other:?}");
    }
}
