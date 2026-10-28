//! Preregistered unscripted two-car fixtures S-03 and S-04 of Phase 5 P5-B
//! (`docs/phase-5-overtaking.md`, "P5-B attack, measured and physical" and "Acceptance
//! (preregistered)" items 2, 3 and 4; TESTING.md S-03, S-04, S-07).
//!
//! COMMITTED BEFORE ANY RUN OF THE RUNNER (`phase5_p5b_fixtures.rs`). After the first run no
//! seed, position, ability value, vehicle spec, duration, tolerance or predicate in this file
//! may change. A failing fixture keeps its evidence (`target/phase5-p5b/`) and is reported as
//! failed; nothing is tuned afterwards.
//!
//! # Common setup
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, the default World (aero wake on, traffic
//!   avoidance on). 240 Hz physics, 60 Hz decisions. Each run lasts [`DURATION_S`] simulated
//!   seconds.
//! - The World is built with `World::attach_variant_racing_lines` and the cars are spawned
//!   with `sim_core::variants::variant_params`, so each Driver uses the speed profile of its
//!   own spec. `Rng::from_seed(seed)`, one `driver_rng` per car in spawn order. No seed is
//!   ever retried. Every `DriverModel` is `DriverModel::balanced()` except the values below
//!   (and `error_rate = 0`). `braking_skill` and `cornering_skill` are 1 for both cars; the
//!   attacker has `pace` 1, `aggression` 1 and `overtaking_skill` 1; the lead has `pace` 0,
//!   `aggression` 0.5 and `overtaking_skill` 0.5.
//! - The lead is `VehicleId(0)` and starts at rest on the reference line [`LEAD`]
//!   `s_from_sf_m` past the start/finish line; the attacker is `VehicleId(1)`, 8 m behind it.
//! - **No scripted event.** No Driver is overridden, no control is injected, no World lateral
//!   offset target is set. The behaviour under test is the P5-B implementation.
//!
//! # The two fixtures
//!
//! - **S-03 straight pass** ([`S03`]): attacker `gt_proto_b` (variant 1) against lead
//!   `gt_proto_c` (variant 2), seed [`S03_SEED`]. The cars differ in straight-line speed
//!   (about 4.9 m/s on the longest straight, `docs/phase-5-car-variation-results.md`).
//! - **S-04 braking pass** ([`S04`]): both cars `gt_proto_a` (variant 0), seed [`S04_SEED`].
//!   With one spec the attacker's advantage is the `pace` difference, which is mostly
//!   corner and braking pace.
//!
//! # Definitions (true track coordinates, evaluated after every decision tick)
//!
//! - `gap` = the true centre-to-centre gap `signed_delta_s(attacker.s, lead.s)` [m]; negative
//!   when the attacker is ahead of the lead.
//! - `sep` = the largest separation along the four box axes of the two cars' oriented
//!   bounding boxes (`axis_gap`); `sep <= 0` is **contact** (the boxes overlap or touch).
//! - An **attack episode** is a maximal run of ticks on which the attacker's belief phase
//!   (`Driver::engagement()`) is Attack, Alongside, Complete or Abort. It starts on the tick
//!   the attacker's `attack_entries` counter increases. Its **kind** is the trigger
//!   (`Driver::engagement_status().attack_kind`) on that tick: Straight is trigger (a),
//!   Braking is trigger (b).
//! - An episode **ends** on the first tick on which the belief phase is not an attack phase.
//!   Its **outcome** is:
//!   - `Completed` when the attacker's `completions` counter increased on that tick (the
//!     checked return after Complete was issued);
//!   - `Aborted` when the episode visited Abort and the belief phase on the end tick is
//!     Pressure (the abort return and the 3 s dwell completed);
//!   - `Suppressed` when `attacks_suppressed` increased on that tick;
//!   - `Lost` when `attacks_lost` increased on that tick;
//!   - `Open` when the run ended inside the episode.
//! - A **completed pass** is a `Completed` episode with `gap < 0` on its end tick (the
//!   attacker is ahead of the lead).
//! - An **Alongside episode** is an attack episode that visited the Alongside phase.
//! - An Alongside episode **reaches a corner** when, on some tick of the episode, the
//!   attacker's true station lies inside a decreasing run of its own spec's speed profile
//!   (`profile(s + 5 m) < profile(s) - 1e-6 m/s`), i.e. in a braking zone.
//! - A **contact episode** is an attack episode with `sep <= 0` on at least one of its ticks.
//! - `heading_add` on a tick is `|atan(tan h + q') - h|` with `h` the reference trajectory's
//!   heading offset at the attacker's perceived station and `q'` the slope of the attacker's
//!   active `LateralPath` at that station (`Driver::plan().offset`); 0 without a path. It is
//!   evaluated on **every** tick of the run.
//!
//! # Predicates (all must hold; a fixture PASSES only if they do)
//!
//! ## S-03 (acceptance item 2)
//!
//! - **S03-P1 `PassByTriggerA`.** At least one completed pass whose episode kind is Straight.
//! - **S03-P2 `NoContact`.** `sep > 0` on every tick of the run, and no state is non-finite.
//! - **S03-P3 `LateralOnlyThroughPath`.** `heading_add <= HEADING_ADD_MAX_RAD` on every tick
//!   of the run, and the attacker's lateral target is only ever realised through the
//!   Planner's `LateralPath` (the runner reports the largest per-tick change of the
//!   attacker's offset from the reference trajectory as evidence, which is not a predicate).
//! - **S03-P4 `Repeatable`.** A second run gives the same trace digest.
//!
//! ## S-04 (acceptance item 3)
//!
//! - **S04-P1 `PassByTriggerB`.** At least one completed pass whose episode kind is Braking.
//! - **S04-P2 `ContactRate`.** Contact episodes are fewer than [`CONTACT_RATE_MAX`] (15%) of
//!   the attack episodes (and there is at least one attack episode).
//! - **S04-P3 `Repeatable`.** A second run gives the same trace digest.
//!
//! ## S-07 side by side (acceptance item 4), evaluated within both fixtures
//!
//! - **S07 `AlongsideEndsInCompleteOrAbortWithoutContact`.** Every Alongside episode that
//!   reaches a corner ends `Completed` or `Aborted` and is not a contact episode. A run with
//!   no Alongside episode that reaches a corner passes S-07 vacuously and the runner reports
//!   the count.
//!
//! The fixture verdict is the conjunction of its own predicates and S-07. All predicates are
//! evaluated even when one fails.
//!
//! # Evidence recorded (not predicates)
//!
//! The phase timeline of the attacker; for every attack episode its kind, start tick, true
//! gap, speeds and `closing_1s`/`c_corner` at the start, the offset of the attack line, the
//! tick of Alongside/Abort/Complete, its outcome and end tick, and whether it reached a
//! corner; the minimum separation and the lateral offset between the cars during Alongside;
//! the attacker's engagement counters at the end; the largest `heading_add` and the largest
//! per-tick change of the attacker's offset.

/// Simulated duration of each run [s].
pub const DURATION_S: f64 = 360.0;
/// Seed of S-03.
pub const S03_SEED: u64 = 0x5B00_0003;
/// Seed of S-04.
pub const S04_SEED: u64 = 0x5B00_0004;

/// Index of a vehicle variant (`sim_core::variants::variant_params`): 0 = A, 1 = B, 2 = C,
/// 3 = D.
pub type Variant = usize;

/// Ability values and spawn of a car: `(pace, braking_skill, cornering_skill)`; the rest of
/// the `DriverModel` is `balanced()` with `error_rate = 0`.
#[derive(Clone, Copy, Debug)]
pub struct CarSpec {
    pub name: &'static str,
    /// Spawn station relative to the start/finish line [m] (negative is behind it).
    pub s_from_sf_m: f64,
    pub skill: (f64, f64, f64),
    pub aggression: f64,
    pub overtaking_skill: f64,
}

/// The slower car ahead (`VehicleId(0)`), 8 m ahead of the attacker.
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

/// One fixture: its name, seed and the vehicle variants of the lead and the attacker.
#[derive(Clone, Copy, Debug)]
pub struct Fixture {
    pub name: &'static str,
    pub seed: u64,
    pub lead_variant: Variant,
    pub attacker_variant: Variant,
}

/// S-03: `gt_proto_b` attacker against a `gt_proto_c` lead.
pub const S03: Fixture = Fixture {
    name: "s03_straight_pass",
    seed: S03_SEED,
    lead_variant: 2,
    attacker_variant: 1,
};

/// S-04: `gt_proto_a` against `gt_proto_a`.
pub const S04: Fixture = Fixture {
    name: "s04_braking_pass",
    seed: S04_SEED,
    lead_variant: 0,
    attacker_variant: 0,
};

/// Largest `heading_add` on any tick [rad] (S03-P3; `HEADING_ADD_LIMIT_RAD` of the lateral
/// gate G).
pub const HEADING_ADD_MAX_RAD: f64 = 0.15;
/// Contact episodes must be fewer than this fraction of the attack episodes (S04-P2).
pub const CONTACT_RATE_MAX: f64 = 0.15;
/// Scan step of the braking-zone test [m] (`SCAN_STEP_M` of `attack.rs`).
pub const PROFILE_STEP_M: f64 = 5.0;
/// Decrease of the profile over the step that marks a braking zone [m/s]
/// (`BRAKE_DROP_EPS_MPS` of `attack.rs`).
pub const PROFILE_DROP_EPS_MPS: f64 = 1.0e-6;
