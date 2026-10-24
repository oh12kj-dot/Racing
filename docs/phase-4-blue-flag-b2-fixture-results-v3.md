# TASK-4-8 B2 scenario fixture results v3

2026-10-24. First and only run of the 11 preregistered v3 fixtures
(`crates/sim-core/tests/blue_flag_b2/spec_v3.rs`, committed alone as d0ca176 before any
closed-loop run with the Amendment 3 rules) on the Amendment 3 state machine (cdae4d0).
No seed, station, warm-up, duration, fault window, predicate or monitor definition was
changed after the run, and nothing was retried. Contract:
[B2 hybrid contract](phase-4-blue-flag-b2-hybrid.md) (Amendment 3). The
[v1](phase-4-blue-flag-b2-fixture-results.md) and [v2](phase-4-blue-flag-b2-fixture-results-v2.md)
results are kept as they are and are not merged with this document.

**Result: 4 of 11 fixtures pass (#6, #8, #9, #11, each `ACCEPTED_BY_TEST (ADR-0008)`, which
is not a proof). 7 fail (#1, #2, #3, #4, #5, #7, #10). Unlike v2, episodes now start:
every fixture whose flag reaches an Outward-capable state ran at least one genuine episode
(Outward, Hold, Return, with a deadline Return in 6 fixtures and a forced Return in #6),
there was no contact, no recovery, no teleport, no non-finite state and no wheel outside
the limits anywhere. The failures are reported, not tuned.**

Reproduce: `cargo test --release -p sim-core --test blue_flag_b2_fixtures_v3 -- --include-ignored --nocapture`.
The seven failing tests are `#[ignore]`d with their reason; #6, #8, #9 and #11 run in the
normal suite. Evidence (per fixture log: delivery state, state transitions with station and
speeds, per-second positions with gap and closing from delivery, stations, final counters,
monitors in and outside the window, digest): `target/blue-flag-b2-fixtures-v3/NN_name.log`
and `run_output.txt`.

## What was implemented (cdae4d0)

- Trigger (Amendment 3, item 1): passer behind, not slower than the ego by more than 0.5 m/s
  (inclusive), `gap <= D_init(v) = FOLLOW_EXIT_FACTOR (MIN_GAP_M + TARGET_GAP_TIME_CAUTIOUS_S v)
  + sum of the projected half lengths` (the Driver's own constants, now `pub(crate)`), and the
  15 m/s speed regime. Waiting is `Pending(PasserNotClosing)` (counted in `range_waits` /
  `slower_waits`). The closing and time-to-contact conditions are removed.
- Gate T (items 2 and 3): the relative longitudinal allowance is `1/2 * 2.0 * t^2` at each
  prediction time. During Outward the passer is a conflict exactly when `gap(t) = gap0 - closing t
  - t^2` reaches the half-length margin before the ego leaves the pass corridor (gate T's
  exemption starts once the ego path is outside the corridor).
- Stations (item 4), at initiation: `s_r` (latest station of the constant-offset window, searched
  in 1 m steps backward from the window end, from which the return path passes gate G),
  `d_pass`, `d_clear`; `Deferred(Geometry)` unless `L_out + d_pass + d_clear <= s_r - s0`;
  `s_dead = s_r - d_clear`. Hold: the ordinary Return at any time; from `s_dead` the cap is 0.80,
  and a non-overlapping passer plus gate T without the exemption starts a "deadline" Return;
  otherwise Hold to `s_r`, where a "forced" Return starts regardless. `YieldStatus` reports `s_r`
  and `s_dead`.
- Monitor window (item 5) in the v3 runner: stop conditions from the first Outward to the
  conclusion of the episode; every monitor count outside it is recorded and reported.
- No-signal behaviour is bitwise unchanged (goldens, and the flag-free digest of fixture 11
  equals the value recorded at 03b6504: `0x2c948728897a46db`).

## Per-fixture verdicts

Reason order of the counters: PerceptionDelay, Stale, AvoidanceActive, Coverage, Blocked,
Geometry, NoSide, PathBusy, PasserNotBehind, ReturnBlocked, HoldGeometryLimited,
SettlingUnavailable, PasserNotClosing, LowSpeed (ticks). `s_r` and `s_dead` are wrapped
stations [m]. "exempt/not/toggles" are the passer-exemption Hold-tick telemetry. Every
delivery precondition held (gap 52.6 to 58.8 m, speeds above 15 m/s; #6 has the registered
corner layout with a +24 m/s closing speed). Contact ticks, recoveries, teleports,
non-finite states and wheels outside the limits are 0 in every window.

| # | Fixture | Verdict | Delivery (gap, closing) | Events | Stations | Counters (ticks) | Exempt/not/toggles | Monitors in window / outside |
|---|---|---|---|---|---|---|---|---|
| 1 | ordinary two-car lapping | FAIL (stop) | 56.4 m, +1.05 | NoSide 36 ticks, Outward at tick 1551 (gap 55.2 m, side Right), Hold 1708, **deadline Return** at tick 2217 (y.s 3022.2, passer 38.1 m behind), Idle 2375; stop at tick 2678 | s_r 3148.9, s_dead 3009.5 | 15,0,0,0,2,6,234,0,0,509,0,0,99,0; started 1, completed 1, deadline 1, forced 0, slower_waits 99 | 84/426/4 | 1128 ticks: wheel nc 1 (the stop tick) / 51 ticks: 0 |
| 2 | occupied yield lane | FAIL (stop) | 58.8 m, +0.92 | Outward 1552 (gap 57.5), Hold 1709, Blocked noted on the Hold (242 ticks), deadline Return 2246 (y.s 3021.7, passer 26.6 m behind), Idle 2402; stop at tick 2718 | 3149.3 / 3009.9 | 15,0,0,0,242,0,238,0,0,537,0,0,115,0; started 1, completed 1, deadline 1 | 86/452/4 | 1167: wheel nc 1 / 52: 0 |
| 3 | speed-only Avoidance during outward | FAIL (outcome) | 56.1 m, +1.05 | Outward 1552 (gap 54.8), Hold 1709; Avoidance became active during the Hold at tick 1981 (y.s 2831.8) and stayed active to the end (3419 ticks); the yielder stands at s = 3174 m behind the hazard (3180 m), the passer 6.3 m behind it | 3149.2 / 3009.8 | 15,0,3419,0,0,0,37,0,0,272,0,0,0,0; started 1, completed 0; interrupts_avoidance 0 | 0/272/0 | 3848: 0 / 52: 0 |
| 4 | lateral hazard during hold | FAIL (stop; outcome also unmet) | 57.8 m, +1.03 | as #1 (Outward 1550, deadline Return 2215, passer 37.1 m behind, Idle 2373); no Avoidance in the Hold (the hazard at 3250 m is in the left lane, the side is Right, the Return precedes it); stop at tick 2677 | 3149.1 / 3009.8 | 15,0,0,0,65,0,243,0,0,508,0,0,96,0; started 1, completed 1, deadline 1 | 89/420/4 | 1128: wheel nc 1 / 50: 0 |
| 5 | blocked return (late release 480 ticks) | FAIL (stop; outcome also unmet) | 56.0 m, +0.99 | as #1 (Outward 1552, deadline Return 2217, Idle 2375); the authority never released the flag (the passer never got ahead), so the late release is never reached and BlockedReturn (passer >= 30 m ahead) cannot occur; stop at tick 2677 | 3149.1 / 3009.7 | 15,0,0,0,0,0,241,0,0,508,0,0,98,0; started 1, completed 1, deadline 1 | 88/421/4 | 1126: wheel nc 1 / 52: 0 |
| 6 | unsuitable geometry | PASS (Geometry counted 417 ticks) | 56.0 m, +24.25 | Pending/NoSide/LowSpeed (248 ticks, yielder 14.2 m/s at 27.3 s) in the hairpin; Geometry 417 ticks; then an episode: Outward at tick 2546 (y.s 3709.5, passer 28.2 m behind) across the start/finish line, Hold from 45.3 s with HoldGeometryLimited 362 ticks, **forced Return** at tick 3514 (y.s 232.9 >= s_r, passer 10.2 m behind = overlapping), Idle 3687 | 223.4 / 84.4 | 15,0,0,0,361,417,743,0,0,795,362,0,1335,248; started 1, completed 1, forced 1, range_waits 56, slower_waits 1279 | 415/381/4 | 2854: 0 / 1046: ref nc 14, wheel nc 229 |
| 7 | two candidate passers | FAIL (stop) | 55.7 m, +1.06 | as #1 (Outward 1552, latched passer 0 = the authority's first passer, deadline Return 2218, Idle 2376); stop at tick 2679 | 3149.3 / 3009.9 | 15,0,0,0,0,0,243,0,0,509,0,0,97,0; started 1, completed 1, deadline 1 | 83/427/4 | 1128: wheel nc 1 / 52: 0 |
| 8 | start/finish wrap (re-placed) | PASS (episode across the seam) | 52.6 m, +0.96 | Geometry 25 ticks, Outward at tick 1540 (y.s 3959.6, gap 51.8), HoldGeometryLimited at 28.6 s, the seam crossed in the Hold, **deadline Return** at tick 3371 (y.s 1235.5, passer 47.2 m behind), Idle 3527; a second episode started at tick 5343 and was still Outward at the end | 1361.1 / 1221.6 (first) | 15,0,0,0,129,294,494,0,0,1672,138,0,1052,0; started 2, completed 1, deadline 1, forced 0 | 464/1209/8 | 3860: 0 / 40: 0 |
| 9 | stale or replaced signal | PASS (Stale 30 ticks, 1 episode missed) | 58.4 m, +0.92 | Pending, Deferred(Stale) from tick 1505, Idle at 1535; the identity is not resumed | none | 5,30,0,0,0,0,0,0,0,0,0,0,0,0; missed 1 | 0/0/0 | 0 ticks / 3900: ref nc 17, wheel nc 212 |
| 10 | repeated run, bitwise | FAIL (stop; repeat equal) | as #1 | the two runs of #1 have equal digest `0xa4debff808daeb1f`, tick count and status; stop at tick 2678 as #1 | as #1 | as #1 | as #1 | as #1 |
| 11 | flag-free baseline, bitwise | PASS (digest `0x2c948728897a46db` equals 03b6504) | n/a | none | none | no yielding state | n/a | none |

Verdict basis: a fixture passes only if its registered outcome holds and no stop condition
occurred. #1, #2, #4, #5, #7 and #10 each completed a genuine episode (the CompletedEpisode /
Blocked / TwoPassers predicates would hold) and stopped only on the monitor event described
below; that is a fail by the registered rule, not a pass.

## Findings (evidence; no change made)

1. **The stop window never closed.** `spec_v3.rs` registers the window end as "the tick the
   yielder is Idle again with the cap released". The Driver is Idle for one tick (tick 2375 in
   #1) and then, because the authority still holds the flag for the passer behind, goes to
   `Pending(PasserNotClosing)` (and later `Deferred(NoSide)`) with the cap still releasing
   (0.983 at tick 2376). The registered condition is therefore never met, the window stays
   open, and the six fixtures #1, #2, #4, #5, #7, #10 stopped on a wheel-contact projection that
   does not converge in the hairpin (yielder s = 3297 to 3303 m, tick 2677 to 2718) 303 to 316
   ticks after their Return completed. The flag-free hairpin finding of TODO.md ("別件") is
   unchanged: out-of-window counts in #6 and #9 show it again (wheel nc 229 / 212, reference
   projection nc 14 / 17, max 8 iterations). Inside the actual episode (Outward start to
   Return completion) the stopped runs had **no** monitor event of any kind: the only counted
   in-window event is the stop tick itself (one wheel nc), so ticks 1551 to 2375 of #1 were
   clean. The closing event "episodes_completed becomes 1" would close the window at that
   tick; this was not the registered definition and was not applied.
2. **The passer does not pass the yielder.** In #1 to #5, #7 the passer stays 55 m to 38 m
   behind throughout the Hold (gap 55.2 m at Outward start, 48.1 m at 30 s, 41.8 m at 34 s,
   38.1 m at the Return) with a realised closing speed of +1.0 to +1.8 m/s, against the
   `0.1 v + closing = 5 to 6 m/s` that `d_pass` assumes (`v_cap = 0.90 v`). The yielder's speed
   during the Hold rose from 49.8 to 52.4 m/s (ticks 1708 to 1982) while its cap factor was 0.90,
   i.e. the 0.90 cap on the speed profile did not slow it by 10 % of its current speed. The
   deadline Return therefore fired at `s_dead` with the passer 26 to 38 m behind (outside the
   overlap limit of about 15 m) and gate T without the exemption passing. In #8 the same held
   over 1.5 km: from the Outward start to the Return the passer stayed 31 m to 59 m behind
   (minimum 30.8 m at 33 s), never inside the overlap limit.
   Consequently the scenarios that need the passer to be ahead (#4 Avoidance in the Hold,
   #5 BlockedReturn after a release) were not reached. The ordinary Return conditions (passer
   ahead by 10 m plus the half lengths and an authority release) never held in any fixture.
3. **#3 and #4 placement.** The Outward of #3 ends at tick 1709 (28.5 s); the hazard on the
   line at 3180 m triggers Avoidance only at 33.0 s, during the Hold, so no Avoidance happens
   during an Outward. The yielder then stops behind the hazard for 3419 ticks with
   `Hold+AvoidanceActive`, **past `s_r`** (3174 m against 3149 m): the Hold returns early for an
   active Avoidance, so "never Hold beyond `s_r`" does not apply while Avoidance owns the
   path. In #4 the machine chose the Right side, the hazard is in the left lane, and the
   deadline Return (tick 2215) precedes it. In every fixture the machine chose the Right
   side (the passer's perceived `t` is near the middle of the track); the v2 spec comments
   assumed Left.
4. **#6** observed its registered Geometry deferral (417 ticks) and then, 17 s later, ran a
   complete episode through the start/finish line with a forced Return at `s_r` while the
   passer was overlapping 10.2 m behind (Return note `Blocked`, cap 0.801): no contact, no
   monitor event in 2854 in-window ticks. HoldGeometryLimited counted 362 ticks (the constant-offset
   gate G failing ahead before `s_dead`, and the cap 0.80 after it).
5. **#8 re-placement** (passer 3225 m, yielder 3280 m): the passer is +0.96 m/s at delivery;
   the trigger, stations and a complete episode across the seam followed. `Deferred(Geometry)`
   lasted 25 ticks before Outward.
6. **Passer-exemption telemetry (Amendment 2, item 4).** Per Hold episode: 83 to 89 exempt
   ticks, 420 to 452 not-exempt ticks, 4 toggles (#6: 415/381/4; #8 over two episodes
   464/1209/8). The exemption is lost for most of the Hold (the passer's predicted `t` is
   inside its corridor only while the ego is not, and the passer moves laterally). No
   hysteresis was added.
7. `YieldReason::PasserNotClosing` counts the range and slower waits (names kept from
   Amendment 2). Counters `range_waits` / `slower_waits` replace `ttc_waits`.

## Verification of the implementation (before the run)

`cargo test --release --workspace` (all pass; v1/v2 fixtures unchanged), `cargo test --release -p
sim-driver --features observation` (154 passed, 6 ignored), `cargo fmt --check`, `cargo clippy
--workspace --all-targets -D warnings` (also with `sim-driver/observation`) and `git diff
--check` pass. New unit tests cover each boundary: `D_init` inclusive (one ulp either side),
the passer slower by exactly 0.5 m/s, the per-time `1/2 * 2.0 * t^2` allowance in both axes, the
Outward passer conflict formula (concave gap, boundary +-1.5 m), `d_pass` / `d_clear` / the
window rule, `s_r` as the latest return station and the window end, `s_dead` with no
overlap and a clear gate T (deadline Return), with no overlap and a blocked gate T (cap 0.80 to
`s_r`, forced Return, not handed back to a settling hold), with overlap (cap 0.80 to `s_r`),
never Hold beyond `s_r`, and the stop-window classification of the runner.
