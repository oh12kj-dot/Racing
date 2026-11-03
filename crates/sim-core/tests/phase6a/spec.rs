//! Preregistered Phase 6A acceptance fixtures (ADR-0013, `docs/phase-6-tyres-fuel.md` section 5,
//! `docs/phase-6a-fixtures.md`).
//!
//! COMMITTED BEFORE ANY RUN OF THE RUNNER (`phase6a_fixtures.rs`, and the 6A race tests of
//! `pb2_acceptance.rs`). After the first run no seed, spec, duration, band, threshold or
//! predicate in this file may change. A failing run keeps its evidence and is reported as
//! failed; nothing is tuned afterwards. Stop rule (section 5): failure 1 -> one Opus amendment;
//! failure 2 -> back to the user.
//!
//! # RUN 2 PREREGISTRATION (Amendment 3, `docs/phase-6-tyres-fuel.md` 13, 13b, 13c, 13d)
//!
//! This file was rewritten AFTER run 1 (`docs/phase-6a-fixtures-results-run1.md`, 0c02771) and
//! committed before run 2. It states what changed and when it was written:
//! - Asset (A): `k_wear` 0.905e-8 /J and `d_w` 0.20 (13 A). Driver: (B) fuel-only belief and
//!   (W) window-uncertainty margin (13 B, 13c). (C) is dropped.
//! - The F4 / F7 / A6 definitions below (F4', F7 wear max 0.50 / mean 0.20, A6') were written
//!   after run 1, from run-1 evidence (13 E). (W) and the race criterion 1a/1b were written
//!   after the dev races.
//! - Held-out dev seeds were used between the runs: R1 `0x5C00_0002`, R2 and mixed
//!   `0x4900_0002` (60 min, 6A on, criteria 1-5), and the run-1 seeds R1/R2 were run to tick 6000
//!   only (the "lap-1 peek"; run 1 and the D3 diagnostics had already observed that window in
//!   full). These dev data were seen before this registration.
//! - Race criterion 1b (excursion episodes, a rate) was written after seeing the dev-race data
//!   (2 / 2 / 0 onsets, all at one corner exit, s about 2050-2060), under the user's realism
//!   guidance (judge incidents as probabilities against real racing, not as zero). The user is
//!   informed of it as an acceptance change.
//! - Stop rule: this is run 2; any failure goes back to the user.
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
//!   wear 0) with the calibrated asset (`eta_heat` 0.47, `k_wear` 0.905e-8, `d_w` 0.20 --
//!   Amendment 3 (A); `deg_per_lap_nominal` 0.00133 unchanged).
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
//! - **F4' (cold start; replaces F4, Amendment 3 (E)).** A lumped single-node tyre with
//!   tau about 170 s crosses 75 C at about 1.7 tau (about 3 laps) by construction; the 1-2 lap
//!   anchor is a tread-surface quantity this model does not have (a two-node tyre is a Phase 7
//!   item). The 75 C timing (axle means, laps 0.3.. and by the end of lap 3) is INFORMATION ONLY.
//!   The gate is the safety content of a cold start: over the 600 s run from 30 C, 0 off-track
//!   ticks and 0 new `recovered_steps`.
//! - **F7 wear (most-worn wheel; Amendment 3 (E)).** Section 5 said "wear(60 min) 0.4..0.8".
//!   With the wear scale re-anchored (A) a 60-min stint is half a double stint: the gate is
//!   `wear_max <= 0.50` (one stint uses at most half the design life of a double stint) and
//!   `wear_mean >= 0.20` (the former floor x 1/2), for each of b, c, d. The slope band is
//!   unchanged.
//! - F1, F2, F3, F5 (axle reading), F6 and F-REP are unchanged. F2 now exercises (B): the fuel-only
//!   belief gives `g_plan` 1.0 and `m_plan = m_dry + fuel`; its band is unchanged.
//!
//! # Predicates (all are evaluated in every test; a test asserts them after printing all)
//!
//! | id | fixture | predicate |
//! |---|---|---|
//! | F1.slope | F1 | slope in [`F1_SLOPE_LO`, `F1_SLOPE_HI`] s/lap |
//! | F2.consumption | F2 | consumption in [`F2_CONSUMPTION_LO_KG`, `F2_CONSUMPTION_HI_KG`] kg/lap |
//! | F2.slope | F2 | slope in [`F2_SLOPE_LO`, `F2_SLOPE_HI`] s/lap |
//! | F3.slope | BOTH | slope in [`F3_SLOPE_LO`, `F3_SLOPE_HI`] s/lap |
//! | F4p.off_track, F4p.recovered | F4' | over the 600 s cold start: 0 off-track ticks; 0 new `recovered_steps` (the old F4.axles_75 timing is information only) |
//! | F5.front_axle, F5.rear_axle | BOTH | axle lap-mean in [`F5_AXLE_MEAN_LO_C`, `F5_AXLE_MEAN_HI_C`] |
//! | F5.axle_spread | BOTH | hot axle - cool axle <= [`F5_AXLE_SPREAD_MAX_C`] |
//! | F5.wheel_lap_max | BOTH | wheel lap-max (laps 3..N) <= [`F5_WHEEL_LAP_MAX_C`] |
//! | F6.off_track | BOTH | off-track ticks == 0 |
//! | F6.recovered | BOTH | recovered delta == 0 |
//! | F6.fuel | BOTH | fuel at the end of the run > 0 |
//! | F-REP | BOTH | a second identical run has the same trace digest (Repeatable) |
//! | F7.<spec>.slope | F7 | slope in the F3 band, spec in {b, c, d} |
//! | F7.<spec>.wear | F7 | `wear_mean >= `[`F7_WEAR_MEAN_MIN`] and `wear_max <= `[`F7_WEAR_MAX_MAX`] |
//! | A6.hard.off_track, A6.hard.recovered, A6.discriminating | A6' | see below |
//!
//! F3, F5, F6 and F-REP are one 60-minute run ("BOTH"), repeated once for F-REP.
//!
//! # A6': grip-perception robustness on a full-lap solo run (replaces the lane-change harness)
//!
//! The run-1 harness ran on straights with tiny lateral demand, so an 11 % grip deficit never
//! bound (13). A6' is a solo gt_proto_a on the F-fixture set-up (rolling start, `balanced()`),
//! [`A6_LAPS`] laps from the rolling start (stop when `laps_completed` reaches 3), with a
//! constant-grip compound (`eta_heat = c_flex = k_wear = 0`, `T_env = T0 =` [`A6_TEMP_C`]), fuel
//! off, `start_tyre_wear` [`A6_START_WEAR`] (true `g = 1 - 0.20 x 0.55 = 0.89`, pre-cliff) and
//! `ConsumablesConfig::start_stint_laps` [`A6_START_STINT_LAPS`] (laps for a four-wheel mean of
//! 0.55 at the calibrated mean rate 0.2585/39 per lap), so `g_plan = 1 - 0.00133 x 83 - 0.01 =
//! 0.880` (u = 0 at 90 C). Seed [`SEED_A6`].
//!
//! - **A6.hard** (perception on): 0 off-track ticks and 0 new `recovered_steps`.
//! - **A6.discriminating**: the same run with `Driver::force_g_plan(Some(1.0))` (test-only
//!   feature `grip-belief-override`) has at least [`A6_DISCRIMINATING_MIN_TICKS`] off-track tick
//!   in laps 1-3; otherwise A6' does not test perception: "A6 INVALID, redesign" (= failure).
//!
//! A6' passes only when all hold.
//!
//! # F7 specs
//!
//! `sim_core::variants::variant_params(1|2|3)` (gt_proto_b, c, d), each with its own racing line
//! (`attach_variant_racing_lines`), same set-up and `race_default()` config as BOTH.
//!
//! # Races (R1, R2, mixed) -- `pb2_acceptance.rs`, `pb2_6a_r1`, `pb2_6a_r2`, `pb2_6a_mixed`
//!
//! The unchanged TASK-4-9/PB-2 runner, original seeds (`SEED_R1 = 0x5C00_0001`,
//! `SEED_R2 = 0x4900_0001`, mixed uses `SEED_R2`), 24 cars, 60 simulated minutes, wiring and
//! criteria 2-4, with `ConsumablesConfig::race_default()`. The Phase 4/5 off-path races keep
//! criterion 1 unchanged; **only the 6A races judge it as 1a and 1b (13d)**:
//!
//! - **1a, integrity, zero tolerance:** non-finite car-ticks, recoveries, Suspect lap
//!   crossings, and on-track reference projections with |g| > 1e-6 m.
//! - **1b, excursions, a rate:** an episode starts when any wheel is > 1 m beyond the limits;
//!   it ends when all four wheels have been within the limits for 60 ticks; episodes of the same
//!   car less than 5 s (300 ticks) apart are merged (measured from the last tick with a wheel
//!   outside the limits). Gate per 60-min race: at most 6 episodes; every episode ends within
//!   60 s (its duration runs from its start to its last tick outside the limits); none is open
//!   at the finish. Contacts are judged by criteria 2 and 4. Car-ticks and the worst distance
//!   beyond are information only.
//!
//! Criterion 5 (`docs/phase-6-tyres-fuel.md` section 5): every car has fuel > 0 at the finish,
//! every wheel temperature of every car on every tick is in `[T_env - 1, 150]` C (so [29, 150]),
//! and wear never decreases on any wheel of any car. The R.1a pooled verdict is not part of the
//! 6A race acceptance. Informative only: lap-time spread over the stint, per-car lap-time slope,
//! classification (laps, s) rank changes.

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
/// A6' (solo, 3 laps).
pub const SEED_A6: u64 = 0x6AA6_0001;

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

/// F7 wear (Amendment 3 (E); most-worn-wheel reading, see the module doc).
pub const F7_WEAR_MEAN_MIN: f64 = 0.20;
pub const F7_WEAR_MAX_MAX: f64 = 0.50;

/// A6' (see the module doc).
pub const A6_TEMP_C: f64 = 90.0;
pub const A6_START_WEAR: f64 = 0.55;
pub const A6_START_STINT_LAPS: u32 = 83;
pub const A6_LAPS: u32 = 3;
/// Safety cap on the A6' run length [s] (3 laps take about 5 min).
pub const A6_MAX_S: f64 = 900.0;
pub const A6_FORCED_G_PLAN: f64 = 1.0;
pub const A6_DISCRIMINATING_MIN_TICKS: u64 = 1;

/// Evidence directory below the repository root. Run 2 writes to its own directory so the run-1
/// evidence stays untouched.
pub const EVIDENCE_DIR: &str = "docs/evidence/phase-6a/fixtures-run2";
