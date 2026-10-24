# TASK-4-8 Stage C results (blue flag acceptance)

2026-10-25. **PASS: `ACCEPTED_BY_TEST (ADR-0008)`.** This is not a proof.

The run follows the [Stage C preregistration](phase-4-blue-flag-stage-c.md) (f63074c)
with the identity file committed alone (30ed5ed). The B2 behaviour is the
[hybrid contract](phase-4-blue-flag-b2-hybrid.md) through Amendment 10 (7314c25).
The runner is 73ce9ad. One registered run was made with seed `0x5C00_0001`,
followed by one bitwise replay.

## Pass criteria

| Criterion | Result |
|---|---|
| ≥1 flag issued and ≥1 completed episode | 1 issued, 1 completed (ordinary Return) |
| Zero attributable contacts | 0 |
| Zero in-window monitor events | 0 (1,356 checked car-ticks; max iterations 5) |
| Bitwise replay | identical, `0xb0963427ddbda103`, 216,000 ticks |
| Flag-free digest | unchanged (regular suite) |

## Reported counts

- **Field:** 24 cars, 3,600 simulated seconds, 36–37 laps each. No retirements; the race stayed Green. Wall time was 437 s for the run and 363 s for the replay.
- **Episode:** car 5 yielded to car 0.
  - The flag was issued at s 3381.8 and the Outward started at s 3826.0.
  - The episode **spanned the S/F seam** and completed with an ordinary Return.
  - The minimum realised limit clearance was 1.08 m.
- **Deferral ticks:**

  | Reason | Ticks |
  |---|---:|
  | PerceptionDelay | 19 |
  | Blocked | 176 |
  | ReturnBlocked | 286 |
  | PasserNotClosing | 384 |
  | LowSpeed | 963 |

  All other reasons counted 0.
- **Rare-path counters:** `SettlingUnavailable`, `interrupts_avoidance`, `interrupts_traffic`, the late, `LateReturnGeometry` and `HoldBeyondWindow` counts were all 0.
- **Outside any flag window (pre-existing, not attributable):**
  - 762 contact ticks in 46 runs, mostly light grid-start touches.
  - Reference/wheel projection non-convergence: 9,982 and 109,655 car-ticks.
  - Wheel outside limits: 18,790 car-ticks.
  - 117 teleports.

  These belong to the separate TODO item on hairpin and projection behaviour, not to B2.

## Limits and disclosure

- **Thin exposure.** With the registered ability spread, the race produced only one blue flag in 60 minutes, and the rare paths were not exercised in closed loop. They are covered by the fixtures and unit tests only. The criteria are met, but the evidence is narrow.
- **Harness smoke runs.** Before the runner commit, the implementer ran short harness smoke runs with non-registered seeds (`0x5C00FFFC`–`FFFE` and others, in `target/blue-flag-stage-c-smoke/`). They are not Stage C results. They ran after the identity commit, and the registered seed was not run before the runner commit. The registered configuration was not changed.
- **Monitor scope.** Out-of-window monitor and teleport counts show pre-existing core behaviour that needs its own evidence-first investigation.

Evidence is in `target/blue-flag-stage-c/`: the run and replay logs, summaries, digests and `replay_comparison.txt`.
