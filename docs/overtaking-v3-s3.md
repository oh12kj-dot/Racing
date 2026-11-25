# Overtaking v3 S3: the time-optimal reference line (Opus contract, 2026-11-26)

Not a frozen crate (`sim-core`). Switch `World::set_optimal_lines_enabled` (default `false`, bitwise off; the flag must be set before the lines are attached).

## Change

- `RacingLine::generate_optimal(track, params, step)`: the reference line plus a cubic B-spline of lateral offsets, clamped 0.3 m inside the white-line bounds of the car's centre, then the speed profile.
  The offsets are **baked** in `crates/sim-core/src/baked_lines.rs` (generated), keyed by the hash of the track (geometry and widths sampled at 1 m) and of the spec (parameters). No entry: an error, not a fallback.
  The data is in code, so native, WASM and FFI are the same.
- Tool: `crates/sim-core/tests/bake_lines.rs` (ignored): coordinate descent on the profile lap time plus a curvature-rate cost, for knots 25 and 40 m and weights 0.003 / 0.01 / 0.02; the config with the fastest **driven** lap
  (S1 tyre, S2 law, mean of paces 0.4, 0.65, 0.9) is written. The knots in the grid straight (180 m before to 20 m after the line) stay at zero.
- Rebaked after S5 (the calibration changes the spec).

## Rows (frozen before code)

1. Off: `test-fast` 0 failed, nothing re-frozen. On without an entry: error (unit test).
2. Deterministic: two builds of the line give the same bits; the hash of an unchanged track and spec does not change between builds (unit test).
3. Driven laps, every spec of the four: faster than with the minimum-curvature line at every pace (S1, S2 on). The S0 experiment (one spec) gave 2.7 s.
4. Definition of the racing line (design row S3): no constant offset of 2, 3 or 4 m inside held from 180 m before the zone to the apex, at the same driving, is faster than the line by more than one tick
   (1/60 s) 300 m after the apex, in T2, T3 and the hairpin, pace 0.65 and `skill` as normal. Not met at S0 (0.22 s at the hairpin).
5. The car stays within the limits and the largest distance from the line is at most 1.3 m (S2 measured 1.2).
6. Grid: 24 slots placed without error on every spec's line.

## Result (2026-11-26): rows 1, 2, 3, 6 pass; rows 4 and 5 FAIL

- Row 1: 892 passed, 0 failed, nothing re-frozen. Row 2: pass. Row 6: pass (24 slots on all four lines).
- Row 3 pass: driven laps (pace 0.4 / 0.65 / 0.9) A 85.12 / 84.12 / 83.40 against 87.37 / 86.57 / 85.85; B 84.58 / 83.63 / 83.22 against 87.13 / 86.32 / 85.65; C 85.17 / 84.22 / 83.53 against 87.32 / 86.58 / 85.83;
  D 84.83 / 83.85 / 83.38 against 87.38 / 86.58 / 85.78. About 2.4 s faster everywhere.
- 25 m knots: lines the car does not follow (7-9 m from the line, some laps off the track); measured once, dropped (the tool keeps 40 m only).
- **Row 4 FAIL** (spec A, pace 0.65), time 300 m after the apex against the line: T2 2 m -0.017 s (one tick is 0.0167), 3 m +0.17, 4 m +0.57; T3 0.00 / +0.03 / +0.23; **hairpin -0.15 / -0.15 / -0.10 s**. At the
  hairpin the inside is still faster: the line there is not time-optimal for the driven car (40 m knots against a radius of about 18 m, and the profile, not the driven lap, is optimised).
- **Row 5 FAIL**: largest distance from the line 1.37 m (A, pace 0.9) and 1.48 m (C, pace 0.4) against 1.3; B 1.11, D 1.13. No excursion.
- Next (preregistered before it runs, Opus): the polish the design names, coordinate descent on the **driven** time through each heavy zone with finer knots there, judged by rows 4 and 5 again.
