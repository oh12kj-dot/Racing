# Acceptance review: 43 races per acceptance (proposal, not applied)

Status (2026-11-13): proposal only. The user asked for a review of the 43-race acceptance
(6B set 18 + 6C design A 25). It changes criteria, so the user chooses; nothing is implemented.
Model and output: `docs/evidence/acceptance-review/` (`model.py`, `output.txt`), built on the 6C
criteria model and design-options (the same race data and rows).

## 1. Findings

**1.1 The 6B set gate fails correct code about 60 % of the time.**
- The 6B set judges every criterion of every race with zero tolerance.
- Measured on correct code, about 7 % of 60-min races fail at least one incident criterion
  (2, 4, 11, 12):
  - re-rolls of the 6B set with every digest moved: 4 of 68 race-runs (sections 17 M3, 17.1, 18, eighth acceptance);
  - 6C control races of acceptances 3-8: 5 of 72;
  - together p60 = 0.076 per 60-min race.
- So the 17 distinct races pass all together with probability 0.40 (0.26-0.55 for p60 0.11-0.05).
- The record agrees. In 6B run 3 T8 failed after passing in run 2 ("the amendment moved the event
  here", accepted with notes). The section 17 review called this out ("a gate that rare,
  pre-existing hazards trip"). In the eighth acceptance, T12 failed only under plan B's new math
  bits. On the code without plan B it is bit-identical to the passing T12 of section 18: the
  existing N1/N2 type, exposed by a re-roll.
- Together with the 6C part (0.595), correct code passes one 43-race acceptance with probability
  **0.24**, and the expected time to a pass is **about 3.8 h** on this machine.

**1.2 Overlaps.**

| 6B item | What it is | Overlap with the 6C 25 |
|---|---|---|
| R1, R2, mixed (60 min) | Races without strategy, pits on, fixed seeds | **The same kind of race as the 12 controls** (`none`: pits on, no strategy, 60 min, 6 of them mixed). The 6C pool judges the controls only as a baseline, while 6B judges the same kind of race with zero tolerance |
| 6A R2 (pits off, 60 min) | Its role is C8: R2 pits on equals pits off up to the first call (tick 92 456) | C8 needs only the samples up to the first call. Running both R2 halves to tick ~93 000 (`PB2_TICKS`) gives C8 at 43 % of a race each |
| T1-T12 (35 min) | Seeds through the pit window, base pit plan | The 12 controls run the same base pit plan for 60 min (288 stops). T1-T12 add 288 stops and 12 seeds |
| T1 rerun (F4) | Determinism | **Duplicates `1,again`**, which is stricter (60 min, strategy pits, a step pool resized mid-race). test-fast also pins digests |
| REG | Named regression of the stall rule (19 of 24 retired) on seed `0x6B0E_0021` | Its named check is unique. Criterion 7 (DNF) is a hard row anyway |
| Pit rows (ServedOffMark, Unserved, UnsafeRelease, pit contact, forced; F1-F6) | Pit safety | 6C's pit pool counts only the 12 `all` races (288 stops). The rows can count the controls as well |

**1.3 What the 6C pair rows cannot see.** A defect in the base code (the code every car runs, not
the strategist) raises incidents in strategy and control races alike. The pair rows compare the
two, so they cannot see it; only absolute rows can. In 6C those are the arm counts, and 6B adds
its per-race zero tolerance. Every option below keeps an absolute row over races without
strategy.

## 2. Options

Common to options 1-3:
- R1, R2, mixed and the T1 rerun are out.
- C8 runs as two short runs (6A R2 and 6B R2 to tick 93 000).
- The hard rows (1, 3, 5, 6, 7, 13, 14) and F1-F6 apply to every race run, controls included.
- The pit rows count every race that has pits, with 6B's per-race limits and pool rates (3 per 360 stops).
- The 6C rows are design A (option 3: its bounds re-calibrated for 8 seeds, m = 2.0).

| | now | option 1 | option 2 | option 3 |
|---|---|---|---|---|
| Content | 6B 18 + 6C 25 | 6C 25 + T1-T12 and REG, whose incident criteria count as a pool: at most 2 of 13 failing | 6C 25 + REG; the incident criteria of the 12 controls count: at most 2 of 12 failing | 8 seeds x (all, none) + rerun; controls at most 2 of 8 failing; REG out |
| Races (+2 perf) | 43 | 38 + 2 short | 26 + 2 short | 17 + 2 short |
| One run (16 jobs) | 59 min | 54 min | 43 min | 30 min |
| **Correct code passes once** | **0.24** | **0.58** | **0.56** | **0.58** |
| Expected time to a pass | 229 min | 88 min | 74 min | 50 min |
| Strategy doubles incidents: accepted | 0.065 | 0.159 | 0.153 | 0.260 |
| Base code doubles incidents: accepted | 0.044 | 0.245 | 0.204 | 0.398 |
| Pit procedure broken, one row at 1 % of stops: accepted | 0.050 | 0.059 | 0.155 | 0.251 |
| ... at 0.5 % of stops | 0.157 | 0.353 | 0.427 | 0.486 |
| Zero-tolerance pit event at 0.2 % of stops: accepted | 0.065 | 0.099 | 0.177 | 0.270 |
| 6C acceptance-5 defect: accepted | 0.142 | 0.349 | 0.335 | 0.551 |
| 6C acceptance-6 defect: accepted | 0.127 | 0.311 | 0.298 | 0.408 |

**How to read "accepted".**
- Under the current gate, bad code is also rejected by the 6B set's random failures, which reject
  correct code 60 % of the time. Its low numbers are partly that noise.
- A fair comparison is the ratio P(accepted | bad) / P(accepted | correct): the lower it is, the
  better the option separates bad code from correct code.

| ratio | now | option 1 | option 2 | option 3 |
|---|---:|---:|---:|---:|
| strategy 2x | 0.27 | 0.27 | 0.27 | 0.45 |
| base code 2x | 0.18 | 0.42 | 0.36 | 0.68 |
| pit 1 % | 0.21 | 0.10 | 0.28 | 0.43 |
| pit 0.5 % | 0.66 | 0.61 | 0.76 | 0.83 |
| acceptance-5 defect | 0.60 | 0.60 | 0.60 | 0.95 |
| acceptance-6 defect | 0.53 | 0.53 | 0.53 | 0.70 |

- **Options 1 and 2 separate strategy defects exactly as now**, and option 1 separates pit-procedure
  defects better (more stops).
- Both lose separation for base-code regressions: 0.18 now, 0.42 / 0.36 with these options. That
  is the price of no longer rejecting every rare incident.
- Option 3 loses separation everywhere.

**Past defects found by the 6B set.** The failures were:
- T8 criterion 2 in 6B run 3;
- T10 (section 17 M3);
- 6A R2 (17.1);
- R2 and T12 in the eighth acceptance.

Options 1-3 would have passed every one of those re-rolls: a single failing T race is within
"at most 2 of 13", and the 60-min 6B races are not run. Each was judged a pre-existing rare
hazard, not a defect of the change under test. The section 18 fix of the hairpin chain was still
real work found this way. Under options 1-3 such hazards are found by the rates (a base row
exceeding its count) or by diagnosis, not by any single race.

**Re-judgement of 6C acceptances 1-8 (model rows; the runner's own design A re-judgement is in
`docs/evidence/sim-speedup/rejudge-design-a.txt`).**

| run | now / option 1 | option 2 | option 3 |
|---|---|---|---|
| 1 | PASS | PASS | PASS |
| 2 | FAIL | FAIL | FAIL |
| 3 | PASS | PASS | PASS |
| 4 | PASS | **FAIL: 3 of 12 controls fail an incident criterion** | FAIL (merge) |
| 5 | FAIL | FAIL | FAIL |
| 6 | FAIL | FAIL | FAIL |
| 7 | FAIL (races failing 4) | FAIL | FAIL (merge) |
| 8 | PASS | PASS | PASS |

- The model has no pit or behaviour rows; the runner fails run 1 on them.
- Run 8 passes the 6C part, so under options 1-3 the eighth acceptance would have been accepted.

## 3. Recommendation (Opus)

**Option 2**, if one acceptance must stay under about 45 min:
- 26 races + 2 short runs, 43 min; correct code passes 0.56; expected time to a pass about 74 min;
- the strategy rows unchanged;
- the cost is less power against base-code regressions (ratio 0.36 against 0.18) and against pit
  defects at low rates.

**Option 1** if the pit procedure is the main worry (more stops, ratio 0.10 at 1 %): 54 min, about 88 min to a pass.

**Option 3** only if time matters more than detection.

To regain base-code power cheaply in any option:
- keep the base rows as counts but compare them with the last accepted run of the same races
  (a pinned reference rate);
- or run the 6B set once per phase rather than per acceptance.

Neither is modelled here.

## 4. Caveats

- p60 is uncertain (9 failures): the base part of options 1-3 passes 0.86-0.99, the current 6B
  set 0.26-0.55.
- The 6C part is the design-options bootstrap (runs 4-6 races; correct code passes about 0.6 by
  calibration). Base-code doubling is modelled as each race the union of two races, strategy and
  control alike.
- The pit model is one row at a fixed per-stop rate; correct code is taken as q = 0 (observed
  0 in 648 stops of the eighth acceptance and in every 6C pool).
- The time uses the eighth acceptance's measured rate (2428 race-ticks/s for 39 races, 16 jobs,
  workspace beside) and the 0.9 cost of a failed run (interim stop). Shorter queues have
  relatively longer tails, so options 2-3 may take a few minutes more than shown.
