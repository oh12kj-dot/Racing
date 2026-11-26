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

## Polish (Opus, preregistered 2026-11-26, before it runs)

- In each heavy zone (T2, T3, hairpin: 200 m before the braking point to 200 m after the apex of the minimum-curvature line) a second cubic B-spline with 10 m knots is added to the line,
  zero outside the zone. Its knots are found by coordinate descent (steps 0.4, 0.2, 0.1 m) on the **driven** time of the zone (from 200 m before the onset to 300 m after the apex),
  the mean of paces 0.4, 0.65, 0.9, the car placed rolling 400 m before the zone (S1 tyre, S2 law). A step is kept only if no pace leaves the limits and the largest distance from the line in the zone stays at most 1.3 m.
- Baked with the global offsets. Then rows 4 and 5 again, rows 1-3 and 6 again. Row 5 outside the zones is not changed by the polish.

## Polish 1 result (2026-11-26): rows 4 and 5 FAIL again

- Driven laps after the polish: A 84.38 / 83.18 / 82.45, B 83.87 / 82.73 / 82.27, C 84.38 / 83.35 / 82.63, D 84.20 / 83.10 / 82.48 (3.0-3.5 s faster than the minimum-curvature line). Rows 1, 2, 3, 6 pass.
- Row 4: T2 2 m -0.017 s and T3 2 m -0.017 s (one tick, not more: pass), **hairpin 2 m -0.067 s: FAIL** (was -0.150).
- Row 5: largest distance 1.25-1.68 m: **FAIL**. Where (A, pace 0.65 / 0.9): the hairpin entry +1.5 / +1.4 m (the car does not turn in as tightly as the polished line asks), the kink at s 1050-1100 -1.0 / -1.4 m
  (outside the polish zones).
- Trace of row 4 at the hairpin: the speeds are the same; the inside car gains in s 3308-3338 by a shorter path (its centre 4.4 m from the centreline at s 3323 against 3.0 on the line), at a grip use of 1.00 against 0.96.
  So the line is not the inside-most the car can drive at the apex, and the single-knot descent cannot find a move of the whole entry.

## Design review after two failures (Opus) and polish 2 (preregistered before it runs)

The rows stand. Changes: (1) a fourth zone for the kink (knots 950-1180 m, time 900-1250 m); (2) block moves: the same step on 7, then 3, then 1 consecutive knots; (3) a step is kept only if the
largest distance in the zone stays at most 1.2 m at every pace (margin for the rest of the lap). Polish from zero, the global offsets unchanged. Then rows 1-6 again.

## Polish 2 result (2026-11-26): FAIL, worse than polish 1; reverted

- Zone polish (71 min): driven zone times 0.03-0.6 s faster in the isolated runs. Full laps: A 84.30 / 83.15 / 82.35 (largest distance 1.40 / 1.04 / 1.25), B 83.28 / 82.20 / **112.22 (75 m off, 1 968 ticks outside the limits)**,
  C 83.90 / 82.82 / 82.20 (1.53 / **2.04** / 1.29), D 83.93 / 82.92 / 82.45 (1.23 / 1.44 / 1.30). Row 4: T2 2 m +0.033, T3 2 m **-0.083**, hairpin 2 m **-0.150 / 3 m -0.050 s**. Rows 3, 4, 5 FAIL. `test-fast` 892 pass.
- Why: the zone runs start the car rolling 400 m before the zone; a full lap arrives in another state, so a step judged inside 1.2 m in the zone run is not inside it in the lap. The search optimises what it measures, and it measures the wrong thing.
- `baked_lines.rs` reverted to polish 1 (committed).

## Evidence for the next fix (measurement, 2026-11-26)

- Row 4's offset runs, the largest distance from the **commanded** path (line plus the offset) while the offset is held (zone start to its end): 2 m: 1.64 / 1.60 / 1.85 m (T2 / T3 / hairpin), 3 m: 2.54 / 2.44 / 2.57, 4 m: 3.45 / 3.28 / 3.42.
  The line itself: 0.85 / 0.51 / 1.16. So a "2 m inside" run is not 2 m inside: the car ends near the line plus a small shift (1.4 m at the hairpin apex, polish 1 trace). The faster run is a path the car really drives.
- So the faster path exists and is drivable; what the search could not do is turn it into a line the car follows: a line moved inside is driven late again (hairpin entry +1.5 m).

## Polish 3 (Opus, preregistered 2026-11-26, before it runs): absorb the driven path

- Start from polish 1. All judging in **full laps** (`driven`, third lap, paces 0.4 / 0.65 / 0.9), never in zone runs.
- **Absorb:** the local offsets of a zone are set so the line is the mean driven path (over the three paces) there; repeated until the change is under 0.05 m or 4 times. Fixes row 5 where the car drives a steady path off the line (kink -1.4 m, hairpin entry +1.5 m).
- **Inside candidate:** in each zone, the path driven with a target of 1 / 2 m inside (row 4's move) is absorbed the same way. Kept when the full lap is faster at the mean of the paces, with no excursion and the largest distance at most 1.3 m at every pace.
- Then rows 1-6 again. Zones as polish 2 (kink, T2, T3, hairpin).

## Polish 3 result (2026-11-26): FAIL; reverted (`docs/evidence/overtaking-v3/s3-absorb-experiment.diff`)

- Every candidate (4 specs x 4 zones x inside 0 / 1 / 2 m) made the full lap 2-11 s slower or left the track; none kept. Absorbing the driven path feeds back: the car drives inside the line, the line moves in, the car moves in again.
- The resampled polish-1 start (not exact) gave row 4 hairpin 2 m -0.267 s, row 5 up to 1.71 m. `baked_lines.rs` back to polish 1.
- Standing state (polish 1): rows 1, 2, 3, 6 pass; row 4 hairpin -0.067 s (4 ticks); row 5 1.25-1.68 m against 1.3.
- Reading of four tries: the line search cannot remove a gap that comes from the driving law: the S2 law drives a different path from the line it is given at the hairpin entry (late turn-in, +1.5 m), and any line moved to match is driven differently again.
  Fixing that is the S2 tracking law (frozen `sim-driver`), and S5 changes the spec and rebakes every line.

- **User decision 2026-11-26: S3 accepted with rows 4 and 5 failing** (polish 1). The steering-law cause stays open for S5 / S6.
