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
3. Further candidates, decided after re-profiling on top of O1/O2 and added here before being
   made: `closest_s` window scan, `window_min_v` / `drive_accel` inside `lead_trajectory`
   (frozen: only kinds (a)-(c)).

## 5. Verification per step

- Workspace `cargo test --release` (all digest/golden tests) must pass unchanged.
- The 6B check set (17 races + 6A R2, `tools/speedup/digest-check.sh`) on the candidate binary
  against the same set on the base `c05d101` binary (`target/speedup/ref-c05d101`):
  `tools/speedup/digest-compare.sh` must print `ALL 18 EQUAL`. Any moved digest reverts the step.
- Speed: `pb2_6b_bench` (6B R2 set-up, `PB2_TICKS`, default 36 000 ticks) with the base and the
  candidate binary started together (same load), repeated; report each wall time and the ratio.
  The bench digest must also be equal.

## 6. Results

(filled in as steps land)

## 7. Proposals (not applied)

See [sim-speedup-proposals.md](sim-speedup-proposals.md).
