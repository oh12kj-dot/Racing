# Overtaking v2 and the in-path predictor N1/N2 (design contract)

2026-11-13. **OPUS DESIGN CONTRACT.** Frozen crate `crates/sim-driver/**`: the changes below pass the
Opus gate (CLAUDE.md section 2) for this scope only. `crates/sim-vehicle/**` stays frozen.
Inputs: the study ([phase-5-overtaking-study.md](phase-5-overtaking-study.md) section 3), audit notes N1
and N2 ([phase-6c-results.md](phase-6c-results.md) Open 8, 9), the eighth acceptance's failing rows
(strategy section 20, evidence `docs/evidence/phase-6c/run8/`), and the replays of section 1.
Evidence of this contract: `docs/evidence/overtaking-v2/`.

## 1. What the two failing scenes are (replays, read-only diagnostics; `PB2_6B_DIAG`)

Both from the eighth acceptance's bits (no simulation code changed since 2941648).

| Scene | What the follower does | Lateral offset to the car ahead | Bumper gap, closing |
|---|---|---|---|
| 6B T12, car 6 behind out-lap car 17, ticks 102616-102656 | leaves Avoiding for FreeAir and goes **full throttle** for 0.67 s, then brakes hard; 7 grazes from 102705 | 0.3-0.8 m (directly behind) | about 9 m, 8 m/s |
| 6B R2, car 22 behind car 20, ticks 208092-208112 | lifts off the brake and goes **full throttle** for 0.35 s while car 20 brakes for the hairpin (26.8 to 18.7 m/s); Avoiding from 208116; contact 0.097 m at 208179 | 0.1-0.4 m | 15-20 m, 7-10 m/s |

Correction to the run8 notes: the "v_S 63-65 m/s" read there was `v_free` (the runner prints
`(v_free, v_gap)`), not the safety bound. The finding is the same: the car ahead does not bound the
speed while it should.

**Mechanism (code path).** `PathCtx::relation` counts a car if (a) the point prediction at the meeting
station puts it in the path, or (b) it overlaps the ego's interval now **and** the ego reaches it within
0.5 s (section 17.1). Beyond 0.5 s only (a) acts.
- T12: the ego is 1.7 m off its line, which sweeps 2 m right. M2 predicts the ego back on its line, M3
  predicts the car along it from its own rate; the two predictions part by more than the reach, so
  (a) is false. (b) is false at 1.1 s. That is N1.
- R2: the meeting station is 60 m ahead, where the hairpin line has turned 4 m left. M3 uses the line
  slope at the car's station (the start of the turn-in), so it extrapolates car 20 as holding its `t`
  and the ego (on its line) as turning away from it. That is N2. (b) is false at 2 s.
- In both, the bodies overlap laterally **now**, by any measure (0.1-0.8 m against a half-width sum of
  1.9 m), during the whole time the car is released.

## 2. Ruling A: a car the ego's body overlaps laterally is always a speed constraint

`PathCtx::relation_with_margin` (`interaction.rs`), the `overlapping` term:

    overlapping = (imminent && |t_c - t_ego| < reach_with_margin)      (section 17.1, unchanged)
               || |t_c - t_ego| < hw_ego + hw_c(projected)             (new, any distance in the horizon)

- The new term has no clearance margin. T10's car (2.1 m apart, more than 1.9 m) stays out, as section
  17.1 decided; its test is unchanged.
- It acts through the one relation: the `v_safe` bound in `assess` (expected-behaviour `v_P`, or `v_S`
  for an anomalous car), the Avoidance entry and hold. **The lead is unchanged** (predicted in-path
  only): `physical_overlap_always_bounds_the_speed` pins that an overlapping car the ego is leaving
  (a pull-out to pass) bounds the speed but is not the gap-regulation lead. That rule is needed for
  overtaking (part B).
- N2 itself (the local slope) is not changed: for a car overlapping now it no longer matters; for a car
  laterally clear now, the point prediction stays section 17's. Labelled, not hidden.
- Not chosen: a lateral-rate escape test (the ego's measured rate in T12 was 2.6 m/s away at 102620,
  but only 0.5 m/s over the next 0.67 s: instantaneous rates mislead); a margin growing with time (it
  would widen the yielders' tested geometry, fixture 5).

**Checks of ruling A (preregistered, before any of them ran).**
1. Unit test `a_car_physically_overlapping_ahead_always_bounds_the_speed` (T12's and R2's geometry)
   fails before (`n1n2-fail-before.txt`) and passes after; all sim-driver tests pass.
2. Blue-flag fixtures 5, 7 and the rest of v13 pass.
3. The workspace passes (`python -I tools/test-fast.py`); moved digest pins re-frozen, labelled.
4. Full 6B R2 and T12 races on the new code: criterion 4 passes in both (the scenes cannot recur bit for
   bit, since every race moves from tick 0).

## 3. Overtaking: what the exploration shows, and ruling B

**Exploration (not preregistered, not acceptance; seeds `0x0E20_0001`, `0x0E20_0002`, mixed field,
strategy arm All, 60 min; ruling A in; `PB2_ATTACK=1` turns the commits on).** Evidence
`docs/evidence/overtaking-v2/exploration.txt`.

| Run | Attack entries | Alongside | Q reached | Completions | Passes (detector) | Pair contacts | Criteria failing |
|---|---:|---:|---:|---:|---:|---:|---|
| seed 1, commits off | 0 | 0 | 0 | 0 | 2 | 0 | 4 (one graze, 0.016 m, hairpin) |
| seed 1, commits on (current GT machine) | 36 | 0 | 1 | 0 | 0 | 0 | none |
| seed 1, B1 | 210 | 1 | 3 | 0 | 1 | 4 minor | none |
| seed 2, commits off | 0 | 0 | 0 | 0 | 1 | 0 | none |
| seed 2, B1 | 232 | 0 | 0 | 0 | 0 | 6 minor | 2 |

- The current machine, with Phase 6's pace differences in the field: 88 295 commit refusals "not in
  tow", 24 braking-zone attacks, none alongside. Phase 6 did not unlock it.
- **B1 (tried, refuted, reverted):** no conflict bound `v_X` and the commit window at the Pressure
  gap. Six times the attacks, still no pass, and more pair contacts. Without `v_X` the attacker is
  still held behind: its attack line is the racing line shifted sideways, which converges with the
  lead's at the turn-in, so the in-path model (rightly) bounds it there.
- **Reading (Opus).** What is missing is the study's section 3 ingredient, not a gate: an inside line
  with its own braking and apex, and the right to room once the attacker's nose is alongside at the
  turn-in (the lead then takes the outside or yields). A parallel shift of the racing line cannot
  express "brakes later, turns in tighter, exits slower". This is the line-family design of study
  section 3.1-3.3, a larger change than this contract.

**Ruling B.** Overtaking v2 proceeds as its own design step (section 6) on top of ruling A. This
contract accepts ruling A alone, because it acts on every race and fixes the two noted rows; the
overtaking rows are measured and reported (no band), so the next step has a baseline.

## 4. Checks of ruling A, outcome (before the acceptance)

1. Unit test fails before (`n1n2-fail-before.txt`), passes after; sim-driver 345 pass. **PASS.**
2. Blue-flag fixtures 5, 7 and v13: 23 pass (fixture 8 ignored as before). **PASS.**
3. Workspace: 883 pass; three digest pins moved and are re-frozen, labelled with this section
   (fixture 11's flag-free digest `0x7c6e1ec346ba7172`, `blue_flag_transport` straight launch
   `0xe5deb2a0ba5efafd`, `task4_4_inactivity` (b) `0x6e780c1041b740cd`): the same three pins that
   sections 17 and 17.1 moved. **PASS** after the re-freeze.
4. Full 6B R2 (`0xc7a76b578fcb67a0`) and T12 (`0xcda4e4b7becc692f`): every criterion passes, criterion
   4 with 0 attributable contacts in both. **PASS.**

## 5. Ninth acceptance: ruling A, frozen before its seeds

Acceptance option 2, the text of [acceptance-option-2.md](acceptance-option-2.md) section 2 copied by
reference, with:
- `<seeds>`: `0x6C0A_0081..86` (R2 field) and `0x6C0A_0087..8C` (mixed), `pb2_6c_run` = `0x6C0A_0080 + n`,
  used by no earlier run. Dir `target/pb2-accept-ov9`.
- `<commit>`: the commit of this section. Command:
  `FAILFAST=1 PERF=together AUTO=16 tools/accept-run.sh target/runov9 16`.
- Evidence: `docs/evidence/overtaking-v2/run9/`.
- "Does it pay": not measured (the strategist did not change).
- **Reported, not judged** (the baseline for section 6): passes per race (`OvertakeDetector`: same lap,
  within range, held 10 s, neither car off track, in REJOIN, under a blue flag, in the start phase or
  in the pit procedure), per arm.
- Stop rule as CLAUDE.md section 4. The two accepted-with-notes rows of the eighth (6B R2, T12) are
  not in option 2; their scenes were checked by check 4.

## 5.1 Outcome of the ninth acceptance (2026-11-14): every race row passes; the workspace step failed as run on two wall-clock tests

Run at f4838a3, `target/runov9`, 4471 s wall. Evidence `docs/evidence/overtaking-v2/run9/`.

| Gate | Result |
|---|---|
| 25 races, hard rows in every race (strategy and controls) | PASS |
| Controls failing an incident criterion (at most 2 of 12) | PASS, 1 (race 9) |
| Pit pool, 576 stops (ServedOffMark, Unserved, UnsafeRelease, pit contact, forced) | PASS, all 0 |
| Design A rows (races failing 4: strategy 2, control 1; pairs 2/11/12: 0 and 0; contact incidents 5 and 5; peaks > 8 m 0 and 1; behaviour rows) | PASS, every row |
| Rerun digest `1,again` = `1,all` | PASS, `0x6b17e4dba1f8ef4f` |
| REG (hard rows) | PASS, every criterion printed passes |
| C8 (before the first call, tick 92446) | PASS, 1541 samples equal |
| Perf (CPU time) | PASS, 0.984 |
| Fixtures (6B, procedure, F-P, F-U, F-H) | PASS |
| **Workspace (`test-fast`, beside the races)** | **FAIL as run: 884 passed, 2 failed** |

- **The two failures** are wall-clock budget tests of racing-line generation, code this change does not
  touch: `sim-line` `family` u10 (2.229 s against 2 s) and `perf_budget` T-PERF-9-2 (400 ms against
  300 ms). Both failed again on the launcher's lone rerun, which ran while C8 and the perf halves were
  still running.
- On the idle machine afterwards: both pass (family 3/3, perf_budget 1/1), and the whole `test-fast` passes,
  **886 passed, 0 failed** (`workspace-idle.txt`).
- **Reading:** load on a wall-clock test, not a defect of ruling A. The verdict as run stays **"RUN NOT
  PASSED"**. Accepting with this row labelled is the user's decision (CLAUDE.md section 4); it is not
  accepted here.
- **Overtaking baseline (reported, not judged):** on-track passes per 60-minute race, 4 in 12 strategy
  races (0.33 per race) and 2 in 12 controls (0.17). Per race in `passes-per-race.txt`.

**Verdict (the user's decision, 2026-11-14): the ninth acceptance is ACCEPTED WITH NOTES.** Ruling A
(N1/N2) at f4838a3 is accepted.
- **The workspace row failed as run and stays failed; the user accepted it:** two wall-clock budget
  tests of racing-line generation (`sim-line` family u10, `perf_budget` T-PERF-9-2) failed under the
  races' load. On the idle machine afterwards the whole `test-fast` passed, 886 passed, 0 failed.
- The launcher was fixed in 8ac0906: the wall-clock budget tests now run alone after the races
  (acceptance-option-2.md section 4). No criterion changed.

## 6. Overtaking v2, step 1: the inside line and the right to room (Opus, 2026-11-14)

Requested by the coordinating session (the user chose overtaking v2): the inside line (later braking,
deeper apex, slower exit) and the right to room when alongside, with targets preregistered from real
GT racing, then exploration before any acceptance.

### 6.1 What the evidence says must change

- The attack line is the racing line plus a held offset, clamped to the limits. On the inside it
  is already tighter at the apex and slower at the exit (the Planner caps the speed by the path's
  curvature). So the "deeper apex, slower exit" part exists; the attacker's speed profile on it is
  its own.
- What is missing is **gaining ground under braking**. The attacker brakes with the same planning
  margin as everyone (`lerp(0.80, 1.00, braking_skill)` of the deliverable, times 1.00-1.05 in an
  attack), and its tighter apex asks for a lower speed, so it gains nothing in the braking zone
  (seed 1: 24 braking attacks, none alongside).
- With `v_X` (the bail-out bound) the attacker may never be ahead of where it could stop behind the
  lead; without it (B1) it closes, but slowly, and the predictor (rightly) holds it behind where the
  lines meet at the apex.

### 6.2 Ruling (one design, three parts)

**I1. No conflict bound, the window at the Pressure gap** (B1's two changes, kept). `v_X` is off
(`ATTACK_CONFLICT_BOUND = false`), the commit's closeness test uses the Pressure time gap
(`pressure_time_gap(aggression)`). Safety is the one in-path model with ruling A.

**I2. Late braking on the inside.** In Attack and Alongside, the Planner's braking scan plans with
`u_late(r) * deliverable(v_i, kappa_i)` (full skill, no skill margin) instead of
`lerp(0.80, 1.00, braking_skill) * deliverable * late_braking_factor`, capped as before by the
deliverable at the current point. `u_late(r) = 0.92 + 0.08 r` (`r` = risk appetite): a committed
driver brakes at 92-100 % of what the car can do, the others plan at 80-100 % times their margin.
- Why this is the physics of a dive: from 60 to 25 m/s, braking 10 % harder shortens the zone by
  about 12 m, enough to turn a 0.1-0.2 s gap into an overlap. It acts only while attacking, only on
  the attacker, and on causes (the plan), not results.
- The meeting station of the predictor follows: closing fast under braking, the attacker meets the
  lead before the apex, where the lines are still apart (not in path, it keeps coming); closing
  slowly, it meets it at the apex (in path, it backs out). That is the real decision of a dive.

**I3. The right to room.** In Alongside (the attacker's body overlaps the lead's longitudinally,
`ds <= sum of half lengths`), the attacker predicts its latched opponent **leaving room**: for that
car `PathCtx::relation` uses only the physical overlap now (ruling A's term, no margin, no point
prediction). The lead's side is the existing room obligation (triggered at the qualifying overlap
`Q`) and the side clearance to a car alongside (D4). Before Alongside nothing changes. If the lead
does not leave room (it sees the overlap 0.25 s late), the cars may touch: a realistic incident,
counted per attempt below.

**Not in this step:** the lead's one defensive move (study 3.3); pressure mistakes (3.4); a separately
optimised inside line from sim-line. Commits stay **off by default** until an acceptance passes;
exploration turns them on with `PB2_ATTACK=1`; the acceptance contract will switch the default.

### 6.3 Targets, preregistered before any exploration seed (labelled estimates)

No sourced count of on-track passes per GT sprint race was found (search 2026-11-14). The anchor is F1:
about 39 passes per race in 2023 with DRS, lap 1 excluded (method differs between counters); fewer
without DRS. A 24-car GT field without DRS, with tyre, fuel and out-lap differences, is set below that.

| Row | Band | Basis |
|---|---|---|
| On-track passes per 60-min race (detector of section 5), mean over the races | 4 to 40 | estimate from the F1 anchor; now 0.33 |
| Share of passes completed in a braking zone or corner entry | at least 40 % | GT passes are mostly braking duels |
| Success: completions / attack entries | 10 % to 70 % | most attempts end in a lift; the high end is unlikely |
| Contact per attack entry (pair contact incidents / entries) | at most 10 % | GT run 1 had 5.4 %; contact is part of racing |
| Major pair incidents (retirement or > 8 m off) per race | at most 0.5 | |
| Standard rows | option 2 unchanged | |

**Exploration plan.** Seeds `0x0E20_0001..04` (mixed and R2 field, arm All, 60 min), `PB2_ATTACK=1`.
If the mean passes are inside 4-40 and the contact row holds, preregister the acceptance (new seeds,
option 2 plus these rows, commits on by default). Otherwise the stop rule: evidence, Opus decides.

### 6.4 Step 1 exploration: failed its pass row (first failure of step 1); step 1.1 (Opus)

Seeds `0x0E20_0001..04`, commits on, step 1 code. Evidence `docs/evidence/overtaking-v2/step1.txt`.

| Seed | Attacks | Alongside | Completions | Passes | Pair contacts (per attack) | Criteria failing |
|---|---:|---:|---:|---:|---|---|
| 1 (mixed) | 168 | 1 | 0 | 0 | 1 (0.006) | 2, 4 |
| 2 (mixed) | 212 | 1 | 0 | 0 | 1 (0.005) | 4 |
| 3 (R2) | 227 | 0 | 0 | 1 | 1 (0.004) | none |
| 4 (R2) | 220 | 3 | 1 | 2 | 7 (0.032) | 2 |

Mean passes 0.75 per race: **outside the 4-40 band.** Stopped; evidence taken (trace of seed 3, ticks
60000-66000, every car):
- Car 18 on car 17 commits at 12.6 m (centre) at the end of the straight; its lateral offset never
  opens (0.15-0.6 m), so ruling A holds it behind; both brake equally; it gains 4 m and aborts. Car 21
  on car 20 commits at 25 m (the Pressure-gap window admits it) and gains 7 m.
- On the straight before, the lead pulls away. Both cars are on their own racing line (`t_offset None`),
  yet `t` differs by 1.6 m at 12.4 m: the line crosses the track there (1.4 m of `t` per 12 m).
- `wake.rs` measures the follower's lateral offset across the centreline (`t_l - t_f`). With the wake's
  half width 1.2 m + 5 % of the gap, a follower in the leader's tracks on such a line gets about 3 % of
  the tow. **The slipstream, the one source of straight-line closing between equal cars, is nearly
  absent wherever the line is not parallel to the centreline.**

**Step 1.1 (Opus; `sim-core`, not frozen; a correction of the wake's geometry, no constant changed):**
the lateral offset is measured from the leader's backward path, `gap_t - gap_s * v_lat / v_long` of
the leader (`path_gap_t`). A leader moving along the centreline gives the old value bitwise. Unit test
`the_wake_follows_the_leaders_path_not_the_centreline`. It acts in every race (every digest moves).
Rerun: the same four exploration seeds, the same targets of 6.3. A second failure triggers the whole
review of this step (stop rule).

### 6.5 Step 1.1 exploration: failed again (second failure of step 1); whole-design review (Opus)

Same seeds, step 1.1 code. Evidence `docs/evidence/overtaking-v2/step1-1.txt`.

| Seed | Attacks | Alongside | Completions | Passes (in braking) | Pair contacts (per attack) | Criteria failing |
|---|---:|---:|---:|---|---|---|
| 1 | 180 | 0 | 0 | 0 | 3 (0.017) | none |
| 2 | 180 | 1 | 1 | 3 (1) | 6, 1 major (0.028) | 12 |
| 3 | 247 | 0 | 0 | 1 (1) | 4 (0.016) | none |
| 4 | 234 | 1 | 0 | 1 (1) | 5 (0.021) | 2 |

Mean 1.25 passes per race, outside 4-40. **The step-1 code (I1-I3 and 1.1) is reverted**; its diff is kept
as `step1-1-refuted.diff`. It changed every race (the wake), so it does not stay on master unaccepted.

**Whole-design review.**
- Across about 1,500 attacks in seven exploration runs, "alongside" was reached a handful of times. The
  conflict bound, the commit window, the late-braking share and the tow geometry were each changed and
  none moved it: none of them is the binding cause.
- The field has a realistic pace spread: best laps 89.2-90.9 s (about 2 %), medians 90.6-92.0 s
  (seed 3). Held-up fast cars exist: car 17 has the field's best lap (89.18 s) but a median of 91.53 s
  (free-running cars are about 1.3 s above their best, car 17 2.3 s). So passes are suppressed, not
  absent for lack of pace.
- What fails is turning a corner and braking advantage into **lateral separation before the braking
  zone**. Directly behind, the faster car spends its advantage bound by the safety model (correctly:
  its body overlaps the lead's). Pulled out on a straight, it leaves the narrow tow and, with equal
  power, has no speed surplus. Real drivers solve this by "getting a run": dropping back before the
  corner, carrying their own speed through it, and arriving alongside on the next straight, or by
  going round the outside.
- **Next, before any design:** one discriminating trace, the straight attacks of a held-up fast car
  (seed 3, cars 17 and 21): the lateral offset reached, the speed difference after the pull-out, and
  where the gap stops shrinking. The design (a "run" phase, or an outside line) follows from it, under
  a new contract count.
- Kept from this step: the harness (pass locations, per-car pace lines, `PB2_ATTACK`). The wake-geometry
  finding stands as a finding: on a line crossing the track the tow is under-counted; fixing it alone
  did not create passes.

### 6.6 The discriminating trace (base code, commits on, seed 3, cars 16, 17, 20, 21 to tick 120 000)

Evidence `docs/evidence/overtaking-v2/trace-car21.txt`. Car 21 attacks car 20 twelve times:
- Every attack starts 12-19 m behind (centre), 7-14 m bumper to bumper, with 1-3 m/s more speed (the
  corner exit).
- It gets clear sideways (up to 4-6 m) and is unbound, yet over 6-9 s on the straight the gap does not
  shrink (11.7 to 14.0 m, 16.2 to 15.7 m, 15.9 to 19.3 m). Out of the tow, equal power gives equal speed.
- The two "passes" (ds -24 m) are the lead entering the pit lane.

**Finding.** The binding constraint is the distance at which the attacker leaves the tow. The Pressure
gap law keeps `d0 + h v` with `d0 = 2 m`, `h = 0.1-0.2 s`: 8-14 m at 60 m/s. A real driver drafts at
about 0.05-0.1 s on a straight, where the lead cannot slow much, and pulls out from there.

**Candidate for the next contract (not yet designed or preregistered):** a drafting gap on a
power-limited straight when the lead has no braking point within the anticipation window (the
expected-behaviour bound `v_P` still keeps the follower able to stop behind a lead braking at its
braking point), then the step-1 parts (late braking, right to room) from that range. Its first check
is this trace: the gap at the braking point and the closing after the pull-out.

## 6.7 Step 2: the drafting gap (Opus, 2026-11-14; a new design count, from the trace of 6.6)

**D1. Drafting gap.** Behind the engagement opponent (the pair law), while the ego's station is
power-limited (`attack::power_limited`: straight and the profile not falling), the gap law's time gap
is `h_draft(r) = 0.08 - 0.03 r` s instead of `pair_time_gap(r)` (0.10-0.20 s). At 60 m/s that is
about 5-7 m bumper to bumper (d0 = 2 m kept). Outside power-limited stations the pair gap
applies as before. **Safety is unchanged**: the hard bound is `v_P` (the pair's mirror braking model,
`d_pair` 0.3-1.0 m) and ruling A; the gap law is the soft target only.
- Why: a real driver drafts at 0.05-0.1 s on a straight because the lead cannot slow much there; the
  tow and the pull-out need that range (6.6).

**D2. Commit window back to the pair gap** (`d0 + pair_time_gap(r) v + 5 m`): step 1's Pressure-gap
window admitted hopeless commits from 20 m (6.4).

**Kept from step 1** (re-applied from `step1-1-refuted.diff`): no `v_X` (I1, the bail-out gate with it),
late braking on the inside (I2), the right to room when alongside (I3), the wake measured from the
leader's path (1.1).

**Exploration, preregistered:** seeds `0x0E20_0005..06` (mixed) and `0x0E20_0007..08` (R2 field),
arm All, 60 min, `PB2_ATTACK=1`. Targets: 6.3 unchanged. Also reported: the bumper gap at the start of
each attack (median), from the trace counters. Failure handling: the stop rule.

### 6.8 Step 2 exploration: failed (first failure of step 2); the next step (Opus)

Seeds `0x0E20_0005..08`. Evidence `docs/evidence/overtaking-v2/step2.txt`; code reverted, diff
`step2-refuted.diff`.

| Seed | Attacks | Alongside | Completions | Passes | Pair contacts | Criteria failing |
|---|---:|---:|---:|---:|---:|---|
| 5 (mixed) | 38 | 1 | 0 | 2 | 0 | 4 |
| 6 (mixed) | 34 | 0 | 0 | 0 | 0 | none |
| 7 (R2) | 27 | 0 | 0 | 1 | 0 | none |
| 8 (R2) | 20 | 0 | 0 | 1 | 2 | none |

Mean 1.0 pass per race. 70 000-86 000 commit refusals are still "not in tow": the drafting target never
binds, because with equal power the follower has no surplus to close to it on the straight.

**The 6.6 trace re-read (prompted by a read-only review by Fable, 2026-11-14):** in ticks 15979-16015
car 21 is in Attack, but its offset path crosses from car 20's right to its left behind it. While
crossing, the relation counts car 20 again, so car 21 drops into Following, and the gap law cuts its
throttle to 0 and brakes it (0.29-0.37) although it is 1.5 m/s faster and already 2.0-2.4 m aside
(car 20 on 83-89 % throttle). So 6.6's "no closing on the straight" is mixed with this lift.

**Causes now supported by evidence:**
1. During an attack the opponent stays the gap-regulation lead whenever the relation counts it; the
   gap law then removes the speed surplus (seen above).
2. The side is the inside of the next corner first, so the attacker may cross behind the lead
   (seen above).
3. The braking difference I2 can give is small (a few metres per zone); not measured in isolation.

**Next (Opus):** no further full races before a cheap discriminating check. A two-car fixture on the
main straight (the paced-lap harness of GT Amendment 1), each run a few thousand ticks, logging per tick
bumper gap, speed difference, `cd_mult`, mode, `v_free`, `v_gap`, `v_safe`, throttle and lateral offset:
- A: 20 m behind, +3 m/s, the current code;
- C: as A, with no gap law on the opponent during Attack/Alongside (hard bounds only) and the side the
  attacker is already on first.
Prediction if causes 1-2 bind: A loses its closing before the pull-out and reaches no `Q`; C reaches
`Q` before the braking point. Only then a full exploration.

### 6.9 The two-car check (Phase 5 fixtures S-03, S-04, S-09, S-10), and step 3 (Opus)

The Phase 5 two-car fixtures are the discriminating check of 6.8 (same car or faster car behind a
slower lead, commits on, a few thousand ticks). Evidence `docs/evidence/overtaking-v2/two-car.txt`.

| Code | S-03 straight pass | S-04 braking pass (same car, pace 1.0 behind 0.0) | S-09 equal | S-10 slower follower |
|---|---|---|---|---|
| A: current | PASS, 1 pass | **FAIL: 13 attacks, no pass**, 2 minor | PASS (no attack) | PASS (no attack) |
| C1 + C2 | PASS, 1 pass, 1 minor | FAIL: 1 pass but 1 **major** | - | - |
| C1 alone | PASS | FAIL: 1 pass, 1 major | PASS | PASS |
| **C1 + R1** | **PASS**, 1 pass, 1 minor | **PASS: 1 braking-zone pass**, 11 attacks, 2 minor, 0 major | **PASS** | **PASS** |

- **C1** (an attacker in Attack/Alongside does not regulate a gap to its opponent; `v_safe` and ruling A
  stay): with it, S-04 passes for the first time (prediction of 6.8 confirmed: the gap law was eating
  the surplus).
- **C2** (own side first) is refuted by the per-tick trace: at S-04's first attack the attacker was
  0.3 m left, took the left, and the lead's line swung 10 m left into the corner across it; the inside
  rule (the original) would have taken the right. Reverted.
- **R1** (from the same trace): the major incident was the Abort's return. Out wide, 8.6 m behind and
  5 m/s faster than the braking lead, the attacker steered back onto the lead's line with only the 2 m
  bumper margin required, and hit it at 3 m. R1: the return also needs the closing speed at most
  0.5 m/s, or a time to contact of at least 2 s (`closing_on_return`). Until then the side is kept and
  the attacker brakes on its own line.
- S-11a, S-11b, S-13 fail as in GT run 2 (Q not holding at 9-12 m, obligation without Q, 19.6 m at the
  lead's braking point): no regression; they test the corner geometry, not this step.
- `v_X`, the late-braking share, the wake and the drafting gap are **not** in step 3 (the base code's).

**Step 3 exploration, preregistered:** C1 + R1, commits on (`PB2_ATTACK=1`), fresh seeds
`0x0E20_0009..0A` (mixed) and `0x0E20_000B..0C` (R2 field), arm All, 60 min. Targets 6.3 unchanged. If
they pass, the acceptance contract switches the commits on by default and preregisters option 2 plus
the 6.3 rows on new seeds.

### 6.10 Step 3 exploration: failed its pass row (first failure of step 3); what binds (Opus)

Seeds `0x0E20_0009..0C`, step 3 code (776821c), commits on. Evidence `docs/evidence/overtaking-v2/step3.txt`.

| Seed | Attacks | Alongside | Completions | Passes | Pair contacts (per attack) | Criteria failing |
|---|---:|---:|---:|---:|---|---|
| 9 (mixed) | 26 | 2 | 1 | 1 | 0 | none |
| 10 (mixed) | 67 | 4 | 0 | 0 | 3 (0.045) | none |
| 11 (R2) | 34 | 0 | 0 | 1 | 0 | 4 |
| 12 (R2) | 45 | 0 | 0 | 0 | 1 minor | none |

Mean 0.5 per race, outside 4-40. Refusals are again almost all "not in tow" (70 000-88 000).
- **3.1 tried and refuted on the two-car check before any race:** committing when actually closing from
  beyond the tow window (time to the window <= 2 s) made S-04 fail (21 attempts, no pass). Reverted.
- **What holds the followers back (race trace, every car, 100 s, `v_safe` now in the trace):**
  98 % of Pressure-follower ticks run at the follower's **own free target**; `v_safe` binds on 1 %, the
  gap law on 0.3 %. The time gap stays about 0.63 s. These pairs are not faster than the car ahead at
  that moment: they entered Pressure on a held-up spell and then run their own pace.
- **Reading.** Since step 3 the pass itself works where a speed advantage exists (S-04, the first pass of
  its kind; seeds 9 and 10 reach alongside). The pass count is now set by how often a car is actually
  faster than the one ahead, and the field (qualifying-ordered, the same or similar cars, no driver
  mistakes under pressure) rarely gives that. The 4-40 band was set from an F1 anchor, not from this
  field's pace distribution.

**Decision needed (CLAUDE.md section 4: the criterion, not a fix):**
- (a) Re-base the pass band on this field (for example: passes only where a pace advantage exists, a
  rate per encounter with a real advantage), which relaxes a preregistered row: the user's call.
- (b) Keep 4-40 and add the missing causes of pace inversions as the next design: mistakes under
  pressure (study 3.4, M5), a wider driver pace spread (Pro/Am style), the lead's defence (3.3). This
  changes the field's behaviour well beyond overtaking.
Step 3's code stays (commits off by default, no race moves).

## 6.11 Step 4: mistakes under pressure (study 3.4, M5) (Opus; the user chose (b), 2026-11-14)

The user keeps the 4-40 band and asks for the causes of pace inversions, smallest first: mistakes
under pressure, then a driver pace spread, then the lead's defence. Randomness acts on causes only.

**Design.**
- **Pressure, perceived:** a car perceives a car behind it, nearly in line (`|t_c - t_ego| < 3 m`), at
  a bumper time gap of at most 0.6 s (the measured Pressure gap is about 0.63 s). The level rises 0 to 1
  over 10 s of continuous pressure and falls back to 0 over 5 s without it.
- **Mistake, a cause:** at the entry of each braking zone (the reference profile starts to fall at the
  driver's station), with probability `p = 0.04 * level * (0.5 + (1 - consistency))` the driver brakes
  late: the existing `mistake_brake_bias` is set to `-U(0.10, 0.25)` (it decays with `TAU_MISTAKE`
  1.2 s). The physics decides the cost (deep entry, slower apex, sometimes wide). Own RNG stream
  (`derive("pressure_mistake")`); the existing mistake stream is untouched. Only the controls change.
- **Switch:** on together with the attack commits (one overtaking-v2 switch,
  `set_attack_commits_enabled`), so the default races stay bitwise until an acceptance.
- Kept: step 3 (C1, R1).

**Preregistered (before any seed).** Exploration seeds `0x0E20_000D..0E` (mixed), `0x0E20_000F..10`
(R2), arm All, 60 min, `PB2_ATTACK=1`. Rows: 6.3 (passes 4-40, >= 40 % in braking zones, success
10-70 %, contact per attempt <= 10 %, major <= 0.5 per race), plus:
- incident criteria 2, 4, 11 or 12 failing in at most 1 of the 4 races;
- lap times (laps 3.., per car): the spread of the per-car medians <= 3 % of the fastest median, and the
  mean of (median - best) <= 2.5 s (now 1.6 % and about 1.3-2.3 s);
- pressure mistakes per race: reported.
First check: the two-car fixtures S-03, S-04, S-09, S-10 still pass.

## 6.12 Staged plan from here (designed by Fable on the user's instruction, read-only reasoning; adopted 2026-11-14)

**Reading.** Pace inversions already exist (car 17: best 89.18 s, median 91.53 s, held up about 1 s/lap;
440-540 Pressure entries per race). What is missing is the power to turn an inversion into a pass.
Passes so far needed a large difference (S-04: pace scale 0.98 against 0.90, about 4-5 s/lap). The
follower settles at about 0.63 s, outside the commit window (13-19 m), hence the 70 000-86 000
"not in tow" refusals. **Hypothesis (unmeasured):** the follower's free target itself drops in dirty
air: higher grip use -> not "clean" (`CLEAN_GRIP_MAX` 1.05) -> confidence falls (`TAU_CONF_DOWN` 1.5 s)
-> `pace_scale` `lerp(0.97, 1.00, confidence)` down by up to 3 % (about 2.7 s/lap). Old fixtures
(P5-1f, P5-2c) also showed followers at 0.93-0.95 of their free-air speed.

**Stage 0 (no behaviour change):** the S-04 harness, the same car, the follower 1.0 s behind for 6 laps;
its pace set (calibrated by solo laps first) to free-air differences of 0.3 / 0.6 / 1.0 / 1.5 / 2.5 s/lap.
Per tick: time gap, confidence, `grip_usage_max`, `cl_*_mult`, `v / v_solo(s)`, mode, refusal reason.
Output: `delta*` (the smallest difference that passes within 5 laps) and the speed ratio at the settled
gap. Branch: `delta* <= 1.0` -> Stage 2; `> 1.5` -> Stage 1 is required (inversions alone are refuted in
advance). Fable's prediction: `delta* > 2 s/lap`, speed ratio <= 0.97, confidence < 0.5 in corners.

**Stage 1 (the cost of following; only what Stage 0 shows, in this order):**
- 1a. The driver attributes the extra grip use to the wake: its planned corner speed is lowered by the
  perceived downforce loss, and "clean" ignores the excess the wake explains (no new truth channel; it
  uses `obs.own_aero_wake`).
- 1b. The Pressure gap target in corners 0.25-0.40 s (`v_safe` and ruling A unchanged).
- 1c. Only if 1a-1b are not enough: the wake constants (rear downforce loss 0.20 -> 0.10, moved forward);
  `sim-core`, every race moves.
- Check: Stage 0 again. Targets `delta* <= 1.0`, settled gap 0.25-0.50 s, speed ratio >= 0.985; S-03/04/09/10
  pass and S-09 (equal cars) does not pass. Prediction 3-10 passes per race. Refuted if `delta*` stays
  above 1.5, or exploration reaches fewer than 2 inside the window.

**Stage 2:** step 4 (mistakes under pressure) as the second layer. Check: a mistake forced at a fixed zone
entry in S-09 (a deterministic test hook): the time one mistake costs and whether the follower gets into
the window. Prediction +1-3. Refuted if the mean loss is under 0.15 s or the window is not reached. If the
running step-4 exploration stays under 2 at the 0.6 s gap, that supports this order. The code stays off.

**Stage 3: strategy offsets.** No code first: count encounters where the follower's tyres are 10+ laps
newer, from existing outputs. Under 10 per race: widen the spread of stop laps. Prediction +2-8.

**Stage 4: Pro/Am driver changes (a new arm only), only if stages 1-3 total under 4.** 8 of 24 cars change
to an amateur (pace 0.15-0.45, consistency 0.3-0.6) or back at a stop; stream `derive("stint:N")`.
Prediction +5-15.

**Stage 5:** the lead's defence (M4), later.

**Not done:** widening the static pace spread (the gaps only grow); random grid shuffles (invariant 2).

**Rows, preregistered per stage (4 new seeds, 2 mixed and 2 R2, arm All, 60 min):** passes 4-40;
>= 40 % in braking zones or corner entry; success per attempt 10-70 %; contact per attempt <= 10 %;
major pair incidents <= 0.5 per race; criteria 2, 4, 11, 12 failing in at most 1 of 4 and no worse than
the control; retirements and stranded <= control mean + 0.5; spread of per-car median laps <= 3 %
(4.5 % with Pro/Am); mean (median - best) <= 2.5 s; **settled Pressure gap median 0.25-0.50 s (new)**;
the same pair swapping within two laps <= 3; Stage 2 mistakes <= 0.10 per pressured car-lap; default
races (switch off) bitwise unchanged.

**Determinism and invariants.** 1a, 1b and 2 sit behind `set_attack_commits_enabled`. 1c and Stage 4 move
digests: their own arm, re-frozen at the acceptance. New randomness: per-driver derived streams, drawn
only at the driver's own events (zone entry, stint start), never depending on the iteration order of
other cars. No stage touches `v_safe`, ruling A, C1 or R1. Frozen crates go through the Opus gate.

**Estimate (Fable):** after Stage 0, two behaviour-changing stages (1, then 2 or 3) reach 4+ with about
60 %; adding Stage 4 about 85 %. If Stage 0 already gives `delta* <= 1.0`, the biggest lever is Pro/Am.

### 6.13 Step 4 result, Stage 0, and S2 (2026-11-14)

**Step 4 (mistakes under pressure), exploration** (seeds `0x0E20_000D..10`, evidence `step4.txt`): **0 passes
in all four races**, 10-18 pressure mistakes per race; no criterion fails, no major; median-lap spread
1.4-1.9 %, mean (median - best) 1.1-1.2 s. As Fable's plan predicted, mistakes do not convert while the
follower sits about 0.6 s back. The code stays, behind its **own** switch (`set_pressure_mistakes_enabled`,
default off; `PB2_PMISTAKE=1` in the runner), for Stage 2.

**Stage 0** (`crates/sim-core/tests/overtaking_stage0.rs`, measurement only; the same car twice, lead pace
0.3, follower calibrated by solo laps to be 0.3 / 0.6 / 1.0 / 1.5 / 2.5 s/lap faster, about 7 laps,
commits on; `STAGE0_BRAKING=lead,follower`):
- Braking skills 1.0/1.0: **no pass up to 2.5 s/lap** (`delta*` > 2.5; Fable predicted > 2).
- Braking 0.6/0.8 (realistic spread): no pass up to 1.5 s/lap; at 2.5 s/lap a pass on lap 3 in one run,
  none in a rerun with other changes: `delta*` about 2.5 s/lap.
- Fable's mechanism is **not** what binds: `cl_rear` 1.000 (no dirty air at 0.5-0.7 s), corner confidence
  0.9-1.0, median speed ratio to the follower's own solo speed 0.99-1.0. Stage 1a and 1c are refuted;
  1b would not act (the gap law binds on under 1 % of ticks).
- **False anomaly, every lap:** the pace-0.3 lead brakes at 13-16 m/s^2 into the zone at s 1051 (it has to
  reach a lower corner speed than the reference profile); ADR-0012's detector compares with the unscaled
  profile and latches it "hard braking" each lap (7 latches in 7 laps), putting every follower within
  range on the worst-case bound. From 55 m (0.9 s) behind, the lead's bound cut the follower's speed on
  8-13 % of braking ticks; a 0.6 s/lap faster follower fell back (55 to 62 m), a 1.0 s/lap one gained nothing.

**S2 (Opus; frozen `predictive.rs`; behind the overtaking switch `set_attack_commits_enabled` until an
acceptance):** the hard-braking test allows the deceleration a car needs to reach, ahead in its window,
the speed the detector itself still calls normal (`ANOMALY_SLOW_RATIO * pace * v_ref`)
(`slow_driver_allowance`). Unit test `a_slower_driver_braking_to_its_corner_speed_is_not_anomalous` (latched
without it, not with it). Effect in Stage 0: latches 7 -> 1 (the standing start); a 1.0 s/lap follower now
catches up (Pressure ticks 826 -> 4110). Evidence `stage0-s2.txt`.

**Tried and reverted (diagnostics, each disproven):** S1 (section 18 continuation net of the profile, audit
N3): no change in the binding. The anticipation window `T_EARLY_S` 1.0 -> 0.3 s: no change. No reaction
hold `tau` in the expected bound: the binding drops to 1-3 % of braking ticks and a 2.5 s/lap follower
passes on lap 4, **but the settled gap stays 0.46-0.71 s**. I2 (late braking 92-100 %): not supported by
Stage 0, reverted (it pins two risk tests).

**The open question (the next discriminating check).** Within 1.5 s of the lead, the follower loses
**exactly its whole advantage per lap** against its solo lap: 0.27 / 0.59 / 0.98 / 1.52 / 2.50 s for
0.3 / 0.6 / 1.0 / 1.5 / 2.5 s/lap, mostly in braking zones (0.17-0.74 s) and on straights (up to 1.58 s),
while the trace classes those ticks "free" (neither `v_safe` nor the gap law below `v_free`). Something
inside the free target or below the planner pins the follower to the lead's lap time. Next: log, per tick
behind the lead, the planner's `v_target` against `v_free`, the actual speed, the throttle/brake, the
mode, the lateral path owner and the tow factor, in the braking zones and on the straights where the
time is lost; then the rule that removes it (Opus), then Stage 0 again (`delta*` <= 1.0 the target).

### 6.14 The limiter, located in part (2026-11-14)

Stage 0 now attributes the follower's time lost against its solo lap (lead laps 2+, within 1.5 s;
`LOSS`, `CAUSE`, `PHASES`, `WHY` lines; `STAGE0_WHY=1`). At 1.0 s/lap (0.98 s lost per lap): braking zones
0.59 s (free target below solo 0.33, capped below free 0.23), straights 0.33 s (mostly not reached =
arrived slow), corners 0.06 s.
- **The comfort gap:** within 1.5 s the follower is mostly not engaged (None 13 779 ticks, Assess 9 065,
  Pressure 4 110 at 1.0 s/lap). Outside Pressure the gap law keeps the driver's normal following gap
  `time_gap(model)`, 0.4-0.9 s (balanced about 0.65 s): the settled gaps of Stage 0.
- **S3 tried and refuted:** the Pressure gap in Assess. The follower is then never "held up", never enters
  Pressure (0 ticks), never attacks, and still loses its whole advantage. Reverted.
- **Still open:** the free target below solo in braking zones (for example 50 against 59 m/s at s 1404,
  no bound active), too large for the confidence factor (3 %); grip belief is off in Stage 0. Next: planner
  telemetry of the free target's parts (`v_cap_eff`, corner margin, `v_horizon`, `v_pace`, offset-path cap)
  at those ticks, then the rule, then Stage 0 again. The engagement entry (Assess -> Pressure needs held-up
  evidence the comfort gap hides) must be redesigned with it.

### 6.15 The limiter found; S4 and S5; races; whole-design review (Opus)

**Planner telemetry** (`Driver::free_parts`: profile cap, corner margin, braking horizon, pace, offset-path
cap). "Free target below solo" in braking zones was a measurement artefact (the target always leads the
actual speed there, solo too). The real loss: in ordinary Following the **comfort-gap law** brakes the
follower harder than the lead into the corner to reopen its 0.4-0.9 s gap (s 1443-1453: target 39 against
free 44-47 m/s); it reaches the apex 5 m/s slower than solo and loses again on the exit. The same law
hides the "held up" evidence Pressure needs. (The "loses exactly its advantage per lap" measure of 6.13 is
circular for a car that never passes; dropped.)

**Rulings (Opus; frozen `sim-driver`; behind `set_attack_commits_enabled`, default off):**
- **S4:** the gap law never asks for less than the lead's own speed (`v_G >= v_lead`). Stage 0: the
  follower engages (Pressure and Attack most of the time at 1.5-2.5 s/lap), settles at 0.32-0.34 s
  (was 0.5-0.7 s), 15-29 attacks.
- **S5:** past its precomputed station an attack ends only when the lines actually meet (inside the half
  widths plus side clearance) or 150 m beyond it. Stage 0: first pass at 1.5 s/lap (braking 0.6/0.8), none
  at 1.0. Fixtures S-03/04/09/10 pass (S-04 on its first attack, no incident).
- I2 (late braking) re-tried with S4: no effect, reverted. S3 refuted (6.14).

**Exploration (seeds `0x0E20_0011..14`, S2 + S4 + S5, commits on; evidence `stage1-s4s5.txt`):**

| Seed | Attacks | Alongside | Passes (braking) | Pair contacts | Criteria failing |
|---|---:|---:|---|---:|---|
| 17 (mixed) | 506 | 10 | 4 (3) | 11 minor | 11, 2, 3 |
| 18 (mixed) | 522 | 18 | 1 (1) | 14 minor | 11, 12, 4 |
| 19 (R2) | 416 | 3 | 2 (0) | 13 minor | 11, 12, 2, 3 |
| 20 (R2) | 547 | 5 | 1 (0) | 9 minor | 11, 12, 2 |

Mean 2.0 passes per race (band 4-40); **incident criteria fail in all four** (limit 1 of 4). Lap-time rows
pass (median spread 1.3-1.8 %). Default races unchanged (test-fast 887/0).

**Whole-design review (two failures of revised Stage 1; stop rule).**
- What works now: the follower engages and attacks, and passes start to happen (S4, S5).
- What fails: an attacker commits about 500 times per race, from 6-14 m with no actual closing, and most
  attempts end in an abort near the lead: excursions (criteria 11, 12), rear-end touches (2), bunching (3).
  Real attackers commit rarely and only with a run; the commit rule here (potential pace `A_str`, any
  distance inside the tow window) is the mismatch, now exposed because the follower is close.
- Next (one rule, preregistered before any seed): **commit only with an actual run**: measured closing
  over the last 0.5 s at least `A_MIN` and a bumper gap small enough to reach overlap before the corner's
  braking point at that closing; otherwise stay in Pressure. Then Stage 0 (no worse at 1.5 s/lap), the
  fixtures, then exploration with the 6.12 rows. If that fails too, the safety model for an engaged pair
  needs its own contract (a racing-proximity mode), which is a design decision for the user.

### 6.16 R2 (commit only with an actual run): failed; the decision goes to the user

**R2 (Opus; behind the overtaking switch):** commit only if the closing measured over 0.5 s is at least
`A_MIN` and, at that closing, the overlap (gap + 1 m) is reachable before the next braking point. Stage 0:
attacks 12 and 6 at 1.5 and 2.5 s/lap (were 15-29), no pass (one before; single duels are noisy);
fixtures S-03/04/09/10 pass with no incident.

**Exploration (seeds `0x0E20_0015..18`; evidence `stage1-r2.txt`):** attacks 183-248 per race; passes 2, 4,
0, 1 (mean 1.75; band 4-40); pair contacts 4-17 (one major); incident criteria fail in 3 of 4 (mostly 11
and 12, excursions: attackers running wide).

**Second failure since the review of 6.15, so by its preregistered condition the next step is not
another patch.** What the evidence says, in one line each:
- The conversion of a pace advantage into a pass needs the follower close (S4 gives that) and an attack
  that ends only when the lines meet (S5); with both, attacks happen and some succeed.
- The current attack is a parallel offset line held through the corner; with the follower close, many
  attempts run wide or touch (criteria 11, 12, 2, 3), and a stricter commit rule (R2) cuts the attempts
  without cutting those failures enough.
- What is missing is the corner itself: an inside line that the attacker can actually drive (its own
  braking point and apex speed) and a lead that gives room or defends, i.e. study section 3's line family
  and defence, and a safety contract for two cars side by side through a corner (today's safety layers
  are built for single-file following and treat a car alongside as a hazard).

**Decision for the user (CLAUDE.md section 4: the next design changes the safety contract between
engaged cars and is a large, multi-subsystem change):**
- (a) Build the racing-proximity contract: line family (inside line with its own speed profile), the
  lead's room and one defensive move, and a safety rule for two cars side by side; new preregistration.
- (b) Stop overtaking v2 at the current state (everything behind the switch, default races unchanged),
  record the findings, and move to another phase.

### 6.17 Option (c): fewer, better attacks plus real pace gaps (Fable proposal; Opus APPROVED WITH NOTES, 2026-11-14)

The user asked Fable to weigh (a), (b) and (c) instead of choosing. Fable recommended (c); Opus checked the
key numbers against `stage1-r2.txt` (851 entries, 1 completion over 4 races) and `World::set_pace_bias`
(`world.rs:535`) and approved with notes.

**Why not (a) now:** the success row (completions/entries 10-70 %) is the binding one: 0.1 % (R2) and
0.1 % (S4+S5). About 98 % of attacks never reach overlap, and (a) acts after overlap; its small form (I2)
was refuted twice. Excursions scale with the attack count (about 2.5 % of attacks after removing the
baseline cluster at s 3738-3797, read as pit entry, an inference to check), so 50 attacks or fewer would
put them near 1.3 per race. The field's median spread (1.3-1.8 %) is below the passing threshold
(about 1.5 s/lap), so a pace-gap source is needed as well (6.12 Stage 3/4).

**Plan (each step with its falsifier):**
1. Attack ledger, no behaviour change (harness only): per attack kind, side, gap, metric and time-gap
   closing, `A_str`, `c_corner`, distance to the braking point, outcome, minimum `ds`; per excursion and
   contact: phase, side, clamp active, speed vs realised-line cap. Replay `0x0E20_0015..18` and Stage 0 at
   1.0/1.5 s/lap. *Falsifier:* digests differ from f6ae412.
2. Opus reads the ledger. *Falsifier for (c):* no commit-time predicate keeps at least 80 % of
   Q-reaching attacks while dropping at least 80 % of the rest; then report (b) and stop.
3. Selective commit (`engagement.rs`, frozen-crate gate 1): the predicate from step 2 (expected: inside
   side, run as time-gap closing, a larger measured advantage to retry at the same lead).
   *Falsifier:* the fixture rows below.
4. Realised-line speed cap (`planner.rs`, gate 2), only if step 1 shows excursions with the corridor clamp
   active and the speed above the cap (`kappa_path` sees only the parallel offset, `planner.rs:194-198`).
   *Falsifier:* Stage 0 excursions remain, or S-04 fails.
5. Pace gaps: first count tyre-age encounters (no code); then a per-stint driver pace offset set at stops
   through `set_pace_bias` on its own derived stream, sized inside the 3 % spread row, summed with the 6C
   pace mode in the wiring layer. *Falsifier:* fewer than 10 encounters per race with at least a
   1.0 s/lap advantage.
6. Exploration on `0x0E20_0019..1C` (control arm with the switch off, and on); retries `0x0E20_001D..20`,
   then `..21..24`.
7. Gate: two failures of the fixture threshold or of step 6 mean a whole-design review, default (b),
   reported to the user (no implementation of (a) without the user).

**Opus notes:** (1) randomness acts only on the cause (the stint pace offset), never on the result;
derived stream, no global RNG; (2) the pace offset changes the field only with the switch on, default
races stay bitwise; (3) the spread row stays at 3 % (the 4.5 % Pro/Am variant of 6.12 is the user's call);
(4) step 2 is a real gate: if the ledger finds no predicate, stop with (b), do not invent one.

**Preregistered rows.** Fixture: S-03, S-04, S-09, S-10 pass with no incident (S-09 no pass); Stage 0
braking 0.6/0.8: a pass within 5 laps at 1.5 and 2.5 s/lap, at most 2 attacks per 7 laps at 0.3 and 0.6,
no excursion at any delta; passing threshold at most 1.0 s/lap. Exploration (6.12 rows, unchanged):
passes 4-40 per race (mean); at least 40 % in braking zones or corner entry; completions/entries 10-70 %;
contact per attempt at most 10 %; major at most 0.5 per race; criteria 2/4/11/12 failing in at most 1 of 4
and no worse than control; retirements and stranded at most control mean + 0.5; per-car median spread at
most 3 %; mean (median - best) at most 2.5 s; settled Pressure gap median 0.25-0.50 s; same-pair swaps
within two laps at most 3; default races bitwise. Reported only: attack entries per race (expected 60 or
fewer), excursions by an engaged car, pace-offset encounters.

**Time:** no exploration wall time is recorded; one 60-min race costs about 1,270 s CPU (`run9/perf.txt`);
one code-to-4-races cycle took about 11 min (commit times 9ddcb4b to f6ae412). Expected 2-3 cycles plus the
ledger and control arm, about 1-1.5 h before acceptance; Fable's chance of passing within 3 cycles, about
40 %, is a judgement, not a measurement.

**Realism note (user, via the coordinating session, 2026-11-14):** the attack conditions must be the
cues a real driver uses (close enough in a braking zone, the inside free, the lead's mistake), not fitted
thresholds; a stint pace gap must have a real cause and size (tyre age, fuel load, driver form); after the
rows, look for scenes that look unnatural (sudden lateral moves, the same pair swapping repeatedly,
unnatural slowing). Criteria are not relaxed.

### 6.18 Step 1 ledger and the step 2 gate: (c) refuted; report (b) (Opus, 2026-11-14)

**Ledger** (harness only, `PB2_LEDGER=1`; replay of `0x0E20_0015..18`, digests identical to the R2 runs;
evidence `ledger-617.txt`, CSVs and scripts in `ledger-617/`): 849 attacks, 16 reached Q, 1 completion,
21 with contact, 13 followed by an excursion of the attacker.

**Gate (preregistered in 6.17 step 2): failed.** No commit-time predicate keeps at least 80 % of the
Q-reaching attacks while dropping at least 80 % of the rest. The best single (`dv <= 1.44 m/s`) keeps
81 % and drops 45 %; the best pair (`d_brake <= 300 m` and time gap `<= 0.35 s`) keeps 81 % and drops
65 %; both are fitted thresholds, which the realism note rejects anyway. The realistic cue fares no better:
of 546 braking-zone dives, 532 aborted and 6 reached Q.

**What the ledger shows:**
- Q-reaching attacks look like the others at commit: gap about 13-14 m, time gap 0.31 s, run 2.4 m/s,
  speed difference 0.7 m/s (others 1.3). The outcome is decided after the commit, not at it.
- The attacker almost never gets near overlap: median minimum distance to the opponent over an attack is
  9.5 m; median attack length 7.5 s (90th percentile 17 s).
- Unnatural repetition: the same pair attacks 48-99 times in one race (car 2 on car 1 in all four races).
- Contacts come from straight-kind attacks (20 of 21), not dives.

**Conclusion:** filtering commits cannot create overlap, which the attacker does not reach with a speed
advantage of about 1 m/s; by 6.17 step 2 the plan stops here and goes to (b). A pace-gap source alone
(6.17 step 5) is not covered by this approval: it changes the field, not the attack, and would need its
own decision.

### 6.19 Fable review of the 6.18 ledger: the approach binds; (a) recommended (Opus APPROVED WITH NOTES, 2026-11-14)

**Fable's reading (checked by Opus: car length 4.72 m, `DRAG_REDUCTION_MAX` 0.15, 20 of 21 contacts at
s 2893-2907):**
- The binder is the distance: commits start at a median 13.5 m centre (about 8.8 m bumper, the S4 settle
  at 0.32 s); overlap needs about 9 m, the median gain over an attack is 2.8 m (braking-kind 1.5 m,
  straight-kind 6.2 m).
- Dives collapse after the commit: their +1.75 m/s at commit is the lead braking first; the attacker has
  no later braking point of its own (the fastest third gains 4.7 m and reaches Q 0 times).
- Straight attacks commit with no speed advantage (median -0.01 m/s); their gain is the tow, which the
  attacker probably leaves at commit (lateral offset at closest approach 2.3-2.6 m against a wake
  half-width of about 1.7 m; an inference from `dt_at_min`).
- A pace gap alone is small: tyre age gives -1.15 to -1.39 s/lap for laps +3 to +6 after a stop
  (`phase-6c-strategy.md`), about 1.3-1.5 %, inside the 3 % row but only inside the pit window; fuel gives
  no gap between cars (no refuelling); the 6C pace mode about 0.7 s/lap. So the passing threshold must
  fall to about 1.0 s/lap, which is the approach problem again.
- Repetition: median 4.6 s between attacks on the same lead, 30 % re-commit at once; a driver's patience
  (no retry at the same corner unless closer than last time; after two failures in a lap, one lap in
  Pressure) is missing.
- Contacts: all 20 straight-kind contacts are commits 285-300 m before the hairpin braking point
  (20 of 237 there, 0 of 65 elsewhere), aborts merging back with partial overlap.

**Recommendation: (a), scoped to the approach and the dive** (engaged-pair proximity in the tow, an inside
line with its own braking point and apex speed, room at turn-in and an abort that tucks in behind while
any body overlap remains, patience memory); all in frozen `sim-driver`, behind the switch, `sim-vehicle`
untouched; no criterion relaxed; Pro/Am 4.5 % stays the user's call.

**Opus verdict: APPROVED WITH NOTES.** (1) The diagnosis is accepted. (2) Building (a) is a multi-subsystem
contract change and, by the coordinating session's instruction, is not started without the user; only
the harness-only checks below run now. (3) Realism rows to preregister with (a): attacks per pair per
race at most 12, per pair per lap at most 2, attack entries per race at most 60, re-commits on the same
lead within 10 s at most 5 %, share of attacks reaching Q at least 25 %, median minimum centre distance
over attacks at most 6 m, share of contacts from any one 100 m section at most 50 %, aborts with body
overlap 0; all 6.12 rows unchanged.

**Cheap check (harness only, digests unchanged), preregistered:** the follower placed in the lead's tow at
a 2.5 m bumper gap, rolling at the profile speed, current code (switch on), 10 placements along the
straight before the hairpin, at 1.0 and 1.5 s/lap advantage; record Q, completion, contact, excursion.
- Falsifier of "the approach binds": Q in fewer than 5 of 10 at 1.5 s/lap; then the corner part of (a)
  is the whole job and its scope grows.
- Falsifier of "(a) can be small": Q reached but more than 1 contact or excursion in 10; then the room
  and abort rule comes first.

**Cheap check result (`overtaking_placed.rs`, evidence `placed-619.txt`): Q in 0 of 10 at both 1.0 and
1.5 s/lap.** Placed 2.5 m behind in the tow, the follower stays close (minimum centre distance 4.8-7.0 m,
about 0-2 m bumper) but commits only 0-3 times per 90 s, and every dive aborts; no placement reaches Q.
The placement at s 2400 is an artefact (the spawn puts a car off the track at once: excursion, no attack;
the follower "ahead" there is not a pass). Contacts 0.
- The falsifier of "the approach binds" is met (Q in fewer than 5 of 10 at 1.5 s/lap): closing the gap
  is not enough; even from the tow the current attack cannot reach overlap. The corner part of (a) (an
  inside line with its own braking point and apex speed, room at turn-in) is the whole job, and its scope
  is larger than 6.19 scoped.
- By the coordinating session's instruction, (a) is not implemented without the user; reported.

### 6.20 (a) contract notes from the user's realism questions (Opus, 2026-11-14; (a) not started)

The user asked (1) that the lead's room must not look staged, and (2) whether backing off at any overlap
is realistic. The coordinating session's explanation and the corrections Opus found:

**Room is earned, not given.**
- Reference: the FIA F1 Driving Standards Guidelines (v4.1, 2025; guidelines, not regulations). For an
  inside pass, the attacker's front axle must be at least alongside the other car's mirror *before and at
  the apex*, and the car must be under control, not "dived in". For an outside pass, the attacker's front
  axle must be ahead of the defender's at the apex, and the car must make the corner within track limits.
  We use the same etiquette for GT.
- Correction 1: the coordinating session said "at turn-in". The guideline judges before and at the apex,
  so the condition is held from the lead's turn-in through the apex.
- Correction 2 (code differs): today the defender's room trigger is the qualifying overlap Q, which is
  the attacker's nose only 1.0 m past the lead's tail (`interaction.rs:450`, `risk.rs:33`). That is
  "barely overlapping", so room is given too early.
- (a) introduces the mirror condition M and uses it as the room trigger.
  - M: the attacker's front axle (nose - 0.98 m, `gt_proto_a` front overhang) is at least level with the
    lead's mirror.
  - The mirror is 1.9 m behind the lead's nose. This is an assumed value: the asset has no mirror station.
  - So M needs about 3.8 m of overlap past the lead's tail, not 1.0 m.
- With M, the lead keeps its natural line but leaves a car's width on the inside. Without M, it is the
  lead's corner: normal line, the door closes.
- The lead never moves to the outside unnaturally and never slows down deliberately.

**An abort is not "any overlap".**
- An attacker that has M at the braking point stays alongside.
- An attacker without M backs off.
- The 6.19 rule is about order: while the bodies still overlap lengthwise, the attacker never moves back
  sideways onto the lead's line. It brakes, drops behind, then moves over. That rule removes the cause of
  the 20 straight-kind contacts at the hairpin approach (6.19).

**Realism rows, preregistered with (a), in addition to 6.12 and 6.19:**

| Row | Limit |
|---|---|
| Room-obligation ticks in which M does not hold (from the lead's turn-in through the apex) | 0 |
| The lead's lateral deviation from its own solo line, away from the attacker, while holding room | ≤ 2.6 m (a car width plus 0.6 m clearance) |
| The lead's lateral speed away from the attacker while holding room | ≤ the 95th percentile of its solo lateral speed at that station |
| Defending ticks with the lead more than 2 m/s below its solo speed at the same station, while no body-aware bound binds it | ≤ 1 % |
| The lead's deceleration while defending | ≤ its solo deceleration at the same station + 1.0 m/s² (except when a body-aware bound binds) |
| Abort ticks with a lateral move toward the lead's line while \|ds\| < the sum of the half lengths | 0 |
| Attacks that held M at the braking point and then aborted | ≤ 10 % |

### 6.21 (a) the racing-proximity contract (Opus, 2026-11-14; the user said go; preregistered before any run)

**Evidence that fixes the parts (placed-check trace, `PLACED_TRACE=1.5:2`):**
- On the straight the follower sits 14-17 m centre behind: the pair time gap `0.20 - 0.10 r` holds it
  there, and the S4 floor stops at the lead's speed, so it cannot close further in the tow.
- A straight attack pulls out at once, loses the tow, and gains nothing: the pace limit `v_pace` binds
  both cars, with about 1 m/s between them.
- At the hairpin the parallel attack offset is clamped by the track. The reference line already runs at
  the inside edge at the apex, so the lateral gap shrinks to about 0.6 m. The lines meet and the attack
  aborts at 8-9 m centre.

**Parts (all behind `set_attack_commits_enabled`; default races bitwise):**
- **T, closing in the tow.** In Pressure, at a power-limited station, the pair time gap is
  `H_TOW_S = 0.05 s` (bumper `D0 + 0.05 v`, about 5 m at 60 m/s): a driver tucks in on the gearbox.
  Safety is unchanged (`v_safe`, ruling A).
- **P, pull out late.** A straight-kind commit is allowed only when the next braking point is within
  `T_PULL_S = 2.0 s` (`v * 2 s`). Dives are unchanged.
- **I, an inside line with its own speed profile.** A derived trajectory (`Trajectory::derived`). In each
  braking zone it moves to the inside white bound (the corner's curvature sign; corridor half-width
  already included), starting from `L_IN_M = 120 m` before the braking point. It holds there to the
  apex, then returns to the reference by the exit (smoothstep ramps). Everywhere else it equals the
  reference. Its own `SpeedProfile::generate` gives its own braking point and apex speed. In Attack and
  Alongside on the inside, the attacker's lateral target is this line, its speed limit is this profile,
  and the late-braking factor applies as now.
- **M, room earned (6.20).** The defender holds a room obligation only while M holds, from its turn-in
  through the apex. M means the attacker's front axle (its nose minus 0.98 m) is at or ahead of the
  lead's mirror (the lead's nose minus 1.9 m). That is, the attacker's nose is no more than 0.92 m behind
  the lead's nose (centre `ds <= 0.92 m` for equal cars). `MIRROR_FROM_NOSE_M = 1.9` is an assumed
  value. With room, the lead's lateral target is no further inside than the attacker's `t` plus the
  required clearance, and never further outside than that. Room adds no speed cap.
- **A, abort order.** In Abort, while `|ds| < sum_hl + 1 m`, the lateral target holds (no move toward the
  lead's line). The speed target is at most the lead's speed minus 1 m/s until the bumper gap is
  positive by 1 m; then the checked return.
- **Pt, patience.** No new commit on the same lead within the same braking zone after an abort. The next
  commit on it needs a bumper gap at commit at least 1 m smaller than the failed one, or a lap since.
  After two aborts on the same lead within one lap, no commit on it for one lap.

**Order and checks (each a falsifier; stop rule applies):**
1. T+P, then the placed check. Falsifier: at 1.5 s/lap the median bumper gap at the hairpin braking
   point is above 3 m.
2. I, then the placed check. Falsifier: M reached in fewer than 5 of 10 at 1.5 s/lap.
3. M, A and Pt, then fixtures S-03/04/09/10 and the placed check; then exploration `0x0E20_0019..1C`
   (two mixed and two R2 races, arm All, control arm with the switch off). All rows of 6.12, 6.19 and
   6.20 apply, unchanged.
4. Two failures under this contract mean a whole-design review by Opus. The user is asked only to relax
   a criterion or to accept a failing row.

### 6.22 6.21 check 1 failed (failure 1 under 6.21); T2 (Opus)

**Check 1 (T and P):** the bumper gap when the follower reached the hairpin braking point had a median of
19 m at 1.5 s/lap; the falsifier fires above 3 m.
- The placed run is too short. It covers about one lap from a placement, and the first corner after the
  spawn throws the follower back.
- The discriminating rerun is the Stage 0 duel (7 laps, `STAGE0_DELTA=1.5`, new `BZ` lines). The follower
  holds at about 38 m bumper (0.6-0.75 s) at the hairpin braking point on every lap.
- PHASES: within 1.5 s the follower spends 15,524 ticks in Assess and 3,045 in Pressure. Pressure was
  entered 5 times and released 5 times.
- In Assess the gap law is still the comfort gap (0.4-0.9 s), which the S4 floor holds. T acts only in
  Pressure, so it never gets a chance.
- Straight loss (0.87 s/lap) is mostly "not reached": the car is power-limited after a slower exit at a
  larger gap.

**T2 (Opus):** with the switch, a follower engaged with its lead in Assess races it as in Pressure: the
pair time gap, and the tow gap at a power-limited station. Real reason: a faster driver who has caught a
car and is sizing it up closes onto its gearbox; the comfort gap is for cars that are not racing.
Safety is unchanged.

**Preregistered check:** Stage 0 at 1.5 s/lap. T2 holds if the median bumper gap at the hairpin braking
point over laps 3-7 is at most 3 m. Otherwise this is failure 2 under 6.21, and Opus reviews the whole
design.

### 6.23 T2 failed (failure 2 under 6.21); whole-design review (Opus)

**T2 result (Stage 0, 1.5 s/lap):**
- Bumper gap at the hairpin braking point, laps 3-7: 20.7, 28.4, 14.7 and 27.7 m (median about 24 m).
- Pressure was never entered: 33 Assess entries, 32 dropped.
- v_safe binds on 14.6 % of braking ticks (mean cut 7 m/s); before T2 it was 5.6 %.
- T2 is reverted. T and P stay (behind the switch; sim-driver 346 tests pass). T acts only in Pressure.
- Note: the 3 m threshold of 6.21 check 1 sits below T's own law (`D0 + 0.05 v` is 5 m at 60 m/s). The
  next checks derive their thresholds from the law.

**Review: what the evidence now says, end to end:**
1. **Single file.** In line behind a slower car, the follower's in-path bound (`v_P`, or `v_S`) needs
   about `D0 + v tau` of room under braking, about 14 m bumper at 60 m/s. A faster car directly behind
   is held in the braking zone. That is real: nobody out-brakes the car directly ahead. Closing harder
   in line (T, T2) cannot be the fix.
2. **The pass must start off the lead's path before the braking point.** Out of path, the in-path bound
   no longer applies. The attacker can sit 0-3 m behind, alongside the lead, and brake later.
3. **What stops that today is the conflict bound `v_X`.**
   - `v_X` is armed from the commit until Q (`engagement.rs:1316`). It keeps the attacker able to stop
     behind the lead at the conflict station (the apex).
   - Between equal cars this means braking as if the attacker would have to slot in behind. So the dive
     gains at most about 7 m (trace: 15 to 8 m centre), and M needs the centre gap at or below 0.92 m.
   - In the trace `v_X` binds during both dives (`vx_bind` counts up while `v_safe` is close to `vF`).
4. **The parallel offset is clamped at the apex** (6.21). Room by M is the counterpart: with M the lead
   stays wider; without M the attacker backs off.

**Decision (Opus): the next part is the side-by-side safety rule, which (a) covers:**
- **V (commitment by M).** After a dive commit, the attacker predicts with its own braking (the late
  braking factor) whether it reaches M by the lead's turn-in.
  - If it does, `v_X` is replaced by the side-by-side bounds: lateral clearance, and track limits
    through the inside path cap.
  - If it does not, `v_X` stays and the attack ends by A (abort order).
- **M and A as in 6.21.** The speed cap of the corridor-clamped inside path uses the clamped path's own
  curvature, which Fable flagged: `planner.rs:194-198`.
- This is a safety contract change in frozen `sim-driver` (`engagement.rs`, `interaction.rs`,
  `planner.rs`). It is gated here by Opus, and everything stays behind the switch.

**Preregistered check (new count under this revised contract):**
- The placed check at 1.5 s/lap, with the follower released at 2.5 m bumper in the tow.
- V holds if M is reached in at least 5 of 10 placements, with no contact and no excursion in more than
  1 of 10.
- A second failure means stopping and reporting.

### 6.24 V check failed (failure 1 under 6.23); V2 (Opus)

**What was implemented (behind the switch):**
- V: a predicted M waives `v_X`.
- The M counter `m_reached`.
- M as the room trigger (`room.rs`, mirror rule): the obligation is held only while M holds.
- A: an Abort that still overlaps keeps 1 m/s below the lead until the bumper gap is +1 m.
- sim-driver tests: 346 pass.

**Result:** placed check at 1.5 s/lap, M in 0 of 10 (the gate is at least 5).

**Trace (`PLACED_TRACE=1.5:4`):**
- **Hairpin dive.** V waives `v_X` for 60 ticks, but the attacker gains only about 2 m under braking
  (13.7 to 11.6 m centre). Its own free target binds: `v_pace`, the profile times the driver's pace scale
  of about 0.95, equals `vfree` through the braking zone.
- **The prediction is inconsistent with what the attacker does.** It assumes the attacker brakes late to
  the lead's apex speed. In fact the planner keeps the attacker at 95 % of the limit profile the whole
  way, so it never brakes later than its normal lap.
- **Straight-kind attack (s 982-1300).** `v_X` binds for about 200 ticks on the straight while the
  attacker is 5.5 m centre behind and 3 m to the side. It holds the attacker at the lead's speed until
  the attack aborts. This is a realism defect, reported here and not fixed in this step.

**V2 (Opus, one causal variable):** with the switch, an attacker in Attack or Alongside drives at the
limit for the move: pace scale 1.0, while the corner margin and the late-braking factor stay. The real
cue is that a driver going for a gap pushes to the limit of the car; a pass is not made at 95 %.

**Preregistered check:** the same placed check. Pass if M is reached in at least 5 of 10 placements at
1.5 s/lap, with contact or excursion in at most 1 of 10. A failure is failure 2 under 6.23: stop and
report.

**V2 result: M in 0 of 10 at 1.5 s/lap; Q in 1 of 10; contact or excursion in 1 of 10.** This is failure 2
under 6.23, so the work stops here and is reported.

**What stays and what was reverted:**
- V and V2 are reverted; their hypotheses are refuted.
- Kept behind the switch: T, P, the M room trigger, A, and the `m_reached` counter.
- None of these has been run in a race. The switch-off paths are unchanged by construction, and
  sim-driver passes its 346 tests. test-fast has not been rerun.

**What the evidence says now:**
- With `v_X` waived and the pace at the limit, the attacker still gains only a few metres at the hairpin.
- Between two copies of the same car with braking skill 1, the attacker's own braking cannot find the
  about 10 m it needs from the tow to the mirror line.
- In this model a pass needs one of two things:
  - a real braking or traction difference: tyre age, braking skill, or the lead's mistake under
    pressure;
  - a run built on the previous corner's exit, which the field's pace spread (1.3-1.8 %) rarely gives.
- Deciding which of these to add, or to stop, changes the project's direction and is the user's call.

### 6.25 Fable review after 6.24: convert the run on the straight (W) (Opus APPROVED WITH NOTES, 2026-11-14)

**Fable's reading.** Opus checked the key facts:
- The race grid draws braking skill from U(0.4, 0.9) (`sim-session/src/lib.rs:141`).
- The tow factor is `Cd^(-1/3)` (`planner.rs:293-299`).

The findings:
- 6.24 is half right. Equal braking cannot find the 9-10 m in the braking zone. But real equal-car
  passes get those metres before the braking point, from exit momentum and the slipstream.
- The model has the tow (about +3.3 m/s at 60 m/s) but never converts it. Straight commits start at a
  median speed difference of -0.01 m/s.
- The two harnesses pin braking skill at 1.0, while the field spans 0.4-0.9. On paper:
  - the mean adjacent pair gains about 2.5 m at the hairpin, and the extreme pair about 9 m;
  - tyre age gives about 2 m (pit window only);
  - the lead's pressure mistake opens the apex rather than giving a braking gain;
  - the run (exit momentum plus tow) gives about 10 m.
- Straight-line `v_X` defect (an inference to be confirmed by trace): `s_x` is latched at commit and S5
  lets the attack run on past it. Once the lead is past `s_x`, `conflict_step` returns 0, so `v_X`
  becomes an in-path following bound against a car that is not in path.

**Recommendation W** (one causal variable each, behind the switch, 3 Opus gates in `sim-driver`):
- **W1.** While the attack continues past `s_x`, re-anchor `s_x` each tick to the next station where
  the two lines come within `required`.
- **W2.** In Attack or Alongside at a power-limited station, the pace scale is 1.0. Nobody lifts on a
  straight when alongside.
- **W3.** In Pressure at a power-limited station, with the braking point near and the commit side free,
  there is no gap regulation; `v_safe` stays. This replaces P's fixed 2 s.
- If W's own checks fail twice: stop (b).

**Opus notes:**
1. W2 is V2 restricted to power-limited stations; V2 at all stations was refuted for M, so W2 is judged
   only with W3.
2. W3 must keep every hard bound (`v_safe`, ruling A). It removes only the soft gap law.
3. The first check is harness-only and decides the scope.
4. No criterion is relaxed, the 3 % row stays, and default races stay bitwise.

**First check (preregistered):** Stage 0 with `STAGE0_BRAKING=0.4,0.9` (lead and follower at the field's
extremes), at 1.5 and 1.0 s/lap, current code, with `m_reached` per lap.
- If M is reached on at least 3 of laps 3-7 at 1.0 s/lap, 6.24 holds: do W1 only, and race T/P/M/A with
  pressure mistakes on.
- If M is reached on fewer than 2 of laps 3-7 at 1.5 s/lap, differences inside the field's range do not
  convert, and W is the job.
- Results in between: Opus decides from the trace.

**Rows:**
- 6.12, 6.19 and 6.20 unchanged.
- W1: `v_X`-binding ticks while the bodies are laterally clear and the lines are not within `required`
  before the lead's turn-in: 0.
- W2 + W3, in the placed check at 1.5 s/lap:
  - median speed difference at a straight commit at least +1.5 m/s;
  - M in at least 5 of 10 placements;
  - contact or excursion in at most 1 of 10.
- Stage 0, braking 0.6/0.8: a pass within 5 laps at 1.5 s/lap, and a threshold of at most 1.0 s/lap.

### 6.26 W results: W1 kept, W2 and W3 failed and reverted; stopped (Opus, 2026-11-14)

**First check:** Stage 0 with braking skill 0.4 for the lead and 0.9 for the follower, current code.
- At 1.5 s/lap: M on 0 of laps 3-7. The follower settles at 0.29 s (11-13 m bumper at the hairpin
  braking point) and makes 7 attacks, with no Q.
- At 1.0 s/lap: no attack.
- Per 6.25, W is the job.

**W1 (kept, behind the switch).** While the attack runs on past `s_x`, the conflict station is
re-anchored to the next meeting of the lines.
- Trace `PLACED_TRACE=1.5:4`: `v_X` binds 41 ticks before the original station and none after; before W1
  it bound about 200 ticks along the straight.
- The attacker now gets Alongside on the straight, to a 2.65 m centre gap 3 m to the side.
- The 6.25 W1 row is met in the sense intended (no binding once the station has passed).

**W2 + W3 (reverted).**
- Placed check at 1.5 s/lap: M in 0 of 10, Q in 2 of 10, contact or excursion in 3 of 10 (two new
  excursions).
- No straight-kind commit at all; every commit was a dive, at +1.4 to +3.9 m/s.
- Stage 0 at 1.5 s/lap: no pass with braking 0.4/0.9 (15 attacks) or 0.6/0.8 (4 attacks).
- So the W2 + W3 rows and the Stage 0 row fail.

**Trace of the best attempt (per tick, s 1286-1379):**
- Alongside at a 2.6-2.9 m centre gap, 3 m to the side, 1.2 m/s faster.
- At s 1336, `v_safe` from the lead binds: the in-path predictor sees the lead's line turning in toward
  the attacker. The attacker drops back and aborts.
- That is the 6.20 rule working as intended. Without M it is the lead's corner, and the attacker backs
  off without contact.
- It was about 1.7 m short of M. Alongside on the straight and out of the tow, two equal cars differ by
  only about 1.2 m/s (power-limited).

**Conclusion:**
- The behaviour now looks like racing: tow, pull out, alongside, the lead turns in, the attacker backs
  off. But no pass completes between equal cars at 1.5 s/lap.
- The missing 1.7 m needs a real straight-line or exit-speed difference. That is the direction question
  6.24 raised, which is the user's call.
- Under the switch this leaves: T, P, M room, A, W1, and the `m_reached` counter. None has been run in a
  race. Switch-off paths are unchanged by construction, and sim-driver passes 346 tests.

### 6.27 A real speed difference: car character (Fable design; Opus APPROVED WITH NOTES, 2026-11-14)

**Fable's finding.** Both duel harnesses spawn `variant_params(0)` for both cars. So 6.19-6.26 measured
A against A. The real straight-line difference already exists in the assets. Opus checked
`docs/phase-5-car-variation-results.md` at pace 1:

| Car | Top speed (m/s) | Best lap (s) |
|---|---|---|
| A | 55.54 | 97.52 |
| B | 56.59 | 97.00 |
| C | 54.90 | 97.75 |

- B is 1.69 m/s faster than C (6.1 km/h). This is a GT/BoP-style character spread: a low-drag car
  against a high-downforce one.
- The spread is 0.75 s per lap (0.77 %), already inside the measured field spread of 1.4-1.9 %.
  No new spread is added; the 3 % row holds and 4.5 % is not needed.
- No frozen-crate gate is needed and no new randomness. Encounters come from the existing strategy and
  pit streams.
- Tyre age stays the realistic source of encounters, with no code.
- The lead's exit mistake under pressure is held in reserve: a new stream `exit_mistake`, controls only,
  one sim-driver gate.

**Opus notes:**
1. All-A races (R2) get nothing from this. If the race rows pass only on mixed fields, whether the mixed
   field is the product, or the reserve is needed for R2, goes to the user. It is not relaxed silently.
2. The car specs are not enlarged. A larger difference would no longer be real-sized and would push
   passes onto the straight, which works against the 40 % braking-zone row.
3. The success row (completions/entries 10-70 %) is the likeliest failure. It is judged as preregistered.

**First check (preregistered).** The placed check with the switch on and the same driver pace for both
cars (0.3), with `PLACED_SPECS=lead,follower`. Rows over the 9 valid placements (s 2400 is the known
artefact):

| Case | Lead, follower | Row |
|---|---|---|
| (i) | C, B | M in at least 5; contact or excursion in at most 1 |
| (ii) | A, B | reported |
| (iii) | C, A | reported |
| (iv) | B, C | control: no pass |

If (i) reaches M in fewer than 2, a real-size straight-line difference does not convert: stop the spec
route and go to the reserve. Then Stage 0, B behind C, needs a pass within 5 laps.

### 6.28 6.27 check result: the spec route is falsified; reserve E (Opus)

**Result:** placed check, both drivers at pace 0.3.

| Lead | Follower | Attacks | M |
|---|---|---|---|
| C | B | 0 | 0 |
| A | B | 0 | 0 |
| C | A | 0 | 0 |
| B (control) | C | 0 | 0 |

Contact or excursion appears in 1 of 10 in each pair, and it is always the s 2400 artefact.

- Trace (C ahead, B behind): after the spawn transient, B sits 38-44 m centre behind C for the rest of the
  lap and never closes into the tow.
- At real size (0.75 s/lap, +1.69 m/s at top speed), the car difference does not even bring the follower
  close within a lap.
- By 6.27 the falsifier fires (M in fewer than 2), so the spec route stops. The specs are not enlarged.

**Reserve E, an exit mistake under pressure (Opus gate: APPROVED, behind
`set_pressure_mistakes_enabled`):**
- Cause: a pressured driver over-drives the entry and is late on the throttle.
- Trigger: at the end of a braking zone (the apex-to-exit event), with the same pressure level and
  probability law as step 4.
- Effect: throttle held at 0 for 0.2-0.4 s.
- Randomness: its own stream `exit_mistake`. Controls only; the physics decides the cost.

**Preregistered check:**
- Stage 0, A against A, braking 1/1, at 1.5 s/lap, with mistakes on (`STAGE0_PMISTAKE=1`).
- E holds if there is a pass within 7 laps and a lap with M.
- If not, the reserve has failed too, and per 6.27 the recommendation is to stop (b), reported to the
  user.
- Mistakes are rare events, so a single duel is a weak test. That weakness is accepted and recorded
  here before the run.

**E result:**
- Stage 0, A against A, at 1.5 s/lap with mistakes on: no pass, M never reached, and lead mistakes 0.
- The follower holds 22-38 m bumper behind, about 0.6 s. That is outside the lead's pressure window, so
  the cause never occurs.
- E is reverted: it never fired and is unverified. The harness keeps `STAGE0_PMISTAKE`, `PLACED_SPECS`
  and the lead-mistake count.

**Stop (b), as preregistered in 6.27 and 6.28.**
- Within real-sized differences (car character 0.75 s/lap, braking skill 0.4-0.9, tyre age), no pass
  converts in the duel harnesses.
- A faster car does not even close into the tow: it settles 0.3-0.6 s behind.
- What remains open is a direction question for the user:
  - accept the current state behind the switch, or
  - allow larger differences than real-sized; for the lap-time spread this means the 4.5 % row.
- Behind the switch: T, P, the M room rule, A and W1. None has been raced. The switch-off paths are
  unchanged, and sim-driver passes 346 tests.

### 6.29 Pro/Am (user: widen the skill spread; spread row 3 % to 4.5 %, nothing else relaxed). Fable design, Opus APPROVED WITH NOTES (2026-11-14)

**Design (Fable):**
- **Field.** 16 Pro drivers keep today's draws. 8 crews are Pro-Am: the Am driver draws pace U(0.15,
  0.35), braking U(0.25, 0.50), cornering U(0.3, 0.6), consistency U(0.3, 0.6), error rate U(0.2, 0.4)
  and reaction time U(0.25, 0.40).
  - Stream: `derive("pro_am").derive("crew:NN")`, drawn once at field construction.
  - Driver change at the car's own mandatory stop (GT sprint format), through a new `Driver::set_model`
    (gate G1).
- **Size.** Mean Am against mean Pro is about 2.2-2.4 s/lap (about 2.5 %); the extreme pair about 3.7 s
  (about 4.1 %). This is inside 4.5 %, would fail 3 %, and matches the GT3 Pro/Bronze gap of roughly
  1.5-3 s (from memory; not sourced in the repo).
- **Grid, deterministic.** Am starters are ids 20-23; Pro-Am crews with a Pro starter are ids 10, 13, 16
  and 19.
- **The 6.28 issue (follower settles 0.3-0.6 s back).**
  - The comfort gap explains part of it, and it was measured with braking 1.0/1.0.
  - With a braking gap (0.4/0.9) the follower already settles at 0.29 s and attacks (6.26). No gap-law
    change is needed.
  - Reserve G3: widen the lead's pressure window from 0.6 to 1.0 s.
- **Patience Pt (6.21, gate G2) comes before any race.** Attack-count rows are the highest risk.

**Opus notes:**
1. The 4.5 % row applies to Pro/Am runs only. Other rows are unchanged.
2. Pt is implemented and checked before the first race.
3. A real-world size reference is needed in the results document. Fable's figure is from memory.
4. If the first check passes only at 3.0 s/lap, that pushes against the 4.5 % margin. That goes back here
   and is not enlarged silently.

**First check (preregistered, harness only):** Stage 0 with `STAGE0_BRAKING=0.35,0.75` at 2.0, 2.5 and
3.0 s/lap, plus 0.3 s/lap as the control.

| Result | Meaning |
|---|---|
| Pass within 5 laps at both 2.0 and 2.5; settled gap at most 0.40 s; no contact or excursion; no pass at 0.3 | Pass |
| No pass at 2.5 | Falsifier: Pro/Am inside 4.5 % does not convert; stop (b) |

**Result (evidence `proam-629.txt`): the falsifier fires.** No pass at 2.5 s/lap, and none at 2.0 or 3.0
either.

| s/lap | Settled gap | Attacks | Q | M | Contact |
|---|---|---|---|---|---|
| 2.0 | 0.24 s | 12 | 1 | 0 | 0 |
| 2.5 | 0.28 s | 8 | 0 | 0 | 0 |
| 3.0 | 0.23 s | 12 | 1 | 0 | 0 |
| 0.3 (control) | 1.09 s | 0 | 0 | 0 | 0 |

The control has no pass, as expected. By the preregistration, the Pro/Am route stops (b); nothing was
implemented (G1, G2).

**What this adds (Opus).** A follower 3 s/lap faster, with braking skill 0.75 against 0.35, sits 0.23 s
behind for 7 laps, attacks 12 times, and never gets its front axle to the mirror. In real racing that
gap passes within a lap or two. So the blocker is no longer the size of the difference; it is
structural:
- the in-path bound under braking;
- the attack geometry, a parallel offset clamped at the apex (the inside line I of 6.21 was never
  built);
- the mirror rule's turn-in back-off.

Further widening the spread would not help. The next direction (build the inside line and its dive, or
stop overtaking v2) is the user's call.

### 6.30 Fable review: the three causes are one chain; one scripted check, then stop unless it passes (Opus APPROVED WITH NOTES)

**Fable's reading:**
1. **The in-path bound under braking is correct.** It sets the starting distance: in Pressure the
   follower enters the hairpin zone 7-14 m bumper back. M needs the bumper gap plus 3.8 m.
2. **The clamped parallel offset is the root of the attack failure.** A conflict station always exists
   before the apex, so `v_X` stays armed until Q.
3. **The mirror back-off follows from M not being earned.**
4. **A braking difference and an attacker free of `v_X` have never been run together.** V and V2 ran with
   braking skill 1.0 for both cars.

Building I is 5-6 Opus gates in `sim-driver` (a large frozen implementation). Fable's estimate of the
chance of the full target is 5-10 %; 11 preregistered pass rows have failed since 6.17.

**Opus verdict: APPROVED WITH NOTES.** Opus checked that `World::set_lateral_offset_target` and
`driver_mut_for_tests` are public. Notes:
1. Run only the scripted check below; do not build I.
2. To keep the upper bound clean, the follower starts already pulled out to the inside (not in the lead's
   path), 5 m bumper back.
3. The follower's commits are off, so it has no `v_X`.
4. The lead has the switch on (mirror room, A).

**Scripted check (preregistered, harness only, 0 gates):**
- Lead: pace 0.3, braking 0.35. Follower: braking 0.75, at pace 0.795 (2.5 s/lap) and 0.947 (3.0 s/lap),
  the 6.29 calibration.
- The follower is placed 5 m bumper behind and +3 m to the inside of the left hairpin. The lead is at
  s 3040 to 3130 in 10 m steps, 0.9-2.5 s before the braking point at 3188. Both cars roll at the
  profile speed. The follower's lateral target holds +3 m until s 3350.
- M is computed in the harness: centre `ds <= 0.92 m` and lateral gap of at least a car width, before
  the lead passes s 3300.

| Outcome | Row |
|---|---|
| Pass | M in at least 5 of 10 at 2.5 s/lap; no contact; excursion in at most 1 |
| Falsifier | M in fewer than 2 of 10 at 3.0 s/lap: no attack logic can pass in the braking zone; stop (b) |
| In between | Opus reads the trace; building I still means stopping to report (large frozen implementation) |

**Result (`scripted_inside_dive` in `overtaking_placed.rs`; evidence `scripted-630.txt`): the pass row
is met.**

| Case | M | Contact | Excursion |
|---|---|---|---|
| 2.5 s/lap | 10 of 10 | 0 | 0 |
| 3.0 s/lap | 10 of 10 | 0 | 0 |
| Control (equal drivers, `SCRIPT_CONTROL=1`) | 0 of 10 | 7 | 0 |

- At 2.5 s/lap, M comes at the lead's station 3216-3256 (before the apex), 2.5-3.1 s after the
  placement.
- In both delta cases the follower ends about 30 m ahead (minimum `ds` about -30 m): a completed pass on
  the inside with no contact.
- `v_safe` from the lead never binds.
- The control has the same pace and braking as the lead (0.3/0.35). The minimum centre gap is 3.7-4.7 m,
  and `v_safe` binds from about s 3280.
- So the check discriminates: the pass comes from the braking-skill gap, not from the setup.

**What this shows.** With the attacker already on the inside and no `v_X`, a real Pro/Am braking gap
(0.75 against 0.35) earns M before the lead's turn-in every time.

The missing parts are the attack logic, not the physics or the safety bounds:
- moving to the inside before the braking point (today's parallel offset is clamped at the apex);
- `v_X` armed until Q (it should give way when M is earned, which is V of 6.23).

**Caution from the control.** With the follower held on the inside without M (scripted, no abort), the
lead turned in and touched it in 7 of 10 placements. The harness's contact test is a coarse box test.
- Real rules make this the attacker's fault: without M it must back off. A covers that, but it has not
  been raced.
- Whether the lead's side clearance should still avoid the car is a safety question to settle before
  any build.

**Stop (instruction).** Building I and V is a large implementation in frozen `sim-driver` (5-6 Opus
gates), so the work stops here and is reported. Fable's estimate for the full target along this
direction was 5-10 % before this check; the check removes its first risk (about 40 %).

### 6.31 Building I and V (user: "Build I and V", 2026-11-14). Opus contract, preregistered

**What 6.30 says the attack lacks.** The scripted follower used a plain +3 m offset from the reference
line, clamped at the apex like today's attack line, and it passed. So geometry is not the binder. The
differences from a real attack are:
1. It was already off the lead's path before the braking point.
2. It had no `v_X`.

**V (restore from 6.23 and keep it, behind the switch).** With the live switch, a dive predicted to reach
M by the conflict station waives `v_X`, using the 6.23 kinematic prediction with the lead's expected
braking. Without that prediction, `v_X` stays, and the abort order A applies.

**I (minimal form, behind the switch).** The attack side is the inside of the next corner, committed
before the braking point:
- a straight commit (P: within 2 s of the braking point);
- a dive commit in the dive window.

The offset is the larger of today's `attack_offset` and a fixed inside offset of 3.0 m from the
reference (`I_INSIDE_OFFSET_M`), clamped by the corridor as now. A separate inside profile is not built:
6.30 showed it is not needed for M.

**Checks (in order; stop rule applies, and each failure is reported):**
1. `natural_inside_dive` (placed harness).
   - Setup: lead pace 0.3 and braking 0.35; follower braking 0.75 at 2.5 s/lap (pace 0.795); the
     follower's own attack logic on.
   - Placement: in line, 12 m bumper behind (the measured Pressure gap), lead at s 2700-2880 in 20 m
     steps.
   - First run on the current code as a baseline, then with V, then with V+I.
   - Row: M in at least 5 of 10, a completed pass in at least 5 of 10, contact or excursion in at most
     1 of 10.
   - Control (equal drivers): no pass.
2. Stage 0 at braking 0.35/0.75: a pass within 5 laps at 2.0 and at 2.5 s/lap; no pass at 0.3.
3. Races need the Pro/Am field (driver change, `Driver::set_model`, gate G1) and Pt (gate G2). They come
   after 1-2 pass, with all 6.12, 6.19 and 6.20 rows (spread 4.5 % for Pro/Am).

**Results (evidence `vi-631.txt`):**

| Check | Result | Row |
|---|---|---|
| Natural placed, baseline | 1 attack in 10, Q once, M 0 | fail |
| Natural placed, V+I | the same | fail |
| Stage 0, V only (braking 0.35/0.75) | bitwise identical to 6.29; the prediction never fired | fail |
| Stage 0, V+I, 2.0 s/lap | V fired (278 ticks); 14 attacks, Q 1, M 0, no pass | fail |
| Stage 0, V+I, 2.5 s/lap | V fired (464 ticks); 14 attacks, Q 1, M 0, no pass; one spin | fail |
| Stage 0, V+I, 0.3 s/lap | no attack | control holds |

- The natural harness gives the engagement too little time to build Pressure from a spawn, so Stage 0 is
  the measure.
- The 2.5 s/lap spin: during an Abort at s 1500-1550 the attacker drifted 5-8 m wide of the lead and
  spun (mode Recovering), and finished more than 500 m back.

**Reading (Opus).**
- With V and I the attacker gets alongside (bumper 1 m, 3 m to the side at s 1310) but still short of M.
  The lines meet and it aborts.
- The scripted pass of 6.30 needed the attacker pulled out 5 m behind before the braking point of the
  long straight into the hairpin. The real attack seldom reaches that state.
- The new incident is an abort run wide, the excursion class the 6.17 cap was meant for.

**Decision.**
- This is failure 1 under 6.31 on the main row (Stage 0 pass), with a new incident. By the stop rule,
  the hypothesis "V and I convert the Pro/Am braking gap" is refuted in the natural duel. V and I are
  reverted; the harness `natural_inside_dive` and `STAGE0_TRACE_ALL` stay.
- The next patch would be a third gate (the clamped-path speed cap) on a chain with 12 failed
  preregistered rows since 6.17. Opus does not see an evidence-backed single next fix that reaches M.
- Overtaking v2 stops here and is reported. What remains behind the switch: T, P, the M room rule, A
  and W1.

### 6.32 Whole review (Fable, user's instruction): root cause F1 and F2; plan A (Opus APPROVED WITH NOTES, 2026-11-14)

**F1, structural: no commit can fire before the braking point.**
- The P gate (`engagement.rs:1061`) needs the braking point within `2 v`.
- The transition fit (`engagement.rs:1108`) needs `d_start >= l_trans + v`. `l_trans` is about 2.4 s of
  travel (`docs/phase-4-traffic-avoidance.md:432`), so the fit needs about `3.4 v`.
- Opus checked: P (`v * T_PULL_S`, 2 s) and the fit (`l_trans + v * T_COMMIT_MIN_S`) cannot both hold.
  Straight commits have been dead code since 6.21.
- R2 needs closing that the gap law and the in-path bound forbid (5,501 no-advantage refusals against 14
  attacks in `vi-631`).
- So every attack starts in line, inside the braking zone, after the lead has braked. It then has to make
  a 2.4 s lateral move under braking while bound by the lead, `v_X` and the fit gates.
- 6.30's scripted pass started in exactly the state the natural attack cannot reach. 6.31 changed only the
  offset size and `v_X`, not the commit timing, so it is not evidence against the 6.30 state.

**F2, physical: equal braking cannot gain the 9-13 m.** This explains the equal-driver rows (6.19,
6.24, 6.26, 6.28). Even with F1 fixed, passes will come almost only from Pro/Am-sized braking gaps.

**The safety bounds are sound.** The fault is that the only way out of "able to stop behind" requires
closing, and that state forbids it.

**Plan A: a set-up move.**
- From Pressure, pull out to the inside 3-3.5 s before a heavy braking zone, using a learned per-corner
  braking advantage as the cue.
- Then V, A and Pt as before. The lead does nothing new; the 6.20 rows are untouched.
- Cost: 4 sim-driver gates, plus G1 for the Pro/Am field.

**Opus notes:**
1. Run only the 0-gate scripted check below.
2. If it fails, stop overtaking v2 for good.
3. If it passes, building A is a large frozen implementation, so stop and report before it.
4. The F2 limit (passes only between Pro/Am-sized braking gaps) is told to the user plainly.

**Check (preregistered; extends `scripted_inside_dive`).** Lead pace 0.3 and braking 0.35; follower
braking 0.75 at 2.5 s/lap (pace 0.795).

| Case | Setup | Falsifier |
|---|---|---|
| (i) | Already at +3 m, starting bumper gap 8, 11 or 14 m | M in fewer than 5 of 10 at 11 m |
| (ii) | In line at 10 m bumper; the +3 m target set when the lead is 3.5 s before the braking point at s 3188 | M in fewer than 5 of 10 |

- In (ii) the follower's commits are off, so the comfort gap law acts while it is in line. That biases (ii)
  low, so (i) is read first.

**Result (evidence `setup-632.txt`):**

| Case | Starting bumper gap | M | Contact | Excursion |
|---|---|---|---|---|
| (i) already at +3 m | 8 m | 10 of 10 | 0 | 0 |
| (i) | 11 m | 10 of 10 | 2 | 0 |
| (i) | 14 m | 10 of 10 | 7 | 0 |
| (ii) in line, pull-out 3.5 s before | 10 m | 0 of 10 | 0 | 2 |

- (i): at 14 m, M comes late, with the lead at s 3265-3275 near the apex. The contacts are coarse box hits
  as the lead turns in; in some placements the follower finishes level instead of ahead.
- (ii): the follower never gets closer than it started (minimum centre gap 7.5-14 m). The comfort gap law
  holds it while it is in line, and the 2.4 s lateral move uses up the window.

**Verdict (Opus).** The preregistered falsifier fires on (ii). Its caveat (the follower's commits are off,
so the comfort gap law acts) was recorded before the run, and it is confounded.

What the two cases show together:
- A Pro/Am braking gap converts from any in-line gap up to 14 m, if the attacker is already off-line
  before the braking point.
- With today's planner the pull-out from line takes too long to reach that state.

Contacts rise when M comes late, near the lead's turn-in. That is a safety risk for any build: room
reaches the lead's view only when M has been held before turn-in, and this must be checked.

**Stop and report**, as the instruction asks, whatever the result. The next step, a faster pull-out (the
planner's `l_trans` for an attack) plus plan A's commit, is frozen work in sim-driver.

### 6.33 Plan A contract (Fable APPROVED; the user made Fable's decisions final, 2026-11-14)

**User decisions (relayed by the coordinating session):**
- Proceed with plan A.
- Proceeding with 6.32 (ii) on the falsifier is accepted knowingly.
- Fable's designs and gates need no Opus approval; Fable's judgement counts as the CLAUDE.md §2 and
  frozen-crate gate.

Everything sits behind `set_attack_commits_enabled`, and the Pro/Am field has its own opt-in. Switch-off
paths stay bitwise, and the lead gets no new behaviour.

**Changes:**

**S0, harness.** `SCRIPT_SPAWN_AT_TRIGGER=1` spawns the follower 10 m bumper behind, in line, at the
trigger. `SCRIPT_T_BEFORE` sets the trigger at 3.5, 3.0 or 2.5 s before the braking point. This removes
the comfort-gap confound of 6.32 (ii).

**L, a fast lateral move for attacks (`planner.rs`).**
- `attack_transition_length` is `compute_l_trans` with the preview constraint at
  `N_PREVIEW_ATTACK = 1.8` (spin boundary about 2.2); the lateral-acceleration constraint is unchanged.
- At 72 m/s a 3 m move takes about 96 m (1.3 s); a GT driver pulls out in 1-1.5 s.
- `Planner::set_fast_transition`, used only on the tick a set-up commit issues its target.

**SU, the set-up commit (`try_attack`, live switch only).**
- Cue: a per-zone memory of the peak `v_free - v` while bound by the lead in Pressure. The cue holds when
  that peak is at least `B_SETUP_MPS = 1.5` for the next zone.
- Heavy zone: a profile drop of at least 25 m/s.
- Window: `l_att + 1.5 v <= d_start <= 3.5 v`, not in a zone, and a power-limited straight with a felt
  wake.
- Bumper gap in `(0, 10]` m.
- Bypasses the drive/`A_MIN` check, R2, P and the old fit. Keeps dwell, view, geometry, traffic, the
  conflict station, two-wide and bail-out.
- Inside side only. Offset `max(|attack_offset|, 3.0)`.

**V (fresh design).**
- `s_d`, the lead's turn-in, is the first station after the braking point with `|kappa_ref| >= 0.004`.
- Each tick, the lead is predicted with the Mirror model `pair_k_b(risk)` and the ego with its own pace
  and braking.
- `v_ok` holds when the predicted centre gap at the moment the lead reaches `s_d` is at most
  `ego_hl - opp_hl + 0.92 - 1.5`.
- `v_X` is off while `v_ok` holds, and re-arms at once when it fails with `ds > sum_hl`.

**TI, the late-M safety rule.**
- Trigger: the lead passes `s_d`, or is within 1.0 s of it with `!v_ok` and `ds <= sum_hl`, and M is
  not held.
- Then Abort, with the drop at `ABORT_DROP_TURN_IN_MPS = 3.0`.
- Room: the lead creates a new room entry only before its own `s_d`.

**Pt, patience.**
- No repeat on the same opponent in the same zone within half a lap.
- The next commit needs a bumper gap 1 m smaller than the failed one, or a lap since.
- Two aborts within a lap: nothing for one lap.

**G1.** `Driver::set_model`, and the Pro/Am field of 6.29 behind `PB2_PROAM=1`.

**Test hook.** `Driver::force_setup_attack_for_tests`.

**Order and checks.** Cars: lead pace 0.3 and braking 0.35; follower braking 0.75 at 2.5 s/lap.

| Step | Check | Pass | Falsifier |
|---|---|---|---|
| 0 | S0 at 3.5 s | recorded only | none |
| 1, L | sweep: 3 m move at 50, 60, 72 m/s with reaction 0.15, 0.25, 0.40 | no spin or excursion; overshoot <= 0.3 m | sweep fails: use 2.2; fails again: keep 2.5 |
| 1, L | S0 with the fast move | M >= 5/10 at 3.5 s | M < 5/10: stop, Fable reviews |
| 2, cue | Stage 0 Pro/Am at 2.5, plus controls (0.3; 1.0/1.0 at 1.5) | `zone_adv` >= 1.5 for Pro/Am and < 1.0 for the controls; `s_d` in 3230-3265 | any miss: one constant revision by Fable |
| 3, SU+V+TI+A | (a) scripted with the hook, gap 8/11/14 | 0 contacts in 30; every run without M at `s_d` aborts and ends behind; M >= 6/10 at 8 m; control 0 M and 0 contacts | any contact: safety row, stop |
| 3, SU+V+TI+A | (b) Stage 0 at 2.0, 2.5, 0.3 | pass within 5 laps at 2.0 and 2.5; none at 0.3; no contact, excursion or spin; setup and waived counts > 0 | no pass at 2.5 |
| 4, Pt | Stage 0 again; S-03/04/09/10 | step 3 holds; at most 2 attacks per lap on the pair; S-09 no pass; fixtures pass | any miss |
| 5, G1 | unit test that `set_model` equals a fresh driver; default races bitwise; test-fast | all pass | any miss |
| 6, races | `PB2_ATTACK=1 PB2_PROAM=1`, seeds `0x0E20_0019..1C`, control arm off | the rows below | any row |

**Race rows.**
- 6.12, 6.19 and 6.20 rows unchanged, with the spread row at 4.5 % for Pro/Am.
- New safety row: contacts in attacks whose M came after the lead's `s_d` = 0.

**Stop rule.**
- A failed check stops the run; the trace goes to Fable, who decides and preregisters the next fix.
- Two failures on the same step mean a whole-contract review by Fable.
- A contact in 3(a), or a new class of incident, means that step's code is reverted.
- Constants change only by Fable's preregistered revision.
- The user is asked only to relax a row or to accept a failing one.

### 6.34 Plan A steps 0-1: step 1 failed, stopped for Fable (2026-11-15)

Evidence: `plan-a-step1.txt`.

**Step 0 (S0, record only).** Follower in line, 10 m bumper behind, spawned at the trigger and pulled out
at once. No run reached M.

| Trigger before braking | M | Contact |
|---|---|---|
| 3.5 s | 0 of 10 | 0 |
| 3.0 s | 0 of 10 | 8 |
| 2.5 s | 0 of 10 | 10 |

**Step 1 (L) sweep.** Rows: no spin, no excursion, overshoot at most 0.3 m.
- Fast move at `N_PREVIEW_ATTACK` 1.8: 8 of 12 fail (overshoot up to 0.82 m).
- Fallback 2.2: 5 of 12 fail.
- The normal transition (2.5) itself fails 3 of 12 (overshoot 0.30-0.47 m at reaction 0.15 s).
- No spin or excursion anywhere.

Per the contract (fails again: keep 2.5), L stays at 2.5. The fast-move code and hooks remain, and are
identical to the normal path.

**Step 1 row: failed.** S0 at 3.5 s with L at 2.5 gives M 0 of 10 (the gate is at least 5).

**Trace (S0 at 3.5 s, placement 0).**
- At the spawn the follower is in the lead's path at 14.7 m centre. `v_safe` from the lead binds from
  0.4 s while the lead slows from 59 to 53 m/s. The follower drops to 47 m/s while moving out.
- The follower is clear laterally at 2.0 s, 21 m behind, but now 6 m/s slower. It is power-limited and
  cannot recover.
- At 2.5-2.7 s, `v_safe` and the gap law bind again (`v_gap` 48 m/s) as the lead's line converges. The
  follower ends 36 m back.

So pulling out from line costs more than the move gains: the in-path bound brakes the follower during
the move.

**Stop.** The stop rule hands the next decision to Fable. Fable's usage limit was reached (resets
2026-11-17), so the work stops here and is reported. Nothing past step 1 was implemented (SU, V, TI,
Pt, G1).

### 6.35 Fable decision after 6.34: harness correction H; C1 fails (failure 2 of step 1) (Fable APPROVED)

**Decision (Fable).** The S0 row was confounded by a spawn artefact. The lead spawned at 0.97 of the
profile speed, above its own pace target, and braked at about 15 m/s² right at the pull-out. Fable found:
- the in-path bound behaved correctly;
- the 2.5 s re-bind was the comfort gap law.

The correction is tests-only (H, `SCRIPT_STEADY=1`): both cars spawn at the lead model's own steady speed
(a solo run from 400 m before).

Preregistered:
- **C2** (already at +3 m): pass if M >= 5/10 at 11 m and the control has no M.
- **C1** (in line, pull-out 3.5 s before): pass if M >= 5/10 with 0 contacts. A miss is failure 2 of
  step 1 and triggers a whole-contract review.

**Results (evidence `plan-a-h.txt`).**

H validity row: in the first second the lead's speed moves 1.02-1.06 m/s (row: 1.0), with peak
deceleration about 3.0 m/s². After 1 s it is +0.2 m/s over the spawn speed. This is a residual settle dip
(6 m/s before H), recorded as a near-miss.

**C2 passes; plan A's premise holds.**

| C2 bumper gap | M | Contact |
|---|---|---|
| 8 m | 10 of 10 | 0 |
| 11 m | 10 of 10 | 8 |
| 14 m | 7 of 10 | 10 |
| control | 0 of 10 | 7 |

**C1 fails** (falsifier: M below 5, or any contact).

| C1 trigger | M | Contact | Counts toward the row |
|---|---|---|---|
| 3.5 s | 1 of 10 | 4 | yes |
| 3.0 s | 8 of 10 | 1 | record only |
| 2.5 s | 6 of 10 | 4 | record only |
| 3.5 s, gap 14 m | 1 of 10 | 3 | record only |

**C1 trace (3.5 s, placement 0).**
- With steady spawns the follower holds exactly 14.65 m centre down the straight: equal speeds,
  power-limited.
- It is fully out at 3 m by 1.8 s and `v_safe` stays infinite on the straight.
- In the braking zone (lead s 3197 and on, 3 m to the side), `v_safe` from the lead binds and the gap law
  is finite (`v_gap` 42 m/s). The attacker brakes with the lead and never gains.
- So the lead's predicted line toward the apex still conflicts with an attacker 3 m to the side but not
  alongside.

**This is failure 2 of step 1, so a whole-contract review by Fable follows** before any patch. Contacts
are high wherever M comes late (C2 at 11 and 14 m, C1), which TI must answer.

### 6.36 Fable whole-contract review; step 1a diagnostic; step 1b P (Fable APPROVED)

**Review (Fable).** The early latch has one mechanism:
- the in-path predictor caps closing time at 2 s at equal speed;
- it leaves only about 0.7 m of lateral slack;
- a lead drifting toward the apex therefore enters the predicted path of an attacker 3 m to the side;
- the gap law then follows.

This is correct for ordinary traffic, and a defect for a deliberate inside set-up. Convergence at the apex
belongs to `v_X`, V and TI.

Revised step 1:
- **1a:** tests-only diagnostic.
- **1b:** P. For the latched opponent only, while the ego holds a set-up offset (2 m or more) and before
  the opponent's turn-in (reference curvature at its station below 0.004), its predicted overlap does not
  put it in path. Its current overlap still does.

Fable moved the 0-contact clause of C1 to step 3, where TI exists, because a scripted follower cannot
yield. **This is the user's decision** if they count it as relaxing a criterion.

**1a results (evidence `plan-a-p.txt`): all three predictions held.**

| Case | Prediction | Result |
|---|---|---|
| 2981, early latch | predicted overlap from the lead's brake onset, closing time 2 s, not overlapping now | held |
| 2984 | never predicted | held |
| C1 at +4 m | latch gone | held: M 10 of 10 |

The late group (2960) has the same predicted term. It flickers on during the pull-out, the gap law binds
(`v_gap` 37-41), and the follower slows early. It is not a separate cause.

**1b results (P behind the switch; harness `SCRIPT_SWITCH_ON=1` keeps the follower's switch on with
commits paused, test hook `pause_attack_commits_for_tests`).**

| Check | Row | Result |
|---|---|---|
| C1 at 3.5 s | M >= 8 of 10 | M 7 of 10, contacts 6 |
| C1 at 3.0 s | M >= 8 of 10 | M 9 of 10, contacts 1 |
| C1 at 2.5 s | M >= 8 of 10 | M 9 of 10, contacts 2 |
| contacts after an M before the lead's `s_d` (3266) | 0 | 0 in all three |
| control (switch on) | unchanged from 6.35 | M 0 of 10, contacts 10 (6.35: 7) |
| default races | bitwise | P is off without the switch (by construction; sim-driver 346 tests pass) |

- Attribution: the same C1 with the switch on and P disabled gives 5 of 10 at 3.5 s and 8 of 10 at 3.0 s,
  so P adds 2 at 3.5 s.
- C2 is unchanged (10, 10 and 7 of 10).
- The control row changed, but the harness changed as well (follower switch on), so the comparison is
  confounded.

**Verdict.** At 3.5 s the row is neither passed (>= 8) nor falsified (< 5), so the next step is Fable's
decision under the stop rule.

### 6.37 Fable decision on 1b: diagnostic 1c; reading D1 (Fable APPROVED)

**Decision (Fable).** 1b is neither passed nor falsified, and counts as failure 1 of the revised step 1.

1c is a tests-only diagnostic with one read-only hook (`Driver::p_debug`: `release_predicted`, `v_X`,
mirror pair, lead). Preregistered readings:
- D1: the gate is off at the bind, so revise the gate term only.
- D2: the gate is on and another route binds.
- D3: the late group is a pull-out cost.

The control was also run with the switch on and P disabled.

**Results (evidence `plan-a-1c.txt`): D1.** At 2981 the bind starts at 3.7 s (lead s 3186). At every tick
the trace shows:
- `release_predicted` None;
- engagement belief None and engagement target None;
- the lead set by the predicted term (not overlapping now);
- `v_X` infinite and no mirror pair.

The scripted follower pulls out at once and never follows long enough to form an engagement belief, so
P's gate (latched opponent, from the belief) never opens. The same holds at 2960 (late group) and 2972.

So the 1b C1 numbers did not exercise P at these placements. The production set-up commit (SU) starts
from Pressure, where the belief exists.

Control: switch on with P disabled gives contacts 10, the same as with P. The change from 6.35's 7 comes
from the harness switch, not from P.

**Next:** Fable revises the gate term.

### 6.38 Fable: keep P's gate, harness R; R validity misses (Fable APPROVED)

**Decision (Fable).** The gate stays.
- `obs.target_offset_m` is 0 in every race, and give-way offsets go through `scenario_offset`, so a
  gate on the in-path lead would add a branch that only tests reach.
- The fix is tests-only harness R (`SCRIPT_RUNIN=1`): both cars spawn in line 160 m before the pull-out
  station, at steady speeds, switch on, commits paused. The offset is set when the lead reaches the
  station.
- Validity row at the pull-out tick: belief `Some(lead)`, and centre gap 14.65 ± 1.0 m. If fewer than 8
  placements are valid, the row is not judged; that is a harness miss returned to Fable.

**Results (evidence `plan-a-r.txt`): harness miss.**

| Trigger | Valid placements | M (all) | Contacts | Contacts after an early M |
|---|---|---|---|---|
| 3.5 s | 0 | 1 of 10 | 10 | 0 |
| 3.0 s | 1 | 1 of 10 | 10 | 0 |
| 2.5 s | 1 | 1 of 10 | 4 | 0 |

- During the run-in the follower drifts back to 16-31 m centre gap at the pull-out. That is the
  Assess comfort gap; Pressure did not form.
- Some placements have no belief at the pull-out.
- Gate misses: 1 tick (the pull tick) where a belief exists, and 78-84 where it does not.

The C1 row is not judged; back to Fable.

### 6.39 Step M and harness R2: step 1 passes; P not the reason (Fable APPROVED plan, results)

**Fable's plan.**
- Step M measures the real pull-out state in Stage 0 (Pro/Am at 2.5 s/lap, follower commits paused,
  10 laps, stations 2981/3008/3036).
- Harness R2 (`SCRIPT_LIVE=1`): spawn 150 m past the turn-in, run one lap, pull out at `x_k` from the
  real Pressure state.
- Validity row: Pressure on the lead, gap inside the step-M band ± 1 m, follower within 0.5 m of the
  line.

**Step M (evidence `plan-a-m.txt`).** At 2981 the follower is in Pressure on 8 of 9 measured laps (lap 1
is Assess). Pressure centre-gap bands: 2981 9.6-20.7 m, 3008 10.6-20.2 m, 3036 11.5-19.7 m. The follower
is within 0.4 m of the line and about 2-3 m/s slower than the lead at these stations.

**R2 C1 (evidence `plan-a-r2.txt`).** All rows met.

| Row | Result |
|---|---|
| Validity (per trigger) | 10 of 10 |
| M at 3.5 / 3.0 / 2.5 s | 9 / 10 / 10 of 10 (row: at least 8) |
| P's gate | exercised: one miss tick, the pull tick itself |
| Contacts after an M before `s_d` | 0 |
| Control | M 0 of 10, 0 contacts |
| C2 | unchanged: 10, 10, 7 of 10 |
| Default races | no production diff in this step; sim-driver 346 tests pass |

**Step 1 passes.** Contacts are 2 per trigger, and none comes after an early M. The 0-contact clause of
C1 was moved to step 3 (TI), and that move is still the user's decision.

**Attribution.** With P disabled, C1 at 3.5 s also gives M 9 of 10. In the real Pressure state the early
latch of 6.35-6.36 does not occur, so P is not what makes step 1 pass. Fable decides at step 3 whether P
stays.

### 6.40 Step 2 (cue measurement, harness only): miss (evidence `plan-a-cue.txt`)

The measure is the per-lap peak of `v_free - v` for the follower in the hairpin zone (s 3188-3266), on
ticks in Pressure bound by the lead.

| Run | Peak `v_free - v` | Row | Result |
|---|---|---|---|
| Pro/Am 0.35/0.75 at 2.5 s/lap | 11.9-12.7 m/s | >= 1.5 | pass |
| Control 0.35/0.75 at 0.3 s/lap | never bound (no Pressure) | < 1.0 | trivially met |
| Control 1.0/1.0 at 1.5 s/lap | 3.4-6.5 m/s | < 1.0 | fails |
| `s_d` | 3266 | 3230-3265 | misses by 1 m |

Reading: `v_free - v` in a braking zone is dominated by the target leading the actual speed (the 6.14
artefact), not by a braking-skill difference. So this measure does not discriminate.

By the contract a miss gets one constant revision by Fable. The cue's definition is in question, so this
goes back to Fable.

### 6.41 Cue redefined (CUE2) and `s_d` constant (Fable APPROVED); CUE2 fails, failure 2 of step 2

**Decision (Fable).**
- CUE2: `zone_adv` = own braking onset (solo) minus the lead's observed onset, in metres. The onset is
  the first station after s 2900 where the speed falls 2 m/s below its running maximum.
- Valid only in Pressure on the lead at a centre gap of 25 m or less.
- SU's threshold becomes `B_SETUP_M = 10` m.
- Rows:
  - Pro/Am: valid on at least 3 laps, every valid lap at least 10 m.
  - 1.0/1.0 control: at least 1 valid lap, every valid lap below 5 m.
  - 0.3 control: no valid lap, or every valid lap below 5 m.
- `s_d` single constant revision: `S_D_LEAD_M = 6` m before the curvature threshold, giving 3260. This is
  a design constant, not a pass criterion. It is also used in P's gate and in the harness.

**R2 rerun at `s_d` 3260: holds.** M 9/10/10 of 10, all valid, contacts after an early M 0, control 0.

**CUE2 (evidence `plan-a-cue2.txt`): fails.**

| Run | Laps valid | `zone_adv` | Row | Result |
|---|---|---|---|---|
| Pro/Am 0.35/0.75 at 2.5 s/lap | 6 | 5.5-6.0 m (gap 15-20 m) | >= 10 m | fail |
| Control 1.0/1.0 at 1.5 s/lap | 0 (gap 46-53 m) | -0.9 to -2.7 m | >= 1 valid lap | fail |
| Control 0.35/0.75 at 0.3 s/lap | 0 (gap 67-81 m) | 11 m | no valid lap | pass |

Reading: the onset is set by entry speed as well as braking skill. The faster Pro (pace 0.795) arrives
faster and starts braking earlier than the slower one (pace 0.273), so the onset difference understates
the braking gap.

This is the second failure of step 2, so a **whole-contract review by Fable** follows.

### 6.42 Whole-contract review after step 2 failure 2: drop the skill cue (Fable APPROVED WITH NOTES)

**Decision.** Step 2 closes as "no cue": `B_SETUP_*` and the zone memory are deleted. Proximity already
separates the cases in the evidence:
- Pro/Am centre gap at the zone is 15-20 m, and R2 pull-outs from 12-21 m give M 9/10/10.
- The equal-braking control sits at 46-53 m and the 0.3 control at 67-81 m, so neither would fire SU.

What is not proven: equal pairs that do get close in a race. V cannot stop them, because
`pair_k_b(risk)` mirrors the ego's own risk. Those attempts must end in a clean TI abort and stay bounded
by Pt, which is now a tested row.

**Fallback cue (record only now, one use).** The lead's observed deceleration ratio
`(v1^2 - v2^2) / (2 ds)` between s 3215 and 3245, over the ego's own profile value at the same stations.
On the braking curve this does not depend on entry speed.

**Revised steps** (all behind the switch; default races bitwise at every step).

- **SU**
  - Pressure on the lead; heavy zone (profile drop of at least 25 m/s).
  - Window `l_att + 1.5 v <= d_start <= 3.5 v`.
  - Centre gap at most 21 m (the step-M band; this replaces bumper `(0, 10]` and is a design constant).
  - Inside side only; `v_ok` predicted true at the commit tick.
  - Otherwise as 6.33; P stays as is.
- **V, TI, G1:** as 6.33, with `s_d` at 3260.
- **Pt (revised)**
  - Per opponent and zone: after n consecutive commits that ended without M at `s_d`, no commit for `2^n`
    laps (capped at 16); reset when M is held at `s_d`.
  - Two aborts within a lap: nothing for one lap.

| Step | Check | Pass | Falsifier |
|---|---|---|---|
| 3a | R2 with the hook: Pro/Am at 3.5/3.0/2.5 s, plus an equal-braking arm (1.0/1.0) forced at 15 m centre | 0 contacts in 40; every run without M at `s_d` aborts and ends behind; M >= 8/10 per Pro/Am trigger; abort-lateral row 0 | any contact: revert the step code, stop |
| 3b | Stage 0 at 2.0, 2.5, 0.3, and 1.0/1.0 at 1.5 | pass within 5 laps at 2.0 and 2.5; none at 0.3; no contact, excursion or spin; equal arm 0 contacts and at most 2 attacks per lap; deceleration ratio logged | no pass at 2.5 |
| 4, Pt | Stage 0 over 20 laps (all four arms); S-03/04/09/10 | step 3 holds; at most 2 attacks per lap and 12 per pair; S-09 no pass; the fixtures pass | any miss |
| 5, G1 | `set_model` equals a fresh driver; default races bitwise; test-fast | all pass | any miss |
| 6, races | `PB2_ATTACK=1 PB2_PROAM=1`, seeds `0x0E20_0019..1C`, control arm off | 6.12, 6.19 and 6.20 rows unchanged (spread 4.5 %); contacts in attacks with M after `s_d` 0; attacks per pair at most 12 per race and 2 per lap; M-at-braking-point-then-abort at most 10 % | any row |

**Preregistered fallback.** If only the attack-count rows fail (3b, 4 or 6) and the safety rows are clean,
V uses the deceleration ratio instead of the Mirror `k_b`, and the run restarts from 3b.

**Stop conditions:**
- a contact in 3a;
- no pass at 2.5 in 3b after the fix cycle;
- step 6 failing the passes row with every safety row clean. That is F2's limit, which is reported and
  returned to the user.

**Notes for the user:**
- The move of C1's 0-contact clause to step 3 is still the user's open decision. Step 3a now carries it
  as 0 contacts in 40 runs.
- Expected outcome under F2: passes only Pro-on-Am, on the inside, at heavy braking zones. Fable makes no
  estimate of reaching 4-40 per race.

### 6.43 User decision: contact row of step 3a (2026-11-15)

The user's question: an attacker takes a risk of contact, so is "0 contacts" a realistic criterion?

Decision (the user's own words, "40回中1回まで", up to 1 in 40):
- The move of C1's 0-contact clause to step 3 is approved.
- Step 3a's contact row changes from 0 in 40 to **at most 1 in 40 (2.5 %)**. This is a criterion change
  the user approved.

Reason: in real racing, a share of attacks ends in contact. This row checks that the back-off mechanism
works, not that contact never happens.

Unchanged:
- the race contact row (at most 10 % per attempt);
- the major-incident row (at most 0.5 per race);
- every other row.

### 6.44 Step 3 implemented (SU, V, TI behind the switch); 3a: SU never fires

**Implemented in `engagement.rs`, behind the live switch:**
- `try_setup`: the 6.42 conditions, with the offset at least 3 m inside.
- `predict_v_ok` (V), with the lead on the Mirror `pair_k_b(risk)` model and the ego on its own pace and
  `self_k_b`.
- V and TI in `attack_step`, with `s_d` 6 m before the curvature threshold.
- `ABORT_DROP_TURN_IN_MPS` 3 m/s for TI aborts.
- New `AttackEnv` fields `self_pace` and `self_k_b`.
- Counters: setup entries, waived ticks, turn-in aborts, refusals by reason.
- The room's "only before its own `s_d`" gate is not implemented yet.
- No test hook was needed: the R2 harness lets the follower's own logic commit (`SCRIPT_NATURAL=1`).
- sim-driver passes its 346 tests.

**3a (evidence `plan-a-3a.txt`, Pro/Am, live R2): SU fired 0 times.** Refusal counts per placement:

| Gate | Refusals |
|---|---|
| Zone or gap | 0-780 |
| Heavy zone or too far | 595-1569 |
| Fit (`d_start < l_att + 1.5 v`) | 300-380 |
| `v_ok` | 0 |
| Geometry | 0 |
| Two-wide | 0 |

Only the old dives fired (1-3 per placement, M 1 of 10).

**Cause:** with L at 2.5 (6.34) the move takes about 2.4 s, so `l_att + 1.5 v` is about 3.9 v, beyond the
3.5 v upper limit. The window is empty by construction. 6.33 sized it for the fast move (1.3 s), which
failed its sweep.

This is a contract contradiction, so it goes back to Fable.

### 6.45 SU window time-only (Fable APPROVED WITH NOTES); 3a rerun: failure 2 of 3a

**Decision (Fable).** SU's window becomes `2.5 v <= d_start <= 3.5 v` (`T_SETUP_MIN_S` 2.5), which is step
1's tested range. The fit term is deleted.

**Rerun (evidence `plan-a-3a-2.txt`, live R2, `SCRIPT_NATURAL=1`).** In live mode the spawn does not
depend on the trigger, so the three Pro/Am sets are identical runs: 10 unique runs.

Refusals per placement:

| Gate | Pro/Am (lead 0.35, follower 0.75) | Equal braking (1.0/1.0, Pro/Am pace gap) |
|---|---|---|
| Closer than 2.5 v | 166-287 | 23-321 |
| `v_ok` | 64-88 | 8-102 |
| Geometry | 0-25 | 0-34 |
| SU commits | 0 in 10 | 3 in 10 |

- Pro/Am: M 1 of 10, from an old dive.
- Equal braking: each of the 3 SU commits waived `v_X` for 5-10 ticks, then aborted at turn-in (TI). No
  contact, and the attacker ended behind each time; M 0 of 10.
- The equal-braking arm is valid: it reaches a 15-20 m centre gap.

**Reading.** V's lead prediction uses the Mirror model at `pair_k_b(risk)` (the ego's own risk). It does
not know the lead's real, weaker braking. So V predicts no M for the Pro/Am pair (where a pass would
work), but does predict it for a strong-braking equal pair (where it does not), which TI then aborts
cleanly. That inverts the intended selection. It is the case 6.42's preregistered fallback (V on the
lead's observed deceleration ratio) was written for.

This is failure 2 of 3a, so a whole-contract review by Fable comes before any patch. The safety finding
stands: TI's back-off worked in all 3 commits (0 contacts).

### 6.46 Fable review of 3a failure 2; D1 diagnostic (Fable APPROVED WITH NOTES)

**Correction to 6.45 (Fable).**
- The Pro/Am block holds two different sets, not identical runs. Pro/Am SU commits are 2 in 20, equal
  braking 3 in 20.
- `v_ok` refuses about equally in both arms, and every commit lost `v_ok` within 3-10 ticks and aborted
  at turn-in.
- One Pro/Am run at s_lead 3437 (set 3.0) had an excursion, unreported in 6.45.
- No sign error: in `MirrorTable::v_mb` a higher `k_b` means later braking and more speed.

**D1 (read-only telemetry `EngagementStatus::v_debug`, harness `SCRIPT_VD=1`; evidence
`plan-a-d1.txt`).**

| Item | Pro/Am | Equal braking |
|---|---|---|
| Refused ticks | 1808 | 1929 |
| ... of them with `k = None` (horizon) | 0 | 0 |
| Hairpin prediction rows | 739 | 736 |
| ... with `v_ok` true | 208 | 136 |
| Predicted ego gain (`xe - xc`), median | 13.9 m | 12.8 m |
| Predicted gap, median (threshold -0.6) | 1.2 m | 1.3 m |
| `p_c` | 0.874 | 0.873 |

- `pair_k_b` (0.94) and `self_k_b` (0.983) are the same in both arms.
- The realised travel cannot be compared, because the follower mostly stayed in line without a commit.
- The engagement's `s_d` lies about 15 m beyond the harness `s_d` (3260): the two are computed from
  different scans.

**Reading.**
- Fix A (horizon) is excluded.
- V's prediction is the same for a lead braking at 0.35 and one at 1.0. Its lead model carries no
  information about the lead's real braking (`pair_k_b` comes from the ego's risk, `p_c` is the same in
  both arms). So V cannot select the Pro/Am case.
- Under D1's rule this points to the lead part (fix B, lead), though the ego/lead split itself was not
  measurable. Back to Fable for the decision.

### 6.47 Fable: fix B-lead gated by step 0; step 0 misses (Fable APPROVED WITH NOTES)

**Decision (Fable).**
- `s_d` design value is 3260. It is computed by one shared function: `turn_in_station`, scanning from
  the zone start; SU uses it now.
- Step 0 is a harness-only observation of the car ahead's braking in heavy zones:
  - perceived speeds, 5-tick means at `zs + 0.35 L` and `zs + 0.80 L`;
  - `a_obs` over the mean planning deceleration gives the ratio;
  - `k_obs = ratio / p_c^2`, clamped to [0.25, 1].
- Only if step 0 separates the arms does V use `k_obs` for the lead.

**Implemented as telemetry only:** `EngagementMachine::observe_braking`, `brake_obs_last` in the status,
harness `SCRIPT_OBS=1`. sim-driver passes its 346 tests.

**Step 0 (evidence `plan-a-obs.txt`, hairpin zone, valid observations).**

| | Pro/Am (lead braking 0.35) | Equal (lead braking 1.0) |
|---|---|---|
| Valid observations | 19 | 20 |
| Ratio | 0.855-0.884 | 0.943-0.975 |
| `k_obs` | 1.0 (clamped) | 1.0 (clamped) |

| Row | Result |
|---|---|
| Within-arm range of `k_obs` <= 0.15 | met (ratio ranges about 0.03) |
| max(Pro/Am) < min(equal) - 0.15 | missed: the ratio gap is only 0.06, and `k_obs` saturates at 1.0 in both arms because `p_c^2` (about 0.77) is below the ratio |

- The ratio separates the arms consistently, but by much less than the row asks.
- Braking skill 0.35 against 1.0 changes deceleration by only about 13 %, which is the planner's
  0.80-1.00 lerp. The braking difference is real but small; most of the Am's loss is pace (an earlier,
  softer approach).
- The engagement-vs-harness `s_d` comparison did not print (a NaN comparison in the harness log), so the
  alignment is not verified.

**Step 0 misses**, so V is unchanged, and the result goes back to Fable.

### 6.48 V removed as a gate; 3a: failure 3, plan A closes (Fable APPROVED WITH NOTES)

**Decision (Fable).**
- (b), a V threshold revision, is rejected: it would be tuning to the result.
- SU commits on proximity only. A set-up attack waives `v_X` until TI.
- TI's early clause uses the measured closing (C): the current perceived closing, extrapolated over the
  lead's time to `s_d`, must reach M's longitudinal condition.
- Pt is implemented (per opponent and zone, `2^n` laps; two aborts in a lap block one lap).
- V's prediction is telemetry only.
- Stop rule: Pro/Am M below 8/10 with the safety rows clean is failure 3 of 3a. No further patch; plan A
  closes as F2's limit.

**3a (evidence `plan-a-3a-3.txt`, live R2, `SCRIPT_NATURAL=1`, 40 runs).**

| Row | Result |
|---|---|
| SU commits | 1-2 per run; every one aborted at turn-in (TI) |
| Pro/Am M (row >= 8/10 per set) | 1 of 10, 0 of 10 (the one M came from an old dive) |
| Contacts (row <= 1 in 40) | 0 of 40, met |
| Equal arm | every SU commit ended in a clean TI abort, behind, 0 contacts; met |
| Excursions (row 0) | 1 (Pro/Am, set 3.0); missed |
| Engagement `s_d` vs 3260 (row: within 2 m) | 3260.1-3260.9 at the hairpin; met |
| sim-driver tests | 346 pass; all behind the switch |

**Verdict: failure 3 of 3a. Plan A closes** under its preregistered rule.

**Unresolved:** why the natural set-up from the same Pressure state does not reach M while step 1's
scripted pull-out did (M 9/10/10). The differences not yet isolated: the attack's offset owner and target
(`attack_offset` against a fixed 3 m), the conflict-station abort, and the commit point at 3.5 v.

The rule allows no further patch. The next direction is the user's.

**Behind the switch (default races unchanged by construction):** T, P (prediction release), M room, A,
W1, SU, TI, Pt, V telemetry, the braking observation, and the fast-transition hook (no-op).

### 6.49 Isolation study approved by the user; Fable's design (Fable APPROVED WITH NOTES)

Plan A stays closed. The user approved isolating 6.48's unresolved difference ("Fable に差を調べさせる").

**Step 0, from existing evidence: the two arms were judged against different deadlines.**
- The harness counts M until the lead reaches s 3300. TI aborts a set-up attack at `s_d` 3260.
- In `plan-a-r2.txt` the scripted M stations are 3250.3, 3250.9 and 3261.7-3284.2. Only 2 M per set come
  before 3260 (2/9, 2/10, 2/10).
- Natural `min_ds` is 5.4-8.3 m, so the early TI clause never fired: the aborts were the `d_sd <= 0`
  clause.

So judged at TI's deadline, the scripted pull-out scores about 2 of 10. The TI station is the leading
candidate, still to be confirmed from the natural end.

**Rows.**
- A single swap that brings natural to M >= 8/10 in both Pro/Am sets, or cuts scripted to <= 2/10, names
  the cause.
- Contacts (6.43 row: at most 1 in 40) and excursions (row: 0) are recorded but do not gate the
  isolation.

**Order, one variable each:**
1. D1: trace both baselines (M before `s_d` and before 3300).
2. N-TI: natural with TI off.
3. N-HOLD: natural with commits held until the pull station.
4. S-OWN: scripted with an engagement-owned target.
5. N-OFF: the offset.
6. N-CS: conflict-station abort off.

Hooks are tests-only (`*_for_tests`, default no-op).

**Fix if the TI deadline is the cause (F1, behind the switch).** At `s_d` a set-up attack continues only
if it overlaps (`ds <= sum_hl`) and the measured-closing clause, extrapolated to the conflict station
`s_x` instead of `s_d`, reaches M's longitudinal condition. Otherwise it aborts at `s_d` as now. The
conflict-station abort stays as the hard end; no new constant.

**Stop conditions:** no single swap meets a row (cause not isolated), or the fix fails twice.

### 6.50 Isolation results: no single cause; both deadlines together (evidence `iso-649.txt`)

M counts the follower's front axle reaching the lead's mirror. "By s_d" means before the lead's turn-in
`s_d` (3260); "by 3300" is the harness's later cut-off.

| Swap (one variable unless noted) | Pro/Am M by s_d (by 3300) | Contacts | Excursions |
|---|---|---|---|
| D1 scripted baseline | 2/10 (9/10) | 2 | 0 |
| D1 natural baseline | 1/10 and 0/10 (1, 0) | 0 | 1 |
| N-TI: TI off | 1/10 and 0/10 | 0 | 1 |
| N-HOLD: commits held until the pull station | 0/10 and 0/10; SU never fired (window passed) | 0 | 0 |
| N-CS: conflict-station abort off (TI on) | 1/10 and 0/10 | 0 | 1 |
| N-CS + N-TI: both off (two variables) | 9/10 and 7/10 (10, 9) | 1 and 3 | 0 and 2 |
| Equal arm, both off | 6/10 and 2/10 (10, 4) | 1 | 3 |

**Reading.**
- Step 1's "M 9/10/10" was judged by s 3300. At TI's deadline (`s_d`) the scripted pull-out scored
  2/10. So step 1 did not show that the move earns M before the lead's turn-in.
- The natural SU is ended by two deadlines, each sufficient: TI at `s_d` and the conflict-station
  abort. Removing either alone changes nothing; removing both gives M mostly after `s_d`.
- With both removed, the safety rows fail: 4 contacts in 20 Pro/Am runs (row: at most 1 in 40) and 2
  excursions (row: 0).
- The equal arm then reaches M too (10/10 by 3300), so the selection by braking skill is lost.
- The M that comes after the lead's turn-in is exactly what the 6.20 realism rule forbids. Without M
  before turn-in it is the lead's corner.

**Verdict: no single swap meets a row, so the cause is not isolated to one variable.** Per the user's
stop condition this is reported.

The evidence says the set-up move, even with a Pro/Am braking gap, earns M only after the lead's
turn-in. That is consistent with F2: the braking difference is too small to be alongside by the lead's
turn-in from a 12-21 m Pressure gap.

Hooks added (tests only, default off): `set_setup_ti_off_for_tests`,
`set_setup_station_abort_off_for_tests`; harness `SCRIPT_N_TI_OFF`, `SCRIPT_N_CS_OFF`,
`SCRIPT_NATURAL_HOLD`, `m_by_sd`.

### 6.51 Exploration closed (user decision, 2026-11-17)

The user decided to stop overtaking v2 here.

**Final conclusion (F2).** From the Pressure gap of 12-21 m, even the Pro/Am braking gap does not put the
follower at M before the lead's turn-in. The 6.50 isolation agrees: the set-up move earns M only after
`s_d`, which the 6.20 realism rule gives to the lead.

**Criteria.** None was relaxed beyond the user's own changes: the 4.5 % spread row for Pro/Am (6.29) and
the 3a contact row of at most 1 in 40 (6.43). The target of 4-40 passes per race was not reached.

**State.** Everything built here stays behind the overtaking switch (`set_attack_commits_enabled`,
default off) and the test-only hooks. Default races are bitwise unchanged; the full release suite passes
at the closing commit. Plan A is closed (6.48). The next phase is the user's decision.

## 7. Later (not this step): the lead's defence, pressure mistakes, an optimised inside line

Study section 3.1-3.3 in its smallest form: per corner an inside line (later braking point, tighter
apex, slower exit), the attacker switching to it on the approach when held up, the room right at
turn-in once overlapped, and the lead's one defensive move. Its own preregistered rows (passes per
race with a band from real GT sprint racing, share in braking zones, success and contact rate per
attempt) against this acceptance's baseline.

**Unverified (from the 6.51 close).** Whether the model's braking-skill gap (about 5.8 m between Pro and
Am in one heavy zone) is realistic against real Pro/Am braking gaps. No data backs it either way. If it is
too small, F2 is a calibration question rather than a mechanism one; check it against real data before
reopening overtaking.
