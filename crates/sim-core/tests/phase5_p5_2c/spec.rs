//! Preregistered unscripted two-car fixture P5-2c of Phase 5
//! (`docs/phase-5-engagement.md`, "P5-2 contract" with "P5-2 Amendment 1"; ADR-0009; ADR-0010
//! `docs/phase-5-car-variation.md`, verification item 5; TESTING.md S-03).
//!
//! COMMITTED BEFORE THE FIXTURE RUNNER EXISTS AND BEFORE ANY RUN OF IT. After the first run,
//! no seed, position, ability value, vehicle spec, duration, tolerance or predicate in this
//! file may change. A failing fixture keeps its evidence (`target/phase5-p5-2c/`) and is
//! reported as failed; nothing is tuned afterwards.
//!
//! # What changes against P5-2b, and what does not
//!
//! P5-2b (`phase5_p5_2b/spec.rs`) failed because two cars of one spec (`gt_proto_a`) have the
//! same power and drag, so the attacker cannot gain on a straight (the attacker ran at 0.943
//! of its free-air speed on straights, the lead at 0.9995; it never stayed in the tow).
//! ADR-0010 adds vehicle spec variants (`assets/vehicles/gt_proto_{b,c}.spec.json`) and gives
//! every car its own spec's racing line and speed profile. P5-2c is **the P5-2b fixture with
//! exactly two differences**:
//!
//! - the attacker (`VehicleId(1)`) is a `gt_proto_b` (low drag, power; torque x1.03, `cd`
//!   x0.95, `cl` x0.94, 1250 kg), ability `pace` 1 as in P5-2b;
//! - the lead (`VehicleId(0)`) is a `gt_proto_c` (high downforce; torque x0.99, `cd` x1.05,
//!   `cl` x1.07, 1240 kg), ability `pace` 0 as in P5-2b.
//!
//! The behaviour under test is the unchanged P5-2 Amendment 1 behaviour (implementation
//! `3f94120`). The seed, the spawn stations, every other ability value, the duration, the
//! definitions, the predicates and the instrumentation are those of P5-2b, unchanged. The
//! World is built with `World::attach_variant_racing_lines` (lines for A, B, C, D in that
//! order) and the cars are spawned with `sim_core::variants::variant_params`, so each Driver
//! uses the speed profile of its own spec.
//!
//! This fixture checks that the P5-2 chain (Pressure -> Commit -> Alongside -> Resolve)
//! completes when the physics gives a straight-line speed delta. It does not claim that the
//! cars' speed difference is realistic beyond ADR-0010's BoP-scale design values, which were
//! fixed before this fixture and not chosen from any overtaking result.
//!
//! # Common setup (identical to P5-2b except the two vehicle specs)
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, the default World (aero wake on, traffic
//!   avoidance on). 240 Hz physics, 60 Hz decisions. The run lasts [`DURATION_S`] simulated
//!   seconds.
//! - `Rng::from_seed(RACE_SEED)`, one `driver_rng` per car in spawn order. No seed is ever
//!   retried. Every `DriverModel` is `DriverModel::balanced()` except the values below (and
//!   `error_rate = 0`). The lead has `pace` 0, the attacker `pace` 1; `braking_skill` and
//!   `cornering_skill` are 1 for both; the attacker has `aggression` 1 and
//!   `overtaking_skill` 1, the lead 0.5 each. (`risk_tolerance` and `racecraft` stay at the
//!   `balanced()` values.)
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
//!   `LateralPath` (the runner reports the largest per-tick change of the attacker's offset
//!   from the reference trajectory as evidence, which is not a predicate).
//! - **P4 `NoContact`.** At no tick do the oriented bounding boxes of the two cars overlap,
//!   and no state is non-finite.
//! - **P5 `NoAbortLate`.** The attacker's `aborts_late` counter is 0 at the end of the run.
//! - **P6 `Repeatable`.** A second run gives the same trace digest.
//!
//! P2 to P5 are evaluated even when P1 fails, but a failed P1 fails the fixture.
//!
//! # Evidence recorded (not predicates)
//!
//! The phase timeline of the attacker; for every attempt (`Driver::pass_attempts()`) the
//! Commit tick, station, true gap, `closing_1s`, `Delta v_slip`, the required and the
//! predicted gain, the side, `c_corner` and `g_exit`, the Alongside duration, the tick of
//! Resolve or Abort and how the attempt ended; the minimum bumper clearance and the lateral
//! offset between the cars during Alongside; the attacker's engagement counters at the end;
//! the free-air speed ratios of both cars (each against its own spec's free-air speed) by
//! section for the Pressure ticks.
//!
//! # Pre-registration note (facts known before this commit)
//!
//! The free-air table of the four specs was measured with the committed variants
//! (`docs/phase-5-car-variation-results.md` is written after this commit): on the longest
//! straight (s 240..982 m) the best-lap peak speeds are, at `pace` 0, A 52.37, B 53.41,
//! C 51.70, D 52.13 m/s, and at `pace` 1, A 55.54, B 56.59, C 54.90, D 55.33 m/s. A `pace` 1
//! `gt_proto_b` against a `pace` 0 `gt_proto_c` therefore has about 4.9 m/s more top speed on
//! that straight. No run of the P5-2c pairing was made before this commit.

pub const RACE_SEED: u64 = 0x5100_0002;
/// Simulated duration of the run [s].
pub const DURATION_S: f64 = 360.0;

/// Index of a vehicle variant (`sim_core::variants::variant_params`): 0 = A, 1 = B, 2 = C,
/// 3 = D.
pub type Variant = usize;
/// The attacker is a `gt_proto_b`.
pub const ATTACKER_VARIANT: Variant = 1;
/// The lead is a `gt_proto_c`.
pub const LEAD_VARIANT: Variant = 2;

/// Ability values of a car: `(pace, braking_skill, cornering_skill)`; the rest of the
/// `DriverModel` is `balanced()` with `error_rate = 0`, except where noted.
#[derive(Clone, Copy, Debug)]
pub struct CarSpec {
    #[allow(dead_code)]
    pub name: &'static str,
    /// Vehicle variant of the car.
    pub variant: Variant,
    /// Spawn station relative to the start/finish line [m] (negative is behind it).
    pub s_from_sf_m: f64,
    pub skill: (f64, f64, f64),
    pub aggression: f64,
    pub overtaking_skill: f64,
}

/// The slower car ahead (`VehicleId(0)`): `gt_proto_c`, minimum pace, 8 m ahead of the
/// attacker.
pub const LEAD: CarSpec = CarSpec {
    name: "lead",
    variant: LEAD_VARIANT,
    s_from_sf_m: -52.0,
    skill: (0.0, 1.0, 1.0),
    aggression: 0.5,
    overtaking_skill: 0.5,
};

/// The attacker (`VehicleId(1)`): `gt_proto_b`, maximum pace, aggression and overtaking
/// skill.
pub const ATTACKER: CarSpec = CarSpec {
    name: "attacker",
    variant: ATTACKER_VARIANT,
    s_from_sf_m: -60.0,
    skill: (1.0, 1.0, 1.0),
    aggression: 1.0,
    overtaking_skill: 1.0,
};

/// `cd_mult` below which the attacker counts as being in the slipstream at a Commit tick (P2).
#[allow(dead_code)]
pub const CD_MULT_COMMIT_MAX: f64 = 0.95;
/// Largest `heading_add` on any tick [rad] (P3; `HEADING_ADD_LIMIT_RAD` of the lateral gate G).
#[allow(dead_code)]
pub const HEADING_ADD_MAX_RAD: f64 = 0.15;
/// Scan step of the section test [m] (`STRAIGHT_STEP_M` of `engagement.rs`).
#[allow(dead_code)]
pub const PROFILE_STEP_M: f64 = 5.0;
/// Decrease of the profile over the step that marks a corner [m/s]
/// (`BRAKE_DROP_EPS_MPS` of `engagement.rs`).
#[allow(dead_code)]
pub const PROFILE_DROP_EPS_MPS: f64 = 1.0e-6;
