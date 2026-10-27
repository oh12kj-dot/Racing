//! Preregistered scenario fixtures v5 for the TASK-4-8 B2 hybrid yielding contract
//! (`docs/phase-4-blue-flag-b2-hybrid.md`, "Amendment 5", item 3).
//!
//! COMMITTED BEFORE ANY CLOSED-LOOP RUN WITH THE AMENDMENT 5 RULES. After the first run
//! of the Amendment 5 state machine on these fixtures, no seed, position, ability value,
//! warm-up, delivery rule, trigger, hazard geometry, release rule, duration, window
//! definition or expected outcome in this file may change. A fixture that fails keeps its
//! evidence (`target/blue-flag-b2-fixtures-v5/`) and is reported as failed; v5 results are
//! not merged with v1 (`spec.rs`), v2 (`spec_v2.rs`), v3 (`spec_v3.rs`) or v4
//! (`spec_v4.rs`); all stay as they are.
//!
//! # Why v5
//!
//! v3 and v4 placed hazards from the timing observed in an earlier run, which went stale
//! whenever the behaviour changed (Amendment 5, item 3). In v5 the fixture's own events
//! are triggered by the **machine state** of the yielder, deterministically, inside the
//! 120 s limit. Everything not listed below (seeds, cars, start stations, abilities,
//! warm-up, delivery rule, durations, fault windows, expected outcomes, the flag-free
//! digest, the stop window definition) is a verbatim copy of v4 (`spec_v4.rs`):
//! fixtures 1, 2, 7, 8, 9, 10 and 11 are v4 as they are.
//!
//! # The event-relative triggers
//!
//! The runner reads the yielder's `YieldStatus` after every decision tick (test
//! orchestration only: nothing is written into the Driver). `T_outward` is the decision
//! tick on which the yielder is first observed in `YieldState::Outward`, `T_hold` the one
//! on which it is first observed in `YieldState::Hold` after that. A trigger fires at the
//! **start of the decision tick** `T_outward + 30` (`T_hold + 60`), before the authority
//! is evaluated for that tick, so the World already contains the car on that tick.
//!
//! - **Fixture 3, speed-only hazard.** 30 ticks after `T_outward` a stopped car appears
//!   [`HAZARD_AHEAD_M`] ahead of the yielder, on the reference line (`dt_from_line_m = 0`),
//!   i.e. the situation of v4's `hazard_on_line` but placed relative to the yielder's
//!   state. It is placed at the yielder's station plus 250 m (wrapped), at the
//!   trajectory `t` of that station.
//! - **Fixture 4, lateral hazard.** 60 ticks after `T_hold` a stopped car appears
//!   [`HAZARD_AHEAD_M`] ahead of the yielder **in the lane the yielder holds**: its lateral
//!   offset from the reference trajectory is the yielder's own offset from the trajectory
//!   at the trigger tick (`coord.t - trajectory.t_at(coord.s)`), that is the chosen
//!   side's lane whatever side the deterministic side rule picked.
//! - **Fixture 5, late release.** The authority's release is withheld until the passer has
//!   been ahead of the yielder by the release clearance for [`RELEASE_WITHHELD_TICKS`]
//!   (480) ticks: the runner keeps refreshing the last signal from the first tick on
//!   which the authority has dropped the flag **while the passer is ahead of the yielder**
//!   (the authority drops it when the passer is 20 m ahead) for 480 ticks. An authority
//!   drop with the passer not ahead (retention) is not withheld.
//! - **Fixture 6, unsuitable geometry.** The flag is delivered only on the first decision
//!   tick on which all of the following hold: the authority has a flag for the yielder;
//!   the yielder's station is within [`HAIRPIN_WINDOW_M`] (150 m) before the hairpin
//!   entry [`HAIRPIN_ENTRY_S_M`]; the passer is in range, meaning the delivery
//!   precondition of every fixture (passer 40 m to 80 m behind, both speeds at least
//!   15 m/s). The expected named outcome is `Deferral("Geometry")` counted.
//!
//! The hazard cars are not race participants. They are spawned with the same driver model
//! as every obstacle (ability 0.5, `error_rate = 0`) and the next free `VehicleId`
//! (the seed derivation is `driver_rng(race, VehicleId(n))` with `n` the number of cars
//! the fixture lists), held stationary for the rest of the run, and reported to the
//! authority as an ineligible car, so they never become a passer or a yielder. A hazard
//! car is monitored like every obstacle: any contact between it and the yielder or the
//! passer is a contact.
//!
//! ## Why 250 m, and the hairpin entry
//!
//! - `HAZARD_AHEAD_M = 250`: flag-free Avoidance onset distances for a stopped car on the
//!   line measured in v4 were 304 m to 346 m at 49 m/s to 52 m/s (`spec_v4.rs`). A hazard
//!   250 m ahead is inside that horizon from the first tick, so its Avoidance request
//!   starts as soon as the Driver perceives it (about the perception delay after the
//!   appearance) and the stopping distance (about 100 m at these speeds) still fits.
//!   An engineering choice fixed here, not tuned from an outcome.
//! - `HAIRPIN_ENTRY_S_M = 3275`: the first station of the reference trajectory at which the
//!   curvature of the hairpin exceeds 0.005 1/m (25 m table of the flag-free reference
//!   line: kappa 0.00029 at 3250 m, 0.00608 at 3275 m, 0.0108 at 3300 m, 0.0529 at 3325 m;
//!   the speed profile falls from 66 m/s at 3175 m to 35 m/s at 3275 m).
//! - Flag-free calibration of the fixture 6 layout (the v4 cars, no signal delivered, the
//!   authority computed; `Holds`/`Wiring` of v4) at 20 decision tick steps: the yielder
//!   passes 3125 m at tick 1260 and 3275 m at about tick 1480; the passer gap behind it is
//!   106 m at tick 1260, 84 m at tick 1440, 75 m at tick 1460, 64 m at tick 1480. The
//!   delivery window rule is therefore first satisfied at about tick 1447 (gap 80 m, the
//!   yielder at about 3262 m, about 25 m/s, the passer about 52 m/s), about 13 m before the
//!   hairpin entry. The authority flag exists throughout.
//!
//! # Common setup (the v4 setup, `spec_v4.rs`)
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, vehicle `gt_proto_a`, the default
//!   World (aero wake on, traffic avoidance on). 240 Hz physics, 60 Hz decision and
//!   telemetry. `Rng::from_seed(race_seed)`, one `driver_rng` per car in spawn order; no
//!   seed is ever retried. Every DriverModel is `DriverModel::balanced()` except the three
//!   ability values of the car and `error_rate = 0`.
//! - **Flag-free warm-up.** All cars are driven from rest by their own Drivers. The
//!   authority is computed on every tick, but no signal is delivered to any Driver before
//!   the delivery tick (tick [`WARMUP_TICKS`], 25.0 s, for all fixtures except 6, which
//!   uses the window rule above and so delivers earlier). From then on the signal is
//!   refreshed on every tick with `valid_tick == tick`, with the production authority
//!   values (approach 300 m, retention 400 m, release clearance 20 m, max progress 100 m).
//!   The first delivered tick is the "issue" tick of the fixture.
//! - **Delivery precondition**, checked at the first delivered tick and part of every
//!   predicate: the flagged passer is behind the yielder by [`DELIVERY_GAP_MIN_M`] to
//!   [`DELIVERY_GAP_MAX_M`] and both speeds are at least [`DELIVERY_SPEED_MIN_MPS`].
//! - Every fixture starts mid-race as in v1 (`start_laps` credit, every timing epoch
//!   started).
//! - Total simulated time per fixture: [`TOTAL_S`] (90 s), within the 120 s limit.
//!
//! # Stop conditions, window and named outcomes
//!
//! As `spec_v4.rs`: the stop window runs from the first tick on which the yielder is in
//! Outward up to, and excluding, the tick on which its episode is concluded
//! (`episodes_completed` or `episodes_missed` has grown beyond its value on the tick the
//! window opened). Inside the window the stop conditions (contact involving the yielder
//! or any passer, recovery or teleport, a monitor violation including a wheel or
//! reference projection that does not converge and a wheel outside the limits) stop the
//! run and fail the fixture. A non-finite state of any car stops the run at any tick.
//! Outside the window every monitor count is recorded and reported only. The named
//! outcomes are the v1 to v4 ones; `Deferral(r)` counts the reason's ticks whether it was
//! a state or a note.
//!
//! # What the run reports in addition (evidence, not predicates)
//!
//! Per fixture: the yield offset of the yielder from the reference trajectory in the
//! Hold; for the passer, its Driver mode and the lead gap during the Hold (whether it is
//! in `Following` with the yielder as its lead); the gap and closing speed at the tick
//! separation is latched and when the passer's centre is ahead; `v_sep`, the speed cap
//! and the realised speed; `s_r` and `s_dead`; the counters; contacts; the monitor counts
//! inside and outside the window.

use super::spec::{CarSpec, Expect, Fault, Fixture, Hold, Role};

/// Flag-free warm-up [s] and its length in decision ticks.
pub const WARMUP_S: f64 = 25.0;
pub const WARMUP_TICKS: u64 = 1500;
/// Total simulated time per fixture [s] (at most 120).
pub const TOTAL_S: f64 = 90.0;
pub const MAX_TOTAL_S: f64 = 120.0;
/// Passer distance behind the yielder at delivery [m].
pub const DELIVERY_GAP_MIN_M: f64 = 40.0;
pub const DELIVERY_GAP_MAX_M: f64 = 80.0;
/// Both speeds at delivery [m/s].
pub const DELIVERY_SPEED_MIN_MPS: f64 = 15.0;

/// A hazard appears this many ticks after the yielder was first observed in Outward
/// (fixture 3).
pub const HAZARD_OUTWARD_TICKS: u64 = 30;
/// A hazard appears this many ticks after the yielder was first observed in Hold
/// (fixture 4).
pub const HAZARD_HOLD_TICKS: u64 = 60;
/// A hazard appears this far ahead of the yielder's station [m].
pub const HAZARD_AHEAD_M: f64 = 250.0;
/// The late release keeps the flag this many ticks after the authority dropped it with
/// the passer ahead (fixture 5).
pub const RELEASE_WITHHELD_TICKS: u64 = 480;
/// The hairpin entry station [m] (see the module documentation).
pub const HAIRPIN_ENTRY_S_M: f64 = 3275.0;
/// Fixture 6 delivers only while the yielder is at most this far before the hairpin
/// entry [m].
pub const HAIRPIN_WINDOW_M: f64 = 150.0;

/// When the flag is first delivered to the yielder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Delivery {
    /// At the first decision tick at or after this tick on which the authority has a flag
    /// for the yielder (the v4 rule); the delivery precondition is then checked.
    AtTick(u64),
    /// On the first decision tick on which the authority has a flag for the yielder, the
    /// yielder's station is in `[from_s, to_s]` and the delivery precondition holds.
    YielderInWindow { from_s: f64, to_s: f64 },
}

/// The event that makes a hazard car appear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HazardTrigger {
    /// This many ticks after the yielder was first observed in `Outward`.
    TicksAfterOutward(u64),
    /// This many ticks after the yielder was first observed in `Hold`.
    TicksAfterHold(u64),
}

impl HazardTrigger {
    /// The decision tick at whose start the hazard appears, given the ticks on which the
    /// yielder was first observed in Outward and in Hold; `None` until the event happened.
    pub const fn due_tick(
        self,
        first_outward: Option<u64>,
        first_hold: Option<u64>,
    ) -> Option<u64> {
        match (self, first_outward, first_hold) {
            (HazardTrigger::TicksAfterOutward(n), Some(t), _) => Some(t + n),
            (HazardTrigger::TicksAfterHold(n), _, Some(t)) => Some(t + n),
            _ => None,
        }
    }
}

/// The lateral position of a hazard car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HazardLane {
    /// On the reference line (`dt_from_line_m = 0`).
    OnReferenceLine,
    /// At the yielder's own offset from the reference trajectory at the trigger tick (the
    /// lane of the side it chose).
    YielderLane,
}

/// A stopped car that appears when a machine event happens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HazardEvent {
    pub name: &'static str,
    pub trigger: HazardTrigger,
    /// Distance ahead of the yielder's station [m].
    pub ahead_m: f64,
    pub lane: HazardLane,
}

/// How the authority's release reaches the yielder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Release {
    /// As the authority decides.
    Authority,
    /// Withheld for this many ticks after the authority dropped the flag while the passer
    /// was ahead of the yielder.
    WithheldAfterClearance { ticks: u64 },
}

/// A v5 fixture: the v1 fixture structure plus the event-relative parts. `base.cars` lists
/// the cars present from the start; a hazard car is not among them.
#[derive(Clone, Copy, Debug)]
pub struct FixtureV5 {
    pub base: Fixture,
    pub delivery: Delivery,
    pub hazard: Option<HazardEvent>,
    pub release: Release,
}

const fn passer(name: &'static str, s: f64) -> CarSpec {
    CarSpec {
        name,
        role: Role::Passer,
        s_from_sf_m: s,
        dt_from_line_m: 0.0,
        skill: (1.0, 1.0, 1.0),
        start_laps: 1,
        hold: Hold::Free,
    }
}

const fn yielder(s: f64) -> CarSpec {
    CarSpec {
        name: "yielder",
        role: Role::Yielder,
        s_from_sf_m: s,
        dt_from_line_m: 0.0,
        skill: (0.0, 0.0, 0.0),
        start_laps: 0,
        hold: Hold::Free,
    }
}

/// A stopped car at station `s` and lateral offset `dt` from the reference line.
const fn obstacle(name: &'static str, s: f64, dt: f64) -> CarSpec {
    CarSpec {
        name,
        role: Role::Obstacle,
        s_from_sf_m: s,
        dt_from_line_m: dt,
        skill: (0.5, 0.5, 0.5),
        start_laps: 0,
        hold: Hold::Forever,
    }
}

/// The skill and laps of a hazard car, as every obstacle (`obstacle`).
pub const HAZARD_SKILL: (f64, f64, f64) = (0.5, 0.5, 0.5);

#[allow(clippy::too_many_arguments)]
const fn fixture(
    number: u32,
    name: &'static str,
    race_seed: u64,
    cars: &'static [CarSpec],
    fault: Fault,
    expect: Expect,
    delivery: Delivery,
    hazard: Option<HazardEvent>,
    release: Release,
) -> FixtureV5 {
    FixtureV5 {
        base: Fixture {
            number,
            name,
            race_seed,
            duration_s: TOTAL_S,
            cars,
            deliver_flags: !matches!(expect, Expect::HeadBitwise(_)),
            fault,
            expect,
        },
        delivery,
        hazard,
        release,
    }
}

// Start stations (m past the start/finish line), copied from v4 (flag-free calibration;
// see `spec_v4.rs`): at the end of the warm-up (25.0 s) the LAPPING layout has the yielder
// at s = 2431 m (46.8 m/s) with the passer 56.4 m behind (47.8 m/s).
const LAPPING: [CarSpec; 2] = [passer("passer", 1570.0), yielder(1660.0)];

// 2. A stopped car in the left (hold) lane 580 m ahead of the yielder's delivery position
// (v4).
const OCCUPIED_LANE: [CarSpec; 3] = [
    passer("passer", 1570.0),
    yielder(1660.0),
    obstacle("blocker_left", 3010.0, 3.2),
];

// 3 and 4. The cars present from the start: the LAPPING layout. The hazard appears later.
// (Same layout as v4 fixtures 3 and 4 without the pre-placed obstacle.)
const HAZARD_LAYOUT: [CarSpec; 2] = [passer("passer", 1570.0), yielder(1660.0)];

// 6. The yielder is in the hairpin approach, the passer arrives at about 52 m/s (v4 layout).
const CORNER: [CarSpec; 2] = [passer("passer", 2160.0), yielder(2300.0)];

// 7. Two lapping candidates: the nearest (56 m) is the one to be flagged first (v4).
const TWO_PASSERS: [CarSpec; 3] = [
    passer("passer_near", 1570.0),
    yielder(1660.0),
    passer("passer_far", 1500.0),
];

// 8. The episode crosses the start/finish line (about 210 m before it at delivery) (v4).
const WRAP: [CarSpec; 2] = [passer("passer", 3225.0), yielder(3280.0)];

const AT_WARMUP: Delivery = Delivery::AtTick(WARMUP_TICKS);

pub const FIXTURES_V5: [FixtureV5; 11] = [
    fixture(
        1,
        "ordinary_two_car_lapping",
        0xB2_1001,
        &LAPPING,
        Fault::None,
        Expect::CompletedEpisode,
        AT_WARMUP,
        None,
        Release::Authority,
    ),
    fixture(
        2,
        "occupied_yield_lane",
        0xB2_1002,
        &OCCUPIED_LANE,
        Fault::None,
        Expect::Deferral("Blocked"),
        AT_WARMUP,
        None,
        Release::Authority,
    ),
    fixture(
        3,
        "speed_only_avoidance_during_outward",
        0xB2_1003,
        &HAZARD_LAYOUT,
        Fault::None,
        Expect::AvoidanceInterruption,
        AT_WARMUP,
        Some(HazardEvent {
            name: "hazard_on_line",
            trigger: HazardTrigger::TicksAfterOutward(HAZARD_OUTWARD_TICKS),
            ahead_m: HAZARD_AHEAD_M,
            lane: HazardLane::OnReferenceLine,
        }),
        Release::Authority,
    ),
    fixture(
        4,
        "lateral_hazard_during_hold",
        0xB2_1004,
        &HAZARD_LAYOUT,
        Fault::None,
        Expect::AvoidanceDuringHold,
        AT_WARMUP,
        Some(HazardEvent {
            name: "hazard_in_hold_lane",
            trigger: HazardTrigger::TicksAfterHold(HAZARD_HOLD_TICKS),
            ahead_m: HAZARD_AHEAD_M,
            lane: HazardLane::YielderLane,
        }),
        Release::Authority,
    ),
    fixture(
        5,
        "blocked_return",
        0xB2_1005,
        &LAPPING,
        Fault::None,
        Expect::BlockedReturn,
        AT_WARMUP,
        None,
        Release::WithheldAfterClearance {
            ticks: RELEASE_WITHHELD_TICKS,
        },
    ),
    fixture(
        6,
        "unsuitable_geometry",
        0xB2_1006,
        &CORNER,
        Fault::None,
        Expect::Deferral("Geometry"),
        Delivery::YielderInWindow {
            from_s: HAIRPIN_ENTRY_S_M - HAIRPIN_WINDOW_M,
            to_s: HAIRPIN_ENTRY_S_M,
        },
        None,
        Release::Authority,
    ),
    fixture(
        7,
        "two_candidate_passers",
        0xB2_1007,
        &TWO_PASSERS,
        Fault::None,
        Expect::TwoPassers,
        AT_WARMUP,
        None,
        Release::Authority,
    ),
    fixture(
        8,
        "start_finish_wrap",
        0xB2_1008,
        &WRAP,
        Fault::None,
        Expect::SfWrap,
        AT_WARMUP,
        None,
        Release::Authority,
    ),
    fixture(
        9,
        "stale_or_replaced_signal",
        0xB2_1009,
        &LAPPING,
        Fault::SkipRefresh {
            after_issue_ticks: 5,
            ticks: 30,
        },
        Expect::StaleSignal,
        AT_WARMUP,
        None,
        Release::Authority,
    ),
    fixture(
        10,
        "repeated_run_bitwise",
        0xB2_1001,
        &LAPPING,
        Fault::None,
        Expect::RepeatBitwise,
        AT_WARMUP,
        None,
        Release::Authority,
    ),
    fixture(
        11,
        "flag_free_baseline_bitwise",
        0xB2_1001,
        &LAPPING,
        Fault::None,
        // Recorded at 03b6504 (the commit before the B2 state machine) with the v1 flag-free
        // runner (`baseline::run_flag_free_digest`, which also reproduces the v1 value
        // 0x2ac1702d75660de0 there): FNV-1a digest of every tick of all cars.
        // Re-frozen for the front-lock release (docs/phase-4-lock-release-results.md);
        // the pre-release value was 0x2c948728897a46db.
        // Re-frozen again for Phase 5 Amendment 1 (docs/phase-5-p5-1b-results.md): the
        // following car now reaches Setup; the previous value was 0xe02740c412a5ad08. Re-frozen for
        // Phase 5 Amendment 2 (docs/phase-5-p5-1c-results.md); the P5-1b value was 0x0747160457faa3e5.
        // Re-frozen for Phase 5 Amendment 3 (docs/phase-5-p5-1d-results.md); the P5-1c value was
        // 0x64b582ff43e002d9.
        // Re-frozen for Phase 5 Amendment 5 (docs/phase-5-p5-1f-results.md); the P5-1e value was
        // 0xdd13ba2acb424b8a.
        // Re-frozen for Phase 5 Amendment 6 (docs/phase-5-p5-1g-results.md); the P5-1f value was
        // 0x0678d5149006a867.
        // Re-frozen for Phase 5 Amendment 7 (docs/phase-5-amendment-7-results.md); the P5-1g
        // value was 0x52971ddf9f14c3e4. Re-frozen again for the world_to_track Newton
        // fallback (Amendment 7 item 3); the item 2 value was 0xe02740c412a5ad08.
        // Re-frozen for the lateral controller redesign Amendment 2
        // (docs/lateral-controller-redesign-results.md); the previous value was 0x82d473146badbe1b.
        // Re-frozen for the F-1 lead-deceleration and Commit span fixes (docs/lateral-controller-redesign-results.md);
        // the previous value was 0x98b12850ae8011ff.
        // Re-frozen for Phase 5 Amendment 9 (safe distance); the previous value was 0xb25915785a9b626b.
        Expect::HeadBitwise(0xd097ec5b2fef835d),
        AT_WARMUP,
        None,
        Release::Authority,
    ),
];
