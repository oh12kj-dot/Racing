//! Two or three classes in one race (`docs/race-setup/2026-12-27/DESIGN-CONTRACT.md`, chapters 11
//! and 17; `docs/three-class/DESIGN-CONTRACT.md`).
//!
//! Each class is resolved as the single-class race it would be, over the laps it will really do,
//! and they are put on one grid with the faster class in front. Nothing here is read by a race
//! of one class.

use crate::race_setup::{resolve_class, Lineup, PitChoice, RaceClass, RaceSetup, Reason, Resolved};
use crate::{
    mandatory_window, race_config, race_drivers, race_rules, race_setup, road_specs,
    start_reactions, team_pit, tyre_wear_factors, CheckerResults, Pb2Config, PitCallPolicy,
    PitWiring, RaceSession, SessionError, StageCWiring, StrategyArm, StrategyWiring, CARS,
    GRID_D_LAT_M, RACE_STOP_LAPS, REAL_GRID_POSITION_M,
};
use sim_core::{
    BlueFlagSignal, ConsumablesConfig, DriverModel, PitLaneDef, RacingLine, VehicleId, World,
};
use sim_math::Rng;
use sim_race::{GridSpec, PitPlan, RaceControl, RaceState, StrategyAi, StrategyConfig};
use sim_track::course_rules::{Calibration, CourseRules};
use sim_track::surface::SurfaceCondition;
use sim_track::{Track, TrackIoError};
use sim_vehicle::VehicleParams;
use std::cmp::Reverse;
use std::ops::Range;

/// Which classes meet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MixPair {
    /// GT3 and the road cars.
    #[default]
    Gt3Road,
    /// Formula and GT3.
    FormulaGt3,
    /// Formula and the road cars.
    FormulaRoad,
    /// All three.
    FormulaGt3Road,
}

impl MixPair {
    /// The classes, the fastest first.
    pub fn classes(self) -> &'static [RaceClass] {
        match self {
            MixPair::Gt3Road => &[RaceClass::Gt3, RaceClass::Road],
            MixPair::FormulaGt3 => &[RaceClass::Formula, RaceClass::Gt3],
            MixPair::FormulaRoad => &[RaceClass::Formula, RaceClass::Road],
            MixPair::FormulaGt3Road => &[RaceClass::Formula, RaceClass::Gt3, RaceClass::Road],
        }
    }
}

/// One class of a race.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassPart {
    /// The class, never [`RaceClass::Mixed`].
    pub class: RaceClass,
    /// Its cars.
    pub cars: Range<usize>,
    /// Its settings: those of its own race, its own pit window included.
    pub config: Pb2Config,
    /// Racing laps it is planned for. The flag falls for everybody when the leader is home, so
    /// the slower class does fewer.
    pub laps: u32,
}

fn course_field_lap_s(class: RaceClass, rain: bool, course: Option<&Calibration>) -> f64 {
    let wet = usize::from(rain);
    course.map_or_else(
        || field_lap_s(class, rain),
        |c| match class {
            RaceClass::Formula => c.formula.field_lap_s[wet],
            RaceClass::Gt3 | RaceClass::Mixed => c.gt3.field_lap_s[wet],
            RaceClass::Road => c.road.field_lap_s[wet],
        },
    )
}

fn course_solo_lap_s(
    class: RaceClass,
    rain: bool,
    model: usize,
    course: Option<&Calibration>,
) -> f64 {
    let wet = usize::from(rain);
    course.map_or_else(
        || lone_lap_s(class, rain)[model],
        |c| match class {
            RaceClass::Formula => c.formula.solo_lap_s[wet][model],
            RaceClass::Gt3 | RaceClass::Mixed => c.gt3.solo_lap_s[wet][model],
            RaceClass::Road => c.road.solo_lap_s[wet][model],
        },
    )
}

/// Seconds a lap in a full field on Aoyama, dry and wet: the median of laps 2 to 4 of the runs A2
/// (`03-stage2-measurements.md`).
fn field_lap_s(class: RaceClass, rain: bool) -> f64 {
    match (class, rain) {
        (RaceClass::Formula, false) => 71.4,
        (RaceClass::Formula, true) => 81.4,
        (RaceClass::Gt3 | RaceClass::Mixed, false) => 86.1,
        (RaceClass::Gt3 | RaceClass::Mixed, true) => 95.6,
        (RaceClass::Road, false) => 116.7,
        (RaceClass::Road, true) => 138.6,
    }
}

/// Laps the class `slow` does while the fastest one, `fast`, does `laps`.
pub fn slower_class_laps(fast: RaceClass, slow: RaceClass, laps: u32, rain: bool) -> u32 {
    course_slower_class_laps(fast, slow, laps, rain, None)
}

fn course_slower_class_laps(
    fast: RaceClass,
    slow: RaceClass,
    laps: u32,
    rain: bool,
    course: Option<&Calibration>,
) -> u32 {
    (f64::from(laps) * course_field_lap_s(fast, rain, course)
        / course_field_lap_s(slow, rain, course))
    .ceil() as u32
}

/// Seconds a lap of every model alone on the road, dry and wet: the median from lap 3 on of the runs
/// A1 (`03-stage2-measurements.md`). In [`field_lap_s`] the slow models hold the others up.
fn lone_lap_s(class: RaceClass, rain: bool) -> &'static [f64] {
    match (class, rain) {
        (RaceClass::Formula, false) => &[70.7],
        (RaceClass::Formula, true) => &[81.0],
        (RaceClass::Gt3 | RaceClass::Mixed, false) => &[86.8, 89.7, 85.7, 85.5, 87.9],
        (RaceClass::Gt3 | RaceClass::Mixed, true) => &[96.2, 97.9, 95.4, 95.2, 96.5],
        (RaceClass::Road, false) => &[
            114.2, 116.2, 117.4, 115.9, 111.7, 110.0, 115.2, 114.7, 115.2, 105.3, 109.2, 116.9,
            109.0, 108.2, 105.5, 107.1, 112.4,
        ],
        (RaceClass::Road, true) => &[
            135.9, 135.8, 137.0, 134.9, 132.7, 128.2, 130.8, 136.4, 136.7, 121.7, 125.8, 135.3,
            129.6, 128.9, 127.5, 123.4, 129.3,
        ],
    }
}

/// The most laps a car of the slower class can come to: the leader is slowed by the traffic and
/// stops once (the first three races took 8 to 17 percent longer than their clean laps), a good
/// driver is a little quicker than the measured one, and the lap that is running is finished.
/// The car carries fuel for these; the pit window and the tyres go by [`slower_class_laps`].
fn most_laps(
    fast: RaceClass,
    slow: RaceClass,
    laps: u32,
    rain: bool,
    model: usize,
    course: Option<&Calibration>,
) -> u32 {
    let race_s = f64::from(laps) * course_field_lap_s(fast, rain, course) * 1.10 + 45.0;
    let own = course_solo_lap_s(slow, rain, model, course) * 0.97;
    ((race_s / own) as u32 + 1).min(laps)
}

/// Cars of every class, the fastest first.
fn split(setup: &RaceSetup) -> Result<Vec<u32>, Reason> {
    let n = setup.field_size;
    let classes = setup.mix.classes();
    let k = classes.len() as u32;
    if n < k {
        return Err(Reason::OutOfRange);
    }
    if setup.lineup != Lineup::Counts {
        // What does not divide goes to the faster classes.
        return Ok((0..k).map(|i| n / k + u32::from(i < n % k)).collect());
    }
    let gt3: u32 = setup.gt3_counts.iter().map(|&c| u32::from(c)).sum();
    let road: u32 = setup.road_counts.iter().map(|&c| u32::from(c)).sum();
    // Formula cars have no models to count: they are what is left of the field.
    let formula = n.checked_sub(gt3 + road).ok_or(Reason::CountsDoNotAddUp)?;
    let counts: Vec<u32> = (classes.iter())
        .map(|class| match class {
            RaceClass::Formula => formula,
            RaceClass::Road => road,
            _ => gt3,
        })
        .collect();
    if counts.contains(&0) || counts.iter().sum::<u32>() != n {
        return Err(Reason::CountsDoNotAddUp);
    }
    Ok(counts)
}

/// The race of a mixed `setup`; `pit` is its pit rule, never [`PitChoice::Auto`].
pub(crate) fn resolve_mixed(
    setup: &RaceSetup,
    pit: PitChoice,
    seed: u64,
    scaled: bool,
    grid: Option<&[u32]>,
    course: Option<&CourseRules>,
) -> Result<Resolved, Reason> {
    let counts = split(setup)?;
    let mut at = 0;
    let ranges: Vec<Range<usize>> = (counts.iter())
        .map(|&c| {
            at += c as usize;
            at - c as usize..at
        })
        .collect();
    // Each class plans by its places within the class.
    let places = |cars: Range<usize>| {
        grid.map(|g| {
            let own = &g[cars];
            let first = own.iter().copied().min().unwrap_or(0);
            own.iter().map(|p| p - first).collect::<Vec<u32>>()
        })
    };
    let classes = setup.mix.classes();
    let fast = classes[0];
    let rain = setup.conditions.rain;
    let calibration = course.map(|rules| &rules.calibration);
    let part = |class,
                field_size,
                laps,
                seed,
                fuel_laps: &dyn Fn(usize) -> u32,
                places: Option<&[u32]>| {
        let own = RaceSetup {
            class,
            field_size,
            laps,
            pit,
            // The one-make field has nothing to count or to shuffle.
            lineup: if class == RaceClass::Formula {
                Lineup::Auto
            } else {
                setup.lineup
            },
            grid: if class == RaceClass::Formula {
                Default::default()
            } else {
                setup.grid
            },
            ..*setup
        };
        resolve_class(
            &own, pit, setup.laps, fuel_laps, seed, scaled, places, course,
        )
    };
    let first_places = places(ranges[0].clone());
    let mut race = part(
        fast,
        counts[0],
        setup.laps,
        seed,
        &|_| setup.laps,
        first_places.as_deref(),
    )?;
    race.class = RaceClass::Mixed;
    for (k, &class) in classes.iter().enumerate().skip(1) {
        // Its own draws: the classes do not plan alike.
        let stream = ["slower_class", "slowest_class"][k - 1];
        let own_places = places(ranges[k].clone());
        let next = part(
            class,
            counts[k],
            course_slower_class_laps(fast, class, setup.laps, rain, calibration),
            Rng::from_seed(seed).derive(stream).next_u64(),
            &|model| most_laps(fast, class, setup.laps, rain, model, calibration),
            own_places.as_deref(),
        )?;
        race.field.extend(next.field);
        race.start_fuel_kg.extend(next.start_fuel_kg);
        if let (Some(w), Some(x)) = (race.wear.as_mut(), next.wear) {
            w.append(x);
        }
        race.parts.extend(next.parts.into_iter().map(|p| ClassPart {
            cars: ranges[k].clone(),
            ..p
        }));
    }
    Ok(race)
}

/// Shares the drivers, best first, between the classes: each gets its share of the good ones.
/// `sizes` are the cars of the classes, the fastest first. Returns the order in which they take
/// the grid.
pub(crate) fn share_drivers<T: Clone>(drivers: &[T], sizes: &[usize]) -> Vec<T> {
    let mut out = Vec::with_capacity(drivers.len());
    let mut rest = drivers.to_vec();
    // One class takes its share of what is left, then the next one.
    for &size in &sizes[..sizes.len().saturating_sub(1)] {
        let n = rest.len();
        let mine = |j: usize| ((j + 1) * size).div_ceil(n) > (j * size).div_ceil(n);
        let (a, b): (Vec<usize>, Vec<usize>) = (0..n).partition(|&j| mine(j));
        out.extend(a.into_iter().map(|j| rest[j].clone()));
        rest = b.into_iter().map(|j| rest[j].clone()).collect();
    }
    out.extend(rest);
    out
}

/// What the drivers of a mixed race are told about the other class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassRules {
    /// The blue flag for a faster class reaches the driver, who then moves aside as when lapped.
    /// Off: it is shown and recorded, and the slower car keeps to its line.
    pub flag_moves_aside: bool,
    /// Drivers count a car of the slower class as one that is not raced, like a lapped one.
    pub no_racing_between_classes: bool,
}

impl Default for ClassRules {
    fn default() -> Self {
        ClassRules {
            flag_moves_aside: false,
            no_racing_between_classes: true,
        }
    }
}

/// Empty grid slots between the classes: one row.
const CLASS_GAP_SLOTS: usize = 2;
/// Slots that have room beside the racing line. Behind them (only three classes reach there) every
/// car takes the straight columns: the line runs too near one edge.
const BESIDE_LINE_SLOTS: usize = 26;
/// Laps the drivers' timing screen adds to the faster class, more than any race has.
const CLASS_LAPS: u32 = 1000;

/// Share of the grip the plans of a class use, as its own race has it.
fn planning_grip(class: RaceClass, rain: bool) -> Option<f64> {
    match class {
        RaceClass::Formula => Some(0.88),
        RaceClass::Road => Some(if rain { 0.72 } else { 0.80 }),
        _ => None,
    }
}

fn consumables(class: RaceClass, rain: bool) -> ConsumablesConfig {
    match (class, rain) {
        (RaceClass::Road, _) => ConsumablesConfig::road_summer(),
        (_, true) => ConsumablesConfig::race_rain(),
        _ => ConsumablesConfig::race_default(),
    }
}

fn specs_of(class: RaceClass) -> Vec<VehicleParams> {
    use sim_core::variants::{expanded_spectator_gt3_params, EXPANDED_SPECTATOR_GT3_COUNT};
    match class {
        RaceClass::Road => road_specs().to_vec(),
        RaceClass::Formula => vec![VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/formula_x.spec.json"
        ))
        .expect("bundled formula spec is valid")],
        _ => (0..EXPANDED_SPECTATOR_GT3_COUNT)
            .map(expanded_spectator_gt3_params)
            .collect(),
    }
}

/// The driver settings in which the presets of the classes differ.
fn apply_class_settings(config: &Pb2Config, world: &mut World) {
    world.set_flat_out_straights_enabled(config.flat_out_straights);
    world.set_late_brake_mode(config.late_brake_mode);
    world.set_hot_wide(config.hot_wide);
    world.set_mistake_press_size(config.mistake_press_size.unwrap_or(0.0));
    world.set_tow_look(config.tow_look);
}

impl RaceSession {
    /// Builds a race of several classes. Every class is set up as [`RaceSession::build`] sets up its
    /// own race; what a field shares (the road, race control, the pit lane) is there once.
    pub(crate) fn build_mixed(
        track_json: &str,
        pit_json: &str,
        seed: u64,
        race: &Resolved,
        course: Option<&CourseRules>,
    ) -> Result<RaceSession, SessionError> {
        assert!(
            race.skill.is_none() && race.stop_lap.is_none(),
            "tests of one class only"
        );
        let n = race.field.len();
        let config = &race.config;
        let rain = config.surface_condition == SurfaceCondition::LightRainWithWets;
        let def = sim_track::track_from_json_str(track_json).map_err(SessionError::Track)?;
        let track =
            Track::build(&def).map_err(|e| SessionError::Track(TrackIoError::Invalid(e)))?;
        let pit_def =
            PitLaneDef::from_json_str(pit_json).map_err(|e| SessionError::Pit(e.to_string()))?;
        crate::validate_pit_course(course, &pit_def, track.length())?;
        let specs: Vec<Vec<VehicleParams>> = race.parts.iter().map(|p| specs_of(p.class)).collect();

        let mut world = World::with_surface_condition(track, config.surface_condition);
        world.enable_overtaking_foundation();
        let selected_specs: Vec<Vec<VehicleParams>>;
        let line_specs = if course.is_some() {
            selected_specs = race
                .parts
                .iter()
                .zip(&specs)
                .map(|(part, models)| {
                    models
                        .iter()
                        .enumerate()
                        .filter(|(model, _)| {
                            part.cars.clone().any(|car| race.field[car].model == *model)
                        })
                        .map(|(_, spec)| spec.clone())
                        .collect()
                })
                .collect();
            &selected_specs
        } else {
            &specs
        };
        let lines: Vec<(&[VehicleParams], Option<f64>)> = (race.parts.iter().zip(line_specs))
            .map(|(p, s)| (s.as_slice(), planning_grip(p.class, rain)))
            .collect();
        if course.is_some() {
            world.attach_selected_course_lines(
                &sim_track::course_rules::geometry_fingerprint(track_json),
                &lines,
                RacingLine::DEFAULT_STEP_M,
            )
        } else {
            world.attach_class_lines(&lines, RacingLine::DEFAULT_STEP_M)
        }
        .map_err(SessionError::OvertakingLine)?;
        config.apply_world_settings(&mut world);
        world.set_consumables(Some(consumables(race.parts[0].class, rain)));
        world.enable_pit_lane(pit_def, &specs.concat());

        // One grid with an empty row between the classes. Formula cars line up in the two columns
        // of the track, the others beside their racing line, as in their own races.
        let total = n + CLASS_GAP_SLOTS * (race.parts.len() - 1);
        let slots = |straight: bool, count: usize| {
            let track = world.track();
            let line = world.racing_line().expect("lines attached");
            let (corridor, trajectory) = (line.corridor(), line.trajectory());
            let largest = |of: fn(&VehicleParams) -> f64| {
                specs.iter().flatten().map(of).fold(0.0_f64, f64::max)
            };
            sim_race::build_grid_with_row_spacing(
                track,
                GridSpec {
                    n: count,
                    car_length: largest(|p| p.dimensions.length),
                    car_width: largest(|p| p.dimensions.width),
                    d_lat: course.map_or(GRID_D_LAT_M, |r| r.grid.lateral_m),
                    start_finish_s: track.start_finish_s(),
                },
                Some(2.0 * course.map_or(REAL_GRID_POSITION_M, |r| r.grid.stagger_m)),
                |s| {
                    if straight || course.is_some() {
                        0.0
                    } else {
                        trajectory.t_at(s)
                    }
                },
                |s| corridor.white_bounds(s),
            )
            .map_err(SessionError::Grid)
        };
        let straight = slots(true, total)?;
        let mut beside_line = slots(false, total.min(BESIDE_LINE_SLOTS))?;
        beside_line.extend_from_slice(&straight[beside_line.len()..]);

        let race_rng = Rng::from_seed(seed);
        let drivers = race_drivers(config, seed, n, Some(race));
        let reaction_times = start_reactions(config, &drivers);
        let tyre_wear = tyre_wear_factors(config, &drivers);
        let models: Vec<DriverModel> = drivers.into_iter().map(|(_, m)| m).collect();

        // An empty row comes after every class but the last one on the grid.
        let position = |i: usize| race.grid.as_ref().map_or(i, |g| g[i] as usize);
        let mut blocks: Vec<(usize, usize)> = (race.parts.iter())
            .map(|p| (p.cars.clone().map(position).min(), p.cars.len()))
            .map(|(front, len)| (front.expect("a class has cars"), len))
            .collect();
        blocks.sort_unstable();
        let ends: Vec<usize> = (blocks[..blocks.len() - 1].iter())
            .scan(0, |at, b| {
                *at += b.1;
                Some(*at)
            })
            .collect();
        for (k, p) in race.parts.iter().enumerate() {
            let own = consumables(p.class, rain);
            world.set_planning_grip(planning_grip(p.class, rain));
            for i in p.cars.clone() {
                let at = position(i);
                let slot = at + ends.iter().filter(|&&end| at >= end).count() * CLASS_GAP_SLOTS;
                let coord = if p.class == RaceClass::Formula {
                    &straight[slot]
                } else {
                    &beside_line[slot]
                };
                let vid = VehicleId(i);
                let mut car = specs[k][race.field[i].model].clone();
                let (base, ratio) = if race.config.strategy_v2 {
                    race.initial_tyre(i, own)
                        .map_err(SessionError::StrategyTyre)?
                } else {
                    (own, 1.0)
                };
                let mut compound = base.compound;
                if let (Some(w), Some(c)) = (&race.wear, compound.as_mut()) {
                    c.k_wear_per_j *= w.tyre_scale[i];
                    car.fuel.thermal_efficiency /= w.burn_scale[i];
                    car.fuel.idle_flow_kg_s *= w.burn_scale[i];
                }
                if let (Some(f), Some(c)) = (&tyre_wear, compound.as_mut()) {
                    c.k_wear_per_j *= f[i];
                }
                world.set_consumables(Some(ConsumablesConfig {
                    compound,
                    start_fuel_kg: Some(race.start_fuel_kg[i]),
                    start_tyre_wear: race.start_tyre_wear,
                    ..base
                }));
                let rng = sim_core::rng::driver_rng(&race_rng, vid);
                let got = world
                    .spawn_with_driver(car, coord.s, coord.t, models[i], rng)
                    .map_err(SessionError::World)?;
                assert_eq!(got, vid, "cars spawn in grid order");
                if race.config.strategy_v2 {
                    let extra = race.wear.as_ref().map_or(0.0, |w| w.brief_extra[i]);
                    world.set_initial_compound_brief(vid, ratio, extra);
                } else if let Some(w) = &race.wear {
                    world.set_brief_extra_wear(vid, w.brief_extra[i]);
                }
            }
        }
        if !world.dive_limit_errors().is_empty() {
            return Err(SessionError::OvertakingLine(format!(
                "dive limits: {:?}",
                world.dive_limit_errors()
            )));
        }
        for (p, s) in race.parts.iter().zip(&specs) {
            world.with_drivers_of(p.cars.clone(), |world| {
                apply_class_settings(&p.config, world);
                match p.class {
                    RaceClass::Formula => {
                        world.prepare_formula_grid(&s[0]);
                        world.set_close_runoff_escape(true);
                    }
                    RaceClass::Road => {
                        if !rain {
                            world.prepare_road_grid();
                        }
                        world.prepare_observed_grid_torque();
                    }
                    _ => {
                        world.set_green_pass_preparation(p.config.green_pass_preparation);
                        world.enable_runoff_overturn_retirement();
                    }
                }
                if p.config.pit_call_policy.window().is_some() {
                    world.use_brisk_pit_service_for_field();
                }
            });
        }
        world.use_road_share_until_pit_entry_for_field();
        if race.parts.iter().any(|p| p.class == RaceClass::Gt3) {
            world.enable_divider_recovery();
        }

        let mut rc = RaceControl::new(&reaction_times, race_config(config.total_laps));
        rc.try_transition(RaceState::Gridded).expect("Gridded");
        rc.try_transition(RaceState::Countdown).expect("Countdown");
        let mut wiring = StageCWiring::new(&world).map_err(SessionError::Wiring)?;
        // The slowest class is pace 0.
        let pace: Vec<u8> = (race.parts.iter().enumerate())
            .flat_map(|(k, p)| {
                let pace = (race.parts.len() - 1 - k) as u8;
                p.cars.clone().map(move |_| pace)
            })
            .collect();
        let mut between = StageCWiring::new(&world)
            .map_err(SessionError::Wiring)?
            .authority;
        between.set_class_pace(pace.clone(), true);
        wiring.authority.set_class_pace(pace, false);
        wiring.between_classes = Some(between);

        let rules = crate::course_pit_rules(course);
        let pit = mixed_pits(race, seed, rain, pit_def, &world, rules);
        let window = config.pit_call_policy.window();
        let strategy = (!config.strategy_v2 && race.arm != StrategyArm::None && window.is_none())
            .then(|| {
                let active: Vec<bool> = (0..n)
                    .map(|i| race.arm.has(i) && race.field[i].class != RaceClass::Road)
                    .collect();
                StrategyWiring::new(
                    StrategyAi::new(
                        StrategyConfig::race_default(),
                        rules,
                        rules.call_s / world.track().length(),
                        &Rng::from_seed(seed).derive("strategy"),
                        &active,
                    ),
                    n,
                )
            });
        let mut results = CheckerResults::new(config.total_laps, config.pit_call_policy);
        for p in &race.parts {
            results.mandatory[p.cars.clone()].fill(mandatory_window(p.config.pit_call_policy));
        }
        let road = (race.parts.iter()).find(|p| p.class == RaceClass::Road && !rain);

        let incident_layout = super::IncidentLayout::from_course(course);
        let incident_capture = if config.incident_log {
            Some(
                super::IncidentCapture::new(&world, config.stewards, incident_layout)
                    .map_err(SessionError::IncidentCapture)?,
            )
        } else {
            None
        };
        Ok(RaceSession {
            world,
            incident_layout,
            incident_capture,
            rc,
            wiring,
            pit,
            strategy,
            pit_def,
            rules,
            arm: race.arm,
            green_tick: None,
            road_grid: road.map_or(0..0, |p| p.cars.clone()),
            classes: race.parts.clone(),
            class_rules: ClassRules::default(),
            last_class_flags: vec![None; n],
            last_blue: vec![None; n],
            cross: vec![Vec::new(); n],
            results,
            compound_id: consumables(race.parts[0].class, rain).compound_id,
            strategy_v2: race.config.strategy_v2,
            scheduled_retire: Vec::new(),
            hazard_decided: vec![false; n],
            hazard_latched: vec![false; n],
            hold_start: vec![None; n],
            retire_tick: vec![None; n],
            last_hazards: [false; CARS],
            decision_prev: vec![""; n],
            passes: Vec::new(),
            pass_watch: config.racecraft_v2.then(Default::default),
            incident_flags: config.incident_flags,
            spectator_stall_review: config.incident_flags,
            player: None,
            #[cfg(feature = "snapshot-tools")]
            snapshot_carry_over: false,
            #[cfg(feature = "snapshot-tools")]
            snapshot_inputs: None,
        })
    }

    /// The classes of a mixed race, the fastest first; empty for a race of one class.
    pub fn classes(&self) -> &[ClassPart] {
        &self.classes
    }

    /// Place in its own class of every car: the order of [`RaceSession::classification`] with the
    /// other class left out. The place itself for a race of one class. The flag falls for the faster
    /// class: a car still running with as many laps as a flagged one of its class is in front of it.
    pub fn class_positions(&self) -> Vec<u32> {
        let mut place = vec![0; self.cars()];
        let mut count = vec![0; self.classes.len().max(1)];
        let mut order = self.classification();
        if self.classes.len() > 1 {
            order.sort_by_key(|&car| match self.checker_crossing(car) {
                Some((laps, _)) => (false, Reverse(laps), true),
                None => {
                    // Over the line without a result (no required stop): behind, like a retired car.
                    let out = self.rc.is_retired(car) || self.results.seen[car];
                    let laps = self.world.vehicles()[car].laps_completed;
                    (out, Reverse(if out { 0 } else { laps }), false)
                }
            });
        }
        for car in order {
            let k = self.class_of(car).unwrap_or(0);
            count[k] += 1;
            place[car] = count[k];
        }
        place
    }

    /// Whether the two cars are of different classes.
    pub fn other_class(&self, a: usize, b: usize) -> bool {
        self.class_of(a) != self.class_of(b)
    }

    /// Which of [`RaceSession::classes`] `car` is in.
    fn class_of(&self, car: usize) -> Option<usize> {
        self.classes.iter().position(|p| p.cars.contains(&car))
    }

    /// The blue flags of the last tick for a car of the faster class, whether or not
    /// [`ClassRules::flag_moves_aside`] let them reach the driver. Empty for a race of one class.
    pub fn class_flags(&self) -> &[Option<BlueFlagSignal>] {
        &self.last_class_flags
    }

    /// Measurements only: other [`ClassRules`] than the race has. Before the first tick.
    #[doc(hidden)]
    pub fn set_class_rules(&mut self, rules: ClassRules) {
        self.class_rules = rules;
        #[cfg(feature = "snapshot-tools")]
        if self.sim_tick() == 0 {
            if let Some(inputs) = &mut self.snapshot_inputs {
                inputs.set_class_rules(rules);
            }
        }
    }

    /// Records the signals `between` the classes, adds them to `batch` where the drivers are to obey
    /// them, and tells the drivers which cars they do not race. Nothing in a race of one class.
    pub(crate) fn sort_class_signals(
        &mut self,
        batch: &mut [Option<BlueFlagSignal>],
        between: Vec<Option<BlueFlagSignal>>,
    ) {
        if self.classes.len() < 2 {
            return;
        }
        if self.class_rules.flag_moves_aside {
            for (slot, class) in batch.iter_mut().zip(&between) {
                // Numbers of their own: the driver tells the episodes apart by them.
                *slot = slot.or(class.map(|f| BlueFlagSignal {
                    episode: f.episode + (1 << 32),
                    ..f
                }));
            }
        }
        self.last_class_flags = between;
        if self.class_rules.no_racing_between_classes {
            // The drivers tell a lapped car by the lap counts of the timing screen. From the second
            // racing lap on, the faster class shows as laps ahead: by then a driver no longer asks
            // whether the race has only just begun.
            // Every class shows as laps ahead of the ones slower than itself.
            let slowest = self.classes.len() - 1;
            for (k, p) in self.classes[..slowest].iter().enumerate() {
                for i in p.cars.clone() {
                    if self.world.vehicles()[i].laps_completed == 2 {
                        let credit = CLASS_LAPS * (slowest - k) as u32;
                        self.world.set_lap_credit(VehicleId(i), credit);
                    }
                }
            }
        }
    }
}

/// The bay of car `i` of class `p` beside Formula cars: these take the bays from the pit exit back,
/// the others those before them, car after car across their classes.
fn formula_pair_box(formula_cars: usize, p: &ClassPart, i: usize) -> u32 {
    if p.class == RaceClass::Formula {
        (CARS - 1 - i) as u32
    } else {
        (i - formula_cars) as u32
    }
}

/// The pit lane of a mixed race: one lane, and for each class its own window, service and teams.
fn mixed_pits(
    race: &Resolved,
    seed: u64,
    rain: bool,
    pit_def: PitLaneDef,
    world: &World,
    rules: crate::PitRules,
) -> PitWiring {
    let n = race.field.len();
    let mut plan = PitPlan::for_field(&Rng::from_seed(seed).derive("pits"), n, RACE_STOP_LAPS);
    plan.stop_lap.fill(u32::MAX);
    let formula = race.parts[0].class == RaceClass::Formula;
    let min_stop = |class| {
        if class == RaceClass::Formula {
            3.0
        } else {
            9.5
        }
    };
    for p in &race.parts {
        for i in p.cars.clone() {
            let extra = plan.tyre_time_s[i] - 22.0;
            plan.tyre_time_s[i] = min_stop(p.class)
                + if p.class == RaceClass::Formula {
                    (extra * 0.10).clamp(0.0, 0.60)
                } else {
                    (extra * 0.4).clamp(0.0, 1.8)
                };
            if formula {
                plan.box_index[i] = formula_pair_box(race.parts[0].cars.len(), p, i);
            }
            if let PitCallPolicy::Laps { last, .. } = p.config.pit_call_policy {
                plan.stop_lap[i] = race.wear.as_ref().map_or(last, |w| w.last_lap[i]);
            }
        }
    }
    let mut pit = PitWiring::new(world, pit_def, rules, plan);
    if race.config.strategy_v2 {
        pit.strategy_v2 = Some(crate::team_strategy_v2::TeamStrategyV2::new(race, seed));
    }
    pit.call_policy = race.config.pit_call_policy;
    pit.refuel = race.wear.as_ref().and_then(|w| w.refuel_plan());
    if let Some(w) = &race.wear {
        pit.refuel_s_per_kg.clone_from(&w.refuel_s_per_kg);
    }
    pit.ctl.set_fast_lane_release_forecast(true);
    pit.ctl.set_swept_release_forecast(true);
    for (k, p) in race.parts.iter().enumerate() {
        let single_seater = p.class == RaceClass::Formula;
        let own = consumables(p.class, rain);
        let policy = p.config.pit_call_policy;
        pit.ctl
            .set_class_rules(p.cars.clone(), policy, min_stop(p.class), single_seater);
        if rain || p.class == RaceClass::Road {
            pit.fit_temp_c[p.cars.clone()].fill(own.start_tyre_temp_c);
        }
        let Some((first, last)) = policy.window() else {
            continue;
        };
        let mut team = team_pit::TeamPit::new(
            pit_def,
            first,
            last,
            min_stop(p.class),
            rain,
            own.compound.map_or(90.0, |c| c.t_opt_c),
            single_seater,
        );
        let mut stint = team_pit::Stint::product(last);
        if let Some(w) = &race.wear {
            stint.wear_scale[..n].copy_from_slice(&w.tyre_scale);
            stint.last[..n].copy_from_slice(&w.last_lap);
            stint.lap_scale = 8.0 / f64::from(p.laps);
        }
        if matches!(policy, PitCallPolicy::Optional { .. }) {
            stint.optional = Some((p.laps, race_setup::K_WEAR_S_PER_LAP));
        }
        team.set_stint(stint);
        team.set_cars(p.cars.clone());
        if k == 0 {
            pit.team_strategy = Some(team);
        } else {
            pit.other_classes.push(team);
        }
    }
    pit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race_setup::{check, pit_window, resolve, GridOrder, GT3_MODEL_COUNT};
    use crate::ROAD_FAMILY_COUNT;

    fn mixed(mix: MixPair, laps: u32, n: u32) -> RaceSetup {
        RaceSetup {
            class: RaceClass::Mixed,
            mix,
            laps,
            field_size: n,
            ..RaceSetup::default()
        }
    }

    const PAIRS: [MixPair; 3] = [MixPair::Gt3Road, MixPair::FormulaGt3, MixPair::FormulaRoad];

    #[test]
    fn the_faster_class_is_in_front_and_each_has_its_own_race() {
        for mix in PAIRS {
            for laps in 3..=30 {
                for rain in [false, true] {
                    for n in [2, 7, 24] {
                        let mut s = mixed(mix, laps, n);
                        s.conditions.rain = rain;
                        let r = resolve(&s, 5).unwrap_or_else(|e| panic!("{mix:?} {laps}: {e:?}"));
                        assert_eq!(r.class, RaceClass::Mixed);
                        assert_eq!(r.field.len(), n as usize);
                        assert_eq!(r.start_fuel_kg.len(), n as usize);
                        let &[fast, slow] = mix.classes() else {
                            panic!("a pair")
                        };
                        let [a, b] = r.parts.as_slice() else {
                            panic!("two classes")
                        };
                        assert_eq!((a.class, b.class), (fast, slow));
                        assert_eq!(a.cars, 0..n.div_ceil(2) as usize);
                        assert_eq!(b.cars, a.cars.end..n as usize);
                        assert_eq!(a.config, r.config);
                        assert_eq!(a.laps, laps);
                        assert!((1..=laps).contains(&b.laps));
                        for p in &r.parts {
                            assert!(r.field[p.cars.clone()].iter().all(|c| c.class == p.class));
                            assert_eq!(p.config.total_laps, p.laps);
                            if laps > 5 {
                                let (first, last) = pit_window(p.laps);
                                let want = PitCallPolicy::Laps { first, last };
                                assert_eq!(p.config.pit_call_policy, want);
                                assert!(last < p.laps, "{mix:?} {laps}");
                            }
                        }
                        assert_eq!(r.wear.is_some(), laps >= 8);
                        if let Some(w) = &r.wear {
                            assert_eq!(w.tyre_scale.len(), n as usize);
                            assert_eq!(w.burn_scale.len(), n as usize);
                            assert_eq!(w.last_lap.len(), n as usize);
                            assert_eq!(w.refuel_s_per_kg.len(), n as usize);
                        }
                    }
                }
            }
        }
        let eight = resolve(&mixed(MixPair::Gt3Road, 8, 24), 5).unwrap();
        assert_eq!(eight.parts[1].laps, 6);
        assert_eq!(
            eight.parts[1].config.pit_call_policy,
            PitCallPolicy::Laps { first: 2, last: 4 }
        );
    }

    #[test]
    fn counts_split_the_field_as_told() {
        let mut gt3 = [0; GT3_MODEL_COUNT];
        gt3[1] = 5;
        let mut road = [0; ROAD_FAMILY_COUNT];
        road[4] = 3;
        let counts = |mix, n, gt3_counts, road_counts| RaceSetup {
            lineup: Lineup::Counts,
            gt3_counts,
            road_counts,
            ..mixed(mix, 8, n)
        };
        let none = [0; ROAD_FAMILY_COUNT];
        let r = resolve(&counts(MixPair::Gt3Road, 8, gt3, road), 1).unwrap();
        assert_eq!(r.parts[1].cars, 5..8);
        assert!(r.field[..5].iter().all(|c| c.model == 1));
        assert!(r.field[5..].iter().all(|c| c.model == 4));
        // Formula cars are the rest of the field.
        let r = resolve(&counts(MixPair::FormulaGt3, 12, gt3, none), 1).unwrap();
        assert_eq!(r.parts[0].cars, 0..7);
        for (s, why) in [
            (
                counts(MixPair::Gt3Road, 9, gt3, road),
                Reason::CountsDoNotAddUp,
            ),
            (
                counts(MixPair::Gt3Road, 5, gt3, none),
                Reason::CountsDoNotAddUp,
            ),
            (
                counts(MixPair::FormulaGt3, 5, gt3, none),
                Reason::CountsDoNotAddUp,
            ),
            (
                counts(MixPair::FormulaGt3, 12, gt3, road),
                Reason::CountsDoNotAddUp,
            ),
            (
                counts(MixPair::FormulaGt3, 4, gt3, none),
                Reason::CountsDoNotAddUp,
            ),
            (mixed(MixPair::Gt3Road, 8, 1), Reason::OutOfRange),
        ] {
            assert_eq!(resolve(&s, 1).unwrap_err(), why);
        }
        // Shuffled stays inside the class.
        let s = RaceSetup {
            grid: GridOrder::Shuffled,
            ..mixed(MixPair::Gt3Road, 8, 24)
        };
        let r = resolve(&s, 1).unwrap();
        assert!(r.field[..12].iter().all(|c| c.class == RaceClass::Gt3));
        let long = mixed(MixPair::Gt3Road, 30, 24);
        assert_eq!(check(&long, 1, 0), Ok(()));
        assert_eq!(check(&long, 1, 20_000), Err(Reason::RecordingTooLong));
    }

    #[test]
    fn every_pair_starts_and_places_are_counted_by_class() {
        for (mix, rain) in [
            (MixPair::Gt3Road, true),
            (MixPair::FormulaGt3, false),
            (MixPair::FormulaRoad, false),
        ] {
            let mut s = mixed(mix, 8, 14);
            s.conditions.rain = rain;
            let race = resolve(&s, 3).unwrap();
            let mut session = RaceSession::new_from_resolved(
                include_str!("../../../assets/tracks/aoyama_ring.track.json"),
                include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
                include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
                3,
                &race,
            )
            .unwrap();
            assert_eq!(session.class_positions()[..7], [1, 2, 3, 4, 5, 6, 7]);
            assert_eq!(session.class_positions()[7..], [1, 2, 3, 4, 5, 6, 7]);
            assert!(session.other_class(6, 7) && !session.other_class(7, 13));
            session.step(60 * 30);
            let places = session.class_positions();
            for part in session.classes() {
                let mut own = places[part.cars.clone()].to_vec();
                own.sort_unstable();
                assert_eq!(own, [1, 2, 3, 4, 5, 6, 7]);
            }
            for (i, e) in session.world().vehicles().iter().enumerate() {
                assert!(e.vehicle.state().forward_speed() > 10.0, "{mix:?} car {i}");
            }
        }
    }

    /// The first three races (`06-stage4-measurements.md`, 3): nobody did more laps than planned for.
    #[test]
    fn fuel_covers_the_laps_the_quick_models_do() {
        assert!(most_laps(RaceClass::Formula, RaceClass::Road, 8, false, 0, None) >= 6);
        assert!(most_laps(RaceClass::Gt3, RaceClass::Road, 8, true, 14, None) >= 7);
        for mix in PAIRS {
            for laps in 10..=30 {
                let r = resolve(&mixed(mix, laps, 24), 5).unwrap();
                let w = r.wear.as_ref().unwrap();
                for i in 0..24 {
                    let slow = i >= 12;
                    let planned = r.parts[usize::from(slow)].laps;
                    assert!(
                        (planned..=laps).contains(&w.fuel_laps[i]),
                        "{mix:?} {laps} car {i}"
                    );
                    let kg = w.refuel_per_lap_kg.as_ref().unwrap()[i];
                    if kg > 0.0 {
                        let need = kg * f64::from(w.fuel_laps[i] + 1);
                        let most = r.start_fuel_kg[i] + race_setup::REFUEL_MAX_KG;
                        assert!(most >= need, "{mix:?} {laps} car {i}: {most} < {need}");
                    }
                }
            }
        }
    }

    #[test]
    fn uneven_fields_have_a_place_and_a_bay_for_everybody() {
        let mut road = [0; ROAD_FAMILY_COUNT];
        for few in [1, 23] {
            road[3] = few;
            let s = RaceSetup {
                lineup: Lineup::Counts,
                road_counts: road,
                ..mixed(MixPair::FormulaRoad, 8, 24)
            };
            let race = resolve(&s, 3).unwrap();
            let formula = race.parts[0].cars.len();
            let mut bays: Vec<u32> = (race.parts.iter())
                .flat_map(|p| p.cars.clone().map(move |i| formula_pair_box(formula, p, i)))
                .collect();
            bays.sort_unstable();
            assert!(bays.into_iter().eq(0..24));
            let session = RaceSession::new_from_resolved(
                include_str!("../../../assets/tracks/aoyama_ring.track.json"),
                include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
                include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
                3,
                &race,
            )
            .unwrap();
            let s: Vec<f64> = (session.world().vehicles().iter())
                .map(|e| e.coord.s)
                .collect();
            for i in 0..24 {
                assert!((0..i).all(|j| (s[i] - s[j]).abs() > 1.0), "grid {i}");
            }
        }
    }

    fn session(race: &Resolved, seed: u64) -> RaceSession {
        RaceSession::new_from_resolved(
            include_str!("../../../assets/tracks/aoyama_ring.track.json"),
            include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
            include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
            seed,
            race,
        )
        .unwrap()
    }

    #[test]
    fn three_classes_each_have_their_own_race() {
        let mix = MixPair::FormulaGt3Road;
        let all = [RaceClass::Formula, RaceClass::Gt3, RaceClass::Road];
        for laps in 3..=30 {
            for rain in [false, true] {
                for (n, sizes) in [(3, [1, 1, 1]), (7, [3, 2, 2]), (24, [8, 8, 8])] {
                    let mut s = mixed(mix, laps, n);
                    s.conditions.rain = rain;
                    let r = resolve(&s, 5).unwrap_or_else(|e| panic!("{laps} {n}: {e:?}"));
                    assert_eq!(r.field.len(), n as usize);
                    assert_eq!(r.start_fuel_kg.len(), n as usize);
                    let got: Vec<_> = r.parts.iter().map(|p| (p.class, p.cars.len())).collect();
                    assert_eq!(got, all.into_iter().zip(sizes).collect::<Vec<_>>());
                    for (k, p) in r.parts.iter().enumerate() {
                        assert_eq!(p.cars.start, sizes[..k].iter().sum::<usize>());
                        assert!(r.field[p.cars.clone()].iter().all(|c| c.class == p.class));
                        assert!((1..=laps).contains(&p.laps));
                        assert_eq!(p.config.total_laps, p.laps);
                        if laps > 5 {
                            let (first, last) = pit_window(p.laps);
                            assert_eq!(
                                p.config.pit_call_policy,
                                PitCallPolicy::Laps { first, last }
                            );
                        }
                    }
                    if let Some(w) = &r.wear {
                        for len in [w.tyre_scale.len(), w.burn_scale.len(), w.last_lap.len()] {
                            assert_eq!(len, n as usize);
                        }
                        assert_eq!(w.refuel_s_per_kg.len(), n as usize);
                    }
                }
            }
        }
        assert_eq!(
            resolve(&mixed(mix, 8, 2), 1).unwrap_err(),
            Reason::OutOfRange
        );
        let none = RaceSetup {
            lineup: Lineup::Counts,
            ..mixed(mix, 8, 24)
        };
        assert_eq!(resolve(&none, 1).unwrap_err(), Reason::CountsDoNotAddUp);
    }

    #[test]
    fn three_classes_have_a_place_and_a_bay_in_either_order() {
        use crate::race_setup::resolve_qualified;
        let mut gt3 = [0; GT3_MODEL_COUNT];
        let mut road = [0; ROAD_FAMILY_COUNT];
        // (GT3, road); Formula is the rest.
        for (g, d) in [(8, 8), (1, 1), (22, 1), (1, 22), (12, 11)] {
            gt3[0] = g;
            road[3] = d;
            let s = RaceSetup {
                lineup: Lineup::Counts,
                gt3_counts: gt3,
                road_counts: road,
                ..mixed(MixPair::FormulaGt3Road, 8, 24)
            };
            let race = resolve(&s, 3).unwrap();
            let formula = race.parts[0].cars.len();
            let mut bays: Vec<u32> = (race.parts.iter())
                .flat_map(|p| p.cars.clone().map(move |i| formula_pair_box(formula, p, i)))
                .collect();
            bays.sort_unstable();
            assert!(bays.into_iter().eq(0..24));
            // The fast classes in front, then the slow ones.
            let reversed: Vec<u32> = {
                let mut at = 0;
                let mut grid = vec![0; 24];
                for p in race.parts.iter().rev() {
                    for car in p.cars.clone() {
                        grid[car] = at;
                        at += 1;
                    }
                }
                grid
            };
            let slow_first = resolve_qualified(
                &RaceSetup {
                    qualifying: true,
                    ..s
                },
                3,
                &reversed,
            )
            .unwrap();
            for race in [&race, &slow_first] {
                let session = session(race, 3);
                let at: Vec<f64> = (session.world().vehicles().iter())
                    .map(|e| e.coord.s)
                    .collect();
                for i in 0..24 {
                    assert!((0..i).all(|j| (at[i] - at[j]).abs() > 1.0), "grid {i}");
                }
            }
        }
    }

    #[test]
    fn three_classes_start_and_count_their_own_places() {
        let race = resolve(&mixed(MixPair::FormulaGt3Road, 8, 12), 3).unwrap();
        let mut session = session(&race, 3);
        assert_eq!(
            session.class_positions(),
            [1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4]
        );
        assert!(session.other_class(3, 4) && session.other_class(7, 8));
        assert!(session.other_class(0, 11) && !session.other_class(8, 11));
        session.step(60 * 30);
        let places = session.class_positions();
        for part in session.classes() {
            let mut own = places[part.cars.clone()].to_vec();
            own.sort_unstable();
            assert_eq!(own, [1, 2, 3, 4]);
        }
        for (i, e) in session.world().vehicles().iter().enumerate() {
            assert!(e.vehicle.state().forward_speed() > 10.0, "car {i}");
        }
    }

    /// Cars along the road, pole first: an empty row, two slots, between the classes and only there.
    #[test]
    fn three_classes_leave_a_row_between_them() {
        for n in [3, 7, 24] {
            let race = resolve(&mixed(MixPair::FormulaGt3Road, 8, n), 3).unwrap();
            let session = session(&race, 3);
            let track = session.world().track();
            let at: Vec<f64> = (session.world().vehicles().iter())
                .map(|e| e.coord.s)
                .collect();
            let steps: Vec<f64> = (1..n as usize)
                .map(|i| track.signed_delta_s(at[i], at[i - 1]))
                .collect();
            let ends: Vec<usize> = race.parts[..2].iter().map(|p| p.cars.end).collect();
            for (i, step) in steps.iter().enumerate() {
                let want = if ends.contains(&(i + 1)) { 3.0 } else { 1.0 };
                assert!(
                    // A slot is 8 m along the road.
                    (step - 8.0 * want).abs() < 0.5,
                    "{n} cars, {i}: {steps:?}"
                );
            }
        }
    }

    #[test]
    fn small_fields_of_three_classes_have_their_own_bays() {
        for n in [3, 7, 23] {
            let race = resolve(&mixed(MixPair::FormulaGt3Road, 8, n), 3).unwrap();
            let formula = race.parts[0].cars.len();
            let mut bays: Vec<u32> = (race.parts.iter())
                .flat_map(|p| p.cars.clone().map(move |i| formula_pair_box(formula, p, i)))
                .collect();
            bays.sort_unstable();
            bays.dedup();
            assert_eq!(bays.len(), n as usize);
        }
    }

    /// The flag of a class is only ever for a faster one.
    #[test]
    fn three_classes_flag_only_for_faster_cars() {
        use crate::race_setup::resolve_qualified;
        let setup = RaceSetup {
            qualifying: true,
            ..mixed(MixPair::FormulaGt3Road, 8, 12)
        };
        // The slow classes in front, so that the fast ones come up behind them at once.
        let grid: Vec<u32> = [8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3].into();
        let race = resolve_qualified(&setup, 3, &grid).unwrap();
        let mut session = session(&race, 3);
        let class = |car: usize| race.parts.iter().position(|p| p.cars.contains(&car));
        let mut seen = 0;
        for _ in 0..(60 * 150) {
            session.step(1);
            for (car, flag) in session.class_flags().iter().enumerate() {
                if let Some(f) = flag {
                    let passer = f.passer as usize;
                    assert!(class(passer) < class(car), "car {car} flagged for {passer}");
                    seen += 1;
                }
            }
        }
        assert!(seen > 0, "no flag in the run");
    }

    #[test]
    fn three_classes_each_get_good_drivers() {
        let all: Vec<usize> = (0..24).collect();
        for sizes in [[8, 8, 8], [1, 1, 22], [22, 1, 1], [12, 8, 4]] {
            let mut order = share_drivers(&all, &sizes);
            let mut at = 0;
            for size in sizes {
                assert!(order[at..at + size].is_sorted(), "{sizes:?}");
                at += size;
            }
            order.sort_unstable();
            assert_eq!(order, all);
        }
        // Each of three equal classes gets one of the three best.
        let order = share_drivers(&all, &[8, 8, 8]);
        let mut best = [order[0], order[8], order[16]];
        best.sort_unstable();
        assert_eq!(best, [0, 1, 2]);
    }

    #[test]
    fn both_classes_get_good_drivers() {
        let all: Vec<usize> = (0..24).collect();
        let order = share_drivers(&all, &[12, 12]);
        assert_eq!(order[..3], [0, 2, 4]);
        assert_eq!(order[12..15], [1, 3, 5]);
        for faster in 1..24 {
            let mut order = share_drivers(&all, &[faster, 24 - faster]);
            assert_eq!(order[0], 0);
            assert!(order[..faster].is_sorted() && order[faster..].is_sorted());
            order.sort_unstable();
            assert_eq!(order, all);
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
