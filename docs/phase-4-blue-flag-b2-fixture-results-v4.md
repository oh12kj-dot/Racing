# TASK-4-8 B2 scenario fixture results v4

2026-10-24. Run of the 11 preregistered v4 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v4.rs`,
committed alone as f58f6a5 before any closed-loop run with the Amendment 4 rules) on the
Amendment 4 state machine (ea9a1ef). No seed, station, hazard, warm-up, duration, fault window,
predicate, window definition or monitor definition was changed after the run, and nothing was
retried. Contract: [B2 hybrid contract](phase-4-blue-flag-b2-hybrid.md) (Amendment 4). The
[v1](phase-4-blue-flag-b2-fixture-results.md), [v2](phase-4-blue-flag-b2-fixture-results-v2.md) and
[v3](phase-4-blue-flag-b2-fixture-results-v3.md) results are kept as they are and are not merged
with this document.

**Disclosure.** The v4 fixtures were executed for the first time as part of a
`cargo test --release --workspace` verification run, after the implementation was final and
before its commit (I had not intended to run them there). They were then run once more with
`--nocapture` to capture the output. The simulation is deterministic: all 11 logs of the two runs
are byte-identical (`cmp`). Neither run led to any change of the implementation, the spec or the
runner's behaviour (only the `#[ignore]` reasons of the failing tests were added afterwards).

**Result: 8 of 11 fixtures pass (#1, #2, #4, #7, #8, #9, #10, #11, each
`ACCEPTED_BY_TEST (ADR-0008)`, which is not a proof). 3 fail (#3, #5, #6). The stop window now
closes at the episode conclusion and the first episode of every fixture ran Outward, Hold and a
checked Return inside the window with no contact, no recovery, no teleport, no non-finite state, no
non-converged projection and no wheel outside the limits (monitor events inside the windows: 0 in
all fixtures). The cap does bind, but the passer is still not passed in 6 of the 8 episodes
(see finding 1).**

Reproduce: `cargo test --release -p sim-core --test blue_flag_b2_fixtures_v4 -- --include-ignored --nocapture`.
The three failing tests are `#[ignore]`d with their reason. Evidence (per fixture log: delivery
state, state transitions with station and speeds, `separation achieved` line with `v_sep` and the
passer gap/closing, `passer centre ahead` line at the pass, per-second positions with gap and
closing, stations, final counters, monitors in and outside the window, digest):
`target/blue-flag-b2-fixtures-v4/NN_name.log` and `run_output.txt`.

## What was implemented (ea9a1ef)

- Cap (Amendment 4 item 1): an absolute speed. `v_sep` is the perceived speed on the first tick on
  which the ego is outside the pass corridor. `v_target <= min(existing limits, cap)`; cap starts at
  `v_sep`, ramps down by at most 2.0 m/s^2 to `0.90 v_sep` (`0.80 v_sep` from `s_dead` or under
  `HoldGeometryLimited`), and after the Return begins ramps up by the same rate until it reaches the
  speed profile, where it is dropped. `Planner::set_speed_cap(Option<f64>)` replaces the factor; `None`
  is bitwise unchanged (goldens, flag-free digest `0x2c948728897a46db`). `YieldStatus` reports
  `cap_speed` and `v_sep`.
- `d_pass` / `d_clear` use `v_sep`: the initiation gate has no `v_sep`, so it evaluates the window rule
  with the perceived speed at initiation; at the latch `d_pass`, `d_clear` and `s_dead` are
  recomputed (`s_r` is not). (`d_clear = 4 (sum of half lengths + 30 m)` does not depend on the speed,
  so only `d_pass` changes with `v_sep`.)
- Item 2: Avoidance in a Hold beyond `s_r` was already permitted by the Hold code (it returns before
  the `s_r` check); documented and covered by a unit test; the Return rules resume after its release.
- Runner v4: the stop window closes on the first tick after it opened on which `episodes_completed`
  or `episodes_missed` grew. (The machine has no cancellation path or counter.)
  The logs print the cumulative counters of the whole run, not those at the conclusion.

## Per-fixture verdicts

Window = first Outward up to the episode conclusion. Counters are the final cumulative values of
the 90 s run (they include the second episode of #1, #2, #4, #5, #7, which starts long after the
window closed, near the start/finish line, and is interrupted there). Reason order: PerceptionDelay,
Stale, AvoidanceActive, Coverage, Blocked, Geometry, NoSide, PathBusy, PasserNotBehind,
ReturnBlocked, HoldGeometryLimited, SettlingUnavailable, PasserNotClosing, LowSpeed (ticks). `s_r` and
`s_dead` are wrapped stations [m]. Delivery preconditions held in every fixture (gap 52.6 to 58.8
m, speeds above 15 m/s; #6 closing +24.25 m/s).

| # | Fixture | Verdict | `v_sep` [m/s], cap | First episode (ticks, yielder s) | Passer at separation (gap, closing) | Passer at the Return | `s_r` / `s_dead` | Counters (cumulative) | Exempt/not/toggles | Monitors in window / outside |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | 47.39; start 47.35, 0.90 v_sep = 42.65 from ~tick 1700, released from the Return | Outward 1551 (2471.5), Hold 1720 (2596.6), deadline Return 2366 (3020.5), concluded 2537 | 54.9 m, +1.39 | 32.9 m behind (no pass) | 3148.9 / 3009.5 | 15,0,0,0,668,191,734,0,0,1168,522,0,1115,229; started 2, completed 1, deadline 1, forced 0, interrupts_traffic 1 | 86/1083/4 | 986 ticks: 0 / 2914 ticks: ref nc 15, wheel nc 211 |
| 2 | occupied yield lane | PASS (Blocked counted 832) | 47.46; 42.71 | Outward 1552 (2472.8), Hold 1721, deadline Return 2378 (3020.1), concluded 2548 | 57.4 m, +1.32 | 30.1 m behind | 3149.3 / 3009.9 | 15,0,0,0,832,183,749,0,0,1163,506,0,1114,229; started 2, completed 1 | 86/1078/4 | 996: 0 / 2904: ref nc 13, wheel nc 212 |
| 3 | speed-only Avoidance during Outward | FAIL (outcome) | 47.41; 42.67 | Outward 1552 (2471.7), Hold 1721; Avoidance became active in the Hold at 1768 (2629 m), the yielder slowed to 12 m/s, the passer passed at tick 2114 (s 2819.2), the passer then stopped behind the hazard at 2843.5; deadline Return 2940 (3020.6), concluded 3112; interrupts_avoidance 0 | 54.5 m, +1.42 | 177.0 m behind (passer stopped) | 3149.2 / 3009.8 | 15,0,895,0,0,0,37,0,0,324,0,0,0,0; started 1, completed 1 | 69/256/2 | 1560: 0 / 2340: ref nc 10, wheel nc 138 |
| 4 | lateral hazard during Hold | PASS (Hold with Avoidance 354 ticks) | 47.35; 42.61 | Outward 1550 (2472.7), Hold 1719, Hold+AvoidanceActive from tick 2017 (2797 m), deadline Return 2371 (3025.8), concluded 2544 | 56.3 m, +1.39 | 35.0 m behind | 3149.1 / 3009.8 | 15,0,354,0,570,275,755,0,0,820,522,0,1005,223; started 2, completed 1 | 0/821/0 | 994: 0 / 2906: ref nc 11, wheel nc 220 |
| 5 | blocked return (late release 480 ticks) | FAIL (outcome) | 47.47; 42.72 | Outward 1552 (2472.5), Hold 1721, deadline Return 2363 (3020.7), concluded 2534; the authority never released the flag | 54.5 m, +1.42 | 33.3 m behind (never ahead) | 3149.1 / 3009.7 | 15,0,0,0,639,183,741,0,0,1164,522,0,1116,229; started 2, completed 1 | 82/1083/4 | 982: 0 / 2918: ref nc 14, wheel nc 218 |
| 6 | unsuitable geometry | FAIL (outcome) | 37.82; 34.04 | NoSide, LowSpeed (248 ticks, 14.2 m/s at 27.3 s), Pending; Outward 2546 (3709.5), Hold 2720, passer centre ahead at tick 2916 (s 3924.1, closing +14.21, t gap +3.55), ordinary Return 3011 (3974.7), concluded 3198. Geometry deferral: 0 ticks | 32.3 m, -2.86 | 24.6 m ahead (ordinary Return after the pass) | 223.4 / 84.4 | 15,0,0,0,13,0,244,0,0,291,0,0,539,248; started 1, completed 1, deadline 0, forced 0 | 245/47/1 | 652: 0 / 3248: ref nc 14, wheel nc 229 |
| 7 | two candidate passers | PASS (latched passer 0 = the authority's first) | 47.38; 42.65 | Outward 1552 (2471.8), Hold 1721, deadline Return 2366 (3020.4), concluded 2538 | 54.1 m, +1.43 | 32.8 m behind | 3149.3 / 3009.9 | 15,0,0,0,660,192,731,0,0,1165,520,0,1115,229; started 2, completed 1 | 84/1082/4 | 986: 0 / 2914: ref nc 17, wheel nc 277 |
| 8 | start/finish wrap | PASS (episode across the seam) | 44.79; 40.31 | Geometry 25 ticks, Outward 1540 (3959.6), Hold 1713, seam crossed in the Hold, deadline Return 3814 (1231.5), concluded 3988 | 51.6 m, +1.22 | 26.9 m behind | 1361.1 / 1221.6 | 15,0,0,0,337,223,431,0,0,2101,0,0,761,0; started 1, completed 1, deadline 1 | 439/1663/8 | 2448: 0 / 1452: 0 |
| 9 | stale or replaced signal | PASS (Stale 30 ticks, 1 episode missed) | n/a | Pending, Deferred(Stale) from 1505, Idle 1535 | n/a | n/a | none | 5,30,0,...; missed 1 | 0/0/0 | 0 ticks / 3900: ref nc 17, wheel nc 212 |
| 10 | repeated run, bitwise | PASS (repeat equal; digest `0x4bbe1adf56ba06bb`, as #1) | as #1 | as #1 | as #1 | as #1 | as #1 | as #1 | as #1 | as #1 |
| 11 | flag-free baseline, bitwise | PASS (digest `0x2c948728897a46db` equals 03b6504) | n/a | none | n/a | n/a | n/a | n/a | n/a | n/a |

Cap timeline of the first episode, identical in shape in #1, #2, #4, #5, #7 (values from #1): cap
47.35 at the latch (tick 1559, one 2.0 m/s^2 step below `v_sep` = 47.39), 45.32 at tick 1620, 42.65
(0.90 `v_sep`) at about tick 1700, constant until the Return (tick 2366), 42.82 at tick 2370
(release ramp), dropped when it reached the speed profile (48.4 m/s at the conclusion, tick 2537).
`HoldGeometryLimited` and the 0.80 cap never occurred inside any window; all `HoldGeometryLimited`
ticks in the counters belong to the second episodes after the window had closed. Contact ticks,
recoveries, teleports, non-finite states and wheels outside the limits are 0 in every window and
also outside it; the outside-window projection non-convergence is the separate flag-free hairpin
finding of TODO.md ("別件"), max 8 iterations.

Verdict basis: a fixture passes only if its registered outcome holds and no stop condition occurred.

## Findings (evidence; no change made)

1. **The cap binds, but the passer stays behind.** The cap works as designed: in #1 the yielder's
   `v_target` equals the cap (42.65 m/s) from tick 1710 on, and the realised speed falls from 47.6 to
   38.5 m/s (it settles 3 to 4 m/s below `v_target`; the longitudinal controller does not hold the
   target exactly). Nevertheless the passer does not pass in #1, #2, #4, #5, #7, #8: from tick 1740 (Hold
   start +20) the passer is in `Following` with the yielder as its lead (diagnostic re-run of #1,
   Driver `intent().mode`): passer `v_target` 41.2 to 43.7 m/s, speed 38.4 to 39.4 m/s, gap
   35 to 38 m, closing -2.2 to +0.3 m/s through most of the Hold (+3 to +4 m/s only while the passer was in
   `FreeAir` between ticks 2130 and 2250), gap never below 29 m. The Amendment 4 premise ("the passer is
   free once the ego is outside the pass corridor", Following lead filter `|dt| < 2.5 m`) does not hold
   in the run because the corridor is built once around the passer's `t` at the first tick (the
   passer's `t` is +1.7 m there, in the middle of a corner exit), and the passer then sweeps to the
   racing line (`t` -4.7 to -6.0 m) which is where the yielder holds: at tick 1740 the yielder is at
   `t` = -6.46 m and the passer at -4.95 m (`|dt|` 1.5 m), at tick 1980 both are at -6.0 m. The
   deterministic side rule chose Right with an offset of only about -0.4 m from the reference line at
   the station of the Hold (v3 logs, same layout: yielder `t` in the Hold against the flag-free yielder at the same
   stations: -6.42 against -6.02 at 2676 m, -6.07 against -5.71 at 2779 m). `separation achieved`
   (passer-based corridor at the first tick) therefore does not imply a lateral gap during the Hold.
   The deadline Return (`s_dead` 3009.5 m) fired in every such fixture with the passer 27 to 35 m
   behind and gate T without the exemption passing.
2. **Where the passer did pass** (#6 and #3), it was because the yielder braked hard for another reason:
   #6 in the hairpin braking zone (closing +14.2 m/s at the pass, ordinary Return 24.6 m ahead of the
   passer) and #3 for the hazard on the line (yielder 12 m/s, closing +13.1 m/s). #6 is the one
   genuine ordinary Return of the run (passer ahead by more than the half lengths + 10 m, authority
   release, gate G and T).
3. **#3 placement miss (mine).** The hazard station was calibrated flag-free with the yielder on
   the reference line (Avoidance onset 2546 m, mid-Outward). In the run the yielder is already in the
   right lane (`t` -2.6 at tick 1559 and -6.4 by tick 1680) while the hazard is on the line at `t`
   -1.08 m, 5 m to the side, so the Avoidance request began later (tick 1768, 2629 m), after the Outward
   had ended (tick 1721, 2597 m): `interrupts_avoidance` 0. #4 (hazard in the chosen lane) did
   reach Avoidance in the Hold (354 ticks, from tick 2017 at 2797 m) with no contact. Hold beyond `s_r`
   with Avoidance (item 2) was not exercised by any fixture (the unit test covers it).
4. **#5 predicate.** `BlockedReturn` needs the passer 30 m or more ahead with the Return blocked for 30
   ticks. The passer never got ahead (finding 1), the authority never released the flag, and the late
   release fault (480 ticks) therefore never started.
5. **#6 predicate.** The registered `Deferral(Geometry)` is not observed (0 ticks). In v3 the Geometry
   deferral (417 ticks) came after the first episode, on the second approach to the hairpin; with the cap
   the first episode ends earlier (the pass completes), so the second approach is a different
   situation. The Amendment 4 implementation re-run of v3 #6 (identical layout and code) shows the same
   0 ticks; v3 #6 was `#[ignore]`d in ea9a1ef for that reason. The v3 verdict stays in the v3 results.
6. **Window definition worked.** The window closed at the completion of the first Return (ticks 2534
   to 2548 for #1, #2, #4, #5, #7; 3112 for #3; 3198 for #6; 3988 for #8), 100 to 190 ticks after
   the Return began (the cap release ramp). The hairpin wheel-projection non-convergence that stopped
   six v3 fixtures occurs only outside the windows (ticks 2677+), counted and not decisive.
7. **Exemption telemetry** (Amendment 2 item 4), first episodes: toggles 4 in #1/#2/#5/#7 (cumulative),
   0 in #4 (the hazard blocks the exemption in the Hold), 2 in #3, 1 in #6, 8 in #8 over 2.4 km.
   No hysteresis was added.
8. **Test-suite side effects.** The v3 evidence logs of #6, #8, #9, #11 were overwritten by the first
   workspace test run after the implementation (the v3 runner writes there); they were regenerated
   at 295ae98 in a separate worktree and restored (the other seven logs were byte-identical to the
   regeneration, so the regeneration is deterministic).

## Verification

`cargo test --release --workspace --no-fail-fast` (all pass; the three failing v4 tests, the v3 #6 test
and the earlier ignored ones are `#[ignore]`d), `cargo test --release -p sim-driver --features
observation` (160 passed, 6 ignored), `cargo fmt --check`, `cargo clippy --workspace --all-targets -D
warnings` (also with `sim-driver/observation`) and `git diff --check` pass. The signal-bearing frozen
trace of `blue_flag_transport.rs` was re-frozen (fb6acf1; the no-signal trace is unchanged).
New unit tests: first cap value and ramp down from `v_sep`, equal-rate release and drop at
the profile, limited-cap ramp (181 ticks for 6 m/s), `v_sep` latched once and `s_dead` recomputed,
`d_pass` / `d_clear` as functions of `v_sep`, the cap limits the Planner's `v_target` as an absolute
speed (binds on a straight), Avoidance in a Hold beyond `s_r` allowed with Return after its release,
the episode conclusion by counters, v4 differs from v3 only in #3 and #4.
