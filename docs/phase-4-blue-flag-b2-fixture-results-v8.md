# TASK-4-8 B2 scenario fixtures v8 results

2026-10-26. One run of the 11 preregistered v8 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v8.rs`, committed
alone as b480af6 before the run) on the unchanged Amendment 10 state machine and the lateral controller redesign
(bb19dd0). Run once, explicitly: `B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v8 cargo test --release
-p sim-core --test blue_flag_b2_fixtures_v8 -- --include-ignored --nocapture --test-threads=1` (25.9 s). Nothing was
retried and nothing in the spec or the runner was changed after the run. Evidence: `target/blue-flag-b2-fixtures-v8/NN_name.log`,
`target/v8_run_output.txt`. v1 to v7 results are kept as they are.

Contract: [lateral controller redesign, ruling after Amendment 2 verification, item 2](lateral-controller-redesign.md).
v8 = v7 with one change: the delivery tick of the tick-rule fixtures (#1 to #5, #7, #9, #10) is 1388 instead of 1500,
chosen by flag-free calibration only (the yielder first at or beyond s = 2431 m, the v7 delivery station). Predicates,
seeds, layouts, hazards, release rules, event-relative windows (#6, #8) are the v7 ones.

**Result: 6 of 11 fixtures pass (#2, #5, #6, #9, #10, #11). 5 fail (#1, #3, #4, #7, #8), all on non-initiation: no
Outward episode starts (episodes started 0).** No stop condition fired: no contact, recovery, teleport, non-finite
state or wheel outside the limits in any stop window (all 11: 0), and none outside a window either. The ruling's
requirement that #3 reach its Avoidance-interruption scenario is **not met** (no episode started, the hazard was never
spawned).

## Fixtures

| # | Fixture | Verdict | Key evidence |
|---|---|---|---|
| 1 | ordinary two-car lapping | FAIL (outcome) | delivery 1388, yielder s 2431.6, v 55.5; passer 74.7 m behind, closing +1.58. `Deferred(Geometry)` from tick 1403 (s 2446.5, v 55.8) for 734 ticks, then `PasserNotClosing` (slower_waits 2485); episodes started 0 |
| 2 | occupied yield lane | PASS (Blocked 8 ticks) | v7 had 280 Blocked ticks; the predicate is met by 8 ticks. No episode started |
| 3 | speed-only Avoidance during Outward | FAIL (outcome) | as #1 (delivery s 2430.6, v 55.5, gap 74.1, closing +1.61); no Outward, hazard never spawned, 0 Avoidance interruptions |
| 4 | lateral hazard during Hold | FAIL (outcome) | as #1 (gap 76.9, closing +1.59); no Outward, no Hold |
| 5 | blocked return | PASS (ReturnBlocked 85 ticks, passer >= 30 m ahead) | the episode did not start at the delivery: first Outward tick 4311 at s 362.9 (second lap), concluded tick 5036; min limit clearance 1.84 m (tick 4981, s 915) |
| 6 | unsuitable geometry | PASS | delivery tick 1354 at s 3262.1 (v 25.7, gap 79.9); Geometry 0 + NoSide 252 (LowSpeed 189 not counted); no Outward before the hairpin exit (3400), first Outward s 3681.5; min clearance 2.11 m |
| 7 | two candidate passers | FAIL (outcome) | as #1 (gap 74.3, closing +1.58); latched None vs authority Some(0); episodes started 0 |
| 8 | start/finish wrap | FAIL (outcome) | delivery tick 1130 at s 3739.6 (v 42.7, gap 66.7, closing -3.84, L 4139.1); `PasserNotClosing` then `Deferred(Geometry)` from tick 1261 across the seam; first Outward None, wrap_crossed false |
| 9 | stale or replaced signal | PASS (Stale 30 ticks, 1 episode missed) | as v7 in outcome |
| 10 | repeated run, bitwise | PASS | digest `0x98b12850ae8011ff` (equals #11: the deferral leaves every Driver output bitwise the flag-free trace) |
| 11 | flag-free baseline, bitwise | PASS | digest `0x98b12850ae8011ff` equals the re-frozen value |

Monitors: all in-window counts are 0 for every fixture. Outside the windows contact 0 and wheel-out-of-limits 0 in
every fixture; the non-converged projection counters are 0 for #11 and up to 8 iterations (not violations here) in
the flagged runs.

## Findings (evidence only; no change made)

1. **The delivery station was matched; non-initiation persisted.** At the v7 delivery station (s 2431 m) the yielder
   is now at 55.5 m/s, not 46.8 m/s. The first evaluation after the perception delay already returns
   `Deferred(Geometry)` (tick 1403, s 2446.5). The geometry condition `L_out + d_pass + d_clear <= s_r - s0` therefore
   fails at 55.8 m/s at a station where it held at 46.8 m/s. The flag-free calibration could not match the speed:
   along this straight the yielder is on the speed profile (55.2 to 55.6 m/s at s = 2431 for every start station tried,
   1460 m to 2060 m); the pre-redesign controller lagged the profile by about 9 m/s there. The speed, not only the
   station, is therefore part of the v7 calibration condition, and the pure placement correction of ruling item 2
   did not reproduce it. Tick 1388 is the earliest tick with the yielder at 2431 m; a delivery at the speed of 46.8 m/s
   would be at s about 2200 m (tick about 1120), where the passer is slower than the yielder (closing about -3.6 m/s).
2. **After the straight the wait becomes `PasserNotClosing`** (slower_waits 2485 of the 5400 ticks, in #1/#3/#4/#7): the
   passer is more than 0.5 m/s slower than the yielder or out of range for most of the rest of the lap.
3. **#5 and #6 pass differently from v7.** #5 passes only because an episode starts a lap later (tick 4311, s 362.9);
   #6 is the hairpin predicate and is met as in v7. #2 is met by 8 Blocked ticks.
4. **#8 is the v7 failure again** (Geometry/NoSide deferral across the seam); its delivery is event-relative and was not
   changed by v8; here the passer closing is also negative (-3.84 m/s) at the delivery.

No retry, no adjustment. The fixture-placement approach of the ruling (re-place the delivery) is not sufficient; the
next step is an Opus decision (delivery rule that also fixes the yielder speed, or a speed-limited yielder).
