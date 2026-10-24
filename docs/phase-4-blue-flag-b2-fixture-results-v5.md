# TASK-4-8 B2 scenario fixture results v5

2026-10-24. Run of the 11 preregistered v5 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v5.rs`,
committed alone as 2caefa6 before any closed-loop run with the Amendment 5 rules) on the Amendment 5
state machine (c642e98). Nothing was retried and no seed, station, trigger, hazard geometry, delivery
rule, release rule, warm-up, duration, predicate, window definition or monitor definition was changed
after the run. Contract: [B2 hybrid contract](phase-4-blue-flag-b2-hybrid.md) (Amendment 5). The
[v1](phase-4-blue-flag-b2-fixture-results.md), [v2](phase-4-blue-flag-b2-fixture-results-v2.md),
[v3](phase-4-blue-flag-b2-fixture-results-v3.md) and [v4](phase-4-blue-flag-b2-fixture-results-v4.md)
results are kept as they are and are not merged with this document.

**Disclosure.** Before the registered run, the v5 test binary contained (and ran, with the fixtures
`#[ignore]`d) a smoke test of the orchestration mechanics on a synthetic two-car layout that is not a
registered fixture: a hazard car spawned into the running World, the ghost handling of the authority
wiring and the complete snapshots. It executed no v5 fixture. The registered run was executed once,
explicitly (`B2_WRITE_EVIDENCE=1 cargo test --release -p sim-core --test blue_flag_b2_fixtures_v5 --
--include-ignored --nocapture`, 2.14 s).

**Result: 8 of 11 fixtures pass (#1, #2, #4, #5, #7, #9, #10, #11, each `ACCEPTED_BY_TEST (ADR-0008)`,
which is not a proof). 3 fail (#3, #6, #8), all on their registered outcome, none on a stop condition.**
No contact, recovery, teleport, non-finite state, non-converged projection or wheel outside the limits
occurred inside any stop window (all 11 fixtures: 0). With the target outside the reference-line
corridor, the passer ran in `FreeAir` during the whole Hold and passed the yielder in #1, #2, #5, #6,
#7 and #8 (0 `Following` Hold ticks), and passed in #3 as well after a late `Following` phase (92
ticks) behind a slowed yielder. The exception is #4, where the hazard in the Hold lane made the yielder
dodge back toward the line in front of the passer and no pass happened in the first episode.

Reproduce: `B2_WRITE_EVIDENCE=1 cargo test --release -p sim-core --test blue_flag_b2_fixtures_v5 --
--include-ignored --nocapture`. The three failing tests are `#[ignore]`d with their reason; the eight
passing ones run in the normal suite (no evidence is written without `B2_WRITE_EVIDENCE`). Evidence
(per fixture log: delivery state, hazard appearance, state transitions with station and speeds,
`separation achieved` with `v_sep`, `Hold begins` with the offset, `passer centre ahead`, stations,
per-second positions with the yielder offset `q`, the gap, the closing speed and the passer's Driver
mode and lead gap, Hold evidence, final counters, monitors, digest):
`target/blue-flag-b2-fixtures-v5/NN_name.log` and `run_output.txt`.

## What was implemented (c642e98)

- Pass corridor (Amendment 5 item 1): `T(s) +- half` around the reference trajectory,
  `half = ego projected half width + passer projected half width + 1 m` (here `half = 3.05 m` at zero
  yaw, car width 2.05 m). The yield target is `+-(half + 0.1 m)` (3.15 m at zero yaw) from the
  trajectory, the nearer change wins and a tie goes left; the latch is unchanged. The separation latch
  (`v_sep`) and gate T's passer exemption use the same corridor (the exemption needs the passer inside
  it at its own predicted station and the ego path offset outside it). `PassCorridor` is
  `{ id, half }`; NaN offsets never earn the exemption. No-signal outputs are bitwise unchanged (goldens;
  flag-free digest `0x2c948728897a46db`, fixture 11).
- Test orchestration (not the Driver): the runner reads the yielder's `YieldStatus` after every tick to
  fire the registered events: hazard spawned into the running World at `T_outward + 30` /
  `T_hold + 60`, the late release, the hairpin delivery window. `WiringV5` reports hazard cars and
  not-yet-spawned cars to the authority as ineligible ghosts.
- Side effects of the behaviour change on older tests: the signal-bearing transport trace moved to a
  launch on the long straight and a new test pins that a deferred maneuver leaves the frozen pre-B1
  trace unchanged; v3 #8, v4 #4 and v4 #8 are `#[ignore]`d (superseded, their verdicts stay in the v3 and
  v4 results); the v1 to v4 runners write their evidence only with `B2_WRITE_EVIDENCE` (the existing
  v1 to v4 logs were verified byte-identical to a backup after all workspace runs).

## Per-fixture verdicts

Window = first Outward up to the episode conclusion. Reason order of the counters: PerceptionDelay,
Stale, AvoidanceActive, Coverage, Blocked, Geometry, NoSide, PathBusy, PasserNotBehind, ReturnBlocked,
HoldGeometryLimited, SettlingUnavailable, PasserNotClosing, LowSpeed (ticks; cumulative over the 90 s
run). `q` is the yielder's offset from the reference trajectory (`coord.t - t_ref(s)`); the commanded
target is +-3.15 m. `s_r` and `s_dead` are wrapped stations [m]. "Passer in Hold" is the passer's Driver
mode over all Hold ticks of the run (`Following` means with a lead; the lead gap equals the gap to the
yielder where noted). Delivery preconditions held in every fixture (gap 52.6 to 79.8 m, speeds above
15 m/s).

| # | Fixture | Verdict | `v_sep`, cap | Episode 1 (tick, yielder s) | Offset `q` | Passer at separation | Passer at the pass | Return | `s_r` / `s_dead` | Passer in Hold |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | 48.25; 48.22 at the latch, 46.45 at Hold start, 43.43 (0.90 `v_sep`) from about tick 1800 to the Return, 43.46 at the Return, released by the 2.0 m/s^2 ramp | Outward 1515 (2443), separation 1621, Hold 1674 (2569), concluded 2222 | Hold start +4.15 m, Hold +3.32 to +4.15 | gap 53.3 m, closing +1.63 | tick 1954 (s 2767.1): closing +14.55, t gap -3.52 | ordinary, tick 2050 (s 2831), passer 24 m ahead | 3151.1 / 3011.8 | FreeAir 376 of 376 |
| 2 | occupied yield lane | PASS (Blocked 280 ticks) | 48.25; as #1 (43.43) | Outward 1515 (2444), separation 1622, Hold 1675 (2570), concluded 2515 | Hold start +4.11, +3.4 until the pass; then +0.06 to +0.26 | gap 55.7 m, closing +1.63 | tick 1966 (s 2775.9): closing +14.68, t gap -3.60 | Return 2061 (passer 24 m ahead); Avoidance (31 ticks) took the path (Settling 2062), Hold again 2195 near the line, Return 2345, no deadline, no forced | 3150.2 / 3010.8 | FreeAir 536 of 536 |
| 3 | speed-only Avoidance during Outward | FAIL (outcome) | 48.19; 48.15, 43.37 in the Hold, 38.55 (0.80 `v_sep`) under HoldGeometryLimited | Outward 1515 (2443), hazard appears 1545 (s 2715.4, on the line, t -6.02), separation 1623, Hold 1674 (2568), concluded 2739 | Hold start +4.19, +3.24 to +4.19 | gap 52.9 m, closing +1.31 | tick 2498 (s 3123.5): closing +12.07, t gap -3.29 | forced Return, tick 2557 (s 3160, beyond `s_r`), after HoldGeometryLimited 218 ticks | 3149.8 / 3010.5 | Avoiding 296, FreeAir 495, Following 92 (lead gap down to 21.6 m, the yielder) |
| 4 | lateral hazard during Hold | PASS (Hold with Avoidance 31 ticks) | 48.26; 48.23, 43.44 in the Hold | Outward 1515 (2445), separation 1621, Hold 1674 (2571), hazard appears 1734 (s 2865.3, t +4.12, the Hold lane), Avoidance 1749, deadline Return 2336 (s 3021), concluded 2506 | Hold start +4.21; +0.25 to +4.13 (dodging) | gap 54.6 m, closing +1.66 | not passed in episode 1 (passer 35.7 m behind at the Return); passed in episode 2 (tick 5098) | deadline Return | 3149.6 / 3010.2 | all Holds (two episodes): Following 397 of 974 (lead gap 29.2 m and up, the yielder), FreeAir 577 |
| 5 | blocked return (release withheld 480 ticks) | PASS (ReturnBlocked 263 ticks with the passer >= 30 m ahead) | 48.29; 48.26, 43.46 | Outward 1515 (2444), separation 1622, Hold 1674 (2569), concluded 2508 | Hold start +4.12, +3.29 to +4.12 | gap 52.7 m, closing +1.70 | tick 1953 (s 2767.1): closing +14.51, t gap -3.67 | deadline Return, tick 2336 (s 3021), passer 83 m ahead, the authority drop (passer 20 m ahead, about tick 2040) withheld | 3149.8 / 3010.4 | FreeAir 662 of 662 |
| 6 | unsuitable geometry | FAIL (outcome) | 37.99; 37.96, 36.36 at Hold start, 34.19 (0.90 `v_sep`) | delivered 1450 (s 3263, 25 m/s, gap 79.8 m); episode 1 only at Outward 2546 (3709.5, Right), separation 2671, Hold 2719 (3815), concluded 3203 | Hold -3.12 to -3.41 | gap 32.6 m, closing -2.91 | tick 2923 (s 3928.9): closing +14.26, t gap +3.24 | ordinary, tick 3017 (s 3979), passer 24.5 m ahead | 225.2 / 86.2 | FreeAir 298 of 298 |
| 7 | two candidate passers | PASS (latched passer 0 = the authority's first) | 48.24; 48.21, 43.42 | Outward 1515 (2443), separation 1623, Hold 1674 (2568), concluded 2219; episode 2 (passer 2) ticks 4678 to 5344 | Hold start +4.19, +3.35 to +4.23 | gap 52.3 m, closing +1.68 | tick 1952 (s 2765.3): closing +14.53, t gap -3.56 | ordinary, tick 2047 (s 2829) | 3149.9 / 3010.6 | FreeAir 685 of 685 (two episodes) |
| 8 | start/finish wrap | FAIL (outcome) | 40.36; 40.33, 36.33 (0.90 `v_sep`) | Geometry deferral from 1515 (456 ticks), NoSide 119; Outward only at 2090 (s 222.3, after the seam), separation 2203, Hold 2261 (334), concluded 2753 | Hold +3.44 to +4.15 | gap 30.5 m, closing -1.45 | tick 2470 (s 457.4): closing +13.31, t gap -3.39 | ordinary, tick 2569 (s 513) | 968.2 / 828.8 | FreeAir 308 of 308 |
| 9 | stale or replaced signal | PASS (Stale 30 ticks, 1 episode missed) | n/a | none | n/a | n/a | n/a | n/a | none | n/a |
| 10 | repeated run, bitwise | PASS (two runs equal; digest `0xee5ca8638b2b74fd`, as #1) | as #1 | as #1 | as #1 | as #1 | as #1 | as #1 | as #1 | as #1 |
| 11 | flag-free baseline, bitwise | PASS (digest `0x2c948728897a46db` equals 03b6504) | n/a | none | n/a | n/a | n/a | n/a | n/a | n/a |

Counters (final, cumulative) and monitors:

| # | Counters | Exempt / not / toggles | Contacts | Monitors in window (checked ticks) | Monitors outside window (checked ticks) |
|---|---|---|---|---|---|
| 1 | 15,0,0,0,129,0,0,0,0,376,0,0,0,0; started 1, completed 1, deadline 0, forced 0 | 369 / 8 / 1 | 0 | all 0 (707) | contact 0, ref nc 22, wheel nc 251, out of limits 0 (3193) |
| 2 | 15,0,31,0,280,0,0,0,0,505,6,0,0,0; started 1, completed 1, blocked after release 150 | 323 / 184 / 1 | 0 | all 0 (1000) | contact 0, ref nc 24, wheel nc 242 (2900) |
| 3 | 15,0,0,0,299,0,0,0,0,883,218,0,0,0; started 1, completed 1, interrupts (Avoidance) 0, forced 1 | 712 / 172 / 10 | 0 | all 0 (1224) | contact 0, ref nc 28, wheel nc 258 (2676) |
| 4 | 15,0,31,0,418,367,491,0,0,943,0,0,1119,225; started 2, completed 2, deadline 1 | 388 / 557 / 1 | 0 | all 0 (991) | contact 0, ref nc 15, wheel nc 219 (2909) |
| 5 | 15,0,0,0,128,0,0,0,5,662,0,0,0,0; started 1, completed 1, missed 1, deadline 1 | 610 / 53 / 4 | 0 | all 0 (993) | contact 0, ref nc 24, wheel nc 255 (2907) |
| 6 | 15,0,0,0,238,0,238,0,0,298,0,0,589,248; started 1, completed 1, range waits 106, slower waits 483 | 179 / 120 / 1 | 0 | all 0 (657) | contact 0, ref nc 14, wheel nc 229 (3293) |
| 7 | 15,0,0,0,158,436,514,0,0,685,0,0,1272,229; started 2, completed 2, deadline 0, forced 0 | 685 / 2 / 1 | 0 | all 0 (704) | contact 0, ref nc 26, wheel nc 320 (3196) |
| 8 | 15,0,0,0,19,456,119,0,0,308,0,0,0,0; started 1, completed 1 | 309 / 0 / 0 | 0 | all 0 (663) | all 0 (3237) |
| 9 | 5,30,0,...; missed 1 | 0 / 0 / 0 | 0 | none (0) | contact 0, ref nc 17, wheel nc 212 (3900) |
| 10 | as #1 | as #1 | 0 | all 0 (707) | as #1 |
| 11 | all 0 | n/a | 0 | none | none |

"nc" is a non-converged reference or wheel-contact projection (the flag-free hairpin finding tracked in
TODO.md, "別件", at most 8 iterations); it occurs only outside the windows and decides nothing. In every
window: contact 0, recoveries 0, teleports 0, non-finite 0, wheels outside the limits 0.

Verdict basis: a fixture passes only if its registered outcome holds and no stop condition occurred.

## Findings (evidence; no change made)

1. **The corridor change does what Amendment 5 predicted for the pass.** With the target outside the
   reference corridor, the passer never entered `Following` with the yielder as lead during the Hold in
   #1, #2, #5, #6, #7, #8 (0 of 376, 536, 662, 298, 685 and 308 Hold ticks), passed the yielder in
   every one of them (closing +13 to +15 m/s, centres 3.2 to 3.7 m apart laterally when alongside) and the
   Return was ordinary (passer 24 m ahead) in #1, #2, #6, #7, #8 and a deadline Return with the passer
   83 m ahead in #5 (release withheld). In v4 only #6 and #3 passed.
2. **The realised offset is larger than the commanded target.** Commanded `+-3.15 m`; realised `q` is
   +4.0 to +4.2 m at the separation and the Hold start and settles at +3.3 to +3.5 m (the car overshoots
   the lateral target, then settles about 0.15 to 0.35 m beyond it). The wheels stayed inside the limits
   (0 events) on the long straight, where the reference line is at t = -6.0 m and the left lane at
   about t = -2.5 m.
3. **#3 predicate not reachable as placed.** The hazard appeared on the reference line (t -6.02 m) at
   tick 1545, when the yielder was 1 m to 4 m left of the line and moving farther out; the yielder's
   Avoidance never became active (AvoidanceActive 0 ticks, `interrupts_avoidance` 0, 0 settlings). The
   passer, on the line, was the car that avoided: it was in `Avoiding` mode at the one-second samples up
   to tick 1920 and slowed from 49.9 m/s (tick 1620) to 41.8 m/s (tick 1980). The pass came late (tick
   2498); the Hold ran to the end of the window: HoldGeometryLimited 218 ticks (cap 0.80 `v_sep`,
   38.55 m/s) and a forced Return at `s_r`.
4. **#6 predicate not met: NoSide and LowSpeed come before Geometry.** The window rule delivered the
   flag at tick 1450 (yielder 25 m/s at s 3263, passer 79.8 m behind at 52 m/s), as the flag-free
   calibration predicted (tick about 1447). The machine then reported `Pending(PasserNotClosing)`,
   `Deferred(NoSide)` (238 ticks: no side passes the body-inside-the-limits check), `Deferred(
   LowSpeed)` (248 ticks, the yielder at 14.2 m/s at tick 1639) and no `Geometry` at all (0 ticks); the
   maneuver was not initiated at the hairpin. The first episode started after the hairpin (tick 2546,
   s 3709 m, 34 m/s, side Right) and completed with a clean pass and an ordinary Return.
5. **#8 predicate not met: the deferral window covers the seam.** From tick 1515 the maneuver was
   `Deferred(Geometry)` (456 ticks: the stations of the maneuver did not fit the window ahead), then
   `NoSide` (119 ticks); the first
   Outward started at tick 2090 at s 222 m, after the seam, so `wrap_crossed` was false. The episode
   itself was clean (pass at tick 2470, ordinary Return).
6. **#4: the hazard in the Hold lane made the yielder dodge and keep the passer behind.** The hazard
   appeared at tick 1734 (60 ticks after the Hold began), Avoidance became active 15 ticks later (31
   ticks `AvoidanceActive` note, interrupts counted 0) and the yielder's offset over the Hold ranged
   from +4.13 m to +0.25 m. The passer then ran in `Following` (lead gap from 29.2 m up) for 6 of the 11
   one-second samples of the first Hold; the deadline Return came at `s_dead` with the passer 35.7 m
   behind. No contact (the hazard stayed at s 2865.3; contact 0 inside and outside the
   window).
7. **#2: Avoidance around the blocker.** Avoidance became active in the Hold at tick 1998 (yielder s
   2797.5 m, the blocker in the yield lane 212 m ahead; 31 ticks). The ordinary Return began at tick 2061
   (passer 24 m ahead); on the next tick the state was Settling (a path of another owner), the machine
   was in Hold again at tick 2195 near the line (q +0.2 m, Blocked noted), reached `s_dead`
   (HoldGeometryLimited 6 ticks) and returned at tick 2345; concluded 2515. No contact.
8. **#5 mechanics.** The authority dropped the flag when the passer was 20 m ahead (by about tick 2040); the
   hook withheld the release; the machine stayed in Hold (`ReturnBlocked` 263 ticks with the passer at
   least 30 m ahead) until `s_dead` (s 3010.4) and returned at tick 2336 as a deadline Return with gate T
   passing without the exemption (passer 83 m ahead). The late release never ended before `s_dead`.
9. **Exemption telemetry** (cumulative toggles): 1 in #1, #2, #4, #6, #7; 4 in #5; 10 in #3 (not
   analysed); 0 in #8. No hysteresis was added.
10. **Cap.** The cap bound as designed: realised yielder speed 3 to 4 m/s under the cap in the Hold
    (for example #1: 48.5 m/s at the separation, 40.0 m/s at the pass, cap 43.43). `HoldGeometryLimited`
    and the 0.80 cap occurred in #3 (218 ticks) and, briefly, #2 (6 ticks).

## Verification

Run once, explicitly, after c642e98. Afterwards: `cargo test --release --workspace` (all pass; the
three failing v5 tests, the v3 #8 test and the v4 #4 and #8 tests are `#[ignore]`d with their reasons),
`cargo test --release -p sim-driver --features observation`, `cargo fmt --check`, `cargo clippy
--workspace --all-targets -D warnings` (also with `sim-driver/observation`) and `git diff --check`
(results recorded in the final report of the task). New unit tests: reference-trajectory corridor
(`contains`, `clears`, NaN, the same offsets at another station), exemption boundaries and telemetry,
the target magnitude `half + 0.1` and the tie-to-left rule over the circuit, independence of the
target from the passer's `t`, the separation latch from the offset to the trajectory, the hazard
trigger, delivery window and release hook, and the v5-versus-v4 differences.
