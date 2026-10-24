# TASK-4-8 B2 scenario fixtures v7 results

2026-10-24. Run of the 11 preregistered v7 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v7.rs`,
committed alone as 777660d before the run) on the unchanged Amendment 5 state machine (c642e98).
Contract: [B2 hybrid contract](phase-4-blue-flag-b2-hybrid.md) (Amendment 7, fixture corrections only; no
behaviour code changed). The run was executed once, explicitly
(`B2_WRITE_EVIDENCE=1 cargo test --release -p sim-core --test blue_flag_b2_fixtures_v7 -- --include-ignored
--nocapture --test-threads=1`, 15.0 s). Nothing was retried and nothing in the spec or the runner was changed
after the run (only the `#[ignore]` attributes: passes joined the suite, the failure carries its reason).
[v1](phase-4-blue-flag-b2-fixture-results.md), [v2](phase-4-blue-flag-b2-fixture-results-v2.md),
[v3](phase-4-blue-flag-b2-fixture-results-v3.md), [v4](phase-4-blue-flag-b2-fixture-results-v4.md),
[v5](phase-4-blue-flag-b2-fixture-results-v5.md) and [v6](phase-4-blue-flag-b2-fixture-results-v6.md) are kept
as they are and not merged.

**Result: 10 of 11 fixtures pass (#1 to #7, #9, #10, #11, each `ACCEPTED_BY_TEST (ADR-0008)`, which is not a
proof). 1 fails (#8) on its registered outcome, not on a stop condition.** No contact, recovery, teleport,
non-finite state, non-converged projection or wheel outside the limits occurred inside any stop window (all 11
fixtures: 0). #1, #2, #4, #5, #6, #7 and #9 to #11 are v6 as they were (same ticks, stations and digests: #1 and
#10 `0xee5ca8638b2b74fd`, #11 `0x2c948728897a46db`).

Evidence: `target/blue-flag-b2-fixtures-v7/NN_name.log` and `run_output.txt` (the v1 to v6 evidence directories
were not touched).

## Fixtures

`q` is the yielder's offset from the reference trajectory. **Clearance** is the minimum, over the yielder's four
wheel contact points and all ticks of the episode window (first Outward to the conclusion, first episode only),
of the lateral distance from the wheel to the nearest track limit on its side (positive inside).

| # | Fixture | Verdict | Key evidence | Min clearance [m] (tick, yielder s) |
|---|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | delivery 1500, concluded 2222; as v6 | 2.74 (2221, 2946) |
| 2 | occupied yield lane | PASS (Blocked 280 ticks) | concluded 2515; as v6 | 1.62 (2453, 3097) |
| 3 | speed-only Avoidance during Outward | PASS (1 Avoidance interruption, 1 settling) | Outward 1515; hazard at tick 1545 at s 2715.4, t -1.54 (the yielder's absolute t, 250 m ahead); Interrupted 1560, Settling 1561, Hold 1600 (q +2.24); episode 1 concluded 2378; episode 2 separation 4672, pass tick 4942; passer Following 32 / FreeAir 902 ticks in the Hold | 1.48 (2346, 3124) |
| 4 | lateral hazard during Hold | PASS (Hold with Avoidance 31 ticks) | concluded 2506; as v6 | 1.50 (2453, 3098) |
| 5 | blocked return | PASS (ReturnBlocked 263 ticks, passer >= 30 m ahead) | concluded 2508; as v6 | 1.24 (2478, 3115) |
| 6 | unsuitable geometry | PASS | delivered tick 1450 at s 3263.1; no Outward until s 3709.5 (hairpin exit 3400); Geometry 0 + NoSide 238, LowSpeed 248 not counted; as v6 | 1.60 (2578, 3728) |
| 7 | two candidate passers | PASS (latched passer 0) | concluded 2219; 2 episodes; as v6 | 2.75 (2218, 2944) |
| 8 | start/finish wrap | FAIL (outcome) | see finding 1: delivered tick 1218 at s 3739.6 (`L` 4139.1, window [3739.1, 3889.1], gap 51.7 m, closing -1.40); Deferred(Geometry) from tick 1348 (s 3823), NoSide from 1971; first Outward tick 2090 at s 222.3 (after the seam), separation 2203, Hold 2261, pass 2470 (s 457), Return 2569, concluded tick 2753 at s 619.5; `wrap_crossed` false | 1.39 (2720, 600) |
| 9 | stale or replaced signal | PASS (Stale 30 ticks, 1 episode missed) | as v6 | none |
| 10 | repeated run, bitwise | PASS | digest `0xee5ca8638b2b74fd`, as #1 | as #1 |
| 11 | flag-free baseline, bitwise | PASS | digest `0x2c948728897a46db` equals 03b6504 | none |

Monitors: all in-window counts 0 for every fixture (#3: 863 checked ticks, #8: 663); outside the windows contact 0
and wheel-out-of-limits 0 in every fixture (non-converged projections occur outside the windows only, the
flag-free hairpin finding in TODO.md; #8 has none at all). #3 counters (reason order of v5): 15,0,0,0,245,406,585,
0,0,934,0,0,957,220 over its 2 episodes (2 started / 2 completed / 0 missed; `interrupts_avoidance` 1).
#8 counters: 15,0,0,0,19,623,119,0,0,308,0,0,115,0; 1 started / 1 completed / 0 missed.

**Minimum realised limit clearance over all episode windows: 1.24 m (#5, tick 2478, s 3115)**; then 1.39 m (#8),
1.48 m (#3), 1.50 m (#4), 1.60 m (#6), 1.62 m (#2); #1 and #7 stay above 2.7 m.

## Findings (evidence only; no change made)

1. **#8: the Outward started after the seam because the deferrals ran through it.** The v7 delivery works as
   registered (tick 1218, yielder at s 3739.6, 399.5 m before `L`, passer in range). The yielder then waited:
   PasserNotClosing (closing -1.4 to -0.6 m/s) until tick 1348, then `Deferred(Geometry)` for 623 ticks while it
   crossed the seam (s 4139.1) and ran to s 147, then NoSide for 119 ticks, and started its Outward at tick 2090,
   s 222.3, about 222 m after the seam. The predicate needs the wrap between the first Outward and the
   conclusion; the Outward is after the seam, so the predicate fails although the episode itself was clean
   (pass tick 2470, Return 2569, concluded 2753, no contact, no in-window monitor event, clearance 1.39 m). The
   delivery-window rule is satisfied; "the maneuver spans the seam" is not, because the deferral time (about
   740 ticks, 870 m) is not bounded by the delivery window.
2. **#3 as corrected.** With the hazard at the yielder's absolute t (-1.54 m) the yielder, moving to the left
   offset (q +0.97 at tick 1560), was Interrupted (tick 1560) and a replacement path installed (Settling, tick
   1561); the Hold followed. The registered outcome holds. Episode 1 ended at tick 2378 and the pass came in
   episode 2 (tick 4942); this is as for fixture 4 and does not enter the predicate.
3. **Clearance.** The minimum over the windows (1.24 m, #5) is unchanged from v6 (the #3 value is now 1.48 m
   instead of 1.13 m). The Stage C report must still give the minimum realised limit clearance of yielding cars
   (Amendment 6).

## Verification

Run once, explicitly, as above. Afterwards (results in the final task report): `cargo test --release
--workspace` (the failing v7 test #8 and the already ignored older ones are `#[ignore]`d with their reasons),
`cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `git diff --check`. New unit tests in
the v7 runner: v7-versus-v6 differences (fixture 3 lane, fixture 8 window), the seam window `[L-400, L-250]`,
the absolute-t hazard placement, plus the v6 mechanics tests.
