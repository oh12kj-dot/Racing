# Acceptance run time: two proposals (not applied)

Status (2026-11-13): (a) and (b) preregistered by the seventh acceptance (phase-6c-strategy.md
section 19). (c) and (d) implemented, not in use until a contract preregisters them.
- (a) interim stop: Opus APPROVED; preregistration text below (sim-speedup.md section 10).
- (b) perf row on CPU time beside the races: user approval conditional on an unchanged
  judgement; the evidence shows the same verdict (sim-speedup.md section 11), implemented as
  `PERF=together tools/accept-6c.sh`.

Context (the 6C acceptance, `target/run6c7.sh`): workspace ~6 min, fixtures, then 49 races at
`xargs -P 8` (about 7 waves of ~26 min, ~3 h), the pool, then the perf row (two full races one
after the other, alone, ~43 min). About 4 h in all. The simulation speed-up of
[sim-speedup.md](sim-speedup.md) shortens every race but does not change this structure.

## (a) Interim check: stop once the finished races decide the verdict as FAIL

**Opus decision: APPROVED** (2026-11-13, the sim-speedup session as the CLAUDE.md §2 gate). Design
and evidence: [sim-speedup.md](sim-speedup.md) section 10. It covers the zero-tolerance rows of
the first proposal and every other pool row whose FAIL the finished races can already decide
(deterministic curtailment); it never stops a run that the full pool would pass, so the
probabilities of rejecting correct code and accepting bad code are those of the one-shot
judgement. Answers to the questions left open: count gates count (they are grow-only); the
control race of a failing seed is not kept running, because no judged row needs it (the
pair rows count a missing control at its best).

Conditions of use: the acceptance's frozen contract section contains the text below before its
seeds run; the launcher is `tools/accept-6c.sh` at the commit named there; nothing else in the
procedure changes.

**Text to copy into the acceptance contract (preregistration).**

> **Interim stop (preregistered).** The 49 races run through `FAILFAST=1 tools/accept-6c.sh
> <out> <jobs>` at commit `<commit>`: `1,again`, then seeds 1-12 with arms `all`, `odd`, `even`,
> then the 12 control races. After every finished race, `pb2_6c_failfast` evaluates the pool
> rows on the races finished since `<out>/started`. When the finished races decide a pool row as
> FAIL whatever the remaining races give (the rows and bounds of `c6_certain_fails`,
> docs/sim-speedup.md section 10), the launcher writes `<out>/FAILFAST`, starts no further race,
> lets the running races finish, and the pool and perf row are not run. The verdict is then
> "not accepted"; the result document names the row, the race after which it was decided, and
> the races not run. Otherwise all 49 races, the pool and the perf row run as written. The race
> set, seeds, lengths, criteria and thresholds are unchanged. Diagnosis after a stop replays the
> failing race; missing races are run on demand when a stop-rule comparison needs them.

**Cost.** The comparison rows of a stopped run are not all available for the diagnosis (as in
the sixth acceptance's incident counts); they can be completed by running the missing races.

**Saving.** Measured on the bootstrap of runs 3-6 (section 10): a bad build stops after about 20
of 49 races at `-P 8`; a realistic failing run stops in about half of the cases, mostly late,
and then saves the pool and the perf row. On the committed record, the zero-tolerance rows alone
would have stopped runs 1, 5 and 6 after about 17-50 min.

## (b) A shorter perf row (implemented: sim-speedup.md section 11)

**Now.** `pb2_6c_perf` (and `pb2_6b_perf`) run R2 twice, full length, one after the other, alone
after all races; the gate is `wall(strategy) / wall(none) <= 1.10`. ~43 min on the critical path,
and the ratio picks up any change of machine load between the two halves.

**Proposal** (both parts change how the row is measured, so they need the user's approval):
1. **Run the two arms at the same time** (two processes started together), full length. Both see
   the same background load, so the ratio is more robust than two sequential halves, and the row
   takes one race length (~22 min now, less with the speed-up) instead of two.
2. **Gate on CPU time** instead of wall time: each arm reports the user CPU time of its race
   thread (`GetThreadTimes`); the gate stays `<= 1.10` on that ratio, and the wall ratio is still
   printed. CPU time does not depend on other processes, so the row can run during the last race
   wave instead of after it, which takes it off the critical path entirely.

Not proposed: a shorter horizon (`PB2_TICKS`). The strategy and pit overhead sits around the stop
window (laps 16-20 of the R2 set-up), so a short window would measure a different thing.

**Saving.** Part 1 alone: ~21 min of ~43. Parts 1 + 2: the whole ~43 min leaves the critical path.

**Preregistration text for (b)** (copy into the acceptance contract with (a)):

> **Perf row (preregistered).** The perf row runs as `PERF=together` of `tools/accept-6c.sh`: the
> two halves (`pb2_6c_perf_arm`, none and all, the races `pb2_6c_perf` runs) start with the
> acceptance races, and the gate `<= 1.10` applies to the ratio all / none of the halves' process
> CPU times (`tools/speedup/perf-cpu.py`); the wall ratio is printed for information. Evidence that
> this gives the verdict of the sequential wall-time method: docs/sim-speedup.md section 11.

## (c) One run per commit: the 6B check set and the acceptance in one queue (implemented)

Design and tests: [sim-speedup.md](sim-speedup.md) section 13. It changes the scheduling only: the
same races, seeds, lengths, criteria and thresholds, the same interim stop and perf row. Saving:
about 80 min to about 70 min per commit with the current race set. One change of procedure the
contract must accept: the 6B set no longer runs before the acceptance is frozen; it runs in the
same queue on the same commit, and the commit is accepted only if both pass.

**Text to copy into the acceptance contract (preregistration).**

> **One run (preregistered).** The 6B check set and the acceptance races run as one queue through
> `SET=accept FAILFAST=1 PERF=together AUTO=16 tools/accept-run.sh <out> 16` at commit `<commit>`
> (docs/sim-speedup.md section 13): one build, every race by the built test executable, the
> acceptance races in the order of the interim stop, then the 18 races of the 6B set, the
> workspace and fixtures beside the races. The interim stop applies as preregistered, and a
> failing 6B race also stops the queue. The commit is accepted only if every gate in
> `<out>/verdict.txt` passes (6C pool, every race, 6B pool, C8, perf, workspace, fixtures) and the
> contract's own rules accept the result. Races, seeds, lengths, criteria and thresholds are
> unchanged.

## (d) One-off "does it pay" check (implemented; the user's decision of 2026-11-13)

"Does it pay" is measured once, after a safety acceptance has passed, and again only when the
strategist changes. The row and its numbers are those of 12.2 (with P1): if only it fails, the
result goes to the user and is not rerun. About 28 min on this machine (section 13.4).

**Text to copy into the contract.**

> **Does it pay, once (preregistered).** "Does it pay" is not a row of the repeated acceptance.
> After the acceptance of commit `<commit>` has passed, `SET=pay AUTO=16 tools/accept-run.sh
> <out> 16` runs the 24 half-field races (`odd`, `even`, seeds 1-12 of that acceptance, full
> length) and `pb2_6c_pay` prints the row of section 12.2 (`c6_pay_row`, the pool's code). If it
> fails, the result goes to the user and is not rerun. It is measured again only when the
> strategist (the code that decides stops and modes) changes; incident and safety fixes do not
> re-measure it.
