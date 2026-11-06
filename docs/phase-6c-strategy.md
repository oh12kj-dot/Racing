# Phase 6C — Strategy: Design Contract (Opus, 2026-11-06)

ADR-0016. Replaces the outline in `phase-6-tyres-fuel.md` section 9. Results: `phase-6c-results.md`.

The user's words: "推奨案で進めて", relayed by the session that started this one, which read it as Phase 6C, and told the user that reading.

**Who wrote this.** The session that will implement it, on Opus. It is not an independent design. Section 9 requires one independent Opus audit.

## 1. Objective

Each car has a strategist that chooses when to box inside the window and how hard to run, from what a real pit wall can see. The race's stops stop being a uniform draw. Position changes through stops come from undercuts, covers and traffic, and they can fail.

**Non-goals.** Wiring into the app (`sim-ffi`, `sim-wasm`). Fuel as a strategic variable: run 5's lowest fuel is 34.9 kg, and the stop refuels 0, so nothing makes fuel bind. Compound choice (one compound), team-mates, driver swaps, safety cars, weather, more than one stop. The rest of 6B's Open items, the deep low-speed slide, overtaking v2.

## 2. Evidence the design rests on

**Sourced rules.** GT World Challenge's 60-minute races have one mandatory stop. The window opens 25 minutes after the start (Europe), and it runs 25:00 to 34:59.99 in the Asia regulations. Our rules, 1500-2100 s, are the same.

**Sourced behaviour, one team principal's statement only.** In GT World Challenge America the window is small, and teams generally pit once it opens. The stops happen under green, so in-laps and out-laps matter. I found no measured distribution of stop laps or undercut success in GT racing. **Every behavioural band below is therefore an estimate, not a sourced rate, and is labelled so.**

**Measured here, not sourced: four exploration races (seeds `0x6C0E_0001..4`, e631065, random stop laps, 96 stops, 0 criteria failing).** Lap time relative to the median of the laps before the stop:

| Lap, relative to the stop | -2 | -1 | stop | out-lap | +2 | +3 | +4 | +5 | +6 | +8 | +12 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Median [s] | +0.06 | +0.08 | +53.6 | +8.0 | -0.57 | -1.15 | -1.24 | -1.39 | -1.24 | -1.00 | -0.72 |

So pit loss is about 62 s. A car stopping n laps before an equal rival gains roughly 0.6, 1.7, 3.0, 4.4 s for n = 1, 2, 3, 4, and pays about 0.05 s per lap of tyre age for the rest of the race. **The undercut exists in the physics, it is worth a few seconds, and it is partly paid back. No model change is needed.** Rank changes and stint fade are already emergent.

## 3. Boundaries (CRITICAL invariants)

- `sim-race/src/strategy.rs` is pure: no `World`, no `Vehicle`, no `ControlInput`, like `pit.rs`. Inputs are in types holding only the items below, so truth state cannot reach it by construction.
- **Public timing, per car:** laps completed and the tick of each line crossing, whether it has been seen on the pit lane or has stopped, whether it has retired. Gaps come from crossing ticks. Behind the car, the gap is from the previous lap, since the car behind has not crossed yet.
- **Own readings:** `DashReading`'s `stint_laps`. Own lap times come from the timing.
- **Rules:** `PitRules`. **Team knowledge:** a pit-loss prior of 62 s and a warm-up table from section 2, the same for all (as a team knows from practice), not measured per stop.
- **Output:** `StrategyCall { box_this_lap, pace_mode }`, per car, once per lap at its own line crossing.
  - `box_this_lap` reaches `PitControl`'s existing call path, which keeps the window and the last call as a backstop.
  - `pace_mode` maps to a bias on the driver's existing `pace`, through `Driver::set_pace_bias` (frozen crate, an addition approved here: it only rewrites the model's `pace` from a stored base). The planner's cap and every limit stay. It writes no physics (invariant 1).
- **Randomness on causes:** each car draws a planned lap and an aggression from its own series `strategy:NN`, at start. Nothing is drawn after that, and results are never drawn.
- **Off path:** no strategist: the code path, the RNG series and digests are those of e631065.

## 4. Decisions

At the car's crossing of lap L, if it has not been called:

1. **Plan.** L has reached the car's planned lap (a draw skewed to the window's opening, as section 2's statement says).
2. **Undercut.** The car ahead on the same lap has not stopped, and the gap to it is below `G(n) x aggression`. `G(n)` sums `loss x a_k` over n = 3 laps, where `loss` is the own fade (recent laps against the stint's best) and `a` the warm-up table. The call stores the rival for scoring.
3. **Cover.** The car behind, within `G(n)` a lap ago, has been seen on the pit lane, and this car has not stopped.
4. **Traffic delay.** A plan stop (not 2 or 3) would rejoin within 1.5 s behind a car, by the pit-loss prior and the timing, and at least one more lap fits the window: stay out, at most twice. This is the overcut that exists here: section 2 shows no pace overcut, since fresh tyres are quicker from the second lap.

A box needs the call gate of that lap to fall in the window. Otherwise it waits for the next lap.

**Pace, one mode per lap:**
- **Push:** the lap of a box; the two laps after the stop; closing on a car under 1.0 s with no stop pending; the last three laps with a car within 2 s.
- **Save:** at least 5 laps into a stint, more than 4 s from the car ahead and behind, not in the last three laps.
- **Normal:** otherwise.

## 5. Which of 6B's Open items must close for this to mean anything

Numbers as in `phase-6b-results.md`.

- **Item 4 (the entry's wide runs): stays open.** The strategist doesn't change how a car drives the entry. Clustered stops might raise the count, and the check below sees that.
- **Item 10 (deadlines ignore race state): stays open.** 6C has no safety car, and `Aborted` isn't used.
- **Item 12, the 6-of-6 gate: stays open, the gate unchanged.** T9, T11 and REG already sit at the gate, so a strategy race over it would not say whether strategy caused it. **Enters scope, labelled: each acceptance seed also runs with no strategist (the control), so such a failure can be attributed.** That is a measurement. It relaxes nothing: a failure stays a failure.
- **Item 12, the 180 s margin: enters scope as a measurement only.** The largest time from call to zone is logged and checked (section 7). The deadline doesn't change.
- **Items 7 and 8 of the same list (the return after a bypass, a car alongside on the exit road):** stay open. Item 11 (rows never seen nonzero) stays open.

## 6. Order of work

1. This contract, ADR, code and unit tests, committed.
2. Exploration on `0x6C0E_xxxx` only. Constants may change there, and each change is listed in the results.
3. **Freeze:** section 7's numbers are completed in section 10 and committed before any acceptance seed runs. Nothing is tuned afterwards.
4. Acceptance on `0x6C0A_xxxx`, which no earlier run has used.

## 7. Acceptance (the bands are completed in section 10 before the first acceptance run)

**Runs.** Twelve 60-minute races on new seeds, six each of the R2 field and the mixed field, with the strategist; the same twelve with none (control); one strategy race rerun for digest equality; half-field pairs (section 7.4).

**7.1 Must hold, per race, same thresholds as 6B's run 5.** Criteria 1, 11, 12, 2, 3, 6, 13, 14, 7, 4, 5, the same gates. Pool of 288 strategy stops, the same rates: ServedOffMark <= 13, Unserved <= 2, UnsafeRelease <= 2, pit contact <= 5, forced <= 2. Every car stops once, in the window.

**7.2 Must hold, once.**
- Off path: T1 with no strategist at 126000 ticks has digest `0x98adbba4c873d670`, e631065's. C8 on R2 as before.
- The rerun's digest is equal.
- Workspace, 6B's fixtures, perf against the gate of 1.10.
- Largest time from call to zone is at most 120 s (margin of 60 against the deadline).

**7.3 Fixtures.**
- **F-U, the undercut in the physics.** Two equal cars, gaps of 1, 2, 4, 8 s, stops 3 laps apart. Net gain against stopping on the same lap is in the band, and the order is decided by the gap: 1 s changes it, 8 s doesn't.
- **F-P, the pace modes.** Solo, Push, Normal, Save: lap time ordered, differences in the band, Save wears less than Normal.
- **Unit tests** for each decision, including what must not fire: stopped rival, other lap, retired car, outside the window, no gap known, and a false-truth test showing the output depends only on the input types.

**7.4 Behaviour, pool, with bands (estimates).**
- Stop distribution: spread and skew.
- Undercut attempts: count, and success neither never nor always.
- Rank changes through the stops against control.
- Pace-mode shares.
- **Does it pay:** half-field races, odd cars with the strategist and even cars with random plans, then swapped on the same seed. Strategy cars finish ahead of their own control on average, by an amount in the band. Not paying is a failure of 6C, not a result to explain away.

**7.5 No worse than control.** Pooled over twelve pairs: contacts past the start phase, 1b episodes, wheel points beyond the limits, within the band of the control.

## 8. Stop rule

As before. Failure 1 gets one Opus amendment, preregistered before the rerun. Failure 2 goes to the user. Nothing relaxed without saying so. Results use real GT racing as the judge, incidents and outcomes as probabilities.

## 9. Review

One independent Opus audit after the runs (frozen crate touched, new subsystem): diff, this contract, evidence.

## 10. Frozen numbers

Completed before the first acceptance run.
