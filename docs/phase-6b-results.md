# Phase 6B results — STOPPED at race failure after Amendment 3 (goes to the user)

Contract: [phase-6b-pits.md](phase-6b-pits.md) (Amendments: sections 9, 10, 11). Preregistration: 175f016. Code of run 4: 0df75d8. Evidence: `docs/evidence/phase-6b/`.

**Status: not accepted.** P1-P7 and the added P8 pass. R1 passes every criterion. R2 and mixed fail criteria 6 and 7, both because of one car. **No further amendment was made, as the user set. The Opus audit has not run.**

## Fixtures (run 4, one each)

| Fixture | Result |
|---|---|
| P1 solo stop | PASS: 0.20 m and 0.11 m from the box, zone max 15.70 m/s, pit loss 61.6 s |
| P2 service | PASS: wear 0, T 59.97 C, `stint_laps` 0, fuel +19.98 kg |
| P3 fresh tyres | PASS: 0.711 s faster, out-lap clean |
| P4 specs b, c, d | PASS: zone max 16.00 m/s, pit loss 61.1-61.6 s |
| P5 adjacent boxes | PASS: 0 contacts, zone max 15.97 m/s, 0 violations |
| P6 small race | PASS: 0 contacts, 0 violations, 12 of 12 stopped, 2 episodes, longest 2.8 s |
| P7 Beached is DNF | PASS: Beached tick 3890, retired 3891 |
| P8 far box (**added after the fact**, Amendment 3) | PASS: lap 3 and lap 18, zone max 15.91 m/s, pit loss 58.1-59.4 s |

Workspace on 0df75d8: 796 passed, 0 failed, 162 ignored. No golden re-frozen.

## Races (run 4, one each, 24 cars, 60 min)

| Criterion | R1 | R2 | mixed |
|---|---|---|---|
| 1a integrity | PASS | PASS | PASS |
| 1b episodes (<= 6) | report only: 2 | PASS: 1 | PASS: 3 |
| 12 peak > 8 m (<= 1) | report only: 0 | PASS: 0 | PASS: 1 |
| 2 rear-end contact | PASS (0) | PASS (0) | PASS (0) |
| 3 bunching | PASS | PASS | PASS |
| 4 blue flag | PASS | PASS | PASS |
| 5 consumables | PASS | PASS | PASS |
| 6 pit stops | PASS | **FAIL: car 18** | **FAIL: car 18** |
| 7 DNF | PASS (0) | **FAIL: car 18, no Beached record** | **FAIL: car 18, no Beached record** |

`Speeding` went from 221, 235 and 145 records to **0 in all three races**. Largest zone speed 16.34 m/s.

**C8 isolation: PASS on R2.** The first call is at tick 92400. Hashes equal the pits-off final-code samples at all 1554 samples through tick 93180, so at every sample before the first call too. The first difference is tick 93240, car 4 alone, on the entry road.

**Perf row: PASS, one measurement.** R2, nothing else running: pits off 1105.9 s, pits on 1089.4 s, ratio 0.985 (gate <= 1.10). Whole-run wall time, including the runner's own bookkeeping.

## Cause of the failure (read-only replays; `diag-failure4.txt`)

**A car that is displaced in or near its box has no way to finish the stop.**

R2, car 18 (box at s 4090), and the same in mixed:
1. Car 18 stands in its box at s 4089.79, in service.
2. Car 16, released from box 16, weaves after the bay: t 14.2, 15.2, then 17.0 at s 4085, 9.9 m/s, swinging towards the bays.
3. Between ticks 98400 and 98430 car 18 is moved forward. It is standing with the brake on, then 2.5 m/s and 2 m further on, ending at s 4092.70. This looks like contact from car 16, which also loses 5 m/s then. **The trace is every 30 ticks, so the contact itself is inferred.** Criterion 2 does not count it.
4. Car 18 is now 2.7 m past its box. The in-box tolerance is 2.5 m, so race control never sees it in the box, and the pit machine's `Hold` is latched, so the car never moves.
5. `StoppedOutsideBox` at 98768. The 60 s stall rule retires it around 102100 without a Beached record, parked in the bay.

Here it blocks only itself. **On the exploration seed `0x6B0E_0021` the same flaw blocks the lane:** car 16 enters its bay too fast, reaches t 21.5, REJOIN steers it back, `Hold` latches, and it stands at t 17.1 for good. The queue stops behind it, and **19 of 24 cars are retired by the stall rule**. That run also shows no `Speeding`.

## The two things the user asked to be reported

### Were 1b and 12 excursions pit-entry caused?

Yes for run 3, and mostly gone in run 4. Comparison is with the pits-off runs on the REJOIN final code (`target/pb2-final`).

| Race | Run 4 episode | Class | Pits-off, same race |
|---|---|---|---|
| R1 | car 18, s 3748, 0.9 s | pit entry | 0 episodes |
| R1 | car 11, s 3778, 3.4 s | pit entry | |
| R2 | car 20, s 3778, 3.6 s | pit entry | 2 episodes, neither here: car 21 s 3263 (21.7 s), car 14 s 2052 (3.9 s) |
| mixed | car 10, s 3774, 3.8 s | pit entry | 1 episode: car 22 s 2071 (0.7 s) |
| mixed | car 7, s 917, 53.3 s, 117 m off | **not at the pits** | not there |
| mixed | car 22, s 2060, 2.3 s | not at the pits | the same place |

- Run 3: of 29 episodes, 28 were on the entry road or lane and 1 elsewhere (R2 car 22, s 2068). This is by location only.
- All the pit-entry episodes in run 4 start at s 3748-3778 with cars on their pit call. A wide run still happens at the entry's bend, far less often and with no speeding. **Classified by location, and only car 18's and car 7's were traced.**
- **Mixed's car 7 is not explained.** At 64.8 m/s on the straight it brakes in `Avoiding`, leaves at s 917, spins and stops 117 m off. No pit is near. After tick 92363 the race differs from pits-off, so the pits may have changed who met whom, but this is not shown. It passes 1b (under 60 s) and is the one allowed in 12.

### The exploration-seed pile-up

**The rear-end contact is gone.** Seed `0x6B0E_0013`, 12 cars: from 24 contact ticks and 2 cars stopped short of their boxes to 0 contact ticks, every stop done, 0 violations. Seeds `..0011` and `..0012` are also clean. **One seed only; and the lane block above is a separate, worse pile-up on `0x6B0E_0021`.**

## Correction to the previous report

The previous version of this file listed "6A notes re-judged: gone" under a heading "with pit stops". **That credit was wrong.** R1's late collapse and mixed's 1355 s excursion were already gone on the pits-off REJOIN final code (`target/pb2-final`: R1 0 episodes, mixed 1 episode of 0.7 s). The pit stops did not cure them. What run 4 adds is only that they did not come back with pit stops on.

## Opus's view of the entry and stop design (not an independent audit)

**Recommendation: review the pit procedure as a whole before any further change. Not another patch.** Three amendments each fixed what they aimed at, and each run found the next layer. That pattern says the design, not the constants, is short. This view is from the session that wrote the code.

1. **No recovery path. This is the failure.** `Hold` latches on position, and race control tests a fixed tolerance. Nothing handles a car that is off its mark. A stop must always end: re-aim, or be served where it stands, or leave unserved with a recorded violation.
2. **Too many owners for the last 40 m.** Controller, bay pure-pursuit, REJOIN and the safety layer each take the car in turn. The handovers give the entry overshoot (t 21.5) and the exit weave (t 14.2-17.0), and REJOIN inside the pit area works against the machine.
3. **Parked cars are invisible** (Amendment 1 item 3). It removed a deadlock, but a car weaving at 10 m/s towards a parked one does not brake until late.
4. **Coverage.** Fixtures reach boxes 0-11 and one far box, and exploration seeds found what the preregistered ones did not. Acceptance should come after a sweep of every box and several traffic seeds.

A contract would cover: one owner per stretch from the lane to the box and back, a stop that always ends, REJOIN's role on the lane, parked cars as obstacles where a path comes near, and how to retire a car on the lane without blocking it. Thresholds stay. This is a design task with its own preregistration, so it needs the user's go-ahead.

**Against accepting with notes:** one car in R2 and mixed looks small, but `0x6B0E_0021` shows the same flaw can end the race for 19 cars. That is too large to leave as a note.

**What is working:** entry speed, service, fresh tyres, release, exit give-way, limiter, DNF, off path bitwise, and every car completing its stop in R1.
