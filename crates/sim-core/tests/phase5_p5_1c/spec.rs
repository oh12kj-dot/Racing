//! Preregistered unscripted two-car fixture P5-1c of Phase 5
//! (`docs/phase-5-engagement.md`, "Amendment 2", item 4; ADR-0009).
//!
//! COMMITTED BEFORE THE FIXTURE RUNNER EXISTS AND BEFORE ANY RUN OF IT. After the first
//! run, no seed, position, ability value, duration, tolerance or predicate in this file may
//! change. A failing fixture keeps its evidence (`target/phase5-p5-1c/`) and is reported as
//! failed; nothing is tuned afterwards.
//!
//! # What is tested
//!
//! Amendment 2 replaced two parts of the P5-1b behaviour. (1) While the attacker is in
//! Setup, in any section of the track, the Following target gap time is
//! `min(normal, 0.30 s)` (the `MIN_GAP_M` floor stays); the cap ends only when Setup is
//! left. (2) The Assess closing is the attacker's own held-up deficit: the mean, over the
//! last 5 s of Following, of `max(0, v_target_free - v_target_used)` of its Planner (the
//! target without the Following term against the actual target). The slipstream benefit is
//! still evaluated at `g_setup`, and `margin_commit` is unchanged. This fixture checks that
//! a faster attacker following a slower lead, with no scripted event, reaches Setup, closes
//! up to the Setup gap from the preceding corner into the straight, and sits in the
//! slipstream, without contact.
//!
//! # Common setup (identical to P5-1b, `phase5_p5_1b/spec.rs`)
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
//! - A tick has **section** `straight` when the attacker's latest gain estimate has
//!   `straight_m > 0` (the reference speed profile does not decrease at its station), and
//!   `corner` when `straight_m == 0` (the profile is decreasing there: braking zone and the
//!   corner up to the point where the profile stops decreasing).
//! - A **straight start** is a tick with section `straight` whose predecessor tick had a
//!   gain estimate with section `corner` (both ticks have an estimate, i.e. the attacker
//!   has a belief). The **straight of a Setup phase** is the straight whose start is the
//!   latest straight start at or before the first tick of that Setup phase; a Setup phase
//!   is entered only on a straight, so it exists whenever the attacker had a belief at that
//!   straight start.
//!
//! # Predicates (all must hold; the fixture PASSES only if they do)
//!
//! - **P1 `SetupEntered`.** The attacker's belief is in `Setup` on at least one tick.
//! - **P2 `ReachesSetupGap`.** On at least one Setup tick (any section),
//!   `gap <= g_setup + GAP_SLACK_M`.
//! - **P3 `StraightStartBelowNormal`.** For at least one Setup phase, at the straight start
//!   of its straight, `gap < normal_target` (both evaluated at that tick).
//! - **P4 `InSlipstream`.** The attacker's wake `cd_mult` (`World::aero_wake`) is below 1.0
//!   on at least one Setup tick.
//! - **P5 `NoContact`.** At no tick do the oriented bounding boxes of any two cars overlap,
//!   and no state is non-finite.
//! - **P6 `Repeatable`.** A second run gives the same trace digest.
//!
//! P2 to P5 are evaluated even when P1 fails (they then fail for lack of a Setup tick,
//! except P5), but a failed P1 fails the fixture.
//!
//! # Evidence recorded (not predicates)
//!
//! The phase timeline of the attacker (tick, phase, opponent, gain, closing, wake factor,
//! benefit, straight length and time); for every Setup phase the first and last tick, the
//! section at entry, the gap, the normal target, `g_setup`, the speeds and the section at
//! several ticks; the minimum `gap` over the Setup ticks and per section; the first tick at
//! which each of P2 and P3 held; `cd_mult` averaged over the Setup ticks and over the
//! Assess ticks in Following; the closing (the held-up deficit mean) at Setup entry; the
//! attacker's engagement counters at the end; the speeds and stations of both cars at the
//! phase changes.
//!
//! # Pre-registration note (facts known before this commit)
//!
//! No run of this fixture, and no run of the Amendment 2 behaviour, was made before this
//! commit. What was known is the P5-1b result (`docs/phase-5-p5-1b-results.md`): in the same
//! setup the attacker entered Setup 7 times, the centre gap stayed 20 m to 42 m while the
//! Following target gap was 19 m to 36 m, so the cap could not act. The choices that the
//! Amendment leaves open were fixed here from that text and not from any outcome: the setup
//! and seed of P5-1b are kept, `GAP_SLACK_M = 5.0` and `SETUP_GAP_TIME_S = 0.30` are the
//! Amendment's numbers, and "the next straight's start" is read as the start of the straight
//! on which the Setup phase was entered (Setup is entered only where the profile does not
//! decrease, so the preceding corner is the part of the lap before that straight start).
//! It is not known whether the held-up deficit is positive for this pace pair, so the
//! fixture may fail on P1.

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
