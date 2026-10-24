# TASK-4-8 B2 scenario fixtures v6 results

2026-10-24. Run of the 11 preregistered v6 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v6.rs`,
committed alone as 7b81b60 before the run) on the unchanged Amendment 5 state machine (c642e98).
Contract: [B2 hybrid contract](phase-4-blue-flag-b2-hybrid.md) (Amendment 6, fixture disposition only; no
behaviour code changed). The run was executed once, explicitly
(`B2_WRITE_EVIDENCE=1 cargo test --release -p sim-core --test blue_flag_b2_fixtures_v6 -- --include-ignored
--nocapture --test-threads=1`, 14.1 s). Nothing was retried and nothing in the spec or the runner was changed
after the run (only the `#[ignore]` attributes: passes joined the suite, failures carry their reason).
[v1](phase-4-blue-flag-b2-fixture-results.md), [v2](phase-4-blue-flag-b2-fixture-results-v2.md),
[v3](phase-4-blue-flag-b2-fixture-results-v3.md), [v4](phase-4-blue-flag-b2-fixture-results-v4.md) and
[v5](phase-4-blue-flag-b2-fixture-results-v5.md) are kept as they are and not merged.

**Result: 9 of 11 fixtures pass (#1, #2, #4, #5, #6, #7, #9, #10, #11, each `ACCEPTED_BY_TEST (ADR-0008)`,
which is not a proof). 2 fail (#3, #8), both on their registered outcome, neither on a stop condition.**
No contact, recovery, teleport, non-finite state, non-converged projection or wheel outside the limits
occurred inside any stop window (all 11 fixtures: 0). #1, #2, #4, #5, #7 and #9 to #11 are v5 as they were
(same ticks, stations and digests: #1 and #10 `0xee5ca8638b2b74fd`, #11 `0x2c948728897a46db`).

Evidence (per fixture log with delivery state, hazard appearance, transitions, separation with `v_sep`, Hold
start, pass, stations, per-second positions, Hold evidence, minimum limit clearance, hairpin interval, counters,
monitors, digest): `target/blue-flag-b2-fixtures-v6/NN_name.log` and `run_output.txt`. The v1 to v5 evidence
directories were not touched.

## Fixtures

`q` is the yielder's offset from the reference trajectory. **Clearance** is the minimum, over the yielder's four
wheel contact points and all ticks of the episode window (first Outward to the conclusion, first episode only),
of the lateral distance from the wheel to the nearest track limit on its side (positive inside; bisection over
`is_within_limits`; the limit is the outer edge of the kerb).

| # | Fixture | Verdict | Key evidence | Min clearance [m] (tick, yielder s) |
|---|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | delivery tick 1500 (gap 56.4 m), Outward 1515, separation 1621 (`v_sep` 48.25), Hold 1674 (q +4.15), pass tick 1954 (closing +14.55), concluded 2222; passer FreeAir 376/376 | 2.74 (2221, 2946) |
| 2 | occupied yield lane | PASS (Blocked 280 ticks) | as #1; pass 1966; Avoidance 31 ticks, Settling 2062, Return 2345, concluded 2515 | 1.62 (2453, 3097) |
| 3 | speed-only Avoidance during Outward | FAIL (outcome) | see finding 1: `interrupts_avoidance` 0, settlings 0; Outward 1515, hazard at tick 1545 at s 2715.4, t -5.55; pass 2507 (Hold to `s_r`, forced Return 2559, HoldGeometryLimited 218, cap 0.80 `v_sep`), concluded 2741; passer Following 97, Avoiding/other 297, FreeAir 491 | 1.13 (2740, 3267) |
| 4 | lateral hazard during Hold | PASS (Hold with Avoidance 31 ticks) | hazard tick 1734 at s 2865.3, t +4.12 (the Hold lane); Avoidance in the Hold; deadline Return 2336, concluded 2506; no pass in episode 1, passed in episode 2 (tick 5098); passer Following 397/974 | 1.50 (2453, 3098) |
| 5 | blocked return | PASS (ReturnBlocked 263 ticks with the passer >= 30 m ahead) | pass 1953; authority drop withheld; deadline Return 2336 (passer 83 m ahead), concluded 2508 | 1.24 (2478, 3115) |
| 6 | unsuitable geometry | PASS | delivered tick 1450 at s 3263.1 (25.2 m/s, gap 79.8 m); hairpin exit s 3400 (curvature < 0.005 on the 25 m grid after the entry 3275); no Outward from s 3263 to 3400 (the first at tick 2546, s 3709.5); counters Geometry 0 + NoSide 238 (LowSpeed 248 not counted); clean pass (tick 2923) and Return | 1.60 (2578, 3728) |
| 7 | two candidate passers | PASS (latched passer 0 = the authority's first) | as #1; pass 1952; episode 1 concluded 2219; episode 2 (passer 2) 4678 to 5344 | 2.75 (2218, 2944) |
| 8 | start/finish wrap | FAIL (outcome) | see finding 2: delivered tick 805 at s 3539.4 (`L` 4139.1, window [3539.1, 3739.1], gap 65.8 m); Outward 953 at s 3605.8 (side Right), separation 1091, Hold 1154, pass 1403, Return 1488, concluded tick 1696 at s 3938; `wrap_crossed` false | 2.65 (1636, 3909) |
| 9 | stale or replaced signal | PASS (Stale 30 ticks, 1 episode missed) | no episode, no window | none |
| 10 | repeated run, bitwise | PASS (two runs equal) | digest `0xee5ca8638b2b74fd`, as #1 | as #1 |
| 11 | flag-free baseline, bitwise | PASS | digest `0x2c948728897a46db` equals 03b6504 | none |

Counters (final, cumulative, in the reason order of v5: PerceptionDelay, Stale, AvoidanceActive, Coverage,
Blocked, Geometry, NoSide, PathBusy, PasserNotBehind, ReturnBlocked, HoldGeometryLimited, SettlingUnavailable,
PasserNotClosing, LowSpeed) and monitors:

| # | Counters | Episodes started / completed / missed | Exempt / not / toggles | Monitors in window (checked ticks) | Outside window (checked ticks) |
|---|---|---|---|---|---|
| 1 | 15,0,0,0,129,0,0,0,0,376,0,0,0,0 | 1/1/0 | 369 / 8 / 1 | all 0 (707) | contact 0, ref nc 22, wheel nc 251 (3193) |
| 2 | 15,0,31,0,280,0,0,0,0,505,6,0,0,0 | 1/1/0 | 323 / 184 / 1 | all 0 (1000) | contact 0, ref nc 24, wheel nc 242 (2900) |
| 3 | 15,0,0,0,332,0,0,0,0,885,218,0,0,0; forced 1 | 1/1/0 | 474 / 412 / 7 | all 0 (1226) | contact 0, ref nc 25, wheel nc 251 (2674) |
| 4 | 15,0,31,0,418,367,491,0,0,943,0,0,1119,225; deadline 1 | 2/2/0 | 388 / 557 / 1 | all 0 (991) | contact 0, ref nc 15, wheel nc 219 (2909) |
| 5 | 15,0,0,0,128,0,0,0,5,662,0,0,0,0; deadline 1 | 1/1/1 | 610 / 53 / 4 | all 0 (993) | contact 0, ref nc 24, wheel nc 255 (2907) |
| 6 | 15,0,0,0,238,0,238,0,0,298,0,0,589,248 | 1/1/0 | 179 / 120 / 1 | all 0 (657) | contact 0, ref nc 14, wheel nc 229 (3293) |
| 7 | 15,0,0,0,158,436,514,0,0,685,0,0,1272,229 | 2/2/0 | 685 / 2 / 1 | all 0 (704) | contact 0, ref nc 26, wheel nc 320 (3196) |
| 8 | 15,0,0,0,25,0,1,0,0,334,0,0,132,0 | 1/1/0 | 335 / 0 / 0 | all 0 (743) | all 0 (3852) |
| 9 | 5,30,0,...; missed 1 | 0/0/1 | 0 / 0 / 0 | none (0) | contact 0, ref nc 17, wheel nc 212 (3900) |

"nc" is a non-converged projection (the flag-free hairpin finding in TODO.md, "別件"); it occurs outside the
windows only and decides nothing.

## Findings (evidence only; no change made)

1. **#3: the registered hazard did not end up in the yielder's lane (spec defect).** The spec implemented
   "current lane" as v5's `HazardLane::YielderLane` (offset from the reference trajectory preserved:
   `hazard.t = traj.t_at(s_hazard) + (y.t - traj.t_at(s_yielder))`). At the trigger tick 1545 (30 ticks into
   Outward) the yielder had only just left the line (q about +0.5 m, t -1.54 m), so the hazard was put at
   t -5.55 m, 0.5 m off the reference line. The yielder then moved to q +3.4 to +4.2 (t about -2.6 to -1.5)
   and passed the hazard about 3 m beside it (t -2.6 against -5.55): Avoidance never became active (`AvoidanceActive` 0 ticks,
   `interrupts_avoidance` 0), as in v5. The Amendment text gives "its t at the trigger tick" (t = -1.54 m);
   the runner and the unit test follow the trajectory-relative offset of fixture 4 instead. The behaviour
   under test did not decide this outcome. The passer avoided the hazard (Avoiding while 97 ticks were
   Following), the pass came late (tick 2507) after a 218-tick HoldGeometryLimited and a forced Return, then
   concluded cleanly (no contact).
2. **#8: the whole episode fits before the seam.** The event-relative delivery works as intended (tick 805
   at s 3539.4, the lower window edge, passer 65.8 m behind). The maneuver started at once after a
   PasserNotClosing/NoSide wait (Outward at s 3605.8) and the episode, including the Return, concluded at
   s 3938, about 200 m before the seam `L` = 4139.1. The registered window [L-600, L-400] is therefore too
   early for an episode that takes about 330 m to complete here; the window rule is satisfied but "the
   window must span the seam" is not.
3. **#6 as revised.** With the revised predicate (Amendment 6) the pass is made on the geometry: NoSide
   238 ticks, LowSpeed 248 ticks (not counted), Geometry 0 ticks. The first Outward is at s 3709.5, after
   the hairpin exit at s 3400.
4. **Minimum realised limit clearance (Stage C must report this).** Over the eight episode windows the minimum
   is 1.13 m (#3, at the end of its Return at s 3267, near the hairpin entry), then 1.24 m (#5, s 3115),
   1.50 m (#4), 1.60 m (#6) and 1.62 m (#2); #1, #7 and #8 stay above
   2.6 m. The episode windows are the first episode of each fixture. No wheel left the limits in any episode window (0 events). The overshoot of the commanded offset (realised |q| 3.3 to
   4.2 m against the 3.15 m target) is as in v5.
5. **Pass and Hold behaviour.** In #1, #2, #5, #6, #7 and #8 the passer ran in `FreeAir` for the whole Hold
   (0 Following ticks) and passed (closing +13 to +16 m/s); #4 and #3 are the hazard cases with Following phases.
6. The cap bound as in v5 (yielder 3 to 4 m/s under the cap in the Hold, for example #1: 48.5 m/s at
   separation, 40.6 m/s at the pass, cap 43.43). The hairpin exit station used by #6 is 3400.0 m
   (the first 25 m grid station after 3275 with |curvature| below 0.005).

## Verification

Run once, explicitly, as above. Afterwards (results in the final task report): `cargo test --release
--workspace` (the two failing v6 tests, and the already ignored older ones, are `#[ignore]`d with their
reasons), `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `git diff --check`.
New unit tests in the v6 runner: v6-versus-v5 differences, the seam delivery window and the other delivery
rules, the hairpin exit station, the signed limit clearance, plus the v5 mechanics tests.
