# Phase 6B results — pit procedure works, out-lap merge fixed; STOPPED on one light contact in T8 (goes to the user)

Contract: [phase-6b-pit-procedure.md](phase-6b-pit-procedure.md), which replaces parts of [phase-6b-pits.md](phase-6b-pits.md). Preregistration f210d62, amendments 2a32835 and c0b9348. Evidence: `docs/evidence/phase-6b/`, files named `proc-*` and `diag-procedure-*`.

**Status: not accepted.** One of 14 runs fails one preregistered row: T8, criterion 2, one rear-end contact of 5 ticks. The user set that any failure comes back with no further amendment. Nothing changed after the run. **The independent Opus audit has not run, because it follows a pass or the user's acceptance.**

## Run 3 (code c0b9348)

**Fixtures: all pass.**

| Fixture | Result |
|---|---|
| P1-P8 | All pass. P1: 0.21 m and 0.15 m off the mark, zone max 15.91 m/s, pit loss 63.1 s. P3: 0.667 s faster. P8 (far box, added after the fact): pit loss 59.6-60.8 s |
| S1 every box solo, 120 stops | 0 failed, **120 of 120 on mark** |
| S2 parked neighbours, 44 stops | 0 failed, 0 contacts |
| S2b neighbours intruding, 4 stops | All served, 0 contacts |
| P9 off-mark poses, 6 | All pass, every stop ends |
| P10 dead car on the lane, 3 | All pass, 0 contacts; dead car retired at 240 s, withdrawn at 300 s |
| P11 weave guard | Pass |

Workspace: 817 passed, 0 failed, 182 ignored. No golden re-frozen.

**Races: 24 cars. R1, R2, mixed 60 min; T1-T10 and REG to tick 126000.**

| Run | Status | 1b episodes | Over 8 m |
|---|---|---|---|
| R1 | Pass | 3 | 0 |
| R2 | Pass | 2 | 0 |
| mixed | Pass (failed in runs 1, 2) | 2 | 0 |
| T1, T2, T3 | Pass | 2, 4, 2 | 0 |
| T4 | Pass (failed in runs 1, 2) | 2 | 0 |
| T5, T6, T7 | Pass | 5, 4, 2 | 0 |
| **T8** | **FAIL: criterion 2, 5 rear-end ticks, 1 contact** | 3 | 0 |
| T9, T10 (unseen until this run) | Pass | 6, 5 | 0 |
| REG `0x6B0E_0021` | Pass: **0 retired, was 19 of 24** | 6 | 0 |

**Pool, 312 stops, all gates pass:** ServedOffMark 0 (limit 14), Unserved 0 (2), UnsafeRelease 0 (2), pit contact 0 (5), forced release 0 (2). T only: 0 of 240 on every row. Speeding 0, F1-F6 0 on every run. F4: T1 twice, digest equal.

**C8 isolation: PASS.** First call at tick 92400. All 1554 samples through tick 93180 equal the pits-off final code; the first difference is car 4 at tick 93240.

**Perf row: PASS, one measurement.** R2, nothing else running: pits off 1108.1 s, pits on 1122.2 s, ratio 1.013 (gate <= 1.10). Whole-run wall time.

## The one failure: T8

(`diag-procedure-failure3.txt`, read-only replay.) Car 7 is on its out-lap, released 46 s earlier; car 5 is on the line.

1. The give-way works: car 7 holds off the line beside car 5 from before s 820 to about s 1030.
2. Car 5 gets more than 8 m ahead, so the give-way ends correctly. Then, in the corner at s 1050-1100, car 5 slows (44-39 m/s) and car 7 (50-44 m/s) comes up beside it again while returning to the line.
3. Car 7 comes across just ahead of car 5 with their bodies still overlapping: ticks 104714-104749, s 1127-1151, in several short touches. Speeds are 42 against 40 m/s, up to 43.6 against 35; car 5 is braking.
4. **Both continue. No excursion, no episode over 8 m.**

**Read as a racing incident:** a car returning to its line a little too early, a light touch at low closing speed. **Read against the gate:** criterion 2 is zero-tolerance, unchanged and failed. It was not relaxed. T8 passed in run 2, so the amendment moved the event here.

**Rates.** 1 such contact in 312 stops, 0.3% per stop. The contract's estimate of real pit-lane contact is 0.1-0.5%, wide by a factor of 3, with no sourced rate, and it does not cover the out-lap. The earlier merge event (2 in 264 stops, cars leaving the track at 65 m/s) is gone in this run.

## What the user asked to be reported

**Were 1b and 12 excursions pit-entry caused?** Yes, by location. Of 48 episodes in the 14 runs, 47 start at s 3738-3791 on the entry road, up to 6.0 s. The other is T9 car 22, s 2073, 0.6 s, where the pits-off final code has one too (mixed car 22, s 2071). **No episode is over 8 m in any run. The entry's wide runs remain, are short and pass 1b; the contract left them.**

**Exploration-seed pile-up.** `0x6B0E_0013` was clean on the previous code; not rerun on this one. The lane block on `0x6B0E_0021` is gone in REG, 0 retired.

**Mixed car 7 (117 m off): PIT-RELATED, and that event is gone.** It reacted to a car released 34 s earlier (D3). No car leaves the track through the merge in this run.

**Corrections to earlier statements, kept on record:**
- The contract's "another finding" (a touch with a parked car on `0x6B0E_0021`) is refuted: no touch. The cause was turn-in speed and heading.
- The inferred contact of car 16 and car 18 is now observed: touch at tick 98404, 10.1 m/s, after a steer step at the hand-back.
- **The earlier credit of the 6A notes to pit stops was wrong.** They were already gone on the pits-off REJOIN final code.
- **Amendment 1's reading was wrong** (the call ending at s 820): the give-way had let go at about s 800, and that amendment did not act. Its code now acts, after Amendment 2: the after-call hold shows in the T8 trace.

## Relaxed or changed, labelled

- **Relaxed, contract section 11:** "exactly 1 stop" is now "exactly 1 ended stop", and UnsafeRelease 0 is now rated. **Neither was used:** 0 Unserved and 0 UnsafeRelease in 312 stops.
- **Narrowed:** StoppedOutsideBox applies near the box only; queues are judged by F2. Count: 0.
- **New, tightening:** pit contact row, F1-F6.
- **Unchanged:** 1a, 1b, 12, 2, 3, 4, 5, C7, C8, perf, Speeding, MissedWindow.
- **Added after the fact:** P8.
- **Changed by the implementer before preregistration, not independently reviewed:** stand-off, 5 s limit on the release rule, the path deciding the parked rule, bypass steered by the tracker. All in the contract's 7.4; the audit has not seen them.

## Open

- **T8's contact:** above.
- **The entry's wide runs:** 2-6 per race, short.
- **The real-world rates** in the contract are estimates with no sourced rate behind them.
- **Rendering** must hide withdrawn cars. Not done.
- **Audit:** not run.

## Recommended next step (needs the user)

**Accept with notes, then run the independent audit.** Keep criterion 2 recorded as failed on T8, with this contact labelled as a known out-lap incident at about 0.3% per stop. Reasons: all 312 stops work, no car leaves the track through the merge, the contact is light, and the user judges incidents as probabilities against real racing. Three amendments on the merge have each moved the event, so a further one is a chase after a rare, light contact, with the same risk of moving it again. If the audit finds a blocking problem, it comes back.

The other option: one more amendment so the returning car also waits while a car ahead is within reach and slower, then everything again. Possible, but I do not recommend it first.
