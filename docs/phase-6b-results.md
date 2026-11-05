# Phase 6B results — STOPPED at race failure after Amendment 2 (goes to the user)

Contract: [phase-6b-pits.md](phase-6b-pits.md). Preregistration: 175f016. Code of run 3: 4a6488c (Amendments 1 and 2). Evidence: `docs/evidence/phase-6b/`.

**Status: not accepted.** All of P1-P7 pass, and R1, R2 and mixed fail their preregistered checks. The user allowed one extra amendment on condition that any later failure comes back, so nothing was tuned after the races. **The Opus audit has not run, because 6B is stopped before acceptance.**

## Fixtures

| Fixture | Run 1 | Run 2 | Run 3 (after Amendment 2) |
|---|---|---|---|
| P1 solo stop | FAIL | PASS | **PASS**: 0.20 m and 0.11 m from the box, zone max 15.70 m/s, pit loss 61.6 s |
| P2 service | PASS | PASS | **PASS**: wear 0, T 59.97 C, `stint_laps` 0, fuel +19.98 kg |
| P3 fresh tyres | PASS | PASS | **PASS**: 0.711 s faster, out-lap clean |
| P4 specs b, c, d | FAIL | PASS | **PASS**: zone max 16.00 m/s, pit loss 61.1-61.6 s |
| P5 adjacent boxes | FAIL | FAIL | **PASS**: 0 contacts, zone max 15.98 m/s, 0 violations |
| P6 small race | FAIL | FAIL | **PASS**: 0 contacts, 0 violations, 12 of 12 stopped, 1 episode of 3.1 s |
| P7 Beached is DNF | not run | PASS | **PASS**: Beached tick 3890, retired 3891 |

Workspace on 4a6488c: 795 passed, 0 failed, 159 ignored. No golden re-frozen.

## Races (one run each, 24 cars, 60 min)

| Criterion | R1 | R2 | mixed |
|---|---|---|---|
| 1a integrity | PASS | PASS | PASS |
| 1b episodes (<= 6) | report only: 11 | **FAIL: 11** | **FAIL: 7** |
| 12 peak > 8 m (<= 1) | report only: 8 | **FAIL: 9** | **FAIL: 5** |
| 2 rear-end contact | PASS (0) | PASS (0) | PASS (0) |
| 3 bunching | PASS | PASS | PASS |
| 4 blue flag | PASS | PASS | PASS |
| 5 consumables | PASS | PASS | PASS |
| 6 pit stops | **FAIL: 221 `Speeding` records, 7 cars** | **FAIL: 235, 6 cars** | **FAIL: 145, 5 cars** |
| 7 DNF | PASS (0) | PASS (0) | PASS (0) |

Every car made exactly one stop, and `Speeding` is the only violation kind. Longest episode: 20.4 s (R2 car 15). No car was stranded.

**C8 isolation: PASS on R2, one limit.** Car state hashes equal the pits-off final-code samples at all 1554 samples through tick 93180. The first differing sample is tick 93240, car 4 alone, at s 3667.9, t 6.3, just inside the entry road. The tick of the first call was not logged, so "before the first call" is inferred from car 4 being on the entry road.

**Not measured:** the perf row (pits-on against pits-off x 1.10). The races ran in parallel with each other, so the wall time is no measure.

## Cause (read-only replay of R2; `diag-failure3.txt`)

**The pit entry demands limit braking, and the fixtures did not reach the cars that use it.**

- A car in box k is limited by the box cap `sqrt(2 x 2.5 x d)` from 200 m before its box. Near boxes brake early: car 0 is at 20.7 m/s at s 3735. Far boxes have only the pit line's cap to obey (16 m/s from s 3760), whose profile brakes at the car's limit: cars 10-23 are at 33-36 m/s at s 3735, so they have to lose about 19 m/s in about 25 m while finishing the entry road's bend.
- Run wide: cars 14, 15, 16, 17, 19, 22 go on to t 19-28 against the lane's edge at 18.5, past the road strip. Car 15 reaches t 28.1. Most are in `FreeAir`, and car 14 and car 15 start it alone on the road, so traffic is **not the cause**.
- Those six cars are exactly R2's six `Speeding` cars, and each enters the zone at 18-23 m/s. The speeding is the same event, not the limiter: the limiter only cuts throttle, and these cars are still braking. R1's and mixed's records have the same shape but were not traced.
- **Why the fixtures missed it:** P1 to P5 use boxes 0-3, and P6 boxes 0-11 with the stop on laps 3-5. Tyres at the stop may contribute (laps 16-20 against 3-5); **this is not separated.**

**Also seen, exploration only:** on seed `0x6B0E_0013` a car rear-ended another in a dense train on the entry road. Later contact there left two cars stopped short of their boxes. The same arrival speed is a plausible part of it, not shown. Contract section 10 records it.

## What Amendment 2 fixed

The three changes did their job where they could be judged. P5 and P6 pass. No `UnsafeRelease` and no in-lane speeding in the fixtures, and criterion 2 shows 0 rear-end contact ticks in all three races.

## 6A notes re-judged (information; the races are not accepted)

| 6A note | With pit stops |
|---|---|
| R1 late collapse: repeated exits after 32 min, 3 cars stranded, 143.8 C | **Gone.** Last R1 episode at tick 106663 (29.6 min), all around the stops; 0 stranded; max T 109.5 C |
| mixed: one car off track for 1355 s | **Gone.** Longest mixed episode 3.8 s |

The lap-time slope is negative in all three races (mean -0.04 to -0.05 s/lap), with the fuel burn and the stop's fresh tyres both in it.

## Recommended next step (needs the user)

One small change: **brake earlier and gently for the pit entry.** Build the pit line's cap so that the speed falls to 16 m/s at a moderate rate (about 8 m/s^2, a value to confirm on exploration seeds), for every box, instead of at the car's limit. It acts on the cause, keeps the criteria unchanged, and should cost little pit loss. Then rerun P1-P7 and the races, and add the audit. A fixture with a far box should also be added, labelled as added after the fact.

The other option is to stop 6B here.
