# TASK-4-8 B2 scenario fixtures v9 results

2026-10-27. One run of the 11 preregistered v9 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v9.rs`, committed
with its runner as a019346 before the run) on the unchanged Amendment 10 state machine, the lateral controller
redesign (bb19dd0) and the F-1 lead-deceleration / Commit-span fixes (8941d41). Run once, explicitly:
`B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v9 cargo test --release -p sim-core --test
blue_flag_b2_fixtures_v9 -- --include-ignored --nocapture --test-threads=1` (21.8 s). Nothing was retried and nothing in
the spec or the runner was changed after the run except the two `#[ignore]` reasons below. Evidence:
`target/blue-flag-b2-fixtures-v9/NN_name.log`, `target/v9_run_output.txt`. v1 to v8 results are kept as they are.

Contract: [lateral controller redesign, ruling after the F-1 / Commit fixes, item 2](lateral-controller-redesign.md).
v9 = v8 with fixtures 1, 3, 4, 6, 7 re-placed (start layout; delivery tick 1300 for 1, 3, 4, 7) from the rule's own
geometry window, by flag-free calibration only (spec header: the production formulas for `d_pass`, `d_clear`, `L_out`
and the constant-speed envelope window end, ported into a scratch calibration; no flagged run informed any value).
Predicates, seeds, hazard geometry, releases and monitors are the v8 ones; fixtures 2, 5, 8, 9, 10, 11 are unchanged.

**Result: 9 of 11 fixtures pass (#1, #2, #4, #5, #6, #7, #9, #10, #11). 2 fail: #3 (outcome) and #8 (unchanged
from v8).** No stop condition fired: contact, recovery, teleport, non-finite state and wheel outside the limits are 0
in every stop window and outside the windows for all 11 fixtures. The ruling's requirement that #3 reach its
Avoidance-interruption scenario is **not met** (see #3).

## Fixtures

| # | Fixture | Verdict | Key evidence |
|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | delivery tick 1300: yielder s 2351.6, v 53.0; passer gap 45.9 m, closing +1.32. Episode 1 started, Outward tick 1315 (s 2365.8), separation tick 1422 (v_sep 56.03), Hold tick 1464, completed (concluded tick 2093); s_r 3133.7, s_dead 2994.5; min limit clearance 1.62 m (tick 2062) |
| 2 | occupied yield lane | PASS | unchanged v8 layout; Blocked 6 ticks (v8: 8) |
| 3 | speed-only Avoidance during Outward | **FAIL (outcome)** | episode started and completed (episodes 1/1, states Pending, Outward, Hold, Return, Idle) but `interrupts_avoidance` 0: no Avoidance interruption. Hazard appeared at tick 1345 (Outward + 30) at s 2640.9, t +1.33 (the yielder's absolute t at that tick, 250 m ahead). The yielder was moving outward to the left and passed the hazard station at t about -2.7 (q +3.3 on a trajectory at t about -6): 4 m beside the hazard, so Avoidance never became active. The hazard only held the Return (Hold notes Blocked/ReturnBlocked). Min clearance 1.61 m |
| 4 | lateral hazard during Hold | PASS | Hold with Avoidance 31 ticks (hazard tick 1524 at s 2806.4, q -1.09 = the yielder's own offset); concluded tick 2221; min clearance 1.46 m. Delivery gap 40.4 m, closing -0.31 (seed 0xB21004 differs from the calibration seed; inside the registered range) |
| 5 | blocked return | PASS | unchanged: ReturnBlocked 85 ticks, passer >= 30 m ahead; the episode starts a lap later (tick 4311, s 362.9) as in v8 |
| 6 | unsuitable geometry | PASS | delivery tick 1177 at s 3125.7 (v 57.2, gap 70.2, closing +0.15); no Outward between the delivery and the hairpin exit (3400); Geometry 34 + NoSide 368 (LowSpeed 185 not counted); first Outward s 3682.7 (tick 2332) after the hairpin; min clearance 2.06 m |
| 7 | two candidate passers | PASS | latched passer 0 = the authority's first passer; completed 1; delivery gap 44.0 m, closing +1.68; concluded tick 2184; min clearance 1.49 m |
| 8 | start/finish wrap | FAIL (outcome), unchanged v8 | delivery tick 1130 at s 3739.6 (v 42.7, gap 66.6, closing -3.74): `PasserNotClosing`/`Geometry`/`NoSide` across the seam; first Outward tick 4182 at s 2035 (a lap later); `wrap_crossed` false. Not in the ruling's list, hence not re-placed |
| 9 | stale or replaced signal | PASS | Stale 30 ticks, 1 episode missed |
| 10 | repeated run, bitwise | PASS | the repeated run is bitwise equal |
| 11 | flag-free baseline, bitwise | PASS | digest `0xb25915785a9b626b` equals the re-frozen value (14416495794480357140 is the v1 value) |

## Findings (evidence only; no change made)

1. **The calibration worked for the initiation precondition.** Fixtures 1, 4, 7 start an Outward episode at the
   calibrated delivery and complete it (s_r 3133.7 against the hairpin entry at 3275; v8: no episode started in any of
   them). The ported window arithmetic predicted a margin of about 189 m; the first Outward tick is 15 ticks after the
   delivery as in v7.
2. **Fixture 3 does not reach its scenario.** The registered hazard geometry (`YielderAbsoluteT`: the hazard's track `t`
   is the yielder's `t` at tick Outward + 30, 250 m ahead) was registered at v4/v5 speeds (about 47 m/s to 52 m/s); it does not follow the yielder's path. At 53 m/s the transition is 148 m long and the trigger is
   0.5 s after the Outward start: the yielder's `t` at the trigger tick is +1.33 but its path then moves 4 m to the left of
   the (curving) trajectory, so it passes 4 m beside the hazard. The v9 re-placement of the delivery (ruling) fixed the
   initiation; the hazard geometry was outside the re-placement and is therefore unchanged and the predicate is not met. A
   fixture 3 that reaches Avoidance needs a hazard placement relative to the yielder's *path* (for example the lane the
   yielder holds, as fixture 4, or a trigger after the transition): a design decision for the next ruling (v10).
3. **Fixture 8 fails as in v7 and v8** for the original reason: at the seam window the passer is slower than the yielder
   (closing -3.7 m/s) or outside the geometry window, so the maneuver is deferred across the seam and starts a lap later.
4. **Monitors.** All in-window counts are 0 for every fixture; outside the windows contact 0 and wheel-out-of-limits 0 in
   every fixture. The non-converged projection counters are 0 for #11 and up to 8 iterations (not violations) in flagged
   runs, as in v8.

## Test status after the run

`blue_flag_b2_fixtures_v9`: 22 passed, 2 ignored (#3 and #8, with the reasons above), as the repository convention for
a failed preregistered fixture. `B2 v6/v7/v8 fixture #6` stay `#[ignore]`d as superseded by v9; their earlier results are
history. v9 is the current B2 record: 9/11, with #3 (hazard placement) and #8 (seam delivery) open.
