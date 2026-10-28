//! Preregistered scenario fixtures v11 for the TASK-4-8 B2 hybrid yielding contract
//! (`docs/phase-4-blue-flag-b2-hybrid.md`): v10 with fixture 5 re-placed after the
//! ADR-0011 audit fixes (`docs/interaction-model.md`, "Ruling on B2 v10 #5 after the audit
//! fixes", 2026-10-27).
//!
//! COMMITTED BEFORE THE v11 RUN. After the first run of v11 no seed, position, ability value,
//! warm-up, delivery rule, trigger, hazard geometry, release rule, duration, window
//! definition, predicate or monitor definition in this file (or in the v11 runner) may
//! change. A fixture that fails keeps its evidence (`target/blue-flag-b2-fixtures-v11/`) and
//! is reported as failed. v11 results are not merged with v1 to v10; all stay as they are.
//!
//! # v11 = v10 + a re-placement of fixture 5
//!
//! Everything but the start layout and delivery tick of fixture 5 is a verbatim copy of v10
//! (`spec_v10.rs`, removed when v11 superseded it; see git history): seeds, abilities, the
//! other fixtures' layouts, delivery rules and ticks, release rules, durations, predicates
//! (`Expect`, `Outcome6`) and monitors. The predicate of
//! fixture 5 (`BlockedReturn`: Hold with `ReturnBlocked` for at least 30 ticks while the
//! passer is at least 30 m ahead, then the episode completes) and its release rule
//! (`WithheldAfterClearance`, 480 ticks) are unchanged.
//!
//! ## Why fixture 5 is re-placed
//!
//! v10 #5 started the passer 90 m behind the yielder (`LAPPING`, delivery at tick 1388). After
//! the audit fixes (N5: the gate-G speed bound applies only while Following) the passer does
//! not close on the yielder on that layout (closing -1.6 m/s, no trigger in 90 s, no contact,
//! no monitor event). The fixture is path-sensitive to the passer's trajectory, so it is
//! re-placed from the rule's own trigger geometry rather than tuned: the contract flags a
//! passer only when it is inside the delivery gap range (40 m to 80 m) and closing, with both
//! cars at 15 m/s or more.
//!
//! ## Fixture 5 (v11): the closing-passer layout of fixtures 1, 3, 4 and 7
//!
//! Fixture 5 now uses `LAPPING_V9` (the passer 55 m behind the yielder's start 1660, at 1605)
//! and the delivery tick `WARMUP_TICKS_V9` = 1300, exactly as fixtures 1, 3, 4 and 7, whose
//! flag-free state at the delivery is yielder s about 2351 m, v about 53 m/s, passer gap about
//! 46 m, closing about +1.25 m/s (Fixture 3 below; checked flag-free for fixtures 1, 5 and 7
//! by `the_v9_delivery_tick_has_the_calibrated_precondition_flag_free`). No flagged run
//! informed this choice and no value was fitted: the layout is an existing one that satisfies
//! the delivery precondition. If no unscripted placement gives a closing passer, #5 would be
//! recorded as a fixture limit, as #8 is.
//!
//! ## Carried over from v10 (fixtures 3 and 8)
//!
//! Everything else is a verbatim copy of v9: seeds, abilities, the start
//! layouts, delivery rules and ticks of the other fixtures, release rules, durations,
//! predicates (`Expect`, `Outcome6`) and monitors. The predicates of fixtures 3
//! (`AvoidanceInterruption`) and 8 (`SfWrap`) are unchanged. Calibration is flag-free only: no
//! flagged run informed any value below. The calibration device was a scratch port of the
//! production formulas (the constant-offset gate G envelope term, `compute_l_trans`,
//! `d_pass`, `d_clear`, `D_init`), checked against the v9 values (L_out 136 m at 53 m/s; a
//! margin of about 200 m at tick 1300).
//!
//! ## Fixture 3: the hazard lies on the yielder's actual Outward/Hold path
//!
//! v9 placed the hazard at the yielder's absolute `t` at the trigger tick (Outward + 30
//! ticks, 0.5 s into a 148 m transition). The yielder's path then moves away from that `t`;
//! it passed the hazard 2.7 m to 4 m beside it and Avoidance never became active. The v10
//! lane [`HazardLane11::YielderPathLane`] is the lane the yielder's Outward path ends in and
//! its Hold keeps: the hazard's offset from the reference trajectory at its station is the
//! candidate offset of the rule, `|q| = w_yielder/2 + w_passer/2 + 1.1 m` (the pass corridor
//! `half` = projected half widths + 1 m, plus `CLEAR_MARGIN` 0.1 m; 3.15 m for two
//! gt_proto_a bodies of 2.05 m), on the side the yielder latched (`YieldSide::Left` is
//! `+t`). The trigger (Outward + 30 ticks) and the distance (250 m ahead) are the v9 ones.
//!
//! Flag-free evidence that such a hazard is inside the range at which the yielder starts
//! Avoidance when it appears: a stationary car on the yielder's trajectory is seen by the
//! flag-free yielder at 330 m ahead at 51.4 m/s (hazard at s 2640) and at 379 m ahead at
//! 55.2 m/s (s 2800), more than the 250 m of the fixture. The Outward state lasts about 134
//! ticks (131 m of travel): the distance to the hazard falls from about 220 m to about 90 m
//! while the yielder is still in Outward.
//!
//! The delivery (tick 1300, the `LAPPING_V9` layout) is unchanged. Its flag-free state under
//! the Amendment 8 code: yielder s 2350.7 m, v 52.98 m/s, passer gap 45.8 m, closing
//! +1.25 m/s, window margin about 206 m (v9: 2351.6, 53.0, 45.9, +1.32, 189).
//!
//! ## Fixture 8: the passer is closing at the delivery and the window spans the seam
//!
//! The v9 window `[L - 400, L - 250]` (L = 4139.09 m) delivers on the straight before the
//! seam, where the yielder is at 46 m/s to 56 m/s: the constant-offset window ends at the
//! corner just after the seam (end 425 m from s 3793, 316 m from 3873, 212 m from 3960), so
//! `L_out + d_pass + d_clear` never fits (margin -500 m to -690 m), and on the accelerating
//! straight a passer 50 m to 70 m behind is slower than the yielder (closing -4.5 to
//! -1.7 m/s, +0.1 m/s at s 3873). A scan of start layouts (yielder start 1500 m to 3280 m,
//! passer 40 m to 200 m behind) found no flag-free state on that straight in which the passer
//! is closing and the window fits. The first states with both are at s 3599 m to 3620 m.
//!
//! There the yielder is at 27 m/s to 28 m/s, the corner after the seam does not bind (the
//! window end is beyond L/2) and the window reaches past the seam. With the passer 50 m
//! behind the yielder (3230 m and 3280 m; v9: 55 m, which puts the passer at the edge of the
//! trigger range) the flag-free trace is (tick: yielder s, v, gap, closing, `needed`):
//! 888: 3599.2, 27.09, 46.6, +4.18, 382 m; 900: 3604.7, 27.90, 46.1, +2.42, 435 m;
//! 910: 3609.3, 27.78, 45.9, +1.16, 496 m; 916: 3612.1, 27.68, 45.8, +0.22, 576 m.
//! The gap is inside the delivery range (40 m to 80 m) and inside the trigger range
//! `D_init(27.8 m/s)` = 1.5 (6 + 0.9 v) + 4.7 = 51 m; the window margin is above 1300 m at
//! every tick. The delivery window is `[L - 540, L - 400]` = s 3599.09 m to 3739.09 m: its
//! first tick is 888 (s 3599.2) and the Outward starts about 15 ticks later, with the passer
//! closing at about +2.5 m/s and `needed` about 435 m to 500 m. The pass then finishes and
//! the Return starts at about s 4040 m to 4110 m, 30 m to 100 m before the seam, with a Return
//! length of 90 m to 100 m: the episode is still open when the yielder crosses the seam.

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

/// How the authority's release reaches the yielder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Release {
    /// As the authority decides.
    Authority,
    /// Withheld for this many ticks after the authority dropped the flag while the passer
    /// was ahead of the yielder.
    WithheldAfterClearance { ticks: u64 },
}

/// The skill and laps of a hazard car, as every obstacle (`obstacle`).
pub const HAZARD_SKILL: (f64, f64, f64) = (0.5, 0.5, 0.5);

/// The hairpin exit: the first station after the entry where the reference curvature is
/// below this [1/m].
pub const HAIRPIN_CURVATURE_LIMIT: f64 = 0.005;
/// The reference-trajectory station grid [m] on which the hairpin exit is searched.
pub const HAIRPIN_STATION_STEP_M: f64 = 25.0;

/// When the flag is first delivered to the yielder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Delivery6 {
    /// At the first decision tick at or after this tick on which the authority has a flag
    /// for the yielder (the v4 rule).
    AtTick(u64),
    /// On the first tick with a flag, the yielder's station in `[from_s, to_s]` and the
    /// delivery precondition satisfied (the v5 fixture 6 rule).
    YielderInWindow { from_s: f64, to_s: f64 },
    /// As `YielderInWindow` with `[L - from_m, L - to_m]`, `L` the track length (v6
    /// fixture 8).
    YielderBeforeSeam { from_m: f64, to_m: f64 },
}

/// The predicate family of a fixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome6 {
    /// The named outcome `base.expect` (the v1 to v5 predicates).
    Base,
    /// Fixture 6: no Outward start between the delivery and the hairpin exit, and at least
    /// one deferral tick of `Geometry` or `NoSide`.
    NoInitiationInHairpin,
}

/// Fixture 8 delivers when the yielder is between `L - SEAM_WINDOW_FROM_M` and
/// `L - SEAM_WINDOW_TO_M` [m] (Amendment 7: 400 and 250).
pub const SEAM_WINDOW_FROM_M: f64 = 400.0;
pub const SEAM_WINDOW_TO_M: f64 = 250.0;

/// The v8 delivery tick of the tick-rule fixtures (v7: `WARMUP_TICKS` = 1500).
pub const WARMUP_TICKS_V8: u64 = 1388;

/// Fixture 8 (v10) delivers when the yielder is between `L - SEAM_WINDOW10_FROM_M` and
/// `L - SEAM_WINDOW10_TO_M` [m] (v9: 400 and 250).
pub const SEAM_WINDOW10_FROM_M: f64 = 540.0;
pub const SEAM_WINDOW10_TO_M: f64 = 400.0;

/// Margin of the lane offset beyond the two half widths [m]: the pass corridor's 1 m plus
/// the candidate's `CLEAR_MARGIN` 0.1 m (`yielding.rs`, `traffic_gate.rs`).
pub const PATH_LANE_MARGIN_M: f64 = 1.1;

/// Where a hazard car is placed laterally (v10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HazardLane11 {
    /// Fixture 4: the hazard's offset from the reference trajectory equals the yielder's own
    /// offset from the trajectory at the trigger tick.
    YielderLane,
    /// v8/v9 fixture 3: the hazard's track `t` equals the yielder's absolute `t` at the
    /// trigger tick (kept for the runner's mechanics test; no v10 fixture uses it).
    YielderAbsoluteT,
    /// v10 fixture 3: the hazard's offset from the reference trajectory is the rule's
    /// candidate offset, `|q| = w_yielder/2 + w_passer/2 + PATH_LANE_MARGIN_M`, on the side the
    /// yielder latched (Left is `+t`).
    YielderPathLane,
}

/// A hazard car that appears at a preregistered event (v10).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HazardEvent11 {
    pub name: &'static str,
    pub trigger: HazardTrigger,
    pub ahead_m: f64,
    pub lane: HazardLane11,
}

/// A v10 fixture (the v8 type with the v10 hazard).
#[derive(Clone, Copy, Debug)]
pub struct FixtureV11 {
    /// For fixture 6 `base.expect` only keeps the flag-delivery behaviour of the v5 runner;
    /// the predicate is `outcome`.
    pub base: Fixture,
    pub delivery: Delivery6,
    pub hazard: Option<HazardEvent11>,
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
    hazard: Option<HazardEvent11>,
    release: Release,
    outcome: Outcome6,
) -> FixtureV11 {
    FixtureV11 {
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

// Start layouts of the unchanged fixtures (2, 5, 9, 10, 11): verbatim v8 (= v5).
const LAPPING: [CarSpec; 2] = [passer("passer", 1570.0), yielder(1660.0)];
const OCCUPIED_LANE: [CarSpec; 3] = [
    passer("passer", 1570.0),
    yielder(1660.0),
    obstacle("blocker_left", 3010.0, 3.2),
];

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

/// Fixture 8 (v10): the passer 50 m behind the yielder (v9: 3225 m and 3280 m).
const WRAP_V10: [CarSpec; 2] = [passer("passer", 3230.0), yielder(3280.0)];

/// The v9 delivery tick of the re-placed tick-rule fixtures 1, 3, 4, 7 (v8: 1388).
pub const WARMUP_TICKS_V9: u64 = 1300;

const AT_WARMUP: Delivery6 = Delivery6::AtTick(WARMUP_TICKS_V8);
const AT_WARMUP_V9: Delivery6 = Delivery6::AtTick(WARMUP_TICKS_V9);

pub const FIXTURES_V11: [FixtureV11; 11] = [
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
        Some(HazardEvent11 {
            name: "hazard_on_yielder_path",
            trigger: HazardTrigger::TicksAfterOutward(HAZARD_OUTWARD_TICKS),
            ahead_m: HAZARD_AHEAD_M,
            lane: HazardLane11::YielderPathLane,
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
        Some(HazardEvent11 {
            name: "hazard_in_hold_lane",
            trigger: HazardTrigger::TicksAfterHold(HAZARD_HOLD_TICKS),
            ahead_m: HAZARD_AHEAD_M,
            lane: HazardLane11::YielderLane,
        }),
        Release::Authority,
        Outcome6::Base,
    ),
    fixture(
        5,
        "blocked_return",
        0xB2_1005,
        &LAPPING_V9,
        Fault::None,
        Expect::BlockedReturn,
        AT_WARMUP_V9,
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
        // Not the predicate (see `FixtureV11::base`); the v5 value, kept for the runner.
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
        &WRAP_V10,
        Fault::None,
        Expect::SfWrap,
        Delivery6::YielderBeforeSeam {
            from_m: SEAM_WINDOW10_FROM_M,
            to_m: SEAM_WINDOW10_TO_M,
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
        // docs/lateral-controller-redesign-results.md; the previous value was 0x98b12850ae8011ff). ADR-0011 S2 re-froze it from 0xb25915785a9b626b.
        // Re-frozen for ADR-0012 PB-1 (predictive safety bound); the previous value was 0xe0f8897df0eff156.
        // Re-frozen for ADR-0012 Amendment 1 (anticipation window); the previous value was 0xcf0d59c88c4fbbca.
        // Re-frozen for ADR-0012 Amendment 2 (lapping approach); the previous value was 0xb95dfed3f85464ec.
        Expect::HeadBitwise(0xad5c65fc8df74db3),
        AT_WARMUP,
        None,
        Release::Authority,
        Outcome6::Base,
    ),
];
