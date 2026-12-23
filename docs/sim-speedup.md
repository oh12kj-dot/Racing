# Simulation speed-up (bit-identical)

Status: design contract, Opus APPROVED (2026-11-13, this session; the session runs on Opus and
acts as the CLAUDE.md §2 gate for the semantics-preserving refactors below). Branch
`claude/sim-speedup-f6f87d`, base `c05d101`. Results: section 6.

## 1. Objective and non-goals

Make one race run substantially faster with every registered digest and golden **bit-identical**.

Non-goals: no behaviour change, no new criterion, no change to how any acceptance row is measured
without the user's approval (section 11 has it, conditionally). Threads inside one race were a
non-goal of the first pass; the user then asked for them under the same invariant (section 9).
The perf row never uses them.

## 2. Evidence (base `c05d101`)

- Full 6B R2 (216 000 ticks, 24 cars, pits on), one process: **1232 s** wall (5.7 ms/tick), digest
  `0x0276109b4c33f4de`. Machine shared with the 6C acceptance (2-8 race processes): timings are
  noisy, so speed is compared A/B with both binaries running at the same time (section 5).
- Stack sampling (dbghelp `StackWalk64` from Python ctypes, 2 ms period, 90 s mid-race of 6B R2,
  5 962 samples, line-tables-only build; tool in the session scratchpad, not committed):

  | inclusive | function |
  |---:|---|
  | 82.4% | `World::step_sim_tick_with_overrides` |
  | 63.4% | `Driver::update` |
  | 40.2% | `predictive::lead_trajectory` (26.2% self) |
  | 16.7% | `Vehicle::step_with_wake` |
  | 14.0% | `Track::world_to_track` (`closest_s` 11.4%) |
  | 12.3% | harness `format!("{:?}")` of the digest (`fold_trace` + batch/statuses) |
  |  8.1% | `fmod` (self; from `f64::rem_euclid` / `%` in `wrap_s`, `v_at`) |
  |  7.3% | `PerformanceEnvelope::rear_axle_long_force` / `axle_state` |

  `lead_trajectory` runs `window_min_v` at each of 60 prediction steps: 16-45 samples of
  `profile.v_at(track.wrap_s(..))`, each sample two `fmod` calls (`ArcLengthSpline::wrap_s` and
  `Stations::lerp_periodic`). The MSVC CRT `fmod` is slow (exact iterative reduction).

## 3. Invariant (hard)

Every change must leave every value the simulation computes bitwise unchanged:

- No reordering or re-association of float operations, no FMA contraction, no change to the
  set or order of samples, iteration counts, early exits, or RNG draws. Build profile unchanged.
- Allowed: (a) fast paths that return the exact IEEE result of the original expression on a
  proven sub-domain and fall back to the original expression elsewhere; (b) removing allocations
  and copies; (c) caching a pure function's result under a key of the exact input bits;
  (d) in test harnesses, streaming bytes into the digest instead of building a `String` first
  (same byte sequence).
- `crates/sim-vehicle/**` and `crates/sim-driver/**` stay frozen: a change there only as a
  semantics-preserving refactor of the kinds above, listed in section 4 before it is made, and
  checked by one bounded Opus audit after implementation (CLAUDE.md §3).
- Fixed timestep, determinism and all CRITICAL invariants (CLAUDE.md §5) unchanged. `wrap_s`
  stays the single wrap path (the fast path is inside it).

## 4. Optimizations (one at a time, in this order)

1. **O1 exact periodic wrap** (`sim-math`, `sim-line`; not frozen). `sim_math::util::rem_euclid_fast`:
   for `m > 0`, `x` in `[0, m)` returns `x`, in `[m, 2m)` returns `x - m` (exact by Sterbenz),
   in `(-m, 0)` returns `x + m` (exactly what `rem_euclid` computes there, since `fmod(x, m) = x`);
   anything else falls back to `x.rem_euclid(m)`. Used by `ArcLengthSpline::wrap_s`,
   `signed_delta_s`, `CubicSpline::normalize_u`, `wrap_angle`, and `Stations::wrap_s`
   (`r = s % L; if r < 0 { r += L }` is `rem_euclid` for `L > 0`). `Stations::wrap_index` gets the
   integer analogue. Proof: a bitwise test against `rem_euclid` over edge values (±0, the
   sub-domain bounds and their neighbours, subnormals, ±inf, NaN, huge) and random values.
2. **O2 streaming digest** (test harness only). `fold_trace` and the runner's per-tick digest write
   the same `Debug` text through a `fmt::Write` sink that folds each byte into FNV-1a. Same bytes,
   same digest, no `String`.
3. **O3 / O3b exact block-skipping window minimum: tried, refuted, reverted.** Re-profile on
   O1+O2: `lerp_periodic` 27% self, mostly from `predictive::window_min_v`
   (`predictive.rs:467`). A `SpeedProfile::min_v_at` returning bit for bit
   `(0..count).map(|i| v_at(station(i))).fold(INFINITY, f64::min)` evaluated only blocks whose
   lower bound (grid minimum with a margin; exact for flat stretches) could beat the minimum so
   far, with `window_min_v` (frozen crate) calling it. Bitwise tests passed and a mutation that
   narrowed the index margin failed them. Evidence against: a counter showed 13% of 413 M
   samples evaluated, yet the bench did not move (O3, sparse table: 56.1 s vs 55.7 s); a
   microbenchmark of the lean variant (O3b, chunk table, no integer division) gave 86 ms vs
   93-106 ms per 400 000 windows, because one `v_at` costs only ~3.7 ns and the per-block bound
   ~10 ns per 4 samples. ~2.5% overall did not justify a frozen-crate change. The diffs and
   tests are kept in `target/speedup/o3-*.diff`, `o3*-min_v_at-test.rs` (not committed).
   `sim-driver` is unchanged on this branch.
4. **M1 axle model invariants** (`sim-line`). `max_lat_accel`, `tyre_brake_decel` and
   `rear_axle_long_force` compute the `v`/`bank` part (one `cos`, static and aero loads) and
   the `a_lat` part of `axle_state` once per fixed-point loop instead of once per iteration;
   the same operations in the same order. `axle_tests` compares all three with the single
   function, copied verbatim (token-compared with the original), over 200 000 inputs.
5. **M2 position/tangent-only frame** (`sim-track`). `world_to_track`, `world_to_track_checked`
   and the Newton fallback's convergence test read only position and tangent; `frame_pos_tan`
   is `frame_at`'s expressions for those two on the same bracket. Bitwise test against the
   pre-M2 projection (50 000 points) and `frame_at` (200 000 stations).
6. **M3 converged position reuse** (`sim-math`). `closest_s` reuses `pose_at(s).0` when the
   refinement stops on convergence (`s` unchanged; it is `position_at(s)` by construction).
   Bitwise test against the function before (verbatim copy, token-compared), 200 000 points.
7. **M4 truncation for non-negative indices** (`sim-line`, `sim-track`). `x.floor() as isize`
   is the CRT `floor` on this target; for `x >= 0` truncation is the same integer.
   `floor_index` (NaN and negatives keep `floor`) in `lerp_periodic`, `Corridor::interp`,
   `Trajectory::t_at`; the same identity in `Track::frame_bracket`. Tests against `floor`
   (edges, 200 000 random) and the previous `frame_bracket` body.

Not done (each measured or estimated at about 1% or less, or inherent): `lower_index` binary
search, per-tick `Vec` allocations in contact/wake, `ceil` in `window_samples` (frozen), the
FNV fold and float formatting of the digest (~14%, fixed by the digest definition).

## 5. Verification per step

- Workspace `cargo test --release` (all digest/golden tests) must pass unchanged.
- The 6B check set (17 races + 6A R2, `tools/speedup/digest-check.sh`) on the candidate binary
  against the same set on the base `c05d101` binary (`target/speedup/ref-c05d101`):
  `tools/speedup/digest-compare.sh` must print `ALL 18 EQUAL`. Any moved digest reverts the step.
- Speed: `pb2_6b_bench` (6B R2 set-up, `PB2_TICKS`; 12 000 ticks used) with the previous and the
  candidate binary run alternately, one process at a time (`tools/speedup/ab-bench.sh`), so both
  see the same background load; report each wall time. The bench digest must also be equal.

## 6. Results (HEAD `1e07666`, 2026-11-13)

**Bit-identity.**
- Workspace `cargo test --release --workspace -- --test-threads=4`: 867 passed, 0 failed, 196
  ignored (859 before + 8 new bitwise tests). Every registered digest/golden test is unchanged.
- 6B check set, 18 races, base binary (`c05d101`) vs HEAD binary, 3 races in parallel each:
  `digest-compare.sh` prints `ALL 18 EQUAL`. T10 fails criterion 4 on both, as recorded at
  `c05d101`; T1 and its rerun are equal on both. The base 6B R2 digest `0x0276109b4c33f4de` is
  the same in a single run and in the set.
- `pb2_6b_bench` digest `0xcbba2d1df25d3ee5` at every step (base, O1, O2, M1-M4, HEAD).

**Speed.** The machine was shared with the 6C session (1-8 race processes) throughout.

| measurement | base `c05d101` | HEAD | speed-up |
|---|---:|---:|---:|
| bench 12 000 ticks, alternating A/B, 2 rounds | 73.5 / 73.9 s | 51.3 / 51.4 s | 1.43x |
| full 6B R1 / R2 / mixed (216 000 ticks), 18-race set at `-P 3` | 1222 / 1244 / 1243 s | 781 / 795 / 791 s | 1.56x |
| 6A R2 (216 000 ticks) | 1143 s | 797 s | 1.43x |
| 14 procedure races (126 000 ticks), mean | 682 s | 475 s | 1.44x |
| whole 18-race set, sum of race wall times | 14 401 s | 9 820 s | 1.47x |

Per step (bench, A/B against the step before): O1 1.27x, O2 1.045x, M1 1.02x, M2 1.016x,
M3 1.013x, M4 1.031x. Per tick on the bench: 6.1 ms -> 4.3 ms.

What remains (profile on M4): `lerp_periodic` 29% (anticipation windows; O3 refuted), the axle
model 11%, `closest_s` 9%, digest formatting and FNV ~14% (fixed by the digest definition).

## 7. Proposals (not applied)

See [sim-speedup-proposals.md](sim-speedup-proposals.md).

## 8. Time to an accepted fix (user requirement, 2026-11-13)

Measure: the time from one fix to a passed acceptance, not the speed of one run. Race count,
length and criteria stay as they are. Numbers on HEAD, this machine (8 cores / 16 threads).

**Where a tick goes (HEAD, profile + counters).** Driver 61% (of which the lead prediction 39%:
60 steps of a 30-60 sample speed window 25%, the axle model 12%), vehicle physics 20% (ground
probe 16%), digest formatting and FNV 14%, monitors about 3%, allocation about 1.5%, contact and
wake (the N^2 parts) 0.3%. One race on an idle core: 4.19 ms/tick, about 905 s.

**Ceiling of bit-identical speed-up.** What is left is about 1.2-1.3x (an exact faster float
formatter for the digest, monitors, allocations, `lower_index`). `-C target-cpu=native` keeps the
digest but gives 2%. Reducing the prediction's work changes results. Sharing the common prefix
of the four arms of a seed: they part at tick about 13 200 (`PB2_HASH_EVERY`, seed 1), about 5%.
Threads inside one race are possible bit for bit, but an acceptance already fills every core, so
they shorten only small sets (checks, the last race of a wave). Floor of a 49-race acceptance on
this machine: 49 x 905 core-s / about 10 effective cores = about 75 min.

**Tiers.**
1. Daily suite: `python -I tools/test-fast.py` runs exactly the binaries of `cargo test --release
   --workspace` side by side (longest first, doc-tests alongside; a binary with wall-clock budget
   asserts that fails under the load is rerun alone). Measured: 173 s after touching
   `sim-driver` (build 86 s + run 88 s), 867 passed, the same count as `cargo test` (build 92 s +
   tests 175 s = 267 s).
2. Per-fix checks: workspace (tier 1), fixtures, the replays, and the 6B 18-race set (about
   11 000 core-s: about 20 min at `-P 8`, was about 60). A replay now re-simulates the race up to
   the scene; a World snapshot would make each one tens of seconds, but needs `Clone` or
   serialisation in frozen-crate types (Opus gate, not done).
3. Acceptance: `tools/accept-6c.sh` runs the same 49 races, strategy arms first, controls last.
   With `FAILFAST=1` (only when the acceptance's frozen contract preregisters it) a race whose
   own evidence fails a zero-tolerance pool row (`pb2_6c_failfast`, through the pool's own
   `c6_read`) stops the queue; running races finish.

**Back-test of the fail-fast check** (`tools/speedup/failfast-backtest.py` on the committed
evidence of the six acceptances, rows as they are now): it fires in run 1 at `7,odd` (job 21 of 49:
hard criteria 7 and 5, the collapse), run 5 at `3,all` (job 8: Beached), run 6 at `8,all` (job 23:
the 64.7 s episode), each the race the record names. Runs 2 and 3 failed on rows that were
per-race zero gates then and are rates now; run 4 only on "does it pay", which needs every race.
At about 1 000 s per race at `-P 8`, the three runs would have stopped after about 17-50 min.

**Can a check of a few minutes predict an acceptance failure?** Not from the evidence: the failure
of each of runs 5 and 6 was a new type (two held cars side by side; the in-path predictor), not a
recurrence, and events at 3-5% per race need about 40 races to be seen once with 80%. Replays of
past scenes catch regressions only.

**Estimate, one fix to a passed acceptance (the fix right, the acceptance passing first time).**
- Base `c05d101`: checks about 1.5 h + acceptance about 4 h = about 5.5 h.
- HEAD: checks about 35 min + acceptance about 1 h 40 min (races about 80 min, workspace and
  fixtures about 8 min, perf row about 15 min with both halves at once) = about 2 h 15 min.
- With the remaining bit-identical items: about 1 h 45 min.
- On a machine with 49+ cores (all races at once, proposal): about 35-40 min.
- A failed acceptance with a preregistered fail-fast stop costs about 17-50 min instead of a full
  run. The largest term in the total is the pass probability: the third acceptance's design
  review puts a 36-race set's chance to pass every per-race zero gate at 16-33% for a true rate of
  3-5% per race, so a right fix still needs several runs on average. That is a criteria design
  question for the user, not changed here.

## 9. Threads inside one race (user requirement A3, 2026-11-13)

Status: Opus APPROVED (this session as the CLAUDE.md §2 gate). Replaces the non-goal of section 1
("no threading inside one race"): the user asked for it under the same bit-identity invariant.

**What runs in parallel.** Only phases in which every car's update reads data no other car's
update writes and writes only its own slot:
- the Driver phase (`Driver::update` of each car from the tick-start `NeighbourTruth`, dash and
  laps scratch; each Driver owns its state and random series);
- per physics tick, each car's `Vehicle::step_with_wake` + `world_to_track` + `sync_track_position`,
  after contact forces and wakes have been computed for all cars from the tick-start snapshot,
  serially and in index order as before. Each car gets a fresh `TrackGround` hinted with its own
  previous `s`, which is exactly what the serial loop's `set_hint` gave it;
- in the harness, the per-car digest text (`trace_text`, the same bytes as `fold_trace`).

Everything that combines cars (contact, wake, standings, race control, monitors, the hash chain)
stays serial and in index order. The FNV hash chain itself is serial: with a pool it runs on its
own thread (`PipedFnv`), fed each tick's texts in tick order, so it hashes the same bytes in the
same order. No float operation is reordered; the result does not depend on how many threads run
or which thread runs which car, so the pool size may change mid-race.

**Code.** `sim_core::pool::StepPool` (std only, no new dependency): persistent workers, a job is
`f(j)` for `j < n` claimed through an atomic counter, short spin then condvar sleep, a panic is
re-raised after every call has returned. sim-core keeps `#![deny(unsafe_code)]`; the only
`unsafe` is inside `pool.rs` (lifetime erasure of the job and disjoint per-index slots, behind the
safe `run_slots` / `run_slots2`), as sim-ffi does for its FFI module. `World::set_step_pool(None)`
(the default) runs the serial loops unchanged. No frozen crate is touched: `Driver` and
`VehicleEntry` were already `Send` and everything the observation borrows `Sync`.

**Switches (harness only).** `SIM_THREADS=n` fixes the pool; `SIM_THREADS_AUTO=cores,dir` resizes
it every 600 ticks to `cores / (entries in dir)`, 1..8 (the launchers keep one entry per running
race, so the last races of a set take the cores the finished ones left). `digest-check.sh` and
`accept-6c.sh` take `AUTO=<cores>`. The perf row never uses either (`perf-cpu.py` clears them). `SIM_POOL_SPIN=n` (spin count before a worker sleeps, default 1000) is read only by the `tickrate` example since the audit fix of 2026-12-21 (the library takes it as `StepPool::with_spin`); see [environment-switches.md](environment-switches.md) (audit note 2026-12-21).

**Bit-identity.**
- `pb2_6b_bench` 6 000 ticks at 1, 2, 4, 8, 12 and 16 threads and with spin 0..20 000: one digest
  `0x789891304644331d`; 16 concurrent races at 1, 2 and 4 threads each: the same digest.
- The 6B 18-race set with `AUTO=16` at 16 jobs (pools resized mid-race as races finished):
  `digest-compare.sh` against the 6045372 reference (`target/merge-verify`) prints
  `ALL 18 EQUAL` (`docs/evidence/sim-speedup/check-set-auto16.txt`).

**Speed** (this machine, 8 cores / 16 threads, otherwise idle).

| measurement | before | threads | speed-up |
|---|---:|---:|---:|
| one race (replay, 6 000 ticks), 1 vs 8 threads | 4.04 ms/tick | 1.04 ms/tick | 3.9x |
| one race, 1 vs 12 threads | 4.04 ms/tick | 0.99 ms/tick | 4.1x |
| 6B 18-race set, 16 jobs, 1 thread (`target/merge-verify`, master binary) vs `AUTO=16` | 1400 s | 1086 s | 1.29x |
| 6B 18-race set, 8 jobs (`target/merge-verify`) vs 16 jobs `AUTO=16` | 1816 s | 1086 s | 1.67x |

Throughput of a full machine (6 000-tick races started together, races per 100 s): 16 x 1 thread
42.0, 8 x 2 37.6, 4 x 4 32.8, 2 x 8 25.4, 1 x 16 14.2; 16 x 4 (oversubscribed, sleeping waits)
37.3. So threads add no throughput once every core has a race: they pay off for a single race
(replays, about 4x) and for the tail of a set, which `AUTO` fills. For the acceptance the larger
lever is to run 16 races at once instead of 8 (both hardware threads of each core); results do
not change with either.

## 10. Interim check: stop when the verdict is already FAIL (user requirements A2 and B5)

Status: Opus APPROVED (this session as the CLAUDE.md §2 gate). Use in an acceptance only when
its frozen contract preregisters it (text in [sim-speedup-proposals.md](sim-speedup-proposals.md)
(a)). It replaces the zero-tolerance-only fail-fast of the first proposal and is the group
sequential design asked for in B5.

**Design (deterministic curtailment).** After every finished race the launcher evaluates the
pool rows on the races finished so far. A row is reported only when the finished races decide it
as FAIL **whatever the remaining races give**; then no queued race starts, running races finish,
pool and perf row are skipped, and the verdict is "not accepted". Rows (`c6_certain_fails`,
`pb2_acceptance.rs`):
- grow-only over strategy arms, against fixed bounds: hard criteria (both rows), Beached/over 60 s
  (zero), criteria 2/11/12 on all arms (> 4), criterion 4 on all arms (> 9), pit-entry worst
  (> 7), mean (sum so far / 36 > 4.0), longest (> 7.0 s), strategy cars at the backstop,
  ServedOffMark / Unserved / UnsafeRelease / pit contact / forced over their limits, call to zone
  (> 120 s), largest share on a lap (> 60 %), distinct stop laps (< 4), and the rerun digest
  once `1,all` and `1,again` exist;
- arms against controls with at most 1 per control race (merge contact, criteria 2/11/12 on the
  pairs, races failing 4): every missing control race counted at its best for the row;
- arms against controls with an unbounded control sum (1b episodes, peaks > 8 m, incidents): only
  once all 12 control races have finished.

Never judged early (a missing race can move them either way): ended stops, first-two share,
undercut attempts and success, rank change, mode shares, does it pay, perf.

**Error probabilities.** The verdict function is the pool's, unchanged; the check only evaluates
it before the last race when the outcome no longer depends on the remaining races. So the
probability of rejecting correct code and of accepting bad code are exactly those of the one-shot
judgement. Stopping on a probability (stochastic curtailment, conditional power) or accepting
early was not adopted: the first raises the false rejection of correct code, the second is
impossible while zero-tolerance rows need every race.

**Evidence** (`pb2_6c_interim_backtest`, `docs/evidence/sim-speedup/interim-*.txt`).
- Equivalence: on recorded runs 2-6 (`target/pb2-accept-6c{2..6}`, every race present) the
  check's FAIL rows equal the pool's FAIL rows among the judged rows (asserted). The pool rows are
  computed by `c6_pool_rows`, the refactored body of `pb2_6c_pool`; its POOL lines are identical
  to the previous binary's on runs 2-6 (run 1 is in an older format and panics in both).
- Bootstrap from runs 3-6 (run 2 had the backstop bug), whole seeds of the same field drawn at
  random, 4 000 acceptances each, every order: no stop on a run the pool passes (asserted).
  - Realistic (the recorded races): pool fails 70.6 %; the check stops 51.4 % of the failing runs;
    mean races run of a failing run 47.3 (arms first), 48.3 (by seed), 45.8 (controls first).
    Most of these stops come late (pair rows), so their gain is mainly the skipped pool and perf
    row.
  - Bad code (each strategy race the incidents of two recorded races, as the criteria model):
    every run fails and is stopped; mean races run 19.9 (arms first), 23.1 (by seed), 30.4
    (controls first).
- The recorded runs as they are in `target/` (some failing seeds were re-run there after their
  fixes, so the record's own failures are partly gone): run 2 stops after job 2 (rerun digest,
  backstop), run 5 after job 48 (races failing 4); runs 3, 4, 6 do not stop. On the committed
  CRITERION evidence of all six runs (`failfast-backtest.py`, rows as now) the zero-tolerance part
  stops runs 1, 5, 6 at jobs 21, 8, 23 (section 8).

**Order.** Strategy arms first (`tools/accept-6c.sh`): best for bad code and for the
zero-tolerance failures that ended runs 1, 5 and 6; controls first is 1.5 races better on the
realistic world but 10 races worse on bad code.

**Launcher.** `FAILFAST=1 tools/accept-6c.sh <out> [jobs]`: after each race,
`pb2_6c_failfast` reads every race in `target/pb2-accept-6c6` whose `.digest` (its last file) is
newer than `<out>/started` (`PB2_6C_SINCE`; files of an earlier acceptance never count) and
writes `<out>/FAILFAST` on a hit. Tested end to end with recorded races (`REPLAY_FROM`,
`docs/evidence/sim-speedup/launcher-replay-*.txt`): run 2 stops after 8 races (41 skipped), run 5
stops on races failing 4, run 3 runs all 49; with run 2's files left in the race directory, run 3
still runs all 49 (the start stamp). The race set, seeds, lengths, criteria and thresholds are
unchanged.

## 11. Perf row on CPU time, beside the races (user requirement B4)

User condition (2026-11-13): implement only if the judgement does not change; show by evidence
that the new measurement gives the same verdict as the current one before switching.

**Current method.** `pb2_6c_perf`: R2 with no strategy, then R2 with strategy on all cars, each
alone after the races; gate `wall(all) / wall(none) <= 1.10`. About 2 x 770 s now.

**New method.** `PERF=together tools/accept-6c.sh`: the two halves (`pb2_6c_perf_arm`, the same
races in their own directories) start together with the acceptance races; the gate is the same
`<= 1.10` on the ratio of the halves' process CPU times (`GetProcessTimes`, user + kernel;
`tools/speedup/perf-cpu.py`). The wall ratio is printed too. Neither half uses step threads.

**Evidence** (`docs/evidence/sim-speedup/perf-cpu.txt`, HEAD binary; each line is one measurement of both
halves; load = other 6C acceptance races running at the same time):

| method | load | none wall / CPU | all wall / CPU | wall ratio | CPU ratio |
|---|---:|---:|---:|---:|---:|
| current: alone, one after the other (1) | 0 | 769.1 / 766.3 s | 765.3 / 763.6 s | 0.995 | 0.997 |
| current: alone, one after the other (2) | 0 | 766.6 / 764.9 s | 748.9 / 747.1 s | 0.977 | 0.977 |
| new: together, beside races (1) | 8 | 1064.3 / 1059.5 s | 1060.0 / 1056.0 s | 0.996 | 0.997 |
| new: together, beside races (2) | 14 | 1039.8 / 1014.5 s | 1032.6 / 1007.3 s | 0.993 | 0.993 |

Both halves give the same digests in every line (none `0xed2dddfaf9f0c824`, all
`0x36108520aa4dde84`), so they ran the same races. Under load each half takes about 40 % more CPU
(the two hardware threads of a core share it), equally for both halves, so the CPU ratio stays
put. The new method's ratios (0.993, 0.997) lie inside the spread of the current method's own repeats (0.977-0.997); the largest difference between any two measurements is 0.020, a fifth of the 0.10 between the measured ratio and the gate, and every measurement passes. The current method's spread comes from the machine changing between its two halves; the new one runs both halves in the same conditions.

**Decision.** The judgement is the same (same verdict on every measurement, differences far below the margin), so the switch meets the user's condition and is implemented: `PERF=together tools/accept-6c.sh` starts both halves with the races and prints `PERF ... on CPU time (gate <= 1.10): PASS|FAIL` at the end; `pb2_6c_perf` stays for the old method. It changes how a preregistered row is measured, so an acceptance uses it only when its contract preregisters it (the 6C session). Saving: the row's 2 x ~770 s leave the critical path; the two extra processes slow the races by about 2/51 of the race phase.

## 12. Time to an accepted fix, updated (2026-11-13, after sections 9-11)

This machine (8 cores / 16 threads). Criteria, race set and lengths unchanged.

**The remaining bit-identical items (requirement A1).** The single-thread items of section 8
were not done: by the profile monitors are about 3 % and allocation about 1.5 %, and the float
formatting of the digest cannot be replaced exactly without re-implementing the standard
library's shortest-representation printing. The 1.2-1.3x is taken instead where it is free and
exact: 16 races at once use both hardware threads of each core (18-race set 1816 s at 8 jobs ->
1400 s at 16 jobs on the master binary, 1.30x; `target/merge-verify`), and with a step pool the
digest text is formatted on the pool and hashed on its own thread (section 9).

| step | as run now (`target/run6c7.sh`) | with sections 9-11 |
|---|---:|---:|
| workspace | `cargo test --workspace` ~4.5 min | `tools/test-fast.py` 2.3 min (870 passed) |
| fixtures | ~5 min | ~5 min (not changed) |
| 49 races | `-P 8`: 6 waves of ~1000 s + 1 race, ~1 h 55 min | `-P 16 AUTO=16`, perf beside: ~3 waves of ~1040 s + a threaded tail, ~1 h |
| perf row | 2 x ~770 s alone, ~26 min | beside the races, 0 on the critical path |
| one passing acceptance | ~2 h 30 min | ~1 h 10 min |
| a failing acceptance, bad build | the same ~2 h 30 min | stopped after ~20 races: ~35 min |
| a failing acceptance, realistic | ~2 h 30 min | half stop late: ~1 h on average |
| per-fix checks (test-fast, fixtures, 6B 18-race set) | ~35 min (set at `-P 8`) | ~25 min (set at 16 jobs `AUTO=16`: 1086 s) |
| one replay of a race scene | ~13 min (one thread) | ~3.5 min (`SIM_THREADS=8`, about 4x) |

One fix cycle (checks + one acceptance): about 3 h -> about 1 h 35 min when it passes, about
1 h 25 min when it fails (realistic) and about 1 h when the build is plainly bad.

Total to a pass: the pass probability still dominates. The bootstrap of runs 3-6 (section 10)
gives 29 % per acceptance for code that behaves like those runs; at that rate about 3.4
acceptances are needed on average, so about 2.4 failed cycles + 1 passing one: about 5 h, against
about 10 h with the procedure as run now (same probability) and about 19 h at base `c05d101`.
A right fix that removes the failing behaviour raises the probability and shortens this
directly; that, and the criteria proposals of the 6C session, are outside this work.

Requires, before an acceptance uses them: `-P 16` and `AUTO=16` (speed only, results bit-identical;
no preregistration needed beyond naming the launcher), the interim stop (section 10) and
`PERF=together` (section 11) preregistered in its contract.

## 13. One run per commit, and the one-off "does it pay" check (2026-11-13)

User decisions (relayed 2026-11-13): no other machine; a small loss of quality is acceptable for
a large saving. "Does it pay" leaves the repeated acceptance and is measured once, as its own check,
after a safety acceptance has passed; it is measured again only when the strategist itself changes
(not after incident or safety fixes). The choice between the shorter acceptance designs (A or C,
`docs/evidence/sim-speedup/design-options-output.txt`) is the user's and is still open; this section
holds only what both designs share and changes no verdict.

**13.1 `tools/accept-run.sh` (SET=accept).** One queue for one commit, opt-in until a contract
preregisters it (sim-speedup-proposals.md (c)):
- one build; every race runs the built `pb2_acceptance` executable (no cargo per race, no cargo
  for the interim check, the pool and the 6B pool);
- the queue holds `1,again`, the strategy arms of `ARMS` (default `all odd even`; design A would
  use `all`), the 12 controls, then the 6B check set: `6b_r2 6b_r1 6b_mixed 6a_r2` and the twelve
  T races, `6b_t1_again`, `6b_reg` (the shorter ones last, to fill the tail). The 6B races are
  those of `target/6b-check.sh`, with the R2 isolation files for C8;
- the workspace (`tools/test-fast.py`) and the fixtures (the commands of `target/run6c7.sh`) run
  in the background beside the races; the perf row runs `PERF=together` as in section 11;
- `FAILFAST=1` stops as section 10, and also after a failing 6B race (its criteria are per race
  and cannot pass later);
- `verdict.txt` lists every failed gate (pool rows, any race that exited non-zero, 6B pool, C8,
  perf, workspace, fixtures) and `RUN PASS` or `RUN NOT PASSED`.
What is not shared on purpose: `6b_r2` and the perf "none" half are the same race (same digest),
but `6b_r2` runs with step threads and evaluates criteria, so its CPU time is not the perf half's;
both run (about one race of work, ~1 min of machine time).

**13.2 One-off "does it pay" check (SET=pay).** The 24 half-field races (`odd`, `even`, seeds 1-12
of the acceptance's seeds, full length) and `pb2_6c_pay`, which prints the row of 12.2 alone. The
row is the pool's own code (`c6_pay_row`, moved out of `c6_pool_rows`, so the POOL lines are
unchanged). On the recorded runs 4-6 it prints exactly the pool's lines (+0.181 FAIL, +0.201 PASS,
+0.028 FAIL). If it fails, it goes to the user and is not rerun (P1 and 12.2).

**13.3 Tests** (`docs/evidence/sim-speedup/accept-run-*.txt`):
- launcher with a stub executable (`tools/speedup/accept-run-test.sh`, 10 cases, all as expected):
  pass; a failing 6B race with and without FAILFAST; C8 mismatch; an interim stop; pool and 6B
  pool failures; `ARMS=all` (43 jobs); the pay set passing and failing;
- replays of recorded races (`REPLAY_FROM`): run 5 stops after `8,none` on "races failing 4"
  (as with accept-6c.sh); run 4 runs all 49 and fails only "does it pay"; the pay set on run 6
  prints +0.028 FAIL;
- the changed test binary: 28 passed, 36 ignored.
Not run: a full real run of the combined queue (it needs the whole machine for about 70 minutes,
and the seventh acceptance was running). The direct-executable race path is the one
`tools/speedup/digest-check.sh` used for the 6B set of section 18 (18 races, 1055 s).

**13.4 Time on this machine** (from measured numbers: 16 races at once run 3325 race-ticks/s, a
full race 216 000 ticks takes ~1040 s at that load; a race at 2 threads in the tail runs at 0.9 of
that rate; build 57 s; the 6B set alone 1055 s):

| run | work (race-ticks) | estimate |
|---|---:|---:|
| one run, current 49 races + 6B set + perf (`SET=accept`, jobs 16, AUTO=16) | 13.6 M | ~70 min |
| one run, design A (`ARMS=all`, 25 races) + 6B set + perf | 8.5 M | ~44 min |
| one-off pay check (`SET=pay`, 24 races, jobs 16, AUTO=16) | 5.2 M | ~28 min (16 races ~1040 s, then 8 at 2 threads ~580 s, build, pool) |

Before: the 6B set (1055 s) and the acceptance (~58 min) one after the other, about 75-80 min per
commit; now about 70 min with the current race set. The pay check is one-off: about 28 min once
per strategist version, not per fix.

## 14. Design A in the runner (user's decision of 2026-11-13)

The repeated acceptance becomes design A: 25 races, `1,again` plus 12 seeds x (all, none), 60
min. Preregistration text, numbers and re-judgement: [acceptance-design-a.md](acceptance-design-a.md).

**Code** (`crates/sim-core/tests/pb2_acceptance.rs`):
- `C6Design { half, ea, ep }`: `C6_NOW` (half-field races on, `ea = ep = 1`) and `C6_A` (no
  half-field races, `ea = 1.25 x 12 / 36`, `ep = 1.25`, the calibrated margins of
  `design-options-calibrated.py`, correct code passes ~0.6 in the model).
- `c6_pool_rows_d` and `c6_certain_fails_d` take the design. Count bounds over strategy arms are
  multiplied by `ea` (2, 4 and 9 of 36 become 0.83, 1.67 and 3.75 of 12), pair excesses by `ep`
  (+1, +2, +6, +3, +3), rates and per-race rows unchanged. With `C6_NOW` every bound is the old
  one (multiplied by 1.0), and `pb2_6c_pool` prints byte-identical POOL lines with master's
  `e415407` binary on runs 2-6. Design A leaves out the half-field hard row and "does it pay".
- Tests: `pb2_6c_pool_a`, `pb2_6c_failfast_a`, `pb2_6c_rejudge` (past runs under both designs,
  and whether the interim check with every race present equals the pool's judged FAIL rows),
  `c6_order("a")`.
- `PB2_TICKS` now caps every race of the harness (`runner::run`): smoke runs of the launchers
  only; unset in every acceptance, and then `opts` is used unchanged.

**Launcher.** `DESIGN=A tools/accept-run.sh` runs the 25 races (then the 6B set) and calls
`pb2_6c_failfast_a` and `pb2_6c_pool_a`.

**Re-judgement by the runner's code** (`docs/evidence/sim-speedup/rejudge-design-a.txt`): runs
2, 5, 6 FAIL and 3, 4 PASS under A, as in design-options; run 1 FAILs (backstop, contact
incidents, largest share on a lap), where the model, which has no pit or behaviour rows, said
PASS. Runs 5 and 6 are read from as-run directories rebuilt by `tools/speedup/asrun-dirs.py`
(four races were overwritten later by replays; acceptance-design-a.md section 1 has the details).
For every run the interim check with all races equals the pool's judged FAIL rows.

**Short real run of the whole flow** (`PB2_TICKS=6000 DESIGN=A FAILFAST=0 PERF=together AUTO=4
tools/accept-run.sh <out> 4`, beside the seventh acceptance; verdicts not judged, a 6000-tick race
cannot meet the criteria): 43 races by the built executable (25 acceptance, 18 6B), the 6C pool
(design A), the 6B pool, C8 (PASS), the perf halves on CPU time (ratio 0.995), 6B's fixtures (7),
procedure tests (9), F-P/F-U/F-H (3) all ran; 677 s in all. It found two launcher defects, fixed:
- the background workspace inherited `PB2_TICKS` and the thread variables, so harness tests ran
  capped; the workspace and fixtures now run with those variables unset;
- `tools/test-fast.py` then crashed writing a failing test's output to a cp932 console
  (`UnicodeEncodeError`), and the verdict did not count a missing summary as a failure; the
  launcher now sets `PYTHONIOENCODING=utf-8` and fails the workspace gate without a `binaries`
  summary line. (test-fast.py itself is unchanged; it fails the same way whenever a failing test
  prints a non-cp932 character to a cp932 console.)
