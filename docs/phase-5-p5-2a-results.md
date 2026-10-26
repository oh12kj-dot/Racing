# Phase 5 P5-2a results (straight-line pass)

2026-10-26. Fixture `phase5_p5_2a` (spec 8a1b2be, behaviour 9f7f57c, "P5-2 contract" of
`docs/phase-5-engagement.md`). It ran once for 360 s; the digest is `0x805d4011a08915d3` and the
repeat run gave the same digest. Evidence: `target/phase5-p5-2a/fixture.log`. Nothing was rerun or tuned.

**Verdict: FAIL (first failure of P5-2a).** P1 and P2 failed; P3 to P6 passed. No Commit was ever
issued in the two-car fixture, so there is no Alongside, Resolve or Abort to report. The contract's
stop rule applies: a second failure means Opus proposes a redesign.

## Predicates

| | result | numbers |
|---|---|---|
| P1 PassCompleted | **FAIL** | 0 commits, 0 attempts, 0 completed passes |
| P2 SlipstreamAtCommit | **FAIL** | 0 Commit ticks (no `cd_mult` sample) |
| P3 LateralOnlyThroughPath | PASS | max `heading_add` 0.0456 rad (limit 0.15, tick 13189); largest per-tick offset change 0.053 m (evidence) |
| P4 NoContact | PASS | no OBB overlap, finite states |
| P5 NoAbortLate | PASS | `aborts_late` 0 (vacuous: 0 aborts) |
| P6 Repeatable | PASS | identical digest |

## Why there was no Commit (attacker counters, end of run)

Pressure: 1 entry at tick 240, 21225 ticks, never left (as in P5-1g). The Commit conditions were
evaluated on 13249 Pressure ticks on a pass straight:

| stopped by | ticks |
|---|---|
| required gain above predicted gain (`commit_gain_short`) | 12845 (97.0%) |
| path still moving (`commit_path_busy`) | 178 |
| too close to the braking point (`commit_too_late`) | 203 |
| gate T with the lead included (`commit_gate_t_blocked`) | 20 |
| no side with room (`commit_no_side`) | 3 |
| gate G, closing window, distance after side | 0 |

Behaviour is otherwise P5-1g: Pressure ticks 21226 (straight 17360, corner 3866), `cd_mult` minimum
0.872, attacker free-air ratio 0.943 on straights and 0.952 in corners (lead 0.9995 / 0.997). The attacker
is still slower than the lead on the straights, so the measured `closing_1s` on a straight is mostly
negative (for example -1.05, -0.39, -1.5 at the sampled phase changes), while `c_corner` was 0.6 to 4.7 m/s
(extra gap up to 2.9 m at corners that lead onto a pass straight).

## Race level (TASK-4-9 R1 / R2, report only, scratch runner copy deleted)

Unlike the two-car fixture, the 24-car races do Commit:

| | R1 | R2 |
|---|---|---|
| Commits | 66 | 67 |
| Completed passes / overtakes | 0 / 0 | 0 / 0 |
| Aborts | 66 | 67 |
| `AbortLate` | 0 | 0 |
| Settlings | 0 | 0 |
| Alongside car-ticks (min bumper clearance during Alongside) | 0 (none) | 0 (none) |
| Cars with Pressure; Pressure car-ticks | 22; 2,404,342 | 22; 1,865,655 |
| Commit evaluations / gain short / gate T / path busy / too late / no side | 1,388,212 / 1,364,340 / 1,772 / 1,469 / 20,459 / 106 | 1,076,833 / 1,057,937 / 1,721 / 945 / 16,114 / 49 |
| Contacts by kind (ticks) | start-phase 762, rear-end 0, side 0, other 0 | start-phase 666, rear-end 0, side 0, other 0 |
| Rear-end outside excluded windows | 0 | 0 |
| Criterion 3, centre-gap definition | 0 (longest 0) | 0 (longest 0) |
| Criterion 3, bumper definition (history) | 32 (longest 180 ticks) | 33 (longest 142) |
| Criterion 4 | R1 NO_EXPOSURE (no flag, as before) | PASS (zero episodes) |
| Digest | `0xdc6c8f84e1cc04cd` | `0x29e6a160cb6fd16f` |

All 133 attempts follow one pattern (cars 2, 9, 18, 19, 21, 23; the same station each lap, for example
car 2 behind car 1 at s 128 m, the start of the 830 m straight): Commit at a centre gap of about 34 m with
`closing_1s` 3.3 to 3.8 m/s, `dv_slip` 0.15 m/s, required gain about 43.6 m against a predicted 61 to 70 m,
`d_brake` 835 m, `L_out` = `L_ret` = 98.5 m. None reached Alongside; every one aborted at the abort station
(about 16 s after the Commit, tick 6742 to 7702 in the first one) and returned behind the lead without
overlap (`returns_started` = aborts, `AbortLate` 0).

Throwaway trace of the first R1 attempt (car 2 behind car 1, scratch hook, not committed): after the pull-out
the committed car is 1 to 2 m/s slower than the lead for the whole straight and the centre gap grows from
31.8 m (tick 6840) to 52.6 m (tick 7740); `cd_mult` is 1.000 from tick 6840 on (gap above the 40 m wake
range, 2.8 m aside). The `closing_1s` of 3.4 m/s measured at the Commit was a transient of the corner exit,
and the committed car had left the wake, so `Delta v_slip` and the measured closing did not predict the
straight. This is observation, not a ruling; it is the evidence for Opus.

## Unit-level facts found while testing (not changes)

- With the lead included, gate T and the gain condition leave a narrow window: at a closing of 6 m/s and
  50 m/s, a gap of 30 m is refused by gate T, 40 to 46 m commits, 52 m or more is refused by the gain
  (`the_commit_numbers...`, `gate_t_does_not_exempt_the_lead_in_the_commit` tests). The cause is gate T's
  `1/2 * 2 m/s^2 * t^2` uncertainty allowance, which exceeds the pull-out's lateral gain within the horizon.
- An Abort taken while the cars are side by side cannot clear the overlap before the braking point with a
  2 m/s lift (test `an_abort_never_returns_while_the_opponent_overlaps...`): that case is `AbortLate` by the
  contract's definition. It did not occur in the runs (all aborts happened from behind).

## Re-freeze (old to new)

| Golden | Amendment 7 | P5-2 |
|---|---|---|
| task4_4 scenario (b) | `0x86072814de767b47` | `0xc03bb4d375078d5c` |
| task4_4 (a), (c) | unchanged | unchanged |
| B2 fixture 11 v1, v2 to v7 | `0x2ac1702d75660de0` / `0x82d473146badbe1b` | unchanged (v5 to v7 #4 and the other fixtures pass) |
| TASK-4-9 R1 / R2 | `0x14a68666975649cd` / `0x4ca28e6b5f97c22d` | `0xdc6c8f84e1cc04cd` / `0x29e6a160cb6fd16f` |

B2 fixtures v1 to v7 were run in the workspace test (10 of 11 v7 pass; #8 is the known ignored failure). S-08
(the long Q2 matrix) was not rerun.

## Verification

`cargo test --release --workspace` (all pass after the task4_4 re-freeze), `cargo test --release -p
sim-driver --features observation`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`
(also with `observation`), `git diff --check`. The new unit tests cover pass straight, exit setup (window,
zero without sample, only before a pass straight), Commit (every refusal reason, inclusive gain boundary,
distance boundary, side, gate T with the lead), the full pass, the phase distances, the held offset, the
return waiting for gate T and for a car beside, the settling interruption, the Abort (station, cap ramp,
dwell, `AbortLate` once), suppression and lapped opponents, and the Planner's pass pace and extra gap.
This is test evidence, not a proof.
