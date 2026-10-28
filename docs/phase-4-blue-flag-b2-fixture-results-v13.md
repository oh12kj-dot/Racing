# TASK-4-8 B2 scenario fixtures v13 results

2026-10-29. One run of the 11 preregistered v13 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v13.rs`, committed
with its runner as 3e1216a before the run) on the ADR-0012 Amendment 2 code (6d397d8). Run once, explicitly:
`B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v13 cargo test --release -p sim-core --test
blue_flag_b2_fixtures_v13 -- --include-ignored fixture_ --test-threads=4` (7.3 s). Nothing was retried or tuned.
Evidence: `target/blue-flag-b2-fixtures-v13/NN_name.log`.

Contract: [ruling after the lapping approach](predictive-safety.md). v13 = v12 with the delivery precondition replaced by
the production trigger predicate of `yielding.rs`, called directly (`in_init_range`, `passer_too_slow`,
`MIN_REGIME_SPEED_MPS`, `projected_half_extents`, made `pub` with no behaviour change): the flag is delivered on the first
tick with a flag for the yielder, the yielder inside v12's station window, the passer behind, both speeds at least 15 m/s,
the passer not slower by more than 0.5 m/s, and `gap <= D_init(v)` with the projected half lengths of the two cars. The
bounded wait is the v12 window (`NO_DELIVERY`). Predicates, hazards, release rules, monitors and seeds are v12's.

**Result: 10 of 11 pass (#1 to #7, #9, #10, #11). #8 fails (outcome only).** No `NO_DELIVERY`. Contact, recovery,
teleport, non-finite state and non-converged projection are 0 inside and outside every stop window. The threshold of 10 of
11 is met.

| # | Fixture | Verdict | Delivery tick / yielder s / gap / closing | Key evidence |
|---|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | 1299 / 2350.6 / 34.1 m / +2.16 m/s | 1 episode started and completed, concluded tick 2045, min limit clearance 4.05 m |
| 2 | occupied yield lane | PASS | 1386 / 2430.7 / 74.7 m / +1.58 m/s | concluded tick 3903, min clearance 0.92 m, slower_waits 730 |
| 3 | speed-only Avoidance during Outward | PASS | 1299 / 2350.6 / 33.5 m / +2.30 m/s | hazard at tick 1344, 2 episodes started, 1 Avoidance interrupt, concluded tick 2322, min clearance 0.90 m |
| 4 | lateral hazard during Hold | PASS | 1296 / 2350.2 / 34.7 m / +2.19 m/s | hazard at tick 1520, 2 episodes started and completed, concluded tick 2303, min clearance 1.41 m |
| 5 | blocked return | PASS | 1298 / 2350.2 / 32.4 m / +2.16 m/s | 1 episode started and completed, concluded tick 2245, min clearance 1.53 m |
| 6 | unsuitable geometry | PASS | 1179 / 3125.1 / 67.2 m / +0.39 m/s | no Outward in the hairpin interval, concluded tick 2901, min clearance 1.16 m |
| 7 | two candidate passers | PASS | 1299 / 2350.7 / 33.8 m / +2.18 m/s | 2 episodes started and completed, concluded tick 2019, min clearance 3.63 m |
| 8 | start/finish wrap | **FAIL** | 887 / 3599.1 / 47.2 m / +4.54 m/s | first Outward tick 902 (s 3606.5), episode completed and concluded tick 1576, `wrap_crossed` false: same limit as v10, v11 and v12 |
| 9 | stale or replaced signal | PASS | 1385 / 2430.3 / 75.9 m / +1.59 m/s | Stale missed episode 1, no episode started |
| 10 | repeated run bitwise | PASS | 1387 / 2430.5 / 76.6 m / +1.54 m/s | two runs identical |
| 11 | flag-free baseline bitwise | PASS | none (not delivered) | digest `0xad5c65fc8df74db3`, two runs identical |

## Reading

* The delivery rule did what it was registered to do. The predicate opened on the first window tick for #1, #3, #4, #5
  and #7 (yielder s 2350.2 to 2350.7, the window start), at gaps of 32.4 m to 34.7 m, which are outside v12's 40 m to 80 m
  range and inside `D_init` (about 76 m at 55 m/s). The recorded `half_lengths` were 4.76 m to 4.92 m.
* Unlike v12, every delivered scenario that is not #8 started an episode, and #3/#4 exercised the Avoidance interrupt and
  the Hold-time hazard (2 episodes each).
* #8 is the known fixture limit (the episode concludes before the seam, for the fourth time). Left as
  registered; ignored in the runner with this reason.
* Fixture 10's digest equals the flag-delivered run and differs from fixture 11's flag-free digest, so the repeat test
  now exercises an episode.
* v11 and v12 runners and specs are deleted in the follow-up commit (their results documents are kept).
