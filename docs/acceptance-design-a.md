# Acceptance design A: text to preregister (one document)

Status (2026-11-13): implemented, not in use. The user chose design A for the repeated
acceptance on 2026-11-13 (relayed by the Racing デモ確認 session). It applies from the acceptance
whose frozen contract section copies the text of section 2 below, with that acceptance's seeds,
directory and commit filled in. Design and evidence: [sim-speedup.md](sim-speedup.md) sections 10,
11, 13 and 14; numbers: `docs/evidence/sim-speedup/design-options-output.txt` (calibrated part).

## 1. What changes, in one table

| | Up to the seventh acceptance | Design A |
|---|---|---|
| Races | 49: `1,again` + 12 seeds x (all, odd, even, none) | **25: `1,again` + 12 seeds x (all, none)**, 60 min as now |
| Half-field rows | hard criteria over 24 half-field races; "does it pay" | **left out of the repeated acceptance**; "does it pay" is the one-off check of section 2.4 |
| Count bounds over the strategy arms | over 36 races | **scaled to 12 races** (table 2.2) |
| Pair rows (12 all against 12 none) | as section 13 with P1 | the same 24 races; excess x 1.25 (table 2.2) |
| 6B check set | its own run before the freeze | **the same run, same commit** (section 2.3) |
| Interim stop, perf on CPU time | preregistered (section 19) | unchanged, applied to the 25 races |

Model numbers (`design-options-calibrated.py`, resampled from the 144 races of acceptances 4-6,
P1 rows; not exact):

| | now (P1) | design A |
|---|---:|---:|
| correct code passes | 0.645 | 0.595 |
| 2x bad code missed | 0.087 | 0.162 |
| acceptance-5 defect missed | 0.315 | 0.355 |
| acceptance-6 defect missed | 0.318 | 0.317 |
| one run on this machine (6B set + acceptance + perf, `tools/accept-run.sh`) | ~70 min | ~44 min |
| expected time to a pass (a failed run costs ~0.9 of one, interim stop) | ~105 min | ~72 min |

Plus, once per strategist version, the "does it pay" check: ~28 min.

Re-judgement of the seven past acceptances by the runner's own code (`pb2_6c_rejudge`,
`docs/evidence/sim-speedup/rejudge-design-a.txt`), for reference only (no verdict changes):

| run | as run | design A, runner code | design-options model |
|---|---|---|---|
| 1 | failed | FAIL: backstop, contact incidents, largest share on a lap | PASS (the model has no pit or behaviour rows) |
| 2 | failed | FAIL: backstop, rerun digest | FAIL |
| 3 | failed (under its own numbers) | PASS | PASS |
| 4 | failed (does it pay only) | PASS | PASS |
| 5 | failed | FAIL: Beached or over 60 s, criterion 4 all arms, races failing 4, peaks, ended stops | FAIL |
| 6 | failed | FAIL: Beached or over 60 s, criteria 2/11/12 pairs and arms, criterion 4 all arms, races failing 4, peaks; contact incidents fail on the as-run totals (22 against 9: bound 17.25) | FAIL |
| 7 | failed (races failing 4 only, 3 vs 0) | FAIL: races failing 4 (3 against 0, bound + 2.5); the runner's current-design pool gives the as-run verdict | not modelled |

Runs 5 and 6 are read from rebuilt as-run directories (`tools/speedup/asrun-dirs.py`): four races
(run 5: 3,all; run 6: 4, 6, 8 all) were overwritten later by replays with fixed code, and are
restored from the as-run evidence as the model does. Their contact lines are not in the evidence,
so incidents and the merge contact of those four races read 0 in the runner; the incident row of
run 6 is therefore judged on the as-run pool totals. The "ended stops" FAIL of run 5 comes from
the replayed `.pitrow` of 3,all (the as-run one is not kept).

## 2. Text to copy into the acceptance contract

> **Design A (preregistered; the user's decision of 2026-11-13).**
>
> **2.1 Races.** 25 races of 60 min (`identity::DURATION_SIM_TICKS`), seeds `<seeds>` as
> `pb2_6c_run` selects them: `1,again`, then seeds 1-12 with arm `all`, then the 12 controls
> (`none`). No half-field races are run in this acceptance.
>
> **2.2 Rows** (`pb2_6c_pool_a`, `c6_pool_rows_d(&C6_A)`; every row of section 13 with P1 that
> reads only `all` and `none` races, bounds over strategy arms scaled from 36 races to 12 and pair
> excesses multiplied by 1.25, as `docs/sim-speedup.md` section 14 states):
>
> | row | bound |
> |---|---|
> | 10.3 hard criteria, every strategy race | none in the 12 `all` races |
> | pit-merge contact races | strategy share <= control share + 0.10 |
> | episodes open at the finish, not Beached | 0 |
> | races with a Beached car or an episode over 60 s | <= 0.83, i.e. 0 of 12 |
> | Beached or over 60 s on the pairs | all <= control + 1.25 (i.e. + 1) |
> | criteria 2, 11, 12 on the pairs | all <= control + 1.25 (i.e. + 1) |
> | criteria 2, 11, 12, all strategy arms | <= 1.67, i.e. at most 1 of 12 |
> | pit-entry excursions | per race <= 7, mean <= 4.0, each <= 7.0 s (unchanged) |
> | strategy cars at the backstop; ended stops (running cars, P1) | unchanged |
> | criterion 4, all strategy arms | <= 3.75, i.e. at most 3 of 12 |
> | pit pool (ServedOffMark, Unserved, UnsafeRelease, pit contact, forced), call to zone, rerun digest | unchanged (they read only `all` and `1,again`) |
> | races failing 4 | all <= control + 2.5 (i.e. + 2) |
> | 1b episodes | all <= 1.25 x control + 7.5 |
> | peaks > 8 m | all <= control + 3.75 |
> | contact incidents after tick 1000 | all <= 1.5 x control + 3.75 |
> | behaviour rows of 10.5 (stop laps, undercuts, rank change, modes) | unchanged (they read only `all`) |
>
> The hard-criteria row over the half-field races and "does it pay" are not rows of this
> acceptance.
>
> **2.3 One run.** The 6B check set and the 25 races run as one queue through
> `SET=accept DESIGN=A FAILFAST=1 PERF=together AUTO=16 tools/accept-run.sh <out> 16` at commit
> `<commit>`: one build, every race by the built test executable, the acceptance races first
> (`1,again`, the 12 `all`, the 12 controls), then the 18 races of the 6B set (6b_r2, 6b_r1,
> 6b_mixed, 6a_r2, T1-T12, T1 again, REG), the workspace (`tools/test-fast.py`) and the fixtures
> (6B's fixtures, the procedure tests, F-P, F-U, F-H) beside the races. The commit is accepted
> only if every gate in `<out>/verdict.txt` passes (the rows of 2.2, every race, the 6B pool, C8,
> perf, workspace, fixtures) and the contract's own rules accept the result.
>
> **2.4 Interim stop.** After every finished acceptance race, `pb2_6c_failfast_a` evaluates the
> rows of 2.2 on the races finished since `<out>/started`. When the finished races decide a row as
> FAIL whatever the remaining races give (`c6_certain_fails_d(&C6_A)`, the deterministic
> curtailment of docs/sim-speedup.md section 10), or a 6B race fails, the launcher writes
> `<out>/FAILFAST`, starts no further race, lets the running races finish, and the pool and the
> 6B pool are not run. The verdict is then "not accepted"; the result document names the row, the
> race after which it was decided, and the races not run. Diagnosis after a stop replays the
> failing race; missing races are run on demand when a stop-rule comparison needs them.
>
> **2.5 Perf row.** The two halves (`pb2_6c_perf_arm`, none and all) start with the races, and
> the gate `<= 1.10` applies to the ratio all / none of their process CPU times
> (`tools/speedup/perf-cpu.py`); the wall ratio is printed for information.
>
> **2.6 Does it pay, once.** "Does it pay" is measured once, after an acceptance of design A has
> passed: `SET=pay AUTO=16 tools/accept-run.sh <out> 16` runs the 24 half-field races (`odd`,
> `even`, seeds 1-12 of that acceptance, 60 min) and `pb2_6c_pay` prints the row of section 12.2
> (`c6_pay_row`, the pool's code). If it fails, the result goes to the user and is not rerun. It
> is measured again only when the strategist (the code that decides stops and modes) changes;
> incident and safety fixes do not re-measure it.
>
> **2.7 Labels.** Design A is a change of the acceptance chosen after seeing results; it applies
> from these seeds on and changes no earlier verdict.

## 3. Checks done (2026-11-13)

- Current design unchanged: `pb2_6c_pool` prints byte-identical POOL lines with this code and with
  master's `e415407` binary on recorded runs 2-6.
- Design A: the interim check with every race present gives exactly A's FAIL rows among the
  judged rows on runs 1-6 (`pb2_6c_rejudge`, "interim with all races equal: true").
- Launcher: stub tests 16 of 16; real-executable replays: as-run 6 stops after `4,all`
  (criteria 2/11/12 all arms 2 of 12), as-run 5 after `1,again` (Beached or over 60 s 1 of 12),
  run 4 passes all rows.
- Short real run of the whole flow (6000-tick races, 43 races, pools, C8, perf, fixtures): it ran
  in 677 s and found two launcher defects, fixed (sim-speedup.md section 14).
