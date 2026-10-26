# Phase 5 P5-2b results (tow pass, P5-2 Amendment 1)

2026-10-26. Fixture `phase5_p5_2b` (spec 39e3041, behaviour 3f94120, "P5-2 Amendment 1" of
`docs/phase-5-engagement.md`). It ran once for 360 s; the digest is `0x4c06f2efc3bc85f4` and the repeat run
gave the same digest. Evidence: `target/phase5-p5-2b/fixture.log`. Nothing was rerun or tuned.

**Verdict: FAIL (second failure; the stop rule applies).** P1 and P2 failed; P3 to P6 passed. As in P5-2a no
Commit was ever issued, in the two-car fixture or in either 24-car race. The contract's stop rule says Opus
proposes a redesign before any further amendment.

## Implemented (Amendment items 1 to 4)

- Commit also requires the centre gap `<= g_close + 5 m` (`in_tow`, counter `commit_not_in_tow`).
- The gain condition is `closing_1s * t_brake - margin_commit` (`dv_slip` kept in the attempt telemetry only).
- Gate T: `LeadMargin` for the latched lead during Commit and Alongside (Commit gate and the moving-path
  revalidation): longitudinal margin `0` (sum of the projected half lengths only), lateral `s_min`; the per-time
  reach `U(t)` is unchanged; all other cars, and the Resolve/Aborted return gate, use the standard margins.
- Abort station `s_brake - L_ret - 5 m - d_drop`, `d_drop = v (2 sum(hl) + 5 m) / (5 m/s)`; abort cap
  `v_lead - 5 m/s` with the 6.0 m/s^2 ramp; the never-return-while-overlapping rule is unchanged.
- No new RNG.

## Predicates

| | result | numbers |
|---|---|---|
| P1 PassCompleted | **FAIL** | 0 commits, 0 attempts, 0 completed passes |
| P2 SlipstreamAtCommit | **FAIL** | 0 Commit ticks (no `cd_mult` sample) |
| P3 LateralOnlyThroughPath | PASS | max `heading_add` 0.0456 rad (limit 0.15, tick 13189); largest per-tick offset change 0.053 m |
| P4 NoContact | PASS | no OBB overlap, finite states |
| P5 NoAbortLate | PASS | `aborts_late` 0 (vacuous: 0 aborts) |
| P6 Repeatable | PASS | identical digest |

## Why there was no Commit (attacker counters, end of run)

Pressure: 1 entry, 21225 ticks, never left. Commit conditions were evaluated on 13249 Pressure ticks on a pass
straight:

| stopped by | ticks |
|---|---|
| not in the tow, centre gap above `g_close + 5 m` (`commit_not_in_tow`) | 12820 (96.8%) |
| required gain above `closing_1s * t_brake - margin` (`commit_gain_short`) | 226 |
| too close to the braking point (`commit_too_late`) | 203 |
| gate T, gate G, path busy, no side, closing window | 0 |

So the 429 ticks that were in the tow were refused by the gain (226) or by the distance (203); gate T with the
lead-specific margins was never reached. The attacker is still 0.943 of its free-air speed on straights against
0.9995 for the lead (corners 0.952 / 0.997; Pressure straight ticks 17360, corner 3866), so on the long straights
the centre gap reopens to 30 to 44 m (log: 36.5 m at tick 1200, 40.6 m at 1440, 42.6 m at 1560) and the tow is
never kept on a pass straight. `cd_mult` minimum in Pressure 0.872. There was no Alongside, Resolve or Abort to
report and no per-attempt timeline (0 attempts).

## Race level (TASK-4-9 R1 / R2, report only; scratch runner copy with a read-only hook, deleted)

One run each, 60 simulated minutes; evidence `target/phase5-p5-2b-race/` (not committed).

| | R1 | R2 |
|---|---|---|
| Commits / completed passes / overtakes | 0 / 0 / 0 | 0 / 0 / 0 |
| Aborts / `AbortLate` / settlings | 0 / 0 / 0 | 0 / 0 / 0 |
| Alongside car-ticks (min bumper clearance during Alongside) | 0 (none) | 0 (none) |
| Cars with Pressure; Pressure car-ticks; entries | 20; 2,914,697; 31 | 20; 2,893,285; 35 |
| Commit evaluations / not in tow / gain short / too late | 1,759,571 / 1,726,742 / 6,539 / 26,290 | 1,746,067 / 1,713,340 / 6,739 / 25,988 |
| Gate T / path busy / no side / gate G | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 |
| Contacts by kind (ticks) | start-phase 762, rear-end 0, side 0, other 0 | start-phase 666, rear-end 0, side 0, other 0 |
| Rear-end outside excluded windows | 0 | 0 |
| Criterion 3, centre-gap definition | 0 (longest 0) | 0 (longest 0) |
| Criterion 3, bumper definition (history) | 36 (longest 158 ticks) | 33 (longest 138) |
| Criterion 4 | R1 NO_EXPOSURE (no flag, as before) | PASS (zero episodes) |
| Digest | `0x22ad887f9d5015b2` | `0xa001cf04f9e6cb7a` |

In the races 98.1% of the evaluations were outside the tow; the previous 133 Commits at about 34 m are now all
refused by the tow condition. Because there were no Commits, the new gate-T margins and the earlier abort
station were not exercised in any run; they are covered by unit tests only.

## Observations for Opus (not rulings)

- The tow condition and the gain condition do not select a pull-out point on the straight: the attacker in
  Pressure sits at `g_close` only in corners and loses 30 to 44 m on each long straight because its straight
  speed is below the lead's (P5-1g). Commit only ever sees the tow near the braking points, where the distance
  rule refuses it.
- With the amended abort station, `d_drop = v t_drop` is about 145 m at 50 m/s and about 230 m at 80 m/s, so a
  Commit needs the gain to be reachable well before the braking point, while the gain condition still uses
  `t_brake = d_brake / v` to the braking point. In the unit rig a closing of 4.4 m/s from 25 m behind at 50 m/s
  (560 m to the braking point) aborts rather than completes unless the closing rises after the pull-out.
- At 50 m/s the gate T window with the lead margins is narrow (gap 24 m commits at 4.4 m/s, 23 m does not),
  because the lateral reach `U_t(t)` always covers the pull-out's lateral offset, so the verdict is the
  longitudinal time to contact against the pull-out horizon.

## Re-freeze (old to new)

| Golden | P5-2 | P5-2 Amendment 1 |
|---|---|---|
| task4_4 scenario (b) | `0xc03bb4d375078d5c` | `0x8239a4f7919a7db3` |
| task4_4 (a), (c) | unchanged | unchanged |
| B2 fixtures 11 v1, v2 to v7 | `0x2ac1702d75660de0` / `0x82d473146badbe1b` | unchanged (workspace tests pass) |
| TASK-4-9 R1 / R2 | `0xdc6c8f84e1cc04cd` / `0x29e6a160cb6fd16f` | `0x22ad887f9d5015b2` / `0xa001cf04f9e6cb7a` |

## Verification

`cargo test --release --workspace --no-fail-fast` (all pass after the task4_4 re-freeze), `cargo test --release
-p sim-driver --features observation`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`
(also with `observation`), `git diff --check`. New unit tests: the tow boundary (inclusive, NaN, speed
dependence, 0.5 m either side, counted before any other refusal), the gain from the measured closing only (a case
where the old formula commits and the new refuses; `dv_slip` in telemetry only), the lead margins in gate T (no
+10 m, inclusive sum of half lengths, `s_min` laterally, other cars standard, invalid margins fail closed, per-time
reach unchanged), the lead margins in the Commit and in the moving-path revalidation (mutation-checked), the
abort drop time and distance, the abort not starting before the earlier station, the first Aborted tick at the
station, the `v_lead - 5 m/s` ramp, and an alongside attacker clearing the return overlap before the old
station. This is test evidence, not a proof.
