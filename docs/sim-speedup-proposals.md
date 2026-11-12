# Acceptance run time: two proposals (not applied)

Status: **proposals only.** Nothing here changes the acceptance procedure yet.
- (a) fail-fast needs an Opus approval and must be preregistered in the contract section of the
  acceptance it is used for, before that acceptance's seeds run.
- (b) changes how a preregistered row is measured, so **it goes to the user before use**.

Context (the 6C acceptance, `target/run6c7.sh`): workspace ~6 min, fixtures, then 49 races at
`xargs -P 8` (about 7 waves of ~26 min, ~3 h), the pool, then the perf row (two full races one
after the other, alone, ~43 min). About 4 h in all. The simulation speed-up of
[sim-speedup.md](sim-speedup.md) shortens every race but does not change this structure.

## (a) Fail-fast on a row that one occurrence already fails

**Which rows.** A row is fail-fast only if one occurrence in one race decides the row as FAIL
whatever the other races give. In `pb2_6c_pool` these are, on the strategy arms (`all`, `odd`,
`even`; never the control `none`):
- `10.3 hard criteria, every strategy race` and `... half-field races`: any of criteria
  1, 3, 5, 6, 7, 13, 14 failing in one race.
- `Beached, episodes over 60 s or open (zero)`: one Beached car, one excursion episode over 60 s,
  or one episode open at the finish.
- Count gates once exceeded (optional, same logic): `criteria 2, 11, 12, all strategy arms` once
  more than 4 arms have failed.

Rows that compare the strategy arms with the control (`... on the pairs`, merge contact
`sa <= sc + 0.10`, incidents, peaks, "does it pay") are **not** fail-fast: a later control race can
move them either way.

**Mechanism.**
1. Every race job, when it finishes, checks its own `CRITERION` lines against the preregistered
   list. On a hit it writes `target/<run>/FAILFAST` with the race, the row and the detail.
2. Every queued job starts with `[ -f target/<run>/FAILFAST ] && exit 0`, so no new race starts.
   Races already running finish normally (their evidence is kept; the loss is bounded by one
   wave).
3. The pool still runs on the races that exist and prints `INCOMPLETE (fail-fast: race, row)` in
   place of the rows it cannot judge. The perf row is skipped.
4. The verdict is "not accepted", the same verdict the full run would give, because the row is
   zero-tolerance and the race that failed it is part of the full set. No criterion and no
   threshold changes.

**Cost.** The full picture of the failed run is lost: the comparison rows used in the sixth
acceptance's diagnosis (incidents 22 vs 9, peaks, pairs) would not all exist. Diagnosis then
replays the failing seed (as is done now) and, when the stop rule needs the comparison rows, the
missing seeds can be run on demand.

**Saving.** In the sixth acceptance the 60 s episode came from race `8,all` (job 30 of 49, wave
4 of 7 at `-P 8`): the run would have stopped after wave 4 and skipped the perf row, about 1 h 50
min of ~4 h. A failure in wave 1 saves ~3 h.

**Open for Opus.** Whether count gates count as fail-fast; whether to keep running the control
race of the failing seed so that its pair stays judgeable.

## (b) A shorter perf row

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
