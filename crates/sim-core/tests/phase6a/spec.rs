//! Preregistered Phase 6A acceptance fixtures (ADR-0013, `docs/phase-6-tyres-fuel.md` section 5,
//! `docs/phase-6a-fixtures.md`).
//!
//! COMMITTED BEFORE ANY RUN OF THE RUNNER (`phase6a_fixtures.rs`, and the 6A race tests of
//! `pb2_acceptance.rs`). After the first run no seed, spec, duration, band, threshold or
//! predicate in this file may change. A failing run keeps its evidence and is reported as
//! failed; nothing is tuned afterwards. Stop rule (section 5): failure 1 -> one Opus amendment;
//! failure 2 -> back to the user.
//!
//! # Common setup (solo fixtures F1-F7)
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, 240 Hz physics, 60 Hz decisions, the default
//!   World (wake and traffic avoidance on, no other cars). `World::attach_variant_racing_lines`;
//!   `World::set_consumables(Some(config))` before the spawn.
//! - One car, `DriverModel::balanced()`, rolling start at `s =` [`GRID_S`] on the reference
//!   line with [`ROLLING_SPEED_MPS`] (`spawn_with_driver_rolling`), the calibration harness
//!   (`phase6a_calibration.rs`) set-up. `Rng::from_seed(SEED)` and one `driver_rng` for
//!   `VehicleId(0)`. No seed is ever retried.
//! - Lap 1 is the partial lap from the rolling start to the first line crossing. A "lap" is a
//!   completed lap (`laps_completed` increments). Laps `3..N` (N = the completed laps at the end
//!   of the run) are the "race-pace laps"; the last partial lap is not a lap.
//! - Config base: `ConsumablesConfig::race_default()` (medium slick, fuel 70 kg, tyres 60 C,
//!   wear 0) with the calibrated asset (`eta_heat` 0.47, `k_wear` 1.81e-8, Amendment 2c).
//!   F1 sets `start_fuel_kg = None`; F2 sets `compound = None`; F4 sets the start temperature
//!   [`F4_START_TEMP_C`].
//!
//! # Definitions
//!
//! - **slope**: least-squares slope of lap time [s] against lap number over laps `3..N`
//!   (needs at least [`MIN_LAPS_FOR_SLOPE`] laps, else the predicate fails).
//! - **axle lap-mean** `T_axle`: for each lap `k` in `3..N`, the mean temperature over the lap's
//!   ticks of the two wheels of the axle (the two per-wheel lap-means averaged); then the mean
//!   over the laps. Front = FL, FR; rear = RL, RR. This is the calibration harness' quantity
//!   (`T_front`, `T_rear`).
//! - **wheel lap-max**: the largest wheel temperature of any tick of a lap `3..N`.
//! - **wear(60 min)**: `TyreThermalState::wear` of each wheel at the last tick of the run.
//!   `wear_max` = the largest of the four wheels, `wear_mean` = their mean.
//! - **off-track tick**: a tick on which `!track.is_within_limits(entry.coord)` (the reference
//!   point of the car; the calibration harness' definition).
//! - **recovered delta**: `VehicleState::recovered_steps` at the last tick minus at the first.
//! - **consumption** [kg/lap] = (fuel at the end of lap 2 - fuel at the end of lap N) / (N - 2).
//!
//! # Where an amendment changes the meaning of a section 5 band (binding reading)
//!
//! Section 5 was written before Amendments 1, 2, 2b and 2c. The calibrated model is judged on
//! axles and on the most-worn wheel, so the bands below are read as the amendments define them:
//!
//! - **F5 (axle, not wheel).** Section 5: "lap-mean T per wheel 80..100 C; max <= 130 C".
//!   Amendment 1 (c) / Amendment 2 (`docs/phase-6-tyres-fuel.md` 11 (c), 12): the operating
//!   gates are on the **axle lap-mean** (cooler axle >= 80 C, axle spread <= 15 C) and on the
//!   **wheel lap-max <= 125 C**. The calibrated run (`a2c-calibration-...txt`) has FL at
//!   79.0 C and RR at 101-102 C from lap 8 (a per-wheel 80..100 band is infeasible by
//!   construction: the front axle mean is 85.3 C and the rear 96.4 C, both in 80..100). F5 is
//!   therefore: each axle lap-mean in [`F5_AXLE_MEAN_LO_C`, `F5_AXLE_MEAN_HI_C`], axle spread
//!   <= [`F5_AXLE_SPREAD_MAX_C`], wheel lap-max <= [`F5_WHEEL_LAP_MAX_C`] (125 replaces 130, the
//!   stricter amended value). The per-wheel lap-means are recorded, not gated.
//! - **F4 (axle, not wheel).** Section 5: "all four wheels >= 75 C ... by end of lap 3". The
//!   same calibrated state saturates FL at 79 C (FL lap-mean 73.9 C already in lap 3 from a
//!   60 C start), so a per-wheel 75 C by lap 3 from 30 C is not reachable by this model. F4 is
//!   read on the **axle means** (mean of the two wheels' instantaneous temperatures), the
//!   quantity the dash reports and the amendments gate. The per-wheel times to 75 C are
//!   recorded, not gated. A first-order estimate puts the front axle at about 75 C at the end of
//!   lap 3 (borderline); this is stated here, before the run, as a known risk, not tuned.
//! - **F7 wear (most-worn wheel).** Section 5: "wear(60 min) 0.4..0.8". Amendment 2c: tyre life
//!   is set by the most-worn wheel; the gate is `wear_max <= 0.80` and the four-wheel mean is
//!   reported with the floor `>= 0.40`. F7 is therefore `wear_mean >= 0.40` and
//!   `wear_max <= 0.80` for each of b, c, d (the two ends of the 0.4..0.8 band, each applied to
//!   the quantity the amendment assigns to it).
//! - F1, F2, F3 and F6 are unchanged from section 5.
//!
//! # Predicates (all are evaluated in every test; a test asserts them after printing all)
//!
//! | id | fixture | predicate |
//! |---|---|---|
//! | F1.slope | F1 | slope in [`F1_SLOPE_LO`, `F1_SLOPE_HI`] s/lap |
//! | F2.consumption | F2 | consumption in [`F2_CONSUMPTION_LO_KG`, `F2_CONSUMPTION_HI_KG`] kg/lap |
//! | F2.slope | F2 | slope in [`F2_SLOPE_LO`, `F2_SLOPE_HI`] s/lap |
//! | F3.slope | BOTH | slope in [`F3_SLOPE_LO`, `F3_SLOPE_HI`] s/lap |
//! | F4.axles_75 | F4 | the first tick on which both axle means are >= [`F4_AXLE_MIN_C`] has driven distance >= [`F4_MIN_LAP_FRACTION`] laps and is no later than the tick `laps_completed` reaches 3 |
//! | F5.front_axle, F5.rear_axle | BOTH | axle lap-mean in [`F5_AXLE_MEAN_LO_C`, `F5_AXLE_MEAN_HI_C`] |
//! | F5.axle_spread | BOTH | hot axle - cool axle <= [`F5_AXLE_SPREAD_MAX_C`] |
//! | F5.wheel_lap_max | BOTH | wheel lap-max (laps 3..N) <= [`F5_WHEEL_LAP_MAX_C`] |
//! | F6.off_track | BOTH | off-track ticks == 0 |
//! | F6.recovered | BOTH | recovered delta == 0 |
//! | F6.fuel | BOTH | fuel at the end of the run > 0 |
//! | F-REP | BOTH | a second identical run has the same trace digest (Repeatable) |
//! | F7.<spec>.slope | F7 | slope in the F3 band, spec in {b, c, d} |
//! | F7.<spec>.wear | F7 | `wear_mean >= `[`F7_WEAR_MEAN_MIN`] and `wear_max <= `[`F7_WEAR_MAX_MAX`] |
//! | A6.* | A6 | see below |
//!
//! F3, F5, F6 and F-REP are one 60-minute run ("BOTH"), repeated once for F-REP.
//!
//! # A6: grip-perception robustness on the phase-5 lane-change harness
//!
//! The harness is `controller_high_speed_stability.rs` (30 cases: speeds 40/50/60/70 m/s x
//! {+2, -2, heading, +2 excited, -2 excited}, plus at 50/60 m/s {settle, +4, -4, +6, -6}; its
//! criteria 1-4 unchanged), copied to `phase6a/lane_change.rs` with exactly these changes: the
//! physical vehicle is `Vehicle::new_with_init` with the calibrated compound made
//! constant-grip (`eta_heat = c_flex = k_wear = 0`, `T_env = T0 = 90 C`, so the true grip
//! factor is exactly `f_w(w0)` for the whole case), `start_tyre_wear` [`A6_WEAR0`] (true
//! `g = f_w(0.9) = 0.89`; the contract's "~0.88"), fuel off; the Driver gets the compound
//! brief, `dash = Some(DashReading { tyre_temp_c: [90, 90], fuel_kg: 0, stint_laps:`
//! [`A6_STINT_LAPS`]`, compound_id: 1 })` every tick (what the sensor shows with the tyres held at
//! 90 C) and the spec's `ProfileFamily`. `stint_laps` 47 is the laps since fit that the
//! calibrated wear rate of the most-worn wheel gives for `w = 0.9` (0.7506 per 39 laps -> 46.8 laps);
//! the belief is then `g_prior = 1 - 0.00133 * 47 = 0.9375`, `g_plan = 0.9275` (c_feel 1), an
//! optimistic error of 0.0375 against the true 0.89 (a uniformly worn set as worn as the worst
//! wheel). Speed hold, record windows and criteria are the harness'.
//!
//! Per case class (decided before any run):
//! - **hard failure** (counts as off-track): the run fails (aborted, stopped, non-finite, too
//!   short), or criterion 1 (divergence) or criterion 4 (any wheel contact patch beyond the
//!   limits, or |body slip| >= 0.1 rad) is violated, or criterion 2 (overshoot) exceeds
//!   [`A6_NEAR_FACTOR`] x 0.5 m, or criterion 3 (tracking) exceeds [`A6_NEAR_FACTOR`] x 0.3 m.
//! - **near-miss**: not hard, but criterion 2 (> 0.5 m) or 3 (> 0.3 m) is violated (the "small
//!   failures" of the third ruling, 0.505-0.579 m and 0.318-0.333 m).
//! - **pass**: none of the above.
//!
//! - **A6.hard** (perception on): 0 of 30 hard failures.
//! - **A6.near** (perception on): at most [`A6_MAX_NEAR_MISS`] of 30 near-misses.
//! - **A6.discriminating**: the same 30 cases with `g_plan` forced to 1.0
//!   (`Driver::force_g_plan(Some(1.0))`, test-only feature `grip-belief-override`) show at least
//!   [`A6_DISCRIMINATING_MIN`] case that is not a pass (hard or near-miss). If not, A6 does not
//!   test perception: the verdict is "A6 INVALID, redesign", not a pass.
//!
//! A6 passes only when all three hold.
//!
//! # F7 specs
//!
//! `sim_core::variants::variant_params(1|2|3)` (gt_proto_b, c, d), each with its own racing line
//! (`attach_variant_racing_lines`), same set-up and `race_default()` config as BOTH.
//!
//! # Races (R1, R2, mixed) -- `pb2_acceptance.rs`, `pb2_6a_r1`, `pb2_6a_r2`, `pb2_6a_mixed`
//!
//! The unchanged TASK-4-9/PB-2 runner, seeds (`SEED_R1 = 0x5C00_0001`, `SEED_R2 = 0x4900_0001`,
//! mixed uses `SEED_R2`), 24 cars, 60 simulated minutes, wiring and criteria 1-4, with
//! `ConsumablesConfig::race_default()`. Criterion 5 (new, `docs/phase-6-tyres-fuel.md` section 5):
//! every car has fuel > 0 at the finish, every wheel temperature of every car on every tick is
//! in `[T_env - 1, 150]` C (`T_env` = 30, so [29, 150]), and wear never decreases on any wheel
//! of any car. The R.1a pooled verdict is not part of the 6A race acceptance. Informative only:
//! lap-time spread over the stint, per-car lap-time slope, classification changes.

/// Aoyama grid station of the rolling start [m] (the calibration harness).
pub const GRID_S: f64 = 40.0;
/// Rolling-start speed [m/s].
pub const ROLLING_SPEED_MPS: f64 = 20.0;
/// Solo run length [s] (60 min).
pub const DURATION_S: f64 = 3600.0;
/// Sim ticks per second.
pub const TICKS_PER_S: u64 = 60;
/// Fewer completed laps than this make a slope predicate fail (the run is not a stint).
pub const MIN_LAPS_FOR_SLOPE: usize = 10;

/// Seeds (one per run; none is retried).
pub const SEED_F1: u64 = 0x6AF1_0001;
pub const SEED_F2: u64 = 0x6AF2_0001;
/// F3 / F5 / F6 / F-REP (both models on, gt_proto_a, 60 C start).
pub const SEED_BOTH: u64 = 0x6AF3_0001;
pub const SEED_F4: u64 = 0x6AF4_0001;
/// F7: gt_proto_b, c, d.
pub const SEED_F7: [u64; 3] = [0x6AF7_0001, 0x6AF7_0002, 0x6AF7_0003];

/// F1 slope band [s/lap] (tyre on, fuel off).
pub const F1_SLOPE_LO: f64 = 0.04;
pub const F1_SLOPE_HI: f64 = 0.12;
/// F2 consumption band [kg/lap] (fuel on, tyre off).
pub const F2_CONSUMPTION_LO_KG: f64 = 1.2;
pub const F2_CONSUMPTION_HI_KG: f64 = 1.7;
/// F2 slope band [s/lap].
pub const F2_SLOPE_LO: f64 = -0.06;
pub const F2_SLOPE_HI: f64 = -0.012;
/// F3 slope band [s/lap] (both on); also the F7 slope band.
pub const F3_SLOPE_LO: f64 = -0.02;
pub const F3_SLOPE_HI: f64 = 0.09;

/// F4: start temperature [C], the axle-mean threshold [C], the earliest allowed lap fraction and
/// the end-of-lap-3 deadline (`laps_completed` reaches this).
pub const F4_START_TEMP_C: f64 = 30.0;
pub const F4_AXLE_MIN_C: f64 = 75.0;
pub const F4_MIN_LAP_FRACTION: f64 = 0.3;
pub const F4_DEADLINE_LAPS: u32 = 3;
/// F4 run cap [s] (the run ends at the deadline lap or here).
pub const F4_MAX_S: f64 = 600.0;

/// F5 (axle reading; see the module doc).
pub const F5_AXLE_MEAN_LO_C: f64 = 80.0;
pub const F5_AXLE_MEAN_HI_C: f64 = 100.0;
pub const F5_AXLE_SPREAD_MAX_C: f64 = 15.0;
pub const F5_WHEEL_LAP_MAX_C: f64 = 125.0;

/// F7 wear (most-worn-wheel reading; see the module doc).
pub const F7_WEAR_MEAN_MIN: f64 = 0.40;
pub const F7_WEAR_MAX_MAX: f64 = 0.80;

/// A6.
pub const A6_WEAR0: f64 = 0.9;
pub const A6_TEMP_C: f64 = 90.0;
pub const A6_STINT_LAPS: u32 = 47;
pub const A6_FORCED_G_PLAN: f64 = 1.0;
/// Hard-failure multiple of the criterion 2 / 3 limits (0.5 m, 0.3 m).
pub const A6_NEAR_FACTOR: f64 = 1.5;
pub const A6_MAX_NEAR_MISS: usize = 2;
pub const A6_DISCRIMINATING_MIN: usize = 1;
/// Driver seed of the harness (unchanged).
pub const A6_DRIVER_SEED: u64 = 0xC0DE_5AFE;

/// Evidence directory below the repository root.
pub const EVIDENCE_DIR: &str = "docs/evidence/phase-6a/fixtures";
