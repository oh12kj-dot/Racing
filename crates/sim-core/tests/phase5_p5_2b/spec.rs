//! Preregistered unscripted two-car fixture P5-2b of Phase 5
//! (`docs/phase-5-engagement.md`, "P5-2 contract" with "P5-2 Amendment 1"; ADR-0009;
//! TESTING.md S-03).
//!
//! COMMITTED BEFORE THE FIXTURE RUNNER EXISTS, BEFORE THE P5-2 AMENDMENT 1 IMPLEMENTATION AND
//! BEFORE ANY RUN OF IT. After the first run, no seed, position, ability value, duration,
//! tolerance or predicate in this file may change. A failing fixture keeps its evidence
//! (`target/phase5-p5-2b/`) and is reported as failed; nothing is tuned afterwards. This is
//! the second attempt under the stop rule of the contract: P5-2a failed once
//! (`docs/phase-5-p5-2a-results.md`), so if P5-2b fails, Opus proposes a redesign before any
//! further amendment.
//!
//! The setup, seed, duration, car values and predicates are those of P5-2a, unchanged.
//!
//! # What is tested
//!
//! The P5-2 contract adds the attacker phases `Commit`, `Alongside` and `Resolve` (and the
//! `Aborted` branch) on a pass straight, after Pressure. Amendment 1 changes how the pull-out
//! is decided: the attacker pulls out late, from the tow (the measured centre gap is at most
//! `g_close + 5 m`), the gain condition uses the measured closing speed over the last 1 s
//! only (the slipstream benefit estimate is telemetry), gate T judges the latched lead with
//! the sum of the projected half lengths longitudinally and the sum of the projected half
//! widths plus `s_min` laterally (every other car keeps the standard gate T), and the abort
//! station is earlier by `d_drop = v (2 sum(hl) + 5 m) / (5 m/s)` with the abort lift
//! `v_lead - 5 m/s`. The pass is completed on the straight, before its braking point. There is no braking duel
//! and no defending. This fixture checks that a faster attacker following a slower lead,
//! with no scripted event, completes at least one pass through
//! Pressure -> Commit -> Alongside -> Resolve, that it is in the slipstream when it commits,
//! that its lateral motion stays inside the `LateralPath` limits, and that no pass attempt is
//! abandoned late or ends in contact. S-03 (TESTING.md) is "using the slipstream, a pass is
//! established through Assess -> Setup -> Commit; no instantaneous lateral move".
//!
//! # Common setup (identical to P5-1b to P5-2a)
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, vehicle `gt_proto_a`, the default World
//!   (aero wake on, traffic avoidance on). 240 Hz physics, 60 Hz decisions. The run lasts
//!   [`DURATION_S`] simulated seconds.
//! - `Rng::from_seed(RACE_SEED)`, one `driver_rng` per car in spawn order. No seed is ever
//!   retried. Every `DriverModel` is `DriverModel::balanced()` except the values below (and
//!   `error_rate = 0`). The lead has `pace` 0, the attacker `pace` 1; `braking_skill` and
//!   `cornering_skill` are 1 for both; the attacker has `aggression` 1 and
//!   `overtaking_skill` 1, the lead 0.5 each. (`risk_tolerance` and `racecraft` stay at the
//!   `balanced()` values, so `s_min` is the one of the balanced model.)
//! - Cars start at rest on the reference line at `s_from_sf_m` past the start/finish line,
//!   the lead 8 m ahead of the attacker.
//! - **No scripted event.** No Driver is overridden, no control is injected, no World lateral
//!   offset target is set.
//!
//! # Definitions (true track coordinates, evaluated after every decision tick)
//!
//! - `gap` = the true centre-to-centre gap `signed_delta_s(attacker.s, lead.s)` [m]; negative
//!   when the attacker is ahead of the lead.
//! - A **phase tick** is a tick on which the attacker's belief phase (`Driver::engagement()`)
//!   is the named phase. `Pressure` includes its `Setup` sub-state. The **phase sequence** of
//!   the run is the list of maximal runs of the belief phase.
//! - An **attempt** is a maximal sequence of consecutive belief phases from the first `Commit`
//!   tick until the belief leaves the pass phases (`Commit`, `Alongside`, `Resolve`,
//!   `Aborted`) or is dropped. A **completed pass** is an attempt that visited `Commit`,
//!   `Alongside` and `Resolve` in that order, ended with the belief dropped or back in
//!   `Assess` after the checked return completed (the attacker's engagement counter
//!   `passes_completed` increased), and at the tick it ended the attacker was ahead of the
//!   lead (`gap < 0`).
//! - `cd_mult` is the attacker's wake `cd_mult` (`World::aero_wake`).
//! - `heading_add` on a tick is `|atan(tan h + q') - h|` with `h` the reference trajectory's
//!   heading offset at the attacker's perceived station and `q'` the slope of the attacker's
//!   active `LateralPath` at that station (`Driver::plan().offset`); 0 without a path. It is
//!   evaluated on **every** tick of the run.
//!
//! # Predicates (all must hold; the fixture PASSES only if they do)
//!
//! - **P1 `PassCompleted`.** At least one completed pass (above), i.e. Pressure -> Commit ->
//!   Alongside -> Resolve with the lead changing by passing: after the pass the attacker is
//!   ahead of the lead.
//! - **P2 `SlipstreamAtCommit`.** `cd_mult < CD_MULT_COMMIT_MAX` on at least one tick whose
//!   belief phase is `Commit`.
//! - **P3 `LateralOnlyThroughPath`.** `heading_add <= HEADING_ADD_MAX_RAD` on every tick of
//!   the run, and the attacker's lateral target is only ever realised through the Planner's
//!   `LateralPath` (the Engagement owner issues offset targets only; the runner reports the
//!   largest per-tick change of the attacker's offset from the reference trajectory as
//!   evidence, which is not a predicate).
//! - **P4 `NoContact`.** At no tick do the oriented bounding boxes of the two cars overlap,
//!   and no state is non-finite.
//! - **P5 `NoAbortLate`.** The attacker's `aborts_late` counter is 0 at the end of the run.
//! - **P6 `Repeatable`.** A second run gives the same trace digest.
//!
//! P2 to P5 are evaluated even when P1 fails (P2 fails for lack of a Commit tick, P3 to P6
//! can hold), but a failed P1 fails the fixture.
//!
//! # Race-level report (TASK-4-9 R1/R2; no thresholds, not predicates)
//!
//! Overtakes, commits, completed passes, aborts, `aborts_late`, contacts by kind, rear-end
//! outside the excluded windows, criterion 3 (centre-gap definition), the minimum bumper
//! clearance during Alongside, and the digests, from a scratch copy of the TASK-4-9 runner.
//!
//! # Evidence recorded (not predicates)
//!
//! The phase timeline of the attacker; for every attempt the Commit tick, station, true gap,
//! `closing_1s`, `Delta v_slip`, the required and the predicted gain, the side, `c_corner`
//! and `g_exit`, the Alongside duration, the tick of Resolve or Abort and how the attempt
//! ended; the minimum bumper clearance and the lateral offset between the cars during
//! Alongside; the attacker's engagement counters at the end; the free-air speed ratios of
//! both cars by section for the Pressure ticks (as in P5-1g).
//!
//! # Pre-registration note (facts known before this commit)
//!
//! No run of the Amendment 1 behaviour was made before this commit. What was known is the
//! P5-2a result (`docs/phase-5-p5-2a-results.md`): in the two-car fixture there was no Commit
//! at all (97% of the evaluated Pressure ticks on a pass straight stopped on the gain
//! condition), and in the 24-car races all 133 Commits happened at a centre gap of about 34 m
//! from a transient corner-exit `closing_1s`, outside the tow, and aborted from behind. The
//! attacker runs at 0.943 of its own free-air speed on straights against 0.9995 for the lead
//! (P5-1g), so whether it can close the gap on a straight while in the tow is not known. The
//! setup, seed, duration and car values are those of P5-1g and P5-2a.

pub const RACE_SEED: u64 = 0x5100_0002;
/// Simulated duration of the run [s].
pub const DURATION_S: f64 = 360.0;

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

/// `cd_mult` below which the attacker counts as being in the slipstream at a Commit tick (P2).
pub const CD_MULT_COMMIT_MAX: f64 = 0.95;
/// Largest `heading_add` on any tick [rad] (P3; `HEADING_ADD_LIMIT_RAD` of the lateral gate G).
pub const HEADING_ADD_MAX_RAD: f64 = 0.15;
/// Scan step of the section test [m] (`STRAIGHT_STEP_M` of `engagement.rs`).
pub const PROFILE_STEP_M: f64 = 5.0;
/// Decrease of the profile over the step that marks a corner [m/s]
/// (`BRAKE_DROP_EPS_MPS` of `engagement.rs`).
pub const PROFILE_DROP_EPS_MPS: f64 = 1.0e-6;
