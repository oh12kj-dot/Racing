# Phase 6B results — pit procedure works; STOPPED at failure 2 on the out-lap merge (goes to the user)

Contract: [phase-6b-pit-procedure.md](phase-6b-pit-procedure.md), which replaces parts of [phase-6b-pits.md](phase-6b-pits.md). Preregistration f210d62, amendment 2a32835. Evidence: `docs/evidence/phase-6b/`, files named `proc-*` and `diag-procedure-*`.

**Status: not accepted.** Everything about the stop itself passes, on all seeds. Two of 12 runs fail existing race criteria, through one event on the out-lap, far from the pits. This is failure 2 of the new contract, so it goes to the user with no further amendment. **The independent Opus audit has not run, because it follows a pass.**

## Run 2 (final code)

**Fixtures: all pass.**

| Fixture | Result |
|---|---|
| P1-P8 | All pass. P1: 0.21 m and 0.15 m off the mark, zone max 15.91 m/s, pit loss 63.1 s. P3: 0.667 s faster. P8 (far box, added after the fact): pit loss 59.6-60.8 s |
| S1 every box solo, 120 stops | 0 failed, **120 of 120 on mark** |
| S2 parked neighbours, 44 stops | 0 failed, 0 contacts |
| S2b neighbours intruding, 4 stops | All served, 0 contacts |
| P9 off-mark poses, 6 | All pass, every stop ends |
| P10 dead car on the lane, 3 | Followers pass in 8-11 s, 0 contacts; dead car retired at 240 s, withdrawn at 300 s |
| P11 weave guard | Largest deviation from the lane 0.09 m |

Workspace: 816 passed, 0 failed, 180 ignored. No golden re-frozen.

**Races: 24 cars. R1, R2, mixed 60 min; T1-T8 and REG to tick 126000.**

| Run | Status | 1b episodes | Over 8 m |
|---|---|---|---|
| R1 | Pass | 3 | 0 |
| R2 | Pass | 2 | 0 |
| **mixed** | **FAIL: 1b (one of 86.2 s, limit 60), 4 blue flag (113 monitor events)** | 3 | 1 |
| T1, T2, T3 | Pass | 2, 4, 2 | 0 |
| **T4** | **FAIL: 2 rear-end contact (1 tick)** | 4 | 1 |
| T5, T6 | Pass | 5, 4 | 0 |
| T7, T8 (unseen until this run) | Pass | 2, 3 | 0 |
| REG `0x6B0E_0021` | Pass: **0 retired, was 19 of 24** | 6 | 0 |

**Pool, 264 stops, all gates pass:** ServedOffMark 0 (limit 12), Unserved 0 (2), UnsafeRelease 0 (2), pit contact 0 (5), forced release 0 (2). T only: 0 of 192 on every row. Speeding 0, F1-F6 0 on every run. F4: T1 twice, digest equal.

**C8 isolation: PASS.** First call at tick 92400. All 1554 samples through tick 93180 equal the pits-off final code; the first difference is car 4 at tick 93240.

**Perf row: PASS, one measurement.** R2, nothing else running: pits off 1114.3 s, pits on 1138.0 s, ratio 1.021 (gate <= 1.10). Whole-run wall time.

## The failure: the out-lap merge

Same event in mixed (car 2, car 0) and T4 (car 11, car 5), and mixed car 7 of the earlier run. A car about 35 s out of its stop, on cold tyres at about 58 m/s, holds off the line while a car on the line comes up at 65 m/s. It then returns to the line too early and touches that car at about s 860. The car on the line brakes, leaves, and stops up to 117 m off.

**Cause, read-only replay of T4 (`diag-procedure-failure2.txt`):** the exit give-way holds from at least s 530 and lets go at about s 800, with the other car 6 m behind. Its test asks whether the pit line **3 s ahead** comes within 4 m of the other car. 3 s ahead is s 986, where the racing line is moving left, so the answer is no. The car's own path stays right there.

**My amendment's reading was wrong.** I took the cause to be the pit call ending at s 820. In fact the give-way had already let go, so the amendment never acted: mixed and T4 gave the same numbers in both runs. It is still in the code and harmless, and it is labelled here. The contract's Section 14 records that reading as written; this section corrects it.

**What this event is:** 2 incidents in 264 stops, 0.8% per stop, with about 45-86 s off the track. The contract's estimate of real pit-lane contact is 0.1-0.5%, wide by a factor of 3 either way, and it does not cover the out-lap merge. So the rate is at or somewhat above a real range, on weak numbers. It is not a rated row: the criteria it fails are the existing ones, unchanged, and were not relaxed.

## What the user asked to be reported

**Were 1b and 12 excursions pit-entry caused?** Mostly yes, by location only. Of 40 episodes in the 12 runs above, 37 start at s 3738-3791 on the entry road, up to 6.0 s. The other 3 are the merge: mixed car 0, T4 car 5, T4 car 11 (s 1040, 0.8 s). Only two episodes are over 8 m, both from the merge. Pits-off final code for comparison: R1 0, R2 2 (s 3263, s 2052), mixed 1 (s 2071), none at the entry. **The entry's wide runs remain, are short and pass 1b; the contract left them.**

**Exploration-seed pile-up.** `0x6B0E_0013`: 0 contacts, all stops done, as in the previous run. **The lane block on `0x6B0E_0021`: gone in REG,** 0 retired.

**Mixed car 7: PIT-RELATED.** It reacted to a car released 34 s earlier (D3). The mechanism above explains it. It is a different seed path from this run's mixed, because the code changed.

**D1-D3 corrections to earlier statements:**
- The contract's "another finding" (a touch with a parked car on `0x6B0E_0021`) is refuted: no touch. The cause was turn-in speed and heading.
- The inferred contact of car 16 and car 18 is now observed: touch at tick 98404, 10.1 m/s, following a steer step at the hand-back.
- **The earlier credit of the 6A notes to pit stops was wrong.** They were already gone on the pits-off REJOIN final code.

## Relaxed or changed, labelled

- **Relaxed, contract section 11:** "exactly 1 stop" is now "exactly 1 ended stop", and UnsafeRelease 0 is now rated. **Neither was used:** 0 Unserved and 0 UnsafeRelease in 264 stops.
- **Narrowed:** StoppedOutsideBox applies near the box only; queues are judged by F2. Count: 0.
- **New, tightening:** pit contact row, F1-F6.
- **Unchanged:** 1a, 1b, 12, 2, 3, 4, 5, C7, C8, perf, Speeding, MissedWindow.
- **Added after the fact:** P8.
- **Changed by the implementer before preregistration, not independently reviewed:** stand-off, 5 s limit on the release rule, the path deciding the parked rule, bypass steered by the tracker. All in the contract's 7.4, none yet audited.

## Open

- **Out-lap merge:** the failure above.
- **The entry's wide runs:** 2-6 per race, short.
- **The real-world rates** in the contract are estimates with no sourced rate behind them.
- **Rendering** must hide withdrawn cars. Not done.
- **Audit:** not run.

## Recommended next step (needs the user)

**One small change to the give-way:** the conflict test looks along the whole path from the car to 3 s ahead, not just at the end, so it holds while the other car is beside or just behind. Then rerun everything and audit. It acts on an observed cause. Unlike the last amendment, it can be checked before the run: the T4 and mixed replays must show the car still holding at s 860.

The other realistic option: **accept 6B with notes**, with this merge recorded as a known out-lap incident at about 0.8% per stop. Every stop works. But cars do leave the track at 65 m/s because of it, so I do not recommend this one first.
