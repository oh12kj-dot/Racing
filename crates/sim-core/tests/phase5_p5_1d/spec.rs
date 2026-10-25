//! Preregistered unscripted two-car fixture P5-1d of Phase 5
//! (`docs/phase-5-engagement.md`, "Amendment 3", item 5; ADR-0009).
//!
//! COMMITTED BEFORE THE FIXTURE RUNNER EXISTS AND BEFORE ANY RUN OF IT. After the first
//! run, no seed, position, ability value, duration, tolerance or predicate in this file may
//! change. A failing fixture keeps its evidence (`target/phase5-p5-1d/`) and is reported as
//! failed; nothing is tuned afterwards.
//!
//! # What is tested
//!
//! Amendment 3 changed what Assess and Setup evaluate. (1) The gain is evaluated for the
//! **target straight**: the next full straight that begins after the next braking point,
//! never the partly consumed current one. (2) At Setup entry the target straight is latched
//! by its start station; Setup persists through the braking zone and the corner and is
//! re-evaluated only at the latched straight's start (it stays when the gain for that
//! straight is positive, else returns to Assess); leaving the latched straight without a
//! Commit returns to Assess. (3) Abort, suppression and lost Following still end Setup
//! anywhere; the 1.0 s minimum dwell stays. (4) The Amendment 2 close-up (`min(normal,
//! 0.30 s)` gap time) therefore applies through the corner before the latched straight.
//! This fixture checks that a faster attacker following a slower lead, with no scripted
//! event, stays in Setup through a corner, closes up to the Setup gap and arrives at the
//! next straight's start closer than the normal target, in the slipstream, without contact.
//!
//! # Common setup (identical to P5-1b and P5-1c)
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, vehicle `gt_proto_a`, the default World
//!   (aero wake on, traffic avoidance on). 240 Hz physics, 60 Hz decisions. The run lasts
//!   [`DURATION_S`] simulated seconds.
//! - `Rng::from_seed(RACE_SEED)`, one `driver_rng` per car in spawn order. No seed is ever
//!   retried. Every `DriverModel` is `DriverModel::balanced()` except the values below (and
//!   `error_rate = 0`). The lead has `pace` 0, the attacker `pace` 1; `braking_skill` and
//!   `cornering_skill` are 1 for both; the attacker has `aggression` 1 and
//!   `overtaking_skill` 1, the lead 0.5 each.
//! - Cars start at rest on the reference line at `s_from_sf_m` past the start/finish line,
//!   the lead 8 m ahead of the attacker.
//! - **No scripted event.** No Driver is overridden, no control is injected, no World lateral
//!   offset target is set.
//!
//! # Definitions (true track coordinates, evaluated after every decision tick)
//!
//! - `gap` = the true centre-to-centre gap `signed_delta_s(attacker.s, lead.s)` [m].
//! - `v` = the attacker's perceived speed (`Driver::perceived().speed`).
//! - `normal_target` = `MIN_GAP_M + intent.target_gap * v` with `intent.target_gap` the
//!   attacker's Decision time gap (`Driver::intent().target_gap`).
//! - `g_setup` = `MIN_GAP_M + SETUP_GAP_TIME_S * v`.
//! - A **Setup tick** is a tick on which the attacker's belief is in `Setup`.
//! - Amendment 3 makes the gain estimate refer to the target straight, so the section of a
//!   tick is no longer read from the estimate. It is read from the reference speed profile
//!   (`World::racing_line().speed_profile()`, `v_at`) at the attacker's **true** station
//!   `s` on the tick: the section is `corner` when `v_at(s + PROFILE_STEP_M) <
//!   v_at(s) - PROFILE_DROP_EPS_MPS` (the profile is decreasing there: the braking zone and
//!   the corner up to the point where the profile stops decreasing), and `straight`
//!   otherwise. The step and tolerance are those of `engagement.rs` (`STRAIGHT_STEP_M`,
//!   `BRAKE_DROP_EPS_MPS`).
//! - A **straight start** is a tick with section `straight` whose predecessor tick (every
//!   tick of the run is evaluated) had section `corner`.
//! - A **latched straight start** is a straight start whose tick **and** whose predecessor
//!   tick are Setup ticks: the Setup phase arrived at the next straight's start still in
//!   Setup. (Under Amendment 3 the straight that a Setup phase waits for is the latched
//!   one, whose start comes after the corner; the P5-1c reading "the straight on which the
//!   phase was entered" no longer applies, because that straight is the partly consumed
//!   current one.)
//! - A Setup phase **contains corner ticks** when at least one of its Setup ticks has
//!   section `corner`.
//!
//! # Predicates (all must hold; the fixture PASSES only if they do)
//!
//! - **P1 `SetupEntered`.** The attacker's belief is in `Setup` on at least one tick.
//! - **P2 `ReachesSetupGap`.** On at least one Setup tick (any section),
//!   `gap <= g_setup + GAP_SLACK_M`.
//! - **P3 `StraightStartBelowNormal`.** At at least one latched straight start,
//!   `gap < normal_target` (both evaluated at that tick).
//! - **P4 `InSlipstream`.** The attacker's wake `cd_mult` (`World::aero_wake`) is below 1.0
//!   on at least one Setup tick.
//! - **P5 `NoContact`.** At no tick do the oriented bounding boxes of any two cars overlap,
//!   and no state is non-finite.
//! - **P6 `Repeatable`.** A second run gives the same trace digest.
//! - **P7 `SetupSpansCorner`.** At least one Setup phase contains corner ticks.
//!
//! P2 to P5 and P7 are evaluated even when P1 fails (they then fail for lack of a Setup
//! tick, except P5), but a failed P1 fails the fixture.
//!
//! # Evidence recorded (not predicates)
//!
//! The phase timeline of the attacker (tick, phase, opponent, gain, closing, wake factor,
//! benefit, target-straight length and time); for every Setup phase the first and last tick,
//! the section at entry, the gap, the normal target, `g_setup`, the speeds, the number of
//! straight and corner ticks, the gap trajectory every half second and the exit sample; the
//! minimum `gap` over the Setup ticks and per section; the first tick at which each of P2
//! and P3 held; `cd_mult` averaged over the Setup ticks and over the Assess ticks in
//! Following; the closing (the held-up deficit mean) at Setup entry; the attacker's
//! engagement counters at the end; the speeds and stations of both cars at the phase
//! changes.
//!
//! # Pre-registration note (facts known before this commit)
//!
//! No run of this fixture, and no run of the Amendment 3 behaviour, was made before this
//! commit. What was known is the P5-1c result (`docs/phase-5-p5-1c-results.md`): the
//! attacker entered Setup 7 times with 445 Setup ticks, all on a straight and none in a
//! corner; the gap grew in every phase and the minimum Setup gap was 20.46 m against a
//! normal target of 19.44 m and `g_setup` 12.7 m. The choices that Amendment 3 leaves open
//! were fixed here from that text and not from any outcome: the setup and seed of P5-1c are
//! kept, `GAP_SLACK_M = 5.0` and `SETUP_GAP_TIME_S = 0.30` are unchanged, and the section
//! and latched-straight-start definitions above are the reading of "the next straight's
//! start" for a latched target. It is not known whether the attacker can physically reach
//! `g_setup` behind this lead; Amendment 3 item 6 says what follows if it cannot.

pub const RACE_SEED: u64 = 0x5100_0002;
/// Simulated duration of the run [s].
pub const DURATION_S: f64 = 120.0;

/// Ability values of a car: `(pace, braking_skill, cornering_skill)`; the rest of the
/// `DriverModel` is `balanced()` with `error_rate = 0`, except where noted.
#[derive(Clone, Copy, Debug)]
pub struct CarSpec {
    pub name: &'static str,
    /// Spawn station relative to the start/finish line [m] (negative is behind it).
    pub s_from_sf_m: f64,
    pub skill: (f64, f64, f64),
    pub aggression: f64,
    pub overtaking_skill: f64,
}

/// The slower car ahead (`VehicleId(0)`): minimum pace, 8 m ahead of the attacker.
pub const LEAD: CarSpec = CarSpec {
    name: "lead",
    s_from_sf_m: -52.0,
    skill: (0.0, 1.0, 1.0),
    aggression: 0.5,
    overtaking_skill: 0.5,
};

/// The attacker (`VehicleId(1)`): maximum pace, aggression and overtaking skill.
pub const ATTACKER: CarSpec = CarSpec {
    name: "attacker",
    s_from_sf_m: -60.0,
    skill: (1.0, 1.0, 1.0),
    aggression: 1.0,
    overtaking_skill: 1.0,
};

/// `MIN_GAP_M` of `crates/sim-driver/src/decision.rs` [m].
pub const MIN_GAP_M: f64 = 6.0;
/// Amendment 2 Setup time gap [s]: `g_setup = MIN_GAP_M + SETUP_GAP_TIME_S * v`.
pub const SETUP_GAP_TIME_S: f64 = 0.30;
/// Slack on the Setup gap in P2 [m].
pub const GAP_SLACK_M: f64 = 5.0;
/// Scan step of the section test [m] (`STRAIGHT_STEP_M` of `engagement.rs`).
pub const PROFILE_STEP_M: f64 = 5.0;
/// Decrease of the profile over the step that marks a corner [m/s]
/// (`BRAKE_DROP_EPS_MPS` of `engagement.rs`).
pub const PROFILE_DROP_EPS_MPS: f64 = 1.0e-6;
