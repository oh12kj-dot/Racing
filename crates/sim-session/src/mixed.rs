//! Two classes in one race (`docs/race-setup/2026-12-27/DESIGN-CONTRACT.md`, chapters 11 and 17).
//!
//! Each class is resolved as the single-class race it would be, over the laps it will really do,
//! and the two are put on one grid with the faster class in front. Nothing here is read by a race
//! of one class.

use crate::race_setup::{resolve_class, Lineup, PitChoice, RaceClass, RaceSetup, Reason, Resolved};
use crate::{
    mandatory_window, race_config, race_drivers, race_rules, race_setup, road_specs, team_pit,
    CheckerResults, Pb2Config, PitCallPolicy, PitWiring, RaceSession, SessionError, StageCWiring,
    StrategyArm, StrategyWiring, CARS, GRID_D_LAT_M, RACE_STOP_LAPS, REAL_GRID_POSITION_M,
};
use sim_core::{
    BlueFlagSignal, ConsumablesConfig, DriverModel, PitLaneDef, RacingLine, VehicleId, World,
};
use sim_math::Rng;
use sim_race::{GridSpec, PitPlan, RaceControl, RaceState, StrategyAi, StrategyConfig};
use sim_track::surface::SurfaceCondition;
use sim_track::{Track, TrackIoError};
use sim_vehicle::VehicleParams;
use std::cmp::Reverse;
use std::ops::Range;

/// Which two classes meet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MixPair {
    /// GT3 and the road cars.
    #[default]
    Gt3Road,
    /// Formula and GT3.
    FormulaGt3,
    /// Formula and the road cars.
    FormulaRoad,
}

impl MixPair {
    /// The faster class, then the slower one.
    pub fn classes(self) -> (RaceClass, RaceClass) {
        match self {
            MixPair::Gt3Road => (RaceClass::Gt3, RaceClass::Road),
            MixPair::FormulaGt3 => (RaceClass::Formula, RaceClass::Gt3),
            MixPair::FormulaRoad => (RaceClass::Formula, RaceClass::Road),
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

/// Laps the slower class does while the faster one does `laps`.
pub fn slower_class_laps(pair: MixPair, laps: u32, rain: bool) -> u32 {
    let (fast, slow) = pair.classes();
    (f64::from(laps) * field_lap_s(fast, rain) / field_lap_s(slow, rain)).ceil() as u32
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
fn most_laps(pair: MixPair, laps: u32, rain: bool, model: usize) -> u32 {
    let (fast, slow) = pair.classes();
    let race_s = f64::from(laps) * field_lap_s(fast, rain) * 1.10 + 45.0;
    let own = lone_lap_s(slow, rain)[model] * 0.97;
    ((race_s / own) as u32 + 1).min(laps)
}

/// Cars of the faster and of the slower class.
fn split(setup: &RaceSetup) -> Result<(u32, u32), Reason> {
    let n = setup.field_size;
    if n < 2 {
        return Err(Reason::OutOfRange);
    }
    let (fast, slow) = setup.mix.classes();
    if setup.lineup != Lineup::Counts {
        return Ok((n.div_ceil(2), n / 2));
    }
    let gt3: u32 = setup.gt3_counts.iter().map(|&c| u32::from(c)).sum();
    let road: u32 = setup.road_counts.iter().map(|&c| u32::from(c)).sum();
    // Formula cars have no models to count: they are what is left of the field.
    let formula = n.checked_sub(gt3 + road).ok_or(Reason::CountsDoNotAddUp)?;
    let of = |class| match class {
        RaceClass::Formula => formula,
        RaceClass::Road => road,
        _ => gt3,
    };
    let (a, b) = (of(fast), of(slow));
    if a == 0 || b == 0 || a + b != n {
        return Err(Reason::CountsDoNotAddUp);
    }
    Ok((a, b))
}

/// The race of a mixed `setup`; `pit` is its pit rule, never [`PitChoice::Auto`].
pub(crate) fn resolve_mixed(
    setup: &RaceSetup,
    pit: PitChoice,
    seed: u64,
    scaled: bool,
    grid: Option<&[u32]>,
) -> Result<Resolved, Reason> {
    let (a, b) = split(setup)?;
    // Each class plans by its places within the class.
    let places = |cars: Range<usize>| {
        grid.map(|g| {
            let own = &g[cars];
            let first = own.iter().copied().min().unwrap_or(0);
            own.iter().map(|p| p - first).collect::<Vec<u32>>()
        })
    };
    let (first_places, second_places) =
        (places(0..a as usize), places(a as usize..(a + b) as usize));
    let (fast, slow) = setup.mix.classes();
    let rain = setup.conditions.rain;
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
        resolve_class(&own, pit, setup.laps, fuel_laps, seed, scaled, places)
    };
    let laps = slower_class_laps(setup.mix, setup.laps, rain);
    let mut race = part(
        fast,
        a,
        setup.laps,
        seed,
        &|_| setup.laps,
        first_places.as_deref(),
    )?;
    // Its own draws: the two classes do not plan alike.
    let other = Rng::from_seed(seed).derive("slower_class").next_u64();
    let second = part(
        slow,
        b,
        laps,
        other,
        &|model| most_laps(setup.mix, setup.laps, rain, model),
        second_places.as_deref(),
    )?;

    race.class = RaceClass::Mixed;
    race.field.extend(second.field);
    race.start_fuel_kg.extend(second.start_fuel_kg);
    if let (Some(w), Some(x)) = (race.wear.as_mut(), second.wear) {
        w.append(x);
    }
    let n = race.field.len();
    race.parts
        .extend(second.parts.into_iter().map(|p| ClassPart {
            cars: a as usize..n,
            ..p
        }));
    Ok(race)
}

/// Shares the drivers, best first, between the classes: each gets its share of the good ones.
/// Returns the order in which they take the grid.
pub(crate) fn share_drivers<T: Clone>(drivers: &[T], faster: usize) -> Vec<T> {
    let n = drivers.len();
    let mine = |j: usize| ((j + 1) * faster).div_ceil(n) > (j * faster).div_ceil(n);
    let (a, b): (Vec<usize>, Vec<usize>) = (0..n).partition(|&j| mine(j));
    a.into_iter().chain(b).map(|j| drivers[j].clone()).collect()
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
    /// Builds a race of two classes. Every class is set up as [`RaceSession::build`] sets up its
    /// own race; what a field shares (the road, race control, the pit lane) is there once.
    pub(crate) fn build_mixed(
        track_json: &str,
        pit_json: &str,
        seed: u64,
        race: &Resolved,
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
        if !pit_def.is_valid(track.length()) {
            return Err(SessionError::Pit(
                "definition invalid for this track".into(),
            ));
        }
        let specs: Vec<Vec<VehicleParams>> = race.parts.iter().map(|p| specs_of(p.class)).collect();

        let mut world = World::with_surface_condition(track, config.surface_condition);
        world.enable_overtaking_foundation();
        let lines: Vec<(&[VehicleParams], Option<f64>)> = (race.parts.iter().zip(&specs))
            .map(|(p, s)| (s.as_slice(), planning_grip(p.class, rain)))
            .collect();
        world
            .attach_class_lines(&lines, RacingLine::DEFAULT_STEP_M)
            .map_err(SessionError::OvertakingLine)?;
        config.apply_world_settings(&mut world);
        world.set_consumables(Some(consumables(race.parts[0].class, rain)));
        world.enable_pit_lane(pit_def, &specs.concat());

        // One grid with an empty row between the classes. Formula cars line up in the two columns
        // of the track, the others beside their racing line, as in their own races.
        let slots = |straight: bool| {
            let track = world.track();
            let line = world.racing_line().expect("lines attached");
            let (corridor, trajectory) = (line.corridor(), line.trajectory());
            let largest = |of: fn(&VehicleParams) -> f64| {
                specs.iter().flatten().map(of).fold(0.0_f64, f64::max)
            };
            sim_race::build_grid_with_row_spacing(
                track,
                GridSpec {
                    n: n + CLASS_GAP_SLOTS,
                    car_length: largest(|p| p.dimensions.length),
                    car_width: largest(|p| p.dimensions.width),
                    d_lat: GRID_D_LAT_M,
                    start_finish_s: track.start_finish_s(),
                },
                Some(2.0 * REAL_GRID_POSITION_M),
                |s| if straight { 0.0 } else { trajectory.t_at(s) },
                |s| corridor.white_bounds(s),
            )
            .map_err(SessionError::Grid)
        };
        let (beside_line, straight) = (slots(false)?, slots(true)?);

        let race_rng = Rng::from_seed(seed);
        let models: Vec<DriverModel> = race_drivers(config, seed, n, Some(race))
            .into_iter()
            .map(|(_, m)| m)
            .collect();

        // The empty row comes after the class that is in front.
        let position = |i: usize| race.grid.as_ref().map_or(i, |g| g[i] as usize);
        let faster = race.parts[0].cars.end;
        let fast_in_front = (0..faster).any(|i| position(i) == 0);
        let front = if fast_in_front { faster } else { n - faster };
        for (k, p) in race.parts.iter().enumerate() {
            let own = consumables(p.class, rain);
            world.set_planning_grip(planning_grip(p.class, rain));
            for i in p.cars.clone() {
                let at = position(i);
                let slot = at + usize::from(at >= front) * CLASS_GAP_SLOTS;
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

        let reaction_times: Vec<f64> = models.iter().map(|m| m.reaction_time).collect();
        let mut rc = RaceControl::new(&reaction_times, race_config(config.total_laps));
        rc.try_transition(RaceState::Gridded).expect("Gridded");
        rc.try_transition(RaceState::Countdown).expect("Countdown");
        let mut wiring = StageCWiring::new(&world).map_err(SessionError::Wiring)?;
        let pace: Vec<u8> = (0..n).map(|i| u8::from(i < faster)).collect();
        let mut between = StageCWiring::new(&world)
            .map_err(SessionError::Wiring)?
            .authority;
        between.set_class_pace(pace.clone(), true);
        wiring.authority.set_class_pace(pace, false);
        wiring.between_classes = Some(between);

        let pit = mixed_pits(race, seed, rain, pit_def, &world);
        let rules = race_rules();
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

        let incident_capture = if config.incident_log {
            Some(
                super::IncidentCapture::new(&world, config.stewards)
                    .map_err(SessionError::IncidentCapture)?,
            )
        } else {
            None
        };
        Ok(RaceSession {
            world,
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

    /// The classes of a race of two, the faster one first; empty for a race of one class.
    pub fn classes(&self) -> &[ClassPart] {
        &self.classes
    }

    /// Place in its own class of every car: the order of [`RaceSession::classification`] with the
    /// other class left out. The place itself for a race of one class. The flag falls for the faster
    /// class: a car still running with as many laps as a flagged one of its class is in front of it.
    pub fn class_positions(&self) -> Vec<u32> {
        let mut place = vec![0; self.cars()];
        let mut count = [0; 2];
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
            let k = usize::from(self.classes.get(1).is_some_and(|p| p.cars.contains(&car)));
            count[k] += 1;
            place[car] = count[k];
        }
        place
    }

    /// Whether the two cars are of different classes.
    pub fn other_class(&self, a: usize, b: usize) -> bool {
        let slower = |i| self.classes.get(1).is_some_and(|p| p.cars.contains(&i));
        slower(a) != slower(b)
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
            for i in self.classes[0].cars.clone() {
                if self.world.vehicles()[i].laps_completed == 2 {
                    self.world.set_lap_credit(VehicleId(i), CLASS_LAPS);
                }
            }
        }
    }
}

/// The bay of car `i` of class `p` beside Formula cars: these take the bays from the pit exit back,
/// the others those before them.
fn formula_pair_box(p: &ClassPart, i: usize) -> u32 {
    if p.class == RaceClass::Formula {
        (CARS - 1 - i) as u32
    } else {
        (i - p.cars.start) as u32
    }
}

/// The pit lane of a mixed race: one lane, and for each class its own window, service and teams.
fn mixed_pits(
    race: &Resolved,
    seed: u64,
    rain: bool,
    pit_def: PitLaneDef,
    world: &World,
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
                plan.box_index[i] = formula_pair_box(p, i);
            }
            if let PitCallPolicy::Laps { last, .. } = p.config.pit_call_policy {
                plan.stop_lap[i] = race.wear.as_ref().map_or(last, |w| w.last_lap[i]);
            }
        }
    }
    let mut pit = PitWiring::new(world, pit_def, race_rules(), plan);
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
            pit.second_class = Some(team);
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
                        let (fast, slow) = mix.classes();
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
        assert!(most_laps(MixPair::FormulaRoad, 8, false, 0) >= 6);
        assert!(most_laps(MixPair::Gt3Road, 8, true, 14) >= 7);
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
            let mut bays: Vec<u32> = (race.parts.iter())
                .flat_map(|p| p.cars.clone().map(move |i| formula_pair_box(p, i)))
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

    #[test]
    fn both_classes_get_good_drivers() {
        let all: Vec<usize> = (0..24).collect();
        let order = share_drivers(&all, 12);
        assert_eq!(order[..3], [0, 2, 4]);
        assert_eq!(order[12..15], [1, 3, 5]);
        for faster in 1..24 {
            let mut order = share_drivers(&all, faster);
            assert_eq!(order[0], 0);
            assert!(order[..faster].is_sorted() && order[faster..].is_sorted());
            order.sort_unstable();
            assert_eq!(order, all);
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
