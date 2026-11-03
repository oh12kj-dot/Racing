# Phase 6A acceptance fixtures: preregistration

Status: **PREREGISTERED, NOT RUN.** Committed before any run of F1-F7, A6 or the 6A races.
Contract: `docs/phase-6-tyres-fuel.md` section 5 (with Amendments 1, 2, 2b, 2c, sections 11-12c). Calibration (frozen):
`docs/phase-6a-calibration.md` (`eta_heat` 0.47, `k_wear` 1.81e-8, `deg_per_lap_nominal` 0.00133).
Authoritative spec (seeds, bands, predicates as code constants and doc): `crates/sim-core/tests/phase6a/spec.rs`.
Runner: `crates/sim-core/tests/phase6a_fixtures.rs` (+ `phase6a/lane_change.rs` for A6); races:
`crates/sim-core/tests/pb2_acceptance.rs` (`pb2_6a_*`) on the `pb2_scratch` runner.

After the first run no seed, spec, duration, band, threshold or predicate changes. A failing run keeps its evidence and is
reported as failed; nothing is tuned afterwards. **Stop rule (section 5): failure 1 -> one Opus amendment; failure 2 -> back to the
user.** Each fixture is run once, explicitly (all are `#[ignore]`). All predicates of a test are evaluated and printed even when
one fails; the test asserts afterwards. Evidence: `docs/evidence/phase-6a/fixtures/` (solo, A6) and `target/pb2-accept-6a/` (races).

## 1. Common set-up (solo fixtures)

Aoyama ring, default World (no other cars), `attach_variant_racing_lines`, `set_consumables(Some(config))` before the spawn,
one car `DriverModel::balanced()`, rolling start `s = 40 m` at 20 m/s, `Rng::from_seed(seed)` + `driver_rng(VehicleId(0))` (the
calibration harness set-up). Config base `ConsumablesConfig::race_default()` (70 kg, tyres 60 C, wear 0, calibrated asset).
Laps 3..N are the race-pace laps (lap 1 = partial rolling-start lap). Definitions of slope, axle lap-mean, wheel lap-max,
wear(60 min), off-track tick, recovered delta and consumption are in `spec.rs`.

## 2. Fixtures

| id | run (seed) | config | predicate | band | anchor | amendment reading |
|---|---|---|---|---|---|---|
| F1 | gt_proto_a, 60 min (`0x6AF1_0001`) | tyre on, fuel off | F1.slope | +0.04 .. +0.12 s/lap | GT tyres lose ~1.5-4 s over a 39-lap stint | unchanged |
| F2 | gt_proto_a, 60 min (`0x6AF2_0001`) | fuel on, tyre off | F2.consumption | 1.2 .. 1.7 kg/lap | 0.40-0.55 L/km GT3 | unchanged |
| F2 | " | " | F2.slope | -0.06 .. -0.012 s/lap | 0.010-0.035 s/kg/lap x burn | unchanged |
| F3 | gt_proto_a, 60 min (`0x6AF3_0001`) | both on | F3.slope | -0.02 .. +0.09 s/lap | stints flat to slowly fading | unchanged (calibration run: +0.0276) |
| F4 | gt_proto_a, 600 s (`0x6AF4_0001`) | both on, start 30 C | F4.axles_75 | first tick both **axle means** >= 75 C: laps driven >= 0.3 and tick <= `laps_completed` = 3 | 1-2 laps out-lap, no blankets | **axle, not wheel** (see 3.2) |
| F5 | the F3 run | both on | F5.front_axle, F5.rear_axle | axle lap-mean (laps 3..) in 80 .. 100 C | operating window | **axle, not wheel** (see 3.1) |
| F5 | " | " | F5.axle_spread | hot - cool axle <= 15 C | Amendment 1 (c) | amendment gate |
| F5 | " | " | F5.wheel_lap_max | <= 125 C | Amendment 1 (c) (replaces 130) | amended value |
| F6 | the F3 run | both on | F6.off_track / F6.recovered / F6.fuel | 0 off-track ticks; 0 new `recovered_steps`; fuel > 0 at 60 min | integrity | unchanged |
| F-REP | the F3 run, repeated | " | digest of a second identical run equal | equal | determinism (U9, section 3.4) | additional (Repeatable) |
| F7 | gt_proto_b, c, d, 60 min (`0x6AF7_0001/2/3`) | both on | F7.<spec>.slope | F3 band | independent of calibration | unchanged |
| F7 | " | " | F7.<spec>.wear | wear mean >= 0.40 and wear max <= 0.80 | Amendment 2c | **most-worn wheel** (see 3.3) |
| A6 | phase-5 lane-change harness, 30 cases | worn tyres w0 0.9 (g = 0.89), perception on | A6.hard | 0 of 30 hard failures | section 5 | classes defined in `spec.rs` |
| A6 | " | " | A6.near | <= 2 of 30 near-misses | section 5 | " |
| A6 | " | `g_plan` forced to 1.0 | A6.discriminating | >= 1 of 30 not a pass, else A6 INVALID (redesign, not a pass) | section 5 | needs the test hook (4) |
| R1/R2/mixed | 24 cars, 60 min, seeds `0x5C00_0001`, `0x4900_0001`, `0x4900_0001` (mixed) | `race_default()` | criteria 1-4 unchanged | as the current preregistration | section 5 Race | unchanged |
| R1/R2/mixed | " | " | criterion 5 | every car fuel > 0 at the finish; every wheel T in [29, 150] C on every tick; wear never decreases | section 5 Race | unchanged |

Informative only (no predicate): the F3 / F4 / F7 per-wheel lap-means and per-wheel times to 75 C; per-lap tables (lap time, fuel
and L/lap, per-wheel T mean and max, wear, g, `g_plan`, `c_feel`, slide events) in the JSON evidence; race lap-time spread over the
stint, per-car lap-time slope and classification (laps, s) rank changes (M6 evidence); all A6 case rows.

## 3. Where an amendment changes the meaning of a section 5 band

1. **F5 (axle, wheel lap-max 125).** Section 5 says "lap-mean T per wheel 80..100 C; max <= 130 C". Amendments 1 (c) and 2 gate
   the calibrated model on the **axle lap-mean** (cooler axle >= 80 C, spread <= 15 C) and on the **wheel lap-max <= 125 C**. The
   calibrated run (`docs/evidence/phase-6a/a2c-calibration-eta0.47-kw1.81e-8-60min.txt`) has FL 79.0 C and RR 101-102 C at
   steady state (front axle 85.3 C, rear 96.4 C): a per-wheel 80..100 band cannot hold for the calibrated asset by construction.
   The per-wheel means are recorded, not gated. Cite: section 11 (c), section 12.
2. **F4 (axle).** Section 5 says "all four wheels >= 75 C by end of lap 3". The same state saturates FL at 79 C (FL lap-mean 73.9 C
   in lap 3 even from a 60 C start), so a per-wheel 75 C from 30 C by lap 3 is not reachable. F4 is read on the axle means (the
   quantity the dash reports and the amendments gate). **Known risk stated before the run:** a first-order estimate
   (tau about 164 s, front axle steady 85.3 C) gives the front axle about 75 C at the end of lap 3 (borderline). This is a
   judgement of the preregistration author, not dictated verbatim by an amendment; it is flagged for the Opus audit.
3. **F7 wear (most-worn wheel).** Section 5 says "wear(60 min) 0.4..0.8". Amendment 2c (section 12c): life is set by the most-worn
   wheel; gate `max w <= 0.80`, four-wheel mean reported with floor `>= 0.40`. F7: mean >= 0.40 and max <= 0.80 (calibration
   point for gt_proto_a: max 0.7506, mean 0.5169, so the margin to 0.80 on b/c/d is small; stated, not tuned).

## 4. A6 harness and the test hook

Harness: `controller_high_speed_stability.rs` (30 cases, criteria 1-4) copied to `phase6a/lane_change.rs` with only these changes:
physical vehicle via `Vehicle::new_with_init` (calibrated compound made constant-grip: `eta_heat = c_flex = k_wear = 0`,
`T_env = T0 = 90 C`, wear 0.9 -> true g = f_w(0.9) = 0.89, fuel off); Driver gets the compound brief, the constant dash
(`[90, 90]` C, fuel 0, `stint_laps` 47) and the spec's `ProfileFamily`. `stint_laps` 47 = laps since fit for w = 0.9 at the
calibrated most-worn-wheel rate (0.7506 / 39 laps), giving `g_plan = 1 - 0.00133 x 47 - 0.01 = 0.9275` (optimistic by 0.0375 vs
the true 0.89). Classes: hard (run failure, divergence, wheel out or |slip| >= 0.1 rad, overshoot > 0.75 m, tracking > 0.45 m),
near-miss (overshoot > 0.5 m or tracking > 0.3 m, within 1.5x), pass.

**Hook:** `Driver::force_g_plan(Option<f64>)`, compiled only with the sim-driver cargo feature `grip-belief-override` (off by
default; enabled only through `sim-core`'s dev-dependency). It replaces `g_plan` after the belief is formed; with the feature off
(or `None`) no operation changes: bitwise off path. Needs Opus awareness in the 6A audit (sim-driver is an ADR-0013 unfrozen crate).

## 5. Races

`pb2_6a_r1`, `pb2_6a_r2`, `pb2_6a_mixed` in `pb2_acceptance.rs` (existing tests untouched; `RunOptions` gained a
`consumables` field, `None` in the existing helper). The runner applies `World::set_consumables` before the spawn and adds a
read-only observer and criterion 5; with `consumables: None` nothing differs. The R.1a pooled verdict (off-path overtaking gate) is
not part of the 6A race acceptance. Each test asserts criteria 1-5 after printing all.

## 6. Commands (run each once, in the background for the races)

```bash
# solo fixtures + A6: all at once (about 4 minutes), one test at a time
cargo test --release -p sim-core --test phase6a_fixtures -- --ignored --nocapture --test-threads=1
# or one by one: f1_tyre_only (15 s), f2_fuel_only (15 s), f3_f5_f6_both_on (30 s, two runs),
#   f4_cold_start (2 s), f7_other_specs (45 s), a6_grip_perception_robustness (1-2 min)
cargo test --release -p sim-core --test phase6a_fixtures -- --ignored --nocapture --exact f1_tyre_only

# races (each about 7-10 minutes; the off-path races took 6-8 minutes), sequential, background
cargo test --release -p sim-core --test pb2_acceptance -- --ignored --nocapture --test-threads=1 pb2_6a_r1
cargo test --release -p sim-core --test pb2_acceptance -- --ignored --nocapture --test-threads=1 pb2_6a_r2
cargo test --release -p sim-core --test pb2_acceptance -- --ignored --nocapture --test-threads=1 pb2_6a_mixed
```

Wall times are estimates (60 min solo = about 15 s in the calibration harness; off-path 24-car races 360-460 s in
`target/pb2-accept/*.summary.txt`). Then one bounded Opus audit (section 6) with: diff, contract, `cargo test --release`,
U1-U11, calibration values, these results.

## 7. Checks done at preregistration (no fixture run)

`cargo test --release --workspace` (fixtures ignored) passes, goldens unchanged; evaluator functions have ordinary unit tests on
synthetic data (slope from lap 3, axle means, inclusive bands, F4 timing, A6 classes); rustfmt and clippy clean on the new files.

## Opus pre-run ruling (2026-11-03, before any run)

1. F5 per axle: APPROVED WITH NOTES — this reading was written after the calibration data was seen;
   that stays stated in the evidence. Per-wheel lap-means are reported as information only.
2. F4 on axle means: APPROVED WITH NOTES — a narrow miss is reported as FAIL; no retuning and no
   re-reading after the run.
3. F7 wear (mean >= 0.40, most-worn wheel <= 0.80, §12c): APPROVED.
4. `force_g_plan` hook behind the `grip-belief-override` feature: APPROVED.
5. A6 setup and near-miss classes: APPROVED. An INVALID discriminating check means redesign, not a pass.

Fit to run once.
