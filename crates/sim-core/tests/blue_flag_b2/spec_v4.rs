//! Preregistered scenario fixtures v4 for the TASK-4-8 B2 hybrid yielding contract
//! (`docs/phase-4-blue-flag-b2-hybrid.md`, "Amendment 4", item 4).
//!
//! COMMITTED BEFORE ANY CLOSED-LOOP RUN WITH THE AMENDMENT 4 RULES. After the first run
//! of the Amendment 4 state machine on these fixtures, no seed, position, ability
//! value, warm-up, release rule, duration, fault window, window definition or expected
//! outcome in this file may change. A fixture that fails keeps its evidence
//! (`target/blue-flag-b2-fixtures-v4/`) and is reported as failed; v4 results are not
//! merged with v1 (`spec.rs`), v2 (`spec_v2.rs`) or v3 (`spec_v3.rs`); all stay as they are.
//!
//! # Why v4
//!
//! v4 is v3 with exactly the changes Amendment 4 item 3 and item 4 prescribe. Everything
//! else (seeds, cars, start stations, abilities, warm-up, delivery rule, durations, fault
//! windows, expected outcomes, the flag-free digest, fixtures 1, 2, 5, 6, 7, 8, 9, 10, 11)
//! is a verbatim copy of v3.
//!
//! 1. **Stop window (spec defect, item 3).** v3 closed the stop window at "Idle again with
//!    the speed cap released", which a still flagged car never reaches (it re-enters
//!    Pending). The v4 window runs from the first tick on which the yielder is in Outward
//!    up to, and excluding, the tick on which its episode is concluded. An episode is
//!    concluded on the first tick on which, after the window opened,
//!    `episodes_completed` (a completed Return) or `episodes_missed` (a missed episode)
//!    has grown beyond its value on the tick the window opened. The machine has no
//!    cancellation path or counter (a started episode ends only through its Return), so
//!    these two counters are the whole of "completed, missed or cancelled". Stop
//!    conditions apply inside the window only; outside it every monitor count is recorded
//!    and reported and decides nothing. The window definition is part of this file, not
//!    something the runner may adjust.
//! 2. **Fixture 3 (hazard inside the Outward interval, item 4).**
//! 3. **Fixture 4 (hazard in the lane of the chosen side, during Hold, item 4).**
//! 4. Fixture 5 keeps its late-release setup (`Fault::KeepFlag { ticks: 480 }`).
//!
//! # The v3-observed timing and side used by the v4 placements
//!
//! Stated openly (Amendment 4 item 4): the placements of fixtures 3 and 4 use the
//! timing and the side observed in the v3 run (`docs/phase-4-blue-flag-b2-fixture-results-v3.md`,
//! `target/blue-flag-b2-fixtures-v3/01_*.log`). They make the named interruption paths
//! reachable; they do not alter any pass/fail predicate.
//!
//! Observed in v3 (fixture 1, the layout shared by 3 and 4 up to the hazard): Outward
//! from tick 1551 (yielder s = 2471.5 m, 47.5 m/s) to the Hold at tick 1708
//! (s = 2598.9 m, 49.8 m/s); the deterministic side rule picked **Right** in every
//! fixture; during the Hold the yielder was 0.36 m to 0.43 m to the right of the
//! flag-free yielder at the same stations (flag-free yielder: t = -6.02 m at
//! s = 2676.2 m, Hold run: t = -6.42 m), i.e. the registered Right yield lane is the
//! reference line shifted by about -0.4 m (`dt_from_line_m = -0.4`); the deadline Return
//! came at s = 3022 m (`s_r` 3148.9 m, `s_dead` 3009.5 m).
//!
//! Avoidance onset calibration (flag-free runs only, no signal delivered to any Driver,
//! the yielder alone reacting to a stopped car; `onset = first decision tick on which
//! the Driver's intent carries an avoidance request`; the same layout as fixture 3 with
//! the hazard station and offset below):
//!
//! | hazard s [m] | hazard dt [m] | yielder onset s [m] | speed [m/s] | distance [m] |
//! |---|---|---|---|---|
//! | 2850 | 0.0 | 2546.4 | 49.0 | 303.6 |
//! | 2950 | 0.0 | 2630.0 | 50.3 | 320.0 |
//! | 3050 | 0.0 | 2715.7 | 51.4 | 334.3 |
//! | 3150 | 0.0 | 2803.9 | 52.3 | 346.1 |
//! | 3000 | -0.4 | 2672.2 | 50.9 | 327.8 |
//!
//! Fixture 3: the Avoidance request must begin while the Outward path is incomplete,
//! i.e. at a yielder station between 2471.5 m and 2598.9 m. A stopped car **on the line
//! at s = 2850 m** gives a flag-free onset at 2546.4 m, the middle of that interval
//! (the cap of Amendment 4 lowers the speed during the Outward by a few m/s, so the real
//! onset distance is a little shorter; the interval is 127 m long, so the margin is
//! about 50 m either way). The hazard is outside gate T's horizon at the initiation
//! (the outward path plus its probe ends near 2604 m). "Inside the Outward interval" is
//! read in time: the onset of Avoidance falls inside the Outward, because a stopped
//! car whose station lies inside the 127 m Outward interval would trigger Avoidance
//! long before the initiation (the onset distance is about 300 m).
//!
//! Fixture 4: the Avoidance request must begin during the Hold, which starts at about
//! 2599 m and lasts at least until the passer is alongside (earlier than `s_dead` only
//! if the passer passes; the deadline Return is at 3009.5 m). A stopped car **in the
//! lane of the chosen (Right) side, at `dt_from_line_m = -0.4`, at s = 3000 m** gives a
//! flag-free onset at 2672.2 m (with the Hold speed lowered by the cap, about 2700 m),
//! 70 m to 100 m into the Hold. Like the v3 fixture 4 (a hazard in the left lane) the
//! hazard is placed in the lane the hold uses; unlike v3 it is on the side the
//! deterministic side rule actually picked.
//!
//! # Common setup (the v1 setup, `spec.rs`, except where stated here)
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, vehicle `gt_proto_a`, the default
//!   World (aero wake on, traffic avoidance on). 240 Hz physics, 60 Hz decision and
//!   telemetry. `Rng::from_seed(race_seed)`, one `driver_rng` per car in spawn order;
//!   no seed is ever retried. Every DriverModel is `DriverModel::balanced()` except the
//!   three ability values of the car and `error_rate = 0`.
//! - **Flag-free warm-up.** All cars are driven from rest by their own Drivers. The
//!   authority (timing and `BlueFlagAuthority`) is computed on every tick, as in v1, but
//!   no signal is delivered to any Driver until the decision tick [`WARMUP_TICKS`]
//!   (25.0 s). From then on the signal is refreshed on every tick with
//!   `valid_tick == tick`, with the production authority values (approach 300 m,
//!   retention 400 m, release clearance 20 m, max progress 100 m). The first delivered
//!   tick is the "issue" tick of the fixture: the stop conditions and the monitors run
//!   from there, and the `after_issue_ticks` of a fault counts from it.
//! - **Delivery precondition** (checked at tick [`WARMUP_TICKS`] by the runner and part
//!   of every predicate): the flagged passer is behind the yielder by
//!   [`DELIVERY_GAP_MIN_M`] to [`DELIVERY_GAP_MAX_M`] (station difference) and both
//!   speeds are at least [`DELIVERY_SPEED_MIN_MPS`].
//! - Every fixture starts mid-race as in v1 (`start_laps` credit, every timing epoch
//!   started): a passer with one lap more than the yielder is the registered lapping
//!   situation.
//! - Total simulated time per fixture: [`TOTAL_S`] (25 s warm-up plus 65 s), within the
//!   120 s limit.
//!
//! # Stop conditions and expected named outcomes
//!
//! As `spec.rs` (v1), `spec_v2.rs` and `spec_v3.rs`, with the stop window of item 1
//! above: the stop conditions (contact involving the yielder or any passer, recovery or
//! teleport, a monitor violation including a wheel or reference projection that does not
//! converge and a wheel outside the limits) apply from the first tick on which the
//! yielder is in Outward up to the conclusion of its episode. A non-finite state of any
//! car stops the run at any tick. Outside the window every monitor count is recorded
//! and reported but does not stop the run and does not by itself decide a verdict.
//! Wheel-projection non-convergence outside the window is the separate flag-free
//! hairpin finding tracked in TODO.md, not part of B2. The named outcomes are the v1,
//! v2 and v3 ones (`CompletedEpisode`, `Deferral(r)`, `AvoidanceInterruption`,
//! `AvoidanceDuringHold`, `BlockedReturn`, `StaleSignal`, `TwoPassers`, `SfWrap`,
//! `RepeatBitwise`, `HeadBitwise(d)`). `Deferral(r)` counts the reason's ticks whether
//! it was a state or a note. `PasserNotClosing` and `LowSpeed` may be counted by any
//! fixture and are reported, but only the outcome registered here decides a verdict.
//!
//! # Scenario layout (Aoyama)
//!
//! Warm-up from rest takes about 750 m of travel. The yielder is meant to be on the
//! long straight at 2250 m to 3200 m at the end of the warm-up, followed by the hairpin
//! at about 3300 m; a constant offset is feasible roughly from 2250 m to 3450 m.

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

/// A v4 fixture: the v1 fixture structure plus the warm-up.
#[derive(Clone, Copy, Debug)]
pub struct FixtureV4 {
    pub base: Fixture,
    /// Decision tick of the first signal delivery.
    pub delivery_tick: u64,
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

const fn fixture(
    number: u32,
    name: &'static str,
    race_seed: u64,
    cars: &'static [CarSpec],
    fault: Fault,
    expect: Expect,
    deliver_flags: bool,
) -> FixtureV4 {
    FixtureV4 {
        base: Fixture {
            number,
            name,
            race_seed,
            duration_s: TOTAL_S,
            cars,
            deliver_flags,
            fault,
            expect,
        },
        delivery_tick: WARMUP_TICKS,
    }
}

// Start stations (m past the start/finish line) from flag-free calibration. At the end
// of the warm-up (25.0 s) each layout was measured as follows (flag-free, no signal):
//
// - LAPPING (and 2, 3, 4, 5, 7, 9, 10, 11): yielder at s = 2431 m (v = 46.8 m/s) on the
//   long straight, passer 56.4 m behind (v = 47.8 m/s).
// - CORNER (6): yielder at s = 3281 m in the hairpin braking zone (v = 18.9 m/s),
//   passer 57.6 m behind (v = 45.5 m/s): a large closing speed where gate G cannot hold
//   a constant offset.
// - WRAP (8), v3 (v2 had passer 3030 m, yielder 3150 m, which gave a yielder at 3726 m with
//   35.5 m/s and a passer 51.5 m behind at 33.5 m/s, i.e. 2.03 m/s slower): yielder at
//   s = 3929.3 m (v = 44.1 m/s), passer 52.6 m behind (v = 45.0 m/s, closing +0.96 m/s),
//   209.8 m before the start/finish line.
// The obstacle layouts were measured with the obstacles present; they do not change the
// state at 25 s (the obstacles are at least 419 m ahead, 100 m or more beyond the
// Avoidance onset distance of about 300 m). Checked flag-free before this file was
// committed: with the fixture 3 hazard (2850 m, dt 0) and with the fixture 4 hazard
// (3000 m, dt -0.4) the state at decision tick 1500 is passer s = 2374.0 m, v = 47.81
// m/s and yielder s = 2430.1 m, v = 46.76 m/s, the same as without any hazard.
const LAPPING: [CarSpec; 2] = [passer("passer", 1570.0), yielder(1660.0)];

// 2. A stopped car in the left (hold) lane 580 m ahead of the yielder's delivery
// position, 110 m ahead of the corner entry where the first realistic closing occurs.
const OCCUPIED_LANE: [CarSpec; 3] = [
    passer("passer", 1570.0),
    yielder(1660.0),
    obstacle("blocker_left", 3010.0, 3.2),
];

// 3. v4 (v3: s = 3180 m, whose Avoidance onset at 2832 m fell in the Hold). A stopped car on
// the yielder's own line at s = 2850 m: the flag-free Avoidance onset is at 2546.4 m, the
// middle of the v3-observed Outward interval (2471.5 m to 2598.9 m), so Avoidance
// runs while the yielder is moving out.
const AVOIDANCE_OUTWARD: [CarSpec; 3] = [
    passer("passer", 1570.0),
    yielder(1660.0),
    obstacle("hazard_on_line", 2850.0, 0.0),
];

// 4. v4 (v3: left lane, dt = +3.2 m, s = 3250 m, while the side rule picked Right). A
// stopped car in the lane of the v3-observed chosen side (Right: the reference line
// shifted by about -0.4 m) at s = 3000 m: the flag-free Avoidance onset is at 2672.2 m,
// 73 m into the v3-observed Hold (which starts at 2598.9 m), so Avoidance runs during
// the Hold.
const HAZARD_IN_HOLD: [CarSpec; 3] = [
    passer("passer", 1570.0),
    yielder(1660.0),
    obstacle("hazard_in_hold_lane", 3000.0, -0.4),
];

// 6. The yielder is in the hairpin braking zone at delivery, the passer arrives at
// 45 m/s: gate G fails at yielder speeds there.
const CORNER: [CarSpec; 2] = [passer("passer", 2160.0), yielder(2300.0)];

// 7. Two lapping candidates: the nearest (56 m) is the one to be flagged first, the other
// is 149 m behind.
const TWO_PASSERS: [CarSpec; 3] = [
    passer("passer_near", 1570.0),
    yielder(1660.0),
    passer("passer_far", 1500.0),
];

// 8. The episode crosses the start/finish line (about 210 m before it at delivery).
const WRAP: [CarSpec; 2] = [passer("passer", 3225.0), yielder(3280.0)];

pub const FIXTURES_V4: [FixtureV4; 11] = [
    fixture(
        1,
        "ordinary_two_car_lapping",
        0xB2_1001,
        &LAPPING,
        Fault::None,
        Expect::CompletedEpisode,
        true,
    ),
    fixture(
        2,
        "occupied_yield_lane",
        0xB2_1002,
        &OCCUPIED_LANE,
        Fault::None,
        Expect::Deferral("Blocked"),
        true,
    ),
    fixture(
        3,
        "speed_only_avoidance_during_outward",
        0xB2_1003,
        &AVOIDANCE_OUTWARD,
        Fault::None,
        Expect::AvoidanceInterruption,
        true,
    ),
    fixture(
        4,
        "lateral_hazard_during_hold",
        0xB2_1004,
        &HAZARD_IN_HOLD,
        Fault::None,
        Expect::AvoidanceDuringHold,
        true,
    ),
    fixture(
        5,
        "blocked_return",
        0xB2_1005,
        &LAPPING,
        Fault::KeepFlag { ticks: 480 },
        Expect::BlockedReturn,
        true,
    ),
    fixture(
        6,
        "unsuitable_geometry",
        0xB2_1006,
        &CORNER,
        Fault::None,
        Expect::Deferral("Geometry"),
        true,
    ),
    fixture(
        7,
        "two_candidate_passers",
        0xB2_1007,
        &TWO_PASSERS,
        Fault::None,
        Expect::TwoPassers,
        true,
    ),
    fixture(
        8,
        "start_finish_wrap",
        0xB2_1008,
        &WRAP,
        Fault::None,
        Expect::SfWrap,
        true,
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
        true,
    ),
    fixture(
        10,
        "repeated_run_bitwise",
        0xB2_1001,
        &LAPPING,
        Fault::None,
        Expect::RepeatBitwise,
        true,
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
        false,
    ),
];
