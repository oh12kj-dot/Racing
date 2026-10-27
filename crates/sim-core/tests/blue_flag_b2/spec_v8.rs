//! Preregistered scenario fixtures v8 for the TASK-4-8 B2 hybrid yielding contract
//! (`docs/phase-4-blue-flag-b2-hybrid.md`), re-placed after the lateral controller
//! redesign (`docs/lateral-controller-redesign.md`, "Ruling after Amendment 2
//! verification", item 2).
//!
//! COMMITTED BEFORE THE v8 RUN. After the first run of v8 no seed, position, ability value,
//! warm-up, delivery rule, trigger, hazard geometry, release rule, duration, window
//! definition, predicate or monitor definition in this file (or in the v8 runner) may
//! change. A fixture that fails keeps its evidence (`target/blue-flag-b2-fixtures-v8/`) and
//! is reported as failed. v8 results are not merged with v1 to v7; all stay as they are.
//!
//! # v8 = v7 + one change: the delivery tick of the tick-rule fixtures
//!
//! Everything else is a verbatim copy of v7 (`spec_v7.rs`): seeds, start layouts, abilities,
//! hazard geometry, release rules, durations, predicates (`Expect`, `Outcome6`) and the
//! event-relative delivery windows of fixtures 6 and 8. Only [`WARMUP_TICKS_V8`] differs
//! from the v7 value (`WARMUP_TICKS` = 1500, 25 s), and only for the fixtures whose
//! delivery rule is a tick (1 to 5, 7, 9, 10; fixture 11 delivers nothing).
//!
//! ## Why
//!
//! The registered v7 conditions were calibrated flag-free on the pre-redesign controller:
//! at tick 1500 the yielder was at s = 2430.6 m (v 46.8 m/s), the flagged passer 56.4 m
//! behind and closing at +1.05 m/s. The lateral redesign makes the cars faster on the
//! straight, so tick 1500 is now s = 2537.5 m (v 58.1 m/s) and the yielder defers on
//! geometry for the rest of the run (the throttle-fix reference tree shows the identical
//! delivery state, so the blend is not the cause). The ruling re-places the delivery so
//! that its track location matches the v7 one, with flag-free calibration only.
//!
//! ## Flag-free calibration (no flag delivered, v7 start layout `LAPPING`)
//!
//! The yielder is first at or beyond s = 2431 m at tick 1388 (start of the tick):
//! s = 2431.6 m, v = 55.49 m/s; the passer is at s = 2356.8 m, v = 57.07 m/s, so the gap
//! is 74.7 m (inside the delivery precondition 40 m to 80 m) and the closing speed is
//! +1.58 m/s. The tick sweep around it (tick: yielder s, yielder v): 1360: 2405.6, 54.75;
//! 1380: 2424.1, 55.29; 1400: 2442.8, 55.76; 1500: 2537.5, 58.07.
//!
//! Station and speed cannot both be matched by placement: along this straight the yielder
//! is on the speed profile (55.4 m/s at s = 2431 m for every start station tried from 1460
//! to 2060 m of the yielder, 55.2 m/s to 55.6 m/s), whereas the pre-redesign controller
//! lagged the profile (46.8 m/s). The station (the track location of the delivery, which
//! is what the ruling names as the fixture-placement fault) is matched; the speed is the
//! profile speed. [`WARMUP_TICKS_V8`] = 1388 is the first tick at which the yielder is at or
//! beyond s = 2431 m. No flagged run informed this choice.

use super::spec::{CarSpec, Expect, Fault, Fixture, Hold, Role};
#[allow(unused_imports)]
pub use super::spec_v5::{
    HazardTrigger, Release, DELIVERY_GAP_MAX_M, DELIVERY_GAP_MIN_M, DELIVERY_SPEED_MIN_MPS,
    HAIRPIN_ENTRY_S_M, HAIRPIN_WINDOW_M, HAZARD_AHEAD_M, HAZARD_HOLD_TICKS, HAZARD_OUTWARD_TICKS,
    HAZARD_SKILL, MAX_TOTAL_S, RELEASE_WITHHELD_TICKS, TOTAL_S, WARMUP_S, WARMUP_TICKS,
};

#[allow(unused_imports)]
pub use super::spec_v6::{Delivery6, Outcome6, HAIRPIN_CURVATURE_LIMIT, HAIRPIN_STATION_STEP_M};

/// Fixture 8 delivers when the yielder is between `L - SEAM_WINDOW_FROM_M` and
/// `L - SEAM_WINDOW_TO_M` [m] (Amendment 7: 400 and 250).
pub const SEAM_WINDOW_FROM_M: f64 = 400.0;
pub const SEAM_WINDOW_TO_M: f64 = 250.0;

/// Where a hazard car is placed laterally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HazardLane8 {
    /// Fixture 4 (v5/v6 `YielderLane`): the hazard's offset from the reference trajectory
    /// equals the yielder's own offset from the trajectory at the trigger tick.
    YielderLane,
    /// Fixture 3 (Amendment 7): the hazard's track `t` equals the yielder's absolute `t`
    /// at the trigger tick.
    YielderAbsoluteT,
}

/// A hazard car that appears at a preregistered event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HazardEvent8 {
    pub name: &'static str,
    pub trigger: HazardTrigger,
    pub ahead_m: f64,
    pub lane: HazardLane8,
}

/// A v8 fixture (the v7 type).
#[derive(Clone, Copy, Debug)]
pub struct FixtureV8 {
    /// For fixture 6 `base.expect` only keeps the flag-delivery behaviour of the v5 runner;
    /// the predicate is `outcome`.
    pub base: Fixture,
    pub delivery: Delivery6,
    pub hazard: Option<HazardEvent8>,
    pub release: Release,
    pub outcome: Outcome6,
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

#[allow(clippy::too_many_arguments)]
const fn fixture(
    number: u32,
    name: &'static str,
    race_seed: u64,
    cars: &'static [CarSpec],
    fault: Fault,
    expect: Expect,
    delivery: Delivery6,
    hazard: Option<HazardEvent8>,
    release: Release,
    outcome: Outcome6,
) -> FixtureV8 {
    FixtureV8 {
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
        outcome,
    }
}

// Start layouts: verbatim copies of v5 (`spec_v5.rs`).
const LAPPING: [CarSpec; 2] = [passer("passer", 1570.0), yielder(1660.0)];
const OCCUPIED_LANE: [CarSpec; 3] = [
    passer("passer", 1570.0),
    yielder(1660.0),
    obstacle("blocker_left", 3010.0, 3.2),
];
const HAZARD_LAYOUT: [CarSpec; 2] = [passer("passer", 1570.0), yielder(1660.0)];
const CORNER: [CarSpec; 2] = [passer("passer", 2160.0), yielder(2300.0)];
const TWO_PASSERS: [CarSpec; 3] = [
    passer("passer_near", 1570.0),
    yielder(1660.0),
    passer("passer_far", 1500.0),
];
const WRAP: [CarSpec; 2] = [passer("passer", 3225.0), yielder(3280.0)];

/// The v8 delivery tick of the tick-rule fixtures (v7: `WARMUP_TICKS` = 1500).
pub const WARMUP_TICKS_V8: u64 = 1388;

const AT_WARMUP: Delivery6 = Delivery6::AtTick(WARMUP_TICKS_V8);

pub const FIXTURES_V8: [FixtureV8; 11] = [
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
        Outcome6::Base,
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
        Outcome6::Base,
    ),
    fixture(
        3,
        "speed_only_avoidance_during_outward",
        0xB2_1003,
        &HAZARD_LAYOUT,
        Fault::None,
        Expect::AvoidanceInterruption,
        AT_WARMUP,
        Some(HazardEvent8 {
            name: "hazard_in_yielder_lane",
            trigger: HazardTrigger::TicksAfterOutward(HAZARD_OUTWARD_TICKS),
            ahead_m: HAZARD_AHEAD_M,
            lane: HazardLane8::YielderAbsoluteT,
        }),
        Release::Authority,
        Outcome6::Base,
    ),
    fixture(
        4,
        "lateral_hazard_during_hold",
        0xB2_1004,
        &HAZARD_LAYOUT,
        Fault::None,
        Expect::AvoidanceDuringHold,
        AT_WARMUP,
        Some(HazardEvent8 {
            name: "hazard_in_hold_lane",
            trigger: HazardTrigger::TicksAfterHold(HAZARD_HOLD_TICKS),
            ahead_m: HAZARD_AHEAD_M,
            lane: HazardLane8::YielderLane,
        }),
        Release::Authority,
        Outcome6::Base,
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
        Outcome6::Base,
    ),
    fixture(
        6,
        "unsuitable_geometry",
        0xB2_1006,
        &CORNER,
        Fault::None,
        // Not the predicate (see `FixtureV8::base`); the v5 value, kept for the runner.
        Expect::Deferral("Geometry"),
        Delivery6::YielderInWindow {
            from_s: HAIRPIN_ENTRY_S_M - HAIRPIN_WINDOW_M,
            to_s: HAIRPIN_ENTRY_S_M,
        },
        None,
        Release::Authority,
        Outcome6::NoInitiationInHairpin,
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
        Outcome6::Base,
    ),
    fixture(
        8,
        "start_finish_wrap",
        0xB2_1008,
        &WRAP,
        Fault::None,
        Expect::SfWrap,
        Delivery6::YielderBeforeSeam {
            from_m: SEAM_WINDOW_FROM_M,
            to_m: SEAM_WINDOW_TO_M,
        },
        None,
        Release::Authority,
        Outcome6::Base,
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
        Outcome6::Base,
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
        Outcome6::Base,
    ),
    fixture(
        11,
        "flag_free_baseline_bitwise",
        0xB2_1001,
        &LAPPING,
        Fault::None,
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
        Outcome6::Base,
    ),
];
