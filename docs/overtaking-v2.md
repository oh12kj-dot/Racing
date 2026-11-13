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

## 6. Next: overtaking v2 proper (line family), to be designed after this acceptance

Study section 3.1-3.3 in its smallest form: per corner an inside line (later braking point, tighter
apex, slower exit), the attacker switching to it on the approach when held up, the room right at
turn-in once overlapped, and the lead's one defensive move. Its own preregistered rows (passes per
race with a band from real GT sprint racing, share in braking zones, success and contact rate per
attempt) against this acceptance's baseline.
