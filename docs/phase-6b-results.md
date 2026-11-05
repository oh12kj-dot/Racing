# Phase 6B results — STOPPED at fixture failure 2 (goes to the user)

Contract: [phase-6b-pits.md](phase-6b-pits.md). Preregistration: 175f016. Amendment 1 and the code of run 2: 8875a8f. Evidence: `docs/evidence/phase-6b/`.

**Status: not accepted.** Run 2 failed P5 and P6, so the stop rule returns the decision to the user. Nothing was tuned after run 2. **R1, R2 and mixed have not run with pits, so the 6A notes are not re-judged.** The audit has not run.

## Fixtures

| Fixture | Run 1 | Run 2 (after Amendment 1) |
|---|---|---|
| P1 solo stop | FAIL (limits, 63 wheel-ticks) | **PASS**: 0.20 m and 0.11 m from the box, zone max 15.70 m/s, pit loss 61.5 s, stationary 25.0 s |
| P2 service | PASS | **PASS**: wear 0, T 59.97 C, `stint_laps` 0, fuel +19.98 kg, stationary 25.0 s |
| P3 fresh tyres | PASS | **PASS**: laps 23-25 are 0.717 s faster than laps 17-19, out-lap clean |
| P4 specs b, c, d | FAIL (limits) | **PASS**: zone max 16.00 m/s, pit loss 61.0-61.5 s |
| P5 adjacent boxes | FAIL (limits, stuck cars) | **FAIL**: 12 contact ticks, zone max 16.743 m/s, 11 `Speeding` records; 4 stops, 0 outside |
| P6 small race | FAIL (stuck cars, speeding) | **FAIL**: 56 contact ticks in 2 incidents, 24 `Speeding` records; 12 of 12 cars stopped, integrity 0, 1 episode of 3.1 s, 0 open |
| P7 Beached is DNF | not run | **PASS**: Beached tick 3890, retired 3891, out of the classification, held; the other car did 4 laps |

Run 1's stuck cars and wheels outside the limits are gone in run 2. Workspace on 8875a8f: see the end of this file.

## Causes of the run 2 failures (read-only, the fixture's seed; `diag-failure2.txt`)

**1. Pit-exit merge (P6, cars 8 and 11, s 430-474).** Car 8 follows the exit road onto the racing line at 45-50 m/s. Car 11 is already on the line at 52-54 m/s, closing from behind. Car 8 does not look behind, because nothing on the exit road gives way. Car 11 brakes at 1.9 m and they touch for about 1 s at about 50 m/s. **This is the serious one**, and the race would have shown it. It is a contract gap: section 3 merged the line without a give-way.

**2. Release into a car pulling out (P5, P6 cars 6 and 7, s 3930).** Car 7 is released while car 6 is pulling out of the next bay upstream. The gate looks only within 2.5 m of the fast lane, and car 6 is at t 17.9, so the gate does not see it. Car 6 then ignores car 7 while it is still parked (Amendment 1 item 3). The two meet at t about 15-16, 5-8 m/s. Amendment 1 item 3 contributes, and the gate's band is the gap.

**3. Speeding (P5, P6).** 16.6-16.9 m/s against the 16.667 limit, for up to about 0.3 s. The target is 15.5 m/s when this happens, so the absolute cap of Amendment 1 item 4 is in force. Throttle is 0.6-0.74 in first gear while re-accelerating from following, gaining about 8 m/s^2, and the Controller overshoots by about 1.2 m/s. **So Amendment 1's reading ("the profile's cap is not an absolute cap") did not explain the speeding.**

## What is working

Entry, lane driving, box stop, service, stint reset, release, exit and DNF work solo and across all four specs, and 12 cars all complete their stops in traffic. Pit loss is 61-61.5 s against the 45-80 s band (real GT3 sprints are about 60-70 s).

## Recommended next step (needs the user)

One more amendment with exactly three changes, then all of P1-P7 once and then the races:
1. **Exit give-way:** on the exit road the car holds its side while a car on the racing line is within a time gap behind, like REJOIN's gate T, and merges only when clear.
2. **Release gate:** it covers the lane and the bays, for moving cars.
3. **Limiter:** a hard throttle cut at the cap, as a real pit limiter, on top of the speed target.

This needs a new failure allowance from the user, since the stop rule's single amendment is spent.

Workspace on 8875a8f (test-only diagnostics added since): 790 passed, 0 failed, 158 ignored. No golden re-frozen.
