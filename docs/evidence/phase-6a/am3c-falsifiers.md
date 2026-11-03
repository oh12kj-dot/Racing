# Phase 6A Amendment 3c falsifiers (docs/phase-6-tyres-fuel.md §13c), code 83b3da3

Result: **falsifier 4 (dev races) FAILED. Stop. No run-2 preregistration, no run 2. Return to Opus.**

| # | Falsifier | Result |
|---|---|---|
| 1 | (A) calibration harness, (W) inert: lap rows identical to `a2c-calibration-eta0.47-kw1.81e-8-60min.txt` (times, T, g, g_plan, slides), wear exactly half (max 0.3797 vs 0.7594, mean 0.2617 vs 0.5233) | PASS (`am3c/falsifier1-A-only-calibration.txt`) |
| 2 | (B) fuel-only unit test; (W) unit tests (u=0 same as old margin, non-increasing in abs(T-T_opt)); `cargo test --release --workspace` green, goldens unchanged | PASS |
| 3 | dev races 60 min on held-out seeds | see below |
| 4 | run-1 seeds R1/R2 to tick 6000: no wheel > 1 m beyond the limits (disclosed peek) | PASS (`lap1-peek-beyond.txt`: none, both) |

Note on the order: the (A)-only run was made with (W) temporarily neutralised in the working copy (u multiplied by 0), then restored; the committed code has (W).
One existing test (`u7_friction_limit_scales_with_grip_factor`) used wear 0.9 for g = 0.89 at d_w 0.10; it now uses wear 0.55 (same g) because d_w is 0.20.
Test-side only: `PB2_6A_SEED` (hex) env override in `go_6a` (default unchanged).

## Dev races (6A on, 60 min; criteria 1-5; hottest-wheel lap-mean <= 115 C; most-worn wheel < 0.80)

| Race | Seed | Crit 1 | Crit 2/3/4 | Crit 5 | hottest lap-mean | most-worn wheel |
|---|---|---|---|---|---|---|
| R1 | 0x5C00_0002 | **FAIL**: 2517 wheel points / 714 car-ticks > 1 m beyond; worst 10.4 m (car 12, tick 214694, s 2151) | PASS | PASS (T 59.4..113.7, min fuel 9.04 kg) | 111.7 C (car 6 lap 39) PASS | 0.500 RR PASS |
| R2 | 0x4900_0002 | **FAIL**: 6479 / 1899 car-ticks; worst 16.1 m (car 10, tick 191779, s 2157) | PASS (1 flag) | PASS (59.4..113.0, 9.23 kg) | 111.2 C PASS | 0.493 PASS |
| mixed | 0x4900_0002 | PASS (0) | PASS | PASS (59.4..113.1, 9.00 kg) | 111.2 C PASS | 0.504 PASS |

Reading (facts): the thermal and wear targets of §13c are met with margin (no lap-mean above 112 C, no wheel above 0.51 wear, T never above 114 C),
and lap 1 is clean. The remaining failures are few events, all in the late race (ticks 148k-215k) at the same corner as the lap-1 exits
(s about 2050-2060, onsets at 26-30 m/s, first touching the limit by 0.00-0.06 m, then rejoin). Onsets (first beyond-limits tick after 12000):
R1 car 19 @148803, car 12 @214348; R2 car 10 @191306, car 19 @205054; mixed none. Beyond car-ticks by owner in R1 / R2:
Scenario+rejoin 527 / 1597, Reference+rejoin 133 / 112, SideClearance+rejoin 40 / 182, Reference 14 / 8.
Digests: R1 0x8f399d54c0ee0733, R2 0x3ce7139b50e106b6. Full logs: `target/am3c/`.
