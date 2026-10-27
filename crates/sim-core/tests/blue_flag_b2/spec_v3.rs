//! Preregistered scenario fixtures v3 for the TASK-4-8 B2 hybrid yielding contract
//! (`docs/phase-4-blue-flag-b2-hybrid.md`, "Amendment 3", item 6).
//!
//! COMMITTED BEFORE ANY CLOSED-LOOP RUN WITH THE AMENDMENT 3 RULES. After the first run
//! of the Amendment 3 state machine on these fixtures, no seed, position, ability
//! value, warm-up, release rule, duration, fault window or expected outcome in this
//! file may change. A fixture that fails keeps its evidence
//! (`target/blue-flag-b2-fixtures-v3/`) and is reported as failed; v3 results are not
//! merged with v1 (`spec.rs`) or v2 (`spec_v2.rs`); both stay as they are.
//!
//! # Why v3
//!
//! v3 is v2 with exactly one change, as Amendment 3 item 6 prescribes: fixture 8
//! (`start_finish_wrap`) is re-placed so that its passer is not slower than the yielder
//! at delivery. In v2 the passer of fixture 8 was 2.03 m/s slower at delivery
//! (33.5 against 35.5 m/s, still accelerating behind a faster yielder), which the
//! Amendment 3 trigger (passer behind and not slower than ego by more than 0.5 m/s)
//! rejects by construction. Every other fixture (seeds, cars, start stations, abilities,
//! warm-up, delivery rule, durations, fault windows, expected outcomes, the flag-free
//! digest) is a verbatim copy of v2. The re-placement used flag-free calibration runs
//! only (no signal was delivered to any Driver; the closed-loop behaviour with a flag was
//! never run for this layout).
//!
//! The selection rule, stated here before the closed-loop run: keep the v2 seed and the
//! passer/yielder abilities, scan the start stations flag-free to the decision tick
//! 1500 (yielder starts between 3100 m and 3280 m, passer starts 40 m to 200 m behind
//! them, in steps of 5 m to 10 m), and take the layout nearest to the v2 delivery gap (51.5 m)
//! among those with a passer faster than the yielder by at least +0.5 m/s, a gap of
//! 40 m to 80 m, both speeds of at least 15 m/s, and the yielder at least 200 m before
//! the start/finish line (so that the episode can cross it). The rule was formulated
//! while reading the scans (the v2 placement 3030/3150 and every layout with a
//! yielder start of 3100 m to 3200 m had a passer that is slower or at most 0.33 m/s
//! faster);
//! no closed-loop run informed it. The measured layout is listed next to the `WRAP`
//! constant below.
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
//!   speeds are at least [`DELIVERY_SPEED_MIN_MPS`]. The start stations below were
//!   placed with flag-free calibration runs only (no signal delivered); the closed-loop
//!   behaviour with a flag was never run before this file was committed.
//! - Every fixture starts mid-race as in v1 (`start_laps` credit, every timing epoch
//!   started): a passer with one lap more than the yielder is the registered lapping
//!   situation.
//! - Total simulated time per fixture: [`TOTAL_S`] (25 s warm-up plus 65 s), within the
//!   120 s limit.
//!
//! # Stop conditions and expected named outcomes
//!
//! As `spec.rs` (v1) and `spec_v2.rs`, with the monitor window of Amendment 3 item 5: the
//! stop conditions (contact involving the yielder or any passer, recovery or teleport, a
//! monitor violation including a wheel or reference projection that does not converge
//! and a wheel outside the limits) apply from the first tick on which the yielder is in
//! Outward through the completion of its return (the tick it is Idle again with the cap
//! released). A non-finite state of any car stops the run at any tick. Outside the
//! window every monitor count is recorded and reported but does not stop the run and
//! does not by itself decide a verdict. Wheel-projection non-convergence outside the
//! window is the separate flag-free hairpin finding tracked in TODO.md, not part of
//! B2. The named outcomes are the v1 and v2 ones (`CompletedEpisode`, `Deferral(r)`,
//! `AvoidanceInterruption`, `AvoidanceDuringHold`, `BlockedReturn`, `StaleSignal`,
//! `TwoPassers`, `SfWrap`, `RepeatBitwise`, `HeadBitwise(d)`). `Deferral(r)` counts the
//! reason's ticks whether it was a state or a note. `PasserNotClosing` and `LowSpeed`
//! may be counted by any fixture and are reported, but only the outcome registered here
//! decides a verdict.
//!
//! # Scenario layout (Aoyama)
//!
//! Warm-up from rest takes about 750 m of travel. The yielder is meant to be on the
//! long straight at 2250 m to 3200 m (reference line at t = -6.0 m) at the end of the
//! warm-up, followed by the hairpin at about 3300 m; a constant left offset is
//! feasible roughly from 2250 m to 3450 m (the line leaves the left side of the track
//! there). The passer is fast in the corner entries and follows the yielder
//! otherwise; the first realistic closing happens in the corner entry at 2850 m to
//! 2950 m.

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

/// A v3 fixture: the v1 fixture structure plus the warm-up.
#[derive(Clone, Copy, Debug)]
pub struct FixtureV3 {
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
) -> FixtureV3 {
    FixtureV3 {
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
// state at 25 s (the obstacles are at least 580 m ahead).
const LAPPING: [CarSpec; 2] = [passer("passer", 1570.0), yielder(1660.0)];

// 2. A stopped car in the left (hold) lane 580 m ahead of the yielder's delivery
// position, 110 m ahead of the corner entry where the first realistic closing occurs.
const OCCUPIED_LANE: [CarSpec; 3] = [
    passer("passer", 1570.0),
    yielder(1660.0),
    obstacle("blocker_left", 3010.0, 3.2),
];

// 3. A stopped car on the yielder's own line, 280 m beyond the occupied-lane blocker's
// neighbourhood: Avoidance runs while the yielder is moving out.
const AVOIDANCE_OUTWARD: [CarSpec; 3] = [
    passer("passer", 1570.0),
    yielder(1660.0),
    obstacle("hazard_on_line", 3180.0, 0.0),
];

// 4. A stopped car in the left (hold) lane at the hairpin entry: Avoidance runs during
// the hold.
const HAZARD_IN_HOLD: [CarSpec; 3] = [
    passer("passer", 1570.0),
    yielder(1660.0),
    obstacle("hazard_in_hold_lane", 3250.0, 3.2),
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

pub const FIXTURES_V3: [FixtureV3; 11] = [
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
