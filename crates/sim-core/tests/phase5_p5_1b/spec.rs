//! Preregistered unscripted two-car fixture P5-1b of Phase 5
//! (`docs/phase-5-engagement.md`, "Amendment 1", item 4; ADR-0009).
//!
//! COMMITTED BEFORE THE FIXTURE RUNNER EXISTS AND BEFORE ANY RUN OF IT. After the first
//! run, no seed, position, ability value, duration, tolerance or predicate in this file may
//! change. A failing fixture keeps its evidence (`target/phase5-p5-1b/`) and is reported as
//! failed; nothing is tuned afterwards.
//!
//! # What is tested
//!
//! Amendment 1 replaced the Assess closing term by a *potential* closing speed (the ego's
//! own speed profile, including its `pace` ability, minus the perceived lead speed, averaged
//! over the next straight and floored at zero per sample), evaluated the slipstream benefit
//! at the Setup gap `g_setup = MIN_GAP_M + 0.30 s * v` (centre gap), and made the Following
//! target gap `min(normal target, g_setup)` while in Setup on a straight. This fixture
//! checks that this works without any scripted event: a faster attacker following a slower
//! lead on its own must reach Setup, close up inside the normal Following gap while on the
//! straight, and sit in the slipstream, without contact.
//!
//! # Common setup
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, vehicle `gt_proto_a`, the default World
//!   (aero wake on, traffic avoidance on). 240 Hz physics, 60 Hz decisions. The run lasts
//!   [`DURATION_S`] simulated seconds.
//! - `Rng::from_seed(RACE_SEED)`, one `driver_rng` per car in spawn order. No seed is ever
//!   retried. Every `DriverModel` is `DriverModel::balanced()` except the values below (and
//!   `error_rate = 0`). The abilities are those of the P5-1 fixture (`phase5_p5_1/spec.rs`):
//!   the lead has `pace` 0, the attacker `pace` 1; `braking_skill` and `cornering_skill` are
//!   1 for both; the attacker has `aggression` 1 and `overtaking_skill` 1, the lead 0.5 each.
//! - Cars start at rest on the reference line at `s_from_sf_m` past the start/finish line,
//!   the lead 8 m ahead of the attacker, as in P5-1.
//! - **No scripted event.** No Driver is overridden, no control is injected, no World lateral
//!   offset target is set (the lead runs on the reference line; P5-1 offset it by 2 m to make
//!   the alignment of its Setup measurable, which is not the subject here).
//!
//! # Definitions (true track coordinates, evaluated after every decision tick)
//!
//! - `gap` = the true centre-to-centre gap `signed_delta_s(attacker.s, lead.s)` [m].
//! - `v` = the attacker's perceived speed (`Driver::perceived().speed`), the speed the
//!   Planner uses.
//! - `normal_target` = `MIN_GAP_M + intent.target_gap * v` with `intent.target_gap` the
//!   attacker's Decision time gap (`Driver::intent().target_gap`), `MIN_GAP_M` =
//!   [`MIN_GAP_M`].
//! - `g_setup` = `MIN_GAP_M + SETUP_GAP_TIME_S * v`.
//! - A tick is a **Setup straight tick** when the attacker's belief is in `Setup` and its
//!   latest gain estimate has `straight_m > 0` (the reference speed profile is not
//!   decreasing at the attacker's station, so the next braking point is still ahead).
//!
//! # Predicates (all must hold; the fixture PASSES only if they do)
//!
//! - **P1 `SetupEntered`.** The attacker's belief is in `Setup` on at least one tick.
//! - **P2 `ClosesBelowNormal`.** On at least one Setup straight tick,
//!   `gap < normal_target`.
//! - **P3 `ReachesSetupGap`.** On at least one Setup straight tick,
//!   `gap <= g_setup + GAP_SLACK_M`.
//! - **P4 `InSlipstream`.** The attacker's wake `cd_mult` (`World::aero_wake`) is below 1.0
//!   on at least one Setup tick (it is never above 1.0, so this is equivalent to the mean
//!   over the Setup ticks being below 1.0).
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
//! benefit, straight length and time); the number of Setup phases and Setup ticks; the
//! minimum `gap` over the Setup straight ticks and the first tick at which each of P2 and P3
//! held; `cd_mult` averaged over the Setup ticks and over the Assess ticks in Following; the
//! attacker's engagement counters at the end; the speeds and stations of both cars at the
//! phase changes.
//!
//! # Pre-registration note (facts known before this commit)
//!
//! No run of this fixture, and no exploratory run of any unscripted two-car configuration
//! with the Amendment 1 behaviour, was made before this commit. What was known is the
//! pre-Amendment evidence of the P5-1 results (unscripted maximum Assess gain -18.7 m to
//! -29.1 m in ten configurations, no Setup entry in the TASK-4-9 races) and the Amendment's
//! reasoning. The choices that the Amendment leaves open were fixed here, from the P5-1
//! fixture and the Amendment text and not from any outcome: seed `0x5100_0002`, the lead on
//! the reference line, the start geometry of P5-1, `GAP_SLACK_M = 5.0` and
//! `SETUP_GAP_TIME_S = 0.30` (the Amendment's numbers), the tick-wise definition of "on a
//! straight" through the engagement estimate, and the true centre gap as the measure.
//! It is not known whether the attacker's potential gain is positive for this pace pair
//! (the potential closing is the difference of the two pace scales, about 0.08 of the
//! profile speed, against `gap + 4.72 m + margin_commit`); the fixture may fail on P1.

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
/// Amendment 1 Setup time gap [s]: `g_setup = MIN_GAP_M + SETUP_GAP_TIME_S * v`.
pub const SETUP_GAP_TIME_S: f64 = 0.30;
/// Slack on the Setup gap in P3 [m].
pub const GAP_SLACK_M: f64 = 5.0;
