# Phase 5 Amendment 7 results

2026-10-25. Implements the three code items of [Amendment 7](phase-5-engagement.md) and the item 4 safety
check. Commits: `f9ef608` (item 2, lapped opponents), `e64fe9d` (item 3, `world_to_track` fallback).
Nothing was tuned; no constant was changed in response to a result.

## A. No Engagement against a lapped opponent (item 2)

`DriverObservation::laps_completed: &[u32]` is a new read-only, per-car-id slice of confirmed laps (empty or
missing entry = unknown = not lapped). `World` fills it from each car's lap count plus an optional
`World::set_lap_credit` (default 0; the mid-race start credit that the B2 authority wiring calls
`start_laps`; the B2 fixture builder sets it; standings and `VehicleEntry::laps_completed` are untouched).
The Driver passes `opponent_laps_down(id)` (opponent laps < ego laps) into the Engagement machine, which
ends a belief whose opponent is lapped and starts none against such a car. The passer keeps the Phase 4
behaviour (Following / Avoidance / blue-flag yield). No RNG, no sim-race import in sim-core.

Tests: two engagement unit tests (a lapped lead never starts a belief and counters stay at zero; a Pressure
belief ends the tick its opponent becomes lapped, nothing re-forms while lapped, and a fresh run starts once
the flag clears).

**Fixture 4 with item 2 alone** (before item 3 existed): `fixture_04` of `blue_flag_b2_fixtures_v5`, `_v6`
and `_v7` PASS again (before: stop condition `wheel_not_converged` 1 at tick 2883 in all three). Full v7:
10 passed, 1 ignored (the known #8), all other v7 fixtures pass. Disabling only the observation field
restores the old behaviour and the old digests, so the digest changes below are attributable to this item.

## B. `world_to_track` damped Newton fallback (item 3)

After the existing 8 fixed-point steps, only if `|g| > 1e-9` (and `g` finite), up to 8 steps
`s -= g / max(1 - kappa t, 0.25)` with the same 4 m clamp (`kappa` from `frame_at(s).curvature`,
`t = (p - position) . lateral` at the current `s`). Shared by `world_to_track` and
`world_to_track_checked`; the checked variant's iteration count stays the fixed-point count (0..=8) so
existing callers and tests are unchanged.

Tests (`sim-track`, `projection_tests.rs`):
- 61,030 converged samples on a dense Aoyama grid (station x offset -60..60 m x 4 displacements x 2 hints)
  are bitwise identical to a copy of the old loop; `world_to_track` equals the checked variant everywhere.
- 7,178 samples did not converge in the old loop; 6,817 converge now.
- Every `diag_projection_synth` hairpin point (s = 3340 m, t = +2, 4, 6, 8, 12, -7, -20, -31, -37, -60,
  -100 m) converges to the true `(s, t)` within 1e-6; the old loop failed on at least 5 of them.
- A non-finite point is left alone.

The workspace also passes, including B2 fixtures v5 to v7 #4. The lone-car goldens (task4_4 a, b, c) changed
because hairpin wheel-contact projections that the fixed-point loop left at 1e-8 to 1e-5 m are now refined.

## C. TASK-4-9 R1 / R2 on the final code, and the minimum-gap check (item 4)

One run each (60 simulated minutes, scratch runner copy with a read-only hook, deleted afterwards; the
registered runner and its provenance guard are untouched). Digests: R1 `0x14a68666975649cd`, R2
`0x4ca28e6b5f97c22d`.

| | R1 | R2 |
|---|---|---|
| Pressure entries (cars with Pressure) | 29 (20) | 32 (20) |
| Time in Pressure (car-ticks; share of 24 x 216000) | 2,869,063 (55%) | 2,830,020 (55%) |
| Pressure left on calm / belief dropped | 15 / 111 | 16 / 112 |
| Setup entries / Assess entries | 3484 / 124 | 3447 / 124 |
| Min centre gap in Pressure | 4.140 m (tick 114900, car 14 behind 13) | 3.661 m (tick 205882, car 14 behind 13) |
| Contacts by kind (ticks) | start-phase 762, rear-end 0, side 0, other 0 | start-phase 666, rear-end 0, side 0, other 0 |
| Rear-end outside excluded windows | 0 | 0 |
| Criterion 1 (integrity) / 2 (rear-end) | PASS / PASS | PASS / PASS |
| Criterion 3, centre-gap definition | 0 violations | 0 violations |
| Criterion 3, retained bumper definition (history) | 34 (longest 168 ticks) | 33 (longest 116) |
| Criterion 4 | NO_EXPOSURE (0 flags; known note) | PASS (0 episodes) |
| Overtakes | 0 | 0 |
| Monitors out of window: wheel not converged | 0 | 0 |
| Laps per car | 37, then 36 x 23 | 37, then 36 x 23 |

Pressure entries, car-ticks, calm exits, drops and minimum gaps equal those of P5-1g exactly; the digests moved
(Newton refinement), and
no car was ever lapped in either run (laps differ by at most 1, car 0 started in front), so item 2 did not act
in R1/R2.

**Events with centre gap below the car length** (every ordered pair, every tick; `|Dt|` is the track
lateral offset between the centres, width 2.05 m; yaw is the heading difference; clearance is the Euclidean
distance between the two oriented boxes, negative = overlap depth):

| run | phase | events | aligned (`|Dt|` < width) | min clearance |
|---|---|---|---|---|
| R1 | after the 30 s start phase | 2 | 0 | 1.435 m |
| R1 | start phase | 60 | 23 | -0.028 m (grid-start contact) |
| R2 | after the start phase | 1 | 0 | 1.516 m |
| R2 | start phase | 60 | 23 | -0.023 m (grid-start contact) |

After the start phase (all in Pressure at the minimum):

| run | pair | ticks | min centre gap | `|Dt|` | yaw | clearance at min |
|---|---|---|---|---|---|---|
| R1 | 14 behind 13 | 114886-114912 (27) | 4.140 m | 5.281 m | -0.39 deg | 1.707 m |
| R1 | 17 behind 16 | 206075-206086 (12) | 4.574 m | 4.603 m | -2.97 deg | 1.448 m |
| R2 | 14 behind 13 | 205863-205902 (40) | 3.661 m | 5.295 m | 0.93 deg | 1.547 m |

**Blocking flags: none.** The 3.7 to 4.1 m Pressure events are laterally offset by 4.6 to 5.3 m (more than
twice the width; side by side offset, not an overlap) with 1.4 to 1.7 m of bumper clearance. The only aligned
events with centre gap below the length are in the first 30 s on the grid (no belief, no Pressure, penetration at
most 0.028 m): they are the known start-phase contacts (762 and 666 ticks, inside
the excluded windows, unchanged from P5-1g and Phase 4). Engagement is therefore not the cause of any overlap.
Caveat: the sample is two races; the check is empirical, not a proof that the Pressure law cannot align two
cars at a centre gap below the length (the Pressure target aims at `g_close` >= `MIN_GAP_M` = 6 m but is a speed
target, not a hard limit).

## Re-freeze (old to new)

| Golden | P5-1g | after item 2 | after item 3 (final) |
|---|---|---|---|
| task4_4 scenario (a) | `0xd408984b7cde2fdd` | unchanged | `0x95f230247865c568` |
| task4_4 scenario (b) | `0xe4545237898e5bf5` | `0x02ad8ad8e3a7dab0` | `0x86072814de767b47` |
| task4_4 scenario (c) | `0xd79fcabe4fed3c1c` | unchanged | `0x584b9010c234f1be` |
| B2 fixture 11, v1 | `0x10c4e88dc751d065` | `0x2ac1702d75660de0` (= pre-Phase-5 trace) | unchanged |
| B2 fixture 11, v2 to v7 | `0x52971ddf9f14c3e4` | `0xe02740c412a5ad08` | `0x82d473146badbe1b` |
| TASK-4-9 R1 / R2 | `0x24f1fce1d5fd03c0` / `0x4f8445f3f5e550ba` | not measured | `0x14a68666975649cd` / `0x4ca28e6b5f97c22d` |

Semantics worth knowing: in the B2 fixtures every passer is credited one lap and the yielder, obstacles and
hazard cars none, so a passer never engages the yielder or a stopped car (B2 fixture 11 v1 again equals the
pre-Phase-5 flag-free trace). The P5-1g fixture and Pressure statistics above are otherwise unchanged.

## Verification

`cargo test --release --workspace` passes (all targets), `cargo fmt --check`, `cargo clippy --workspace
--all-targets -D warnings` (also with `sim-driver/observation,sim-track/observation`) and `git diff --check`
are clean. P5-1 remains PASS on the close-following goal and FAIL on P3 (Amendment 7 ruling 1); the exit
deficit and the attacker's pre-corner backing off are handed to the Opus P5-2 design.
