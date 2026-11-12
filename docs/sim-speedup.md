# Simulation speed-up (bit-identical)

Status: design contract, Opus APPROVED (2026-11-13, this session; the session runs on Opus and
acts as the CLAUDE.md §2 gate for the semantics-preserving refactors below). Branch
`claude/sim-speedup-f6f87d`, base `c05d101`. Results: section 6.

## 1. Objective and non-goals

Make one race run substantially faster with every registered digest and golden **bit-identical**.

Non-goals: no behaviour change, no new criterion, no change to how any acceptance row is measured
(the perf row and fail-fast proposals in section 7 are proposals only). No threading inside one
race: acceptance runs already fill the machine with 3-8 races in parallel, so intra-race threads
would buy little throughput and would change what the 6B/6C perf row measures.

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
