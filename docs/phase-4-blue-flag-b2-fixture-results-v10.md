# TASK-4-8 B2 scenario fixtures v10 results

2026-10-27. One run of the 11 preregistered v10 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v10.rs`, committed
with its runner as 10a1bb4 before the run) on the unchanged Amendment 10 state machine, the lateral controller
redesign (bb19dd0), the F-1 / Commit fixes (8941d41) and the corner-gap amendment (Phase 5 Amendment 8 and refinement,
2a38a07). Run once, explicitly: `B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v10 cargo test --release -p
sim-core --test blue_flag_b2_fixtures_v10 -- --include-ignored --nocapture --test-threads=1` (20.7 s). Nothing was
retried; after the run only the `#[ignore]` reason of #8 was added to the runner. Evidence:
`target/blue-flag-b2-fixtures-v10/NN_name.log`, `target/v10_run_output.txt`. v1 to v9 results are kept as they are.

Contract: [Phase 5 Amendment 8, item 4](phase-5-engagement.md). v10 = v9 with #3 (hazard on the yielder's actual
Outward/Hold path) and #8 (passer closing at the delivery, window spanning the seam) re-placed from the rule's own
geometry by flag-free calibration only (spec header). Predicates, seeds, abilities, releases and monitors are the v9
ones; fixtures 1, 2, 4, 5, 6, 7, 9, 10, 11 are unchanged (their flag-free states are unchanged under the Amendment 8
code: #1 delivery yielder s 2351.6, gap 45.9 m, closing +1.32, the v9 numbers).

**Result: 10 of 11 fixtures pass (#1 to #7, #9, #10, #11). #8 fails (outcome).** No stop condition fired: contact,
recovery, teleport, non-finite state, non-converged projection and wheel outside the limits are 0 in every stop window
and outside the windows for all 11 fixtures.

## Fixtures

| # | Fixture | Verdict | Key evidence |
|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | as v9: delivery tick 1300, episode concluded tick 2093, s_r 3133.7, min limit clearance 1.62 m |
| 2 | occupied yield lane | PASS | Blocked 6 ticks; min clearance 1.24 m |
| 3 | speed-only Avoidance during Outward | **PASS** (v9: FAIL) | delivery tick 1300 (yielder s 2350.7, v 53.0, gap 45.8 m, closing +1.25); Outward tick 1315 side Left; hazard appears at tick 1345 at s 2640.9, t -2.87 (the trajectory at that station is about -6.02, so the hazard is 3.15 m to the left: the rule's candidate lane) 250 m ahead of the yielder (s 2390.9); the yielder goes to Settling (tick 1380 `Settling`, `interrupts_avoidance` 1, `settlings_installed` 1), Hold begins tick 1434 with `AvoidanceActive`, the episode concludes at tick 2183 (completed 1, missed 0); min limit clearance 0.88 m (tick 1568, s 2594.5) |
| 4 | lateral hazard during Hold | PASS | Hold with Avoidance 31 ticks; concluded tick 2221; min clearance 1.46 m |
| 5 | blocked return | PASS | ReturnBlocked 85 ticks, passer >= 30 m ahead; min clearance 1.84 m |
| 6 | unsuitable geometry | PASS | no Outward between delivery (s 3125.7) and the hairpin exit (3400); Geometry 34 + NoSide 368 ticks; min clearance 2.06 m |
| 7 | two candidate passers | PASS | latched passer 0 = the authority's first passer; completed 1; min clearance 1.49 m |
| 8 | start/finish wrap | **FAIL (outcome)** | see below |
| 9 | stale or replaced signal | PASS | Stale 30 ticks, 1 episode missed |
| 10 | repeated run, bitwise | PASS | the repeated run is bitwise equal |
| 11 | flag-free baseline, bitwise | PASS | digest `0xb25915785a9b626b` (unchanged by Amendment 8) |

## Fixture 8

The delivery was as calibrated: window `[L - 540, L - 400]` (L = 4139.1 m) first open at tick 888 (yielder s 3599.2,
v 27.1, passer 46.6 m behind, closing +4.18 m/s). The Outward started 15 ticks later (tick 903, s 3606.6, passer
closing +2.3 m/s, gap about 46 m, side Right), stations `s_r` = L + 224.5 and `s_dead` = L + 84.7 (both past the seam,
as the rule's geometry window predicted). `episodes_started` 1 and `episodes_completed` 1, no deferral after the
start. **The episode concluded at tick 1573 at s about 3960, 180 m before the seam, so `wrap_crossed` is false.**

Why: the calibration estimated the pass length `d_pass` with constant speeds (`needed` 435 m to 500 m, Return at about
s 4040 to 4110). In the run the yielder is capped (cap 31 m/s to 35 m/s, `0.90 v` at the initiation) while the
passer accelerates on the straight from 30 m/s to 55 m/s (closing +10 m/s at tick 1140, +21 m/s at tick 1320, +26 m/s at
tick 1380); the passer is alongside at tick 1320 (s 3827), ahead by the margin and clear at tick 1387 (s 3860), where
the Return starts, and the Return ends before s 3960. The deadline stations (`s_dead` L + 84.7) were never the binding
limit. The delivery precondition ("passer closing") was met and the geometry window spans the seam, but the realised
pass is 150 m to 250 m shorter than the constant-speed `d_pass` because the closing speed is not constant on the
accelerating straight.

## Findings (evidence only; no change made)

1. **The #3 hazard placement was the whole defect of v9.** With the hazard on the rule's own candidate lane (3.15 m,
   latched side) Avoidance becomes active during Outward, the yielder installs a settling, holds with
   `AvoidanceActive` and completes the episode; the min limit clearance (0.88 m) is the smallest of the fixtures but
   positive and the in-window monitors are clean.
2. **#8 cannot be forced by placement with these cars.** A seam-spanning episode needs an initiation before the seam
   with the passer closing (flag-free scan: only at s 3599 to 3620 on this layout), and any pass that starts there ends
   long before the seam because the passer gains speed on the straight. A later initiation (s above 3740) is blocked
   by the window gate (the corner after the seam) at the profile speed 44 m/s and above, and the passer is not closing
   there. This is the conclusion of Opus on v7 (Phase 4 B2 hybrid, Amendment 8: "a closed-loop seam-spanning episode
   cannot be forced there deterministically") reproduced under the current rules; the seam arithmetic itself is
   exercised by the stations `s_r` and `s_dead` of this very run (both wrapped past L) and by the unit tests.
3. **Monitors.** All in-window counts are 0 for every fixture; outside the windows contact 0 and wheel-out-of-limits
   0 in every fixture.

## Test status after the run

`blue_flag_b2_fixtures_v10`: 25 passed, 1 ignored (#8, with the reason above), as the repository convention for a failed
preregistered fixture. v10 is the current B2 record: 10/11, with #8 open (not demonstrated; Stage C reports the
seam-spanning episodes).

Superseded by [v11](phase-4-blue-flag-b2-fixture-results-v11.md) (2026-10-27): after the ADR-0011 audit fixes #5 is
re-placed. The v10 runner and spec were removed from the tree (git history, 97da73d^).
