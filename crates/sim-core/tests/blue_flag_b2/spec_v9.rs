//! Preregistered scenario fixtures v9 for the TASK-4-8 B2 hybrid yielding contract
//! (`docs/phase-4-blue-flag-b2-hybrid.md`), re-placed after the F-1 lead-deceleration and
//! Commit-span fixes (`docs/lateral-controller-redesign.md`, "Ruling after the F-1 / Commit
//! fixes", item 2).
//!
//! COMMITTED BEFORE THE v9 RUN. After the first run of v9 no seed, position, ability value,
//! warm-up, delivery rule, trigger, hazard geometry, release rule, duration, window
//! definition, predicate or monitor definition in this file (or in the v9 runner) may
//! change. A fixture that fails keeps its evidence (`target/blue-flag-b2-fixtures-v9/`) and
//! is reported as failed. v9 results are not merged with v1 to v8; all stay as they are.
//!
//! # v9 = v8 + a re-placement of fixtures 1, 3, 4, 6 and 7
//!
//! Everything else is a verbatim copy of v8 (`spec_v8.rs`): seeds, abilities, hazard
//! geometry (`HAZARD_AHEAD_M` = 250 m), release rules, durations, the delivery rules of the
//! other fixtures, predicates (`Expect`, `Outcome6`) and monitors. Fixtures 2, 5, 8, 9, 10
//! and 11 are the v8 ones unchanged (delivery tick `WARMUP_TICKS_V8` = 1388 where it is a
//! tick rule; fixture 11 is the same flag-free trace and keeps the re-frozen digest).
//! Fixture 8 is outside the ruling's list and is also unchanged.
//!
//! ## Why
//!
//! The v8 run (`docs/phase-4-blue-flag-b2-fixture-results-v8.md`) showed non-initiation in
//! fixtures 1, 3, 4, 7: at the delivery station the yielder is at the profile speed
//! (55.5 m/s), so the initiation rule `L_out + d_pass + d_clear <= s_r - s0` fails
//! (`Deferred(Geometry)`) with the passer 75 m behind. The F-1 lead-deceleration fix then
//! made the passer brake earlier before the hairpin, so the fixture 6 delivery precondition
//! (passer 40 m to 80 m behind while the yielder is in s 3125 to 3275) became unreachable:
//! the gap there is 116 m falling to 89 m. v9 chooses, for each of these, the start layout
//! and the delivery station from the rule's own geometry window, flag-free.
//!
//! ## The rule's geometry window (flag-free evaluation of the production formulas)
//!
//! Initiation needs `needed = L_out + d_pass + d_clear <= to_return`, where `to_return` is
//! the latest station of the contiguous constant-offset window from which the return path
//! passes gate G, i.e. about `end - L_ret` with `end` the distance to the first station
//! where the constant-speed envelope gate fails (here the hairpin entry, s about 3275 m for
//! 46 m/s to 58 m/s):
//!
//! - `d_pass = 0.9 v (gap - h) / (0.1 v + max(closing, 0))` with `h` the sum of the half
//!   lengths (4.8 m): proportional to the gap, 296 m for a 46 m gap at closing +1.3 m/s but
//!   about 515 m for a 76 m gap at closing +1.4 m/s;
//! - `d_clear = 0.8 v (h + 30) / (0.2 v)` = 139 m, independent of speed;
//! - `L_out` (offset 4 m) = 148 m at 53 m/s (the planner's `compute_l_trans`, ported);
//! - `end` is evaluated with the production envelope (`PerformanceEnvelope`, 0.95
//!   utilisation, offset +-4 m) along the reference trajectory at the yielder's flag-free
//!   speed.
//!
//! The same port reproduces the v8 failure (v8 layout, tick 1380: needed 805 m against
//! `to_return` about 697 m) and the v7 success (needed about 654 m against `to_return`
//! 708 m). It is a calibration device only; no production code is changed and no flagged run
//! was used to choose any value below.
//!
//! ## Flag-free calibration (no flag delivered)
//!
//! Fixtures 1, 3, 4: with the v8 layout (passer 1570, yielder 1660) the margin
//! `end - L_ret - 5 m - needed` is positive only before tick 1150, where the passer is more
//! than 0.5 m/s slower than the yielder (closing -3.2 m/s and below: `PasserNotClosing`);
//! from tick 1180 on it is negative (-112 m at tick 1380, the v8 delivery at 1388). The gap
//! is the free placement parameter (the precondition range is 40 m to 80 m), so the
//! passer is placed 35 m closer: passer 1605, yielder 1660. At the delivery tick 1300
//! (start of the tick): yielder s = 2351.6 m, v = 53.0 m/s; passer s = 2305.7 m,
//! v = 54.33 m/s; gap 45.9 m (inside 40 m to 80 m), closing +1.32 m/s; `d_pass` 296 m,
//! `d_clear` 139 m, `L_out` 148 m, needed 583 m, `end` 925 m, margin about 189 m (v7: 54 m).
//! The tick sweep (tick: yielder s, gap, closing, margin): 1180: 2249.7, 46.5, -0.48, 230;
//! 1220: 2282.7, 46.7, -0.03, 187; 1260: 2316.7, 46.5, +0.69, 193; 1300: 2351.6, 45.9,
//! +1.32, 189; 1340: 2387.3, 44.7, +1.85, 178; 1380: 2424.1, 43.7, +2.46, 160; from tick
//! 1420 the passer follows (closing -1.78). Tick 1300 is the tick of the largest margin
//! with a closing speed of at least +1 m/s (the rule waits for a passer more than 0.5 m/s
//! slower than the yielder).
//!
//! Fixture 7: the near passer is the fixture 1 passer (1605); the far passer keeps its
//! 70 m offset behind the near one (1535; v8: 1500 behind 1570). Flag-free, the near
//! passer's trace is identical with and without the far one (gap to the yielder 45.9 m at
//! tick 1300); the far passer is 119 m to 122 m behind the yielder, outside the 40 m to
//! 80 m precondition range, so the near one is the only candidate in range.
//!
//! Fixture 6: the v8 layout (passer 2160, yielder 2300) gives gaps of 116 m at
//! s = 3146 and 89 m at s = 3280 (never 40 m to 80 m while the yielder is in 3125 to 3275).
//! Passer 2210 gives 69.6 m at yielder s = 3136, 64.9 m at 3210 and 44.9 m at 3276, with
//! both speeds above 15 m/s at every tick of the window: the precondition opens at the
//! first tick of the window (yielder s = 3125, about 57 m/s, 150 m before the hairpin
//! entry, where `L_out + d_pass + d_clear` > 150 m cannot fit). The predicate
//! `NoInitiationInHairpin` is unchanged.

use super::spec::{CarSpec, Expect, Fault, Fixture, Hold, Role};
#[allow(unused_imports)]
pub use super::spec_v5::{
    HazardTrigger, Release, DELIVERY_GAP_MAX_M, DELIVERY_GAP_MIN_M, DELIVERY_SPEED_MIN_MPS,
    HAIRPIN_ENTRY_S_M, HAIRPIN_WINDOW_M, HAZARD_AHEAD_M, HAZARD_HOLD_TICKS, HAZARD_OUTWARD_TICKS,
    HAZARD_SKILL, MAX_TOTAL_S, RELEASE_WITHHELD_TICKS, TOTAL_S, WARMUP_S, WARMUP_TICKS,
};

#[allow(unused_imports)]
pub use super::spec_v6::{Delivery6, Outcome6, HAIRPIN_CURVATURE_LIMIT, HAIRPIN_STATION_STEP_M};

#[allow(unused_imports)]
pub use super::spec_v8::{
    FixtureV8, HazardEvent8, HazardLane8, SEAM_WINDOW_FROM_M, SEAM_WINDOW_TO_M, WARMUP_TICKS_V8,
};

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

// Start layouts of the unchanged fixtures (2, 5, 8, 9, 10, 11): verbatim v8 (= v5).
const LAPPING: [CarSpec; 2] = [passer("passer", 1570.0), yielder(1660.0)];
const OCCUPIED_LANE: [CarSpec; 3] = [
    passer("passer", 1570.0),
    yielder(1660.0),
    obstacle("blocker_left", 3010.0, 3.2),
];
const WRAP: [CarSpec; 2] = [passer("passer", 3225.0), yielder(3280.0)];

// Re-placed start layouts (fixtures 1, 3, 4, 6, 7).
/// Fixtures 1, 3, 4: the passer 35 m closer than in v8 (gap about 46 m at the delivery).
const LAPPING_V9: [CarSpec; 2] = [passer("passer", 1605.0), yielder(1660.0)];
/// Fixture 7: the near passer of `LAPPING_V9`; the far one keeps its 70 m offset.
const TWO_PASSERS_V9: [CarSpec; 3] = [
    passer("passer_near", 1605.0),
    yielder(1660.0),
    passer("passer_far", 1535.0),
];
/// Fixture 6: the passer 50 m closer than in v8 (2160 there).
const CORNER_V9: [CarSpec; 2] = [passer("passer", 2210.0), yielder(2300.0)];

/// The v9 delivery tick of the re-placed tick-rule fixtures 1, 3, 4, 7 (v8: 1388).
pub const WARMUP_TICKS_V9: u64 = 1300;

const AT_WARMUP: Delivery6 = Delivery6::AtTick(WARMUP_TICKS_V8);
const AT_WARMUP_V9: Delivery6 = Delivery6::AtTick(WARMUP_TICKS_V9);

pub const FIXTURES_V9: [FixtureV8; 11] = [
    fixture(
        1,
        "ordinary_two_car_lapping",
        0xB2_1001,
        &LAPPING_V9,
        Fault::None,
        Expect::CompletedEpisode,
        AT_WARMUP_V9,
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
        &LAPPING_V9,
        Fault::None,
        Expect::AvoidanceInterruption,
        AT_WARMUP_V9,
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
        &LAPPING_V9,
        Fault::None,
        Expect::AvoidanceDuringHold,
        AT_WARMUP_V9,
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
        &CORNER_V9,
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
        &TWO_PASSERS_V9,
        Fault::None,
        Expect::TwoPassers,
        AT_WARMUP_V9,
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
        // The v8 value (re-frozen for the F-1 lead-deceleration and Commit span fixes,
        // docs/lateral-controller-redesign-results.md; the previous value was 0x98b12850ae8011ff).
        // Re-frozen for Phase 5 Amendment 9 (safe distance); the previous value was 0xb25915785a9b626b.
        Expect::HeadBitwise(0xd097ec5b2fef835d),
        AT_WARMUP,
        None,
        Release::Authority,
        Outcome6::Base,
    ),
];
