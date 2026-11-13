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

So pit loss is about 62 s. A car stopping n laps before an equal rival gains roughly 0.6, 1.7, 3.0, 4.4 s for n = 1, 2, 3, 4, and pays about 0.05 s per lap of tyre age for the rest of the race. **The undercut exists in the physics, it is worth a few seconds, and it is partly paid back. No model change is needed.** Rank changes and stint fade are already emergent. (Written before F-U, section 10.1, which adds a threshold.)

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
2. **Undercut.** The car ahead on the same lap has not stopped, and the gap to it plus 3.0 s (section 10.1) is below `G(n) x aggression`. `G(n)` sums `loss x a_k` over n = 4 laps, where `loss` is the own fade (recent laps against the stint's best) and `a` the warm-up table. The call stores the rival for scoring. It moves the stop forward at most 1-2 laps from the car's plan (a draw).
3. **Cover.** The car behind, within `G(n)` a lap ago, has been seen on the pit lane, and this car has not stopped. Same limit on moving the stop.
4. **Traffic delay.** A plan stop (not 2 or 3) would rejoin within 1.5 s behind a car, by the pit-loss prior and the timing, and at least one more lap fits the window: stay out, at most twice. This is the overcut that exists here: section 2 shows no pace overcut, since fresh tyres are quicker from the second lap.

A box needs the call gate of that lap to fall in the window. Otherwise it waits for the next lap.

**Pace, one mode per lap:**
- **Push:** the lap of a box; the two laps after the stop; on a car under 1.0 s, for 3 laps, then 5 of rest; the last three laps with a car within 2 s.
- **Save:** at least 5 laps into a stint, more than 3 s from the car ahead and behind, not in the last three laps.
- **Normal:** otherwise.

## 5. Which of 6B's Open items must close for this to mean anything

Numbers as in `phase-6b-results.md`.

- **Item 4 (the entry's wide runs): stays open.** The strategist doesn't change how a car drives the entry. Clustered stops might raise the count, and the check below sees that.
- **Item 10 (deadlines ignore race state): stays open.** 6C has no safety car, and `Aborted` isn't used.
- **Item 12, the 6-of-6 gate: stays open, the gate unchanged.** T9, T11 and REG already sit at the gate, so a strategy race over it would not say whether strategy caused it. **Enters scope, labelled: each acceptance seed also runs with no strategist (the control), so such a failure can be attributed.** That is a measurement. Section 10.2 then found the gate failing in controls, and it is a comparison for 6C.
- **Item 12, the 180 s margin: enters scope as a measurement only.** The largest time from call to zone is logged and checked (section 7). The deadline doesn't change.
- **Items 7 and 8 of the same list (the return after a bypass, a car alongside on the exit road):** stay open. Item 11 (rows never seen nonzero) stays open.

## 6. Order of work

1. This contract, ADR, code and unit tests, committed.
2. Exploration on `0x6C0E_xxxx` only. Constants may change there, and each change is listed in the results.
3. **Freeze:** section 7's numbers are completed in section 10 and committed before any acceptance seed runs. Nothing is tuned afterwards.
4. Acceptance on `0x6C0A_xxxx`, which no earlier run has used.

## 7. Acceptance (the bands are completed in section 10 before the first acceptance run)

**Runs.** Twelve 60-minute races on new seeds, six each of the R2 field and the mixed field, with the strategist; the same twelve with none (control); one strategy race rerun for digest equality; half-field pairs (section 7.4).

**7.1 Must hold, per race, same thresholds as 6B's run 5.** Criteria 1, 2, 3, 6, 13, 14, 7, 5, the same gates. **Criteria 4, 11, 12 become a comparison with the control: a relaxation made before the runs, section 10.2.** Pool of 288 strategy stops, the same rates: ServedOffMark <= 13, Unserved <= 2, UnsafeRelease <= 2, pit contact <= 5, forced <= 2. Every car stops once, in the window.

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

**Replaced 2026-11-07 by `CLAUDE.md` section 4 (the user's instruction: "修正はいちいち私に聞かなくていいです。ルールをなおしてください").** After any failed check: stop the run, get evidence for the cause, Opus decides the next fix, preregistered before the rerun. After two failures in one contract, Opus reviews the design as a whole first. Fixes reaching frozen crates or outside the scope go through the Opus gate. **Relaxing a criterion, or accepting with a failed row left, still goes to the user.** Results use real GT racing as the judge, incidents and outcomes as probabilities.

## 9. Review

One independent Opus audit after the runs (frozen crate touched, new subsystem): diff, this contract, evidence.

## 10. Frozen numbers (before any acceptance seed ran)

### 10.1 What exploration found

Seeds `0x6C0E_xxxx`, 20 races and 2 reruns, constants changed between batches. **All numbers here are measured, not sourced.**

**The first version failed.** With the undercut as section 4 first wrote it, 20 of 24 cars boxed on the window's first lap, 0 of 69 undercuts worked, pit contact failed criterion 14 in 1 race, rear-end contact criterion 2 in 1. Changes after it:

| Change | Why |
|---|---|
| An undercut or a cover moves a stop at most 1-2 laps (a draw) | Stops the whole train boxing together |
| An undercut needs `gap + 3.0 s < gain`, over 4 laps | See below |
| Attack push: 3 laps, then 5 of rest | Push was 48 % of all laps |
| Plan weights 0.22, 0.20, 0.18, 0.15, 0.12, 0.08, 0.05; Save gap 3 s | Spread, and Save nearly never happened |

**The undercut has a threshold.** Two equal cars: a 1.35 s gap flips at 4 laps apart, 1.53 s at 5, 2.57 s at 6; below that the attacker ends about 1 s behind, and above it about 4 s ahead. The rival rejoins from the road before its out-lap's loss is taken, and **nothing passes on track: overtaking v2 is out of scope, and after the stops the order almost never changes (mean |rank change| from 2220 s to the finish, 0.00-0.08).** So the undercut is sharper here than in real racing, where a car on warm tyres could pass one on cold tyres on the out-lap. **The only source of position change in a race is the stops. Labelled as a limit of the result.**

**Pace.** F-P: Push -0.35 s/lap, wear +3.9 %. Save +0.35 s/lap, wear -5.0 %.

### 10.2 A finding that changes 7.1: controls fail too

**Six of the twelve races of the last batch failed criteria 4, 11 or 12, and the arm with no strategist failed in 3 of its 4** (seeds 21, 22, 24), on 6B's final code path. The rerun of seed 1 and of seed 22 gives equal digests (`0xb77f369409edcb74`, `0x74fce6f8f2baaab0`), so this isn't a change in the code. Over all eight control races so far it is 3 of 8. 6B's 17 races of run 5 had none, **so 6B's acceptance measured a rate that is too good.**

What they show: excursions of up to 54 s and 45 m, at about 1700-1870 s. Some start from a side contact where a car from the pit merges (s 1060-1100, the area of T8). Others follow a blue-flag move (flags 12-105 in those races, against 0-36 otherwise), once stops have spread the field to nearly a lap. **Not diagnosed further: it is out of 6C's scope and has its own Open item in the results.** No car retired in any of them.

**What this does to the acceptance, labelled as a relaxation, made before the runs:** criteria 4, 11, 12 can't be per-race gates for 6C, because no strategist passes them when the control doesn't. They become a comparison with the control (10.4). **The gates themselves don't change, every race's verdict is still reported, and a strategy race failing them still counts as failing them.** All other criteria stay per-race gates.

### 10.3 Must hold

- **Per race, unchanged gates:** criteria 1, 2, 3, 5, 6, 7, 13, 14.
- **Pool of 288 strategy stops:** ServedOffMark <= 13, Unserved <= 2, UnsafeRelease <= 2, pit contact <= 5, forced <= 2. Every car stops once, in the window. The rates are 6B's.
- **Once:** T1, no strategist, 126000 ticks, digest `0x98adbba4c873d670`. R2 no strategist against the pits-off reference, equal up to its first call. Rerun of `0x6C0A_0001` with strategy, digest equal. Workspace, 6B's fixtures. Perf: strategy against none on R2, ratio <= 1.10.
- **Largest time from call to zone <= 120 s.** Exploration: 21.2 s.
- **Fixtures:** F-P, lap difference 0.2-1.5 s each way and Save wears less. F-U, as `F_U_CASES`, and open-road gain over 3 laps 1.5-5.0 s.

### 10.4 No worse than control, twelve pairs

Each is a pool comparison of strategy against control on the same seeds.

| Row | Limit |
|---|---|
| Races failing any of criteria 4, 11, 12 | strategy <= control + 2 |
| 1b episodes, total | strategy <= control x 1.25 + 6 |
| Episodes with a peak > 8 m, total | strategy <= control + 3 |
| Contact runs after tick 1000, total | strategy <= control x 1.5 + 5 |

### 10.5 Behaviour, pool (estimates, not sourced rates, against one team principal's statement and the physics measured here)

| Row | Band | Exploration, 4 races |
|---|---|---|
| Stops on a race's first two stop laps | 40-90 % | 62-79 % |
| Largest share on one lap | <= 70 % | 46-54 % |
| Distinct stop laps, each race | >= 3 | 5-6 |
| Undercut attempts | >= 30 in 12 races | 36 in 4 |
| Undercuts that worked | 5-60 % | 17 % |
| Mean |rank change| before window to finish | 0.5-4.0 | 0.92-2.00 (control 1.08-2.83) |
| Push share of laps | <= 45 % | 32 % |
| Normal share | >= 40 % | 64 % |
| Save share | >= 1 % | 4 % |
| **Does it pay:** places gained, strategy against the same car's control in half-field pairs, mean | +0.2 to +3.0 | +0.63 (n 48, sd 2.70) |

**Runs:** strategy and control on `0x6C0A_0001..6` (R2 field) and `0x6C0A_0007..C` (mixed). Half-field pairs (odd, even) on `0x6C0A_0001..3` and `0x6C0A_0007..9`: 144 car comparisons.

**Failing any row of 10.3 to 10.5 is a failure for the stop rule.** The bands were chosen after seeing the exploration numbers on other seeds. So they say whether the acceptance seeds behave like the exploration, not whether the behaviour is realistic in itself: there is no sourced rate for that.

## 11. Second acceptance, frozen before its seeds (Opus, 2026-11-07)

The first acceptance failed (`phase-6c-results.md`). **This section replaces 10.3 to 10.5 for the second one.** The user's words: "譲りを直して再実行".

### 11.1 What has changed since

- **The Hold's cap ends at 30 s** (`phase-6c-hold-bound.md`, e389ae2). Race `0x6C0A_0007` odd now finishes, 24 cars classified, 39 laps each.
- **`first_window_lap` counts the grid crossing** (c733a22). No plan merges now, so a stop plan's first lap holds 22 %.
- **Off path, proven by digests:** all 17 races of 6B's set (R1, R2, mixed, T1-T12, REG, T1 rerun) have digests equal to run 5's on c733a22. **The 6B baselines did not move. Nothing is re-frozen.** An earlier run (e389ae2) had moved them only because a telemetry counter was in the hashed struct's text; the counter left the struct.

### 11.2 The relaxation, narrowed

The first acceptance made criteria 4, 11, 12 a comparison with the control, because 3 of 8 controls had failed them. After the Hold's fix, exploration on 12 new races (4 controls, 4 strategy, 4 half-field):

| Criterion | Races failing, before the fix | After it |
|---|---|---|
| 11, 12 | 4 of 12 | **0 of 12** |
| 4 | 4 of 12 | 3 of 12: 2 strategy, 1 control |

**So 11 and 12 go back to per-race gates, in every arm. Nothing is relaxed there.**

**Criterion 4 keeps its comparison, and this is still a relaxation.** It is zero tolerance on any contact or wheel out of limits around a flagged car. What fails it now is small: depth 0.002-0.041 m contacts (s 1068, s 1717-1730), one car 0.91 m beyond the limit, with no retirement and no long excursion, and the control has it too. There is no defect of the Hold's kind behind it, and a per-race zero would fail about 97 % of twelve-race sets at that rate. **Each race's verdict stays reported, and the user decides the row at acceptance (`CLAUDE.md` section 4: relaxing a criterion, or accepting with a failed row, is theirs).** Until then it isn't accepted as passed.

**Failure rate, stated honestly against 6B:** 6B's run 5 had 0 of 17 failing any of 4, 11, 12. Before the Hold's fix, controls failed 4 of 20. After it, on one small sample, 1 of 4 controls fail criterion 4, and none fail 11 or 12. 6B's T races end at 35 min and may miss some of this.

### 11.3 Must hold

**Per race, in every strategy arm, all-field and half-field alike:** criteria 1, 2, 3, 5, 6, 7, 11, 12, 13, 14, unchanged gates. **Half-field races are in the pool from the start.**

**Pool of the 12 all-field races, 288 stops:** ServedOffMark <= 13, Unserved <= 2, UnsafeRelease <= 2, pit contact <= 5, forced <= 2; 288 ended stops.

**Once:** workspace; 6B's fixtures; F-P, F-U, F-H. T1 no strategist, 126000 ticks, digest `0x98adbba4c873d670`. R2 hashes equal to run 5's. Rerun digest equal. Perf <= 1.10. Largest time from call to zone <= 120 s.

### 11.4 Compared with the control, twelve pairs

| Row | Limit |
|---|---|
| Races failing criterion 4 | strategy <= control + 2 (**the relaxation of 11.2**) |
| 1b episodes, total | strategy <= control x 1.25 + 6 |
| Episodes with a peak > 8 m, total | strategy <= control + 3 |
| Contact runs after tick 1000, total, each run once | strategy <= control x 1.5 + 5 |

### 11.5 Behaviour, pool (estimates, not sourced rates)

| Row | Band | Exploration, 4 races |
|---|---|---|
| Stops on a race's first two stop laps | 30-85 % | 43-61 % |
| Largest share on one lap | <= 60 % | 30-46 % |
| Distinct stop laps, each race | >= 4 | 5-6 |
| Undercut attempts | >= 30 | 34 in 4 |
| Undercuts that worked | 5-70 % | 35 % |
| Mean |rank change| | 0.5-4.0 | 1.00-3.00 (control 1.42-1.67) |
| Push share | <= 45 % | 31.5 % |
| Normal share | >= 40 % | 64.2 % |
| Save share | >= 1 % | 4.3 % |

**Does it pay, made stricter.** The first version's floor could not tell paying from zero. Now, on 12 half-field pairs, each seed's mean is one observation: **the mean of the seed means is in +0.2 to +3.0, and exceeds 2 standard errors of those means.** Exploration, 4 seeds: mean 0.50. A failure here means the strategist isn't shown to pay, and is a failure.

### 11.6 Runs

Seeds `0x6C0A_0011..16` (R2 field), `0x6C0A_0017..1C` (mixed), used by no earlier run. With strategy, control, and odd and even on all twelve; one rerun.

**Constants frozen:** those of `StrategyConfig::race_default` and the pace biases at c733a22. No constant changed after 10.1.

## 12. Third acceptance, frozen before its seeds (Opus, 2026-11-07)

**The second acceptance failed under section 11's frozen numbers and stays recorded as failed:** criterion 2 once (race 4 all), criterion 4's comparison (strategy 3, control 0), does it pay (+0.382, se 0.256). This section replaces 11.3 to 11.6 for the third.

### 12.1 Fixes, after the design review the stop rule requires (Opus, after two failures)

| Fix | Commit | Evidence |
|---|---|---|
| A strategist doesn't push below 75 C | 69e707b | Merge contacts came only from strategy cars (7 races, 0 in control): out-lap Push on cold tyres. Rerun of the 7 races with the rule: 2, depths 0.004-0.013 m. The review's proposed fix in `give_way_now` was refuted by its own falsifier (the merging car was 5 m off its target) and not made |
| Past its window a Hold's offset narrows to fit the limits | 6492f3b | `phase-6c-hold-bound.md` section 8; F-W fails without it |
| A plan past the last call boxes on the last lap that fits | 40aa46e | 16 of 288 cars reached the backstop |

**6B's set after all three:** all 17 digests equal to run 5 (c733a22 + these), 0 criteria failing. The baselines did not move.

**Exploration after them** (`0x6C0E_0041..44`, 12 races): 11 of 12 pass every criterion; 1 control fails criterion 4. Push 24 %, undercuts worked 11 of 33.

### 12.2 The user's decisions on two criteria, both relaxations

The user's choices, as put to them: "率で判定" and "基準を下げる". **Both thresholds were chosen after seeing results, so they count only on these new seeds, frozen here before they run.** The second acceptance stays failed under its own numbers.

- **Criterion 4 becomes a rate (relaxed).** Races failing it are at most control + 2 on the 12 pairs, **and** at most 25 % across all 36 strategy-arm races. Every race's verdict is still reported. The rate does not resolve the second acceptance's 3 against 0, which the driver fixes are meant to.
- **Does it pay: "small edge, not shown" (relaxed).** The mean of the 12 seed means is at least +0.2, and that mean minus 2 standard errors is at least -0.2. **Passing it does not show the strategist is faster.** It shows the strategist is not worse beyond the test's power, with a small positive estimate.

### 12.3 Must hold

- Per race, every strategy arm: criteria 1, 2, 3, 5, 6, 7, 11, 12, 13, 14.
- Pool of 288 stops: as 11.3.
- Once: workspace, 6B's fixtures, F-P, F-U, F-H. T1 digest `0x98adbba4c873d670`, R2 hashes equal to run 5's, rerun digest, perf <= 1.10, call to zone <= 120 s.
- **New row, an estimate:** races with a contact at the pit merge (s 1040-1110, after the first call) are at most 3 of the 36 strategy-arm races.
- **New row:** no strategy car reaches the backstop (every strategy car has a box decision).

### 12.4 Against the control, and behaviour

As 11.4 except criterion 4 (12.2), and as 11.5 except does it pay (12.2). The bands stay; the latest exploration lies inside them (first two stop laps 37-79 %, largest one-lap share 52 %, at least 4 distinct stop laps, Push 24 %).

### 12.5 Runs

Seeds `0x6C0A_0021..26` (R2 field) and `0x6C0A_0027..2C` (mixed), used by no earlier run. Strategy, control, odd and even on all twelve; one rerun. Dir `pb2-accept-6c3`, evidence `docs/evidence/phase-6c/run3/`. Constants as at 40aa46e.

## 13. Fourth acceptance, frozen before its seeds (Opus, 2026-11-08)

**The second and third acceptances stay failed under their own numbers.** No code changed since the third (40aa46e); after it the design review found no strategist defect, and a replay showed each car in the contacts seeing the other (`phase-6c-results.md`).

### 13.1 The user's change of criteria, a relaxation chosen after seeing results

The user's words: "率で判定する". As proposed:

1. **Criteria 2, 11, 12 become a rate.** A race fails it on criterion 2, criterion 12, or more than 6 excursion episodes outside the pit entry. All-field strategy races failing: at most control + 1 on the 12 pairs, **and** at most 4 of the 36 strategy-arm races. Each race's verdict is still reported. **These stay zero:** Beached cars, any episode over 60 s, any episode open at the finish, and criterion 1. Criteria 3, 5, 6, 7, 13, 14 stay per-race gates.
2. **Pit-entry excursions (s 3660-3830) have their own row, with frozen limits (the user asked that it be limited):** per race at most 7, mean at most 4.0 per race, each at most 7.0 s.
   - **The evidence, 148 races:** per race 0-7 (6B's run-7 set 2-6; exploration 21-44 0-6; acceptance 2 0-5; acceptance 3 0-7, one race). Means 3.5, 3.1, 2.3, 3.5. Longest 6.1 s.
   - **So the per-race limit is the most seen, and the duration limit sits above the longest.** I first proposed 6 s, which the evidence (6.1 s) already exceeds. The limits keep the entry's wide runs visible without letting them grow.
3. **Contacts are counted as incidents:** lines within 10 s and 100 m are one. Strategy is at most control x 1.5 + 3.
4. **Pit-merge contact races:** the strategy share is at most the control share + 10 points.
5. **The rejoin after a stop goes into 6B's Open list.** It looks systematic, not random.

### 13.2 Unchanged

Everything else of 12.2-12.4 (criterion 4's rate; does it pay, "small edge, not shown"; the pool of 288 stops; the once-only checks; behaviour bands; the backstop row).

### 13.3 Runs

Seeds `0x6C0A_0031..36` (R2 field) and `0x6C0A_0037..3C` (mixed), used by no earlier run. Same arms as 12.5. Dir `pb2-accept-6c4`, evidence `docs/evidence/phase-6c/run4/`. Code 40aa46e plus read-only trace lines. After it passes: the independent Opus audit, the Hold fixes included.

## 14. Fifth acceptance, frozen before its seeds (Opus, 2026-11-08)

**The fourth acceptance failed one row under its own numbers and stays recorded so:** does it pay, "small edge, not shown", +0.181 places (se 0.143), against at least +0.2. Every other row passed. The independent audit of 65a9005 is APPROVED WITH NOTES, and it found two defects. They are fixed here, and the acceptance runs again. **Neither fix is tuning for "does it pay":** the review after the second failure ruled that out.

| Defect (audit) | Fix |
|---|---|
| The forward draw was always 1: `range_i64` excludes its upper end, so section 4's "1-2 laps (a draw)" never drew 2. Every acceptance so far ran with 1 | `range_i64(1, forward_laps + 1)`; unit test `the_forward_draw_reaches_every_value_from_one_to_the_limit` |
| After the Hold's cap release, a cap that starts again began at `v_sep` | Starts at the car's speed (`phase-6c-hold-bound.md` section 9) |

**Audit notes not changed, labelled.**
- The narrowing doesn't check gate T for a car more than 1 m wholly behind. Avoidance keeps priority over it.
- An edited Amendment test no longer covers T failing at the window's end followed by the late Return.
- `rejoins_in_traffic` doesn't see a lapped car.
- `pit_seen_tick` is never reset.
- The pit-entry limits apply to the strategy arms only.
- Contacts merge only with the previous line.

**Numbers:** those of section 13, unchanged. **Seeds:** `0x6C0A_0041..46` (R2 field) and `0x6C0A_0047..4C` (mixed), used by no earlier run. Dir `pb2-accept-6c5`, evidence `docs/evidence/phase-6c/run5/`.

## 15. Sixth acceptance, frozen before its seeds (Opus, 2026-11-11)

**The fifth acceptance failed under its own numbers and stays recorded so:** one multi-car incident in seed `0x6C0A_0043` failed the zero row (1 Beached), the backstop row, ended stops, criterion 4's comparison, peaks > 8 m and contact incidents. Does it pay passed (+0.201, se 0.158).

**The design review (Opus, by the stop rule) found the earlier reading of that incident wrong, and the cause in the Hold, not the strategist:** `phase-6c-hold-bound.md` sections 10 and 11, code f587e3d.
- The narrowing past the window starts one transition length before the guard, and looks to the end of the window plus the preview.
- The 0.60 and 0.50 drop-behind caps apply only to the passer, or to a car alongside or ahead. A car following behind gets the 0.80 cap.
- New checks F-W2 and F-W3 fail before.
- With both, the replay of `0x6C0A_0043` all has no Beached car, no peak > 8 m and no DNF, and every hard criterion passes. Criterion 4 still fails on shallow grazes, as it did before.

**6B's set on f587e3d** (`docs/evidence/phase-6c/run6/6b-set.txt`): 16 of 17 digests equal to run 5's. **T9 moved** (`0x594e9db183df1ccc` to `0x07935499d972178c`) and passes every criterion. T9 is re-frozen at the new digest, labelled. T1 (`0x98adbba4c873d670`), R1, R2, mixed, REG and the T1 rerun are unchanged. 0 criteria fail in all 18 runs. C8: R2 with pits equals the pits-off R2 through tick 93180, first differing at 93240, after the first call at 92400, as in 6B's run 5.

**Neither change is tuning for "does it pay":** both act on held cars past `s_r`, in every arm.

**Numbers:** those of section 13, unchanged (with 12.2-12.4 as section 13.2 keeps them). This includes the user's two relaxations, labelled there. **Seeds:** `0x6C0A_0051..56` (R2 field) and `0x6C0A_0057..5C` (mixed), used by no earlier run. Same arms as 12.5, one rerun. Dir `pb2-accept-6c6`, evidence `docs/evidence/phase-6c/run6/`.

**Agreed with the user's side, recorded before the run:** if only does it pay fails, no seventh acceptance is started for it. It goes to the user. Once the sixth passes: one independent Opus audit, the Hold changes included.

## 16. Sixth acceptance failed; design review (Opus, 2026-11-11, by the stop rule)

**The sixth acceptance failed under its own numbers and stays recorded so** (`docs/evidence/phase-6c/run6/pool.txt`):
- the zero row: one episode over 60 s (race 8 all, car 15, 64.7 s);
- criteria 2, 11, 12 on the pairs: strategy 2 against control 0 (limit control + 1);
- criterion 4's comparison: 4 against 1;
- peaks > 8 m: 8 against 1;
- contact incidents: 22 against 9;
- does it pay: +0.028 (se 0.222).

Every other row passed, the pool of 288 stops included.

**Where the excess is.** 14 of the 22 strategy incidents are in three races: 4 all (8), 6 all (4) and 8 all (4). Each race's first incident was replayed with a per-tick trace (`run6/replay/`). **All three are the same failure, and none comes from the strategist or the Hold logic as such:**
- *6 all, tick 106767:* car 22 holds left of the line (passer 10 already by). Car 11, not a passer, comes up on the line at 57 m/s, closing 16 m/s. Where the line swings 7 m left, car 22 lags its offset and ends up 1.2 m from the line. Car 11 stays FreeAir at full throttle to contact.
- *4 all, tick 105502:* car 19 holds right, capped at 32 m/s, and its offset converges on a line swinging left. Car 12, not a passer, comes up at 57 m/s. It is FreeAir at 25 m and 2.4 m to the side, and Avoiding only at 16 m: too late.
- *8 all, tick 105546:* car 15 brakes to 24 m/s behind car 14, 4.8 m right of centre. Car 1 comes up at 47 m/s on a line that moves 4 m right before it reaches car 15. Car 1 releases its Avoidance and goes FreeAir at full throttle at 22 m, and brakes at 10 m.

**The defect: the in-path predictor (`PathCtx::relation`, ADR-0011 §2) compares the two cars at the wrong place.**
1. It takes the ego's planned lateral position at the car's *current* station (`ds`), not where the ego will reach it. A car doing 24-41 m/s will be 20-60 m further on by then, and there the line can be 3-7 m elsewhere.
2. Without an offset path, it predicts the ego moving straight from `t_ego` to the planned value over a transition length. So an ego *on* its line is predicted to cut the line's curve and lag it, instead of following it.

So a slower car next to the line ahead counts as clear until 5-15 m before contact. This is the same lag as the fifth acceptance's car 16, now on the follower's side. It acts in every arm, the controls' 9 incidents included. The strategy arms create more slow cars next to the line (out-laps, Hold, Save), so they show it more.

**Fix (frozen crate, Opus gate: APPROVED for preregistration).** This changes one predictor and leaves every law and constant alone.
- *M1, the meeting station:* the ego's planned position is taken at `ds_m = ds + max(v_c, 0) dt`. `dt` is the predictor's existing `ds / max(v_ego - v_c, 1 m/s)`, capped at 2 s. A stopped car is unchanged.
- *M2, the ego follows its plan:* with or without an offset path, the ego is predicted at `t_plan(s_m) + e (1 - ds_m / L_conv(|e|))+`, where `e = t_ego - t_plan(s_ego)`. This is the offset-path form already used. An ego on its line is predicted exactly on it.
- The car's own prediction (`t_c + clamp(t_dot dt, +-1 m)`), the margins, the current-overlap test and the hold hysteresis are unchanged.

**Checks, preregistered before any of them ran.**
1. New unit tests in `interaction.rs`. M1 and M2 each fail before the change:
   - M1: a slower car whose current station is clear of the ego's line, but whose meeting station is on it.
   - M2: an ego on a curving line without an offset path is predicted bitwise on the line.
   - A negative test: a car parallel to the line, clear at the meeting station, is not in path.
2. Replays of the three races: the three first incidents are gone, or the follower is in Following or Avoiding at least 1.0 s earlier than before.
3. The workspace passes. No existing assertion is weakened. A test that pins the old geometry is rewritten to the new predictor only with the reason stated in its doc comment.
4. 6B's set (17 races plus the T1 rerun) passes every criterion. Digests are expected to move (the predictor acts in every race). Every moved digest is re-frozen, labelled, T1 included, with R2's C8 hashes equal up to the first call.
5. A seventh acceptance with section 13's numbers, unchanged, frozen in section 17 before its seeds `0x6C0A_0061..66` (R2 field) and `0x6C0A_0067..6C` (mixed) run.

**Not tuning for "does it pay":** the change acts on every car in every arm. If only does it pay fails, it goes to the user and no further acceptance is started for it.

**Outcome of the checks: the fix is refuted at check 3 and reverted.** Code unchanged from f587e3d. The diff and the fail-before output are in `run6/path-predictor-*`.
- Check 1 held: both new tests failed before and passed after. All 341 sim-driver tests passed without edits.
- **Check 3 failed: two preregistered blue-flag fixtures (`blue_flag_b2_fixtures_v13`).**
  - With M1 and M2, fixture 5 (`blocked_return`) fails: 0 blocked ticks with the passer 30 m or more ahead.
  - With M2 alone, fixture 7 (`two_candidate_passers`) fails: a wheel beyond the limits at tick 2421.
  - A continuous variant of M1 for cars the ego doesn't reach within 2 s failed both.
  - Fixture 11's flag-free digest moves under every variant. That was expected and is not counted.
- **What fixture 5 shows (new evidence).** M1 judges the other car where the ego meets it, but still predicts that car at its *current* `t` (plus at most 1 m). A yielder holding a constant offset from a curving line therefore looks as if it is on the passer's line at the meeting station. The passer then follows it instead of passing.
  - The old predictor's two errors cancel for cars that keep their offset from the line.
  - They add up for a car that lags the line or holds a fixed `t` (the three incidents).
- **The open design question, for the next Opus review:**
  - Which lateral prediction of the *other* car belongs with M1? It must cover both of these:
    - a car keeping its line-relative offset (fixture 5);
    - a car lagging its offset or holding a fixed `t` while the line moves (races 4, 6 and 8 all).
  - Candidates:
    - (a) the line-relative offset blended with the measured `t_dot`;
    - (b) the old station for the other car, with a lateral margin that grows with the closing time.
  - Each must keep fixtures 5 and 7 and the three replays.
- No seventh acceptance is frozen. Acceptance runs so far: **six, all failed.**

## 17. Design review of the whole predictor, and its fix (Opus, 2026-11-11, by the stop rule)

**Why a whole review now.** Six acceptances under the same contract have failed. Every failure past the second came from the same kind of event: one car misjudged where a slower car next to its line would be. Each fix so far was local (the Hold's narrowing, its caps, M1/M2). The refuted M1/M2 shows why local fixes keep failing: the in-path predictor's three parts use *different frames*, and its old errors cancel only for the common case.

| Part | Old predictor | Frame |
|---|---|---|
| Where the cars are compared | the other car's *current* station | station now |
| The ego there | a straight cut from `t_ego` to the plan | absolute `t`, ignores the line's curve |
| The other car there | `t_c + clamp(t_dot dt, +-1 m)` | absolute `t`, clamped |

For a car that keeps its offset from the line (a yielder, fixture 5), comparing at the current station makes the line's movement cancel. For a car that lags its offset or holds a fixed `t` while the line moves (races 4, 6 and 8 all), it doesn't: the ego reaches it 20-100 m further on, where the line has moved 3-7 m. M1/M2 fixed the ego's side only, and broke the cancellation for the yielder.

**Ruling: one model for both cars, in one frame.** Both cars are compared at the meeting station, and both are predicted the same way: *each follows the line, and its deviation from the line extrapolates from its measured rate, bounded.*
- **M1 (kept from section 16):** the meeting distance `ds_m = ds + max(v_c, 0) dt` with `dt = ds / max(v_ego - v_c, 1 m/s)` capped at 2 s.
- **M2 (kept from section 16):** the ego is at `t_plan(s_m) + e (1 - ds_m / L_conv(|e|))+` with `e = t_ego - t_plan(s_ego)`, with or without an offset path.
- **M3 (new): the other car follows the line.** The line `t_L` is the ego's followed racing line, without any offset (`trajectory.t_at`). `D = t_L(s_m) - t_L(s_c)` is how far the line moves between the car's station and the meeting station. The car's deviation rate is `e_dot = t_dot_c - t_L'(s_c) max(v_c, 0)` (central difference over +-1 m). The prediction is
  `t_c' = t_c + clamp(D + e_dot dt, min(D, 0) - 1 m, max(D, 0) + 1 m)`.
  - A car keeping its offset (`e_dot = 0`) is predicted at `t_L(s_m) + offset`: fixture 5's yielder stays clear.
  - A car holding a fixed `t` (`e_dot = -t_L' v_c`) is predicted near `t_c`, at most 1 m beyond it: races 4, 6, 8.
  - A car lagging its offset falls between, from its own measured rate.
  - The bound is the hull of "keeps its offset" and "holds its `t`", widened by the old 1 m. On a straight line (`D = 0`, `t_L' = 0`), or for a stopped car, it equals the old `clamp(t_dot dt, +-1 m)`.
- The margins, the current-overlap test, the hold hysteresis and every caller are unchanged. `predicted_drift` (the lateral-target check in `decision.rs`) is unchanged.

**What was looked at and not chosen.**
- Section 16's (b), a margin growing with the closing time: it widens the test for every car, the yielders included, so fixture 5's passer would follow more often.
- Avoidance entering earlier, or a larger `IN_PATH_MARGIN_M`: these treat the symptom in every arm and change the Hold's tested geometry.
- Fewer slow cars from the strategist: the slow cars are realistic (out-laps, Hold, Save). The defect is in the follower.

**Frozen crate (Opus gate): APPROVED for preregistration.** It changes one predictor's geometry and adds one field (`line_t`) to `PathCtx`. No law, constant or state machine changes.

**Checks, preregistered before any of them ran.**
1. Unit tests in `interaction.rs`. Each of the first three fails before the change:
   - M1: a slower car clear of the line at its station, on it at the meeting station (section 16's test);
   - M2: an ego on a curving line without an offset path is predicted bitwise on it (section 16's test);
   - M3: a car holding a fixed `t` beside a line that swings onto it is in path;
   - negative: a car keeping a 4 m offset from that swinging line (`t_dot` equal to the line's rate) is not in path. This is fixture 5's geometry.
2. Blue-flag fixtures 5 and 7, and the rest of `blue_flag_b2_fixtures_v13`, pass. Fixture 11's flag-free digest may move; that is not counted.
3. The workspace passes. No existing assertion is weakened. A test pinning the old geometry is rewritten only with the reason in its doc comment.
4. Replays of 4, 6 and 8 all: each first incident is gone, or the follower (cars 12, 11, 1) is in Following or Avoiding at least 60 ticks earlier than before (before: 105447, none before contact at 106767, 105514).
5. 6B's set (17 races plus the T1 rerun) passes every criterion. Digests may move. Every moved digest is re-frozen, labelled, with R2's C8 hashes equal up to the first call.
6. The seventh acceptance, section 18, frozen before its seeds run.

**If a check fails,** the run stops, evidence is taken and Opus decides again (CLAUDE.md section 4). **Not tuning for "does it pay":** M3 acts on every car in every arm.

**Outcome of the checks (2026-11-11): checks 1-4 passed, check 5 failed. No seventh acceptance was frozen or run.** Evidence: `docs/evidence/phase-6c/predictor-m3/`.
- Check 1: the M1 and M3 tests fail before (`predictor-m3-fail-before.txt`). The M2 test's fail-before is section 16's. sim-driver: 342 pass.
- Check 2: blue-flag fixtures 5 and 7 and the rest of v13 pass. Fixture 11's flag-free digest is re-frozen to `0xe9f4c37bce5d9ded`, labelled.
- Check 3: the workspace passes after three digest pins are re-frozen, labelled with this section: `blue_flag_transport` (the pre-B1 trace and the straight launch) and `task4_4_inactivity` (b), the 24-car grid. (a) and (c) are single cars and did not move.
- Check 4: in the replays, contact incidents fall from 16 to 1 (4 all 8 to 1, 6 all 4 to 0, 8 all 4 to 0). The three first incidents are gone. 6 all's criteria 11 and 12 now pass (wheel points beyond the limits 18488 to 144). 4 all's criterion 4 still fails.
- **Check 5 failed: 6B's T10 fails criterion 4** on one shallow contact (cars 9 and 18, tick 102919, depth 0.017 m, 7 ticks). The other 17 runs fail no criterion. All 17 digests and T1's moved (`predictor-m3/6b-set.txt`). The T1 rerun equals T1. C8: R2 equals the pits-off R2 through tick 93120, and first differs in the line for 93180, after the first call at 92483.

**What the T10 contact shows (replays with temporary diagnostics, reverted).**
- Car 18 holds 3.6 m right of the line (blue flag, HoldGeometryLimited). The line swings 3.5 m left over 60 m.
- Car 9 comes up on the line at 55 m/s. The section 17 predictor judges car 18 **not in path**, which is right: on the line car 9 would pass 3.5 m clear.
- But Avoidance enters at tick 102842 (gap 26 m) on the **current-overlap** term of `entry_qualifies`: `|t_c - t_ego| = 2.43 m`, inside the half-width sum plus the 0.3 m margin. That term was not changed by section 17.
- Car 9 then brakes in the curve. Steering full left, it lags its line by up to 1.5 m toward car 18, and car 18's offset shrinks by 0.4 m. They graze.
- A first reading was that Avoidance's lateral target steered car 9 toward car 18. It was refuted by evidence: the target is None there, since the minimum transition length does not fit the gap, and the path owners never show Avoidance.

**Open design question for the next Opus review (to be preregistered before any code).** The current-overlap term counts a car 26 m ahead whose intervals overlap now only because of the 0.3 m margin. The consistent predictor already says where the cars will be when they meet. Candidates:
- (a) The current-overlap term counts only for a car the ego is about to reach. For example, the bumper gap is at most the distance covered in the perception delay plus the pedal lag, or the closing time is under a fixed bound.
- (b) The current-overlap term uses no margin (physical overlap only) for cars ahead.

Either acts on the safety bound in `assess` as well as the Avoidance entry, so the Avoidance entry/hold unit tests and fixtures 5/7 are the first checks. Checks 4 and 5 then rerun, then section 18's acceptance.

### 17.1 The current-overlap term (Opus, 2026-11-12, by the stop rule: first failure of section 17)

**Ruling: candidate (a).** The current-overlap term of `PathCtx::relation` stays as the safety net "physical overlap always counts", but only for a car the ego is about to reach. It counts while the bumper gap is at most `T_OVERLAP_NOW (0.5 s) * max(v_ego - v_c, 1 m/s)`. Alongside (gap at most 0) it always counts.
- Why (a) and not (b): within about the perception delay plus the pedal lag (`tau`, about 0.4 s), the ego cannot act on a prediction, so a near overlap must still bound it. Beyond that, section 17's predictor says where the cars meet. (b) removes the 0.3 m margin from close cars as well.
- One term, one place: the Avoidance entry, the Avoidance hold and the safety bound in `assess` all read it through `relation`. No constant other than the new `T_OVERLAP_NOW_S` changes.
- In T10 the car is 21 m (bumper) ahead, closing at 25 m/s: 0.85 s, so it no longer counts. The predictor already judged it clear.

**Checks, preregistered before any of them ran.** As section 17's checks 1-5:
1. A new unit test fails before: T10's geometry (26 m ahead, slower by 25 m/s, inside the reach now and clear where they meet) is not overlapping. The same car 6 m ahead still is. All sim-driver tests pass, `physical_overlap_always_bounds_the_speed` included.
2. Blue-flag fixtures 5 and 7 and v13 pass.
3. The workspace passes (moved digest pins re-frozen, labelled).
4. The three replays: incidents no more than section 17's (1). The three first incidents stay gone.
5. 6B's set passes every criterion, with C8 as before.
Then section 18, the seventh acceptance.

**Outcome of 17.1's checks (2026-11-13).** Evidence: `docs/evidence/phase-6c/predictor-m3/` (`*-17-1*`, `overlap-now-fail-before.txt`, `6a-r2-hairpin-*`).
- Check 1 passed. The new test fails before, and sim-driver passes (343). One test pinned the old geometry: `the_drift_is_clamped_and_the_hold_margin_adds_hysteresis`, for a stopped car 60 m ahead. It now expects `(true, false)`, with the reason in its comment. The hysteresis it tests acts on the predicted relation.
- Check 2 passed. Fixture 11's flag-free digest is re-frozen again, labelled.
- Check 3 passed: the workspace, 860. Re-frozen and labelled: `blue_flag_transport` (straight launch) and `task4_4_inactivity` (b).
- Check 4 passed. The replays have 1 incident in all (4 all 0, 6 all 1, 8 all 0), and the three first incidents stay gone.
- **Check 5 failed: 6A R2 (the pits-off R2 of the set) fails criteria 11, 12 and 4.** T10 now passes, and the other 17 runs fail no criterion. C8 passes.

**What the 6A R2 failure is (replays with temporary diagnostics, reverted).**
- At the hairpin braking zone (s 3150-3285), car 13 brakes hard for car 12 (Avoiding).
- Car 14 comes up at 59 m/s, 60 m behind. Its bound is the expected-behaviour `v_P` (ADR-0012) of car 13, then car 12.
- Car 13 is classed anomalous, so the worst-case `v_S` applies, only at s 3216 (gap 35 m, closing 24 m/s). `v_S` then falls from 33 to 14 m/s faster than car 14 can brake.
- They touch at tick 210165 (0.18 m, excluded window). Car 14 then leaves the track for 17 s, three peaks exceed 8 m, and two later contacts with car 1 are attributable to the blue flag.
- The lateral predictor plays no part. Car 13 is in path by any prediction, 0.2-0.4 m aside.
- Contacts in this zone are frequent in earlier evidence too: more than 100 contact lines at s 3200-3399 across the 6B, rejoin and 6C evidence. **It is a longitudinal chain-braking hazard that predates section 17.** Section 17.1 changed the race's history (every digest moves), and this race now meets it.

**Whole-design review (Opus; second failure under section 17, by the stop rule).**
- The two failures of section 17's check 5 are different, pre-existing mechanisms:
  - T10: an Avoidance entry on the current overlap, which 17.1 fixed;
  - 6A R2: chain braking at the hairpin.
  Neither comes from the redesigned predictor, which removed the sixth acceptance's dominant failure (16 incidents to 1 in its races).
- Every change to a law that acts in every race re-rolls all 18 runs of the 6B set. "Every criterion in every run" is then a gate that rare, pre-existing hazards trip with some probability on each re-roll: T10 one time, 6A R2 the next.
- **No further patch inside 6C's scope is justified by this evidence.** The hairpin chain is a longitudinal (ADR-0012) defect of its own. Fixing it is new work outside the in-path predictor, and it would re-roll the set again.
- **Decision for the user (CLAUDE.md section 4: accepting with a failing row):**
  - (A) Accept the 6B set with the 6A R2 row failing, labelled as the pre-existing hairpin chain, and freeze and run the seventh acceptance on this code.
  - (B) First open a longitudinal workstream for the chain-braking hazard: the anomaly of a car braking for its own lead is detected late. Then rerun the set and continue 6C.
- Recommendation: (B) if the 6B gate stays as it is, since (A) knowingly leaves a reproducible incident type in the field. No seventh acceptance is frozen or run. **Acceptance runs so far: six, all failed.**

## Proposal P1, not applied: zero rows as rates against the control (Opus, 2026-11-13)

**Status: adopted by the user on 2026-11-13, applied from the seventh acceptance on (section 19).** It was written as a proposal: it relaxes a criterion, so it went to the user (`CLAUDE.md` section 4). If approved, it applies only to new seeds (the seventh acceptance, `0x6C0A_0061..6C`), labelled as a relaxation chosen after seeing results. No past verdict is rewritten. Model and output: `docs/evidence/phase-6c/criteria-proposal/`.

### P1.1 The rows

| Row (section 13 numbers) | Now | Proposed | Why |
|---|---|---|---|
| Beached, any episode over 60 s | 0 in 36 strategy-arm races | **At most 2 of 36 strategy-arm races, and all-field races at most control + 1 on the 12 pairs** | A car beached in the gravel, or one that is off for a minute, happens in real GT racing. Seen in 2 of 203 strategy-arm races over six acceptances, and 0 of 72 controls. Each of the two ended a run: acceptance 5 (Hold defect) and acceptance 6 (an over-60 s run, 64.7 s) |
| Strategy cars at the backstop; ended stops = 288 | 0; exactly 288 | **Count only cars running at their stop lap.** For those cars it stays 0 and every stop ended | In acceptance 5 both failed only because the Beached car could not pit. The row is about the stop logic, not the incident |
| Episode open at the finish, not Beached | 0 | **Stays 0** | A car that never comes back and is never classed is an integrity defect. Never seen |
| Criterion 1 (non-finite, Suspect crossings), criteria 5, 7 (collapse, DNF > 3, a DNF not Beached), 3, 6, 13, 14 | Per race | **Stays per race** | Numerical health, collapse (acceptance 1's all-retired race), pit procedure, forbidden states. These should be zero |
| Pool of 288 stops (ServedOffMark, Unserved, UnsafeRelease, pit contact, forced) | 6B's rates | **Unchanged** | Pit safety. 0 in every acceptance |
| Rerun digest, T1 digest, R2 hashes, workspace, fixtures, perf | Once | **Unchanged** | Determinism and correctness |
| Comparison rows (criteria 2/11/12 and 4 on the pairs, peaks > 8 m, contact incidents, pit merge, 1b) | Against the control | **Unchanged** | They are already rates. They caught both real defects (acceptances 5 and 6), see P1.3 |
| Does it pay | Section 12.2 | **Unchanged** | It is not a zero row. By the agreed rule, if only this row fails, the result goes to the user and is not rerun |

### P1.2 Probabilities (model, not exact)

Resampled from the 144 races of acceptances 4-6. Four races overwritten by later replays were restored from the as-run evidence. The model is in the evidence folder. It draws 36 strategy-arm races and 12 controls. "Correct code" means the strategy arms draw from the same races as the control. "Bad code" means each strategy race carries the incidents of two races (twice the incident rate, with the same clustering; the pit-entry wide runs are not doubled). The rows are those of section 13 except does it pay, the pit pool and the once-only rows. The pooled races include the defective codes of acceptances 5 and 6, so the rates are on the high side.

| | Now | Proposed |
|---|---|---|
| Correct code passes every modelled row | **42 %** | **65 %** |
| The zero row alone, correct code | 60 % | 98 % |
| Bad code (2x every incident) passes, so it is missed | 4.7 % | 8.6 % |
| Bad code only in Beached / over 60 s (2x), missed | 26 % | 60 % |

- **What is lost:** at about 1 % per race, 48 races cannot tell 1x from 2x for Beached cars alone. Today's zero row catches that 2x 74 % of the time, but it also fails correct code 40 % of the time. The other rows still catch a general 2x at 91 %.
- **Does it pay** passes about half the time at the edge the five acceptances measured (mean +0.21, se about 0.18). With it, correct code passes everything about 21 % now and about 32 % proposed. This agrees with the review's 16-33 %. A failure of that row alone goes to the user, so it does not by itself cause a rerun.
- **What still dominates after the change:** the comparison rows each fail correct code 8-13 % of the time (pit merge 9 %, criterion 4 on the pairs 8 %, peaks 13 %, contact incidents 12 %). Making them pass more often would mean more control races (more power) or one incident counted once across rows. Neither is proposed here.

### P1.3 The six acceptances judged again (reference only; the recorded verdicts stand)

| Acceptance | Recorded | Proposed rows |
|---|---|---|
| 1 | Failed: race 7 odd, all 24 retired | **Fails** (collapse stays zero) |
| 2, 3 | Failed under their own older numbers | No Beached or over-60 s event. The change does not touch them; under section 13 they would already pass its rate rows (results, after the third) |
| 4 | Failed does it pay only | Unchanged: does it pay only |
| 5 | Failed: zero row, backstop, ended stops, criterion 4 pairs, peaks, contact incidents | **Still fails:** criterion 4 pairs, peaks, contact incidents. The Hold defect is still caught |
| 6 | Failed: zero row, criteria 2/11/12 pairs, criterion 4 pairs, peaks, contact incidents, does it pay | **Still fails:** criteria 2/11/12 pairs, criterion 4 pairs, peaks, contact incidents. The predictor defect is still caught |

**So the proposal would have changed no verdict of the six.** It removes a row that fails correct code about 40 % of the time and catches nothing the comparison rows did not already catch.

### P1.4 Related, not part of this proposal

6B's set (check 5 before an acceptance) is zero per race over 17 runs. After a change that moves every digest, 2 of 34 such runs failed (T10, then 6A R2): about 35-50 % to pass the whole set on each re-roll. That is the decision already put to the user, (A) or (B) at the end of section 17.1.

## 18. A lead seen braking keeps braking (Opus, 2026-11-13; the user chose (B))

**The user's decisions (2026-11-13), relayed by the parent session:** (B), fix the hairpin chain braking first; and proposal P1 adopted from the seventh acceptance on (section 19). The fix touches `crates/sim-driver/**` (frozen): the Opus gate below.

**Evidence first (`docs/evidence/phase-6c/chain-braking/`).** A diagnostic replay of 6A R2 (digest equal, `0xd37aba53f4cad1be`) printed car 14's view of cars 13 and 12 over s 3060-3190 of the incident lap.
- **The first hypothesis is refuted:** "the lead's own lead is outside the ego's path, so its braking is not seen through the lead". Car 12 is in car 14's path at every sample (`rel (true, false)`). A chain bound through car 13 (gap less car 13's length and `d_pred`) is only about 1 m/s below the bound on car 13. Not made.
- **What the replay shows instead:** car 12 brakes from 49.8 to 22.5 m/s at about 15 m/s², 80-120 m ahead, from s 3066 on. Car 14's expected bound `v_P` against it is `+inf` until s 3126, and then still above car 14's speed until car 12 is flagged anomalous at s 3181. That drops `v_safe` from 54.5 to 42.6 m/s, 16 m/s below car 14's speed, which car 14 can't brake away. The contact follows.
- **Cause, from the code:** in `lead_trajectory` (Normal mode) the predicted lead is `min(p_c min_W v_ref, v_acc)`, with `v_acc` *accelerating* from the lead's current speed. A lead seen braking is predicted to stop braking at once. Its braking is earlier than the profile's, not harder, so the anomaly test (more than 3 m/s² above the profile's deceleration, or below 0.85 of the window's lowest speed) sees it late.

**Ruling (Opus, frozen-crate gate): APPROVED.** One change, in the expected-behaviour model only:
- `LeadModel` keeps a 0.1 s mean of each car's observed deceleration (`decel`).
- In `LeadMode::Normal`, the predicted lead keeps that deceleration for `T_KEEP_BRAKING_S` = 1.0 s (the 1 s of early braking the window `T_EARLY` already allows). Its speed is then at most `v_c - decel t`, and it accelerates again only from the speed it has braked to.
- A lead not braking (`decel <= 0`) gives bitwise the trajectory of before. `Mirror` (the engagement pair) is unchanged. Nothing writes a vehicle state, no random number. CRITICAL 1, 5 and 8 hold.
- Why not a lower anomaly threshold: it would switch more cars to the worst case `v_S`, which is the hard drop that hit car 14. Braking persistence lowers `v_P` smoothly and early.

**Checks, fixed before each ran** (this text was written after them; the order and the pass conditions are the ones used):
1. A unit test fails before and passes after: `a_lead_seen_braking_is_expected_to_keep_braking` (bound 52.88 behind both the braking and the steady lead before; lower behind the braking one after). sim-driver passes.
2. The workspace (`tools/test-fast.py`). Digest pins may move and are re-frozen with labels; fixtures 5 and 7 must pass.
3. 6B's set of 18, once (jobs 16, AUTO 16): every criterion in every run. 6A R2 must pass criteria 4, 11 and 12. **C8 is not rerun** (decided before the set ran). C8 checks that the pit code leaves a race unchanged until the first call, and this change does not touch the pit code. Rerunning it would cost two more races.
Then section 19, the seventh acceptance. The scene replays of section 17 are not rerun: this law changes every race, so the acceptance itself is the test (the user's "必要最小限").

**Outcome (2026-11-13).** Evidence: `docs/evidence/phase-6c/chain-braking/`.
- Check 1 passed. The test fails before (52.88 m/s behind both leads) and passes after.
- Check 2 passed. `test-fast` shows 869 passed, and the only failures were two digest pins: fixture 11's flag-free trace (`0x4d70def2058579f5` to `0x30dc34577f8f774c`) and `task4_4_inactivity` (b) (`0xc6ef_99e0_8761_2a21` to `0xfcb6_734f_1c37_b17f`). Both are re-frozen with labels, and their tests pass. Fixtures 5 and 7 pass.
- Check 3 passed: all 18 runs of 6B's set pass every criterion, 6A R2 included (episodes 0, Beached 0, criterion 4 passes). The set took 1055 s (jobs 16, AUTO 16). Every digest moved, as expected for a law that acts in every race. The new T1 digest is `0x9b66fb78d738444a`, and the T1 rerun is equal.
- The pool code carries P1 (section 19). `pb2_6c_interim_backtest` on the recorded runs 4-6 passes: the interim check gives exactly the pool's FAIL rows among the judged rows.

## 19. Seventh acceptance, frozen before its seeds (Opus, 2026-11-13)

**The sixth acceptance stays failed under its own numbers.** Code: section 17, 17.1 and 18, at the commit of this section.

**Numbers:** those of section 13 (with 12.2-12.4 as 13.2 keeps them), **with proposal P1 applied (the user's decision of 2026-11-13; a relaxation chosen after seeing results, labelled; it applies from these seeds on and changes no earlier verdict):**
- "Beached, episodes over 60 s or open (zero)" is replaced by three rows:
  - episodes open at the finish, not Beached: 0;
  - races with a Beached car or an episode over 60 s: at most 2 of the 36 strategy-arm races;
  - the same on the pairs: all-field at most control + 1.
- The backstop row and "ended stops" count only cars running at their stop: a strategy car retired without a box decision is left out of both.
- Every other row is unchanged.

**Interim stop (preregistered).** The 49 races run through `FAILFAST=1 tools/accept-6c.sh <out> <jobs>` at commit `<commit>`: `1,again`, then seeds 1-12 with arms `all`, `odd`, `even`, then the 12 control races. After every finished race, `pb2_6c_failfast` evaluates the pool rows on the races finished since `<out>/started`. When the finished races decide a pool row as FAIL whatever the remaining races give (the rows and bounds of `c6_certain_fails`, docs/sim-speedup.md section 10), the launcher writes `<out>/FAILFAST`, starts no further race, lets the running races finish, and the pool and perf row are not run. The verdict is then "not accepted"; the result document names the row, the race after which it was decided, and the races not run. Otherwise all 49 races, the pool and the perf row run as written. The race set, seeds, lengths, criteria and thresholds are unchanged. Diagnosis after a stop replays the failing race; missing races are run on demand when a stop-rule comparison needs them.
- `<commit>` is the commit of this section, `<out>` is `target/run6c7`, jobs 16, `AUTO=16`. `c6_certain_fails` carries the P1 rows; `pb2_6c_interim_backtest` on runs 4-6 shows it gives exactly the pool's FAIL rows among the judged ones.

**Perf row (preregistered).** The perf row runs as `PERF=together` of `tools/accept-6c.sh`: the two halves (`pb2_6c_perf_arm`, none and all, the races `pb2_6c_perf` runs) start with the acceptance races, and the gate `<= 1.10` applies to the ratio all / none of the halves' process CPU times (`tools/speedup/perf-cpu.py`); the wall ratio is printed for information. Evidence that this gives the verdict of the sequential wall-time method: docs/sim-speedup.md section 11.

**Once-only rows.** The workspace and fixtures run before the races: `tools/test-fast.py`, plus 6B's fixtures, the procedure tests and F-P, F-U, F-H. The T1 digest is `0x9b66fb78d738444a`, that of 6B's set in section 18 (re-frozen there, labelled). The rerun digest and the call-to-zone row are unchanged.

**Seeds:** `0x6C0A_0061..66` (R2 field) and `0x6C0A_0067..6C` (mixed), used by no earlier run. Dir `pb2-accept-6c7`, evidence `docs/evidence/phase-6c/run7/`.

**Agreed before the run:** if only "does it pay" fails, it goes to the user and is not rerun. If the seventh passes, one independent Opus audit follows, covering the Hold changes and sections 17, 17.1 and 18.

**Outcome of the seventh acceptance (2026-11-13): failed one row, criterion 4 on the pairs.** Evidence: `docs/evidence/phase-6c/run7/`.
- The run was at e415407. The workspace had 871 passed and 0 failed, and all fixtures passed.
- All 49 races ran. The interim stop fired only after the last one (`12,none`): "races failing 4" was strategy 3 against control 0, over the limit of control + 2. The pool was then run for information; it changes no verdict.
- **Every other row passed**, including:
  - the hard criteria in all 36 strategy-arm races;
  - the P1 rows: 0 Beached cars, 0 episodes over 60 s, 0 open at the finish;
  - criteria 2, 11 and 12, 0 of 36;
  - the 288 stops with no rated event;
  - backstop 0;
  - criterion 4 over all arms, 6 of 36;
  - peaks over 8 m, 2 against 0;
  - contact incidents, 16 against 10;
  - the rerun digest;
  - perf on CPU time, 0.982;
  - **does it pay, +0.347 (se 0.145)**.
- **The three failing all-field races:**
  - 2 all: one graze, 0.030 m.
  - 4 all: two grazes, 0.065 m and 0.026 m.
  - 12 all: a lapping incident at s 22-198. Cars 19, 21, 22 and 10 make three contacts, the deepest 0.137 m, and car 19 runs up to 1.3 m beyond the limits. No car retired and nothing was Beached.
- **Exposure (Opus reading, no replay run):**
  - The all-field strategy races had **417 blue flags against the controls' 132** (3.2x).
  - At the strategy arms' rate per flag, the controls would be expected to have about 1 failing race; they had 0.
  - Over acceptances 2-7 this row is 17 against 3 in 72 races each, consistent with the same exposure.
  - The excess follows the number of lapping encounters the strategist's spread field creates. No defect is identified in the encounters themselves, so no fix inside 6C's scope is justified by this evidence.
- **Goes to the user (`CLAUDE.md` section 4):** accepting with this row failing, or changing the row (for example, failures per flag against the control), is a criteria decision. No eighth acceptance is frozen. **Acceptance runs so far: seven, all failed under their own numbers.**

## 20. Eighth acceptance: re-acceptance after plan B and the easy notes, frozen before its seeds (Opus, 2026-11-13)

**Why.** Plan B (every platform uses `libm`, `docs/phase-6d-native-wasm-bits.md`) moves every race from tick 0, so the 6B and 6C verdicts must be re-established on the new bits. It rides with the easy open notes, so there is one re-acceptance (the user's decision of 2026-11-13). Code at the commit of this section:
- B1 (6B Open 2): an UnsafeRelease is reported once per release and no longer rewrites `released_tick`.
- B2 (6B Open 10): the pit deadlines (reaching the zone, the stop, stuck) and the stopped-outside count do not run while the race is held (`RaceState::race_runs`: Green or Finished). Unreachable in these races (they stay Green), so it cannot move them.
- B4 (audit N5): past-window narrowing step 0.25 → 0.15 m, below the 0.2 m clearance.
- Plan B. B1, B2 and B4 alone moved no digest pin; plan B moved 10 (re-frozen, labelled, table in the plan B document).
- Out of this batch: B3 (6B Open 8), B5 (audit N4), and the heavier notes.

**Design A, preregistered (text of `docs/acceptance-design-a.md` section 2, copied by reference with these values):**
- `<seeds>`: `0x6C0A_0071..76` (R2 field) and `0x6C0A_0077..7C` (mixed), used by no earlier run. Dir `pb2-accept-6c8`.
- `<commit>`: the commit of this section. `<out>`: `target/run6c8`. Command: `SET=accept DESIGN=A FAILFAST=1 PERF=together AUTO=16 tools/accept-run.sh target/run6c8 16`.
- Rows, interim stop, perf row and labels: sections 2.2-2.5 and 2.7 of that document, unchanged. Evidence: `docs/evidence/phase-6c/run8/`.
- "Does it pay" is not measured (2.6: the strategist did not change).

**Additions (Opus):**
1. Native and WASM `state_digest` equal for seed 0x6C0A_0051, arm All, at ticks 0, 3600 and 96000. **Must pass**; checked before the run (plan B document).
2. Threads: the 6B set and the acceptance races run with step pools resized during the race (`AUTO=16`), and `1,again` must equal `1,all` (the rerun digest row).
3. tick/s before and after, native 1 and 8 threads, same machine: reported. A native slowdown over 15 % triggers the stop rule.
4. Counters reported from the existing rows: UnsafeRelease and forced releases (pit pool, expected 0), stall retirements (runner log, now with their tick). The B4 narrowings and the largest wheel excess in a Hold past the window are not instrumented (labelled); the wheel-out-of-limits monitor rows of the criteria cover it.
5. Results are compared with the earlier acceptances statistically, row by row, not seed by seed or bit by bit: every digest moved from tick 0.
6. The 6B set is judged by its criteria; its digests are new and are recorded as the reference after this run (T1's old `0x9b66fb78d738444a` no longer applies).

**Outcome of the eighth acceptance (2026-11-13): not accepted, one 6B race failed (6B R2, criterion 4).** Run at 2941648, evidence `docs/evidence/phase-6c/run8/`, 3279 s wall.
- **Failed:** 6B R2 criterion 4 (blue flag), 6 attributable contact ticks: tick 208179, car 22 (Avoiding, about 20 m/s, brake 0.33-0.47) runs into car 20 (8.7-9.5 m/s, braking hard at the hairpin entry, s 3294), depth 0.097 m, no retirement. Both cars had flag episodes open, so the contact is attributable. The interim stop fired after it; T11, T12, T1 again and REG were not run, and neither pool ran in the launcher.
- **Passed:** the other 13 6B races (all criteria), the 25 acceptance races (no interim stop from the 6C rows), workspace 885, all fixtures, perf 0.996 on CPU time.
- **6C pool, run afterwards for information only (no verdict):** every row passes, including races failing 4 strategy 1 against control 0, criteria 2/11/12 on the pairs 1 against 0, contact incidents 12 against 13, 288 stops with no rated event, rerun digest `0xd1e9e9a3636a87f7`.
- **Replay (read-only diagnostics, `6b-r2-replay-cars-20-22.txt`):** at tick 208120 car 20 is 17.4 m ahead of car 22 at nearly the same `t` (-6.19 against -6.35, the racing line at -2.7, moving left), but car 22's lead is a car about 41 m ahead; car 20 becomes its lead only at tick 208132, at 19 m and a closing speed of about 16 m/s. The in-path judgement is late where the line moves at the hairpin: the type of audit notes N1/N2 (`interaction.rs`, the predictor), not of B1/B2/B4 (B2 is unreachable in a Green race; no past-window narrowing is in this scene). Not diagnosed further.
- **Stopped here** (the task's rule: the next fix is the predictor, not an easy item). Whether to fix the predictor (Opus design, then a ninth run) or to accept with this row failing goes to the user.

**After the user's decision (2026-11-13: accept the eighth with notes, if nothing else fails): another row failed, so not accepted.** The four 6B races the interim stop skipped, the 6B pool and C8 were run on the same build (evidence `run8/6b-remaining-4.txt`, `6b-pool.txt`, `6b-t12-contacts.txt`, `c8.txt`).
- **T12 fails criterion 4:** 43 attributable contact ticks in 7 runs, all cars 6 and 17, s 2475-2495, depth at most 0.019 m (grazes), no retirement. Every other T12 criterion passes. Not diagnosed.
- T11, T1 again (digest equal to T1, `0x6e4451fb0cd364a6`) and REG pass every criterion. The 6B pool passes (360 stops, every row 0).
- **C8:** the launcher's whole-file `cmp` reports FAIL, but the first differing sample is tick 93300 (car 4 only, called at 92456, the race's first call). All 1541 samples before the first call are equal, so C8 **passes as the contract defines it** ("equal at every sample before the first call"). The launcher's check is stricter than the contract; it had only run on 6000-tick smoke races (tooling defect, labelled, not fixed).
- **So, per the user's rule 2: the eighth is not accepted, and goes back to the user.** Failing rows: 6B R2 criterion 4 (car 22 on car 20, 0.097 m) and 6B T12 criterion 4 (cars 6-17, grazes up to 0.019 m).

**T12's criterion 4, examined (read-only replay, the user's question "a known type or a new one?", 2026-11-13).** Evidence `run8/6b-t12-replay-cars-6-17.txt`.
- **What happened.** Car 6 (before its stop, stint 19, mode Avoiding, about 43 m/s) catches car 17, which is on its out-lap (released 70 s earlier, stint 1, FreeAir, about 32 m/s), on the run to s 2475-2540. From tick 102700 car 6 sits directly behind it, `t` within 0.2-0.7 m, centre distance 4.7-4.8 m (nose to tail), for about 2.4 s, and the bodies touch 7 times (at most 0.019 m) while both brake for the next corner. Car 6's safe speed v_S stays at 63-65 m/s throughout and its Avoidance has no lateral target: **car 17 directly ahead is not bounding car 6's speed.** Why its in-path judgement leaves car 17 out was not traced further (no new diagnostic output was added).
- **Isolation.** T12 on ff9e4cb (B1, B2 and N5, no plan B) gives `0x219c61d965a4bcde`, bit for bit the passing T12 of section 18, with 0 attributable contacts. So B1, B2 and N5 do not change T12 at all. Plan B changes only the last bit of math results, so it gives a different race (the encounter does not occur in the old one) but no new decision path.
- **Reading.** It is not a new type made by the fixes. It is the existing in-path judgement (the N1/N2 family, as in R2: a car straight ahead not taken as the lead) meeting an out-lap car, the case of 6B Open 13 (incidents next to a car early in its out-lap). The new bits exposed it.

**Verdict (the user's decision, 2026-11-13): the eighth acceptance is ACCEPTED WITH NOTES.** Plan B, B1, B2 and B4 (N5) at 2941648 are accepted on these bits.
- **Two rows failed and stay failed; the user accepted them:**
  - 6B R2 criterion 4: car 22 runs into car 20 at the hairpin entry, 0.097 m, no retirement. Reading: the in-path judgement takes the car straight ahead as the lead about 12 ticks late where the line moves (N1/N2 family).
  - 6B T12 criterion 4: car 6 rides on the tail of out-lap car 17 for about 2.4 s, 7 touches up to 0.019 m. Reading: the same family (the car ahead does not bound v_S) meeting an out-lap car (6B Open 13). T12 on ff9e4cb is bit-identical to the passing T12 with 0 contacts, so it came out with plan B's new bits, not from a new decision path.
- **C8 passes as the contract defines it** (equal before the first call). The launcher compares more than the contract; that stays in TODO.
- **N1/N2 are fixed together with overtaking v2**, when the predictor is reworked (the user's decision).
- **Future acceptances (the user's decision, 2026-11-13): option 2 of the review, 26 races: the 25 6C races of design A and REG; C8 by two short races.** The sim-speedup session implements it; recorded here only.
