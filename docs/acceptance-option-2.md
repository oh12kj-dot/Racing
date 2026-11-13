# Acceptance option 2: text to preregister (successor of acceptance-design-a.md)

Status (2026-11-13):
- Implemented and the default of `tools/accept-run.sh`, not in use until a contract copies the text of section 2.
- **A change of the criteria chosen by the user on 2026-11-13** (option 2 of
  [acceptance-review.md](acceptance-review.md)), after seeing results. It applies from the
  acceptance that preregisters it and changes no earlier verdict.
- The 43-race way (design A + the whole 6B set) stays available as `DESIGN=43`, the 49-race way
  as `DESIGN=49`.

## 1. What changes

| | Eighth acceptance (43 races) | Option 2 |
|---|---|---|
| 6C races | 25: `1,again`, 12 x all, 12 x none, 60 min | unchanged |
| 6B R1, R2, mixed | full races, every criterion per race | **not run** (the same kind of race as the 12 controls) |
| 6B T1-T12 | every criterion per race | **not run** (the 12 controls run the same base pit plan for 60 min) |
| T1 rerun (F4) | run | **not run** (`1,again` is the determinism row) |
| REG | every criterion | **hard rows only** (its named check is criteria 6, 7 and 13) |
| C8 | 6A R2 and 6B R2 at full length, compared by the launcher over the whole file | **two short R2 runs to tick 93 000**, pits on and off, compared before the first call (`pb2_c8_check`; the 6B contract's definition) |
| Hard rows (1, 3, 5, 6, 7, 13, 14: F1-F6, the pit rows per run) | strategy races | **every race, controls included** |
| Pit pool | 12 strategy races, 288 stops | **all 24 races, 576 stops**, 6B's rates per 360 stops: ServedOffMark <= 26, Unserved <= 5, UnsafeRelease <= 5, pit contact <= 10, forced <= 2 |
| Incident rows of races without strategy | 6B: zero per race | **at most 2 of the 12 controls** fail criterion 2, 4, 11, 12 or the rate rule |
| 6C rows of design A | as section 20 | unchanged |
| Races | 43 + 2 perf | **26 + 2 short + 2 perf** |

Model numbers (acceptance-review.md, not exact):

| | 43 races | option 2 |
|---|---:|---:|
| correct code passes one acceptance | 0.24 | 0.56 |
| one run on this machine | 59 min | 43 min |
| expected time to a pass | 229 min | 74 min |
| accepted / correct-pass ratio: strategy 2x | 0.27 | 0.27 |
| ... base code 2x | 0.18 | 0.36 |
| ... pit row at 1 % of stops | 0.21 | 0.28 |

What is given up: rejecting every rare incident in a race without strategy. The 6B races that
failed on earlier re-rolls (T8, T10, 6A R2, R2, T12) would not have failed an acceptance, and
neither would the eighth acceptance (accepted with notes by the user).

**Re-judgement by the runner's code** (`pb2_6c_rejudge`, evidence
`docs/evidence/acceptance-review/rejudge-option-2.txt`; runs 5 and 6 from the rebuilt as-run
directories). It agrees with the table of acceptance-review.md. In every run the interim check
with all races present gives exactly the pool's judged FAIL rows.

| 6C run | option 2 |
|---|---|
| 1 | FAIL: backstop, contact incidents, largest share on a lap |
| 2 | FAIL: backstop, rerun digest |
| 3 | PASS |
| 4 | **FAIL: 3 of 12 controls fail an incident criterion** (design A passes it) |
| 5 | FAIL |
| 6 | FAIL |
| 7 | FAIL: races failing 4 |
| 8 | PASS |

## 2. Text to copy into the acceptance contract

> **Acceptance option 2 (preregistered; the user's choice of 2026-11-13, a change of the criteria
> chosen after seeing results; it changes no earlier verdict).**
>
> **2.1 Races.** One queue at commit `<commit>` through
> `FAILFAST=1 PERF=together AUTO=16 tools/accept-run.sh <out> 16` (the default `DESIGN=2`):
> - `1,again`, seeds 1-12 with arm `all`, the 12 controls (`none`), 60 min, seeds `<seeds>` as
>   `pb2_6c_run` selects them;
> - REG (`pb2_6b_reg_hard`, `0x6B0E_0021`, 126 000 ticks);
> - the two C8 halves (`pb2_c8_run`, R2 to tick 93 000, pits on and off);
> - the perf halves beside the races; the workspace and the fixtures beside the races.
>
> No other 6B race is run.
>
> **2.2 Rows** (`pb2_6c_pool_o2`): the rows of design A (docs/acceptance-design-a.md 2.2), plus:
> - the hard rows (criteria 1, 3, 5, 6, 7, 13, 14: integrity, pit stops, DNF, the forbidden events
>   F1, F2, F5, F6, the pit rows per run) in **every** race, the controls included;
> - the pit pool (ServedOffMark, Unserved, UnsafeRelease, pit contact, forced) over the 24 races,
>   576 stops: at most 26, 5, 5, 10, 2. "Ended stops" stays over the 12 strategy races (P1);
> - **controls failing an incident criterion, at most 2 of 12**: a control race counts when it
>   fails criterion 2, 4, 11 or 12, or has more than 6 wide runs outside the pit entry.
>
> **2.3 REG.** Passes when criteria 1, 3, 5, 6, 7, 13 and 14 pass. Its other criteria are printed
> and not judged.
>
> **2.4 C8.** The car-state hashes of R2 with pits on equal those with pits off at every sample
> before the first call (`pb2_c8_check`). It fails if the first call is not before tick 93 000.
>
> **2.5 Interim stop.** After every finished acceptance race, `pb2_6c_failfast_o2` evaluates the
> rows of 2.2 on the races finished since `<out>/started`. It is deterministic curtailment: a row
> is decided as FAIL only when the remaining races cannot change it.
> - A failing REG or C8 run also stops the queue.
> - On a stop, the launcher writes `<out>/FAILFAST`, starts no further race, and the verdict is
>   "not accepted". The result document names the row and the races not run.
>
> **2.6 Perf, workspace, fixtures.** As section 20: the perf gate is `<= 1.10` on the CPU-time
> ratio; the workspace is `tools/test-fast.py`; the fixtures are 6B's fixtures, the procedure
> tests, F-P, F-U and F-H.
>
> **2.7 Verdict.** Accepted only if every gate in `<out>/verdict.txt` passes and the contract's
> own rules accept the result.
>
> **2.8 Does it pay.** Unchanged: the one-off check of acceptance-design-a.md 2.6.

## 3. Checks (2026-11-13)

- Launcher with a stub executable: 16 of 16 cases. They cover option 2's REG, C8 and interim
  stops; the 43- and 49-race designs, their 6B stops and C8; and the pay set.
- Re-judgement: the table above.
- Short real run of the default flow (6000-tick races, 28 jobs, 482 s): every step ran.
  docs/evidence/acceptance-review/smoke-option-2.txt.
- C8 for real (two runs to tick 93 000): first call 92 456, 1541 samples equal, PASS, as the
  eighth acceptance found.
- test-fast (the workspace step of the short run): 885 passed, 0 failed.

## 4. Workspace measurement condition (2026-11-14, tooling, no criterion changed)

The ninth acceptance's workspace step failed on two wall-clock budget tests run beside the races
(docs/overtaking-v2.md 5.1); idle, they pass. Since then `tools/accept-run.sh` runs
`test-fast.py --skip-timed` beside the races and `test-fast.py --only-timed` (test-fast's TIMED
binaries, one after another) after every race, C8 and perf have finished. The same tests and
asserts are judged (752 + 134 = 886 on f4838a3+); only the load during the measurement changes.
Both summaries must pass. Launcher stub tests: 16 of 16.
