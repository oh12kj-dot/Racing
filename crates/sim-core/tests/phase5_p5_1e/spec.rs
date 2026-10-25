//! Preregistered unscripted two-car fixture P5-1e of Phase 5
//! (`docs/phase-5-engagement.md`, "Amendment 4", item 2; ADR-0009).
//!
//! COMMITTED BEFORE THE FIXTURE RUNNER EXISTS AND BEFORE ANY RUN OF IT. After the first
//! run, no seed, position, ability value, duration, tolerance or predicate in this file may
//! change. A failing fixture keeps its evidence (`target/phase5-p5-1e/`) and is reported as
//! failed; nothing is tuned afterwards.
//!
//! # What is tested
//!
//! Amendment 4 replaces the Planner's Following term **in Setup only** by
//! `v_target = min(v_free, f1_kinematic_v_cap, v_hold)`, with `v_hold = v_lead + 0.6
//! (gap - g_setup)` only when `gap <= g_setup + 5 m` (otherwise no bound). The attacker
//! therefore drives at its own pace (bounded by the F-1 kinematic cap and the other caps)
//! until it is within 5 m of `g_setup`, instead of being slowed by the Following law and
//! the proportional throttle that reopened the gap on every straight in P5-1b to P5-1d.
//! The 0.30 s time-gap cap of Amendment 2 is superseded; outside Setup Following is
//! unchanged. The setup, definitions and predicates below are those of P5-1d
//! (Amendment 3 item 5), unchanged: this fixture checks that a faster attacker following a
//! slower lead, with no scripted event, stays in Setup through a corner, reaches the Setup
//! gap and arrives at the next straight's start closer than the normal target, in the
//! slipstream, without contact.
//!
//! # Common setup (identical to P5-1b, P5-1c and P5-1d)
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
//! - The section of a tick is read from the reference speed profile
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
//!   Setup.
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
//! No run of this fixture, and no run of the Amendment 4 behaviour, was made before this
//! commit. What was known is the P5-1d result (`docs/phase-5-p5-1d-results.md`: 5 Setup
//! phases, 1413 Setup ticks, 9 in a corner, the gap grew in every phase, minimum Setup gap
//! 20.05 m against `g_setup` 12.5 m) and the reachability diagnostic (4cc1db0: the
//! attacker is 5.6% faster in free air, a free-pace shadow closes at +2.2 m/s on
//! straights, wake on and off give the same gap traces). The setup and seed of P5-1d are
//! kept, `GAP_SLACK_M = 5.0` and `SETUP_GAP_TIME_S = 0.30` are unchanged, and no
//! predicate was added or relaxed. It is not known whether the Setup pace rule lets the
//! attacker reach `g_setup`; Amendment 4 item 3 says what follows if it does not.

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
/// Setup time gap [s] (Amendment 1; Amendment 4 keeps `g_setup`): `g_setup = MIN_GAP_M + SETUP_GAP_TIME_S * v`.
pub const SETUP_GAP_TIME_S: f64 = 0.30;
/// Slack on the Setup gap in P2 [m].
pub const GAP_SLACK_M: f64 = 5.0;
/// Scan step of the section test [m] (`STRAIGHT_STEP_M` of `engagement.rs`).
pub const PROFILE_STEP_M: f64 = 5.0;
/// Decrease of the profile over the step that marks a corner [m/s]
/// (`BRAKE_DROP_EPS_MPS` of `engagement.rs`).
pub const PROFILE_DROP_EPS_MPS: f64 = 1.0e-6;
