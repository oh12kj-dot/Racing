//! The shape of a race as one value (`docs/race-setup/2026-12-27/DESIGN-CONTRACT.md`).
//!
//! [`RaceSetup`] is what the setup screen, its saved file and the series choose. [`resolve`] turns
//! it into the [`Pb2Config`], the cars of the grid and the pit windows, or says why it cannot
//! ([`Reason`]); [`crate::RaceSession::new_from_resolved`] builds the race. The rules of "what can be
//! chosen" live here only: the app asks, it does not repeat them.
//!
//! The races of today's menu (three classes, 5 or 8 laps, dry or rain) resolve to exactly the
//! product presets.

pub use crate::mixed::{ClassPart, MixPair};
use crate::{Pb2Config, PitCallPolicy, StrategyArm, CARS, ROAD_FAMILY_COUNT, ROAD_GRID};
use sim_core::variants::{spectator_gt3_grid_style, EXPANDED_SPECTATOR_GT3_COUNT};
use sim_math::Rng;
use sim_track::course_rules::{Calibration, ClassCalibration, CourseRules};
use sim_track::surface::SurfaceCondition;

/// Models of the GT3 field.
pub const GT3_MODEL_COUNT: usize = EXPANDED_SPECTATOR_GT3_COUNT;
/// Fewest and most racing laps.
pub const LAPS: std::ops::RangeInclusive<u32> = 3..=30;

/// The class of a race.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RaceClass {
    /// The GT3 field.
    #[default]
    Gt3,
    /// The one-make Formula AX-26 field.
    Formula,
    /// The production road cars.
    Road,
    /// Two classes on one grid ([`MixPair`]).
    Mixed,
}

/// Which cars start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lineup {
    /// The usual field of the class.
    #[default]
    Auto,
    /// The older GT3 field of three models.
    AutoThree,
    /// The number of cars of every model.
    Counts,
}

/// The order of the models on the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridOrder {
    /// As always.
    #[default]
    Usual,
    /// Drawn from the race seed.
    Shuffled,
}

/// The pit stops of a race.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PitChoice {
    /// None up to 5 laps, one mandatory stop from 6 laps.
    #[default]
    Auto,
    /// No stops.
    None,
    /// A team stops only when it gains from it.
    Optional,
    /// One stop inside the window.
    Mandatory,
}

/// Weather and time of day: the settings shared with the weather work (`conditions.*`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RaceConditions {
    /// Light rain for the whole race.
    pub rain: bool,
    /// Start time in minutes after midnight (`None`: the light of today's product).
    /// It never changes the race itself, only what can be chosen.
    pub start_minute: Option<u32>,
}

/// The shape of a race. The default is what the menu starts today when nothing is touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaceSetup {
    /// The class.
    pub class: RaceClass,
    /// The classes of a [`RaceClass::Mixed`] race.
    pub mix: MixPair,
    /// Cars on the grid, 1 to [`CARS`].
    pub field_size: u32,
    /// Which cars.
    pub lineup: Lineup,
    /// Cars of every GT3 model ([`Lineup::Counts`]).
    pub gt3_counts: [u8; GT3_MODEL_COUNT],
    /// Cars of every road model ([`Lineup::Counts`]).
    pub road_counts: [u8; ROAD_FAMILY_COUNT],
    /// Their order.
    pub grid: GridOrder,
    /// Racing laps ([`LAPS`]).
    pub laps: u32,
    /// Pit stops.
    pub pit: PitChoice,
    /// Weather and time of day.
    pub conditions: RaceConditions,
    /// The race belongs to a series.
    pub series: bool,
    /// Opt in to the tyre and fuel strategy rules.
    pub strategy_v2: bool,
    /// The grid is set by a qualifying session ([`crate::qualifying`]).
    pub qualifying: bool,
    /// Order of the two classes on a qualified grid; only read with [`RaceSetup::qualifying`].
    pub mixed_grid: MixedGrid,
    /// Each person's strong and weak ability. Read only with personas.
    pub abilities: bool,
}

/// Which class of a mixed race starts in front.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MixedGrid {
    /// The faster class, as without qualifying.
    #[default]
    Qualifying,
    /// The whole slower class in front of the faster one.
    SlowFirst,
}

impl Default for RaceSetup {
    fn default() -> Self {
        RaceSetup {
            class: RaceClass::Gt3,
            mix: MixPair::Gt3Road,
            field_size: CARS as u32,
            lineup: Lineup::Auto,
            gt3_counts: [0; GT3_MODEL_COUNT],
            road_counts: [0; ROAD_FAMILY_COUNT],
            grid: GridOrder::Usual,
            laps: 5,
            pit: PitChoice::Auto,
            conditions: RaceConditions::default(),
            series: false,
            strategy_v2: false,
            qualifying: false,
            mixed_grid: MixedGrid::Qualifying,
            abilities: false,
        }
    }
}

/// Why a race cannot be started as chosen. The numbers are the ones of the contract, section 5
/// (1 and 8 were withdrawn), and go to the app as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Reason {
    /// A series and mixed classes.
    MixedSeries = 2,
    /// The counts do not add up to the field size.
    CountsDoNotAddUp = 3,
    /// Night without the lights.
    NightNotAvailable = 4,
    /// Too little room in the tank.
    NotEnoughFuel = 6,
    /// Laps, cars or a start time out of range.
    OutOfRange = 7,
    /// The recording would not fit.
    RecordingTooLong = 9,
    /// Nothing to shuffle.
    IdenticalCars = 10,
}

impl Reason {
    /// Every reason.
    pub const ALL: [Reason; 7] = [
        Reason::MixedSeries,
        Reason::CountsDoNotAddUp,
        Reason::NightNotAvailable,
        Reason::NotEnoughFuel,
        Reason::OutOfRange,
        Reason::RecordingTooLong,
        Reason::IdenticalCars,
    ];

    /// The words on the screen.
    pub fn text(self) -> &'static str {
        match self {
            Reason::MixedSeries => "A series is for a single class",
            Reason::CountsDoNotAddUp => "Car counts must add up to the grid size",
            Reason::NightNotAvailable => "Night needs the lights update",
            Reason::NotEnoughFuel => "This class cannot carry fuel for that many laps",
            Reason::OutOfRange => "Out of range",
            Reason::RecordingTooLong => "Too long to record on this PC",
            Reason::IdenticalCars => "All Formula cars are identical",
        }
    }
}

/// One place on the grid: the class and the model of the car in it (the GT3 style or the road
/// family; 0 for Formula).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    /// The class of the car, never [`RaceClass::Mixed`].
    pub class: RaceClass,
    /// The model within the class.
    pub model: usize,
}

/// A race ready to be built.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    /// The class.
    pub class: RaceClass,
    /// The race settings; the same value as the product preset where one exists. With two
    /// classes, those of the faster one.
    pub config: Pb2Config,
    /// The cars, pole first. Its length is the number of cars.
    pub field: Vec<Slot>,
    /// The classes, the faster one first. A race of one class has one part.
    pub parts: Vec<ClassPart>,
    /// Who has a strategist.
    pub arm: StrategyArm,
    /// Fuel at the start, per car [kg].
    pub start_fuel_kg: Vec<f64>,
    /// Tyres that wear, and fuel that burns, to suit the length of the race. `None` below 8 laps.
    pub wear: Option<StrategyWear>,
    /// Tests only: wear of the first tyres (a short scene of worn tyres). Zero in every race.
    #[doc(hidden)]
    pub start_tyre_wear: f64,
    /// Tests only: every driver's braking and cornering skill.
    #[doc(hidden)]
    pub skill: Option<f64>,
    /// Tests only: every car stops on this lap, whatever its team thinks.
    #[doc(hidden)]
    pub stop_lap: Option<u32>,
    /// Explicit initial tyres, only on the strategy_v2 path.
    pub initial_compounds: Option<Vec<crate::strategy_tyres::InitialCompound>>,
    /// Exact bundled replacement catalog, included in ON snapshot identity.
    pub strategy_catalog: Option<Vec<crate::strategy_tyres::InitialCompound>>,
    /// Grid position of every car (car number - 1). `None`: car `i` starts from position `i`.
    /// The car keeps its number, model and driver wherever it starts.
    pub grid: Option<Vec<u32>>,
    /// The one driver of a qualifying attack ([`crate::qualifying`]).
    #[doc(hidden)]
    pub attack_driver: Option<(usize, sim_core::DriverModel)>,
    /// What the team strategy counts with on this circuit.
    pub(crate) course_strategy: crate::strategy_course::CourseStrategy,
}

/// The tyre and fuel scale of a race (contract, chapter 4b), per car.
#[derive(Clone, Debug, PartialEq)]
pub struct StrategyWear {
    /// How many times faster than usual the tyres wear.
    pub tyre_scale: Vec<f64>,
    /// Grip the engineers tell the driver to expect to lose per lap on top of the usual, before
    /// the driver's own caution.
    pub brief_extra: Vec<f64>,
    /// How many times faster than usual the engines burn.
    pub burn_scale: Vec<f64>,
    /// Own last lap for the stop: the window's, or the last one the start fuel reaches.
    pub last_lap: Vec<u32>,
    /// Fuel per lap to plan with [kg], where the stop refuels; 0 for a class without a fuel plan.
    pub refuel_per_lap_kg: Option<Vec<f64>>,
    /// Seconds the stop takes longer for every kilogram put in: one rate for the whole class.
    pub refuel_s_per_kg: Vec<f64>,
    /// Laps the fuel has to last for: those of the race, or in the slower class of two the most the
    /// car can come to.
    pub fuel_laps: Vec<u32>,
}

impl StrategyWear {
    /// Every car's laps and fuel per lap, where the stop refuels.
    pub(crate) fn refuel_plan(&self) -> Option<Vec<(u32, f64)>> {
        let per_lap = self.refuel_per_lap_kg.as_ref()?;
        Some(
            self.fuel_laps
                .iter()
                .copied()
                .zip(per_lap.iter().copied())
                .collect(),
        )
    }

    /// Adds the cars of another class behind these.
    pub(crate) fn append(&mut self, other: StrategyWear) {
        let (n, m) = (self.tyre_scale.len(), other.tyre_scale.len());
        self.tyre_scale.extend(other.tyre_scale);
        self.brief_extra.extend(other.brief_extra);
        self.burn_scale.extend(other.burn_scale);
        self.last_lap.extend(other.last_lap);
        self.refuel_s_per_kg.extend(other.refuel_s_per_kg);
        self.fuel_laps.extend(other.fuel_laps);
        self.refuel_per_lap_kg = match (self.refuel_per_lap_kg.take(), other.refuel_per_lap_kg) {
            (None, None) => None,
            (a, b) => {
                let mut all = a.unwrap_or_else(|| vec![0.0; n]);
                all.extend(b.unwrap_or_else(|| vec![0.0; m]));
                Some(all)
            }
        };
    }
}

/// From this many laps the tyres wear to suit the race.
pub const WEAR_FROM_LAPS: u32 = 8;
/// From this many laps a GT3 or road race with a mandatory stop is also a race of fuel.
pub const FUEL_FROM_LAPS: u32 = 10;
/// The most fuel a stop puts in: 9.5 s at 2.5 kg/s is 23.75 kg, so the hose is never what a car
/// waits for beyond [`StrategyWear::refuel_s_per_kg`].
pub const REFUEL_MAX_KG: f64 = 23.5;
/// Tank [kg]; every spec has the default one.
const TANK_KG: f64 = 90.0;
/// Range of the tyre scale (contract 4b).
const TYRE_SCALE_MAX: f64 = 16.0;
/// Wear of the worst wheel at the end of a race without a stop: before the cliff (0.8).
const WEAR_WITHOUT_STOP: f64 = 0.7;
/// Wear of the worst wheel over the race distance where there is a stop, dry and wet: the last lap
/// of the window is 1 to 3 s slower than on new tyres (`03-stage2-measurements.md`, B).
const WEAR_WITH_STOP: [f64; 2] = [0.85, 0.70];
/// Seconds a lap that a tyre with wear 1 costs, for the optional stop (chapter 4 of the contract).
/// Registered before any race with optional stops ran (`03-stage2-measurements.md`, B).
pub(crate) const K_WEAR_S_PER_LAP: f64 = 5.0;
/// Laps the usual tyres last on the car the driver's nominal loss (`DEG_PER_LAP_NOMINAL`) was fitted to.
const NOMINAL_LIFE_LAPS: f64 = 104.0;
/// What a kilogram costs at the stop, over what a car gains by not carrying it to the middle of the
/// window. Above 1 because a car that starts light also finishes lighter (contract 15).
const REFUEL_COST: f64 = 1.1;
/// What the light start gains until the first lap of the window [s].
const LIGHT_START_GAIN_S: f64 = 1.5;

/// Measured with one car, or a full field, on Aoyama (`03-stage2-measurements.md`, A1 to A3).
struct Measured<'a> {
    /// Laps until the worst tyre is worn out (wear 1), dry and wet.
    life: [&'a [f64]; 2],
    /// Fuel per lap [kg]: the 90th percentile in the pack or the lone car, whichever is more.
    burn: [&'a [f64]; 2],
    /// Seconds a lap for one more kilogram.
    s_per_kg: f64,
}

fn measured(class: RaceClass) -> Measured<'static> {
    match class {
        RaceClass::Formula => Measured {
            life: [&[111.3], &[131.5]],
            burn: [&[2.032], &[1.788]],
            s_per_kg: 0.0158,
        },
        RaceClass::Road => Measured {
            life: [
                &[
                    247.5, 196.7, 181.4, 187.9, 276.0, 238.0, 130.3, 367.4, 381.1, 153.3, 147.4,
                    158.7, 233.8, 232.3, 252.3, 173.8, 140.7,
                ],
                &[
                    516.3, 411.2, 390.5, 378.1, 542.9, 399.8, 203.7, 657.0, 666.2, 319.2, 306.5,
                    332.2, 541.7, 543.2, 627.0, 331.5, 313.9,
                ],
            ],
            burn: [
                &[
                    1.007, 1.053, 1.146, 1.170, 1.056, 1.279, 1.204, 0.909, 0.730, 1.607, 1.258,
                    1.244, 1.191, 1.218, 1.194, 1.597, 1.319,
                ],
                &[
                    0.763, 0.817, 0.851, 0.867, 0.786, 1.053, 1.056, 0.716, 0.629, 1.141, 0.975,
                    0.938, 0.861, 0.871, 0.828, 1.217, 0.995,
                ],
            ],
            s_per_kg: 0.0077,
        },
        RaceClass::Gt3 | RaceClass::Mixed => Measured {
            life: [
                &[90.4, 66.7, 96.9, 94.2, 75.8],
                &[110.7, 93.4, 110.3, 107.4, 101.6],
            ],
            burn: [
                &[1.580, 1.646, 1.566, 1.607, 1.587],
                &[1.471, 1.531, 1.425, 1.446, 1.500],
            ],
            s_per_kg: 0.0158,
        },
    }
}

fn class_measurement<const N: usize>(data: &ClassCalibration<N>) -> Measured<'_> {
    Measured {
        life: [&data.life_laps[0], &data.life_laps[1]],
        burn: [&data.fuel_kg_per_lap[0], &data.fuel_kg_per_lap[1]],
        s_per_kg: data.seconds_per_kg,
    }
}

fn course_measurement(class: RaceClass, calibration: &Calibration) -> Measured<'_> {
    match class {
        RaceClass::Gt3 | RaceClass::Mixed => class_measurement(&calibration.gt3),
        RaceClass::Formula => class_measurement(&calibration.formula),
        RaceClass::Road => class_measurement(&calibration.road),
    }
}

fn median(values: &[f64]) -> f64 {
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Fills in the start fuel, and from [`WEAR_FROM_LAPS`] laps the tyre and fuel scale. `laps` are
/// those the class does, `race_laps` those of the race, which decide what kind of race it is, and
/// `fuel_laps` those a model carries fuel for.
#[allow(clippy::too_many_arguments)]
fn plan_tyres_and_fuel(
    race: &mut Resolved,
    laps: u32,
    race_laps: u32,
    fuel_laps: &dyn Fn(usize) -> u32,
    rain: bool,
    seed: u64,
    scaled: bool,
    places: Option<&[u32]>,
    calibration: Option<&Calibration>,
) -> Result<(), Reason> {
    let data = calibration.map_or_else(
        || measured(race.class),
        |course| course_measurement(race.class, course),
    );
    let nominal_life = calibration.map_or(NOMINAL_LIFE_LAPS, |course| course.nominal_life_laps);
    let (life, burn) = (data.life[usize::from(rain)], data.burn[usize::from(rain)]);
    let n = f64::from(laps);
    // A full race on one load, with a margin.
    let fuel_laps: Vec<u32> = race.field.iter().map(|s| fuel_laps(s.model)).collect();
    let furthest = fuel_laps.iter().copied().fold(laps, u32::max);
    if furthest > 8 {
        let most = burn.iter().copied().fold(0.0, f64::max);
        let load = most * (f64::from(furthest) + 2.0) * 1.15;
        if load > TANK_KG {
            return Err(Reason::NotEnoughFuel);
        }
        for kg in &mut race.start_fuel_kg {
            *kg = kg.max(load);
        }
    }
    if !scaled || race_laps < WEAR_FROM_LAPS {
        return Ok(());
    }
    let window = race.config.pit_call_policy.window();
    let share = if window.is_some() {
        WEAR_WITH_STOP[usize::from(rain)]
    } else {
        WEAR_WITHOUT_STOP
    };
    let compound = match (race.class, rain) {
        (RaceClass::Road, _) => sim_core::ConsumablesConfig::road_summer(),
        (_, true) => sim_core::ConsumablesConfig::race_rain(),
        _ => sim_core::ConsumablesConfig::race_default(),
    }
    .compound
    .expect("every race has tyres");
    let class_life = median(life);
    let tyre_scale: Vec<f64> = (race.field.iter())
        .map(|s| {
            // A model that is hard on its tyres gets a smaller scale, or it alone meets the cliff.
            let life = class_life.min(life[s.model]);
            (share * life / n).clamp(1.0, TYRE_SCALE_MAX)
        })
        .collect();
    let brief_extra = (race.field.iter().zip(&tyre_scale))
        .map(|(s, m)| {
            sim_driver::DEG_PER_LAP_NOMINAL
                * (nominal_life / life[s.model])
                * (compound.d_w / 0.2)
                * (m - 1.0)
        })
        .collect();
    let mut wear = StrategyWear {
        tyre_scale,
        brief_extra,
        burn_scale: vec![1.0; race.field.len()],
        last_lap: vec![window.map_or(u32::MAX, |w| w.1); race.field.len()],
        refuel_per_lap_kg: None,
        refuel_s_per_kg: vec![0.0; race.field.len()],
        fuel_laps,
    };
    if let (PitCallPolicy::Laps { .. }, true) = (
        race.config.pit_call_policy,
        race_laps >= FUEL_FROM_LAPS && race.class != RaceClass::Formula,
    ) {
        let burn_scale = (2.0 * REFUEL_MAX_KG / (1.05 * (n + 2.0) * median(burn))).max(1.0);
        wear.burn_scale.fill(burn_scale);
        let mut rng = Rng::from_seed(seed).derive("fuel_plan");
        let cars = race.field.len();
        let per_lap = (race.field.iter())
            .map(|s| burn[s.model] * burn_scale)
            .collect();
        for i in 0..cars {
            // Heavy, middle or light; the back of the grid gambles on the light start more often.
            let back = if cars > 1 {
                places.map_or(i, |p| p[i] as usize) as f64 / (cars - 1) as f64 - 0.5
            } else {
                0.0
            };
            let u = rng.next_f64();
            let less = if u < 1.0 / 3.0 - 0.4 * back {
                0.0
            } else if u < 2.0 / 3.0 - 0.4 * back {
                0.5
            } else {
                1.0
            };
            (race.start_fuel_kg[i], wear.last_lap[i]) = start_load(
                burn[race.field[i].model] * burn_scale,
                data.s_per_kg,
                laps,
                wear.fuel_laps[i],
                less,
            );
        }
        wear.refuel_per_lap_kg = Some(per_lap);
        let (first, last) = pit_window(laps);
        wear.refuel_s_per_kg
            .fill(REFUEL_COST * data.s_per_kg * f64::from(first + last) / 2.0);
    }
    race.wear = Some(wear);
    Ok(())
}

/// The start fuel of a car that takes `less` (0 to 1) of the gap between the heavy and the light
/// load, and the last lap it reaches: `per_lap` kilograms a lap, `s_per_kg` seconds a lap. `laps`
/// gives the window, `fuel_laps` the distance.
fn start_load(per_lap: f64, s_per_kg: f64, laps: u32, fuel_laps: u32, less: f64) -> (f64, u32) {
    let (first, last) = pit_window(laps);
    let full = (per_lap * f64::from(fuel_laps + 2) * 1.05).min(TANK_KG);
    let gap = REFUEL_MAX_KG.min(LIGHT_START_GAIN_S / (s_per_kg * f64::from(first)));
    // It has to reach the first lap of the window with a lap to spare.
    let start = (full - less * gap)
        .max(per_lap * f64::from(first + 1))
        .min(full);
    let reach = (start / per_lap + 1e-9).floor() as u32;
    (start, reach.saturating_sub(1).clamp(first, last))
}

impl Resolved {
    /// Tests only: the same start load for every car.
    #[doc(hidden)]
    pub fn set_load(&mut self, laps: u32, less: f64) {
        assert!(self.class != RaceClass::Mixed, "tests of one class only");
        let s_per_kg = measured(self.class).s_per_kg;
        let wear = self.wear.as_mut().expect("a race of fuel");
        let per_lap = wear.refuel_per_lap_kg.as_ref().expect("a race of fuel");
        for (i, p) in per_lap.iter().enumerate() {
            (self.start_fuel_kg[i], wear.last_lap[i]) = start_load(*p, s_per_kg, laps, laps, less);
        }
    }
}

/// Fuel to put in at a stop [kg]: enough for the laps to go and one more, as far as the tyre
/// change leaves time for it. `laps_to_go` counts from where the car stands.
pub(crate) fn refuel_kg(per_lap_kg: f64, laps_to_go: f64, fuel_kg: f64) -> f64 {
    (per_lap_kg * (laps_to_go + 1.0) * 1.05 - fuel_kg).clamp(0.0, REFUEL_MAX_KG)
}

/// The mandatory window of a race of `laps` laps: 35 to 65 percent of the distance, 3 to 5 for 8 laps.
pub fn pit_window(laps: u32) -> (u32, u32) {
    let last_possible = laps.saturating_sub(1).max(1);
    let first = ((35 * laps + 50) / 100).clamp(1, last_possible);
    let last = ((65 * laps + 50) / 100).clamp(first, last_possible);
    (first, last)
}

/// What [`PitChoice::Auto`] means for a race of `laps` laps.
pub fn default_pit(laps: u32) -> PitChoice {
    if laps <= 5 {
        PitChoice::None
    } else {
        PitChoice::Mandatory
    }
}

fn grid_of(setup: &RaceSetup, seed: u64, road_grid: &[usize; CARS]) -> Result<Vec<Slot>, Reason> {
    let n = setup.field_size as usize;
    let class = setup.class;
    let models: Vec<usize> = match (class, setup.lineup) {
        // Each class is laid out by itself.
        (RaceClass::Mixed, _) => return Err(Reason::OutOfRange),
        (RaceClass::Formula, _) => vec![0; n],
        (RaceClass::Gt3, Lineup::Counts) => {
            // One of each model in turn while it has cars left.
            let mut left = setup.gt3_counts.map(usize::from);
            if left.iter().sum::<usize>() != n {
                return Err(Reason::CountsDoNotAddUp);
            }
            let mut out = Vec::with_capacity(n);
            while out.len() < n {
                for (model, count) in left.iter_mut().enumerate().filter(|(_, c)| **c > 0) {
                    *count -= 1;
                    out.push(model);
                }
            }
            out
        }
        (RaceClass::Gt3, lineup) => (0..n)
            .map(|i| spectator_gt3_grid_style(i, lineup == Lineup::Auto))
            .collect(),
        (RaceClass::Road, Lineup::Counts) => {
            if setup
                .road_counts
                .iter()
                .map(|&c| usize::from(c))
                .sum::<usize>()
                != n
            {
                return Err(Reason::CountsDoNotAddUp);
            }
            // Slowest model first, as ROAD_GRID.
            let mut order: Vec<usize> = Vec::with_capacity(ROAD_FAMILY_COUNT);
            for family in road_grid.iter().copied() {
                if !order.contains(&family) {
                    order.push(family);
                }
            }
            order
                .into_iter()
                .flat_map(|f| std::iter::repeat_n(f, usize::from(setup.road_counts[f])))
                .collect()
        }
        // A smaller field keeps the order and the spread of the models.
        (RaceClass::Road, _) => (0..n).map(|i| road_grid[i * CARS / n]).collect(),
    };
    let mut models = models;
    if setup.grid == GridOrder::Shuffled {
        if class == RaceClass::Formula {
            return Err(Reason::IdenticalCars);
        }
        let mut rng = Rng::from_seed(seed).derive("grid_order");
        for i in (1..models.len()).rev() {
            models.swap(i, rng.range_i64(0, i as i64 + 1) as usize);
        }
    }
    Ok(models
        .into_iter()
        .map(|model| Slot { class, model })
        .collect())
}

/// The race of `setup` with `seed`, or the first reason why it cannot be run.
pub fn resolve(setup: &RaceSetup, seed: u64) -> Result<Resolved, Reason> {
    resolve_with(setup, seed, true, None, None)
}

/// [`resolve`] with the grid of a qualifying session: `grid[car]` is the position of the car
/// (see [`crate::qualifying::grid`]). Without [`RaceSetup::qualifying`] the grid is not read.
pub fn resolve_qualified(setup: &RaceSetup, seed: u64, grid: &[u32]) -> Result<Resolved, Reason> {
    resolve_with(setup, seed, true, setup.qualifying.then_some(grid), None)
}

pub(crate) fn resolve_for_course(
    setup: &RaceSetup,
    seed: u64,
    grid: Option<&[u32]>,
    course: &CourseRules,
    scaled: bool,
) -> Result<Resolved, Reason> {
    resolve_with(
        setup,
        seed,
        scaled,
        grid.filter(|_| setup.qualifying),
        Some(course),
    )
}

fn resolve_with(
    setup: &RaceSetup,
    seed: u64,
    scaled: bool,
    grid: Option<&[u32]>,
    course: Option<&CourseRules>,
) -> Result<Resolved, Reason> {
    if let Some(grid) = grid {
        let mut seen = vec![false; setup.field_size as usize];
        for &p in grid {
            match seen.get_mut(p as usize) {
                Some(s) if !*s => *s = true,
                _ => return Err(Reason::OutOfRange),
            }
        }
        if grid.len() != seen.len() {
            return Err(Reason::OutOfRange);
        }
    }
    if !LAPS.contains(&setup.laps)
        || !(1..=CARS as u32).contains(&setup.field_size)
        || (setup.lineup == Lineup::AutoThree && setup.class != RaceClass::Gt3)
        || (setup.lineup == Lineup::Counts && setup.class == RaceClass::Formula)
    {
        return Err(Reason::OutOfRange);
    }
    if setup.class == RaceClass::Mixed && setup.series {
        return Err(Reason::MixedSeries);
    }
    match setup.conditions.start_minute {
        None | Some(540 | 780 | 1020) => {}
        Some(1170) => return Err(Reason::NightNotAvailable),
        Some(_) => return Err(Reason::OutOfRange),
    }
    let pit = match setup.pit {
        PitChoice::Auto => default_pit(setup.laps),
        chosen => chosen,
    };
    let mut resolved = if setup.class == RaceClass::Mixed {
        crate::mixed::resolve_mixed(setup, pit, seed, scaled, grid, course)?
    } else {
        resolve_class(
            setup,
            pit,
            setup.laps,
            &|_| setup.laps,
            seed,
            scaled,
            grid,
            course,
        )?
    };
    resolved.grid = grid.map(<[u32]>::to_vec);
    resolved.course_strategy = crate::strategy_course::CourseStrategy::of(course);
    if setup.strategy_v2 {
        crate::team_strategy_v2::select_initial(&mut resolved, seed)
            .map_err(|_| Reason::OutOfRange)?;
    }
    Ok(resolved)
}

/// The race of one class: `setup.laps` laps of its own in a race of `race_laps`, with the pit rule
/// `pit`, with fuel for `fuel_laps` laps of a model. What the player may choose has been checked.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_class(
    setup: &RaceSetup,
    pit: PitChoice,
    race_laps: u32,
    fuel_laps: &dyn Fn(usize) -> u32,
    seed: u64,
    scaled: bool,
    places: Option<&[u32]>,
    course: Option<&CourseRules>,
) -> Result<Resolved, Reason> {
    let field = grid_of(
        setup,
        seed,
        course.map_or(&ROAD_GRID, |rule| &rule.grid.road_models),
    )?;

    let mut config = match setup.class {
        RaceClass::Gt3 => Pb2Config::app_gt3(setup.lineup != Lineup::AutoThree, setup.laps),
        RaceClass::Formula => Pb2Config::app(false, setup.laps),
        RaceClass::Road => Pb2Config::road_race(setup.laps),
        RaceClass::Mixed => return Err(Reason::OutOfRange),
    };
    let (first, last) = pit_window(setup.laps);
    config.pit_call_policy = match pit {
        PitChoice::Optional => PitCallPolicy::Optional { first, last },
        PitChoice::Mandatory => PitCallPolicy::Laps { first, last },
        PitChoice::None | PitChoice::Auto => PitCallPolicy::Disabled,
    };
    config.length_rules = match (setup.laps, pit) {
        (5, PitChoice::None) | (8, PitChoice::Mandatory) => LengthRules::Product58,
        _ => LengthRules::AnyLength,
    };
    if setup.conditions.rain {
        config.surface_condition = SurfaceCondition::LightRainWithWets;
    }
    config.abilities = setup.abilities;
    config.quali_session = setup.abilities && setup.qualifying;
    let start = match setup.class {
        RaceClass::Road => sim_core::ConsumablesConfig::road_summer(),
        _ => sim_core::ConsumablesConfig::race_default(),
    }
    .start_fuel_kg
    .expect("every race has a fuel load");
    let mut race = Resolved {
        class: setup.class,
        config,
        parts: vec![ClassPart {
            class: setup.class,
            cars: 0..field.len(),
            config,
            laps: setup.laps,
        }],
        arm: if setup.class == RaceClass::Road {
            StrategyArm::None
        } else {
            StrategyArm::All
        },
        start_fuel_kg: vec![start; field.len()],
        field,
        wear: None,
        start_tyre_wear: 0.0,
        skill: None,
        stop_lap: None,
        initial_compounds: None,
        strategy_catalog: None,
        grid: None,
        attack_driver: None,
        course_strategy: Default::default(),
    };
    plan_tyres_and_fuel(
        &mut race,
        setup.laps,
        race_laps,
        fuel_laps,
        setup.conditions.rain,
        seed,
        scaled,
        places,
        course.map(|rule| &rule.calibration),
    )?;
    Ok(race)
}

/// The longest a race of `setup` can take on the clock, for the room its recording needs [s].
pub fn recording_seconds(setup: &RaceSetup) -> f64 {
    let wet = if setup.conditions.rain { 1.25 } else { 1.0 };
    let lap = match setup.class {
        RaceClass::Gt3 | RaceClass::Formula => 130.0,
        RaceClass::Road => 160.0,
        // The faster class sets the length; the slower one finishes the lap it is on.
        RaceClass::Mixed => {
            return (130.0 * f64::from(setup.laps) + 160.0) * wet + 300.0;
        }
    } * wet;
    lap * f64::from(setup.laps + 1) + 300.0
}

/// Room a recording may take [bytes].
pub const RECORDING_MAX_BYTES: f64 = 4.0 * 1024.0 * 1024.0 * 1024.0;

/// Whether the app can start the race. `frame_bytes` is the size of one recorded frame of the app
/// (60 a second), 0 when nothing is recorded.
pub fn check(setup: &RaceSetup, seed: u64, frame_bytes: u32) -> Result<(), Reason> {
    resolve(setup, seed)?;
    recording_fits(setup, frame_bytes)
}

/// [`check`] on a selected circuit, whose fuel burn and tyre life are its own.
pub fn check_for_rules(
    setup: &RaceSetup,
    seed: u64,
    rules: &CourseRules,
    frame_bytes: u32,
) -> Result<(), Reason> {
    resolve_for_course(setup, seed, None, rules, true)?;
    recording_fits(setup, frame_bytes)
}

fn recording_fits(setup: &RaceSetup, frame_bytes: u32) -> Result<(), Reason> {
    if recording_seconds(setup) * 60.0 * f64::from(frame_bytes) > RECORDING_MAX_BYTES {
        return Err(Reason::RecordingTooLong);
    }
    Ok(())
}

/// What the length of a race and its pit rule come to, for the words on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    /// The pit rule, never [`PitChoice::Auto`].
    pub pit: PitChoice,
    /// First and last lap of the pit window, `(0, 0)` without stops.
    pub window: (u32, u32),
    /// Room the recording needs [s].
    pub recording_seconds: f64,
    /// Tyres that wear to suit the race.
    pub tyre_wear: bool,
    /// A fuel plan.
    pub fuel_plan: bool,
}

/// The [`Facts`] of a race that can be run.
pub fn facts(setup: &RaceSetup, seed: u64) -> Result<Facts, Reason> {
    Ok(facts_of(setup, &resolve(setup, seed)?))
}

/// [`facts`] on a selected circuit.
pub fn facts_for_rules(setup: &RaceSetup, seed: u64, rules: &CourseRules) -> Result<Facts, Reason> {
    let race = resolve_for_course(setup, seed, None, rules, true)?;
    Ok(facts_of(setup, &race))
}

fn facts_of(setup: &RaceSetup, race: &Resolved) -> Facts {
    let (pit, window) = match race.config.pit_call_policy {
        PitCallPolicy::Optional { first, last } => (PitChoice::Optional, (first, last)),
        PitCallPolicy::Laps { first, last } => (PitChoice::Mandatory, (first, last)),
        _ => (PitChoice::None, (0, 0)),
    };
    let wear = race.wear.as_ref();
    Facts {
        pit,
        window,
        recording_seconds: recording_seconds(setup),
        tyre_wear: wear.is_some(),
        fuel_plan: wear.is_some_and(|w| w.refuel_per_lap_kg.is_some()),
    }
}

/// Tests only: [`resolve`] without the tyre and fuel scale of the race length.
#[doc(hidden)]
pub fn resolve_without_wear(setup: &RaceSetup, seed: u64) -> Result<Resolved, Reason> {
    resolve_with(setup, seed, false, None, None)
}

/// How the rules that were written for 5 and 8 laps read the race length.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LengthRules {
    /// As the product had them: only races of exactly 5 or 8 laps have them.
    #[default]
    Product58,
    /// Races of any length, and every GT3 line-up.
    AnyLength,
}

/// What a race gets by its length and its pit rule, in one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShortRaceRules {
    /// The paired Formula grid and its line; the paired road grid too, in the dry.
    pub paired_grid: bool,
    /// Green-flag pass preparation, divider recovery and the retirement after a rollover (GT3).
    pub gt3_recovery: bool,
    /// The short tyre service.
    pub short_service: bool,
    /// Every team calls its own stop.
    pub team_calls: bool,
}

/// The rules of `config`. `Product58` is bit for bit what stood at the call sites before.
pub(crate) fn short_race_rules(config: &Pb2Config) -> ShortRaceRules {
    let window = config.pit_call_policy.window().is_some();
    match config.length_rules {
        LengthRules::Product58 => {
            let product = matches!(config.total_laps, 5 | 8);
            ShortRaceRules {
                paired_grid: product,
                gt3_recovery: config.spectator_gt3 && config.spectator_gt3_expanded && product,
                short_service: window
                    && config.total_laps == 8
                    && (config.spectator_gt3_expanded || !config.spectator_gt3),
                team_calls: window && config.total_laps == 8,
            }
        }
        LengthRules::AnyLength => ShortRaceRules {
            paired_grid: true,
            gt3_recovery: config.spectator_gt3,
            short_service: window,
            team_calls: window,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(class: RaceClass, laps: u32, rain: bool) -> RaceSetup {
        RaceSetup {
            class,
            laps,
            conditions: RaceConditions {
                rain,
                start_minute: None,
            },
            ..RaceSetup::default()
        }
    }

    /// Inventory, chapter 3: the twelve races of today's menu are the product presets, field included.
    #[test]
    fn the_races_of_the_menu_are_the_product_presets() {
        for laps in [5, 8] {
            for rain in [false, true] {
                for (class, preset) in [
                    (RaceClass::Gt3, Pb2Config::app_gt3(true, laps)),
                    (RaceClass::Formula, Pb2Config::app(false, laps)),
                    (RaceClass::Road, Pb2Config::app_road_laps(laps)),
                ] {
                    let mut want = preset.with_desktop_pits();
                    if rain {
                        want.surface_condition = SurfaceCondition::LightRainWithWets;
                    }
                    let got = resolve(&setup(class, laps, rain), 7).unwrap();
                    assert_eq!(got.config, want, "{class:?} {laps} rain {rain}");
                    let field: Vec<usize> = got.field.iter().map(|s| s.model).collect();
                    let table: Vec<usize> = (0..CARS)
                        .map(|i| match class {
                            RaceClass::Gt3 => spectator_gt3_grid_style(i, true),
                            RaceClass::Road => ROAD_GRID[i],
                            _ => 0,
                        })
                        .collect();
                    assert_eq!(field, table);
                }
            }
        }
        // The older three-model field, a start option of today.
        let three = RaceSetup {
            lineup: Lineup::AutoThree,
            laps: 8,
            ..RaceSetup::default()
        };
        let got = resolve(&three, 7).unwrap();
        assert_eq!(got.config, Pb2Config::app_gt3(false, 8).with_desktop_pits());
        assert!((0..CARS).all(|i| got.field[i].model == i % 3));
    }

    #[test]
    fn every_length_has_its_window() {
        for (laps, window) in [
            (3, (1, 2)),
            (5, (2, 3)),
            (6, (2, 4)),
            (8, (3, 5)),
            (10, (4, 7)),
            (12, (4, 8)),
            (15, (5, 10)),
            (20, (7, 13)),
            (30, (11, 20)),
        ] {
            assert_eq!(pit_window(laps), window, "{laps} laps");
        }
        for laps in LAPS {
            let (first, last) = pit_window(laps);
            assert!(1 <= first && first <= last && last < laps);
            for (pit, policy) in [
                (PitChoice::None, PitCallPolicy::Disabled),
                (PitChoice::Optional, PitCallPolicy::Optional { first, last }),
                (PitChoice::Mandatory, PitCallPolicy::Laps { first, last }),
                (
                    PitChoice::Auto,
                    if laps <= 5 {
                        PitCallPolicy::Disabled
                    } else {
                        PitCallPolicy::Laps { first, last }
                    },
                ),
            ] {
                let s = RaceSetup {
                    laps,
                    pit,
                    ..RaceSetup::default()
                };
                let config = resolve(&s, 1).unwrap().config;
                assert_eq!(config.pit_call_policy, policy);
                let product = (laps == 5 && policy == PitCallPolicy::Disabled)
                    || (laps == 8 && matches!(policy, PitCallPolicy::Laps { .. }));
                assert_eq!(config.length_rules == LengthRules::Product58, product);
            }
        }
    }

    #[test]
    fn fields_of_every_size_and_choice() {
        for n in 1..=CARS as u32 {
            for class in [RaceClass::Gt3, RaceClass::Formula, RaceClass::Road] {
                let s = RaceSetup {
                    class,
                    field_size: n,
                    ..RaceSetup::default()
                };
                let field = resolve(&s, 3).unwrap().field;
                assert_eq!(field.len(), n as usize);
                assert!(field.iter().all(|s| s.class == class));
                if class == RaceClass::Road {
                    let rank = |f: usize| ROAD_GRID.iter().position(|&x| x == f).unwrap();
                    assert!(field
                        .windows(2)
                        .all(|w| rank(w[0].model) <= rank(w[1].model)));
                }
            }
        }
        // The counts of today's road field give today's road field.
        let mut road = RaceSetup {
            class: RaceClass::Road,
            lineup: Lineup::Counts,
            ..RaceSetup::default()
        };
        for f in ROAD_GRID {
            road.road_counts[f] += 1;
        }
        let models = |s: &RaceSetup, seed| -> Vec<usize> {
            let field = resolve(s, seed).unwrap().field;
            field.iter().map(|s| s.model).collect()
        };
        assert_eq!(models(&road, 5), ROAD_GRID);
        // 8/8/8 is the three-model field.
        let gt3 = RaceSetup {
            lineup: Lineup::Counts,
            gt3_counts: [8, 8, 8, 0, 0],
            ..RaceSetup::default()
        };
        assert!(models(&gt3, 5).iter().enumerate().all(|(i, &m)| m == i % 3));
        // Shuffled: the same cars, repeatable, another order per seed.
        let shuffled = RaceSetup {
            grid: GridOrder::Shuffled,
            ..road
        };
        let a = models(&shuffled, 5);
        assert_eq!(a, models(&shuffled, 5));
        assert_ne!(a, models(&shuffled, 6));
        let sorted = |mut v: Vec<usize>| {
            v.sort_unstable();
            v
        };
        assert_eq!(sorted(a), sorted(ROAD_GRID.to_vec()));
    }

    /// Contract 4b on paper: every length, class and weather gets round on its fuel, and every
    /// scale stays in its range.
    #[test]
    fn tyres_and_fuel_fit_every_length() {
        for laps in LAPS {
            for class in [RaceClass::Gt3, RaceClass::Formula, RaceClass::Road] {
                for rain in [false, true] {
                    for pit in [PitChoice::None, PitChoice::Optional, PitChoice::Mandatory] {
                        let s = RaceSetup {
                            pit,
                            ..setup(class, laps, rain)
                        };
                        let race = resolve(&s, u64::from(laps)).unwrap();
                        let plain = resolve_without_wear(&s, u64::from(laps)).unwrap();
                        assert_eq!(race.config, plain.config);
                        assert_eq!(race.field, plain.field);
                        assert!(plain.wear.is_none());
                        let burn = measured(class).burn[usize::from(rain)];
                        let n = f64::from(laps);
                        let Some(w) = &race.wear else {
                            assert!(laps < WEAR_FROM_LAPS);
                            assert_eq!(race, plain);
                            continue;
                        };
                        assert!(laps >= WEAR_FROM_LAPS);
                        assert!(w.tyre_scale.iter().all(|m| (1.0..=16.0).contains(m)));
                        let fuel = laps >= FUEL_FROM_LAPS
                            && class != RaceClass::Formula
                            && pit == PitChoice::Mandatory;
                        assert_eq!(w.refuel_per_lap_kg.is_some(), fuel);
                        // Fuel costs time only where the stop refuels, and never much.
                        assert_eq!(w.refuel_s_per_kg[0] > 0.0, fuel);
                        let longest = w.refuel_s_per_kg[0] * REFUEL_MAX_KG;
                        assert!(longest < 6.5, "{class:?} {laps}");
                        for (i, slot) in race.field.iter().enumerate() {
                            let p = burn[slot.model] * w.burn_scale[i];
                            let start = race.start_fuel_kg[i];
                            assert!(start <= 90.0);
                            if !fuel {
                                assert_eq!(w.burn_scale[i], 1.0);
                                assert!(start >= p * (n + 1.0), "{class:?} {laps}");
                                continue;
                            }
                            // Any lap of its window: reaches the box with a lap to spare, and the
                            // rest of the race with what fits in; both sides of the line.
                            let (first, last) = pit_window(laps);
                            assert!((first..=last).contains(&w.last_lap[i]));
                            for lap in first..=w.last_lap[i] {
                                let left = start - p * f64::from(lap);
                                assert!(left >= p * 0.999, "{class:?} {laps} lap {lap}");
                                let to_go = f64::from(laps - lap);
                                let after = left + refuel_kg(p, to_go, left);
                                assert!(after >= p * (to_go + 0.95), "{class:?} {laps}");
                                assert!(after <= 90.0);
                            }
                        }
                    }
                }
            }
        }
        // The three starts, and the back of the grid lighter than the front.
        let ten = RaceSetup {
            lineup: Lineup::Counts,
            gt3_counts: [24, 0, 0, 0, 0],
            ..setup(RaceClass::Gt3, 10, false)
        };
        let (mut front, mut back) = (0.0, 0.0);
        for seed in 0..40 {
            let f = resolve(&ten, seed).unwrap().start_fuel_kg;
            front += f[..8].iter().sum::<f64>();
            back += f[16..].iter().sum::<f64>();
        }
        assert!(front > back + 40.0 * 8.0 * 2.0, "{front} {back}");
    }

    const AOYAMA: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
    const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
    const GT: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

    /// The built race carries what was resolved: distance, pits, cars, fuel, tyres.
    #[test]
    fn the_session_is_built_as_resolved() {
        let build = |s: &RaceSetup| {
            let race = resolve(s, 11).unwrap();
            let session = crate::RaceSession::new_from_resolved(AOYAMA, GT, PIT, 11, &race);
            (race, session.unwrap())
        };
        for (class, laps, pit) in [
            (RaceClass::Road, 12, PitChoice::Mandatory),
            (RaceClass::Road, 7, PitChoice::None),
            (RaceClass::Gt3, 20, PitChoice::Optional),
        ] {
            let s = RaceSetup {
                pit,
                field_size: 5,
                ..setup(class, laps, false)
            };
            let (race, session) = build(&s);
            assert_eq!(session.cars(), 5);
            assert_eq!(session.results.distance, laps + 1);
            assert_eq!(session.pit.call_policy, race.config.pit_call_policy);
            let mandatory = (pit == PitChoice::Mandatory).then(|| pit_window(laps));
            assert_eq!(session.results.mandatory[0], mandatory);
            assert_eq!(session.pit.team_strategy.is_some(), pit != PitChoice::None);
            for (i, e) in session.world().vehicles().iter().enumerate() {
                let c = e.vehicle.state().consumables.unwrap();
                assert_eq!(c.fuel_kg, Some(race.start_fuel_kg[i]));
                let want = match class {
                    RaceClass::Road => crate::ROAD_GRID[i * CARS / 5],
                    _ => spectator_gt3_grid_style(i, true),
                };
                assert_eq!(race.field[i].model, want);
            }
        }
        // Formula needs its own spec.
        let formula = resolve(&setup(RaceClass::Formula, 5, false), 1).unwrap();
        assert!(matches!(
            crate::RaceSession::new_from_resolved(AOYAMA, GT, PIT, 1, &formula),
            Err(crate::SessionError::ClassMismatch)
        ));
    }

    /// Without the wear that suits its length, an 8-lap race of today's menu is that race, bit for bit.
    #[test]
    fn eight_laps_unscaled_are_the_race_of_the_menu() {
        const FORMULA: &str = include_str!("../../../assets/vehicles/formula_x.spec.json");
        let road = crate::Pb2Config {
            surface_condition: SurfaceCondition::LightRainWithWets,
            ..crate::Pb2Config::app_road_laps(8)
        };
        for (class, rain, spec, config) in [
            (
                RaceClass::Formula,
                false,
                FORMULA,
                crate::Pb2Config::app(false, 8),
            ),
            (
                RaceClass::Gt3,
                false,
                GT,
                crate::Pb2Config::app_gt3(true, 8),
            ),
            (RaceClass::Road, true, GT, road),
        ] {
            let race = resolve_without_wear(&setup(class, 8, rain), 57_631).unwrap();
            let config = config.with_desktop_pits();
            let build = crate::RaceSession::new_with_config;
            let old = build(AOYAMA, spec, PIT, 57_631, race.arm, &config).unwrap();
            let new = crate::RaceSession::new_from_resolved(AOYAMA, spec, PIT, 57_631, &race);
            let state = |r: &crate::RaceSession| -> Vec<String> {
                let cars = r.world().vehicles().iter();
                cars.map(|e| format!("{:?}", e.vehicle.state())).collect()
            };
            let mut races = [old, new.unwrap()];
            races.iter_mut().for_each(|r| r.step(2400));
            assert_eq!(state(&races[0]), state(&races[1]), "{class:?}");
        }
    }

    /// One car, 20 laps, optional stop: on worn tyres its team calls it on the first lap of the
    /// window, on new ones it does not.
    #[test]
    fn worn_tyres_bring_an_optional_stop() {
        for (wear, stops) in [(0.55, true), (0.0, false)] {
            let s = RaceSetup {
                pit: PitChoice::Optional,
                field_size: 1,
                ..setup(RaceClass::Gt3, 20, false)
            };
            let mut race = resolve(&s, 11).unwrap();
            race.start_tyre_wear = wear;
            let mut session =
                crate::RaceSession::new_from_resolved(AOYAMA, GT, PIT, 11, &race).unwrap();
            while session.car_status()[0].laps < 9 {
                session.step(600);
                assert!(session.sim_tick() < 60 * 1200);
            }
            let entry = session.pit_entry_laps()[0];
            assert_eq!(entry == 7, stops, "wear {wear}: entry lap {entry}");
            assert_eq!(session.car_status()[0].run_state, crate::RUN_RUNNING);
        }
    }

    #[test]
    fn what_cannot_be_chosen_says_why() {
        let base = RaceSetup::default();
        for (s, why) in [
            (RaceSetup { laps: 2, ..base }, Reason::OutOfRange),
            (RaceSetup { laps: 31, ..base }, Reason::OutOfRange),
            (
                RaceSetup {
                    field_size: 0,
                    ..base
                },
                Reason::OutOfRange,
            ),
            (
                RaceSetup {
                    field_size: 25,
                    ..base
                },
                Reason::OutOfRange,
            ),
            (
                RaceSetup {
                    lineup: Lineup::Counts,
                    gt3_counts: [5, 5, 5, 5, 5],
                    ..base
                },
                Reason::CountsDoNotAddUp,
            ),
            (
                RaceSetup {
                    class: RaceClass::Formula,
                    grid: GridOrder::Shuffled,
                    ..base
                },
                Reason::IdenticalCars,
            ),
            (
                RaceSetup {
                    class: RaceClass::Mixed,
                    series: true,
                    ..base
                },
                Reason::MixedSeries,
            ),
            (
                RaceSetup {
                    conditions: RaceConditions {
                        rain: false,
                        start_minute: Some(1170),
                    },
                    ..base
                },
                Reason::NightNotAvailable,
            ),
        ] {
            assert_eq!(resolve(&s, 1).unwrap_err(), why);
        }
        assert_eq!(check(&base, 1, 20_000), Ok(()));
        let long = RaceSetup { laps: 30, ..base };
        assert_eq!(check(&long, 1, 0), Ok(()));
        assert_eq!(check(&long, 1, 20_000), Err(Reason::RecordingTooLong));
        for r in Reason::ALL {
            assert!(!r.text().is_empty() && r.text().is_ascii());
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
