//! Preregistered scenario fixtures for the TASK-4-8 B2 hybrid yielding contract
//! (`docs/phase-4-blue-flag-b2-hybrid.md`, "Scenario fixtures").
//!
//! COMMITTED BEFORE ANY CLOSED-LOOP YIELDING RUN. After the first run of the B2 state
//! machine on these fixtures, no seed, position, skill value, release rule, duration,
//! fault window or expected outcome in this file may change. A fixture that fails
//! keeps its evidence (`target/blue-flag-b2-fixtures/`) and is reported as failed.
//!
//! # Common setup
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, vehicle `gt_proto_a`, the default
//!   World (aero wake on, traffic avoidance on). 240 Hz physics, 60 Hz decision and
//!   telemetry. Each fixture runs at most [`MAX_DURATION_S`] simulated seconds.
//! - `Rng::from_seed(race_seed)`, one `driver_rng` per car in spawn order; no seed is
//!   ever retried. Every DriverModel is `DriverModel::balanced()` except the three
//!   ability values in `skill` (pace, braking, cornering) and `error_rate = 0`.
//! - Cars start at rest, on the reference line (`dt_from_line_m == 0`), at the given
//!   distance `s_from_sf_m` past the start/finish line (negative is behind it).
//! - Authority clock: the World's `sim_tick` is the authority tick; flags are refreshed
//!   with `valid_tick == tick` on every tick, with the production authority values
//!   (approach 300 m, retention 400 m, release clearance 20 m, max progress 100 m).
//! - Every fixture starts mid-race: the wiring credits each car with `start_laps`
//!   laps and treats every timing epoch as started. A passer with one lap more than
//!   the yielder, 60 m behind it, is the registered lapping situation. (A lap of
//!   Aoyama takes about 100 s, so a lap-based pass cannot be reached inside the
//!   120 s limit otherwise.)
//! - Why the abilities differ and no car is held: in a flag-free calibration run (no
//!   yielding behaviour involved) a passer with abilities (1, 1, 1) following a
//!   yielder with (0, 0, 0) from 60 m closes to about 50 m in 14 s and never passes,
//!   because Phase 4 has no overtaking AI. The pass has to come from the yielder
//!   leaving the line, which is what B2 specifies.
//!
//! # Stop conditions
//!
//! From the tick the authority issues the flag to the yielder through the conclusion
//! of the episode (the yielder is Idle with the cap released after a completed
//! episode), a run stops, and the fixture FAILS, on: contact involving the yielder or
//! any passer with any car; a recovery (`recovered_steps` grows) or teleport
//! (`LapCrossing::Suspect`); a monitor violation (a non-converged reference or
//! wheel-contact projection `|g| > 1e-9`, a wheel outside the track limits). A
//! non-finite state stops a run at any tick.
//!
//! # Expected named outcomes (the predicate of each fixture)
//!
//! All predicates also require: no stop condition and no authority error.
//! - `CompletedEpisode`: the yielder started at least one episode and completed at
//!   least one (it returned to Idle through the checked Return).
//! - `Deferral(r)`: the yielder's counter of reason `r` is at least 1.
//! - `AvoidanceInterruption`: at least one interruption by Avoidance and one
//!   replacement path installed.
//! - `AvoidanceDuringHold`: the yielder is in Hold with the note `AvoidanceActive`
//!   for at least one tick.
//! - `BlockedReturn`: the yielder is in Hold with the note `ReturnBlocked` for at least
//!   30 ticks while the passer is physically at least 30 m ahead of it, and the
//!   episode is then completed.
//! - `StaleSignal`: the `Stale` counter is at least 1 and at least one episode was
//!   missed (the stale episode is never resumed).
//! - `TwoPassers`: the passer latched at the first Outward is the passer the authority
//!   flagged first (the nearest), and an episode completed.
//! - `SfWrap`: an episode completed and the yielder's `s` wrapped through the
//!   start/finish line between the first Outward and the conclusion.
//! - `RepeatBitwise`: two runs of the fixture have the same trace digest, tick count and
//!   final yielder status, and the run issues a flag.
//! - `HeadBitwise(d)`: the flag-free trace digest equals `d`, the digest recorded at the
//!   commit before the B2 state machine (the parent of "feat: implement blue flag
//!   B2 yielding state machine").

pub const MAX_DURATION_S: f64 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Passer,
    Yielder,
    Obstacle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// Driven by its Driver from the first tick.
    Free,
    /// Held stationary for the whole run (a stopped car).
    Forever,
    /// Held stationary until this decision tick.
    UntilTick(u64),
}

#[derive(Clone, Copy, Debug)]
pub struct CarSpec {
    pub name: &'static str,
    pub role: Role,
    /// Spawn station relative to the start/finish line [m].
    pub s_from_sf_m: f64,
    /// Spawn lateral offset from the reference line [m].
    pub dt_from_line_m: f64,
    /// `(pace, braking_skill, cornering_skill)` of the DriverModel.
    pub skill: (f64, f64, f64),
    /// Laps the wiring credits the car with at the start.
    pub start_laps: u32,
    pub hold: Hold,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    None,
    /// The wiring stops refreshing the signal for the yielder for `ticks` ticks,
    /// starting `after_issue_ticks` after the issue (the World keeps the last
    /// refresh, so the Driver sees an expired signal).
    SkipRefresh {
        after_issue_ticks: u64,
        ticks: u64,
    },
    /// The wiring keeps delivering the last signal for `ticks` ticks after the
    /// authority has released it (a late release).
    KeepFlag {
        ticks: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Expect {
    CompletedEpisode,
    Deferral(&'static str),
    AvoidanceInterruption,
    AvoidanceDuringHold,
    BlockedReturn,
    StaleSignal,
    TwoPassers,
    SfWrap,
    RepeatBitwise,
    HeadBitwise(u64),
}

#[derive(Clone, Copy, Debug)]
pub struct Fixture {
    pub number: u32,
    pub name: &'static str,
    pub race_seed: u64,
    pub duration_s: f64,
    pub cars: &'static [CarSpec],
    /// `false` runs the authority but delivers no signal (the flag-free baseline).
    pub deliver_flags: bool,
    pub fault: Fault,
    pub expect: Expect,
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

/// Aoyama track length [m] (used only to place cars before the start/finish line).
const LENGTH: f64 = 4139.087092919379;

// Station 360 is on the long straight (about 350 m to 900 m); the reference line runs at
// t = -6.5 m there, so the only candidate side is the left (+t).
const LAPPING: [CarSpec; 2] = [passer("passer", 300.0), yielder(360.0)];

// 2. A stopped car in the left lane (the only yield lane) 200 m ahead of the yielder.
const OCCUPIED_LANE: [CarSpec; 3] = [
    passer("passer", 300.0),
    yielder(360.0),
    obstacle("blocker_left", 560.0, 3.2),
];

// 3. A stopped car on the yielder's own line 280 m ahead: Avoidance runs while the
// yielder is moving out.
const AVOIDANCE_OUTWARD: [CarSpec; 3] = [
    passer("passer", 300.0),
    yielder(360.0),
    obstacle("hazard_on_line", 640.0, 0.0),
];

// 4. A stopped car in the left (hold) lane 490 m ahead: Avoidance runs during the hold.
const HAZARD_IN_HOLD: [CarSpec; 3] = [
    passer("passer", 300.0),
    yielder(360.0),
    obstacle("hazard_in_hold_lane", 850.0, 3.2),
];

// 6. Start inside the first corner (s = 20, line curvature about 0.0065): gate G fails
// at yielder speeds there.
const CORNER: [CarSpec; 2] = [passer("passer", -40.0), yielder(20.0)];

// 7. Two lapping candidates: the nearest (60 m) is the one to be flagged first.
const TWO_PASSERS: [CarSpec; 3] = [
    passer("passer_near", 300.0),
    yielder(360.0),
    passer("passer_far", 230.0),
];

// 8. The episode crosses the start/finish line (the yielder starts 89 m before it).
const WRAP: [CarSpec; 2] = [passer("passer", 3990.0 - LENGTH), yielder(4050.0 - LENGTH)];

pub const FIXTURES: [Fixture; 11] = [
    Fixture {
        number: 1,
        name: "ordinary_two_car_lapping",
        race_seed: 0xB2_0001,
        duration_s: 60.0,
        cars: &LAPPING,
        deliver_flags: true,
        fault: Fault::None,
        expect: Expect::CompletedEpisode,
    },
    Fixture {
        number: 2,
        name: "occupied_yield_lane",
        race_seed: 0xB2_0002,
        duration_s: 60.0,
        cars: &OCCUPIED_LANE,
        deliver_flags: true,
        fault: Fault::None,
        expect: Expect::Deferral("Blocked"),
    },
    Fixture {
        number: 3,
        name: "speed_only_avoidance_during_outward",
        race_seed: 0xB2_0003,
        duration_s: 60.0,
        cars: &AVOIDANCE_OUTWARD,
        deliver_flags: true,
        fault: Fault::None,
        expect: Expect::AvoidanceInterruption,
    },
    Fixture {
        number: 4,
        name: "lateral_hazard_during_hold",
        race_seed: 0xB2_0004,
        duration_s: 60.0,
        cars: &HAZARD_IN_HOLD,
        deliver_flags: true,
        fault: Fault::None,
        expect: Expect::AvoidanceDuringHold,
    },
    Fixture {
        number: 5,
        name: "blocked_return",
        race_seed: 0xB2_0005,
        duration_s: 60.0,
        cars: &LAPPING,
        deliver_flags: true,
        // The authority's release (passer 20 m ahead) is delivered 480 ticks late.
        fault: Fault::KeepFlag { ticks: 480 },
        expect: Expect::BlockedReturn,
    },
    Fixture {
        number: 6,
        name: "unsuitable_geometry",
        race_seed: 0xB2_0006,
        duration_s: 60.0,
        cars: &CORNER,
        deliver_flags: true,
        fault: Fault::None,
        expect: Expect::Deferral("Geometry"),
    },
    Fixture {
        number: 7,
        name: "two_candidate_passers",
        race_seed: 0xB2_0007,
        duration_s: 60.0,
        cars: &TWO_PASSERS,
        deliver_flags: true,
        fault: Fault::None,
        expect: Expect::TwoPassers,
    },
    Fixture {
        number: 8,
        name: "start_finish_wrap",
        race_seed: 0xB2_0008,
        duration_s: 60.0,
        cars: &WRAP,
        deliver_flags: true,
        fault: Fault::None,
        expect: Expect::SfWrap,
    },
    Fixture {
        number: 9,
        name: "stale_or_replaced_signal",
        race_seed: 0xB2_0009,
        duration_s: 60.0,
        cars: &LAPPING,
        deliver_flags: true,
        // Refreshes stop 5 ticks after the issue for 30 ticks, inside the 15 tick
        // perception delay; the identity cannot be resumed afterwards.
        fault: Fault::SkipRefresh {
            after_issue_ticks: 5,
            ticks: 30,
        },
        expect: Expect::StaleSignal,
    },
    Fixture {
        number: 10,
        name: "repeated_run_bitwise",
        race_seed: 0xB2_0001,
        duration_s: 60.0,
        cars: &LAPPING,
        deliver_flags: true,
        fault: Fault::None,
        expect: Expect::RepeatBitwise,
    },
    Fixture {
        number: 11,
        name: "flag_free_baseline_bitwise",
        race_seed: 0xB2_0001,
        duration_s: 60.0,
        cars: &LAPPING,
        deliver_flags: false,
        fault: Fault::None,
        // Recorded at 03b6504 (the commit before the B2 state machine) with the same
        // flag-free runner: the FNV-1a digest of every tick of both cars' full state.
        // Re-frozen for Phase 5 Amendment 1 (docs/phase-5-p5-1b-results.md): the
        // following car now reaches Setup; the previous value was 0x2ac1702d75660de0. Re-frozen for
        // Phase 5 Amendment 2 (docs/phase-5-p5-1c-results.md); the P5-1b value was 0x9771ab0abc5c0b6f.
        // Re-frozen for Phase 5 Amendment 3 (docs/phase-5-p5-1d-results.md); the P5-1c value was
        // 0x75ec373f12de3e49 (this scenario again equals the pre-Phase-5 trace).
        // Re-frozen for Phase 5 Amendment 6 (docs/phase-5-p5-1g-results.md); the P5-1f value was
        // 0x2ac1702d75660de0 (this scenario equalled the pre-Phase-5 trace until then).
        // Re-frozen for Phase 5 Amendment 7 (docs/phase-5-amendment-7-results.md): no Engagement
        // against a lapped opponent; the P5-1g value was 0x10c4e88dc751d065 (the flag-free
        // trace again equals the pre-Phase-5 one).
        expect: // Re-frozen for the lateral controller redesign Amendment 2
        // (docs/lateral-controller-redesign-results.md); the previous value was 0x2ac1702d75660de0.
        // Re-frozen for the F-1 lead-deceleration and Commit span fixes (docs/lateral-controller-redesign-results.md);
        // the previous value was 0x4caa2075d3846eff. Re-frozen for Phase 5 Amendment 9 (safe distance);
        // the previous value was 0xc811ae8b0fea1f14.
        Expect::HeadBitwise(0x25db7823282a3dae),
    },
];
