# TASK-4-9 Phase 4 integration acceptance results

2026-10-25. Preregistration: [phase-4-task-4-9-integration.md](phase-4-task-4-9-integration.md). Identity
`41096d9` (registered on `b5d7cb5`), harness `978de77`. Runs were made on HEAD `978de77` with a clean source
tree (`uncommitted source changes ""` in both summaries; the registered hashes were checked before each run).
Evidence: `target/task4-9/` (`r1`, `r2`, `*_replay`: `.summary.txt`, `.log`, `.intervals.csv`, `.digest`,
`*_comparison.txt`; `r3_output.txt`, `r3_comparison.txt`) and `target/blue-flag-b2-fixtures-v7-run4/`.
Each of R1, R2, their replays and R3 was executed once; nothing was retried, tuned or changed after seeing a result.

## Verdict

**NOT ACCEPTED. Phase 4 does not complete.** Criteria 1, 2, 5, 6 hold. **Criterion 3 fails in both R1 and R2**
(one Follow interval each with the bumper gap below 6 m for more than 1.0 s, both on the same pair at the same
place). **Criterion 4 fails for R1 as `NO_EXPOSURE`**: no flag was issued, so the Stage C exposure requirement is not
met (R2 has zero episodes, which is reported and not a failure; R2 criterion 4 passes). Failures are reported with
evidence and not fixed here; an Opus disposition decides the next step. The label `ACCEPTED_BY_TEST (ADR-0008)` is
therefore not awarded to the integration.

## Criteria

| # | Criterion | R1 (`0x5C00_0001`) | R2 (`0x4900_0001`) |
|---|---|---|---|
| 1 | Integrity | PASS | PASS |
| 2 | No rear-end contact outside excluded windows | PASS (0 ticks) | PASS (0 ticks) |
| 3 | No unnatural bunching | **FAIL** (1 interval, 89 ticks = 1.48 s) | **FAIL** (1 interval, 68 ticks = 1.13 s) |
| 4 | Blue flag | **FAIL** (`NO_EXPOSURE`: 0 flags, 0 episodes; 0 attributable contacts, 0 in-window events) | PASS (0 episodes, reported; 0 attributable contacts, 0 in-window events) |
| 5 | R3 no regression vs v7 run 3 | PASS (10/11, only #8 fails; see below) | |
| 6 | Bitwise replay | PASS (digest `0xdab04941c998818a`, 216000 ticks, summary identical) | PASS (digest `0x0e88d7da74a3e848`, 216000 ticks, summary identical) |

Both runs: 216,000 ticks (3600 s), green flag at tick 120, 24 cars, 36-37 laps per car, no retirement. Runtime
389 s each (two runs concurrently on one machine). Stage C criterion 5 (flag-free digest) is the regular suite, see
Verification.

### Criterion 1 (both runs, whole race, all cars)

| Item | R1 | R2 |
|---|---|---|
| non-finite car-ticks | 0 | 0 |
| recoveries | 0 | 0 |
| `LapCrossing::Suspect` | 0 | 0 |
| wheel contact points more than 1 m beyond the limits | 0 (no wheel outside the limits at all) | 0 (same) |
| on-track reference projections with \|g\| > 1e-6 m | 0 (max on-track \|g\| 1.63e-8 m) | 0 (max 1.48e-8 m) |

Off-track reference points: 0 car-ticks in both. Not part of the criterion, reported: projections not converged to
the 1e-9 tolerance of `world_to_track_checked` (reference 6,878 / 6,906 car-ticks, wheels 99,211 / 98,930
wheel-ticks, max 8 iterations) occur outside the blue-flag windows only; the first is at s about 3321 (the
known hairpin non-convergence recorded in TODO.md). They are below the 1e-6 m registered tolerance on the
reference.

### Criterion 2 and contacts by kind

| Kind | R1 ticks / runs | R2 ticks / runs |
|---|---|---|
| start phase (first 30 s after green, and before it) | 762 / 46 | 666 / 50 |
| rear-end (outside excluded windows) | 0 / 0 | 0 / 0 |
| rear-end (inside excluded windows) | 0 / 0 | 0 / 0 |
| side | 0 / 0 | 0 / 0 |
| other | 0 / 0 | 0 / 0 |

All contacts occur in the start phase (first run at tick 240, last at tick 675 in R2; penetration depth at most
0.040 m in R1 and 0.043 m in R2). None after the start phase. Sensitivity (follower-only exclusion): 0 rear-end ticks.

### Criterion 3 evidence

| Run | Follower behind lead | Start tick | s [m] | Duration | Interval (csv) |
|---|---|---|---|---|---|
| R1 | car 22 behind 21 | 24589 | 3331.3 | 89 ticks (1.48 s) | 24589-24706, s 3314.5-3345.9, mean gap 5.12 m, min 4.15 m, end class lead-none |
| R2 | car 22 behind 21 | 42792 | 3331.8 | 68 ticks (1.13 s) | 42792-42903, s 3315.2-3344.9, mean gap 5.67 m, min 4.76 m, end class lead-none |

The same pair, in the hairpin exit region (s about 3315-3345). No other Follow interval in either run (about
2,270 intervals each) violates the criterion. Not in an excluded window; the sensitivity count (follower-only
exclusion) is also 1 in each run.

### Criterion 4

R1: 0 flags issued, 0 episodes, 0 attributable contacts, 0 in-window monitor events. All cars run 36-37 laps; no
car is lapped, so the authority never flags. (Stage C had one flag before the lock release; this run is
lock-release behaviour.) R1 therefore does not satisfy "at least 1 flag and at least 1 completed episode with an
ordinary or deadline Return": `NO_EXPOSURE`, not a pass. R2: 0 flags, 0 episodes, reported and not a failure; its
zero attributable contacts and zero in-window events hold. The S/F seam is uncovered in both.

## Reported items

### Time gap in Follow (bumper gap / follower speed [s], non-excluded Follow ticks, by follower speed band)

R1

| Band | n | mean | p05 | p25 | p50 | p75 | p95 | min | max |
|---|---|---|---|---|---|---|---|---|---|
| 10-20 m/s | 33,491 | 0.862 | 0.479 | 0.621 | 0.730 | 0.844 | 0.984 | 0.294 | 8.388 |
| 20-30 m/s | 85,071 | 0.895 | 0.518 | 0.658 | 0.751 | 0.892 | 1.116 | 0.265 | 5.700 |
| 30-40 m/s | 44,434 | 0.764 | 0.496 | 0.594 | 0.747 | 0.907 | 1.029 | 0.337 | 3.383 |
| 40-50 m/s | 47,932 | 0.847 | 0.593 | 0.740 | 0.873 | 0.962 | 1.058 | 0.462 | 1.190 |
| 50-60 m/s | 1,808 | 0.706 | 0.623 | 0.649 | 0.698 | 0.756 | 0.776 | 0.527 | 1.060 |

R2

| Band | n | mean | p05 | p25 | p50 | p75 | p95 | min | max |
|---|---|---|---|---|---|---|---|---|---|
| 10-20 m/s | 33,190 | 0.906 | 0.478 | 0.617 | 0.731 | 0.843 | 1.009 | 0.322 | 8.480 |
| 20-30 m/s | 85,204 | 0.898 | 0.511 | 0.659 | 0.754 | 0.893 | 1.117 | 0.241 | 5.748 |
| 30-40 m/s | 44,920 | 0.764 | 0.490 | 0.597 | 0.744 | 0.902 | 1.021 | 0.327 | 3.503 |
| 40-50 m/s | 42,833 | 0.840 | 0.590 | 0.728 | 0.863 | 0.959 | 1.062 | 0.459 | 1.195 |
| 50-60 m/s | 2,112 | 0.786 | 0.620 | 0.650 | 0.711 | 0.774 | 1.110 | 0.509 | 1.133 |

No samples below 10 m/s or above 60 m/s. Follow ticks: R1 225,482 (excluded 12,746), R2 220,640 (excluded 12,381).

### Follow intervals

| | R1 | R2 |
|---|---|---|
| intervals | 2,273 | 2,292 |
| duration mean / p50 / p95 / max [s] | 1.65 / 1.23 / 5.88 / 19.1 | 1.60 / 1.22 / 5.72 / 18.9 |
| histogram [0,1) / [1,3) / [3,10) / [10,30) / 30+ s | 872 / 1079 / 318 / 4 / 0 | 914 / 1065 / 304 / 9 / 0 |
| per-interval bumper-gap std [m] mean / p50 / p95 / max (intervals with >= 2 samples) | 1.87 / 0.77 / 6.09 / 9.55 (n 2,205) | 1.83 / 0.72 / 6.06 / 8.61 (n 2,220) |
| same, intervals with >= 10 s of samples | none | n 3, mean 7.2, max 8.6 |

Ends by class (R1 / R2): lead change 351 / 370; Following with no ground-truth lead ("lead-none") 1,529 / 1,514;
into Avoidance 37 / 35; exit range 281 / 284; no perceived gap and old lead beyond the exit range 72 / 88;
no perceived gap and old lead near 2 / 0; other 0 / 0; run end 1 / 1. The very large lead-none class means the
ground-truth same-lane lead rule (the `perception.rs` rule on current truth) often disappears while the Decision
still holds Following (reaction-time delay and the 30-tick minimum dwell); it fragments intervals and is a
property of the harness definition, not of the registered criteria.

### Drop-off candidates (gap above the exit range, lead not faster by more than 1 m/s)

R1 148, R2 161. Locations by 250 m of s: R1 [1750,2000) 21, [3250,3500) 114, [3500,3750) 13; R2 [1750,2000) 22,
[3250,3500) 123, [3500,3750) 16. They repeat at a few corners: s about 3270-3292 (hairpin, about 100 per run,
mostly cars 9, 11, 21, 22 with leads 4-7, 18-19), about 1840 and 1980 (car 17 behind cars 14/15, every lap),
about 3530-3545. Full list with ticks: `target/task4-9/r1.summary.txt`, `r2.summary.txt`; every interval is in
`*.intervals.csv`. Intervals of the candidates are short (1-31 ticks).

### Wake

`cl_front_mult` in Follow, all ticks: R1 mean 0.99369, min 0.90006; R2 mean 0.99362, min 0.90050.
Non-excluded ticks: R1 mean 0.99402, min 0.91653; R2 mean 0.99396, min 0.91767.

### Other

| | R1 | R2 |
|---|---|---|
| lock onsets (slip ratio < -0.9 at > 8 m/s) front / rear | 52 / 0 (cars 0: 35, 5: 3, 6: 14) | 42 / 0 (cars 0: 30, 5: 1, 6: 10, 15: 1) |
| blue flags / episodes started / completed / missed | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 |
| deferral reasons, SettlingUnavailable, interrupts, Late, LateReturnGeometry, HoldBeyondWindow | all 0 | all 0 |
| overtakes (position swaps of near pairs) | 0 | 0 |
| authority errors | 0 | 0 |
| runtime | 389 s | 389 s |

No overtake occurs in either 60-minute race (no Attacking behaviour exists and nobody is lapped). The lock onset
count of R1 (52) agrees with the lock-release record.

## R3 (criterion 5): B2 fixtures v7, unchanged, run once ("run 4")

Command: `B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v7-run4 cargo test --release -p sim-core --test
blue_flag_b2_fixtures_v7 -- --include-ignored --nocapture --test-threads=1` (18.8 s). Result: fixtures #1-#7, #9,
#10, #11 pass (10 of 11); #8 fails on its registered outcome exactly as in runs 1-3 (delivered tick 1218, first
Outward tick 2090 at s 222.27, after the seam, `wrap_crossed` false; Amendment 8). Console: 21 passed / 1 failed
over the 22 tests of that binary (the other 11 are unit tests). Window monitors and contacts: 0 in every fixture.
Concluded ticks equal run 3 (#1 2224, #2 2522); minimum limit clearances equal run 3 to the printed precision
(#1 2.92, #2 1.64, #3 1.48, #4 1.50, #5 1.21, #6 1.62, #7 2.95, #8 1.44 m). The per-fixture digests and some log
lines differ from run 3 in the third decimal of passer positions (3 of 11 logs are byte-identical, 8 differ from the
first line mentioning passer motion), because run 3 predates the front-lock release (3119fc3), which changed the
behaviour digests that were re-frozen. No outcome changed. No regression.

## Deviations and interpretation notes

- Excluded windows are applied to the pair (either car in Avoidance, or either car a participant of a started B2
  window up to and including its conclusion tick, or the start phase). The follower-only variant is reported as a
  sensitivity and gives the same verdicts (0 / 1 / 1).
- The lead id is the ground-truth rule of `perception.rs` on current truth (the Driver exposes no lead id); the
  exit-range test of drop-offs uses the Decision's own inputs (`Driver::gap`, `perceived`, `intent().target_gap`).
- The R3 evaluation helper originally asserted a console total of 10 passes, which counted a 22-test binary
  wrongly; it was corrected after R3 and before any evaluation of it (criterion = only `fixture_08` fails and 11 logs
  exist). It does not touch the runs or their numbers.
- Runs executed in parallel processes of the same binary; this has no effect on the deterministic results.

## Verification

`cargo test --release --workspace` passes (520 passed, 0 failed, 153 ignored, including the flag-free digests, i.e. Stage C criterion 5), `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `git diff --check` pass.

## Criterion 3 re-evaluation (corrected definition)

2026-10-25, after the [Opus disposition](phase-4-task-4-9-integration.md). The sections above are unchanged.
Definition (Opus disposition): bunching is a Follow interval (same Follow-interval definition, same excluded windows,
same lead rule) whose **centre-to-centre** arc gap (`signed_delta_s` of the centres, as perception's `gap_s`) stays
below `MIN_GAP_M` (6 m) for more than 1.0 s continuously. The correction was made after seeing the results; it aligns
the criterion with the meaning of an existing constant and picks no new threshold. The original bumper-gap result is
kept unchanged above (1 violation each in R1 and R2).

Method: the harness gained an additional metric (`centre_below_min_gap`, `centre_bunches`, per-interval `CentreStat`,
unit-tested; the original bumper metric is untouched) and `task4_9_r1_c3_reeval` / `task4_9_r2_c3_reeval` (ignored).
R1 and R2 were re-run exactly as registered (seeds `0x5C00_0001`, `0x4900_0001`, 216,000 ticks, same wiring) into
`target/task4-9/r1_c3*`, `r2_c3*`; the registered evidence was not touched. All registered hashes other than the
preregistration document (which received the appended disposition) were checked before each run.

| | R1 | R2 |
|---|---|---|
| run digest | `0xdab04941c998818a` = registered | `0x0e88d7da74a3e848` = registered |
| ticks | 216000 | 216000 |
| criterion 3, original (bumper gap) | 1 violation (89 ticks, 1.48 s) | 1 violation (68 ticks, 1.13 s) |
| **criterion 3, corrected (centre gap)** | **0 violations (longest 0 ticks) PASS** | **0 violations (longest 0 ticks) PASS** |
| corrected, follower-only exclusion sensitivity | 0 | 0 |

Car 22 behind car 21, hairpin-exit Follow intervals (s about 3311-3316; non-excluded ticks; time gap = bumper gap /
follower speed, centre time gap = centre gap / follower speed):

| Run | Interval (ticks) | Role | Centre gap mean / min [m] | Follower speed mean [m/s] | Time gap [s] (bumper / centre) |
|---|---|---|---|---|---|
| R1 | 24589-24706 | the original violation | 9.84 / 8.87 | 13.21 | 0.394 / 0.757 |
| R2 | 42792-42903 | the original violation | 10.39 / 9.48 | 13.14 | 0.439 / 0.803 |
| R1 | other car 22 / 21 hairpin intervals (5 in total in the window) | | 9.84-13.17 / 8.87-12.37 | 13.16-13.58 | 0.394-0.629 / 0.757-0.979 |
| R2 | other car 22 / 21 hairpin intervals (5 in total in the window) | | 10.39-15.41 / 9.48-14.92 | 13.14-13.90 | 0.439-0.773 / 0.803-1.115 |

The minimum centre gap in the previously failing intervals is 8.87 m (R1) and 9.48 m (R2), 2.9-3.5 m above
`MIN_GAP_M`: the cars follow at about 13 m/s with the Decision's own floor respected. The earlier failure was the
definition applying a centre-gap constant to a bumper gap (about one car length stricter). Full per-interval lines are in
`target/task4-9/r1_c3.summary.txt` and `r2_c3.summary.txt`.

### Overall verdict

Criteria 1, 2, 3 (corrected), 5 and 6 pass; criterion 4 in R1 is `NO_EXPOSURE` (no flag, nobody lapped), which the
disposition records as exposure, not safety.

**Phase 4 ACCEPTED WITH NOTE (ACCEPTED_BY_TEST, ADR-0008): blue-flag natural-race exposure absent (criterion 4 R1
NO_EXPOSURE).** If a future change makes lapping occur, Stage C is re-run then. Drop-off candidates (148 / 161, at the
hairpin) and 0 overtakes are reported without a gate and go to Phase 5.
