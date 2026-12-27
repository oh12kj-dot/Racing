//! The shape of a race as one value (`docs/race-setup/2026-12-27/DESIGN-CONTRACT.md`).
//!
//! [`RaceSetup`] is what the setup screen, its saved file and the series choose. [`resolve`] turns
//! it into the [`Pb2Config`], the cars of the grid and the pit windows, or says why it cannot
//! ([`Reason`]); [`crate::RaceSession::new_from_resolved`] builds the race. The rules of "what can be
//! chosen" live here only: the app asks, it does not repeat them.
//!
//! The races of today's menu (three classes, 5 or 8 laps, dry or rain) resolve to exactly the
//! product presets.

use crate::{
    Pb2Config, PitCallPolicy, StrategyArm, CARS, GRID_LINE_CROSSINGS, ROAD_FAMILY_COUNT, ROAD_GRID,
};
use sim_core::variants::{spectator_gt3_grid_style, EXPANDED_SPECTATOR_GT3_COUNT};
use sim_math::Rng;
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
    /// Two classes on one grid (stage 4 of the contract, not available yet).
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
}

impl Default for RaceSetup {
    fn default() -> Self {
        RaceSetup {
            class: RaceClass::Gt3,
            field_size: CARS as u32,
            lineup: Lineup::Auto,
            gt3_counts: [0; GT3_MODEL_COUNT],
            road_counts: [0; ROAD_FAMILY_COUNT],
            grid: GridOrder::Usual,
            laps: 5,
            pit: PitChoice::Auto,
            conditions: RaceConditions::default(),
            series: false,
        }
    }
}

/// Why a race cannot be started as chosen. The numbers are the ones of the contract, section 5
/// (1 was withdrawn), and go to the app as they are.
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
    /// Mixed classes before stage 4.
    MixedNotAvailable = 8,
    /// The recording would not fit.
    RecordingTooLong = 9,
    /// Nothing to shuffle.
    IdenticalCars = 10,
}

impl Reason {
    /// Every reason.
    pub const ALL: [Reason; 8] = [
        Reason::MixedSeries,
        Reason::CountsDoNotAddUp,
        Reason::NightNotAvailable,
        Reason::NotEnoughFuel,
        Reason::OutOfRange,
        Reason::MixedNotAvailable,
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
            Reason::MixedNotAvailable => "Mixed classes are not available yet",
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
    /// The race settings; the same value as the product preset where one exists.
    pub config: Pb2Config,
    /// The cars, pole first. Its length is the number of cars.
    pub field: Vec<Slot>,
    /// Who has a strategist.
    pub arm: StrategyArm,
    /// Fuel at the start, per car [kg].
    pub start_fuel_kg: Vec<f64>,
    /// Tests only: wear of the first tyres (a short scene of worn tyres). Zero in every race.
    #[doc(hidden)]
    pub start_tyre_wear: f64,
    /// Tests only: every driver's braking and cornering skill.
    #[doc(hidden)]
    pub skill: Option<f64>,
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

/// Laps a car drives in a race of `laps` laps before its first stop at the latest, counted like
/// `laps_completed` (the launch crosses the line once).
pub(crate) fn crossings(laps: u32) -> u32 {
    laps + GRID_LINE_CROSSINGS
}

fn grid_of(setup: &RaceSetup, seed: u64) -> Result<Vec<Slot>, Reason> {
    let n = setup.field_size as usize;
    let class = setup.class;
    let models: Vec<usize> = match (class, setup.lineup) {
        (RaceClass::Mixed, _) => return Err(Reason::MixedNotAvailable),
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
            for family in ROAD_GRID {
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
        (RaceClass::Road, _) => (0..n).map(|i| ROAD_GRID[i * CARS / n]).collect(),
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
    let field = grid_of(setup, seed)?;

    let mut config = match setup.class {
        RaceClass::Gt3 => Pb2Config::app_gt3(setup.lineup != Lineup::AutoThree, setup.laps),
        RaceClass::Formula => Pb2Config::app(false, setup.laps),
        RaceClass::Road => Pb2Config::road_race(setup.laps),
        RaceClass::Mixed => return Err(Reason::MixedNotAvailable),
    };
    let pit = match setup.pit {
        PitChoice::Auto => default_pit(setup.laps),
        chosen => chosen,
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
    let start = match setup.class {
        RaceClass::Road => sim_core::ConsumablesConfig::road_summer(),
        _ => sim_core::ConsumablesConfig::race_default(),
    }
    .start_fuel_kg
    .expect("every race has a fuel load");
    Ok(Resolved {
        class: setup.class,
        config,
        arm: if setup.class == RaceClass::Road {
            StrategyArm::None
        } else {
            StrategyArm::All
        },
        start_fuel_kg: vec![start; field.len()],
        field,
        start_tyre_wear: 0.0,
        skill: None,
    })
}

/// The longest a race of `setup` can take on the clock, for the room its recording needs [s].
pub fn recording_seconds(setup: &RaceSetup) -> f64 {
    let lap = match setup.class {
        RaceClass::Gt3 | RaceClass::Formula => 130.0,
        RaceClass::Road | RaceClass::Mixed => 160.0,
    } * if setup.conditions.rain { 1.25 } else { 1.0 };
    lap * f64::from(setup.laps + 1) + 300.0
}

/// Room a recording may take [bytes].
pub const RECORDING_MAX_BYTES: f64 = 4.0 * 1024.0 * 1024.0 * 1024.0;

/// Whether the race can be started. `frame_bytes` is the size of one recorded frame of the app
/// (60 a second), 0 when nothing is recorded.
pub fn check(setup: &RaceSetup, seed: u64, frame_bytes: u32) -> Result<(), Reason> {
    resolve(setup, seed)?;
    if recording_seconds(setup) * 60.0 * f64::from(frame_bytes) > RECORDING_MAX_BYTES {
        return Err(Reason::RecordingTooLong);
    }
    Ok(())
}

/// Tests only: [`resolve`] without the tyre and fuel scale of the race length.
#[doc(hidden)]
pub fn resolve_without_wear(setup: &RaceSetup, seed: u64) -> Result<Resolved, Reason> {
    resolve(setup, seed)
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
                    ..base
                },
                Reason::MixedNotAvailable,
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
