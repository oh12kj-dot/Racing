# Phase 6A acceptance fixtures: preregistration (run 2)

Status: **RUN 2 PREREGISTERED, NOT RUN.** Committed before any run-2 run. Run 1 (a6fb093, run 2026-11-03) failed
(`docs/phase-6a-fixtures-results-run1.md`); Amendment 3 (`docs/phase-6-tyres-fuel.md` §13, §13b, §13c, §13d) changed the asset, the
driver belief, some fixture definitions and the 6A race criterion 1. This file is the run-2 registration.
Contract: `docs/phase-6-tyres-fuel.md` section 5 with Amendments 1, 2, 2b, 2c, 3. Calibration:
`docs/phase-6a-calibration.md` (`eta_heat` 0.47, `deg_per_lap_nominal` 0.00133; **`k_wear` 0.905e-8 and `d_w` 0.20 since Amendment 3 (A)**,
which halves the wear exactly and doubles the grip loss per wear, so every pre-cliff grip trajectory of run 1 is reproduced).
Authoritative spec (seeds, bands, predicates as code constants and doc): `crates/sim-core/tests/phase6a/spec.rs`.
Runner: `crates/sim-core/tests/phase6a_fixtures.rs`; races: `crates/sim-core/tests/pb2_acceptance.rs` (`pb2_6a_*`) on the `pb2_scratch` runner.

## What was written when (stated explicitly)

- **Written after run 1:** the F4' gate, the F7 wear gate (max ≤ 0.50, mean ≥ 0.20), A6' (§13 E), (A) the wear re-anchor, (B) the fuel-only belief.
- **Written after dev data (held-out seeds, seen before this registration):**
  - (W), the window-uncertainty margin (§13c): written after D3 (`docs/evidence/phase-6a/d3/summary.md`).
  - Dev races with 6A on, 60 min: R1 `0x5C00_0002`, R2 `0x4900_0002`, mixed `0x4900_0002`
    (`docs/evidence/phase-6a/am3c-falsifiers.md`).
  - The **lap-1 peek**: the run-1 seeds R1/R2 run to tick 6000 only (a window already observed in full by run 1 and the D3
    diagnostics).
- **Race criterion 1b was written after seeing the dev-race data** (2 / 2 / 0 excursion onsets, all at one corner exit, s about
  2050-2060), under the user's standing realism guidance (judge incidents as probabilities against real racing, not as zero). It is an
  acceptance change; **the user is informed of it** and it is stated again in the run-2 results.
- Everything else (seeds, F1/F2/F3/F5/F6/F-REP bands, race seeds and criteria 2-5) is unchanged from run 1.

**Stop rule (section 5): this is run 2; any failure goes back to the user.** Each fixture is run once, explicitly (all are `#[ignore]`), no
tuning, no rerun. All predicates of a test are evaluated and printed even when one fails; the test asserts afterwards. Evidence:
`docs/evidence/phase-6a/fixtures-run2/` (solo, A6'), `docs/evidence/phase-6a/run2/` (race summaries) and `target/pb2-accept-6a/` (full race logs).

## 1. Common set-up (solo fixtures)

Aoyama ring, default World (no other cars), `attach_variant_racing_lines`, `set_consumables(Some(config))` before the spawn,
one car `DriverModel::balanced()`, rolling start `s = 40 m` at 20 m/s, `Rng::from_seed(seed)` + `driver_rng(VehicleId(0))` (the
calibration harness set-up). Config base `ConsumablesConfig::race_default()` (70 kg, tyres 60 C, wear 0, calibrated asset).
Laps 3..N are the race-pace laps (lap 1 = partial rolling-start lap). Definitions of slope, axle lap-mean, wheel lap-max,
wear(60 min), off-track tick, recovered delta and consumption are in `spec.rs`.

## 2. Fixtures

| id | run (seed) | config | predicate | band | status vs run 1 |
|---|---|---|---|---|---|
| F1 | gt_proto_a, 60 min (`0x6AF1_0001`) | tyre on, fuel off | F1.slope | +0.04 .. +0.12 s/lap | unchanged |
| F2 | gt_proto_a, 60 min (`0x6AF2_0001`) | fuel on, tyre off | F2.consumption | 1.2 .. 1.7 kg/lap | unchanged |
| F2 | " | " | F2.slope | -0.06 .. -0.012 s/lap | band unchanged; now exercises (B) (fuel-only belief, mass plan) |
| F3 | gt_proto_a, 60 min (`0x6AF3_0001`) | both on | F3.slope | -0.02 .. +0.09 s/lap | unchanged |
| F4' | gt_proto_a, 600 s (`0x6AF4_0001`) | both on, start 30 C | F4p.off_track, F4p.recovered | 0 off-track ticks; 0 new `recovered_steps` | **replaces F4**; the 75 C axle timing is information only (lumped-model limit) |
| F5 | the F3 run | both on | F5.front_axle, F5.rear_axle | axle lap-mean (laps 3..) in 80 .. 100 C | unchanged |
| F5 | " | " | F5.axle_spread | hot - cool axle <= 15 C | unchanged |
| F5 | " | " | F5.wheel_lap_max | <= 125 C | unchanged |
| F6 | the F3 run | both on | F6.off_track / F6.recovered / F6.fuel | 0 off-track ticks; 0 new `recovered_steps`; fuel > 0 at 60 min | unchanged |
| F-REP | the F3 run, repeated | " | digest of a second identical run equal | equal | unchanged |
| F7 | gt_proto_b, c, d, 60 min (`0x6AF7_0001/2/3`) | both on | F7.<spec>.slope | F3 band | unchanged |
| F7 | " | " | F7.<spec>.wear | **wear max <= 0.50 and wear mean >= 0.20** | changed (§13 E): one stint uses at most half the design life of a double stint |
| A6' | gt_proto_a solo, 3 laps from the rolling start (`0x6AA6_0001`) | constant-grip compound (`eta_heat = c_flex = k_wear = 0`, `T_env = T0 = 90 C`), fuel off, `start_tyre_wear` 0.55, `start_stint_laps` 83 | A6.hard.off_track, A6.hard.recovered | 0 off-track ticks; 0 new `recovered_steps` (perception on) | **replaces the lane-change harness A6** |
| A6' | same, `force_g_plan(Some(1.0))` | " | A6.discriminating | >= 1 off-track tick in laps 1-3, else A6 INVALID (= failure) | " |
| R1/R2/mixed | 24 cars, 60 min, seeds `0x5C00_0001`, `0x4900_0001`, `0x4900_0001` (mixed) | `race_default()` | **criterion 1a: zero tolerance** | non-finite car-ticks 0; recoveries 0; Suspect lap crossings 0; on-track reference projections with \|g\| > 1e-6 m 0 | split of criterion 1 (§13d), 6A races only |
| R1/R2/mixed | " | " | **criterion 1b: excursion episodes** | <= 6 episodes per race; each episode ends within 60 s; none open at the finish | new (§13d), written after the dev data |
| R1/R2/mixed | " | " | criteria 2, 3, 4 | unchanged | unchanged |
| R1/R2/mixed | " | " | criterion 5 | fuel > 0 at the finish; every wheel T in [29, 150] C; wear never decreases | unchanged |

**1b definition (binding, §13d; the tie-breaks below are fixed here, before the run).** An episode starts when any wheel contact point is
more than 1 m beyond the limits (`WHEEL_BEYOND_LIMITS_M`). It ends when all four wheels have been within the limits for 60 consecutive
ticks. Episodes of the same car less than 5 s (300 ticks) apart (from the last tick with a wheel outside the limits to the next start) are
merged. The duration of an episode runs from its start to its last tick with a wheel outside the limits; > 60 s fails. An episode not
confirmed ended at the finish is open and fails. Car-ticks beyond and the worst distance beyond are information. The Phase 4/5 off-path
races keep criterion 1 exactly as it was (`Integrity::split_1a_1b` is only set when consumables are on).

Informative only (no predicate): per-wheel lap-means and per-wheel times to 75 C of F3 / F4' / F7; per-lap tables (lap time, fuel and
L/lap, per-wheel T mean and max, wear, g, `g_plan`, `c_feel`, slide events) in the JSON evidence; the F4 axle-75 timing; race lap-time
spread, per-car lap-time slope, classification (laps, s) rank changes (M6 evidence); race car-ticks beyond the limits.

## 3. Where an amendment changes the meaning of a section 5 band

1. **F5 (axle, wheel lap-max 125)** (Amendments 1 (c), 2): unchanged reading; per-wheel lap-means recorded, not gated.
2. **F4' (cold start)** (§13 E): the lumped single-node tyre crosses 75 C at about 1.7 tau (about 3 laps) by construction; the 1-2 lap
   anchor is a tread-surface quantity a two-node model (Phase 7) would have. The gate is the safety content of a cold start.
3. **F7 wear** (§13 E): with (A) a 60-min stint is half a double stint (§3.2 anchor "a 60-min stint ends before the cliff").

## 4. A6' and the test hooks

A6' replaces the run-1 lane-change harness (that harness ran on straights with tiny lateral demand, so an 11 % grip deficit never bound;
30/30 passes and 0/30 under `force_g_plan(1.0)` made it INVALID). A6' drives full laps on the F-fixture set-up so the grip deficit has to
be absorbed in corners. True grip `g = 1 - 0.20 x 0.55 = 0.89` (pre-cliff); the dash shows `stint_laps` = `laps_completed` +
`ConsumablesConfig::start_stint_laps` (83; default 0, bitwise unchanged), so `g_plan = 1 - 0.00133 x 83 - 0.01 = 0.880`. With
the window at 90 C the (W) margin is 0.

**Hooks:** `Driver::force_g_plan(Option<f64>)` (sim-driver feature `grip-belief-override`, off by default, enabled only through
`sim-core`'s dev-dependency; with the feature off or `None` no operation changes) and `World::driver_mut_for_tests` (doc-hidden accessor;
never called by the runtime; exposes no Transform/Position/Velocity). The latter is new for A6'. Both need Opus awareness in the 6A audit.

## 5. Races

`pb2_6a_r1`, `pb2_6a_r2`, `pb2_6a_mixed` in `pb2_acceptance.rs`. The runner applies `World::set_consumables` before the spawn and adds a
read-only observer and criterion 5; with `consumables: None` nothing differs and criterion 1 is the unchanged one. With consumables on,
criterion 1 is reported as 1a (runner number 1) and 1b (runner number 11). The R.1a pooled verdict is not part of the 6A race acceptance.
Each test asserts 1a, 1b, 2-5 after printing all.

## 6. Commands (run each once, in the background for the races)

```bash
# solo fixtures + A6': one test at a time (about 4 minutes)
cargo test --release -p sim-core --test phase6a_fixtures -- --ignored --nocapture --test-threads=1
# races (about 20 minutes each when three run in parallel), background
cargo test --release -p sim-core --test pb2_acceptance -- --ignored --nocapture --test-threads=3 pb2_6a_r1 pb2_6a_r2 pb2_6a_mixed
```

## 7. Checks done at preregistration (no fixture run)

- Falsifiers of §13c: (A) calibration identical lap times/temperatures and exactly half the wear; (B), (W) unit tests; dev races on held-out
  seeds; lap-1 peek (`docs/evidence/phase-6a/am3c-falsifiers.md`). Falsifier 3 (dev races, criterion 1 as in run 1) failed; §13d ruled
  criterion 1a/1b for the 6A races; 1b evaluated on the dev races: `docs/evidence/phase-6a/am3d-dev-1b.md`.
- `cargo test --release --workspace` (fixtures and races ignored) passes, goldens unchanged.
