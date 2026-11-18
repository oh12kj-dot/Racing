# Phase 6B results — ACCEPTED WITH NOTES (user's decision, 2026-11-06)

Contract: [phase-6b-pit-procedure.md](phase-6b-pit-procedure.md), which replaces parts of [phase-6b-pits.md](phase-6b-pits.md). Preregistration f210d62, amendments 2a32835 and c0b9348, final code c0b9348. Evidence: `docs/evidence/phase-6b/`, files named `proc-*` and `diag-procedure-*`.

**Status: accepted with notes.** The user's words: "注記付きで受け入れ". **T8's criterion 2 stays recorded as FAILED.** It is a known out-lap incident, not relaxed. One independent Opus audit followed: **APPROVED WITH NOTES**, no invariant breach, no code defect that blocks acceptance; its one condition, a correction to this record, is done (section "The one failure").

**Told to the user with the acceptance:** the reason first given for the give-way ending in T8 was wrong. See below.

## Fixes of audit notes 1-3 (user's request "3件を修正", 2026-11-06): runs 4 and 5

Contract section 16. Code e631065 (fixes 6e21aa1, correction e631065). **Accepted by the user on 2026-11-06 ("受け入れる"), with the Open items below. T8's failure in run 3, on c0b9348, stays on record below.**

**Run 5 (e631065), the final code, and run 4 (6e21aa1): every preregistered check passes.**

| Check | Run 5 |
|---|---|
| Workspace | 826 passed, 0 failed, 187 ignored |
| P1-P8, S1, S2, S2b, P9-P14 | All pass |
| 17 races: 187 criterion lines | 187 PASS, 0 FAIL |
| **T8 criterion 2 (failed in run 3)** | **PASS: 0 rear-end ticks; no contact in the race past the start phase** |
| Pool of 360 stops | ServedOffMark, Unserved, UnsafeRelease, pit contact, forced: all 0 (limits 16, 3, 3, 6, 2) |
| C8, F4, perf | R2 first differs at tick 93240, after its first call; rerun digest equal; ratio 0.993 |
| No row relaxed | Same limits; T11 and T12 unseen in run 4, seen in run 5 |

**Every race's report lines and R2's hashes are the same in runs 4 and 5.** Against run 3, T8, T7 and a few others moved a little; R1, R2, T5 and T10 did not.

**What each fix has behind it.**

| Fix | Evidence |
|---|---|
| 16.1 give-way past the road | **Races:** T8. Replay: the hold goes on past tick 104588 and ends between 104660 and 104672. What ended it was not determined |
| 16.2 latch ends when the car drives off | **Fixture only** (P12, shown to fail without it). No race shows it, and how often a bypass latched in races is not logged |
| 16.3 180 s before the zone | **Fixture and unit tests only** (P13). It never fired in a race |

**The first version made one thing worse (found by the audit, corrected before run 5).** 16.2 (b) ended the latch on leaving the zone: a car standing 2 m past the zone's end was hit (55 contact ticks), and at 5 m and 10 m the leaving car stood behind it and retired. No race showed it. Now P14 passes all four positions.

**Relaxed: nothing.** **Changed after the results:** the 16.7 correction before run 5, and one sentence of 16.7 after it (no code).

**Audits.** Run 4: independent Opus, APPROVED WITH NOTES. Recheck of the correction after run 5: APPROVED WITH NOTES. Both read-only; neither ran a race. **The app was not run:** pits are not wired into it (Open 3).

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

## The one failure: T8 (corrected after the audit)

(`diag-procedure-failure3.txt`, `diag-procedure-t8-guard.txt`, read-only replays; contact log in `proc-run3-summary.txt`.) Car 7 is on its out-lap, released 46 s earlier; car 5 is on the line.

1. The give-way holds car 7 off the line beside car 5 from before s 820.
2. **It lets go at tick 104588, s 1023, with the conflict still live: car 5 is 6.9 m ahead, inside the 8 m gate.** The earlier text here said car 5 had got more than 8 m ahead and the give-way ended correctly. **That was wrong.**
3. **The cause is the white-line guard.** The give-way stops when `line t + 4 m` no longer fits inside the white line (7.0 m here). The racing line passes t 3.0 at s 1007, and with the 15-tick perception delay that matches the moment it lets go; nothing else changes then. The guard was added before preregistration to keep cars on the pit road. After the call, one `None` ends the hold for good, so a guard hit reads as "no conflict remains". **Timing and elimination, not a direct print of the guard's branch.**
4. Car 7 returns to the line. In the corner at s 1050-1100 car 5 slows, and they come side by side.
5. Touches, bodies overlapping for 14 ticks in three runs: tick 104714, side, 8 ticks, depth 0.050 m, car 7 in `Avoiding`; tick 104732, side, 1 tick; tick 104745, rear-end, **5 ticks, depth 0.008 m, the only ones criterion 2 counts**. The side contacts are in excluded windows.
6. **Both continue. No excursion, no episode over 8 m.**

**Against the gate:** criterion 2 is zero-tolerance, unchanged and failed. T8 passed in run 2, so the amendment moved the event here.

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

## Audit (independent Opus, read-only; no races run by it)

**APPROVED WITH NOTES.** Sound: invariants 1-8; off path has only pure discarded arithmetic (`heading_offset_at`, `psi_p`), no behaviour effect; `box_class`; the mask in contact, wake and perception; pool arithmetic; `pitrow` files fresh, 312 stops; episode counts. It did not run the workspace, did not verify C8 for run 3 (the raw data is not in the repository), and did not check real-world rates. The C8 and pool figures are now in `proc-run3-summary.txt`, as console output.

## Open, labelled (none blocks the acceptance; fixes not made)

*Update 2026-11-13:* item 2's `released_tick` rewrite and `psi_true` and item 10 (deadlines during `Aborted`) are fixed (851f9f0); item 3 is done by Phase 6D; item 12's call-to-zone time is logged (`call_zone`). Re-accepted with plan B in strategy section 20: ACCEPTED WITH NOTES by the user (2026-11-13), with R2 and T12 criterion 4 failing and accepted (N1/N2 family; T12 also an out-lap case, item 13).

The audit's three heaviest notes are closed by the section above, so the rest are renumbered.

*Update 2026-11-18 (contract section 17, the user's request to clear the small notes):*
- **Fixed:** items 1 (bypass side with room, the path rule counts the car's own deviation), 7 (the way back keeps clear of the car it let go of) and 8 (the side is fixed at the latch, and past the zone a moving latched car is let go of). Also 6C audit N4 in part: each Hold has its own 30 s bound.
- **Closed without code:** item 2 (fixed earlier, or harmless by reasoning) and item 10 (B2).
- **Kept by decision:** two parts of N4 (section 17.4).
- **Evidence:** workspace 911 passed, 0 failed; session equivalence 0xe928535caac4a0de; the 6B procedure fixtures S1, S2, S2b, P9-P14 pass; the 26 races of design 2 give RUN PASS (every gate; pool 576 stops, 0 ServedOffMark, Unserved, UnsafeRelease, pit contact or forced); independent Opus audit APPROVED WITH NOTES (its three notes applied).
- **Digests against the code before (8edfd1f, the same 25 races plus REG run the same way):** 24 of 25 races are bit-identical. Race 3 all moved (0x71994549faa51dcb to 0x5808cc0eaba5fa11). It first differs on car 22's out-lap (lap 20, 100.47 s to 100.45 s). A diagnostic replay, with prints at each new rule where its result differs from the old code's (reverted, not committed), shows exactly one such event in the whole race: the per-Hold bound (17.4) at tick 106612. That was a second Hold in one episode, which the old code would have released at once (30.3 s counted from the first Hold). No pit rule (17.1-17.3) acted in any of the races. Every criterion of race 3 passes in both versions.

*Update 2026-11-18 (the user's "３を順に進めて": the heavy notes in order):*
- **Item 9, fixed** (contract section 19): a bypass may also start on the exit road. P14 now covers 0-200 m past the zone and passes. Before, a car standing 15-110 m past the zone made the leaving car retire (the gap was wider than the note said).
- **Item 5, partly sourced** (contract section 4): 890 F1 stops in 2023 and 8-13 unsafe-release rulings per season (2022-2024), so at most about 0.9% of race stops. The other rates stay estimates. The model's 0 unsafe releases in 576 stops is cleaner than real crews; adding crew errors would be a new feature, left to the user.
- **Item 6, closed without recovery:** run 3's full lines were in `target/pb2-accept-6b`, which later runs overwrote (its digests now differ from run 3's). Only the first 1,500 characters survive in `docs/evidence/phase-6b/races-run3.txt` and `races-run4.txt`; the cut part is the per-tick Speeding list of criterion 6. Later acceptances keep their numbers in their result documents, so nothing else depends on those lines.
- **Item 4, fixed** (contract section 20): on its way in, a called car no longer starts Avoidance of a car on the pit surface beyond the track's edges; it queues. Run 3 of the 26 races: pit-entry episodes 59 to 0, every preregistered row passes, audit APPROVED WITH NOTES (note 2 applied).
- **F-OFF spin** (REJOIN): revisited, still a known limit (`rejoin-fix.md` 13.5).

1. **Two thin margins:** a standing car at t 14.5-14.59 gives the bypass clamp up to 0.09 m of overlap; the path rule can disregard a parked car when 0.4 m off the path towards it. S2 shows neither.
2. **Small leftovers:** `psi_true` in the diagnostic prints the perceived heading error; `released_tick` is rewritten after an UnsafeRelease (0 in run 3); a doc comment displaced in `controller.rs`; read-only telemetry beyond the contract's list; `parked_clear` applies wherever a call is held, harmlessly.
3. **Not in the product yet:** `PitWiring` lives in tests, so pit stops do not reach `sim-ffi` or `sim-wasm`; rendering must hide withdrawn cars.
4. **The entry's wide runs:** 2-6 per race, up to 6.0 s, reaching s 3791, a little past the zone's start.
5. **The real-world rates** in the contract are estimates with no sourced rate behind them.
6. **Run 3's committed race lines are cut at 900 characters**, so the contract's per-car tables are only in `target/`.
7. **On the way back to the lane nothing checks the car that has just driven off** (run 4 audit's finding 1). If it starts to move with the car still close behind and beside it, the way back could close on it. Not reproduced: 21 probe cases, 0 contact, smallest centre distance 1.56 m, about 3 m/s at release; the audit's own case, up to 8 m/s, was not reached.
8. **A car moving alongside on the exit road has no time bound on the latch** (recheck). Section 16.7. Not seen in any run or fixture.
9. **A car standing 15-25 m past the zone** on the lane's line: the leaving car stops behind it, with no bypass there, and retires at about 111 s, without contact. As before these fixes.
10. **The two deadlines ignore race state:** during `Aborted`, a car held before the zone retires at 180 s. `SafetyCar` and `RedFlag` are unreachable today; both deadlines must be suspended when they are wired in.
11. **Not seen nonzero in a race:** pit contact, forced, UnsafeRelease. They rest on code reading and, for UnsafeRelease, a unit test.
12. **Thin:** T11 (unseen in run 4) has 6 excursion episodes against a gate of 6, as have T9 and REG, the same as in run 3. Most are on the entry road. The peak time from call to zone is not logged, so the 180 s has no measured margin.
13. *(Update 2026-11-18: the mechanism of the race 10 all and race 9 none out-lap contacts was found and fixed in contract section 18 (the exit give-way was sized for the room at the car only and held line + 4 m into a corner); pit-merge contact races 0 and 0 of 12 afterwards.)* **Incidents after a stop's rejoin cluster in the car's first 50 s** (found in Phase 6C, `phase-6c-results.md`). Every per-race failure of criteria 2, 11, 12 in 6C's acceptances 2 and 3 had a car within 50 s of its release, at s 330-1530, though out-laps are 1-2 % of car-time. In 2 of the 4, a control car is the out-lap car or the other party. Replay: each car had the other in its perceived traffic. **It looks systematic, not random, and isn't diagnosed.** 6C judges it as a rate (`phase-6c-strategy.md` section 13).
