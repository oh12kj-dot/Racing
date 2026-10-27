# TASK-4-8 B2 scenario fixtures v11 results

2026-10-27. One run of the 11 preregistered v11 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v11.rs`, committed
with its runner as 97da73d before the run) on the ADR-0011 audit-fix code (7d1d8e8: N1 to N5, N7). Run once,
explicitly: `B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v11 cargo test --release -p sim-core --test
blue_flag_b2_fixtures_v11 -- --include-ignored --nocapture --test-threads=1` (19.4 s). Nothing was retried; after the
run only the `#[ignore]` reason of #8 was updated and the superseded v10 runner and spec were removed (the v10 results
document stays; the v10 sources are in git history, 97da73d^). Evidence: `target/blue-flag-b2-fixtures-v11/NN_name.log`,
`target/v11_run_output.txt`.

Contract: [Ruling on B2 v10 #5 after the audit fixes](interaction-model.md). v11 = v10 with #5 re-placed from the rule's
own trigger geometry (flag-free only, predicate and release rule unchanged); every other fixture is the v10 one.

**Result: 10 of 11 fixtures pass (#1 to #7, #9, #10, #11). #8 fails (outcome), as in v10.** No stop condition fired:
contact, recovery, teleport, non-finite state, non-converged projection and wheel outside the limits are 0 in every
stop window and outside the windows for all 11 fixtures.

Protocol note. Before the preregistration commit the new suite was compiled and run once with plain `cargo test`
(no evidence written, no flagged run informing the placement); #5 passed there with the placement that was then
committed unchanged. The placement was chosen before that run, from the existing closing-passer layout of fixtures
1, 3, 4, 7, and was not altered afterwards.

## Fixture 5

v10 #5 (`LAPPING`, passer 90 m behind, delivery tick 1388) no longer has a closing passer after N5 (closing -1.6 m/s,
no trigger in 90 s, no contact). v11 #5 uses `LAPPING_V9` (passer at 1605, yielder at 1660) with the delivery tick
1300, the flag-free state of fixtures 1, 3, 4, 7 (yielder s about 2351 m, v about 53 m/s, passer gap about 46 m,
closing about +1.25 m/s); the flag-free precondition (gap in 40 m to 80 m, both speeds at least 15 m/s, closing at least
1 m/s) is asserted for #1, #5 and #7 by `the_v9_delivery_tick_has_the_calibrated_precondition_flag_free`.
The layout needed no tuning; an unscripted closing passer exists.

## Fixtures

| # | Fixture | Verdict | Key evidence |
|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | delivery tick 1300, concluded tick 2089, min limit clearance 1.54 m |
| 2 | occupied yield lane | PASS | Blocked 12 ticks; min clearance 1.24 m |
| 3 | speed-only Avoidance during Outward | PASS | Avoidance interruption 1, settling 1, hazard at tick 1345; concluded tick 2221; min clearance 0.88 m |
| 4 | lateral hazard during Hold | PASS | Hold with Avoidance 69 ticks; concluded tick 2221; min clearance 1.45 m |
| 5 | blocked return | **PASS** (v10 layout: path-sensitive failure) | delivery tick 1300; Hold begins tick 1464 (s 2502.8, side Left); ReturnBlocked 75 ticks with the passer at least 30 m ahead; concluded tick 2239; min clearance 1.54 m |
| 6 | unsuitable geometry | PASS | no Outward between the delivery (s 3125.1) and the hairpin exit (3400); Geometry 232 + NoSide 505 ticks; min clearance 1.16 m |
| 7 | two candidate passers | PASS | latched passer 0 = the authority's first passer; completed 2; min clearance 1.51 m |
| 8 | start/finish wrap | **FAIL (outcome)** | see below |
| 9 | stale or replaced signal | PASS | Stale 30 ticks, 1 episode missed |
| 10 | repeated run, bitwise | PASS | the repeated run is bitwise equal |
| 11 | flag-free baseline, bitwise | PASS | digest `0xe0f8897df0eff156` (re-frozen in 7d1d8e8) |

## Fixture 8

Unchanged from v10. Delivery tick 887, first Outward tick 902 (yielder s 3606.5, side Right), stations `s_r` =
L + 224.5 and `s_dead` = L + 84.6 (both past the seam). `episodes_started` 1 and `episodes_completed` 1. The passer is
alongside at tick 1326 (s 3831.7, closing +21.6 m/s), the Return starts at tick 1392 (s 3864) and the episode concludes
at tick 1578 at s about 3963, 176 m before the seam, so `wrap_crossed` is false. Same cause as in v10: the passer
accelerates on the straight (to 60 m/s) against a capped yielder (30 m/s to 35 m/s), so the realised pass is much
shorter than the constant-speed `d_pass`. This stays a recorded fixture limit (v10 findings 2 and 3 apply; Stage C
reports the seam-spanning episodes).

## Test status after the run

`blue_flag_b2_fixtures_v11`: 24 passed, 1 ignored (#8, reason updated). v11 replaces v10 as the single current B2
fixture suite: 10/11, #8 open (not demonstrated).
