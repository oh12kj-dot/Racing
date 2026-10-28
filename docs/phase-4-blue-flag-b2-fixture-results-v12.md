# TASK-4-8 B2 scenario fixtures v12 results

2026-10-28. One run of the 11 preregistered v12 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v12.rs`, committed
with its runner as 38269cb before the run) on the ADR-0012 Amendment 1 code (19c89ec). Run once, explicitly:
`B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v12 cargo test --release -p sim-core --test
blue_flag_b2_fixtures_v12 -- --include-ignored fixture_ --test-threads=4` (8.8 s). Nothing was retried or tuned.
Evidence: `target/blue-flag-b2-fixtures-v12/NN_name.log`.

Contract: [Amendment 1 ruling](predictive-safety.md) (item 2): every scenario delivers its flag event-relative, on the
first tick the registered delivery precondition holds, with a bounded wait (`NO_DELIVERY`). v12 = v11 with only the
delivery rule changed: first tick with a flag for the yielder, the yielder inside a 150 m station window (start = the
flag-free yielder station at the v11 delivery tick: 2350 m for #1, #3, #4, #5, #7; 2430 m for #2, #9, #10, #11; the v11
windows of #6 and #8), passer gap 40 m to 80 m, both speeds at least 15 m/s and the passer closing (speed difference
at least -0.5 m/s, the contract's `MAX_PASSER_SLOWER_MPS`). Predicates, hazards, release rules, monitors and seeds are v11's.

**Result: 8 of 11 pass (#1, #2, #3, #6, #7, #9, #10, #11). #4, #5 and #8 fail (outcome).** No `NO_DELIVERY`: the rule
opened in every window, at the tick the flag-free scan had predicted. Contact, recovery, teleport, non-finite state and
non-converged projection are 0 in every stop window and outside it. The threshold of 10 of 11 was not reached, so the v11
runner and spec are kept.

| # | Fixture | Verdict | Delivery tick / yielder s / gap / closing | Key evidence |
|---|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | 1392 / 2435.1 / 42.9 m / -0.49 m/s | episode concluded tick 4047, min limit clearance 1.18 m |
| 2 | occupied yield lane | PASS | 1386 / 2430.7 / 74.7 m / +1.58 m/s | Blocked deferral 6 ticks |
| 3 | speed-only Avoidance during Outward | PASS | 1372 / 2416.6 / 42.7 m / -0.50 m/s | hazard at tick 3441, 2 episodes started, concluded tick 4204, min clearance 1.52 m |
| 4 | lateral hazard during Hold | **FAIL** | 1431 / 2474.0 / 46.1 m / -0.50 m/s | no episode started, `PasserNotClosing` (slower_waits) 2,204 ticks |
| 5 | blocked return | **FAIL** | 1390 / 2433.9 / 42.8 m / -0.49 m/s | no episode started, slower_waits 2,453 ticks, ReturnBlocked 0 |
| 6 | unsuitable geometry | PASS | 1179 / 3125.1 / 67.2 m / +0.39 m/s | no Outward in the hairpin interval, Geometry/NoSide deferrals |
| 7 | two candidate passers | PASS | 1413 / 2454.7 / 43.2 m / -0.48 m/s | concluded tick 4013, min clearance 1.13 m |
| 8 | start/finish wrap | **FAIL** | 887 / 3599.1 / 47.2 m / +4.54 m/s | first Outward tick 902 (s 3606.5), `wrap_crossed` false: same limit as v10 and v11 |
| 9 | stale or replaced signal | PASS | 1385 / 2430.3 / 75.9 m / +1.59 m/s | Stale 30 ticks, missed episode 1 |
| 10 | repeated run bitwise | PASS | 1387 / 2430.5 / 76.6 m / +1.54 m/s | two runs identical; no episode started (NoSide), so the trace equals the flag-free trace |
| 11 | flag-free baseline bitwise | PASS | none (not delivered) | digest `0xb95dfed3f85464ec` (re-frozen for Amendment 1) |

## Reading

* The delivery rule did what it was registered to do. Only #4 and #5 failed on the same cause as v11
  (`PasserNotClosing`), and the new rule did not repair them: the rule opened at the first tick with closing at or above
  -0.5 m/s (-0.50 and -0.49), and the passer then fell back to a following gap of 43 m to 46 m behind a yielder of the same
  speed (the precondition held on 28 to 53 of the 163 window ticks, at the threshold). The yielder machine
  (`slower_waits`) never started an episode in 90 s, so Hold-time Avoidance (#4) and the late-return block (#5) were never
  exercised. This is a property of the scenario under Amendment 1 (the passer follows rather than closes), not a safety finding.
* #1, #3 and #7 pass but start their episode late (Outward near tick 3400 for #1), when the passer eventually closes
  on the yielder. The delivery is event-relative; the start of the episode is the machine's own decision.
* #8 is the known fixture limit (the episode concludes before the seam); it was not changed.
* Fixture 10's digest equals fixture 11's: with the flag delivered, the yielder never left the racing line (NoSide), so the
  repeat test is bitwise but exercises no episode. Left as registered.
