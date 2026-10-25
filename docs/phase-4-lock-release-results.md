# Driver front-lock release: results and re-freeze list

2026-10-25. Implements [the Opus contract](phase-4-lock-release.md). Constants (0.15, 0.70, 8 m/s,
3 Driver ticks) were fixed by the contract and not changed after the confirmation runs.

## Implementation

- `crates/sim-driver/src/lock_release.rs`: `release_brake` (the rule), `LockRelease` (4-slot ring
  buffer, 3-tick delay, no RNG) and 8 unit tests.
- `crates/sim-driver/src/driver.rs` (`Driver::update`, after `Controller::update`): reads
  `max(|κ_FL|, |κ_FR|)` from `obs.state.wheels[..].slip_ratio` (the existing read-only
  `VehicleState` borrow, so no new `DriverObservation` field and no `sim-vehicle` change), feeds the
  delay line, and sets `input.brake`. The perceived speed is the stabilisation-path speed
  (`stabilise.speed`, the same speed the brake cap uses).
- The release is applied to the finished Controller output and is not written back into the
  Controller's `prev_brake`, so it never compounds and runs after every cap and rate limit.
- Wiring test `t_drv_lock_release_front_slip_scales_brake_only`
  (`crates/sim-driver/tests/driver.rs`): rear-only slip is bit-identical to no slip, a front lock
  gives exactly 0.70 x the pedal in steady state for either front wheel, the first 3 ticks are
  unreleased, steer and throttle are bit-identical.

## Confirmation: car-5 replica, flag-free, seed 0x5C00_0001, 60 min (216,000 ticks)

Harness: `diag_car5_lockrelease` `DIAG_MODE=none` (stock Driver path, now with the production
release). Baseline: same harness at `af349c3`, run in a throwaway worktree.

| Metric | Baseline (`af349c3`) | With release |
|---|---|---|
| Front lock onsets (slip < −0.9, v > 8) | 291 | 52 |
| Rear lock onsets | 0 | 0 |
| Grass/gravel excursions | 2 (both car 5) | 0 |
| OBB contact onsets | 46 | 46 |
| Laps completed | 841 | 841 |
| Mean lap, all cars [s] | 101.030 | 100.959 |
| Mean of per-car first-10 means [s] | 101.135 | 101.131 |
| Car 5 mean lap, all laps [s] | 102.464 | 100.806 |
| Car 5 hairpin window (ticks 162,100–162,500, s 3,100–3,400): out of limits | true | false |
| Car 5 hairpin window: max abs t [m] | 18.3 | 6.8 |
| Car 5 hairpin window: min slip FL / FR | −1.000 / −1.000 | −1.000 / −0.219 |

- **Departure:** gone. Car 5 no longer leaves the track at the s≈3,300 hairpin.
- **Lock onsets:** 291 → 52 (−82%), not 0. The contract emulation filtered on every 240 Hz
  physics tick with no delay; production uses a 60 Hz Driver tick and a 50 ms tactile delay, and a
  front wheel reaches slip < −0.9 faster than that, so the onset is counted before the release
  acts. The lock is released afterwards. Car 5 still shows a brief FL lock (min −1.000) in the
  window but recovers without leaving the track. Constants were not tuned.
- **Lap time:** the −0.071 s all-car mean difference is almost entirely car 5 (1.658 s x 35 / 841 =
  0.069 s); the other cars change by about 0.002 s.
- **Contacts:** 46 → 46.
- `diag_car5_hairpin` (default 162,500 ticks): 35 front-left lock events, 0 followed by an
  out-of-limits within 15 s, max abs t ≤ 6.0 m. No car 5 event near tick 162,200.

## Re-frozen digests (all tests run by `cargo test --release --workspace`)

Only frozen hashes changed. No behavioural assertion failed or was edited.

| # | Test | File | Old | New | Reason |
|---|---|---|---|---|---|
| 1 | `t_core_task4_4_p1_offline_inactivity_matches_pristine_hash` scenario (a) | `crates/sim-core/tests/task4_4_inactivity.rs` | `0x459a_5faa_115b_f64b` | `0xd408_984b_7cde_2fdd` | solo laps brake with front slip > 0.15 |
| 2 | same, scenario (b) | same | `0xe9d3_4454_6a0a_d982` | `0x50b1_c5b9_37b3_dc83` | same |
| 3 | same, scenario (c) | same | `0x9c9c_44cb_a26c_d220` | `0xd79f_cabe_4fed_3c1c` | same |
| 4 | `fixture_11` (`flag_free_baseline_bitwise`) | `crates/sim-core/tests/blue_flag_b2_fixtures_v2.rs`, constant in `blue_flag_b2/spec_v2.rs` | `0x2c948728897a46db` | `0xe02740c412a5ad08` | flag-free lapping trace includes locking brake zones |
| 5 | `fixture_11` | `blue_flag_b2_fixtures_v3.rs`, `blue_flag_b2/spec_v3.rs` | `0x2c948728897a46db` | `0xe02740c412a5ad08` | same |
| 6 | `fixture_11` | `blue_flag_b2_fixtures_v4.rs`, `blue_flag_b2/spec_v4.rs` | `0x2c948728897a46db` | `0xe02740c412a5ad08` | same |
| 7 | `fixture_11` | `blue_flag_b2_fixtures_v5.rs`, `blue_flag_b2/spec_v5.rs` | `0x2c948728897a46db` | `0xe02740c412a5ad08` | same |
| 8 | `fixture_11` | `blue_flag_b2_fixtures_v6.rs`, `blue_flag_b2/spec_v6.rs` | `0x2c948728897a46db` | `0xe02740c412a5ad08` | same |
| 9 | `fixture_11` | `blue_flag_b2_fixtures_v7.rs`, `blue_flag_b2/spec_v7.rs` | `0x2c948728897a46db` | `0xe02740c412a5ad08` | same |

Unchanged: the v1 fixture-11 digest (`0x2ac1702d75660de0`), `no_signal_golden`, and every other
non-ignored workspace test. Hashes inside `#[ignore]` tests (the preregistered fixture runs
v1–v7 outcomes, Stage C, the other diagnostics) were not re-run or re-frozen here; B2 fixtures
v7 and Stage C are re-run by TASK-4-9 acceptance as the contract states, and the older result
documents keep their old numbers.

## Verification

- `cargo test --release --workspace`: 497 passed, 0 failed.
- `cargo test --release -p sim-driver --features observation`: passed.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (also
  `-p sim-driver --features observation`) and `git diff --check`: clean. To get there,
  three existing read-only diagnostic tests (`diag_car5_hairpin`, `diag_car5_lockrelease`,
  `diag_projection_stage_c`) got a file-level `#![allow(clippy::...)]`, and `cargo fmt` reformatted
  `diag_car5_lockrelease`, `diag_projection_stage_c` and `diag_projection_synth`. No logic change.
