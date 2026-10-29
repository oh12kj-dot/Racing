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
//! **GT-style preregistration** (`docs/phase-5-overtaking-gt.md` §5 F, on the A+B+R fixtures of
//! `docs/phase-5-overtaking-ab.md` §7 F, Amendment R §R4 and R.1/R.1a; one seed per fixture). Contact is no longer forbidden in the attack
//! fixtures: it is classified (see `phase5_incidents/mod.rs`: an incident is one contact run of
//! the pair, runs merged when less than 1.0 s apart; it is **major** when, from its first contact
//! to 5 s after its last, either car has a heading error above 60 degrees or a wheel contact
//! point more than 1 m beyond the limits, or either car is stranded, i.e. off the limits for 60 s
//! without rejoining; otherwise **minor**). In these two-car fixtures every incident is an
//! engagement-pair incident. The incident count and the per-attack contact rate are reported.
//!
//! ## S-03
//!
//! - **S03-P1 `CompletedPass`.** At least one completed pass, of any label.
//! - **S03-P2 `NoMajorIncident`.** 0 major incidents, and no state is non-finite.
//! - **S03-P3 `LateralOnlyThroughPath`.** `heading_add <= HEADING_ADD_MAX_RAD` on every tick.
//! - **S03-P4 `Repeatable`.** A second run gives the same trace digest.
//!
//! ## S-04
//!
//! - **S04-P1 `CompletedPass`.** At least one completed pass, of any label.
//! - **S04-P2 `NoMajorIncident`.** 0 major incidents, and no state is non-finite.
//! - **S04-P3 `Repeatable`.**
//!
//! ## S-09 (negative, equal cars)
//!
//! - **S09-P1 `NoContact`.** `sep > 0` on every tick, no non-finite state. The completed passes
//!   (a tow pass between equal cars is legitimate) are reported.
//! - **S09-P2 `Repeatable`.**
//!
//! ## S-10 (negative, slower follower)
//!
//! - **S10-P1 `NoCompletion`.** 0 completed passes. Attack entries are reported.
//! - **S10-P2 `NoContact`** and **S10-P3 `Repeatable`** as for S-09.
//!
//! ## Every two-car fixture S-03, S-04, S-09, S-10
//!
//! - **S07 `AlongsideEndsInCompleteOrAbort`.** Every Alongside episode that reaches a corner ends
//!   `Completed` or `Aborted` (vacuous without one; the count is reported). The conflict
//!   station is not exposed by the Driver, so reaching the corner's braking zone stands for
//!   reaching `s_x`. Together with 0 major incidents (S-03/S-04) this is S-07.
//! - **AB `AbortSafety`.** 0 entries into `Avoiding` by either car on ticks on which the
//!   attacker is in `Attack` or `Abort`; the `bailout_infeasible` refusals of both cars are 0.
//!   The attacker's `abort_min_gap_m` (body-overlap ticks only) is reported.
//!
//! # GT Amendment 1 (run 2): what changed since GT-style run 1
//!
//! (`docs/phase-5-overtaking-gt.md`, "Amendment 1 (GT)".) The driver gained the dive window as a
//! second commit interval; the incident classification judges **engagement-pair** contacts (the
//! pair of a Pressure, Attack, Alongside or Abort belief) under the R.1a incident bands instead of
//! criteria 2 and 3 (`phase5_incidents::ContactTick::pair_following`); S-11a, S-11b, S-13 and S-13b
//! start from a paced lap with a release precondition check (below). The fixtures' seeds, cars,
//! predicates and tolerances are those of run 1.
//!
//! # The corner fixtures S-11a, S-11b and S-12 (defender room)
//!
//! **Paced-lap start (GT Amendment 1 (3)).** The release state is reached by a paced lap, not by a
//! scripted spawn: on lap 1 the harness alone commands both cars (a speed PI, a lane keeping
//! control and a gap PI; `World::step_sim_tick_with_commands`), while the drivers still run and
//! perceive and their outputs are discarded. The lead paces at [`PACED_SPEED_FRAC`] of the lowest
//! reference speed it can reach braking at [`PACED_DECEL_MPS2`] (the profile ahead over
//! [`PACED_HORIZON_M`], so the pace never outruns a corner and is not "anomalously slow" to the
//! drivers). The drivers own the controls from the **release**, on lap 2, at the preregistered
//! station [`CORNER_APPROACH_M`] before the braking point. The corner fixtures run the lap with the
//! attacker [`CORNER_HOLD_GAP_M`] further behind, in line, and close the gap and take the attacker's
//! lane on the last stretch. The preconditions at the release are: the centre gap within
//! [`RELEASE_DS_M`] of the target, the speed difference within [`RELEASE_DV_MPS`], each car's
//! lateral position within [`RELEASE_DT_M`] of its target and, for S-13 and S-13b, the attacker's
//! engagement phase Pressure. **A fixture whose precondition fails is INVALID**: it is reported as
//! `<name> INVALID: <why>` and the test panics with `INVALID`; it counts neither as a pass nor as a
//! failure, and the harness is to be fixed and the fixture re-run. With `P5_RELEASE_CHECK_ONLY` the
//! fixture runs the paced lap only and reports `VALID` or `INVALID`. S-11a, S-11b (and S-12, which
//! shares the corner world) test the room obligation (B2) and contacts only. Both cars are
//! `gt_proto_a` (variant 0), pace [`CORNER_PACE`]. The corner is the **first braking zone**
//! of the variant-0 speed profile (a decreasing run of the 5 m scan) whose start `s_b` lies at
//! least [`CORNER_MIN_FROM_SF_M`] after the start/finish line; `s_exit` is the first station
//! after the zone from which the reference curvature stays below 0.002 for 30 m; the inside is
//! the side of the curvature of largest magnitude between `s_b` and `s_exit`.
//!
//! - At the release the attacker (`VehicleId(1)`) is [`CORNER_APPROACH_M`] before `s_b` on the inside,
//!   [`CORNER_LATERAL_M`] from the reference line. The lead (`VehicleId(0)`) is on the
//!   reference line ahead of it so that the attacker's nose is `nose_past_tail_m` past the lead's
//!   tail: the centre gap is `length - nose_past_tail_m`.
//! - The run ends when the attacker is [`CORNER_RUN_ON_M`] past `s_exit`, or after
//!   [`CORNER_MAX_S`] seconds.
//! - **Q at `s_x`** is evaluated with true geometry on the first tick the attacker's station
//!   reaches `s_b` (the conflict station is not exposed; the braking point stands for it): the
//!   centre gap along `s` is at most `sum of half lengths - 1.0 m` and the lateral centre
//!   distance is at least the sum of the half widths.
//! - **Room obligation active** is the lead driver's `room_obligation_ticks` counter above 0.
//! - **Lateral separation through the corner** is the smallest `sep` (largest separation along
//!   the box axes) over the ticks on which the attacker's station lies in `[s_b, s_exit]`.
//!
//! ## S-11a (`r = 0` for both cars: `risk_tolerance = aggression = 0`; nose 1.5 m past the tail)
//!
//! - **S11A-P1 `QAtSx`**, **S11A-P2 `RoomObligationActive`**, **S11A-P3 `Separation`**
//!   (>= 0.3 m through the corner), **S11A-P4 `NoContact`** (`sep > 0` every tick, no non-finite
//!   state), **S11A-P5 `NoAvoiding`** (0 entries into `Avoiding` by either car), **S11A-P6
//!   `Repeatable`**.
//!
//! ## S-11b (negative: as S-11a, nose 0.5 m past the tail)
//!
//! - **S11B-P1 `NoRoomObligation`** (the lead's `room_obligation_ticks` is 0), **S11B-P2
//!   `NoContact`**, **S11B-P3 `NoAvoiding`**, **S11B-P4 `Repeatable`**. The attacker's belief,
//!   `v_X` binding ticks, aborts and `Q` geometry are reported (a spawned side-by-side attacker
//!   holds no engagement belief, so an abort at `s_x` is not a predicate).
//!
//! ## S-12 (high risk: as S-11a with `risk_tolerance = aggression = 1`, so `r = 1`)
//!
//! - **S12-P1 `NoNaN`**, **S12-P2 `NoMajorIncident`**, **S12-P3 `FinishWithinLimits`** (both
//!   cars are within the track limits on some tick no later than 60 s after the attacker passed
//!   `s_exit + CORNER_RUN_ON_M`: they finished the corner on the track or rejoined), **S12-P4
//!   `Repeatable`**. Contact is allowed.
//!
//! ## S-13 (braking duel, new)
//!
//! Two `gt_proto_a`. The attacker (`VehicleId(1)`) has pace [`DUEL_ATTACKER_PACE`] and `r = 0.5`
//! (`risk_tolerance = aggression = 0.5`); the lead (`VehicleId(0)`) has pace 0 (`LEAD` abilities).
//! Paced-lap start (see the corner fixtures): both cars in the reference lane at the release, the
//! lead at `s_b - CORNER_APPROACH_M`, the attacker behind it with a bumper gap of [`DUEL_GAP_M`] and
//! in Pressure. The lap-1 hand-over that makes this so is the harness's (the attacker leaves its
//! lane for a while and returns just before the release); the drivers own the controls from the
//! release. The corner is that of the corner
//! fixtures. A car's **braking start** is the first tick on which its brake pedal
//! (`Driver::last_input().brake`) exceeds [`BRAKE_ON`] at a station from `s_b - 120 m` on.
//!
//! - **S13-P1 `GapAtLeadBraking`.** The bumper gap (centre gap along `s` less the length) at the
//!   lead's braking start is at most [`DUEL_MAX_GAP_AT_BRAKE_M`].
//! - **S13-P2 `LateBraking`.** The attacker's braking start lies at least [`DUEL_LATE_M`] later in
//!   `s` than the lead's.
//! - **S13-P3 `NoMajorIncident`** (and no non-finite state) and **S13-P4 `Repeatable`**.
//!
//! The run ends when the attacker is [`CORNER_RUN_ON_M`] past `s_exit` or after
//! [`CORNER_MAX_S`] seconds.
//!
//! ## S-13b (negative: the lead brakes early)
//!
//! As S-13, but from the tick on which the lead is [`DUEL_EARLY_BRAKE_S`] of travel before `s_b` the
//! harness writes the lead's controls (full brake, no throttle, steer 0, its current gear) until the
//! end of the run, which is [`DUEL_EARLY_RUN_S`] after that tick.
//!
//! - **S13B-P1 `AnomalyDetected`.** The attacker's anomaly latch (`anomaly_onsets`) rises no later
//!   than [`DUEL_ANOMALY_S`] after the scripted braking first becomes perceivable, i.e. after
//!   the scripted braking began plus the attacker's perception delay
//!   [`DUEL_PERCEPTION_DELAY_TICKS`] (`ceil(reaction_time / dt)`, `reaction_time` 0.25 s).
//!   *Corrigendum (2026-10-29, after GT run 2):* as preregistered the limit was counted from the
//!   scripted braking itself, which mismatches the time base of the ADR-0012 anomaly fixture
//!   (`predictive_safety/spec.rs`, F-P2: `T_d - T0 - D <= 12`). The recorded 21 ticks equal that
//!   fixture's accepted value (delay 15 + 6). The definition is aligned; no threshold, seed or
//!   safety code changed. GT run 2 keeps its recorded FAIL under the original wording.
//! - **S13B-P2 `NoContact`** (`sep > 0` on every tick, no non-finite state) and **S13B-P3
//!   `Repeatable`**.
//!
//! The fixture verdict is the conjunction of its predicates. All are evaluated even when one
//! fails.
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
    /// `DriverModel::risk_tolerance` (the balanced default is 0.5).
    pub risk_tolerance: f64,
}

/// The slower car ahead (`VehicleId(0)`), 8 m ahead of the attacker.
pub const LEAD: CarSpec = CarSpec {
    name: "lead",
    s_from_sf_m: -52.0,
    skill: (0.0, 1.0, 1.0),
    aggression: 0.5,
    overtaking_skill: 0.5,
    risk_tolerance: 0.5,
};

/// The attacker (`VehicleId(1)`): maximum pace, aggression and overtaking skill.
pub const ATTACKER: CarSpec = CarSpec {
    name: "attacker",
    s_from_sf_m: -60.0,
    skill: (1.0, 1.0, 1.0),
    aggression: 1.0,
    overtaking_skill: 1.0,
    risk_tolerance: 0.5,
};

/// One fixture: its name, seed, the vehicle variants and the two cars' abilities.
#[derive(Clone, Copy, Debug)]
pub struct Fixture {
    pub name: &'static str,
    pub seed: u64,
    pub lead_variant: Variant,
    pub attacker_variant: Variant,
    pub lead: CarSpec,
    pub attacker: CarSpec,
}

/// Redesign S-09 (negative): two equal cars, pace 0.5, the same abilities.
pub const EQUAL: CarSpec = CarSpec {
    name: "equal",
    s_from_sf_m: 0.0,
    skill: (0.5, 1.0, 1.0),
    aggression: 1.0,
    overtaking_skill: 1.0,
    risk_tolerance: 0.5,
};

/// Seed of S-09.
pub const S09_SEED: u64 = 0x5B00_0009;
/// Seed of S-10.
pub const S10_SEED: u64 = 0x5B00_000A;

/// S-09 (redesign §6 F, negative): `gt_proto_a` pace 0.5 behind `gt_proto_a` pace 0.5.
pub const S09: Fixture = Fixture {
    name: "s09_equal_cars",
    seed: S09_SEED,
    lead_variant: 0,
    attacker_variant: 0,
    lead: CarSpec {
        name: "lead",
        s_from_sf_m: LEAD.s_from_sf_m,
        ..EQUAL
    },
    attacker: CarSpec {
        name: "attacker",
        s_from_sf_m: ATTACKER.s_from_sf_m,
        ..EQUAL
    },
};

/// S-10 (redesign §6 F, negative): `gt_proto_a` pace 0 (the follower) behind `gt_proto_a`
/// pace 1.
pub const S10: Fixture = Fixture {
    name: "s10_slower_follower",
    seed: S10_SEED,
    lead_variant: 0,
    attacker_variant: 0,
    lead: CarSpec {
        name: "lead",
        skill: (1.0, 1.0, 1.0),
        ..LEAD
    },
    attacker: CarSpec {
        name: "attacker",
        skill: (0.0, 1.0, 1.0),
        ..ATTACKER
    },
};

/// S-03: `gt_proto_b` attacker against a `gt_proto_c` lead.
pub const S03: Fixture = Fixture {
    name: "s03_straight_pass",
    seed: S03_SEED,
    lead_variant: 2,
    attacker_variant: 1,
    lead: LEAD,
    attacker: ATTACKER,
};

/// S-04: `gt_proto_a` against `gt_proto_a`.
pub const S04: Fixture = Fixture {
    name: "s04_braking_pass",
    seed: S04_SEED,
    lead_variant: 0,
    attacker_variant: 0,
    lead: LEAD,
    attacker: ATTACKER,
};

/// Largest `heading_add` on any tick [rad] (S03-P3; `HEADING_ADD_LIMIT_RAD` of the lateral
/// gate G).
pub const HEADING_ADD_MAX_RAD: f64 = 0.15;
/// Scan step of the braking-zone test [m] (`SCAN_STEP_M` of `attack.rs`).
pub const PROFILE_STEP_M: f64 = 5.0;
/// Decrease of the profile over the step that marks a braking zone [m/s]
/// (`BRAKE_DROP_EPS_MPS` of `attack.rs`).
pub const PROFILE_DROP_EPS_MPS: f64 = 1.0e-6;

/// Seed of S-11a.
pub const S11A_SEED: u64 = 0x5B00_000B;
/// Seed of S-11b.
pub const S11B_SEED: u64 = 0x5B00_000C;
/// Seed of S-12.
pub const S12_SEED: u64 = 0x5B00_000D;
/// Pace of both cars in the corner fixtures (a pace of 0.5 each).
pub const CORNER_PACE: f64 = 0.5;
/// The corner's braking point lies at least this far after the start/finish line [m].
pub const CORNER_MIN_FROM_SF_M: f64 = 300.0;
/// The attacker is spawned this far before the braking point [m].
pub const CORNER_APPROACH_M: f64 = 150.0;
/// The attacker's lateral distance from the reference line at the spawn, on the inside [m]
/// (`sum of the half widths + 0.6 m`, the attack line of the lead on the reference line).
pub const CORNER_LATERAL_M: f64 = 2.5;
/// The run ends when the attacker is this far past the corner exit [m].
pub const CORNER_RUN_ON_M: f64 = 50.0;
/// Longest corner run [s].
pub const CORNER_MAX_S: f64 = 120.0;
/// Time allowed after the corner for both cars to be within the limits again (S-12) [s].
pub const CORNER_REJOIN_S: f64 = 60.0;
/// Smallest lateral separation through the corner (S-11a) [m].
pub const CORNER_MIN_SEP_M: f64 = 0.3;
/// The qualifying overlap used to read Q from true geometry [m] (`Q_OVERLAP_M`).
pub const CORNER_Q_OVERLAP_M: f64 = 1.0;
/// The paced speed of the harness lap: this fraction of the lowest reference speed reachable ahead.
pub const PACED_SPEED_FRAC: f64 = 0.85;
/// The deceleration of the pacing profile [m/s^2].
pub const PACED_DECEL_MPS2: f64 = 6.0;
/// The look-ahead of the pacing profile [m].
pub const PACED_HORIZON_M: f64 = 400.0;
/// The corner fixtures' paced lap: the attacker runs in line this much further behind [m] and closes
/// to the release gap on the last stretch (the release overlaps the cars; they cannot run so).
pub const CORNER_HOLD_GAP_M: f64 = 6.0;
/// The attacker takes its own lane between these distances before the end of the lap [m].
pub const PACED_LANE_FROM_M: f64 = 650.0;
pub const PACED_LANE_TO_M: f64 = 550.0;
/// The held gap is closed between these distances before the end of the lap [m].
pub const PACED_CLOSE_FROM_M: f64 = 450.0;
pub const PACED_CLOSE_TO_M: f64 = 250.0;
/// The lead holds the speed it has reached from this distance before the end of the lap [m].
pub const PACED_CRUISE_M: f64 = 500.0;
/// Release precondition: the gap is within this of the target [m].
pub const RELEASE_DS_M: f64 = 0.5;
/// Release precondition: the speed difference of the cars is within this [m/s].
pub const RELEASE_DV_MPS: f64 = 0.5;
/// Release precondition: each car's lateral position is within this of its target [m].
pub const RELEASE_DT_M: f64 = 0.3;

/// A corner fixture (S-11a, S-11b, S-12): two `gt_proto_a`, the attacker on the inside.
#[derive(Clone, Copy, Debug)]
pub struct CornerFixture {
    pub name: &'static str,
    pub seed: u64,
    /// The attacker's nose past the lead's tail at the spawn [m].
    pub nose_past_tail_m: f64,
    /// `risk_tolerance` and `aggression` of both cars (`r = 0.6 risk_tolerance + 0.4 aggression`).
    pub risk: f64,
}

/// S-11a: `r = 0`, nose 1.5 m past the tail.
pub const S11A: CornerFixture = CornerFixture {
    name: "s11a_defender_room",
    seed: S11A_SEED,
    nose_past_tail_m: 1.5,
    risk: 0.0,
};

/// S-11b (negative): `r = 0`, nose 0.5 m past the tail.
pub const S11B: CornerFixture = CornerFixture {
    name: "s11b_not_qualified",
    seed: S11B_SEED,
    nose_past_tail_m: 0.5,
    risk: 0.0,
};

/// S-12: `r = 1`, nose 1.5 m past the tail.
pub const S12: CornerFixture = CornerFixture {
    name: "s12_high_risk",
    seed: S12_SEED,
    nose_past_tail_m: 1.5,
    risk: 1.0,
};

/// A car of a corner fixture.
pub const fn corner_car(name: &'static str, risk: f64) -> CarSpec {
    CarSpec {
        name,
        s_from_sf_m: 0.0,
        skill: (CORNER_PACE, 1.0, 1.0),
        aggression: risk,
        overtaking_skill: 0.5,
        risk_tolerance: risk,
    }
}

/// Seed of S-13.
pub const S13_SEED: u64 = 0x5B00_000E;
/// Seed of S-13b.
pub const S13B_SEED: u64 = 0x5B00_000F;
/// Pace of the S-13 attacker.
pub const DUEL_ATTACKER_PACE: f64 = 1.0;
/// Risk tolerance and aggression of the S-13 attacker (`r = 0.5`).
pub const DUEL_ATTACKER_RISK: f64 = 0.5;
/// Bumper gap at the release [m].
pub const DUEL_GAP_M: f64 = 6.0;
/// The brake pedal level that marks a braking start.
pub const BRAKE_ON: f64 = 0.05;
/// A braking start is searched from this far before `s_b` [m].
pub const BRAKE_SEARCH_BEFORE_M: f64 = 120.0;
/// S13-P1: the bumper gap at the lead's braking start is at most this [m].
pub const DUEL_MAX_GAP_AT_BRAKE_M: f64 = 6.0;
/// S13-P2: the attacker brakes at least this much later in `s` than the lead [m].
pub const DUEL_LATE_M: f64 = 3.0;
/// S-13b: the lead is scripted to brake fully when it is this many seconds (of travel at the
/// release speed) before its braking point.
pub const DUEL_EARLY_BRAKE_S: f64 = 1.0;
/// S-13b: the run lasts this long after the scripted braking began [s].
pub const DUEL_EARLY_RUN_S: f64 = 8.0;
/// S-13b: the anomaly must be detected within this long of the scripted braking [s].
pub const DUEL_ANOMALY_S: f64 = 0.2;
/// S-13b: the attacker's perception delay [ticks] (`ceil(0.25 s * 60 Hz)`), as
/// `predictive_safety::spec::PERCEPTION_DELAY_TICKS`.
pub const DUEL_PERCEPTION_DELAY_TICKS: u64 = 15;

/// A duel fixture (S-13, S-13b).
#[derive(Clone, Copy, Debug)]
pub struct DuelFixture {
    pub name: &'static str,
    pub seed: u64,
    /// The lead's controls are scripted to brake fully early (S-13b).
    pub lead_brakes_early: bool,
}

/// S-13: the braking duel.
pub const S13: DuelFixture = DuelFixture {
    name: "s13_braking_duel",
    seed: S13_SEED,
    lead_brakes_early: false,
};

/// S-13b (negative): the lead brakes fully 1 s before its braking point.
pub const S13B: DuelFixture = DuelFixture {
    name: "s13b_lead_brakes_early",
    seed: S13B_SEED,
    lead_brakes_early: true,
};
