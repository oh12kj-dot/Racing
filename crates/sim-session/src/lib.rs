//! `sim-session` — the race wiring layer of Phase 6D (`docs/phase-6d-viewer-wiring.md`).
//!
//! Until now the pit, strategy, DNF, blue-flag and race-control wiring existed only in tests
//! (`crates/sim-core/tests/phase6b/mod.rs`, `blue_flag_stage_c/wiring.rs`, the tick loop of
//! `pb2_scratch/runner.rs::run`). This crate started as a copy of the accepted orchestration
//! and exposes it as a [`RaceSession`] with read-only snapshots for the Engineering View (WASM)
//! and the C ABI. The copy has since grown session-only behaviour that the runner does not have
//! (retired cars become track hazards and are recovered, hazard cars are not held at rest,
//! `overturned_at_rest` retires a car, the pit queue wait of `update_with_queue_wait`), and the
//! product presets (`Pb2Config::app*`) have no runner counterpart at all.
//!
//! - It is the only layer that knows both `sim-core` and `sim-race` (they do not know each
//!   other).
//! - It writes nothing but what the accepted orchestration writes (race-control overrides, blue
//!   flags, pit calls, service requests, pace bias). No AI output, `VehicleState`, Transform,
//!   Position or Velocity path is added (invariants 1 and 8).
//! - It knows nothing of rendering, UI or cameras (invariant 4). Observation is read-only.
//!
//! The ignored test `pb2_session_equivalence` in `crates/sim-core/tests/pb2_acceptance.rs`
//! compares only the default path (`RaceSession::new_with_overtaking`, one seed, one arm) with
//! the test runner (same seed, arm and tick count: same digest). Both sides retire a stalled
//! car after 7200 ticks (120 s; unified with the runner per audit A3-3ab-01, KJ decision
//! 2026-12-23), so the retirement no longer breaks the comparison. It is not run by CI.
//! Whenever either side changes, run it again; it does not cover the product presets.

#![warn(missing_docs)]

#[cfg(feature = "snapshot-tools")]
mod checkpoint;
#[cfg(feature = "snapshot-file-tools")]
pub mod snapshot_file;
#[cfg(feature = "snapshot-tools")]
pub use checkpoint::{ResumeInputs, SessionState, SnapshotError};

use mixed::ClassRules;
pub use race_setup::LengthRules;
use race_setup::{short_race_rules, RaceClass, Resolved};
use sim_core::{
    BlueFlagSignal, ControlInput, DriverModel, PitLaneDef, RacingLine, TrackCoord, VehicleId,
    World, STATIONARY_HOLD,
};
use sim_driver::PitInstruction;
use sim_math::DetMath;
use sim_math::{Rng, Vec3};
pub use sim_race::PitCallPolicy;
use sim_race::{
    build_grid, BlueFlagAuthority, BlueFlagCar, BlueFlagConfig, BlueFlagError, CarSnapshot,
    GridError, GridSpec, OwnReading, PaceMode, PitCarInput, PitControl, PitPlan, PitRules,
    PitState, PublicCar, RaceConfig, RaceControl, RaceState, RaceTiming, StrategyAi,
    StrategyConfig,
};
use sim_track::{SurfaceKind, Track, TrackIoError};
use sim_vehicle::{ServiceRequest, VehicleParams, VehicleParamsError};
use std::ops::Range;
use std::sync::Arc;

mod incidents;
pub mod mixed;
pub mod stewards;
pub use incidents::{
    ContactFeatures, IncidentCarFeatures, IncidentEvent, IncidentKind, IncidentView, ViewPhase,
};
pub use stewards::{
    OfficialClassification, OfficialRow, OfficialStatus, Outcome, PenaltyEvent, PenaltyKind, Rule,
    Ruling,
};
mod abilities;
mod pass_watch;
pub mod personas;
pub mod player;
pub mod qualifying;
pub mod race_setup;
mod strategy_course;
mod strategy_planner;
pub mod strategy_tyres;
mod team_strategy_v2;
pub use team_strategy_v2::{StrategyCarStatus, StrategyEvent};
mod team_pit;
pub use player::{
    PlayerAssist, PlayerRaw, PLAYER_AUTO_GEAR, PLAYER_DIGITAL_PEDALS, PLAYER_DIGITAL_STEER,
};

use sim_track::catalog::{TrackEntry, DEFAULT_TRACK_ID};
use sim_track::course_rules::CourseRules;

/// The input bundle for an explicitly selected circuit.
pub struct CourseAssets<'a> {
    /// Selected entry from the circuit catalog.
    pub entry: &'a TrackEntry,
    /// Original geometry JSON, to check the rules binding.
    pub geometry_json: &'a str,
    /// Rules JSON. The legacy circuit can use its bundled fallback.
    pub rules_json: Option<&'a str>,
    /// The selected circuit's pit geometry.
    pub pit_json: &'a str,
}

/// Most cars in a session, and the cars of every race that is not built from a [`race_setup::RaceSetup`].
pub const CARS: usize = 24;

// One canonical mapping for the solver and all UE audio/visual consumers.
// Slowest first by measured three-flying-lap pace on the dry Aoyama course;
// regenerate with the road_clean_pace example when changing the profiles.
/// Number of immutable ROAD SPORT family IDs.
pub const ROAD_FAMILY_COUNT: usize = 17;
const ROAD_GRID: [usize; CARS] = [
    8, 8, // GR86
    7, 7, // FL5
    2, 2, // Mustang
    1, 1, // Z
    0, 0, // Supra
    3, 3, // M2
    4, 4,  // 718
    11, // DB11 AMR
    6,  // GT-R
    12, // MC20
    5,  // R8
    16, // Charger R/T
    13, // 296 GTB
    14, // 765LT
    10, // Camaro ZL1 1LE
    15, // Revuelto
    9,  // one Corvette ZR1 ZTK, from the last spot
];

/// Zero-based production family for a zero-based ROAD SPORT slot.
pub fn road_family_for_slot(slot: usize) -> Option<usize> {
    ROAD_GRID.get(slot).copied()
}

/// The cars of every road family, by [`road_family`] number.
fn road_specs() -> [VehicleParams; ROAD_FAMILY_COUNT] {
    [
        include_str!("../../../assets/vehicles/road_supra.spec.json"),
        include_str!("../../../assets/vehicles/road_z.spec.json"),
        include_str!("../../../assets/vehicles/road_mustang.spec.json"),
        include_str!("../../../assets/vehicles/road_m2.spec.json"),
        include_str!("../../../assets/vehicles/road_718.spec.json"),
        include_str!("../../../assets/vehicles/road_r8.spec.json"),
        include_str!("../../../assets/vehicles/road_gtr.spec.json"),
        include_str!("../../../assets/vehicles/road_fl5.spec.json"),
        include_str!("../../../assets/vehicles/road_gr86.spec.json"),
        include_str!("../../../assets/vehicles/road_zr1.spec.json"),
        include_str!("../../../assets/vehicles/road_camaro_zl1.spec.json"),
        include_str!("../../../assets/vehicles/road_db11.spec.json"),
        include_str!("../../../assets/vehicles/road_mc20.spec.json"),
        include_str!("../../../assets/vehicles/road_296gtb.spec.json"),
        include_str!("../../../assets/vehicles/road_765lt.spec.json"),
        include_str!("../../../assets/vehicles/road_revuelto.spec.json"),
        include_str!("../../../assets/vehicles/road_charger70.spec.json"),
    ]
    .map(|s| VehicleParams::from_json_str(s).expect("bundled road vehicle spec is valid"))
}

// Administrative witness (not driver foresight): settled, facing forward,
// not trying to drive, with an actual stopped body overlapping the projected
// road-local forward strip. A genuinely powered/rejoining front car ages as before.
fn waits_for_stopped_body(w: &World, i: usize, pit_held: impl Fn(usize) -> bool) -> bool {
    let cars = w.vehicles();
    let Some(e) = cars.get(i) else {
        return false;
    };
    let Some(u) = w.last_tick_inputs().get(i) else {
        return false;
    };
    if u.throttle > 0.045
        || w.is_withdrawn(VehicleId(i))
        || w.driver(VehicleId(i)).is_some_and(|d| d.rejoin_status().0)
    {
        return false;
    }
    let track = w.track();
    let f = track.frame_at(e.coord.s);
    let st = e.vehicle.state();
    if st.velocity.xz().length() > 0.35 || st.forward().dot(f.tangent) < 0.91 {
        return false;
    }
    let own = e.vehicle.params().collision_box();
    let hlen = 0.5 * own.length;
    let hwid = 0.5 * own.width;
    cars.iter().enumerate().any(|(j, lead)| {
        if j == i || pit_held(j) || w.is_withdrawn(VehicleId(j)) {
            return false;
        }
        let ds = track.signed_delta_s(e.coord.s, lead.coord.s);
        if ds <= 0.25 || ds > 12. {
            return false;
        }
        let p = lead.vehicle.state();
        if p.velocity.xz().length() > 0.35 {
            return false;
        }
        let d = lead.vehicle.params().collision_box();
        let dq = track.frame_at(lead.coord.s);
        let extent_s = (p.forward().dot(dq.tangent).abs() * d.length
            + p.right().dot(dq.tangent).abs() * d.width)
            * 0.5;
        let extent_t = (p.forward().dot(dq.lateral).abs() * d.length
            + p.right().dot(dq.lateral).abs() * d.width)
            * 0.5;
        // Between the box centres, not the CGs.
        let gap_s = ds + d.center_x * p.forward().dot(dq.tangent)
            - own.center_x * st.forward().dot(f.tangent);
        let lead_t = lead.coord.t + d.center_x * p.forward().dot(dq.lateral);
        let ego_path_t =
            e.coord.t + ds * st.forward().dot(f.lateral) / st.forward().dot(f.tangent).max(0.91);
        gap_s - hlen - extent_s <= 4.5 && (ego_path_t - lead_t).abs() < hwid + extent_t - 0.12
    })
}

/// Sim ticks per second (`1 / sim_core::SIM_DT`; a compile-time check below keeps the two equal).
pub const TICKS_PER_S: f64 = 60.0;
const _: () = assert!(TICKS_PER_S * sim_core::SIM_DT == 1.0);

/// `CarStatus::pit_phase`: racing.
pub const PIT_RACING: u32 = 0;
/// `CarStatus::pit_phase`: called, still on the track.
pub const PIT_BOXING: u32 = 1;
/// `CarStatus::pit_phase`: on the pit surface, not yet stopped.
pub const PIT_IN_LANE: u32 = 2;
/// `CarStatus::pit_phase`: stopped in the box (`speed < 0.5`).
pub const PIT_STATIONARY: u32 = 3;
/// `CarStatus::pit_phase`: released, still on the pit surface.
pub const PIT_RELEASED: u32 = 4;

/// `CarStatus::pace_mode`: normal.
pub const PACE_NORMAL: u32 = 0;
/// `CarStatus::pace_mode`: push.
pub const PACE_PUSH: u32 = 1;
/// `CarStatus::pace_mode`: save.
pub const PACE_SAVE: u32 = 2;
/// `CarStatus::pace_mode`: no strategist.
pub const PACE_NONE: u32 = 3;

/// `CarStatus::run_state`: running.
pub const RUN_RUNNING: u32 = 0;
/// `CarStatus::run_state`: retired, stopped where it is (shown).
pub const RUN_RETIRED: u32 = 1;
/// `CarStatus::run_state`: withdrawn by the marshals (not shown).
pub const RUN_WITHDRAWN: u32 = 2;

/// `CarStatus::dnf_reason`: none.
pub const DNF_NONE: u32 = 0;
/// `CarStatus::dnf_reason`: beached.
pub const DNF_BEACHED: u32 = 1;
/// `CarStatus::dnf_reason`: retired by the pit procedure (`wants_retire`).
pub const DNF_PIT: u32 = 2;
/// `CarStatus::dnf_reason`: other (stall and similar race-control retirements).
pub const DNF_OTHER: u32 = 3;

// ---------------------------------------------------------------------------------------
// Constants copied from the accepted test sources
// ---------------------------------------------------------------------------------------

/// `blue_flag_stage_c/identity.rs`.
const APPROACH_M: f64 = 300.0;
const RETENTION_M: f64 = 400.0;
const RELEASE_CLEARANCE_M: f64 = 20.0;
const MAX_PROGRESS_M: f64 = 100.0;
/// `blue_flag_stage_c/identity.rs::ABILITY_SEED`.
const ABILITY_SEED: u64 = 0xB2;
/// `pb2_scratch/runner.rs`: the grid's lateral amplitude.
const GRID_D_LAT_M: f64 = 2.117;

/// `phase6b/mod.rs::RACE_STOP_LAPS`.
pub const RACE_STOP_LAPS: (u32, u32) = (16, 20);
/// `phase6b/mod.rs::PACE_BIAS_PUSH`.
pub const PACE_BIAS_PUSH: f64 = 0.10;
/// `phase6b/mod.rs::PACE_BIAS_SAVE`.
pub const PACE_BIAS_SAVE: f64 = -0.10;

/// A retired car on the track is recovered (withdrawn) this long after it stopped [ticks]
/// (`docs/stopped-car-on-track.md` 4.2: 120 s).
pub const RECOVERY_TICKS: u64 = 7200;
/// A running car without 0.5 m of progress for this long is retired by race control [ticks]
/// (120 s, audit A3-3ab-01). The one value of the product and of the test runner
/// (`pb2_scratch/runner.rs`). It must not fire before the gravel law's own end (about 71 s):
/// at 60 s it retired two cars tangled in a gravel trap without a Beached record.
pub const PRODUCT_RETIRE_STALL_TICKS: u64 = 7200;
/// A retired car below this speed has stopped; from then on it is held [m/s].
const STOPPED_MPS: f64 = 0.5;
/// A retired hazard car that has not stopped this long after its retirement is withdrawn at
/// once [ticks] (`docs/stopped-car-on-track.md` A4.1: 45 s).
pub const STOP_TIMEOUT_TICKS: u64 = 2700;

/// Largest per-tick movement `RaceTiming` accepts before it resynchronises [m]
/// (`blue_flag_stage_c/wiring.rs`).
const TIMING_MAX_DS_M: f64 = 5.0;

const BLUE_FLAG_CONFIG: BlueFlagConfig = BlueFlagConfig {
    approach_m: APPROACH_M,
    retention_m: RETENTION_M,
    release_clearance_m: RELEASE_CLEARANCE_M,
    max_progress_m: MAX_PROGRESS_M,
};

/// Whether a latched hazard car is withdrawn on `tick`: `RECOVERY_TICKS` after its hold started,
/// or `STOP_TIMEOUT_TICKS` after its retirement if it never stopped (4.2, A4.1).
fn recovery_due(retire_tick: Option<u64>, hold_start: Option<u64>, tick: u64) -> bool {
    match hold_start {
        Some(start) => tick >= start + RECOVERY_TICKS,
        None => retire_tick.is_some_and(|r| tick >= r + STOP_TIMEOUT_TICKS),
    }
}

/// `phase6b/mod.rs::race_rules`.
pub fn race_rules() -> PitRules {
    PitRules {
        window_open_s: 1500.0,
        window_close_s: 2100.0,
        min_stationary_s: 25.0,
        call_s: 3300.0,
        ticks_per_s: 60.0,
    }
}

fn course_pit_rules(course: Option<&CourseRules>) -> PitRules {
    let mut rules = race_rules();
    if let Some(course) = course {
        rules.call_s = course.pit_call_s;
    }
    rules
}

fn validate_pit_course(
    course: Option<&CourseRules>,
    pit: &PitLaneDef,
    length: f64,
) -> Result<(), SessionError> {
    if let Some(course) = course {
        return course.validate_pit(pit, length).map_err(SessionError::Pit);
    }
    if !pit.is_valid(length) {
        return Err(SessionError::Pit(
            "definition invalid for this track".into(),
        ));
    }
    Ok(())
}

/// The runner's race length: no finish within any run (`pb2_scratch/runner.rs::race_config`).
pub const UNLIMITED_LAPS: u32 = 1_000_000;

/// APP1: a real starting grid's distance between successive positions [m] (formula1.com: each
/// car 8 m ahead of the next, staggered two-wide).
pub const REAL_GRID_POSITION_M: f64 = 8.0;
/// Qualifying noise on a driver's pace score (pace spans 0.4..0.9): the seeded grid is the drivers sorted by
/// `pace + N(0, this)` (`Pb2Config::seeded_field`).
pub const QUALI_NOISE: f64 = 0.06;

/// Line crossings a car makes before its first racing lap: every grid slot is behind the
/// start/finish line (sim-race grid N4), so the launch crosses it once and `laps_completed`
/// counts that crossing. The ordering `(laps_completed, s)` needs that count; the race length
/// does not include it (a 5-lap race is five full laps after the launch crossing).
pub const GRID_LINE_CROSSINGS: u32 = 1;

/// `pb2_scratch/runner.rs::race_config`, with the race length (`total_laps`; the runner's is
/// [`UNLIMITED_LAPS`]). When the leader completes `total_laps` the race control goes to
/// `Finished`: every car keeps running (none is held), blue flags and the pass observation stop.
///
/// `retire_stall_ticks` is [`PRODUCT_RETIRE_STALL_TICKS`], which the runner uses too.
fn race_config(total_laps: u32) -> RaceConfig {
    RaceConfig {
        sim_dt: sim_core::SIM_DT,
        countdown_ticks: 120,
        // `laps_completed` includes the launch crossing (GRID_LINE_CROSSINGS).
        total_laps: if total_laps >= UNLIMITED_LAPS {
            total_laps
        } else {
            total_laps + GRID_LINE_CROSSINGS
        },
        retire_stall_ticks: PRODUCT_RETIRE_STALL_TICKS,
        retire_stall_ds: 0.5,
    }
}

/// The race's drivers (`Pb2Config::seeded_field`): each one's form jittered from the seed, then sorted into
/// the grid by `pace + N(0, QUALI_NOISE)`, best first (index = grid slot = car number - 1).
fn seeded_field(race: &Rng, models: Vec<DriverModel>) -> Vec<DriverModel> {
    let mut g = race.derive("field");
    let mut scored: Vec<(f64, DriverModel)> = models
        .into_iter()
        .map(|m| {
            let (m, quali) = day_form(&mut g, m);
            (quali, m)
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().map(|(_, m)| m).collect()
}

/// One driver's form of the day, and the qualifying score it gives.
fn day_form(g: &mut Rng, mut m: DriverModel) -> (DriverModel, f64) {
    let mut jit = |v: f64, sd: f64, lo: f64, hi: f64| (v + g.normal(0.0, sd)).clamp(lo, hi);
    m.pace = jit(m.pace, 0.03, 0.4, 0.9);
    m.aggression = jit(m.aggression, 0.06, 0.1, 0.9);
    m.risk_tolerance = jit(m.risk_tolerance, 0.06, 0.1, 0.9);
    m.consistency = jit(m.consistency, 0.04, 0.5, 1.0);
    m.error_rate = jit(m.error_rate, 0.02, 0.0, 0.2);
    let quali = m.pace + g.normal(0.0, QUALI_NOISE);
    (m, quali)
}

/// Nobody: the pool index of a car of a race without personas.
const NO_PERSON: usize = usize::MAX;

/// The drivers of a race in grid order, as `(pool index or [`NO_PERSON`], abilities)`: what the
/// cars are spawned with, apart from a measurement's fixed `skill`. `mixed` is the resolved race
/// of two classes.
fn race_drivers(
    config: &Pb2Config,
    seed: u64,
    n: usize,
    mixed: Option<&Resolved>,
) -> Vec<(usize, DriverModel)> {
    let race_rng = Rng::from_seed(seed);
    let seeded = config.seeded_field || mixed.is_some();
    let mut drivers: Vec<(usize, DriverModel)> = match config.personas {
        Some(roster_seed) => personas::seated(n, seed, roster_seed, seeded),
        None => {
            let mut models = abilities();
            models.truncate(n);
            if seeded {
                models = seeded_field(&race_rng, models);
            }
            models.into_iter().map(|m| (NO_PERSON, m)).collect()
        }
    };
    // Who sits where is drawn with the race, or with the roster when people keep their seats.
    let seats = Rng::from_seed(config.personas.unwrap_or(seed));
    match mixed {
        Some(race) => {
            let sizes: Vec<usize> = race.parts.iter().map(|p| p.cars.len()).collect();
            drivers = mixed::share_drivers(&drivers, &sizes);
            for p in race.parts.iter().filter(|p| p.class == RaceClass::Road) {
                let part = &mut drivers[p.cars.clone()];
                road_seats(&seats, part);
                road_manners(part);
            }
        }
        None if config.spectator_road => {
            if config.seeded_field {
                road_seats(&seats, &mut drivers);
            }
            road_manners(&mut drivers);
        }
        None => {}
    }
    if config.abilities {
        if let Some(roster_seed) = config.personas {
            if seeded && !config.quali_session {
                qualifying_ability_order(config, roster_seed, mixed, &mut drivers);
            }
            let rain =
                config.surface_condition == sim_track::surface::SurfaceCondition::LightRainWithWets;
            for (pool, model) in &mut drivers {
                *model = abilities::apply_race(*model, *pool, rain);
            }
        }
    }
    drivers
}

/// Without a qualifying session the grid is the draw: the qualifying ability moves a driver's
/// score of that draw. Each class is ordered on its own; the road grid stays as it was drawn.
fn qualifying_ability_order(
    config: &Pb2Config,
    roster_seed: u64,
    mixed: Option<&Resolved>,
    drivers: &mut [(usize, DriverModel)],
) {
    let scores = personas::draw_scores(roster_seed, drivers.len());
    let score = |pool: usize| {
        let drawn = scores
            .iter()
            .find(|s| s.0 == pool)
            .expect("seated from this draw");
        drawn.1 + abilities::grid_bonus(pool)
    };
    let mut order = |part: &mut [(usize, DriverModel)]| {
        part.sort_by(|a, b| score(b.0).total_cmp(&score(a.0)));
    };
    match mixed {
        Some(race) => {
            for p in race.parts.iter().filter(|p| p.class != RaceClass::Road) {
                order(&mut drivers[p.cars.clone()]);
            }
        }
        None if config.spectator_road => {}
        None => order(drivers),
    }
}

/// The tyre wear multipliers in grid order, or `None` when abilities are off.
fn tyre_wear_factors(config: &Pb2Config, drivers: &[(usize, DriverModel)]) -> Option<Vec<f64>> {
    (config.abilities && config.personas.is_some()).then(|| {
        drivers
            .iter()
            .map(|(pool, _)| abilities::tyre_wear_factor(*pool))
            .collect()
    })
}

/// The delays of the start signal in grid order: the drivers' own, or the start ability's.
fn start_reactions(config: &Pb2Config, drivers: &[(usize, DriverModel)]) -> Vec<f64> {
    let on = config.abilities && config.personas.is_some();
    drivers
        .iter()
        .map(|(pool, model)| {
            if on && *pool != NO_PERSON {
                abilities::start_reaction(model, *pool)
            } else {
                model.reaction_time
            }
        })
        .collect()
}

/// The road grid is set by car pace, not driver qualifying: seats are drawn independently,
/// preserving every driver's actual attributes.
fn road_seats(race: &Rng, drivers: &mut [(usize, DriverModel)]) {
    let mut seating = race.derive("road_seats");
    for i in (1..drivers.len()).rev() {
        drivers.swap(i, seating.range_i64(0, i as i64 + 1) as usize);
    }
}

/// Nobody drives a road car at the limit.
fn road_manners(drivers: &mut [(usize, DriverModel)]) {
    for (_, driver) in drivers {
        driver.aggression *= 0.80;
        driver.risk_tolerance *= 0.75;
        driver.error_rate *= 0.30;
    }
}

/// The driver a car gets in a race with personas.
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    /// Index of the person in the name pool.
    pub pool: usize,
    /// The person's type, an index of [`personas::TYPES`].
    pub persona: usize,
    /// The abilities the car is spawned with.
    pub model: DriverModel,
}

/// Who sits in each car (index = car id) of the race `config` describes, without building it.
/// `race` is the resolved setup, for races built by [`RaceSession::new_from_resolved`]. `None`
/// when the configuration has personas off.
pub fn persona_lineup(config: &Pb2Config, race: Option<&Resolved>, seed: u64) -> Option<Vec<Seat>> {
    config.personas?;
    let n = race.map_or(CARS, |r| r.field.len());
    let mixed = race.filter(|r| r.class == RaceClass::Mixed);
    let seats = race_drivers(config, seed, n, mixed)
        .into_iter()
        .map(|(pool, model)| Seat {
            pool,
            persona: usize::from(personas::ASSIGNMENT[pool]),
            model,
        })
        .collect();
    Some(seats)
}

/// Number of abilities a person can be strong or weak at.
pub const ABILITY_COUNT: usize = 4;

/// The strong and weak ability of a person (name pool index): 0 rain, 1 qualifying, 2 starts,
/// 3 tyres. `None` outside the pool.
pub fn ability_of(pool: usize) -> Option<(u8, u8)> {
    abilities::assignment(pool).map(|(strong, weak)| (strong as u8, weak as u8))
}

/// `grid_spawn.rs::varied_models(0xB2, 24)`, the abilities of Stage C (values verbatim).
fn abilities() -> Vec<DriverModel> {
    let mut rng = Rng::from_seed(ABILITY_SEED).derive("varied_models");
    (0..CARS)
        .map(|_| DriverModel {
            pace: rng.range_f64(0.4, 0.9),
            braking_skill: rng.range_f64(0.4, 0.9),
            cornering_skill: rng.range_f64(0.4, 0.9),
            racecraft: rng.range_f64(0.1, 0.9),
            aggression: rng.range_f64(0.1, 0.9),
            consistency: rng.range_f64(0.5, 1.0),
            overtaking_skill: rng.range_f64(0.3, 0.8),
            defending_skill: rng.range_f64(0.3, 0.8),
            wet_skill: rng.range_f64(0.3, 0.8),
            tyre_management: rng.range_f64(0.3, 0.8),
            risk_tolerance: rng.range_f64(0.1, 0.9),
            reaction_time: rng.range_f64(0.15, 0.35),
            spatial_awareness: rng.range_f64(0.6, 1.0),
            error_rate: rng.range_f64(0.0, 0.2),
        })
        .collect()
}

// ---------------------------------------------------------------------------------------
// Strategy arm
// ---------------------------------------------------------------------------------------

/// Which cars have a strategist (`phase6b/mod.rs::StrategyArm`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyArm {
    /// Nobody: the random plan, as 6B.
    None,
    /// Every car.
    All,
    /// Odd cars; even cars keep the random plan.
    Odd,
    /// Even cars; odd cars keep the random plan.
    Even,
}

impl StrategyArm {
    /// Whether car `i` has a strategist.
    pub fn has(self, i: usize) -> bool {
        match self {
            StrategyArm::None => false,
            StrategyArm::All => true,
            StrategyArm::Odd => i % 2 == 1,
            StrategyArm::Even => i % 2 == 0,
        }
    }

    /// `0` None, `1` All, `2` Odd, `3` Even (the FFI encoding).
    pub fn from_code(code: u32) -> Option<StrategyArm> {
        match code {
            0 => Some(StrategyArm::None),
            1 => Some(StrategyArm::All),
            2 => Some(StrategyArm::Odd),
            3 => Some(StrategyArm::Even),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------------------
// Wiring (copies of the accepted test wiring)
// ---------------------------------------------------------------------------------------

/// Orchestration wiring of Stage C (`blue_flag_stage_c/wiring.rs`).
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
struct StageCWiring {
    timing: RaceTiming,
    authority: BlueFlagAuthority,
    /// A race of two classes: the flags for cars of the faster class.
    between_classes: Option<BlueFlagAuthority>,
    errors: Vec<(u64, BlueFlagError)>,
}

fn flag_signals(authority: &BlueFlagAuthority, tick: u64) -> Vec<Option<BlueFlagSignal>> {
    authority
        .flags()
        .iter()
        .map(|flag| match flag {
            None => None,
            // A passer index that does not fit u32 cannot occur for a real
            // grid; drop that signal (keep the slot) instead of panicking.
            Some(f) => u32::try_from(f.passer).ok().map(|passer| BlueFlagSignal {
                passer,
                episode: f.episode,
                issue_tick: f.issue_tick,
                valid_tick: tick,
            }),
        })
        .collect()
}

impl StageCWiring {
    fn new(world: &World) -> Result<StageCWiring, BlueFlagError> {
        let n = world.vehicles().len();
        Ok(StageCWiring {
            timing: RaceTiming::new(world.track(), n),
            authority: BlueFlagAuthority::new(world.track(), n, BLUE_FLAG_CONFIG)?,
            between_classes: None,
            errors: Vec::new(),
        })
    }

    fn laps(&self, car: usize) -> u32 {
        self.timing.timer(car).laps_completed()
    }

    /// The flags of the tick, and those between two classes (empty for a race of one class).
    #[allow(clippy::type_complexity)]
    fn signals(
        &mut self,
        world: &World,
        rc: &RaceControl,
    ) -> (Vec<Option<BlueFlagSignal>>, Vec<Option<BlueFlagSignal>>) {
        let tick = world.sim_tick();
        for (i, entry) in world.vehicles().iter().enumerate() {
            self.timing
                .update(i, world.track(), entry.coord.s, tick, TIMING_MAX_DS_M);
        }
        let green = rc.state() == RaceState::Green;
        let cars: Vec<BlueFlagCar> = world
            .vehicles()
            .iter()
            .enumerate()
            .map(|(i, entry)| BlueFlagCar {
                confirmed_laps: self.laps(i),
                timing_started: self.timing.timer(i).has_started(),
                s: entry.coord.s,
                // Green, released, neither retired nor checkered.
                eligible: green && !rc.is_held(i),
            })
            .collect();
        let mut run = |authority: &mut BlueFlagAuthority| {
            let result = if tick == 1 {
                // Reconcile the initial physical projection explicitly, as the v7 wiring does.
                authority.reanchor(tick, &cars)
            } else {
                authority.update(tick, &cars).map(|_| ())
            };
            if let Err(e) = result {
                self.errors.push((tick, e));
            }
            flag_signals(authority, tick)
        };
        let own = run(&mut self.authority);
        (
            own,
            self.between_classes.as_mut().map(run).unwrap_or_default(),
        )
    }
}

/// Translates race control's pit decisions into World calls (`phase6b/mod.rs::PitWiring`).
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
struct PitWiring {
    ctl: PitControl,
    call_policy: PitCallPolicy,
    team_strategy: Option<team_pit::TeamPit>,
    /// The teams of the slower classes of a mixed race: each class has its own window and service.
    other_classes: Vec<team_pit::TeamPit>,
    strategy_v2: Option<team_strategy_v2::TeamStrategyV2>,
    /// Temperature of the fresh set, per car [deg C].
    fit_temp_c: Vec<f64>,
    refuel_kg: f64,
    /// Every car's racing laps and fuel per lap, where the stop refuels for the rest of the race.
    refuel: Option<Vec<(u32, f64)>>,
    /// Seconds the stop takes longer for every kilogram put in, the same for every car of a class.
    refuel_s_per_kg: Vec<f64>,
    held_call: Vec<bool>,
    requested: Vec<bool>,
    retired_on_pit: Vec<u32>,
    /// Whether the race runs (cars not held by the race state; 6B Open 10). Set by the caller
    /// before `update`; true by default.
    race_running: bool,
}

impl PitWiring {
    fn new(world: &World, def: PitLaneDef, rules: PitRules, plan: PitPlan) -> PitWiring {
        let n = plan.stop_lap.len();
        PitWiring {
            ctl: PitControl::new(def, rules, plan, world.track().length()),
            call_policy: PitCallPolicy::Legacy,
            team_strategy: None,
            other_classes: Vec::new(),
            strategy_v2: None,
            fit_temp_c: vec![60.0; n],
            refuel_kg: 0.0,
            refuel: None,
            refuel_s_per_kg: vec![0.0; n],
            held_call: vec![false; n],
            requested: vec![false; n],
            retired_on_pit: vec![0; n],
            race_running: true,
        }
    }

    fn update(
        &mut self,
        world: &mut World,
        green: Option<u64>,
        retired: &dyn Fn(usize) -> bool,
        cross: &[Vec<u64>],
        global_green: bool,
        hazards: &[bool],
    ) {
        let tick = world.sim_tick();
        let inputs: Vec<PitCarInput> = world
            .vehicles()
            .iter()
            .enumerate()
            .map(|(i, e)| PitCarInput {
                laps: e.laps_completed,
                s: e.coord.s,
                t: e.coord.t,
                speed: e.vehicle.state().forward_speed().abs(),
                services_done: e.vehicle.services_done(),
                retired: retired(i),
            })
            .collect();
        if let Some(mode) = self.strategy_v2.as_mut() {
            mode.update(
                world,
                &mut self.ctl,
                &inputs,
                cross,
                green.is_some() && self.race_running,
                global_green,
                hazards,
            );
        } else if green.is_some() && self.race_running {
            if let Some(strategy) = self.team_strategy.as_mut() {
                strategy.update(&mut self.ctl, world, &inputs, cross);
                for other in &mut self.other_classes {
                    other.update(&mut self.ctl, world, &inputs, cross);
                }
            } else if let PitCallPolicy::Laps { first, last } = self.call_policy {
                // One extra early stop per lap, only for a team with a
                // telemetry/traffic reason and a clear local entry. Everyone
                // else retains their staggered default, never beyond lap 5.
                for (i, c) in inputs.iter().enumerate() {
                    if c.retired
                        || !(first..last).contains(&c.laps)
                        || !self.ctl.at_call_gate(c.s)
                        || self.ctl.state(i) != PitState::Out
                    {
                        continue;
                    }
                    let hot = world
                        .dash(VehicleId(i))
                        .is_some_and(|d| d.tyre_temp_c.into_iter().any(|t| t >= 108.0));
                    let mut slowed = false;
                    let mut occupied = 0;
                    for (j, o) in inputs.iter().enumerate() {
                        let ds = world.track().signed_delta_s(c.s, o.s);
                        if i != j && !o.retired && (0.0..32.0).contains(&ds) {
                            slowed |= (c.t - o.t).abs() < 2.6 && c.speed > o.speed + 2.5;
                        }
                        if i != j && !o.retired && ds.abs() < 70.0 && self.ctl.is_called(j) {
                            occupied += 1;
                        }
                    }
                    if occupied == 0 && (hot || slowed) {
                        self.ctl.advance_for_strategy(i, c.laps, c.s);
                    }
                }
            }
        }
        self.ctl
            .update_running(tick, green, self.race_running, &inputs);
        for i in 0..inputs.len() {
            let id = VehicleId(i);
            let called = self.ctl.is_called(i);
            if called {
                let (box_s, box_offset_m) = self.ctl.box_of(i);
                world.set_pit_call(
                    id,
                    Some(PitInstruction {
                        box_s,
                        box_offset_m,
                        released: self.ctl.is_released(i),
                    }),
                );
                if !self.requested[i] && self.ctl.stationary_s(i) > 0.0 {
                    self.requested[i] = true;
                    let refuel_kg = match &self.refuel {
                        None => self.refuel_kg,
                        Some(plan) => {
                            let (laps, per_lap) = plan[i];
                            let track = world.track();
                            let e = &world.vehicles()[i];
                            let gone = f64::from(e.laps_completed)
                                + sim_track::distance_from_start_finish(
                                    e.coord.s,
                                    track.start_finish_s(),
                                    track.length(),
                                ) / track.length();
                            let to_go = f64::from(laps + GRID_LINE_CROSSINGS) - gone;
                            let fuel = (e.vehicle.state().consumables)
                                .and_then(|c| c.fuel_kg)
                                .unwrap_or(0.0);
                            race_setup::refuel_kg(per_lap, to_go.max(0.0), fuel)
                        }
                    };
                    let req = ServiceRequest {
                        tyre_time_s: Some(
                            self.ctl.tyre_time_s(i) + self.refuel_s_per_kg[i] * refuel_kg,
                        ),
                        refuel_kg,
                        fit_temp_c: self.fit_temp_c[i],
                        compound: None,
                    };
                    if let Some(mode) = self.strategy_v2.as_mut() {
                        if !mode.request(world, i, req) {
                            self.requested[i] = false;
                        }
                    } else {
                        world.request_service(id, req);
                    }
                }
            } else if self.held_call[i] {
                world.set_pit_call(id, None);
                if self.strategy_v2.is_some() {
                    self.requested[i] = false;
                }
            }
            self.held_call[i] = called;
        }
    }

    fn race_control(&mut self, world: &mut World, rc: &mut RaceControl, tick: u64) {
        for i in 0..self.held_call.len() {
            let id = VehicleId(i);
            if self.held_call[i] && !rc.is_retired(i) {
                rc.hold_progress(i, world.vehicles()[i].coord.s, tick);
            }
            if self.ctl.wants_retire(i) && !rc.is_retired(i) {
                rc.retire(i);
            }
            let on_pit =
                world.track().surface_at(world.vehicles()[i].coord) == SurfaceKind::PitLane;
            if rc.is_retired(i) && on_pit && !world.is_withdrawn(id) {
                self.retired_on_pit[i] += 1;
                if self.retired_on_pit[i] >= 3600 {
                    world.withdraw(id);
                }
            }
        }
    }

    fn holds_call(&self, i: usize) -> bool {
        self.held_call[i]
    }
}

/// Connects the strategists to the timing they may see and the calls they may make
/// (`phase6b/mod.rs::StrategyWiring`).
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
struct StrategyWiring {
    ai: StrategyAi,
    mode: Vec<PaceMode>,
}

impl StrategyWiring {
    fn new(ai: StrategyAi, n: usize) -> StrategyWiring {
        StrategyWiring {
            ai,
            mode: vec![PaceMode::Normal; n],
        }
    }

    fn update(
        &mut self,
        world: &mut World,
        pit: &mut PitWiring,
        green: Option<u64>,
        retired: &dyn Fn(usize) -> bool,
    ) {
        let tick = world.sim_tick();
        let field: Vec<PublicCar> = world
            .vehicles()
            .iter()
            .enumerate()
            .map(|(i, e)| PublicCar {
                laps: e.laps_completed,
                on_pit: world.track().surface_at(e.coord) == SurfaceKind::PitLane,
                stopped: matches!(pit.ctl.state(i), PitState::Released | PitState::Done),
                retired: retired(i),
            })
            .collect();
        let own: Vec<Option<OwnReading>> = (0..field.len())
            .map(|i| {
                world.dash(VehicleId(i)).map(|d| OwnReading {
                    stint_laps: d.stint_laps,
                    tyre_min_c: d.tyre_temp_c[0].min(d.tyre_temp_c[1]),
                })
            })
            .collect();
        for (i, call) in self.ai.update(tick, green, &field, &own) {
            if call.box_this_lap {
                pit.ctl.set_stop_lap(i, field[i].laps);
            }
            if call.pace_mode != self.mode[i] {
                self.mode[i] = call.pace_mode;
                let bias = match call.pace_mode {
                    PaceMode::Push => PACE_BIAS_PUSH,
                    PaceMode::Normal => 0.0,
                    PaceMode::Save => PACE_BIAS_SAVE,
                };
                world.set_pace_bias(VehicleId(i), bias);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Errors and snapshots
// ---------------------------------------------------------------------------------------

/// Why [`RaceSession::new`] failed.
#[derive(Debug)]
pub enum SessionError {
    /// The track JSON is invalid.
    Track(TrackIoError),
    /// The vehicle spec JSON is invalid.
    Vehicle(VehicleParamsError),
    /// The pit lane JSON is invalid, or does not fit the track.
    Pit(String),
    /// The 24-car grid does not fit the track.
    Grid(GridError),
    /// No matching time-optimal line exists for the requested track and spec, or a car has no
    /// baked dive limits (overtaking v3 G2 Amendment 2).
    OvertakingLine(String),
    /// A spawn failed.
    World(sim_core::WorldError),
    /// The blue-flag authority configuration is invalid.
    Wiring(BlueFlagError),
    /// The selected weather is not available for this field.
    WeatherNotSupported,
    /// The given vehicle spec is not the one of the class of the race setup.
    ClassMismatch,
    IncidentCapture(IncidentCaptureError),
    /// Invalid initial strategy compound recipe.
    StrategyTyre(String),
}

impl core::fmt::Display for SessionError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SessionError::Track(e) => write!(f, "track JSON: {e}"),
            SessionError::Vehicle(e) => write!(f, "vehicle spec JSON: {e}"),
            SessionError::Pit(e) => write!(f, "pit lane JSON: {e}"),
            SessionError::Grid(e) => write!(f, "grid: {e}"),
            SessionError::OvertakingLine(e) => write!(f, "overtaking line: {e}"),
            SessionError::World(e) => write!(f, "world: {e}"),
            SessionError::Wiring(e) => write!(f, "wiring: {e:?}"),
            SessionError::WeatherNotSupported => write!(
                f,
                "rain requires a GT3, Formula AX-26 or Road Sport spectator field"
            ),
            SessionError::IncidentCapture(e) => write!(f, "incident observation: {e:?}"),
            SessionError::StrategyTyre(e) => write!(f, "strategy tyre: {e}"),
            SessionError::ClassMismatch => {
                write!(
                    f,
                    "the vehicle spec does not belong to the class of the race setup"
                )
            }
        }
    }
}

impl std::error::Error for SessionError {}

/// Read-only status of one car (`docs/phase-6d-viewer-wiring.md` section 3). Unknown floats
/// are `NaN`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarStatus {
    /// `VehicleId`.
    pub car: u32,
    /// Display position, 1-based (the place in [`RaceSession::classification`]).
    pub position: u32,
    /// Completed laps.
    pub laps: u32,
    /// Arc length along the track [m].
    pub s: f64,
    /// Lateral offset (`+t` is left) [m].
    pub t: f64,
    /// Forward speed [m/s].
    pub speed_mps: f64,
    /// One of the `PIT_*` constants.
    pub pit_phase: u32,
    /// `PitControl::stops`.
    pub stops: u32,
    /// Compound id (the dash's, else the session's consumables).
    pub compound_id: u32,
    /// Laps on this tyre set (the dash's, else 0).
    pub stint_laps: u32,
    /// Fuel [kg] (dash; `NaN` when unknown).
    pub fuel_kg: f64,
    /// Front-axle mean tyre temperature [degC] (dash; `NaN` when unknown).
    pub tyre_temp_front_c: f64,
    /// Rear-axle mean tyre temperature [degC] (dash; `NaN` when unknown).
    pub tyre_temp_rear_c: f64,
    /// One of the `PACE_*` constants.
    pub pace_mode: u32,
    /// Physical lifecycle (`RUN_*`); a checked car can still be retired or withdrawn in cooldown.
    pub run_state: u32,
    /// Race-result DNF (`DNF_*`). A valid checker result survives a physical cooldown retirement.
    pub dnf_reason: u32,
    /// Gap to the leader at the last common S/F crossing, or checker time if both have finished [s].
    pub gap_to_leader_s: f64,
    /// Gap to the car ahead in the classification [s] (`NaN` when unknown or retired).
    pub interval_s: f64,
    /// Last full lap time [s], frozen at a valid checker (`NaN` until two crossings are known).
    pub last_lap_s: f64,
}

// ---------------------------------------------------------------------------------------
// The PB2 race setup
// ---------------------------------------------------------------------------------------

/// The settings of a `pb2_scratch/runner.rs::run` race, as one value: the switches the runner
/// reads from its environment variables (`PB2_FOUNDATION`, `PB2_ATTACK` / `PB2_OWNERSHIP`,
/// `PB2_MISTAKE_PSIZE`, `PB2_M2`, `PB2_M3B`, `PB2_LB`, `PB2_HW`, `PB2_PLG`, `PB2_WT`, `PB2_AAF`,
/// `PB2_AO`, `PB2_AAF2`, `PB2_MM`, `PB2_MJ`, `PB2_FLATOUT`, `PB2_PITRETURN`) and the field
/// (`RunOptions::mixed`).
///
/// [`RaceSession::new_with_config`] calls the same `World` setters in the runner's order, and a
/// setter only when its value differs from the default, as the runner does when the variable is
/// unset. [`Pb2Config::default`] is every switch off: the race is bit-identical to
/// [`RaceSession::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pb2Config {
    /// Optional constant weather for desktop spectator fields.
    pub surface_condition: sim_track::surface::SurfaceCondition,
    /// Desktop rules for short-format pit stops. Legacy for other presets.
    pub pit_call_policy: PitCallPolicy,
    /// The mixed field of the 6C races `n >= 7` (four variants, `RunOptions::mixed`). Off: every
    /// car is the given spec.
    pub mixed: bool,
    /// `PB2_FOUNDATION`: S1-S4 (`World::enable_overtaking_foundation`) with the baked lines.
    pub foundation: bool,
    /// `PB2_ATTACK` / `PB2_ATTACK_COMPONENTS` / `PB2_OWNERSHIP`: the attack options.
    pub attack: sim_core::AttackOptions,
    /// `PB2_MISTAKE_PSIZE`: `World::set_mistake_press_size` (`None`: not called).
    pub mistake_press_size: Option<f64>,
    /// `PB2_M2`: `World::set_mistake_not_breakdown`.
    pub mistake_not_breakdown: bool,
    /// `PB2_M3B`: `World::set_loss_mode` (0: not called).
    pub loss_mode: u8,
    /// `PB2_LB`: `World::set_late_brake_mode` (0: not called).
    pub late_brake_mode: u8,
    /// `PB2_HW` (HW1): `World::set_hot_wide`.
    pub hot_wide: bool,
    /// `PB2_PLG` (PL1): `World::set_power_limited_by_grip`.
    pub power_limited_by_grip: bool,
    /// `PB2_WT` (WT1): `World::set_wake_trail`.
    pub wake_trail: bool,
    /// `PB2_AAF` (AA1): `World::set_abort_ahead_free`.
    pub abort_ahead_free: bool,
    /// `PB2_AO` (AO1): `World::set_attack_ownership`.
    pub attack_ownership: bool,
    /// `PB2_AAF2` (AA2): `World::set_abort_nose_ahead_free`.
    pub abort_nose_ahead_free: bool,
    /// `PB2_MM` (MM1): `World::set_meet_margin`.
    pub meet_margin: bool,
    /// `PB2_MJ` (MJ1): `World::set_meet_jump_guard`.
    pub meet_jump_guard: bool,
    /// `PB2_FLATOUT` (F1): `World::set_flat_out_straights_enabled(true)`.
    pub flat_out_straights: bool,
    /// `PB2_PITRETURN` (F1b): `World::set_pit_return_check_enabled(true)`.
    pub pit_return_check: bool,
    /// `FOLLOW_GAP_DR` (C-d1, the perception delay in the following gap):
    /// `World::set_follow_gap_fix(dr, geom)`, called only when either is on.
    pub follow_gap_dr: bool,
    /// `FOLLOW_GAP_GEOM` (C-d2, curvature and own yaw in the following gap).
    pub follow_gap_geom: bool,
    /// The race length in laps ([`UNLIMITED_LAPS`]: the runner's, no finish).
    pub total_laps: u32,
    /// APP1 (user decision 2026-12-08): the standing grid at real spacing, successive positions
    /// [`REAL_GRID_POSITION_M`] apart (twice that within a column). Off: the 2-car-length
    /// grid, bit-identical.
    pub real_grid: bool,
    /// APP1 launch driver changes (`World::set_start_lanes`: the first path starts at the car's
    /// actual offset, the time gap ramps in after the start). Off: bit-identical.
    pub start_lanes: bool,
    /// APP1 (user 2026-12-09): the field differs per race seed. Each driver gets a seeded "form"
    /// (small jitter on pace, aggression, risk tolerance, consistency and error rate), and the drivers
    /// are sorted by `pace + qualifying noise` into the grid, so car number `i + 1` always starts in
    /// slot `i` (the pole sitter is car 1) while who sits in it varies. Off: the fixed drivers in
    /// fixed slots, bit-identical.
    pub seeded_field: bool,
    /// Opt-in desktop-only field; the legacy four-car fixtures are kept.
    pub spectator_gt3: bool,
    /// Include the two additional product GT3 profiles, selected independently of the old benchmark roster.
    pub spectator_gt3_expanded: bool,
    /// Production-road field (separate roster and consumables).
    pub spectator_road: bool,
    /// APP1 fix I (incident flags): a spun, unretired car in REJOIN with its centre inside the
    /// track limits is a known hazard to the others (`World::set_track_incidents`).
    /// Off: bit-identical.
    pub incident_flags: bool,
    /// Observe incidents without changing physics or the driving policy.
    pub incident_log: bool,
    /// Incident adjudication is a later stage; product presets keep this off.
    pub stewards: bool,
    /// Racecraft v2 (`docs/driving/DESIGN-CONTRACT.md`), `World::set_racecraft_v2`. On in the
    /// product presets since 2026-12-27; off gives the old driving bit for bit (except the return
    /// from a wall, `rejoin.rs`). The old driving may be removed when the user has watched races
    /// of the released app and does not want it back.
    pub racecraft_v2: bool,
    /// A1 (`docs/attack-defence-contract.md`): the follower's look, `World::set_tow_look` (0 off, 1 evaluate only,
    /// 2 on). Off: bit-identical.
    pub tow_look: u8,
    /// Green-flag pass preparation (`World::set_green_pass_preparation`). Read only for the
    /// expanded GT3 field with `incident_flags` over 5 or 8 laps; on in every preset.
    pub green_pass_preparation: bool,
    /// Tyre-only short service (9.5 s minimum stop). Read only for expanded GT3 and Road Sport over
    /// 8 laps with `PitCallPolicy::Laps`; on in every preset.
    pub brisk_pit: bool,
    /// Team-by-team pit calls (`docs/pit-team-strategy.md`). Read only for GT3, Road Sport or the formula
    /// stop, over 8 laps with `PitCallPolicy::Laps`; on in every preset. Off: staggered calls.
    pub team_pits: bool,
    /// How the rules written for 5 and 8 laps read the race length. The presets keep
    /// [`LengthRules::Product58`]; only [`race_setup::resolve`] chooses the other.
    pub length_rules: LengthRules,
    /// Drivers with personalities (ADR-0019): the seed that draws who starts and where they sit
    /// (the app's roster seed). `None`: the drivers of the cars, as before.
    pub personas: Option<u64>,
    /// Opt-in strategy compound/pace/pit rules; product defaults remain off.
    pub strategy_v2: bool,
    /// Each person's strong and weak ability ([`abilities`]). Read only with personas. Off:
    /// bit-identical.
    pub abilities: bool,
    /// The grid comes from a qualifying session, so the draw takes no qualifying ability.
    /// Read only with [`Pb2Config::abilities`].
    pub quali_session: bool,
}

impl Default for Pb2Config {
    fn default() -> Self {
        Pb2Config {
            surface_condition: sim_track::surface::SurfaceCondition::Dry,
            pit_call_policy: PitCallPolicy::Legacy,
            mixed: false,
            foundation: false,
            attack: sim_core::AttackOptions::default(),
            mistake_press_size: None,
            mistake_not_breakdown: false,
            loss_mode: 0,
            late_brake_mode: 0,
            hot_wide: false,
            power_limited_by_grip: false,
            wake_trail: false,
            abort_ahead_free: false,
            attack_ownership: false,
            abort_nose_ahead_free: false,
            meet_margin: false,
            meet_jump_guard: false,
            flat_out_straights: false,
            pit_return_check: false,
            follow_gap_dr: false,
            follow_gap_geom: false,
            total_laps: UNLIMITED_LAPS,
            real_grid: false,
            start_lanes: false,
            incident_flags: false,
            incident_log: false,
            stewards: false,
            racecraft_v2: false,
            tow_look: 0,
            seeded_field: false,
            spectator_road: false,
            spectator_gt3: false,
            spectator_gt3_expanded: false,
            green_pass_preparation: true,
            brisk_pit: true,
            team_pits: true,
            length_rules: LengthRules::Product58,
            personas: None,
            strategy_v2: false,
            abilities: false,
            quali_session: false,
        }
    }
}

impl Pb2Config {
    /// The present PB2 overtaking setup, the MJ1 races (`target/gp/mj.sh`, `race_mj`):
    /// foundation, attack with ownership, flat-out straights, `PB2_MISTAKE_PSIZE = 1`, M2,
    /// M3B 1, LB 1, HW, WT, PLG, AAF, and AO1 + AA2 + MM1 + MJ1. The field is `mixed`.
    pub fn pb2_current(mixed: bool) -> Self {
        let mut attack = sim_core::AttackOptions::coupled(true);
        attack.ownership = true;
        Pb2Config {
            surface_condition: sim_track::surface::SurfaceCondition::Dry,
            pit_call_policy: PitCallPolicy::Legacy,
            mixed,
            foundation: true,
            attack,
            mistake_press_size: Some(1.0),
            mistake_not_breakdown: true,
            loss_mode: 1,
            late_brake_mode: 1,
            hot_wide: true,
            power_limited_by_grip: true,
            wake_trail: true,
            abort_ahead_free: true,
            attack_ownership: true,
            abort_nose_ahead_free: true,
            meet_margin: true,
            meet_jump_guard: true,
            flat_out_straights: true,
            pit_return_check: false,
            follow_gap_dr: false,
            follow_gap_geom: false,
            total_laps: UNLIMITED_LAPS,
            real_grid: false,
            start_lanes: false,
            incident_flags: false,
            incident_log: false,
            stewards: false,
            racecraft_v2: false,
            tow_look: 0,
            seeded_field: false,
            spectator_road: false,
            spectator_gt3: false,
            spectator_gt3_expanded: false,
            green_pass_preparation: true,
            brisk_pit: true,
            team_pits: true,
            length_rules: LengthRules::Product58,
            personas: None,
            strategy_v2: false,
            abilities: false,
            quali_session: false,
        }
    }

    /// The APP1 spectator app's race (PLAN APP1, user decision 2026-12-08): [`Self::pb2_current`]
    /// with the following-gap fix on (both C-d1 and C-d2), `total_laps` laps, and the APP1 start and
    /// incident fixes (real 8 m grid, S10b two-wide start lanes, incident flags; user 2026-12-09).
    ///
    /// This is the single canonical product preset (`docs/product-preset.md`): the shipped
    /// UE app uses it via `SIM_PRESET_APP`, while [`Self::default`] remains the bit-identical
    /// legacy baseline for regression tests only. Keep the FFI preset construction in sync
    /// with this function; `app_setup_passes_match_session_short` in sim-ffi guards the match.
    pub fn app(mixed: bool, total_laps: u32) -> Self {
        Pb2Config {
            follow_gap_dr: true,
            follow_gap_geom: true,
            total_laps,
            real_grid: true,
            start_lanes: true,
            incident_flags: true,
            racecraft_v2: true,
            seeded_field: true,
            ..Self::pb2_current(mixed)
        }
    }

    /// GT3 spectator variant of [`Self::app`]: the shipped UE app's GT3 field
    /// (`SIM_PRESET_APP` with setup.mixed 2 or 3, selected in sim-ffi). Adds the
    /// spectator GT3 field flags and `tow_look = 3` (sustained-following tactical
    /// look). Note the asymmetry this preserves on purpose: the A1 evaluation of
    /// `tow_look` failed its preregistered criteria as a *general* driver feature
    /// (docs/attack-defence-contract.md), but mode 3 is part of the shipped GT3
    /// product preset; `app()`/`pb2_current()` keep it off. Keep the FFI GT3
    /// construction calling this function so the preset has one definition here.
    pub fn app_gt3(expanded: bool, total_laps: u32) -> Self {
        Pb2Config {
            spectator_gt3: true,
            spectator_gt3_expanded: expanded,
            tow_look: 3,
            ..Self::app(true, total_laps)
        }
    }

    /// Default road sprint, also used by test drives.
    pub fn app_road() -> Self {
        Self::app_road_laps(5)
    }

    /// Road Sport shares the spectator distance/pit rules but keeps its field and tyres.
    pub fn app_road_laps(laps: u32) -> Self {
        Self::road_race(if laps == 8 { 8 } else { 5 }).with_desktop_pits()
    }

    /// The road race of any length, without its pit rule.
    pub(crate) fn road_race(laps: u32) -> Self {
        Self {
            spectator_road: true,
            tow_look: 3,
            // Drivers need road-tyre braking and turn-in margin instead of
            // carrying the theoretical limit into every corner.
            flat_out_straights: false,
            late_brake_mode: 0,
            hot_wide: false,
            mistake_press_size: Some(0.40),
            ..Self::app(false, laps)
        }
    }

    /// Race format selected by the spectator menu. Keep the low-level presets
    /// independent so legacy experiments and unlimited races retain their rules.
    pub fn with_desktop_pits(mut self) -> Self {
        self.pit_call_policy = match self.total_laps {
            5 => PitCallPolicy::Disabled,
            8 => PitCallPolicy::Laps { first: 3, last: 5 },
            _ => PitCallPolicy::Legacy,
        };
        self
    }

    /// Diagnostics only: turns off the switches whose old environment variable is exactly `0`
    /// in `lookup` (`docs/environment-switches.md`). The library itself reads no environment
    /// variable; a test or example passes `|k| std::env::var(k).ok()`. No product path
    /// (sim-ffi, sim-wasm, the presets) calls this.
    pub fn with_diagnostic_switches(mut self, lookup: impl Fn(&str) -> Option<String>) -> Self {
        let off = |name: &str| lookup(name).as_deref() == Some("0");
        self.green_pass_preparation &= !off("RACING_EXPERIMENTAL_GREEN_PREP");
        self.brisk_pit &= !off("RACING_BRISK_PIT");
        self.team_pits &= !off("RACING_TEAM_PITS");
        self
    }

    /// The 6C acceptance race `n` (`pb2_6c_run`, `PB2_6C_RUN = n,...`): its seed and whether its
    /// field is mixed (`n >= 7`).
    pub fn race_6c(n: u64) -> (u64, bool) {
        (0x6C0A_0080 + n, n >= 7)
    }

    /// Calls the runner's setters after the lines are attached and before any spawn, in the
    /// runner's order.
    #[doc(hidden)]
    pub fn apply_world_settings(&self, world: &mut World) {
        world.set_attack_options(self.attack);
        if let Some(k) = self.mistake_press_size {
            world.set_mistake_press_size(k);
        }
        if self.mistake_not_breakdown {
            world.set_mistake_not_breakdown(true);
        }
        if self.loss_mode != 0 {
            world.set_loss_mode(self.loss_mode);
        }
        if self.late_brake_mode != 0 {
            world.set_late_brake_mode(self.late_brake_mode);
        }
        if self.hot_wide {
            world.set_hot_wide(true);
        }
        if self.power_limited_by_grip {
            world.set_power_limited_by_grip(true);
        }
        if self.wake_trail {
            world.set_wake_trail(true);
        }
        if self.abort_ahead_free {
            world.set_abort_ahead_free(true);
        }
        if self.attack_ownership {
            world.set_attack_ownership(true);
        }
        if self.abort_nose_ahead_free {
            world.set_abort_nose_ahead_free(true);
        }
        if self.meet_margin {
            world.set_meet_margin(true);
        }
        if self.meet_jump_guard {
            world.set_meet_jump_guard(true);
        }
        if self.flat_out_straights {
            world.set_flat_out_straights_enabled(true);
        }
        if self.pit_return_check {
            world.set_pit_return_check_enabled(true);
        }
        if self.follow_gap_dr || self.follow_gap_geom {
            world.set_follow_gap_fix(self.follow_gap_dr, self.follow_gap_geom);
        }
        if self.start_lanes {
            world.set_start_lanes(true);
        }
        if self.racecraft_v2 {
            world.set_racecraft_v2(true);
        }
        if self.tow_look != 0 {
            world.set_tow_look(self.tow_look);
        }
    }
}

/// A completed pass, read from the engagement status (`decision == "pass_completed"`) exactly as
/// the runner's `PB2_ATK_TRACE` prints its `ATK <tick> car <car> pass_completed opp <opp>` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassEvent {
    /// The sim tick of the runner's line (the tick the decision is first read, under green).
    pub tick: u64,
    /// The passing car.
    pub car: usize,
    /// The car passed (`None` if the status names none).
    pub opponent: Option<usize>,
}

// ---------------------------------------------------------------------------------------
// The session
// ---------------------------------------------------------------------------------------

/// A 24-car race with race control, consumables, pits, strategy and blue flags, the accepted
/// `pb2_scratch` race (`docs/phase-6d-viewer-wiring.md`).
pub struct RaceSession {
    incident_layout: IncidentLayout,
    world: World,
    incident_capture: Option<IncidentCapture>,
    rc: RaceControl,
    wiring: StageCWiring,
    pit: PitWiring,
    strategy: Option<StrategyWiring>,
    pit_def: PitLaneDef,
    rules: PitRules,
    arm: StrategyArm,
    green_tick: Option<u64>,
    /// The dry, paired Aoyama production-car start, not pit or retirement holds.
    /// The cars that hold their launch revs on the grid.
    road_grid: Range<usize>,
    /// The classes of a mixed race ([`RaceSession::classes`]).
    classes: Vec<race_setup::ClassPart>,
    /// What a race of two classes tells its drivers.
    class_rules: ClassRules,
    /// The class signals of the last tick, delivered or not.
    last_class_flags: Vec<Option<BlueFlagSignal>>,
    last_blue: Vec<Option<BlueFlagSignal>>,
    /// Per car: `cross[k]` is the sim tick at which `laps_completed` became `k + 1`.
    cross: Vec<Vec<u64>>,
    /// Race result only. These never feed RaceControl, driver signals, or the physics.
    results: CheckerResults,
    compound_id: u32,
    strategy_v2: bool,
    /// Inspection only (Engineering View `?retire=`): `(car, sim tick)` race-control retirements
    /// scheduled from outside, e.g. to look at the DNF display. Empty in every accepted race.
    scheduled_retire: Vec<(usize, u64)>,
    /// Per car: the retirement has been classified (`docs/stopped-car-on-track.md` 4.1).
    hazard_decided: Vec<bool>,
    /// Whether the retiring car needed on-track recovery when race control retired it.
    /// A pit infraction can be adjudicated after the car has rejoined the track.
    hazard_latched: Vec<bool>,
    /// Per car: the tick the retirement was classified (A4.1).
    retire_tick: Vec<Option<u64>>,
    /// Per car: the tick its hold started (it first stopped), for the recovery.
    hold_start: Vec<Option<u64>>,
    /// The track hazard flags delivered on the last tick.
    last_hazards: [bool; CARS],
    /// Read-only: per car, the engagement decision last read under green (the runner's `atk_prev`).
    decision_prev: Vec<&'static str>,
    /// Read-only: the completed passes so far.
    passes: Vec<PassEvent>,
    /// Racecraft v2: finds the passes in the cars' movement (`None` with the switch off).
    pass_watch: Option<pass_watch::PassWatch>,
    /// [`Pb2Config::incident_flags`].
    incident_flags: bool,
    spectator_stall_review: bool,
    /// Test drive: the one human-driven car and its input assists (docs/test-drive.md).
    player: Option<(usize, PlayerAssist)>,
    #[cfg(feature = "snapshot-tools")]
    snapshot_carry_over: bool,
    #[cfg(feature = "snapshot-tools")]
    snapshot_inputs: Option<ResumeInputs>,
}

/// Observation failure; results must remain pending after an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidentCaptureError {
    /// Observation is not enabled.
    Disabled,
    /// Insufficient capacity, or overflow while calculating required capacity.
    Capacity,
    /// Captured data disagreed with physical forces or was invalid.
    InvalidEvidence,
    /// Capture must be enabled before the first simulation tick.
    AlreadyStarted,
    /// No explicit first-corner definition exists for this track.
    UnsupportedTrack,
    /// Existing capture configuration cannot be changed after initialization.
    AlreadyConfigured,
    /// Stewards require the common incident log.
    StewardsNeedLog,
}

#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
struct IncidentCapture {
    log: incidents::IncidentLog,
    contacts: Vec<incidents::ContactSample>,
    vehicles: Vec<incidents::VehicleObservation>,
    ranks: Vec<VehicleId>,
    first_corner: Vec<incidents::FirstCorner>,
    first_corner_exit_s: f64,
    failure: Option<IncidentCaptureError>,
    book: Option<stewards::StewardBook>,
}

#[derive(Clone, Copy)]
enum IncidentLayout {
    Legacy,
    Selected(Option<f64>),
}

impl IncidentLayout {
    fn from_course(course: Option<&CourseRules>) -> Self {
        match course {
            Some(rules) => Self::Selected(rules.first_corner_exit_s),
            None => Self::Legacy,
        }
    }
}

const LEGACY_FIRST_CORNER_EXIT_S: f64 = 273.0;

impl IncidentCapture {
    fn supported_layout(track: &Track) -> bool {
        // Name is not identity. Compare the full evaluated centerline/frame
        // layout against the explicitly supported, bundled venue geometry.
        // Done once only when enabling observation; the off path is unchanged.
        let Ok(def) = sim_track::track_from_json_str(include_str!(
            "../../../assets/tracks/aoyama_ring.track.json"
        )) else {
            return false;
        };
        let Ok(reference) = Track::build(&def) else {
            return false;
        };
        if track.name() != reference.name()
            || track.is_closed() != reference.is_closed()
            || track.start_finish_s() != reference.start_finish_s()
            || track.length().to_bits() != reference.length().to_bits()
            || track.frame_count() != reference.frame_count()
        {
            return false;
        }
        (0..track.frame_count()).all(|i| {
            let s = (i as f64 * Track::FRAME_SPACING_M).min(track.length());
            let a = track.frame_at(s);
            let b = reference.frame_at(s);
            a.position == b.position
                && a.tangent == b.tangent
                && a.lateral == b.lateral
                && a.width_left == b.width_left
                && a.width_right == b.width_right
                && a.curvature == b.curvature
                && a.banking == b.banking
                && a.camber == b.camber
        })
    }
    fn new(
        world: &World,
        enabled: bool,
        layout: IncidentLayout,
    ) -> Result<Self, IncidentCaptureError> {
        let track = world.track();
        let first_corner_exit_s = match layout {
            IncidentLayout::Legacy if Self::supported_layout(track) => LEGACY_FIRST_CORNER_EXIT_S,
            IncidentLayout::Selected(Some(exit)) => exit,
            _ => return Err(IncidentCaptureError::UnsupportedTrack),
        };
        let n = world.vehicles().len();
        let mut log = incidents::IncidentLog::new(n).map_err(|_| IncidentCaptureError::Capacity)?;
        log.set_track_length(track.length());
        let mut first_corner = Vec::new();
        first_corner
            .try_reserve_exact(n)
            .map_err(|_| IncidentCaptureError::Capacity)?;
        first_corner.resize(n, incidents::FirstCorner::default());
        Ok(Self {
            log,
            contacts: Vec::new(),
            vehicles: Vec::new(),
            ranks: Vec::new(),
            first_corner,
            first_corner_exit_s,
            failure: None,
            book: if enabled {
                Some(stewards::StewardBook::new(
                    n,
                    stewards::Thresholds::default(),
                )?)
            } else {
                None
            },
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct CheckerFinish {
    laps: u32,
    tick: u64,
    within_tick: f64,
}

#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
struct CheckerResults {
    distance: u32,
    /// Per car: the classes of a race have their own windows.
    mandatory: [Option<(u32, u32)>; CARS],
    started: bool,
    order: [Option<CheckerFinish>; CARS],
    seen: [bool; CARS],
}

fn mandatory_window(policy: PitCallPolicy) -> Option<(u32, u32)> {
    match policy {
        PitCallPolicy::Laps { first, last } => Some((first, last)),
        _ => None,
    }
}

impl CheckerResults {
    fn new(total_laps: u32, policy: PitCallPolicy) -> Self {
        Self {
            distance: if (1..UNLIMITED_LAPS).contains(&total_laps) {
                total_laps + GRID_LINE_CROSSINGS
            } else {
                0
            },
            mandatory: [mandatory_window(policy); CARS],
            started: false,
            order: [None; CARS],
            seen: [false; CARS],
        }
    }

    fn observe(
        &mut self,
        entries: [Option<CheckerFinish>; CARS],
        eligible: impl Fn(usize, Option<(u32, u32)>) -> bool,
    ) {
        if self.distance == 0 {
            return;
        }
        let mut crossings: Vec<_> = entries
            .into_iter()
            .enumerate()
            .filter_map(|(i, f)| f.map(|f| (i, f)))
            .collect();
        crossings.sort_by(|(a, x), (b, y)| x.within_tick.total_cmp(&y.within_tick).then(a.cmp(b)));
        for (i, f) in crossings {
            if self.seen[i] {
                continue;
            }
            if !self.started {
                if f.laps < self.distance || !eligible(i, self.mandatory[i]) {
                    continue;
                }
                self.started = true;
            }
            // The initial grid crossing is never a completed racing lap.
            if f.laps <= GRID_LINE_CROSSINGS {
                continue;
            }
            self.seen[i] = true;
            if eligible(i, self.mandatory[i]) {
                self.order[i] = Some(f);
            }
        }
    }

    fn compare(&self, a: usize, b: usize) -> std::cmp::Ordering {
        match (self.order[a], self.order[b]) {
            (Some(x), Some(y)) => y
                .laps
                .cmp(&x.laps)
                .then(x.tick.cmp(&y.tick))
                .then(x.within_tick.total_cmp(&y.within_tick))
                .then(a.cmp(&b)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        }
    }
}

impl RaceSession {
    /// Builds the race of `pb2_scratch/runner.rs::run` (non-mixed, consumables
    /// `race_default`, pits on) for `arm`.
    pub fn new(
        track_json: &str,
        spec_json: &str,
        pit_json: &str,
        seed: u64,
        arm: StrategyArm,
    ) -> Result<RaceSession, SessionError> {
        Self::new_with_overtaking(
            track_json,
            spec_json,
            pit_json,
            seed,
            arm,
            false,
            sim_core::AttackOptions::default(),
        )
    }

    /// Builds an opt-in race for overtaking evaluation using the same S1-S4 setup as the runner.
    pub fn new_with_overtaking(
        track_json: &str,
        spec_json: &str,
        pit_json: &str,
        seed: u64,
        arm: StrategyArm,
        foundation: bool,
        attack: sim_core::AttackOptions,
    ) -> Result<RaceSession, SessionError> {
        let config = Pb2Config {
            foundation,
            attack,
            ..Pb2Config::default()
        };
        Self::new_with_config(track_json, spec_json, pit_json, seed, arm, &config)
    }

    /// Builds the race of `pb2_scratch/runner.rs::run` with the runner's switches set as in
    /// `config` ([`Pb2Config`]; the default is [`RaceSession::new`]).
    pub fn new_with_config(
        track_json: &str,
        spec_json: &str,
        pit_json: &str,
        seed: u64,
        arm: StrategyArm,
        config: &Pb2Config,
    ) -> Result<RaceSession, SessionError> {
        #[cfg(feature = "snapshot-tools")]
        let requested = (config, arm);
        // Enforce the road format at the session boundary as well as the menu.
        let config = if config.spectator_road {
            &Pb2Config {
                follow_gap_dr: config.follow_gap_dr,
                follow_gap_geom: config.follow_gap_geom,
                surface_condition: config.surface_condition,
                racecraft_v2: config.racecraft_v2,
                incident_log: config.incident_log,
                stewards: config.stewards,
                personas: config.personas,
                abilities: config.abilities,
                quali_session: config.quali_session,
                ..Pb2Config::app_road_laps(config.total_laps)
            }
        } else {
            config
        };
        let arm = if config.spectator_road {
            StrategyArm::None
        } else {
            arm
        };
        let mut session = Self::build(track_json, spec_json, pit_json, seed, arm, config, None)?;
        if config.personas.is_some() {
            session.world.enable_persona_battle_for_grid();
        }
        #[cfg(feature = "snapshot-tools")]
        let session = session.with_snapshot_inputs(ResumeInputs::capture(
            track_json,
            spec_json,
            pit_json,
            seed,
            requested,
            (config, arm),
            None,
        ));
        Ok(session)
    }

    /// Construct a race using an explicitly selected circuit and its calibration.
    /// The bundled default uses the established path for replay and native/WASM parity.
    pub fn new_on_course(
        assets: CourseAssets<'_>,
        spec_json: &str,
        seed: u64,
        setup: &race_setup::RaceSetup,
        qualifying_grid: Option<&[u32]>,
    ) -> Result<RaceSession, String> {
        Self::new_on_course_with(assets, spec_json, seed, setup, qualifying_grid, |_| {})
    }

    /// [`RaceSession::new_on_course`] for a caller that sets switches on the resolved race before
    /// it is built (the app's personas, following and strategy).
    pub fn new_on_course_with(
        assets: CourseAssets<'_>,
        spec_json: &str,
        seed: u64,
        setup: &race_setup::RaceSetup,
        qualifying_grid: Option<&[u32]>,
        customize: impl FnOnce(&mut Resolved),
    ) -> Result<RaceSession, String> {
        let rules = CourseRules::from_json(assets.entry, assets.geometry_json, assets.rules_json)?;
        if assets.entry.id() == DEFAULT_TRACK_ID {
            let mut race = match qualifying_grid {
                Some(grid) => race_setup::resolve_qualified(setup, seed, grid),
                None => race_setup::resolve(setup, seed),
            }
            .map_err(|reason| reason.text().to_owned())?;
            customize(&mut race);
            return Self::new_from_resolved(
                assets.geometry_json,
                spec_json,
                assets.pit_json,
                seed,
                &race,
            )
            .map_err(|error| error.to_string());
        }
        let mut race = race_setup::resolve_for_course(setup, seed, qualifying_grid, &rules, true)
            .map_err(|reason| reason.text().to_owned())?;
        customize(&mut race);
        Self::build_selected_course(assets, spec_json, seed, &race, &rules)
    }

    /// Measurement entry point for an unpublished circuit's tyre, fuel and pace calibration.
    #[cfg(feature = "snapshot-tools")]
    #[doc(hidden)]
    pub fn new_course_probe(
        assets: CourseAssets<'_>,
        spec_json: &str,
        seed: u64,
        setup: &race_setup::RaceSetup,
        scaled: bool,
        customize: impl FnOnce(&mut Resolved),
    ) -> Result<(Self, Resolved), String> {
        let rules = CourseRules::from_json(assets.entry, assets.geometry_json, assets.rules_json)?;
        if assets.entry.id() == DEFAULT_TRACK_ID || setup.qualifying {
            return Err("course probe requires a selected circuit without qualifying".into());
        }
        let mut race = race_setup::resolve_for_course(setup, seed, None, &rules, scaled)
            .map_err(|reason| reason.text().to_owned())?;
        customize(&mut race);
        let session = Self::build_selected_course(assets, spec_json, seed, &race, &rules)?;
        Ok((session, race))
    }

    fn build_selected_course(
        assets: CourseAssets<'_>,
        spec_json: &str,
        seed: u64,
        race: &Resolved,
        rules: &CourseRules,
    ) -> Result<Self, String> {
        let mut session = Self::build_on_course(
            assets.geometry_json,
            spec_json,
            assets.pit_json,
            seed,
            race.arm,
            &race.config,
            Some(race),
            Some(rules),
        )
        .map_err(|error| error.to_string())?;
        if session.world.track().asphalt_grip() != rules.asphalt_grip {
            return Err("circuit surface rules differ from the measured course".into());
        }
        if race.config.personas.is_some() {
            session.world.enable_persona_battle_for_grid();
        }
        #[cfg(feature = "snapshot-tools")]
        let session = session.with_snapshot_inputs(
            ResumeInputs::capture(
                assets.geometry_json,
                spec_json,
                assets.pit_json,
                seed,
                (&race.config, race.arm),
                (&race.config, race.arm),
                Some(race),
            )
            .for_selected_course(
                assets.entry.id(),
                assets
                    .rules_json
                    .ok_or("selected circuit rules are missing")?,
                rules.first_corner_exit_s,
            ),
        );
        Ok(session)
    }

    /// A qualifying attack on a selected circuit: the race's course values, nothing saved.
    pub(crate) fn new_attack_on_course(
        track_json: &str,
        spec_json: &str,
        pit_json: &str,
        seed: u64,
        race: &Resolved,
        rules: &CourseRules,
    ) -> Result<RaceSession, SessionError> {
        Self::build_on_course(
            track_json,
            spec_json,
            pit_json,
            seed,
            race.arm,
            &race.config,
            Some(race),
            Some(rules),
        )
    }

    /// Builds the race of a [`race_setup::RaceSetup`]. The settings are taken as resolved: nothing
    /// is rounded or replaced. `spec_json` is the class's own spec as the app passes it today
    /// (`formula_x` for Formula, which must match; GT3 and Road bring their own specs).
    pub fn new_from_resolved(
        track_json: &str,
        spec_json: &str,
        pit_json: &str,
        seed: u64,
        race: &Resolved,
    ) -> Result<RaceSession, SessionError> {
        let mut session = Self::build(
            track_json,
            spec_json,
            pit_json,
            seed,
            race.arm,
            &race.config,
            Some(race),
        )?;
        if race.config.personas.is_some() {
            session.world.enable_persona_battle_for_grid();
        }
        #[cfg(feature = "snapshot-tools")]
        let session = session.with_snapshot_inputs(ResumeInputs::capture(
            track_json,
            spec_json,
            pit_json,
            seed,
            (&race.config, race.arm),
            (&race.config, race.arm),
            Some(race),
        ));
        Ok(session)
    }

    /// `race` is `None` for the races of the presets: [`CARS`] cars from the fixed tables.
    fn build(
        track_json: &str,
        spec_json: &str,
        pit_json: &str,
        seed: u64,
        arm: StrategyArm,
        config: &Pb2Config,
        race: Option<&Resolved>,
    ) -> Result<RaceSession, SessionError> {
        Self::build_on_course(
            track_json, spec_json, pit_json, seed, arm, config, race, None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build_on_course(
        track_json: &str,
        spec_json: &str,
        pit_json: &str,
        seed: u64,
        arm: StrategyArm,
        config: &Pb2Config,
        race: Option<&Resolved>,
        course: Option<&CourseRules>,
    ) -> Result<RaceSession, SessionError> {
        if let Some(race) = race {
            race.check_initial_compounds()
                .map_err(SessionError::StrategyTyre)?;
        } else if config.strategy_v2 {
            return Err(SessionError::StrategyTyre(
                "strategy_v2 requires resolved setup".into(),
            ));
        }
        if config.stewards && !config.incident_log {
            return Err(SessionError::IncidentCapture(
                IncidentCaptureError::StewardsNeedLog,
            ));
        }
        if let Some(race) = race.filter(|r| r.class == RaceClass::Mixed) {
            return Self::build_mixed(track_json, pit_json, seed, race, course);
        }
        let n = race.map_or(CARS, |r| r.field.len());
        let length = short_race_rules(config);
        let window = config.pit_call_policy.window();
        let foundation = config.foundation;
        let def = sim_track::track_from_json_str(track_json).map_err(SessionError::Track)?;
        let track =
            Track::build(&def).map_err(|e| SessionError::Track(TrackIoError::Invalid(e)))?;
        let road_specs = config.spectator_road.then(road_specs);
        let params = if let Some(ref specs) = road_specs {
            specs[0].clone()
        } else {
            VehicleParams::from_json_str(spec_json).map_err(SessionError::Vehicle)?
        };
        let pit_def =
            PitLaneDef::from_json_str(pit_json).map_err(|e| SessionError::Pit(e.to_string()))?;
        validate_pit_course(course, &pit_def, track.length())?;

        let mut world = World::with_surface_condition(track, config.surface_condition);
        let gt3_specs = config.spectator_gt3.then(|| {
            use sim_core::variants::*;
            let count = if config.spectator_gt3_expanded {
                EXPANDED_SPECTATOR_GT3_COUNT
            } else {
                SPECTATOR_GT3_COUNT
            };
            (0..count)
                .map(expanded_spectator_gt3_params)
                .collect::<Vec<_>>()
        });
        let formula = foundation
            && !config.spectator_gt3
            // A road car qualifying beside Formula cars is handed the Formula spec.
            && !config.spectator_road
            && !config.mixed
            && spec_json
                .lines()
                .eq(include_str!("../../../assets/vehicles/formula_x.spec.json").lines());
        if race.is_some_and(|r| (r.class == RaceClass::Formula) != formula) {
            return Err(SessionError::ClassMismatch);
        }
        if config.surface_condition != sim_track::surface::SurfaceCondition::Dry
            && !(config.spectator_gt3
                || config.spectator_road
                || (formula && config.real_grid && config.start_lanes))
        {
            return Err(SessionError::WeatherNotSupported);
        }
        // Only the bundled, paired-grid app field. Edited specs and the
        // legacy evaluation preset retain their previous lines and controls.
        // from_baked_geometry also checks the actual track/spec hash.
        let formula_grid = formula && config.real_grid && config.start_lanes && length.paired_grid;
        let road_grid = config.spectator_road
            && config.real_grid
            && config.start_lanes
            && length.paired_grid
            && config.surface_condition == sim_track::surface::SurfaceCondition::Dry;
        // A qualifying attack is one car: only its own model needs a racing line.
        let lone = race
            .filter(|r| r.attack_driver.is_some())
            .map(|r| r.field[0].model);
        fn lines(specs: &[VehicleParams], lone: Option<usize>) -> &[VehicleParams] {
            lone.map_or(specs, |m| &specs[m..=m])
        }
        if course.is_some() {
            let selected_specs = |specs: &[VehicleParams]| {
                specs
                    .iter()
                    .enumerate()
                    .filter(|(model, _)| {
                        race.is_some_and(|r| r.field.iter().any(|car| car.model == *model))
                    })
                    .map(|(_, spec)| spec.clone())
                    .collect::<Vec<_>>()
            };
            let (specs, grip) = if let Some(specs) = road_specs.as_ref() {
                (
                    selected_specs(specs),
                    Some(if road_grid { 0.80 } else { 0.72 }),
                )
            } else if let Some(specs) = gt3_specs.as_deref() {
                (selected_specs(specs), None)
            } else {
                (vec![params.clone()], formula_grid.then_some(0.88))
            };
            if foundation || road_specs.is_some() {
                world.enable_overtaking_foundation();
            }
            world
                .attach_selected_course_lines(
                    &sim_track::course_rules::geometry_fingerprint(track_json),
                    &[(&specs, grip)],
                    RacingLine::DEFAULT_STEP_M,
                )
                .map_err(SessionError::OvertakingLine)?;
            world.set_planning_grip(grip);
        } else if let Some(specs) = road_specs.as_ref().map(|s| lines(s, lone)) {
            world.enable_overtaking_foundation();
            if road_grid {
                world.attach_road_grid_lines(specs, RacingLine::DEFAULT_STEP_M)
            } else {
                world.attach_spectator_road_lines(specs, RacingLine::DEFAULT_STEP_M)
            }
            .map_err(SessionError::OvertakingLine)?;
        } else if let Some(specs) = gt3_specs.as_ref().map(|s| lines(s, lone)) {
            if foundation {
                world.enable_overtaking_foundation();
            }
            world
                .attach_spectator_gt3_lines(specs, RacingLine::DEFAULT_STEP_M)
                .map_err(SessionError::OvertakingLine)?;
        } else if config.mixed {
            // The runner's mixed field: the four variants' lines (baked ones with the foundation).
            if foundation {
                world.enable_overtaking_foundation();
            }
            world.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
        } else if formula {
            // The one-make field reuses the route, NOT the GT powertrain or speed
            // profile. This spectator helper rebuilds braking from the actual
            // parameters and opts out of the prototype's late-braking bonuses.
            // Edited/unknown specs still take the normal hash validation below.
            world.enable_overtaking_foundation();
            if formula_grid {
                world.attach_spectator_formula_line(&params, RacingLine::DEFAULT_STEP_M)
            } else {
                world.attach_spectator_gt3_lines(
                    std::slice::from_ref(&params),
                    RacingLine::DEFAULT_STEP_M,
                )
            }
            .map_err(SessionError::OvertakingLine)?;
        } else {
            let line = if foundation {
                world.enable_overtaking_foundation();
                RacingLine::generate_optimal(world.track(), &params, RacingLine::DEFAULT_STEP_M)
                    .map_err(SessionError::OvertakingLine)?
            } else {
                RacingLine::generate(world.track(), &params, RacingLine::DEFAULT_STEP_M)
            };
            world.attach_racing_line(line);
        }
        config.apply_world_settings(&mut world);
        // Phase 6A: before any spawn.
        let rain =
            config.surface_condition == sim_track::surface::SurfaceCondition::LightRainWithWets;
        let consumables = if config.spectator_road {
            sim_core::ConsumablesConfig::road_summer()
        } else if rain {
            sim_core::ConsumablesConfig::race_rain()
        } else {
            sim_core::ConsumablesConfig::race_default()
        };
        world.set_consumables(Some(consumables));
        let road_stop = config.spectator_road && window.is_some();
        let pit_specs: Vec<VehicleParams> =
            if let Some(specs) = road_specs.as_ref().filter(|_| road_stop) {
                // Register the pit approach and braking profile for every road car, not just the Supra.
                specs.to_vec()
            } else if let Some(ref specs) = gt3_specs {
                specs.clone()
            } else if config.mixed {
                (0..sim_core::variants::VARIANT_COUNT)
                    .map(sim_core::variants::variant_params)
                    .collect()
            } else {
                vec![params.clone()]
            };
        if !config.spectator_road || road_stop {
            world.enable_pit_lane(pit_def, &pit_specs);
        }

        let coords: Vec<TrackCoord> = {
            let track = world.track();
            let line = world.racing_line().expect("racing line attached");
            let corridor = line.corridor();
            let trajectory = line.trajectory();
            let spec = GridSpec {
                n,
                car_length: road_specs
                    .as_ref()
                    .map_or(params.dimensions.length, |specs| {
                        specs
                            .iter()
                            .fold(0.0_f64, |max, spec| max.max(spec.dimensions.length))
                    }),
                car_width: road_specs
                    .as_ref()
                    .map_or(params.dimensions.width, |specs| {
                        specs
                            .iter()
                            .fold(0.0_f64, |max, spec| max.max(spec.dimensions.width))
                    }),
                d_lat: course.map_or(GRID_D_LAT_M, |r| r.grid.lateral_m),
                start_finish_s: track.start_finish_s(),
            };
            if config.real_grid {
                sim_race::build_grid_with_row_spacing(
                    track,
                    spec,
                    Some(2.0 * course.map_or(REAL_GRID_POSITION_M, |r| r.grid.stagger_m)),
                    // The two columns remain parallel until the first bend
                    // clears, instead of converging on the solo line at green.
                    |s| {
                        if formula_grid || course.is_some() {
                            0.0
                        } else {
                            trajectory.t_at(s)
                        }
                    },
                    |s| corridor.white_bounds(s),
                )
                .map_err(SessionError::Grid)?
            } else {
                build_grid(
                    track,
                    spec,
                    |s| trajectory.t_at(s),
                    |s| corridor.white_bounds(s),
                )
                .map_err(SessionError::Grid)?
            }
        };
        let race_rng = Rng::from_seed(seed);
        // The attack of a qualifying session brings its driver, already adjusted.
        let (reaction_times, tyre_wear, mut models): (_, _, Vec<DriverModel>) =
            match race.and_then(|r| r.attack_driver.as_ref()) {
                Some(&(_, m)) => (vec![m.reaction_time], None, vec![m]),
                None => {
                    let drivers = race_drivers(config, seed, n, None);
                    (
                        start_reactions(config, &drivers),
                        tyre_wear_factors(config, &drivers),
                        drivers.into_iter().map(|(_, m)| m).collect(),
                    )
                }
            };
        if let Some(skill) = race.and_then(|r| r.skill) {
            for m in &mut models {
                (m.braking_skill, m.cornering_skill) = (skill, skill);
            }
        }
        let position = |i: usize| {
            race.and_then(|r| r.grid.as_ref())
                .map_or(i, |g| g[i] as usize)
        };
        for i in 0..coords.len() {
            let coord = &coords[position(i)];
            let vid = VehicleId(i);
            let rng = sim_core::rng::driver_rng(&race_rng, vid);
            let model = race.map(|r| r.field[i].model);
            let mut car_params = if let Some(ref specs) = road_specs {
                specs[model.unwrap_or(ROAD_GRID[i])].clone()
            } else if let Some(ref specs) = gt3_specs {
                specs[model.unwrap_or_else(|| {
                    sim_core::variants::spectator_gt3_grid_style(i, config.spectator_gt3_expanded)
                })]
                .clone()
            } else if config.mixed {
                sim_core::variants::mixed_field_params(i)
            } else {
                params.clone()
            };
            let mut ratio = 1.0;
            if let Some(r) = race {
                let (base, r_k) = if config.strategy_v2 {
                    r.initial_tyre(i, consumables)
                        .map_err(SessionError::StrategyTyre)?
                } else {
                    (consumables, 1.0)
                };
                ratio = r_k;
                let mut compound = base.compound;
                if let (Some(w), Some(c)) = (&r.wear, compound.as_mut()) {
                    c.k_wear_per_j *= w.tyre_scale[i];
                    car_params.fuel.thermal_efficiency /= w.burn_scale[i];
                    car_params.fuel.idle_flow_kg_s *= w.burn_scale[i];
                }
                if let (Some(f), Some(c)) = (&tyre_wear, compound.as_mut()) {
                    c.k_wear_per_j *= f[i];
                }
                world.set_consumables(Some(sim_core::ConsumablesConfig {
                    compound,
                    start_fuel_kg: Some(r.start_fuel_kg[i]),
                    start_tyre_wear: r.start_tyre_wear,
                    ..base
                }));
            } else if let Some(f) = &tyre_wear {
                let mut own = consumables;
                if let Some(c) = own.compound.as_mut() {
                    c.k_wear_per_j *= f[i];
                }
                world.set_consumables(Some(own));
            }
            let got = world
                .spawn_with_driver(car_params, coord.s, coord.t, models[i], rng)
                .map_err(SessionError::World)?;
            assert_eq!(
                got, vid,
                "spawn_with_driver must assign VehicleId in call order"
            );
            if config.strategy_v2 {
                let extra = race
                    .and_then(|r| r.wear.as_ref())
                    .map_or(0.0, |w| w.brief_extra[i]);
                world.set_initial_compound_brief(vid, ratio, extra);
            } else if let Some(w) = race.and_then(|r| r.wear.as_ref()) {
                world.set_brief_extra_wear(vid, w.brief_extra[i]);
            }
        }
        world.set_consumables(Some(consumables));
        if formula_grid {
            world.prepare_formula_grid(&params);
        } else if road_grid {
            world.prepare_road_grid();
        }
        if road_specs.is_some() && config.real_grid && config.start_lanes {
            world.prepare_observed_grid_torque();
        }
        if length.gt3_recovery && config.incident_flags {
            world.set_green_pass_preparation(config.green_pass_preparation);
            world.enable_divider_recovery();
            world.enable_runoff_overturn_retirement();
        }
        // Overtaking v3 G2 Amendment 2: every car has its baked dive limits (the runner asserts it).
        if !world.dive_limit_errors().is_empty() {
            return Err(SessionError::OvertakingLine(format!(
                "dive limits: {:?}",
                world.dive_limit_errors()
            )));
        }
        let mut rc = RaceControl::new(&reaction_times, race_config(config.total_laps));
        rc.try_transition(RaceState::Gridded).expect("Gridded");
        rc.try_transition(RaceState::Countdown).expect("Countdown");
        let wiring = StageCWiring::new(&world).map_err(SessionError::Wiring)?;

        let brisk_pits =
            (config.spectator_gt3 || road_stop) && length.short_service && config.brisk_pit;
        // Single-seater tyre-only service: four corners in parallel. A crew
        // finishing work is not permission to depart into occupied pit traffic.
        let formula_stop = formula && length.short_service;
        if formula_grid || formula_stop {
            world.set_close_runoff_escape(true);
        }
        // Tyres only: no driver handover or refuelling. Allow the
        // release forecast to add traffic wait after the work is finished.
        const GT3_TYRE_SERVICE_MIN_S: f64 = 9.5;
        let mut rules = course_pit_rules(course);
        if formula_stop {
            rules.min_stationary_s = 3.0;
            world.use_brisk_pit_service_for_field();
        } else if brisk_pits {
            // This short race has tyre-only stops; no refuelling or driver change.
            rules.min_stationary_s = GT3_TYRE_SERVICE_MIN_S;
            world.use_brisk_pit_service_for_field();
        }
        // Do not tie the new policy to service speed (the legacy timing switch
        // still changes service time only), and keep custom/legacy races stable.
        let team_strategy = (config.spectator_gt3 || formula_stop || road_stop)
            && length.team_calls
            && config.team_pits
            && race.is_none_or(|r| r.stop_lap.is_none());
        let mut plan = PitPlan::for_field(&Rng::from_seed(seed).derive("pits"), n, RACE_STOP_LAPS);
        match config.pit_call_policy {
            PitCallPolicy::Legacy => {
                for i in (0..n).filter(|&i| arm.has(i)) {
                    plan.stop_lap[i] = u32::MAX;
                }
            }
            PitCallPolicy::Disabled | PitCallPolicy::Optional { .. } => {
                plan.stop_lap.fill(u32::MAX)
            }
            PitCallPolicy::Laps { last, .. } if team_strategy || config.strategy_v2 => {
                // Race control keeps only the mandatory fallback, not a rival's plan.
                plan.stop_lap.fill(last);
                if let Some(w) = race.and_then(|r| r.wear.as_ref()) {
                    plan.stop_lap.copy_from_slice(&w.last_lap);
                }
            }
            PitCallPolicy::Laps { first, last } => {
                // Seed rotates equally sized groups. Adjacent grid slots pick
                // different laps; the mandatory gate remains per car, not leader time.
                let span = last - first + 1;
                let phase = (seed % u64::from(span)) as u32;
                for i in 0..n {
                    plan.stop_lap[i] = first + (position(i) as u32 + phase) % span;
                }
            }
        }
        if let Some(lap) = race.and_then(|r| r.stop_lap) {
            plan.stop_lap.fill(lap);
        }
        if formula_stop {
            // Allocate bays from the pit exit back to its entrance. This distributes
            // traffic away from the first arrivals rather than routing every
            // later arrival across a finished car. Lane-clear rules still apply.
            for (i, bay) in plan.box_index.iter_mut().enumerate() {
                *bay = (CARS - 1 - i) as u32;
            }
            for time in &mut plan.tyre_time_s {
                *time = 3.0 + ((*time - 22.0) * 0.10).clamp(0.0, 0.60);
            }
        } else if brisk_pits {
            for time in &mut plan.tyre_time_s {
                *time = GT3_TYRE_SERVICE_MIN_S + ((*time - 22.0) * 0.4).clamp(0.0, 1.8);
            }
        }
        let mut pit = PitWiring::new(&world, pit_def, rules, plan);
        if config.strategy_v2 {
            pit.strategy_v2 = Some(team_strategy_v2::TeamStrategyV2::new(
                race.expect("validated setup"),
                seed,
            ));
        }
        // Fit a fresh set of the same compound: road tyres remain treaded in either weather.
        if rain || road_stop {
            pit.fit_temp_c.fill(consumables.start_tyre_temp_c);
        }
        pit.call_policy = config.pit_call_policy;
        pit.refuel = race
            .and_then(|r| r.wear.as_ref())
            .and_then(|w| w.refuel_plan());
        if let Some(w) = race.and_then(|r| r.wear.as_ref()) {
            pit.refuel_s_per_kg.clone_from(&w.refuel_s_per_kg);
        }
        if let Some((first, last)) = window {
            if team_strategy {
                pit.team_strategy = Some(team_pit::TeamPit::new(
                    pit_def,
                    first,
                    last,
                    rules.min_stationary_s,
                    rain,
                    consumables.compound.map_or(90.0, |c| c.t_opt_c),
                    formula_stop,
                ));
                if let (Some(r), Some(team)) = (race, pit.team_strategy.as_mut()) {
                    let mut stint = team_pit::Stint::product(last);
                    if let Some(w) = &r.wear {
                        stint.wear_scale[..n].copy_from_slice(&w.tyre_scale);
                        stint.last[..n].copy_from_slice(&w.last_lap);
                        stint.lap_scale = 8.0 / f64::from(config.total_laps);
                    }
                    if matches!(config.pit_call_policy, PitCallPolicy::Optional { .. }) {
                        stint.optional = Some((config.total_laps, race_setup::K_WEAR_S_PER_LAP));
                    }
                    team.set_stint(stint);
                }
            }
        }
        pit.ctl.set_call_policy(config.pit_call_policy);
        pit.ctl
            .set_fast_lane_release_forecast(brisk_pits || formula_stop);
        pit.ctl
            .set_swept_release_forecast(brisk_pits || formula_stop);
        pit.ctl.set_accelerating_pit_traffic(formula_stop);
        let strategy =
            (!config.strategy_v2 && arm != StrategyArm::None && window.is_none()).then(|| {
                let active: Vec<bool> = (0..n).map(|i| arm.has(i)).collect();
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

        let incident_layout = IncidentLayout::from_course(course);
        let incident_capture = if config.incident_log {
            Some(
                IncidentCapture::new(&world, config.stewards, incident_layout)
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
            arm,
            green_tick: None,
            road_grid: if road_grid { 0..n } else { 0..0 },
            classes: Vec::new(),
            class_rules: ClassRules::default(),
            last_class_flags: Vec::new(),
            last_blue: vec![None; n],
            cross: vec![Vec::new(); n],
            results: CheckerResults::new(config.total_laps, config.pit_call_policy),
            compound_id: consumables.compound_id,
            strategy_v2: config.strategy_v2,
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
            spectator_stall_review: (config.spectator_gt3 || config.spectator_road)
                && config.incident_flags,
            player: None,
            #[cfg(feature = "snapshot-tools")]
            snapshot_carry_over: false,
            #[cfg(feature = "snapshot-tools")]
            snapshot_inputs: None,
        })
    }

    /// Inspection only: race control retires `car` (DNF reason "other", as a mechanical
    /// failure would) in the first step that starts at a sim tick at or after `at_sim_tick`. The car is then held
    /// where it is like any retired car. Not used by any accepted race; a race without a
    /// schedule is bit-identical. An unknown car index is ignored.
    pub fn schedule_retire(&mut self, car: usize, at_sim_tick: u64) {
        if car < self.cars() {
            self.scheduled_retire.push((car, at_sim_tick));
            #[cfg(feature = "snapshot-tools")]
            if self.sim_tick() == 0 {
                if let Some(inputs) = &mut self.snapshot_inputs {
                    inputs.schedule_retire(car, at_sim_tick);
                }
            }
        }
    }

    /// Test drive: `car` is driven by a human from now on. Its Driver no longer runs (the
    /// override path skips it), the strategist and the pit wiring treat it as a car that
    /// is not theirs, and race control's stall rule is told it is progressing. With `solo`
    /// the other cars are retired and withdrawn (no contact, no wake, hidden by the view).
    /// A session that never calls this is bit-identical to before.
    pub fn set_player(&mut self, car: usize, solo: bool) -> bool {
        if car >= self.cars() {
            return false;
        }
        self.player = Some((car, PlayerAssist::new()));
        if solo {
            for i in (0..self.cars()).filter(|&i| i != car) {
                self.rc.retire(i);
                self.world.withdraw(VehicleId(i));
            }
        }
        true
    }

    /// Test drive: the human's raw input for the coming ticks. Ignored without a player.
    pub fn set_player_input(&mut self, raw: PlayerRaw) {
        if let Some((_, assist)) = self.player.as_mut() {
            assist.set_raw(raw);
        }
    }

    /// The human-driven car, if any.
    pub fn player_car(&self) -> Option<usize> {
        self.player.as_ref().map(|(car, _)| *car)
    }

    /// Speed only: the per-car phases run on the pool; the result bits are the same.
    pub fn set_step_pool(&mut self, pool: Option<Arc<sim_core::pool::StepPool>>) {
        self.world.set_step_pool(pool);
    }

    /// Advances `n` sim ticks in the order of `pb2_scratch/runner.rs::run`.
    pub fn step(&mut self, n: u32) {
        for _ in 0..n {
            self.step_one();
            if self
                .incident_capture
                .as_ref()
                .is_some_and(|c| c.failure.is_some())
            {
                break;
            }
        }
    }

    /// Enable raw contact observation before the first tick. Product presets remain off.
    pub fn enable_contact_observation(&mut self) -> Result<(), IncidentCaptureError> {
        self.enable_incident_logging(false)
    }

    /// Enable the common log and optionally stewards, only before the first tick.
    pub fn enable_incident_logging(&mut self, stewards: bool) -> Result<(), IncidentCaptureError> {
        if self.world.sim_tick() != 0 {
            return Err(IncidentCaptureError::AlreadyStarted);
        }
        if let Some(c) = &self.incident_capture {
            if c.book.is_some() != stewards {
                return Err(IncidentCaptureError::AlreadyConfigured);
            }
        } else {
            self.incident_capture = Some(IncidentCapture::new(
                &self.world,
                stewards,
                self.incident_layout,
            )?);
        }
        #[cfg(feature = "snapshot-tools")]
        if let Some(inputs) = &mut self.snapshot_inputs {
            inputs.set_incident_mode(true, stewards);
        }
        Ok(())
    }

    /// Advance ticks or return the persistent observation failure.
    pub fn try_step_with_contact_observation(
        &mut self,
        n: u32,
    ) -> Result<(), IncidentCaptureError> {
        if self.incident_capture.is_none() {
            return Err(IncidentCaptureError::Disabled);
        }
        self.step(n);
        match self.incident_capture.as_ref().and_then(|c| c.failure) {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// Return the persistent capture status; failed captures remain incomplete.
    pub fn contact_observation_status(&self) -> Result<(), IncidentCaptureError> {
        match self.incident_capture.as_ref() {
            None => Err(IncidentCaptureError::Disabled),
            Some(capture) => capture.failure.map_or(Ok(()), Err),
        }
    }

    /// Export available raw samples, including those saved before a failure.
    /// Check `contact_observation_status` to determine whether they are complete.
    pub fn write_contact_observations(&self, out: impl std::io::Write) -> std::io::Result<()> {
        let capture = self
            .incident_capture
            .as_ref()
            .ok_or_else(|| std::io::Error::other("contact observation disabled"))?;
        incidents::incident_csv::write_contacts(out, &capture.log)
    }

    /// Export available raw vehicle samples; check status for completeness.
    pub fn write_vehicle_observations(&self, out: impl std::io::Write) -> std::io::Result<()> {
        let capture = self
            .incident_capture
            .as_ref()
            .ok_or_else(|| std::io::Error::other("contact observation disabled"))?;
        incidents::incident_csv::write_vehicles(out, &capture.log)
    }

    /// Export vehicle-event start candidates, including ambiguous starts.
    /// Candidates are not final incidents or stewards' decisions.
    pub fn write_vehicle_event_candidates(&self, out: impl std::io::Write) -> std::io::Result<()> {
        let capture = self
            .incident_capture
            .as_ref()
            .ok_or_else(|| std::io::Error::other("contact observation disabled"))?;
        incidents::incident_csv::write_vehicle_event_candidates(out, &capture.log)
    }

    /// Final records, published in detection order. Check observation status
    /// and all pending counts before treating a race's list as complete.
    pub fn incidents(&self) -> &[IncidentEvent] {
        self.incident_capture
            .as_ref()
            .map_or(&[], |c| c.log.incidents())
    }
    /// Append-only observed-time updates, even for open and blocked incidents.
    pub fn incident_views(&self) -> &[IncidentView] {
        self.incident_capture
            .as_ref()
            .map_or(&[], |c| c.log.incident_views())
    }
    /// All active non-contact intervals, including terminal conditions that may persist.
    pub fn pending_vehicle_incident_count(&self) -> usize {
        self.incident_capture
            .as_ref()
            .map_or(0, |c| c.log.pending_vehicle_incident_count())
    }
    /// Completed incidents waiting for an earlier unresolved record.
    pub fn pending_ordered_incident_count(&self) -> usize {
        self.incident_capture
            .as_ref()
            .map_or(0, |c| c.log.pending_ordered_incident_count())
    }
    /// Contact episodes still awaiting closure or the outcome window.
    pub fn pending_contact_count(&self) -> usize {
        self.incident_capture
            .as_ref()
            .map_or(0, |c| c.log.pending_contact_count())
    }
    pub fn write_incidents(&self, out: impl std::io::Write) -> std::io::Result<()> {
        let c = self
            .incident_capture
            .as_ref()
            .ok_or_else(|| std::io::Error::other("contact observation disabled"))?;
        incidents::incident_csv::write_incidents(out, &c.log)
    }

    pub fn write_incident_views(&self, out: impl std::io::Write) -> std::io::Result<()> {
        let c = self
            .incident_capture
            .as_ref()
            .ok_or_else(|| std::io::Error::other("contact observation disabled"))?;
        incidents::incident_csv::write_incident_views(out, &c.log)
    }

    /// All completed contact rulings, in decision time order (including weaker/unassigned episodes).
    pub fn rulings(&self) -> &[Ruling] {
        self.incident_capture
            .as_ref()
            .and_then(|c| c.book.as_ref())
            .map_or(&[], |b| b.rulings())
    }
    /// Time additions and warnings, never applied to driving controls.
    pub fn penalties(&self) -> &[PenaltyEvent] {
        self.incident_capture
            .as_ref()
            .and_then(|c| c.book.as_ref())
            .map_or(&[], |b| b.penalties())
    }
    /// Cumulative warnings not yet consumed by a three-warning addition.
    pub fn penalty_warnings(&self, car: usize) -> Option<u8> {
        let c = self.incident_capture.as_ref()?;
        let b = c.book.as_ref()?;
        (car < self.cars()).then(|| b.warnings(car))
    }
    /// Determine result availability without sorting, allocating, or materializing rows.
    pub fn official_status(&self) -> OfficialStatus {
        let capture = self.incident_capture.as_ref();
        let book = capture.and_then(|c| c.book.as_ref());
        match book {
            None => OfficialStatus::Disabled,
            Some(_)
                if self.results.started
                    && capture.is_some_and(|c| {
                        c.failure.is_none() && c.log.pending_contact_count() == 0
                    })
                    && (0..self.cars()).all(|i| {
                        self.results.seen[i] || self.physical_dnf_reason(i) != DNF_NONE
                    }) =>
            {
                OfficialStatus::Final
            }
            _ => OfficialStatus::Pending,
        }
    }
    /// The separate official classification. Before completion rows are provisional and retain raw order.
    pub fn official_classification(&self) -> OfficialClassification {
        let capture = self.incident_capture.as_ref();
        let book = capture.and_then(|c| c.book.as_ref());
        let original = self.classification();
        let status = self.official_status();
        let mut rows: Vec<_> = original
            .into_iter()
            .enumerate()
            .map(|(rank, car)| {
                let result = self.results.order[car];
                let seconds = book.map_or(0, |b| b.seconds(car));
                OfficialRow {
                    car,
                    original_position: rank as u32 + 1,
                    position: rank as u32 + 1,
                    laps: result.map_or(self.world.vehicles()[car].laps_completed, |f| f.laps),
                    checker_tick: result.map(|f| f.tick),
                    within_tick: result.map(|f| f.within_tick),
                    penalty_seconds: seconds,
                    remaining_warnings: book.map_or(0, |b| b.warnings(car)),
                }
            })
            .collect();
        if status == OfficialStatus::Final {
            stewards::sort_official(&mut rows);
        }
        OfficialClassification { status, rows }
    }
    /// Same official rows as the allocating API, using only caller-owned buffers.
    /// Stability of the live/retired partition and results.compare ties is preserved.
    pub fn official_classification_into(
        &self,
        ids: &mut [VehicleId],
        rows: &mut [OfficialRow],
    ) -> Option<OfficialStatus> {
        let n = self.cars();
        let ids = ids.get_mut(..n)?;
        let rows = rows.get_mut(..n)?;
        if !self.world.standings_slice(ids) {
            return None;
        }
        // Stable insertion sort (small fixed grid): retired last, then the result ordering.
        for i in 1..n {
            let mut j = i;
            while j > 0 && self.rc.is_retired(ids[j - 1].0) && !self.rc.is_retired(ids[j].0) {
                ids.swap(j - 1, j);
                j -= 1;
            }
        }
        if self.results.started {
            for i in 1..n {
                let mut j = i;
                while j > 0 && self.results.compare(ids[j - 1].0, ids[j].0).is_gt() {
                    ids.swap(j - 1, j);
                    j -= 1;
                }
            }
        }
        let book = self.incident_capture.as_ref().and_then(|c| c.book.as_ref());
        for (rank, id) in ids.iter().enumerate() {
            let car = id.0;
            let result = self.results.order[car];
            rows[rank] = OfficialRow {
                car,
                original_position: rank as u32 + 1,
                position: rank as u32 + 1,
                laps: result.map_or(self.world.vehicles()[car].laps_completed, |f| f.laps),
                checker_tick: result.map(|f| f.tick),
                within_tick: result.map(|f| f.within_tick),
                penalty_seconds: book.map_or(0, |b| b.seconds(car)),
                remaining_warnings: book.map_or(0, |b| b.warnings(car)),
            };
        }
        let status = self.official_status();
        if status == OfficialStatus::Final {
            stewards::sort_official(rows);
        }
        Some(status)
    }
    /// Whether stewards are enabled for this session.
    pub fn stewards_enabled(&self) -> bool {
        self.incident_capture
            .as_ref()
            .is_some_and(|c| c.book.is_some())
    }
    /// Number of entered investigations not yet completed.
    pub fn pending_investigation_count(&self) -> usize {
        self.incident_capture
            .as_ref()
            .and_then(|c| c.book.as_ref())
            .map_or(0, |b| b.pending_investigations())
    }
    /// Stable ruling CSV for offline comparison.
    pub fn write_rulings(&self, out: impl std::io::Write) -> std::io::Result<()> {
        stewards::write_rulings(out, self.rulings())
    }
    /// Stable sanction CSV for offline comparison.
    pub fn write_penalties(&self, out: impl std::io::Write) -> std::io::Result<()> {
        stewards::write_penalties(out, self.penalties())
    }

    fn step_one(&mut self) {
        let tick = self.world.sim_tick();
        if let Some(c) = self.incident_capture.as_mut() {
            if c.failure.is_some() {
                return;
            }
            let n = self.world.vehicles().len();
            let capacity = n
                .checked_mul(n.saturating_sub(1))
                .and_then(|v| v.checked_div(2))
                .and_then(|v| v.checked_mul(4));
            let ok = capacity.is_some_and(|max| {
                c.log.prepare_vehicle_tick(tick).is_ok()
                    && self.world.prepare_contact_capture().is_ok()
                    && c.contacts
                        .try_reserve(max.saturating_sub(c.contacts.len()))
                        .is_ok()
                    && c.vehicles
                        .try_reserve(n.saturating_sub(c.vehicles.len()))
                        .is_ok()
                    && c.ranks.try_reserve(n.saturating_sub(c.ranks.len())).is_ok()
                    && c.book
                        .as_mut()
                        .is_none_or(|b| b.reserve(c.log.pending_contact_count()).is_ok())
            });
            if !ok {
                c.failure = Some(IncidentCaptureError::Capacity);
                return;
            }
        }
        // Race control, authority, delivery (production orchestration).
        let snapshots: Vec<CarSnapshot> = self
            .world
            .vehicles()
            .iter()
            .map(|e| CarSnapshot {
                laps: e.laps_completed,
                s: e.coord.s,
            })
            .collect();
        {
            let w = &self.world;
            let pit = &self.pit;
            let protected = self.spectator_stall_review;
            self.rc.update_with_queue_wait(tick, &snapshots, |i| {
                protected
                    && !pit.holds_call(i)
                    && waits_for_stopped_body(w, i, |j| pit.holds_call(j))
            });
        }
        if self.spectator_stall_review && self.rc.state() == RaceState::Finished {
            let blockers = self.post_finish_blockers();
            self.rc
                .retire_confirmed_post_finish_stalls(&snapshots, &blockers);
        }
        if self.green_tick.is_none() && self.rc.state() == RaceState::Green {
            self.green_tick = Some(tick);
        }
        // Read-only observation: completed passes, read where the runner's `PB2_ATK_TRACE` reads them.
        if self.rc.state() == RaceState::Green {
            self.observe_passes(tick);
        }
        // A beached or overturned car that cannot recover ends its own race,
        // then the pit calls and releases run as usual. No pose or flag change.
        for i in 0..self.cars() {
            if !self.rc.is_retired(i)
                && self.player.as_ref().is_none_or(|(p, _)| *p != i)
                && self
                    .world
                    .driver(VehicleId(i))
                    .is_some_and(|d| d.beached().is_some() || d.overturned_at_rest())
            {
                self.rc.retire(i);
            }
        }
        for &(i, at) in &self.scheduled_retire {
            if tick >= at && !self.rc.is_retired(i) {
                self.rc.retire(i);
            }
        }
        // The human's car is never progress-stalled by race control, and is invisible to the
        // strategist and the pit wiring (they would call it in and wait for a Driver).
        let player_car = self.player.as_ref().map(|(p, _)| *p);
        if let Some(p) = player_car {
            let s = self.world.vehicles()[p].coord.s;
            self.rc.hold_progress(p, s, tick);
        }
        let retired: Vec<bool> = (0..self.cars())
            .map(|i| self.rc.is_retired(i) || player_car == Some(i))
            .collect();
        if let Some(w) = self.strategy.as_mut() {
            w.update(&mut self.world, &mut self.pit, self.green_tick, &|i| {
                retired[i]
            });
        }
        self.pit.race_running = self.rc.state().race_runs();
        self.pit.update(
            &mut self.world,
            self.green_tick,
            &|i| retired[i],
            &self.cross,
            self.rc.state() == RaceState::Green,
            &self.last_hazards,
        );
        self.pit.race_control(&mut self.world, &mut self.rc, tick);

        let (mut batch, mut between) = self.wiring.signals(&self.world, &self.rc);
        // Phase 6B: no blue flag for or about a car on its pit stop (the wiring's job).
        let cars = self.world.vehicles().len();
        for (k, slot) in batch.iter_mut().chain(&mut between).enumerate() {
            let i = k % cars;
            if self.pit.holds_call(i)
                || slot.is_some_and(|f| self.pit.holds_call(f.passer as usize))
            {
                *slot = None;
            }
        }
        self.sort_class_signals(&mut batch, between);
        // `set_blue_flags` clears every stored signal on an invalid batch, so
        // an error here means "no blue flags this tick", not a fatal state.
        // Mirror that in `last_blue` instead of panicking.
        match self.world.set_blue_flags(&batch) {
            Ok(()) => self.last_blue = batch,
            Err(_) => self.last_blue = vec![None; batch.len()],
        }

        // A car that needs recovery on the racing surface is a
        // track hazard: the others know it (yellow zone, go around). It brakes and pulls to the
        // track edge on its own Driver until it stops, is held from then on and is recovered
        // after RECOVERY_TICKS (docs/stopped-car-on-track.md 4.1, 4.2). Without such a car
        // nothing below changes anything.
        let hazards = self.update_track_hazards(tick);
        self.world.set_track_hazards(&hazards);
        self.last_hazards = hazards;
        if self.incident_flags {
            let incidents = self.track_incidents();
            self.world.set_track_incidents(&incidents);
        }
        // The human's command (race control's hold still wins before green and under flags).
        let player_cmd: Option<(usize, ControlInput)> = match self.player.as_mut() {
            Some((p, assist)) if !self.rc.is_held(*p) => {
                Some((*p, assist.control(&self.world.vehicles()[*p].vehicle)))
            }
            _ => None,
        };
        let overrides: Vec<Option<ControlInput>> = (0..self.cars())
            .map(|i| {
                if let Some((p, cmd)) = player_cmd {
                    if p == i {
                        return Some(cmd);
                    }
                }
                (self.rc.is_held(i) && !(self.hazard_latched[i] && self.hold_start[i].is_none()))
                    .then(|| {
                        let mut hold = STATIONARY_HOLD;
                        // Rev against the open clutch before each individual
                        // reaction expires. No extra torque, no reset at green.
                        if self.road_grid.contains(&i)
                            && self.green_tick.is_none_or(|green| tick - green < 60)
                        {
                            let car = &self.world.vehicles()[i].vehicle;
                            let target = 0.43 * car.params().engine.limiter_rpm;
                            hold.throttle =
                                ((target - car.state().engine_rpm) / 700.0).clamp(0.0, 0.65);
                        }
                        hold
                    })
            })
            .collect();
        if let Some(capture) = self.incident_capture.as_mut() {
            if !self.world.standings_into(&mut capture.ranks) {
                capture.failure = Some(IncidentCaptureError::Capacity);
                return;
            }
            // Stable in-place insertion passes reproduce `classification` without
            // allocating after the tick's preflight.
            for i in 1..capture.ranks.len() {
                let mut j = i;
                while j > 0
                    && self.rc.is_retired(capture.ranks[j - 1].0)
                    && !self.rc.is_retired(capture.ranks[j].0)
                {
                    capture.ranks.swap(j - 1, j);
                    j -= 1;
                }
            }
            if self.results.started {
                for i in 1..capture.ranks.len() {
                    let mut j = i;
                    while j > 0
                        && self
                            .results
                            .compare(capture.ranks[j].0, capture.ranks[j - 1].0)
                            .is_lt()
                    {
                        capture.ranks.swap(j - 1, j);
                        j -= 1;
                    }
                }
            }
            capture.vehicles.clear();
            for (car, entry) in self.world.vehicles().iter().enumerate() {
                let state = entry.vehicle.state();
                let track = self.world.track();
                let (center, center_valid, _) =
                    track.world_to_track_checked(state.position, Some(entry.coord.s));
                let frame = track.frame_at(center.s);
                let heading = (state.yaw() - (-frame.tangent.z).datan2(frame.tangent.x)
                    + std::f64::consts::PI)
                    .rem_euclid(std::f64::consts::TAU)
                    - std::f64::consts::PI;
                let mut wheel_inside = [None; 4];
                for wheel in sim_vehicle::WheelIndex::ALL {
                    if let Some(hit) = entry.vehicle.last_wheel_ground(wheel) {
                        let (coord, valid, _) =
                            track.world_to_track_checked(hit.point, Some(entry.coord.s));
                        if valid {
                            let road = track.frame_at(coord.s);
                            wheel_inside[wheel as usize] =
                                Some(coord.t >= -road.width_right && coord.t <= road.width_left);
                        }
                    }
                }
                let center_on_track = center_valid.then(|| {
                    let road = track.frame_at(center.s);
                    center.t >= -road.width_right && center.t <= road.width_left
                });
                let blue_yield = self.world.driver(VehicleId(car)).map_or(
                    incidents::BlueYieldObservation::Unknown,
                    |driver| {
                        let status = driver.blue_flag_status().yielding;
                        match status.state {
                            sim_core::YieldState::Outward
                            | sim_core::YieldState::Hold
                            | sim_core::YieldState::Return
                            | sim_core::YieldState::Interrupted
                            | sim_core::YieldState::Settling => {
                                match status.passer.map(|id| id as usize) {
                                    Some(id) if id < self.world.vehicles().len() && id != car => {
                                        incidents::BlueYieldObservation::YieldingTo(id)
                                    }
                                    _ => incidents::BlueYieldObservation::Unknown,
                                }
                            }
                            sim_core::YieldState::Idle
                            | sim_core::YieldState::Pending(_)
                            | sim_core::YieldState::Deferred(_) => {
                                incidents::BlueYieldObservation::NotYielding
                            }
                        }
                    },
                );
                capture.vehicles.push(incidents::VehicleObservation {
                    tick,
                    car,
                    s: center_valid.then_some(center.s),
                    t: center_valid.then_some(center.t),
                    lap: entry.laps_completed,
                    speed_mps: Some(state.velocity.length()),
                    forward_speed_mps: Some(state.forward_speed()),
                    heading_error: center_valid.then_some(heading),
                    yaw_rate: Some(state.angular_velocity.y),
                    wheel_inside,
                    center_on_track,
                    rejoin_active: self
                        .world
                        .driver(VehicleId(car))
                        .map(|d| d.rejoin_status().0),
                    blue_yield,
                    rank: capture
                        .ranks
                        .iter()
                        .position(|id| id.0 == car)
                        .map(|rank| rank as u32 + 1),
                    first_corner: capture.first_corner[car].update(
                        center_valid.then_some(center.s),
                        track.length(),
                        track.start_finish_s(),
                        capture.first_corner_exit_s,
                    ),
                    contact_this_tick: None,
                    retired: Some(self.rc.is_retired(car)),
                });
            }
            if let Err(error) = self
                .world
                .try_step_sim_tick_with_contact_capture(&overrides)
            {
                capture.failure = Some(match error {
                    sim_core::PairObservationError::Capacity => IncidentCaptureError::Capacity,
                    sim_core::PairObservationError::WrenchMismatch => {
                        IncidentCaptureError::InvalidEvidence
                    }
                });
                return;
            }
            capture.contacts.clear();
            for item in self.world.last_contact_substeps() {
                let p = item.pair;
                capture.contacts.push(incidents::ContactSample {
                    a: p.a,
                    b: p.b,
                    substep: item.substep,
                    force_n: p.force_n,
                    closing_mps: p.closing_mps,
                    depth_m: p.depth_m,
                    point: [p.point.x, p.point.y, p.point.z],
                    normal: [p.normal.x, p.normal.y, p.normal.z],
                    force_a: [p.wrench_a.force.x, p.wrench_a.force.y, p.wrench_a.force.z],
                    force_b: [p.wrench_b.force.x, p.wrench_b.force.y, p.wrench_b.force.z],
                    local_x_a: p.local_x_a,
                    local_x_b: p.local_x_b,
                    length_a: p.length_a,
                    length_b: p.length_b,
                    signed_delta_s: p.signed_delta_s,
                });
            }
            capture
                .contacts
                .sort_unstable_by_key(|s| (s.a, s.b, s.substep));
            for observation in &mut capture.vehicles {
                observation.contact_this_tick = Some(
                    capture
                        .contacts
                        .iter()
                        .any(|s| s.a == observation.car || s.b == observation.car),
                );
            }
            if capture
                .log
                .observe_with_vehicles(tick, &capture.contacts, &capture.vehicles)
                .is_err()
            {
                capture.failure = Some(IncidentCaptureError::InvalidEvidence);
                return;
            }
            if let Some(book) = capture.book.as_mut() {
                book.observe(capture.log.incident_views());
            }
        } else {
            self.world.step_sim_tick_with_overrides(&overrides);
        }

        if let Some(mode) = self.pit.strategy_v2.as_mut() {
            mode.record_fits(&self.world, &self.pit.ctl);
        }
        // Read-only observation: S/F crossings (for gaps and lap times).
        let now = self.world.sim_tick();
        let mut results = [None; CARS];
        let mut saw_crossing = false;
        for (i, e) in self.world.vehicles().iter().enumerate() {
            if self.green_tick.is_some()
                && self.results.distance != 0
                && (self.cross[i].len() as u32) < e.laps_completed
            {
                let to_line = self.world.track().length() - snapshots[i].s;
                let advance = to_line + e.coord.s;
                let within_tick = if advance > 0.0 {
                    (to_line / advance).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                results[i] = Some(CheckerFinish {
                    laps: e.laps_completed,
                    tick: now,
                    within_tick,
                });
                saw_crossing = true;
            }
            while (self.cross[i].len() as u32) < e.laps_completed {
                self.cross[i].push(now);
            }
        }
        if saw_crossing {
            let pit = &self.pit.ctl;
            let rc = &self.rc;
            let world = &self.world;
            self.results.observe(results, |i, mandatory| {
                !rc.is_retired(i)
                    && !world.is_withdrawn(VehicleId(i))
                    && !pit.wants_retire(i)
                    && mandatory.is_none_or(|(first, last)| {
                        pit.stops(i) >= 1
                            && pit
                                .entry_lap(i)
                                .is_some_and(|lap| (first..=last).contains(&lap))
                    })
            });
            if let Some(mode) = self.pit.strategy_v2.as_mut() {
                for (i, &seen) in self
                    .results
                    .seen
                    .iter()
                    .enumerate()
                    .take(self.world.vehicles().len())
                {
                    if seen {
                        mode.record_checker(&self.world, &self.pit.ctl, i);
                    }
                }
            }
            for (i, done) in self.results.order.iter().enumerate() {
                if done.is_some() {
                    self.world.note_race_over(VehicleId(i));
                }
            }
        }
    }

    /// A stopped, broadside, powered car with no nearby lead may be the source of an
    /// unfinished queue. Straight, brake-held or obstructed followers are not candidates.
    fn post_finish_blockers(&self) -> [bool; CARS] {
        let track = self.world.track();
        let cars = self.world.vehicles();
        let pedals = self.world.last_tick_inputs();
        std::array::from_fn(|i| {
            let (Some(car), Some(input)) = (cars.get(i), pedals.get(i)) else {
                return false;
            };
            if self.rc.is_retired(i)
                || self.pit.holds_call(i)
                || input.brake > 0.05
                || input.throttle < 0.25
            {
                return false;
            }
            let state = car.vehicle.state();
            if state.velocity.xz().length() > 0.6 {
                return false;
            }
            let frame = track.frame_at(car.coord.s);
            if car.coord.t <= -frame.width_right + 1.0 || car.coord.t >= frame.width_left - 1.0 {
                return false;
            }
            let Some(fwd) = (state.orientation * Vec3::X).xz().try_normalize() else {
                return false;
            };
            let Some(tangent) = frame.tangent.xz().try_normalize() else {
                return false;
            };
            // A straight or reversed car may merely be holding its place in traffic.
            if fwd.dot(tangent).abs() > 0.60 {
                return false;
            }
            !cars.iter().enumerate().any(|(j, lead)| {
                if j == i || self.pit.holds_call(j) {
                    return false;
                }
                let ds = track.signed_delta_s(car.coord.s, lead.coord.s);
                ds > 0.25 && ds <= 12.0 && (car.coord.t - lead.coord.t).abs() < 2.6
            })
        })
    }

    /// Records the cars whose engagement decision has just become `pass_completed` (read-only).
    /// With racecraft v2 on the passes are read from the cars' movement ([`pass_watch`]).
    fn observe_passes(&mut self, tick: u64) {
        if let Some(mut watch) = self.pass_watch.take() {
            let track = self.world.track();
            let (sf, length) = (track.start_finish_s(), track.length());
            let cars: Vec<_> = (self.world.vehicles().iter().enumerate())
                .map(|(i, e)| pass_watch::Seen {
                    distance: e.laps_completed as f64 * length
                        + sim_track::distance_from_start_finish(e.coord.s, sf, length),
                    half: e.vehicle.params().collision_box().length * 0.5,
                    speed: e.vehicle.state().forward_speed(),
                    racing: self.pit_phase(i) == PIT_RACING
                        && track.surface_at(e.coord) != SurfaceKind::PitLane
                        && !self.rc.is_retired(i),
                })
                .collect();
            let green = tick - self.green_tick.unwrap_or(tick);
            for (car, opponent) in watch.look(tick, green, TICKS_PER_S, &cars) {
                self.passes.push(PassEvent {
                    tick,
                    car,
                    opponent: Some(opponent),
                });
            }
            self.pass_watch = Some(watch);
            return;
        }
        for i in 0..self.cars() {
            let Some(d) = self.world.driver(VehicleId(i)) else {
                continue;
            };
            let st = d.engagement_status();
            if st.decision != self.decision_prev[i] && st.decision == "pass_completed" {
                self.passes.push(PassEvent {
                    tick,
                    car: i,
                    opponent: st.decision_opponent.map(|j| j as usize),
                });
            }
            self.decision_prev[i] = st.decision;
        }
    }

    /// The completed passes so far, in tick order (read-only, [`PassEvent`]).
    pub fn passes(&self) -> &[PassEvent] {
        &self.passes
    }

    /// Classifies new retirements, starts the hold of a stopped hazard car, recovers it after
    /// [`RECOVERY_TICKS`] and returns the hazard flags of this tick.
    fn update_track_hazards(&mut self, tick: u64) -> [bool; CARS] {
        let mut hazards = [false; CARS];
        for (i, flag) in hazards.iter_mut().enumerate().take(self.cars()) {
            let id = VehicleId(i);
            if !self.rc.is_retired(i) {
                continue;
            }
            if !self.hazard_decided[i] {
                self.hazard_decided[i] = true;
                self.retire_tick[i] = Some(tick);
                self.hazard_latched[i] = self.needs_track_recovery(
                    self.physical_dnf_reason(i),
                    self.world.vehicles()[i].coord,
                );
            }
            if !self.hazard_latched[i] || self.world.is_withdrawn(id) {
                continue;
            }
            if self.hold_start[i].is_none() {
                let speed = self.world.vehicles()[i]
                    .vehicle
                    .state()
                    .forward_speed()
                    .abs();
                if speed < STOPPED_MPS {
                    self.hold_start[i] = Some(tick);
                }
            }
            if recovery_due(self.retire_tick[i], self.hold_start[i], tick) {
                self.world.withdraw(id);
                continue;
            }
            *flag = true;
        }
        hazards
    }

    /// APP1 fix I: per car, running (not retired, not withdrawn), its REJOIN active and its
    /// centre inside the track limits. Read-only.
    pub fn track_incidents(&self) -> [bool; CARS] {
        let mut out = [false; CARS];
        for (i, flag) in out.iter_mut().enumerate().take(self.cars()) {
            let id = VehicleId(i);
            if self.rc.is_retired(i) || self.world.is_withdrawn(id) {
                continue;
            }
            let rejoin = self.world.driver(id).is_some_and(|d| d.rejoin_status().0);
            *flag = rejoin && self.on_track(self.world.vehicles()[i].coord);
        }
        out
    }

    /// The reason decides the result, the location decides who clears the car.
    /// Pit control only recovers cars on the pit surface. A failed stop detected
    /// after rejoining must not turn into an unflagged permanent obstacle.
    fn needs_track_recovery(&self, reason: u32, c: TrackCoord) -> bool {
        self.on_track(c)
            && (reason == DNF_OTHER
                || (reason == DNF_PIT && self.world.track().surface_at(c) != SurfaceKind::PitLane))
    }

    /// Whether the car's centre is inside the limits of its racing line's corridor.
    fn on_track(&self, c: TrackCoord) -> bool {
        let Some(line) = self.world.racing_line() else {
            return false;
        };
        let (right, left) = line.corridor().limit_bounds(self.world.track().wrap_s(c.s));
        right <= c.t && c.t <= left
    }

    /// Install an optional static venue before simulation advances.
    pub fn configure_venue_walls(&mut self, json: &str) -> Result<(), String> {
        if self.world.sim_tick() != 0 {
            return Err("venue walls must be configured before the first step".into());
        }
        self.world.configure_venue_walls(Some(json))?;
        #[cfg(feature = "snapshot-tools")]
        if let Some(inputs) = &mut self.snapshot_inputs {
            inputs.set_venue(json);
        }
        Ok(())
    }

    /// Take the warmed simulator out of the race session for a closed-loop
    /// experiment. Race control no longer ticks after this consuming call.
    #[doc(hidden)]
    pub fn into_diagnostic_world(self) -> World {
        self.world
    }

    /// Experimental severe-contact consequence selection before the first tick.
    pub fn configure_contact_consequence(&mut self, enabled: bool) -> bool {
        if self.world.sim_tick() != 0 {
            return false;
        }
        self.world.set_contact_consequence(enabled);
        #[cfg(feature = "snapshot-tools")]
        if let Some(inputs) = &mut self.snapshot_inputs {
            inputs.set_contact_consequence(enabled);
        }
        true
    }

    /// Cars in this race.
    pub fn cars(&self) -> usize {
        self.world.vehicles().len()
    }

    /// The World (read-only).
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Real-race tactical counterfactual, available only in the diagnostic build.
    #[cfg(feature = "persona-battle-diagnostics")]
    #[doc(hidden)]
    pub fn replace_battle_traits_for_tests(&mut self, id: usize, traits: [f64; 5]) {
        self.world
            .driver_mut_for_tests(VehicleId(id))
            .expect("driver")
            .replace_battle_traits_for_tests(traits);
    }

    #[cfg(feature = "persona-battle-diagnostics")]
    #[doc(hidden)]
    pub fn set_battle_policy_for_tests(&mut self, id: usize, on: bool) {
        self.world
            .driver_mut_for_tests(VehicleId(id))
            .expect("driver")
            .set_persona_battle(on);
    }

    #[cfg(feature = "persona-battle-diagnostics")]
    #[doc(hidden)]
    pub fn capture_battle_contacts_for_tests(&mut self) {
        self.world.capture_battle_contacts_for_tests();
    }

    /// Test hook: only some parts of racecraft v2 (`World::set_racecraft_parts`).
    #[doc(hidden)]
    pub fn set_racecraft_parts(&mut self, parts: u32) {
        self.world.set_racecraft_parts(parts);
        #[cfg(feature = "snapshot-tools")]
        if self.sim_tick() == 0 {
            if let Some(inputs) = &mut self.snapshot_inputs {
                inputs.set_racecraft_parts(parts);
            }
        }
    }

    /// The track hazard flags delivered on the last tick (one per car): a car retired on the
    /// track (including a failed stop adjudicated after rejoining) until recovery.
    pub fn track_hazards(&self) -> &[bool] {
        &self.last_hazards
    }

    /// The blue-flag batch delivered on the last tick (one entry per car).
    pub fn last_blue_flags(&self) -> &[Option<BlueFlagSignal>] {
        &self.last_blue
    }

    /// Sim ticks run.
    pub fn sim_tick(&self) -> u64 {
        self.world.sim_tick()
    }

    /// The sim tick of the green flag, if shown.
    pub fn green_tick(&self) -> Option<u64> {
        self.green_tick
    }

    /// The pit window `(open, close)` in seconds after the green flag.
    pub fn pit_window_s(&self) -> (f64, f64) {
        (self.rules.window_open_s, self.rules.window_close_s)
    }

    /// The strategy arm.
    pub fn arm(&self) -> StrategyArm {
        self.arm
    }

    fn run_state(&self, i: usize) -> u32 {
        if self.world.is_withdrawn(VehicleId(i)) {
            RUN_WITHDRAWN
        } else if self.rc.is_retired(i) {
            RUN_RETIRED
        } else {
            RUN_RUNNING
        }
    }

    /// The accepted crossing for a car as (laps including grid crossing, tick).
    /// Neither a post-checker lap nor a later retirement changes this result.
    pub fn checker_crossing(&self, car: usize) -> Option<(u32, u64)> {
        self.results.order.get(car)?.map(|f| (f.laps, f.tick))
    }

    /// Display order: checker results by completed laps and crossing time, then unfinished
    /// live and retired cars in existing track order. Cooldown never changes a checker result.
    pub fn classification(&self) -> Vec<usize> {
        let (live, out): (Vec<VehicleId>, Vec<VehicleId>) = self
            .world
            .standings()
            .into_iter()
            .partition(|id| !self.rc.is_retired(id.0));
        let mut order: Vec<_> = live.into_iter().chain(out).map(|id| id.0).collect();
        if self.results.started {
            order.sort_by(|&a, &b| self.results.compare(a, b));
        }
        order
    }

    fn pit_phase(&self, i: usize) -> u32 {
        let e = &self.world.vehicles()[i];
        let on_pit = self.world.track().surface_at(e.coord) == SurfaceKind::PitLane;
        match self.pit.ctl.state(i) {
            PitState::Released => PIT_RELEASED,
            PitState::Called => {
                if self.pit.ctl.is_released(i) {
                    PIT_RELEASED
                } else if on_pit && e.vehicle.state().forward_speed().abs() < 0.5 {
                    PIT_STATIONARY
                } else if on_pit {
                    PIT_IN_LANE
                } else {
                    PIT_BOXING
                }
            }
            PitState::Out | PitState::Done | PitState::Dnf => PIT_RACING,
        }
    }

    fn dnf_reason(&self, i: usize) -> u32 {
        if self.results.order[i].is_some() {
            DNF_NONE
        } else {
            self.physical_dnf_reason(i)
        }
    }

    fn physical_dnf_reason(&self, i: usize) -> u32 {
        if !self.rc.is_retired(i) {
            DNF_NONE
        } else if self
            .world
            .driver(VehicleId(i))
            .is_some_and(|d| d.beached().is_some())
        {
            DNF_BEACHED
        } else if self.pit.ctl.wants_retire(i) {
            DNF_PIT
        } else {
            DNF_OTHER
        }
    }

    /// Gap in seconds of `car` to `other` at `car`'s last completed lap line: `NaN` when
    /// either crossing is unknown.
    fn gap_s(&self, car: usize, other: usize) -> f64 {
        if let (Some(a), Some(b)) = (self.results.order[car], self.results.order[other]) {
            return ((a.tick as f64 + a.within_tick) - (b.tick as f64 + b.within_tick))
                / TICKS_PER_S;
        }
        let laps = self.world.vehicles()[car].laps_completed as usize;
        if laps == 0 || self.cross[car].len() < laps || self.cross[other].len() < laps {
            return f64::NAN;
        }
        (self.cross[car][laps - 1] as f64 - self.cross[other][laps - 1] as f64) / TICKS_PER_S
    }

    /// Entry lap into the pit lane (1-based active racing lap; zero means none).
    pub fn pit_entry_laps(&self) -> Vec<u32> {
        (0..self.world.vehicles().len())
            .map(|i| self.pit.ctl.entry_lap(i).unwrap_or(0))
            .collect()
    }

    /// Diagnostics: per car, the lap and the reason of its team's last decision about a stop.
    #[doc(hidden)]
    pub fn team_pit_decisions(&self) -> Vec<Option<(u32, String)>> {
        if let Some(mode) = &self.pit.strategy_v2 {
            return mode.decisions();
        }
        (0..self.cars())
            .map(|i| {
                let own = |t: &team_pit::TeamPit| t.decisions[i];
                let d = (self.pit.team_strategy.as_ref().and_then(own))
                    .or_else(|| self.pit.other_classes.iter().find_map(own))?;
                Some((d.lap, format!("{:?}", d.reason)))
            })
            .collect()
    }

    /// Strategy-only scores with exact decision reason.
    pub fn strategy_scores(&self) -> Option<Vec<Option<(u32, String, f64, f64)>>> {
        self.pit.strategy_v2.as_ref().map(|m| m.scores())
    }
    /// Additive strategy state; None is the existing OFF product.
    pub fn strategy_status(&self) -> Option<Vec<StrategyCarStatus>> {
        self.pit
            .strategy_v2
            .as_ref()
            .map(|m| m.status(&self.world, &self.pit.ctl))
    }
    /// Recorded strategy facts in chronological order.
    pub fn strategy_events(&self) -> Option<&[StrategyEvent]> {
        self.pit.strategy_v2.as_ref().map(|m| m.events())
    }

    /// Read-only existing pit-rule events for verification.
    pub fn pit_violations(&self) -> &[(u64, usize, sim_race::PitViolation)] {
        self.pit.ctl.violations()
    }
    /// Diagnostics: seconds the car has stood in its box.
    #[doc(hidden)]
    pub fn pit_stationary_s(&self, car: usize) -> f64 {
        self.pit.ctl.stationary_s(car)
    }

    /// Status of every car, indexed by `VehicleId`.
    pub fn car_status(&self) -> Vec<CarStatus> {
        let strategy_status = self.strategy_status();
        let order = self.classification();
        let mut position = [0u32; CARS];
        for (rank, &i) in order.iter().enumerate() {
            position[i] = rank as u32 + 1;
        }
        let out = |i: usize| self.results.order[i].is_none() && self.rc.is_retired(i);
        let leader = order.iter().copied().find(|&i| !out(i));
        (0..self.cars())
            .map(|i| {
                let e = &self.world.vehicles()[i];
                let dash = self.world.dash(VehicleId(i));
                let retired = out(i);
                let ahead = (!retired && position[i] > 1)
                    .then(|| order[position[i] as usize - 2])
                    .filter(|&a| !out(a));
                let gap_to_leader_s = match leader {
                    Some(l) if !retired && l == i => 0.0,
                    Some(l) if !retired => self.gap_s(i, l),
                    _ => f64::NAN,
                };
                let interval_s = match ahead {
                    Some(a) => self.gap_s(i, a),
                    None if !retired && leader == Some(i) => 0.0,
                    None => f64::NAN,
                };
                let laps = self.results.order[i].map_or(e.laps_completed, |f| f.laps) as usize;
                let last_lap_s = if laps >= 2 && self.cross[i].len() >= laps {
                    (self.cross[i][laps - 1] as f64 - self.cross[i][laps - 2] as f64) / TICKS_PER_S
                } else {
                    f64::NAN
                };
                let pace_mode = if let Some(status) = &strategy_status {
                    status[i].pace_mode
                } else {
                    match self.strategy.as_ref() {
                        Some(w) if self.arm.has(i) => match w.mode[i] {
                            PaceMode::Normal => PACE_NORMAL,
                            PaceMode::Push => PACE_PUSH,
                            PaceMode::Save => PACE_SAVE,
                        },
                        _ => PACE_NONE,
                    }
                };
                CarStatus {
                    car: i as u32,
                    position: position[i],
                    laps: e.laps_completed,
                    s: e.coord.s,
                    t: e.coord.t,
                    speed_mps: e.vehicle.state().forward_speed(),
                    pit_phase: self.pit_phase(i),
                    stops: self.pit.ctl.stops(i),
                    compound_id: if self.strategy_v2 {
                        self.world.car_compound_id(VehicleId(i)).unwrap_or(0)
                    } else {
                        dash.map_or(self.compound_id, |d| d.compound_id)
                    },
                    stint_laps: dash.map_or(0, |d| d.stint_laps),
                    fuel_kg: dash.map_or(f64::NAN, |d| d.fuel_kg),
                    tyre_temp_front_c: dash.map_or(f64::NAN, |d| d.tyre_temp_c[0]),
                    tyre_temp_rear_c: dash.map_or(f64::NAN, |d| d.tyre_temp_c[1]),
                    pace_mode,
                    run_state: self.run_state(i),
                    dnf_reason: self.dnf_reason(i),
                    gap_to_leader_s,
                    interval_s,
                    last_lap_s,
                }
            })
            .collect()
    }

    /// World-space pit road strip for drawing: flat `[x, y, z]` of `(inner edge, outer edge)`
    /// pairs (inner = lower `t`, outer = higher `t`; `+t` is left) along the road from
    /// `entry_start_s` to `exit_end_s` (wrapping across `s = 0`), at about `step_m` spacing
    /// (the last station is exactly `exit_end_s`). Empty for a non-finite or non-positive
    /// `step_m`. Geometry is `PitLaneDef::road_center_t` and `lane_half_width` through
    /// `Track::track_to_world`.
    pub fn pit_lane_strip(&self, step_m: f64) -> Vec<f64> {
        if !step_m.is_finite() || step_m <= 0.0 {
            return Vec::new();
        }
        let track = self.world.track();
        let length = track.length();
        let def = &self.pit_def;
        let road = def.road_length(length);
        let n = (road / step_m).ceil().max(1.0);
        if n >= 200_000.0 {
            return Vec::new();
        }
        let n = n as usize;
        let mut out = Vec::with_capacity((n + 1) * 6);
        for k in 0..=n {
            let s = (def.entry_start_s + road * (k as f64) / (n as f64)).rem_euclid(length);
            // `None` only by rounding at the very ends of the road: use that end's join.
            let end_join = if k == 0 {
                def.entry_join_t
            } else {
                def.exit_join_t
            };
            let c = def.road_center_t(s, length).unwrap_or(end_join);
            for t in [c - def.lane_half_width, c + def.lane_half_width] {
                let p = track.track_to_world(TrackCoord { s, t });
                out.extend_from_slice(&[p.x, p.y, p.z]);
            }
        }
        out
    }

    /// World-space pit boxes: flat `[x, y, z, heading_rad]` per box (`box_count` entries) at
    /// `(box_s(k), box_t)`. `heading_rad` is the yaw of the track direction `+s` about `+Y`
    /// such that the forward vector is `(cos h, 0, -sin h)` (the three.js `rotation.y`
    /// convention): `h = atan2(-tangent.z, tangent.x)`.
    pub fn pit_boxes(&self) -> Vec<f64> {
        let track = self.world.track();
        let length = track.length();
        let def = &self.pit_def;
        let mut out = Vec::with_capacity(def.box_count as usize * 4);
        for k in 0..def.box_count {
            let s = def.box_s(k, length);
            let p = track.track_to_world(TrackCoord { s, t: def.box_t });
            let tan = track.frame_at(s).tangent;
            out.extend_from_slice(&[p.x, p.y, p.z, (-tan.z).datan2(tan.x)]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AOYAMA: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
    const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
    const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

    fn session(arm: StrategyArm) -> RaceSession {
        RaceSession::new(AOYAMA, SPEC, PIT, 0x6C0A_0051, arm).expect("session builds")
    }

    fn drive_session(solo: bool) -> RaceSession {
        let cfg = Pb2Config::app(true, UNLIMITED_LAPS);
        let mut s = RaceSession::new_with_config(AOYAMA, SPEC, PIT, 77, StrategyArm::All, &cfg)
            .expect("session builds");
        assert!(s.set_player(5, solo));
        s
    }

    fn to_green(s: &mut RaceSession) {
        let mut ticks = 0;
        while s.green_tick.is_none() {
            s.step(1);
            ticks += 1;
            assert!(ticks < 60 * 180, "the start sequence reaches green");
        }
    }

    fn player_bits(s: &RaceSession) -> [u64; 4] {
        let st = s.world().vehicles()[5].vehicle.state();
        [
            st.position.x.to_bits(),
            st.position.y.to_bits(),
            st.position.z.to_bits(),
            st.velocity.x.to_bits(),
        ]
    }

    #[test]
    fn selected_aoyama_matches_legacy_setup() {
        let catalog = sim_track::catalog::TrackCatalog::bundled().unwrap();
        let entry = catalog.select(DEFAULT_TRACK_ID).unwrap();
        let setup = race_setup::RaceSetup {
            field_size: 3,
            ..race_setup::RaceSetup::default()
        };
        let seed = 42;
        let old_setup = race_setup::resolve(&setup, seed).unwrap();
        let mut old = RaceSession::new_from_resolved(AOYAMA, SPEC, PIT, seed, &old_setup).unwrap();
        let mut selected = RaceSession::new_on_course(
            CourseAssets {
                entry,
                geometry_json: AOYAMA,
                rules_json: None,
                pit_json: PIT,
            },
            SPEC,
            seed,
            &setup,
            None,
        )
        .unwrap();
        for _ in 0..12 {
            assert_eq!(old.classification(), selected.classification());
            for (a, b) in old.car_status().iter().zip(selected.car_status()) {
                assert_eq!(a.s.to_bits(), b.s.to_bits());
                assert_eq!(a.t.to_bits(), b.t.to_bits());
                assert_eq!(a.speed_mps.to_bits(), b.speed_mps.to_bits());
            }
            old.step(1);
            selected.step(1);
        }
    }

    fn rules_build_a_race_of_each_class(
        assets: fn(&sim_track::catalog::TrackCatalog) -> CourseAssets<'_>,
        lengths: std::ops::Range<f64>,
    ) {
        let catalog = sim_track::catalog::TrackCatalog::from_json(
            r#"{"schema_version":1,"tracks":[
                {"id":"aoyama_ring","name":"Aoyama Ring","kind":"road_course","available":true},
                {"id":"hayakaze_speedway","name":"Hayakaze Speedway","kind":"high_speed","available":true},
                {"id":"tsuzura_park","name":"Tsuzura Park","kind":"technical","available":true},
                {"id":"akarimachi_street","name":"Akarimachi Street Circuit","kind":"street","available":true},
                {"id":"yamabiko_ridge","name":"Yamabiko Ridge","kind":"road_course","available":true}]}"#,
        )
        .unwrap();
        for class in [
            race_setup::RaceClass::Gt3,
            race_setup::RaceClass::Formula,
            race_setup::RaceClass::Road,
        ] {
            let setup = race_setup::RaceSetup {
                class,
                ..race_setup::RaceSetup::default()
            };
            let spec = if class == race_setup::RaceClass::Formula {
                include_str!("../../../assets/vehicles/formula_x.spec.json")
            } else {
                SPEC
            };
            let mut race =
                RaceSession::new_on_course(assets(&catalog), spec, 42, &setup, None).unwrap();
            let length = race.world().track().length();
            assert!(lengths.contains(&length), "{length}");
            race.step(60);
        }
    }

    #[test]
    fn hayakaze_rules_build_a_race_of_each_class() {
        rules_build_a_race_of_each_class(
            |catalog| CourseAssets {
                entry: catalog.select("hayakaze_speedway").unwrap(),
                geometry_json: include_str!("../../../assets/tracks/hayakaze_speedway.track.json"),
                rules_json: Some(include_str!(
                    "../../../assets/tracks/hayakaze_speedway.rules.json"
                )),
                pit_json: include_str!("../../../assets/tracks/hayakaze_speedway.pit.json"),
            },
            5150.0..5250.0,
        );
    }

    #[test]
    fn tsuzura_rules_build_a_race_of_each_class() {
        rules_build_a_race_of_each_class(
            |catalog| CourseAssets {
                entry: catalog.select("tsuzura_park").unwrap(),
                geometry_json: include_str!("../../../assets/tracks/tsuzura_park.track.json"),
                rules_json: Some(include_str!(
                    "../../../assets/tracks/tsuzura_park.rules.json"
                )),
                pit_json: include_str!("../../../assets/tracks/tsuzura_park.pit.json"),
            },
            3550.0..3650.0,
        );
    }

    #[test]
    fn akarimachi_rules_build_a_race_of_each_class() {
        rules_build_a_race_of_each_class(
            |catalog| CourseAssets {
                entry: catalog.select("akarimachi_street").unwrap(),
                geometry_json: include_str!("../../../assets/tracks/akarimachi_street.track.json"),
                rules_json: Some(include_str!(
                    "../../../assets/tracks/akarimachi_street.rules.json"
                )),
                pit_json: include_str!("../../../assets/tracks/akarimachi_street.pit.json"),
            },
            3250.0..3350.0,
        );
    }

    #[test]
    fn yamabiko_rules_build_a_race_of_each_class() {
        rules_build_a_race_of_each_class(
            |catalog| CourseAssets {
                entry: catalog.select("yamabiko_ridge").unwrap(),
                geometry_json: include_str!("../../../assets/tracks/yamabiko_ridge.track.json"),
                rules_json: Some(include_str!(
                    "../../../assets/tracks/yamabiko_ridge.rules.json"
                )),
                pit_json: include_str!("../../../assets/tracks/yamabiko_ridge.pit.json"),
            },
            4350.0..4450.0,
        );
    }

    #[test]
    fn incident_layout_rejects_same_name_different_geometry() {
        let mut def = sim_track::track_from_json_str(AOYAMA).unwrap();
        let original = Track::build(&def).unwrap();
        assert!(IncidentCapture::supported_layout(&original));
        for p in &mut def.centerline {
            p.x += 20.0;
        }
        let different = Track::build(&def).unwrap();
        assert_eq!(different.name(), original.name());
        assert!(!IncidentCapture::supported_layout(&different));
    }

    #[test]
    fn incident_layout_is_retained_for_pre_tick_enable() {
        let mut race = session(StrategyArm::None);
        race.incident_layout = IncidentLayout::Selected(None);
        assert_eq!(
            race.enable_incident_logging(false),
            Err(IncidentCaptureError::UnsupportedTrack)
        );
        race.incident_layout = IncidentLayout::Selected(Some(392.0));
        race.enable_incident_logging(false).unwrap();
        assert_eq!(race.incident_capture.unwrap().first_corner_exit_s, 392.0);
    }

    #[cfg(feature = "snapshot-tools")]
    #[test]
    fn selected_incident_layout_cannot_use_legacy_continuation_codec() {
        let mut race = session(StrategyArm::None);
        let mut bytes = Vec::new();
        race.write_continuation(&mut bytes).unwrap();
        race.write_proof_continuation(&mut bytes).unwrap();

        race.incident_layout = IncidentLayout::Selected(Some(392.0));
        race.enable_incident_logging(false).unwrap();
        assert!(race.write_continuation(&mut bytes).is_err());
        assert!(race.write_proof_continuation(&mut bytes).is_err());
    }

    #[test]
    fn contact_capture_is_opt_in_and_records_each_tick() {
        let mut off = session(StrategyArm::None);
        let mut on = session(StrategyArm::None);
        assert_eq!(
            off.try_step_with_contact_observation(1),
            Err(IncidentCaptureError::Disabled)
        );
        assert_eq!(off.world.sim_tick(), 0);
        assert!(off.write_contact_observations(Vec::new()).is_err());
        assert!(off.write_vehicle_event_candidates(Vec::new()).is_err());
        on.enable_contact_observation().unwrap();
        let initial_order = off.classification();
        off.step(3);
        on.try_step_with_contact_observation(3).unwrap();
        assert_eq!(on.world.sim_tick(), off.world.sim_tick());
        let log = &on.incident_capture.as_ref().unwrap().log;
        assert_eq!(log.vehicle_evidence().len(), on.cars() * 3);
        assert!(log.samples().iter().all(|s| s.sample.substep < 4));
        assert!(log
            .vehicle_evidence()
            .iter()
            .all(|e| e.observation.contact_this_tick.is_some()));
        assert!(log
            .vehicle_evidence()
            .iter()
            .all(|e| e.observation.heading_error.is_some() && e.observation.yaw_rate.is_some()));
        assert!(log.vehicle_evidence()[..on.cars()]
            .iter()
            .all(|e| e.observation.wheel_inside == [None; 4]));
        for (rank, &car) in initial_order.iter().enumerate() {
            assert_eq!(
                log.vehicle_evidence()[car].observation.rank,
                Some(rank as u32 + 1)
            );
        }
        let mut csv = Vec::new();
        on.write_vehicle_observations(&mut csv).unwrap();
        assert_eq!(
            String::from_utf8(csv).unwrap().lines().count(),
            on.cars() * 3 + 1
        );
        for (a, b) in off.world.vehicles().iter().zip(on.world.vehicles()) {
            assert_eq!(
                a.vehicle.state().position.x.to_bits(),
                b.vehicle.state().position.x.to_bits()
            );
            assert_eq!(
                a.vehicle.state().velocity.x.to_bits(),
                b.vehicle.state().velocity.x.to_bits()
            );
        }
        assert_eq!(
            off.enable_contact_observation(),
            Err(IncidentCaptureError::AlreadyStarted)
        );
        on.incident_capture.as_mut().unwrap().failure = Some(IncidentCaptureError::InvalidEvidence);
        assert_eq!(
            on.contact_observation_status(),
            Err(IncidentCaptureError::InvalidEvidence)
        );
        assert!(on.write_contact_observations(Vec::new()).is_ok());
        assert!(on.write_vehicle_event_candidates(Vec::new()).is_ok());
        let mut saved = Vec::new();
        on.write_vehicle_observations(&mut saved).unwrap();
        assert_eq!(
            String::from_utf8(saved).unwrap().lines().count(),
            on.cars() * 3 + 1
        );
        let tick = on.world.sim_tick();
        assert_eq!(
            on.try_step_with_contact_observation(1),
            Err(IncidentCaptureError::InvalidEvidence)
        );
        assert_eq!(on.world.sim_tick(), tick);
    }

    fn full_throttle() -> PlayerRaw {
        PlayerRaw {
            throttle: 1.0,
            flags: PLAYER_AUTO_GEAR | PLAYER_DIGITAL_PEDALS,
            ..PlayerRaw::default()
        }
    }

    /// Test drive: the player's car launches, shifts up by itself and accelerates; the grid
    /// stays put before green (race control holds the human too).
    #[test]
    fn player_is_held_before_green_then_drives_away() {
        let mut s = drive_session(true);
        s.set_player_input(full_throttle());
        let start = s.world().vehicles()[5].vehicle.state().position;
        s.step(30);
        let held = s.world().vehicles()[5].vehicle.state().position;
        assert!(
            (held - start).length() < 0.5,
            "held on the grid before green"
        );
        to_green(&mut s);
        // The grid faces a wall about 300 m on: six seconds is a clean run.
        s.step(60 * 6);
        let v = s.world().vehicles()[5].vehicle.state().velocity.length();
        let gear = s.world().vehicles()[5].vehicle.state().gear;
        assert!(v > 25.0, "full throttle for 6 s reaches speed (got {v})");
        assert!(gear >= 2, "auto gear shifted up (gear {gear})");
        assert!(s.player_car() == Some(5));
    }

    #[test]
    #[ignore = "diagnostic print"]
    fn zz_drive_trace() {
        let mut s = RaceSession::new_with_config(
            include_str!("../../../assets/tracks/aoyama_ring.track.json"),
            "",
            include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
            7,
            StrategyArm::All,
            &Pb2Config::app_road(),
        )
        .unwrap();
        assert!(s.set_player(2, true));
        to_green(&mut s);
        s.set_player_input(PlayerRaw {
            steer: 0.0,
            throttle: 1.0,
            flags: PLAYER_AUTO_GEAR | PLAYER_DIGITAL_STEER | PLAYER_DIGITAL_PEDALS,
            ..PlayerRaw::default()
        });
        for k in 0..30 {
            if k == 9 {
                s.set_player_input(PlayerRaw {
                    steer: -1.0,
                    throttle: 0.6,
                    flags: PLAYER_AUTO_GEAR | PLAYER_DIGITAL_STEER | PLAYER_DIGITAL_PEDALS,
                    ..PlayerRaw::default()
                });
            }
            s.step(30);
            let st = s.world().vehicles()[2].vehicle.state();
            println!(
                "MU {:.2} {:.2} {:.2} {:.2}",
                st.wheels[0].friction_limit / st.wheels[0].load.max(1.0),
                st.wheels[1].friction_limit / st.wheels[1].load.max(1.0),
                st.wheels[2].friction_limit / st.wheels[2].load.max(1.0),
                st.wheels[3].friction_limit / st.wheels[3].load.max(1.0)
            );
            println!("sr={:?} spin={:.1} t={:.1} v={:.1} rpm={:.0} gear={} cl={:.2} thr={:.2} pos=({:.0},{:.0}) yaw={:.2} sa={:.3}", st.wheels.iter().map(|w| (w.slip_ratio*100.0).round()/100.0).collect::<Vec<_>>(), st.wheels[2].spin, (k+1) as f64*0.5, st.velocity.length(), st.engine_rpm, st.gear, st.last_input.clutch, st.last_input.throttle, st.position.x, st.position.y, st.angular_velocity.y, st.wheels[0].steer_angle);
        }
        {
            let st = s.world().vehicles()[2].vehicle.state();
            let w = &st.wheels[0];
            println!(
                "W0 load={:.0} limit={:.0} usage={:.2} slip_angle={:.3} flat={:.0} flong={:.0}",
                w.load, w.friction_limit, w.grip_usage, w.slip_angle, w.force_lat, w.force_long
            );
            println!("{:?}", st.consumables.as_ref().map(|c| c.tyres));
        }
        let p = s.world().vehicles()[2].vehicle.params();
        println!(
            "lim={} ratios={:?} fd={} shift={}",
            p.engine.limiter_rpm,
            p.drivetrain.gear_ratios,
            p.drivetrain.final_drive,
            p.drivetrain.shift_time_s
        );
        {
            let mut a = RaceSession::new_with_config(
                include_str!("../../../assets/tracks/aoyama_ring.track.json"),
                "",
                include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
                7,
                StrategyArm::All,
                &Pb2Config::app_road(),
            )
            .unwrap();
            to_green(&mut a);
            a.step(900);
            for c in [2usize, 3] {
                let st = a.world().vehicles()[c].vehicle.state();
                let w = &st.wheels[0];
                println!(
                    "AI{} v={:.1} load={:.0} limit={:.0} mu={:.2} grip_factor={:?}",
                    c,
                    st.velocity.length(),
                    w.load,
                    w.friction_limit,
                    w.friction_limit / w.load.max(1.0),
                    st.consumables.as_ref().map(|c| c.tyres[0].grip_factor)
                );
            }
        }
    }

    /// Same seed, same raw input stream: bit-identical car state.
    #[test]
    fn player_path_is_deterministic() {
        let run = || {
            let mut s = drive_session(true);
            to_green(&mut s);
            for k in 0..600u32 {
                s.set_player_input(PlayerRaw {
                    steer: ((k / 90) % 2) as f64 * 0.4 - 0.2,
                    throttle: if k % 200 < 150 { 1.0 } else { 0.0 },
                    brake: if k % 200 >= 150 { 0.8 } else { 0.0 },
                    flags: PLAYER_AUTO_GEAR | PLAYER_DIGITAL_STEER | PLAYER_DIGITAL_PEDALS,
                    ..PlayerRaw::default()
                });
                s.step(1);
            }
            player_bits(&s)
        };
        assert_eq!(run(), run());
    }

    /// A non-finite input never reaches the physics as a value; a non-finite brake is the safe side.
    #[test]
    fn player_non_finite_input_is_sanitised() {
        let mut s = drive_session(true);
        to_green(&mut s);
        s.set_player_input(PlayerRaw {
            steer: f64::NAN,
            throttle: f64::INFINITY,
            brake: f64::NAN,
            ..PlayerRaw::default()
        });
        s.step(120);
        let st = s.world().vehicles()[5].vehicle.state();
        assert!(st.position.x.is_finite() && st.velocity.length().is_finite());
        assert!(
            st.velocity.length() < 1.0,
            "NaN brake holds the car (safe side)"
        );
    }

    /// Solo: the other 23 cars are withdrawn and the human is not retired by race control.
    #[test]
    fn player_solo_withdraws_the_field_and_is_not_retired() {
        let mut s = drive_session(true);
        for i in 0..CARS {
            assert_eq!(s.world().is_withdrawn(VehicleId(i)), i != 5);
        }
        to_green(&mut s);
        s.set_player_input(PlayerRaw::default()); // sits still for 40 s under green
        s.step(60 * 40);
        assert!(
            !s.rc.is_retired(5),
            "race control's stall rule must not retire the human"
        );
    }

    /// A session without a player is untouched by the player code.
    #[test]
    fn no_player_means_no_player_effects() {
        let mut s = session(StrategyArm::All);
        assert!(s.player_car().is_none());
        s.set_player_input(full_throttle());
        s.step(5);
        assert!(s.player_car().is_none());
    }

    #[test]
    fn app_gt3_is_app_plus_gt3_preset() {
        let base = Pb2Config::app(true, 5);
        let gt3 = Pb2Config::app_gt3(false, 5);
        assert!(gt3.spectator_gt3 && !gt3.spectator_gt3_expanded);
        assert_eq!(gt3.tow_look, 3);
        assert!(Pb2Config::app_gt3(true, 5).spectator_gt3_expanded);
        // Everything else matches app(true, _): the GT3 preset is app plus the
        // three product-only fields above (see Pb2Config::app_gt3 docs).
        let stripped = Pb2Config {
            spectator_gt3: false,
            spectator_gt3_expanded: false,
            tow_look: 0,
            ..gt3
        };
        assert_eq!(stripped, base);
    }

    /// The launch from a grid behind the line is not a racing lap: a 1-lap race is still running
    /// after every car has crossed the line once and ends when the leader crosses it again.
    #[test]
    fn launch_crossing_is_not_a_racing_lap() {
        let cfg = Pb2Config::app(true, 1);
        let mut s =
            RaceSession::new_with_config(AOYAMA, SPEC, PIT, 1_812_594_824, StrategyArm::All, &cfg)
                .expect("session builds");
        let max_laps = |s: &RaceSession| {
            s.world()
                .vehicles()
                .iter()
                .map(|e| e.laps_completed)
                .max()
                .unwrap()
        };
        let min_laps = |s: &RaceSession| {
            s.world()
                .vehicles()
                .iter()
                .map(|e| e.laps_completed)
                .min()
                .unwrap()
        };
        let mut ticks = 0;
        while min_laps(&s) < GRID_LINE_CROSSINGS {
            s.step(60);
            ticks += 60;
            assert!(
                ticks < 60 * 60,
                "the whole field crosses the line within a minute of the launch"
            );
        }
        s.step(2);
        assert_eq!(
            s.rc.state(),
            RaceState::Green,
            "the launch crossing does not finish a 1-lap race"
        );
        while max_laps(&s) < 1 + GRID_LINE_CROSSINGS {
            s.step(60);
            ticks += 60;
            assert!(ticks < 60 * 400, "the leader completes a racing lap");
        }
        s.step(2);
        assert_eq!(
            s.rc.state(),
            RaceState::Finished,
            "the race ends when the leader completes one racing lap"
        );
    }

    #[test]
    fn checker_uses_first_valid_crossing_and_preserves_lapped_order() {
        let mut r = CheckerResults::new(8, PitCallPolicy::Laps { first: 3, last: 5 });
        let mut crossings = [None; CARS];
        let f = |laps, tick, within_tick| {
            Some(CheckerFinish {
                laps,
                tick,
                within_tick,
            })
        };
        let eligible = |i, policy| policy == Some((3, 5)) && i != 2 && i != 4;
        // Never infer elapsed racing distance from the launch or a lap just short.
        crossings[0] = f(1, 120, 0.0);
        crossings[1] = f(8, 120, 0.1);
        r.observe(crossings, eligible);
        assert!(!r.started);
        // #4 has not satisfied PIT, and does not become winner by taking the line first.
        // The lapped #3 crosses earlier within the winner's sample, so is not yet checked.
        crossings = [None; CARS];
        crossings[4] = f(9, 800, 0.1);
        crossings[3] = f(7, 800, 0.2);
        crossings[1] = f(9, 800, 0.3);
        crossings[0] = f(9, 800, 0.5);
        crossings[2] = f(9, 800, 0.7);
        r.observe(crossings, eligible);
        assert!(r.started);
        assert!(r.order[2..5].iter().all(Option::is_none));
        assert!(r.compare(1, 0).is_lt());
        crossings = [None; CARS];
        crossings[3] = f(8, 900, 0.2);
        crossings[1] = f(10, 900, 0.3);
        r.observe(crossings, eligible);
        assert_eq!(
            r.order[1].unwrap().laps,
            9,
            "cooldown rounds do not modify result laps"
        );
        assert_eq!(
            r.order[3].unwrap().laps,
            8,
            "lapped car has one lap down, not an invented ninth crossing"
        );
        assert!(r.compare(0, 3).is_lt());
        assert!(r.compare(3, 2).is_lt());
    }

    #[test]
    fn checker_result_and_physical_retirement_are_independent() {
        let mut s = session(StrategyArm::All);
        s.results = CheckerResults::new(5, PitCallPolicy::Disabled);
        let mut crossings = [None; CARS];
        crossings[4] = Some(CheckerFinish {
            laps: 6,
            tick: 8700,
            within_tick: 0.2,
        });
        s.results.observe(crossings, |_, _| true);
        s.rc.retire(4);
        s.rc.retire(5);
        assert_eq!(s.classification()[0], 4);
        let st = s.car_status();
        assert_eq!(st[4].position, 1);
        assert_eq!(st[4].run_state, RUN_RETIRED);
        assert_eq!(st[4].dnf_reason, DNF_NONE);
        assert_eq!(s.physical_dnf_reason(4), DNF_OTHER);
        assert_eq!(st[5].dnf_reason, DNF_OTHER);
        assert_eq!(s.physical_dnf_reason(5), DNF_OTHER);
    }

    #[test]
    fn builds_and_steps() {
        let mut s = session(StrategyArm::All);
        assert_eq!(s.world().vehicles().len(), CARS);
        s.step(600);
        assert_eq!(s.sim_tick(), 600);
        assert!(
            s.green_tick().is_some(),
            "green flag shown within 600 ticks"
        );
        let st = s.car_status();
        assert_eq!(st.len(), CARS);
        for c in &st {
            assert!(c.s.is_finite() && c.t.is_finite() && c.speed_mps.is_finite());
            assert!(c.fuel_kg.is_finite() && c.tyre_temp_front_c.is_finite());
            assert_eq!(c.pit_phase, PIT_RACING);
            assert_eq!(c.run_state, RUN_RUNNING);
            assert_eq!(c.dnf_reason, DNF_NONE);
            assert_eq!(c.pace_mode, PACE_NORMAL);
            assert_eq!(c.stops, 0);
        }
        assert!(st.iter().any(|c| c.speed_mps > 5.0), "the field is moving");
    }

    #[test]
    fn scheduled_retire_shows_as_dnf_other_and_moves_to_the_back() {
        let mut s = session(StrategyArm::All);
        s.schedule_retire(5, 1200);
        s.schedule_retire(CARS + 3, 600); // unknown car: ignored
        s.step(1200); // the step that starts at sim tick 1200 retires it
        assert_eq!(s.car_status()[5].run_state, RUN_RUNNING);
        s.step(1);
        let st = s.car_status();
        assert_eq!(st[5].run_state, RUN_RETIRED);
        assert_eq!(st[5].dnf_reason, DNF_OTHER);
        assert_eq!(st.iter().filter(|c| c.run_state != RUN_RUNNING).count(), 1);
        assert_eq!(
            *s.classification().last().unwrap(),
            5,
            "retired car is last"
        );
        // Held where it is: it comes to a stop.
        s.step(1200);
        assert!(s.car_status()[5].speed_mps < 0.5);
    }

    #[test]
    fn pit_penalty_after_rejoin_recovers_the_car_without_reversing_the_ruling() {
        let mut s = session(StrategyArm::All);
        let car = (0..CARS)
            .find(|&i| s.on_track(s.world.vehicles()[i].coord))
            .expect("car on track");
        let here = s.world.vehicles()[car].coord;
        let def = s.world.track().pit_lane().unwrap();
        let bay = TrackCoord {
            s: def.box_first_s,
            t: def.box_t,
        };
        assert_eq!(s.world.track().surface_at(bay), SurfaceKind::PitLane);
        assert!(!s.needs_track_recovery(DNF_PIT, bay));
        assert!(!s.needs_track_recovery(DNF_BEACHED, here));
        assert!(!s.needs_track_recovery(DNF_NONE, here));

        // Let race control adjudicate a real missed deadline with the car on
        // the racing surface. No scheduled retirement or direct hazard override.
        let snapshots: Vec<_> = s
            .world
            .vehicles()
            .iter()
            .enumerate()
            .map(|(i, e)| PitCarInput {
                laps: if i == car { 6 } else { 1 },
                s: e.coord.s,
                t: e.coord.t,
                speed: 0.0,
                services_done: 0,
                retired: false,
            })
            .collect();
        let tick = 1200;
        s.pit
            .ctl
            .set_call_policy(PitCallPolicy::Laps { first: 3, last: 5 });
        s.pit.ctl.update_running(tick, Some(0), true, &snapshots);
        assert!(s.pit.ctl.wants_retire(car));
        s.pit.race_control(&mut s.world, &mut s.rc, tick);
        assert_eq!(s.car_status()[car].dnf_reason, DNF_PIT);
        let hazards = s.update_track_hazards(tick);
        assert!(hazards[car]);
        assert_eq!(hazards.iter().filter(|&&h| h).count(), 1);
        assert!(s.update_track_hazards(tick + RECOVERY_TICKS - 1)[car]);
        assert!(!s.world.is_withdrawn(VehicleId(car)));
        assert!(!s.update_track_hazards(tick + RECOVERY_TICKS)[car]);
        assert!(s.world.is_withdrawn(VehicleId(car)));
        assert_eq!(s.car_status()[car].dnf_reason, DNF_PIT);
    }

    #[test]
    fn a_hazard_car_that_never_stops_is_recovered_after_the_stop_timeout() {
        // A4.1: still rolling (no hold) -> withdrawn STOP_TIMEOUT_TICKS after the retirement.
        assert!(!recovery_due(Some(100), None, 100 + STOP_TIMEOUT_TICKS - 1));
        assert!(recovery_due(Some(100), None, 100 + STOP_TIMEOUT_TICKS));
        // Stopped in time: the hold path, 120 s after the stop, not the timeout.
        let stop = 100 + 600;
        assert!(!recovery_due(
            Some(100),
            Some(stop),
            100 + STOP_TIMEOUT_TICKS
        ));
        assert!(!recovery_due(
            Some(100),
            Some(stop),
            stop + RECOVERY_TICKS - 1
        ));
        assert!(recovery_due(Some(100), Some(stop), stop + RECOVERY_TICKS));
        // Not classified: never.
        assert!(!recovery_due(None, None, u64::MAX / 2));
    }

    #[test]
    fn no_schedule_is_bit_identical() {
        let digest = |sched: bool| {
            let mut s = session(StrategyArm::All);
            if sched {
                s.schedule_retire(5, u64::MAX);
            }
            s.step(900);
            s.world()
                .vehicles()
                .iter()
                .map(|e| e.vehicle.state().position)
                .collect::<Vec<_>>()
        };
        assert_eq!(digest(false), digest(true));
    }

    #[test]
    fn classification_is_a_permutation() {
        let mut s = session(StrategyArm::None);
        s.step(600);
        let mut order = s.classification();
        assert_eq!(order.len(), CARS);
        let status = s.car_status();
        for (rank, &i) in order.iter().enumerate() {
            assert_eq!(status[i].position, rank as u32 + 1);
            assert_eq!(status[i].pace_mode, PACE_NONE);
        }
        order.sort_unstable();
        assert_eq!(order, (0..CARS).collect::<Vec<_>>());
    }

    #[test]
    fn deterministic() {
        let run = || {
            let mut s = session(StrategyArm::Odd);
            s.step(600);
            (
                s.car_status()
                    .iter()
                    .map(|c| format!("{c:?}"))
                    .collect::<Vec<_>>(),
                s.world()
                    .vehicles()
                    .iter()
                    .map(|e| e.vehicle.state().position)
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn pit_geometry_is_finite() {
        let s = session(StrategyArm::All);
        let strip = s.pit_lane_strip(5.0);
        assert!(strip.len() >= 6 * 100 && strip.len() % 6 == 0);
        assert!(strip.iter().all(|x| x.is_finite()));
        let boxes = s.pit_boxes();
        assert_eq!(boxes.len(), 24 * 4);
        assert!(boxes.iter().all(|x| x.is_finite()));
        assert!(s.pit_lane_strip(0.0).is_empty());
        let (open, close) = s.pit_window_s();
        assert!(open < close);
    }
}

#[cfg(test)]
mod persona_tests;
/// Test-only: the ignored desktop pit-timing fixtures (`docs/gt3-pit-timing.md`).
#[cfg(test)]
mod pit_timing_tests;

/// Personas off must stay what it was: these values were recorded before `Pb2Config::personas`
/// existed (ADR-0019).
#[cfg(test)]
mod abilities_pin_tests {
    use super::*;

    fn fnv(models: &[DriverModel]) -> u64 {
        let bits = models.iter().flat_map(|m| {
            [
                m.pace,
                m.braking_skill,
                m.cornering_skill,
                m.racecraft,
                m.aggression,
                m.consistency,
                m.overtaking_skill,
                m.defending_skill,
                m.wet_skill,
                m.tyre_management,
                m.risk_tolerance,
                m.reaction_time,
                m.spatial_awareness,
                m.error_rate,
            ]
        });
        bits.flat_map(|v| v.to_bits().to_le_bytes())
            .fold(0xcbf2_9ce4_8422_2325, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            })
    }

    #[test]
    fn the_fixed_abilities_and_their_seeded_order_are_unchanged() {
        let got = [
            fnv(&abilities()),
            fnv(&seeded_field(&Rng::from_seed(7), abilities())),
            fnv(&seeded_field(&Rng::from_seed(1_812_594_824), abilities())),
        ];
        assert_eq!(
            got,
            [
                0xd9ab_ffe8_4fff_b403,
                0xf963_3457_8166_376a,
                0xa524_0214_95ef_feae
            ],
            "{got:#x?}"
        );
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
