# TASK-4-8 — Blue Flag / lapping

Status: Stage A authority contract frozen and implemented (2026-10-01);
Stage B1 signal transport is frozen and implemented; B2 yielding and
Stage C acceptance remain unfrozen.
The B2 feasibility observation requires a design change before behavior freeze;
see [evidence and next gate](phase-4-blue-flag-feasibility.md).

## Objective and stages

Implement deterministic race-authority detection of an upcoming lapping pass,
then connect a delayed discrete signal to safe Driver yielding, then run the
preregistered 24-car/60-minute acceptance. Authority alone does not complete
TASK-4-8. Existing physics, ranking, confirmed-lap semantics, wake constants
and traffic avoidance gates remain fixed.

## A: race authority — frozen contract

Allowed files: new `crates/sim-race/src/blue_flag.rs`, module exports and focused
race tests, plus a read-only `LapTimer::has_started() -> bool` getter returning
the existing `started` field. Keep sim-race dependent only on sim-math/sim-track.
Do not change core, Driver, RaceTiming, Classification, standings, or LapTimer
state/counting/initialization/resync behavior. This freeze
approves authority implementation only, not TASK-4-8 completion or yielding.

### Public boundary

Use `BlueFlagAuthority::new(&Track, car_count, BlueFlagConfig) -> Result<Self,
BlueFlagError>`, `update(tick, &[BlueFlagCar]) -> Result<&[Option<BlueFlag>],
BlueFlagError>`, `flags() -> &[Option<BlueFlag>]`, and
`reanchor(tick, &[BlueFlagCar]) -> Result<(), BlueFlagError>`.
Store immutable length and S/F geometry at construction; no Track mutation or
track replacement. Stable identity is the slice index for the whole authority
lifetime; retired cars remain in the slice. Reordering cannot be inferred and
is forbidden. A new race/grid requires a new authority.

`BlueFlagCar` has `confirmed_laps: u32`, `s: f64`, `eligible: bool`, and
`timing_started: bool`. The caller supplies
`RaceTiming::timer(i).laps_completed()` and `.has_started()` after updating
RaceTiming at the same tick. `has_started` reports the existing timing epoch:
true if initialization/resync landed on S/F or the initial outlap was discarded.
It is not inferred from laps, elapsed ticks, current s, or last_lap presence. Eligibility is the caller's conjunction of Green,
released, not retired and not checkered; authority never infers eligibility
from lap count or speed. All snapshots, including ineligible cars, are checked.
`BlueFlag` has `passer: usize`, `episode: u64`, `issue_tick: u64`.
Episode IDs start at 1, increase globally on each issuance, and never repeat
within the authority lifetime, including after cancellation/error/reanchor.
Flags are car-indexed; one yielding car has at most one active passer. A passer
may flag several yielding cars. No RNG, wall time or hash-map iteration order.

Configuration is caller-supplied, with no production defaults in Stage A:
`approach_m`, `retention_m`, `release_clearance_m`, `max_progress_m`.
All are finite and satisfy `0 < approach_m < retention_m < L/2`,
`0 < release_clearance_m < L/2`, `0 < max_progress_m < L/2`.
Length is finite and positive, S/F is finite in `[0,L)`, and car count is positive.
`max_progress_m` bounds absolute movement per accepted update, without scaling
by elapsed ticks; a missed interval requiring a larger move needs reanchor.
Invalid construction returns an error, never a panic.

### Detection and bounded history

Let `r_i = (s_i - start_finish_s).rem_euclid(L)` and
`p_i = confirmed_laps_i * L + r_i`. For a candidate passer P and yielding car Y,
`gap = (s_Y - s_P).rem_euclid(L)`. Issue only when both eligible, both
`timing_started == true`, and not in reverse recovery (below), `0 < gap <= approach_m`, and upcoming lap index

```text
k = i64(laps_P) - i64(laps_Y) + (if r_P > r_Y { 1 } else { 0 })
```

is at least 1. The both-started gate is required: during the initial outlap,
P and Y may both have confirmed laps 0 while Y alone crosses S/F without an
increment, making the ungated k=1 despite ordinary same-lap travel. Defer that
pair until both timers have started; then apply the existing confirmed-lap
formula. A started yielding car with confirmed laps 0 remains fully eligible
for a genuine first lapping pass. This is the integer form of `p_P - p_Y + gap >= L`, avoiding
floating cancellation at an exact lap threshold. Coincident positions and
exact half-lap separation never issue. Use minimum gap, then lowest passer
index for exact ties; iterate yielding indices ascending for episode allocation.
An active passer remains latched even if another becomes nearer. Active flags
retain their original episode and issue tick across refreshes.

Keep one completed watermark `Option<i64>` for each ordered `(P,Y)` pair;
reject a candidate when `k <= completed[P,Y]`. On completion store the maximum
of the previous watermark and the latched issuance k. Retain these watermarks
for the whole authority lifetime, without tick expiry or eviction. They are
O(N²), with at most one slot per pair; no unbounded episode/sample log. Thus a
completed pair/k never reissues after waiting or eligibility changes, whereas
a subsequent genuine additional lapping encounter with greater k may issue.
Cancellation does not advance the watermark and permits a fresh episode for
the same k when a later update again meets issuance conditions.

Spatial retention, rather than elapsed time, defines active lifetime. On issue
store unwrapped pair separation `q = -gap`. Each later valid update adds
`delta_P - delta_Y` to q, using geometric signed deltas. This avoids confusing
an actual pass with the circular gap jumping close to L. Retain for
`-retention_m <= q < release_clearance_m`, including q=0. Complete and clear
at `q >= release_clearance_m`; cancel and clear at `q < -retention_m`, eligibility
loss of either car, or strictly negative geometric movement by either car.
An active flag does not expire merely because cars stop. Completed/cancelled
flags cannot be replaced in the same update; selection resumes next update.
Other initially idle yielding cars may issue in that update. Do not re-evaluate
latched k from current wrapped positions while a flag is active.

### Validation, reverse travel and recovery

Require exact car count, strictly increasing accepted ticks, finite s in
`[0,L)` (reject L, negative s, NaN and infinities; do not silently wrap), and
nondecreasing confirmed laps for every car. Require `confirmed_laps > 0` to
imply `timing_started == true`; a false started value requires laps 0. Once
accepted true, timing_started cannot regress to false, including on reanchor.
Report violations as a car-indexed timing-provenance error. On an ordinary update, a false-to-true
transition must have laps 0 on both samples and land
on S/F within the existing LapTimer on-line tolerance (`1e-6 m`) or perform
an actual forward S/F crossing. This allows LapTimer's pre-start resync onto
S/F without creating an inferred lap; movement bounds still apply. Reanchor
may accept false-to-true with any nondecreasing lap count without geometric
continuity (the resulting started value is true), because it
explicitly asserts reconciliation with RaceTiming. Initial anchor may accept
either started value consistent with laps. First update anchors observations
and returns all None; subsequent updates may issue.

Between accepted snapshots use the same signed shortest displacement convention
as `Track::signed_delta_s`: `(-L/2,L/2]`. Require `abs(delta) <= max_progress_m`;
therefore an exact half-lap jump is rejected. Lap increments may be only 0 or 1.
An increment of 1 additionally requires an actual forward S/F crossing:
with `rel_prev = signed_delta_s(sf, previous_s)`, require
`rel_prev < 0 && rel_prev + delta >= 0`. A forward crossing may increment by 0:
LapTimer deliberately discards the initial outlap and suppresses re-forward
crossings below its S/F highwater. Zero increments on those movements are valid.
A backward crossing must increment by 0. Do not validate movement by subtracting
p: p may jump by approximately L in these legitimate cases. This authority
checks geometric plausibility and supplied count consistency, not full-lap
provenance; only RaceTiming supplies confirmed lap truth.

Maintain each car's signed geometric travel since its anchor and its maximum
previous travel, independently of confirmed laps. Negative movement is valid
input and cancels affected active flags, but prevents new issuance involving
that car until its current travel returns to or exceeds its previous maximum.
Use exact comparisons, no distance epsilon or new deadband. Reverse S/F and
re-forward oscillations thus neither teleport-error nor create flags on the
wrapped-coordinate discontinuity. At the restored maximum an idle eligible
pair may issue again if its k is not completed. The same observations and
comparisons must be used for all cars regardless of eligibility.

Validate the entire batch, checked episode allocation and all derived finite
arithmetic before committing observations, watermark or episode-counter
changes. Error variants distinguish configuration, count, tick, coordinate,
lap rollback/increment, timing provenance, progress and arithmetic/episode overflow (include car
index where relevant). Any update error clears all externally visible and
active flags immediately, but preserves the last accepted tick/snapshots,
travel/highwater, completed watermarks and episode counter. The rejected batch
is never a baseline. There are no partial per-car commits. A corrected retry
at the rejected tick is allowed if it is still greater than the last accepted
tick; normal validation still compares against that last accepted baseline.

`reanchor` is the explicit discontinuous-recovery operation. Validate shape,
coordinates, finite/config arithmetic, tick greater than last accepted tick,
laps not below the last accepted values, and the timing-provenance rules above. Permit larger geometric moves
and arbitrary nonnegative lap increments on this operation only. Clear all
active/output flags, replace the per-car observation/travel anchors (travel
and highwater zero), preserve completed watermarks and episode counter, and
issue nothing at the anchor tick. Subsequent updates resume normal checks.
A lap-counter rollback or tick reset requires a new authority/session; it
cannot erase completed suppression through reanchor. Reanchor asserts caller
reconciliation with RaceTiming and cannot prove skipped passes. An unsuccessful
reanchor has the same clear-flags/preserve-baseline error behavior as update.

### Required expected checks (before Stage A is accepted)

Use an exact synthetic authority fixture `L=1000`, `sf=0`, approach=100,
retention=150, clearance=20, max_progress=100 unless a case states otherwise.
Set timing_started=true for ordinary synthetic detection cases. After
anchoring, stationary valid snapshots may issue; coordinates below are
current samples and laps come from the described fixture.

| Boundary / sequence | Required result |
| --- | --- |
| P=(laps1,s190), Y=(laps0,s200) | Issue k=1 to Y; near upcoming first lap-down pass despite current p difference being less than L. |
| P=(laps0,s990), Y=(laps1,s10) | No flag: ordinary same-lap approach across S/F, k=0. |
| Rotate both coordinates and S/F by 300 modulo L | Identical passer/episode/tick outputs to unrotated fixture. |
| gap=100 / just above 100; gap=0; gap=500 | Issue / none; none; none. |
| Two eligible candidates at equal gap; nearer candidate appears after issue | Lowest index wins tie; original passer remains latched. |
| k=2 or greater | Issue normally; one flag per yielding car, not one per deficit. |
| q=-150 / just below -150 | Retain / cancel; cancellation may reissue same k next tick if conditions return. |
| q=0, q=19, q=20 | Retain, retain, complete/clear. Crossing q=0 alone is not completion. |
| Completed k returns within approach after arbitrarily many ticks or eligibility toggles | No reissue at k or lower; issue at k+1 with a new episode. |
| Loss of eligibility for either active car | Cancel immediately, no completion watermark; no same-update replacement. |
| Any negative movement of active P or Y | Valid batch, flag cancelled; no issue involving recovering car before geometric highwater is regained. |
| Reverse across S/F then forward to previous maximum with unchanged confirmed laps | Both accepted; no flag during reverse debt; no completed k reissue upon return. |
| delta=+100 or -100 / magnitude just above 100; half-lap jump | Accepted / progress error; progress error. |
| Lap +1 on forward S/F / +1 elsewhere / +2 / decrement | Accepted / lap error / lap error / rollback error. |
| Outlap forward crossing with lap +0, including nonzero S/F | Accepted, no false teleport or inferred extra confirmed lap; pair deferred until both timing_started values are true. |
| Actual RaceTiming sf=0.3*L, P=sf-20, Y=sf-10, both laps0; advance both 2m/tick | No flag throughout initial crossings: when Y first crosses P is not started; when P also crosses ordinary k=0. |
| Started P with laps1 approaches started Y with laps0 | Genuine first lap-down flag still issues. |
| timing_started true-to-false, false with positive laps, or false-to-true away from S/F without a crossing | Timing-provenance error; flags cleared and accepted baseline preserved. |
| false-to-true with laps0 via forward crossing or pre-start resync onto S/F | Accepted if normal coordinate/progress checks pass; never increment laps in authority. |
| NaN, infinity, s=-1 or L; wrong count; repeated/decreasing tick | Error, flags cleared, previous accepted baseline/watermarks/counter preserved. |
| A later-index invalid car after an earlier-index potential completion | No partial completion, issuance, counter or baseline mutation. |
| Corrected retry at rejected tick | Validate against last accepted baseline; fresh episode if eligible, never stale episode resurrection. |
| Teleport error then valid explicit reanchor | Anchor returns None for every car; next coherent tick resumes; completed k remains suppressed. |
| Invalid reanchor or lap rollback reanchor | Error with preserved baseline/history, all flags None. |
| Replay identical inputs/config | Exact equal flag/episode/tick outputs and error variants; bounded history independent of run length. |

Add an integration fixture that feeds actual RaceTiming at each tick and builds
BlueFlagCar laps and timing_started solely from its timers. Exercise initial outlap, at least two
confirmed laps, S/F reverse/re-forward highwater suppression and nonzero S/F;
assert the observations above without modifying timer semantics. Existing
sim-race tests must pass. Constructor invalid/boundary configuration, zero-car
and checked overflow paths require focused tests; no long-race or Driver
acceptance claim follows from this suite.

Scope limitation: issuance involving a car still on its initial outlap is
conservatively deferred, even if another car genuinely gains a physical lap
before that first crossing. The authority does not reconstruct a race-distance
epoch for arbitrary spawn locations or mixed on-line/outlap initialization.
RaceTiming's confirmed count semantics remain authoritative; this Stage A
contract establishes the normal shared grid-start path, not universal physical
lap-deficit truth for arbitrary mixed spawn conventions. Such a requirement
would need a separately designed timing-origin input, not guessed elapsed
phase or an authority-generated lap count.

### Stage A implementation evidence (2026-10-01)

Implemented `BlueFlagAuthority` and exports, plus the read-only existing-state
`LapTimer::has_started` getter. No core/Driver wiring or lap-count mutation.
`cargo test --release -p sim-race`: 56 passed, zero failed (14 new checks).
Focused release clippy with warnings denied, workspace fmt and diff checks pass.
Final `cargo test --release --workspace`: 304 passed, zero failed, 94 ignored.
Log: `target/blue-flag-workspace-tests.log` (local, ignored build artifact).
Ignored diagnostics/long gates and the Blue Flag 24-car/60-minute gate were
not executed; this result does not elevate their acceptance status.

The real RaceTiming initial-outlap regression failed before the started gate
at tick 5, with both confirmed counts zero, and passes after the correction.
The other provenance fixture initializes the stationary target on S/F so its
timer is started at zero confirmed laps; genuine lapping then issues/completes,
and reverse/re-forward does not reissue the completed encounter. Both zero and
nonzero S/F fixtures replay exactly. Before either timer starts, issuance is
explicitly deferred; arbitrary mixed spawn epochs remain unproven.

Design delegation explicitly requested `gpt-6.1-sol`, reasoning `medium`.
Runtime model/effort metadata was unavailable; this is requested configuration
evidence, not independently verified actual-model or post-implementation review.
This evidence covers authority only. B/C and TASK-4-8 completion remain open.

## B: Driver/core signal transport and yielding

The scoped [Stage B contract](phase-4-blue-flag-driver-contract.md) freezes
B1 discrete signal transport/perception delay/read-only telemetry only. B1
must leave all control outputs and existing RNG behavior bitwise unchanged.
B2 maneuver behavior is NOT FROZEN: existing incomplete OffsetPath cannot
honor a new target, and capped traffic is insufficient whole-maneuver coverage.
The linked contract specifies the bounded geometry/interruption observations,
candidate rules and preregistration required before B2 implementation.

App/test orchestration translates authority output to a Driver-owned discrete
signal via World; core does not import race types. Signal contains passer,
episode and validity tick, expires unless refreshed, and follows ordinary
perception delay. Disappearance invalidates delayed stale episodes.

Complete-maneuver priority: active Avoidance > BlueFlag > Scenario. Speed-only
avoidance must also suppress blue-flag lateral motion; existing avoidance's
scenario fallback remains preserved. No-signal behavior consumes no new RNG
and must match the existing state bitwise.

Choose deterministic geometry-derived safe windows with enough transition,
hold and checked return distance. Check corridor/vehicle-width clearance and
nearby traffic along the whole maneuver. Missing/truncated traffic coverage
defers yielding. Latch side selection. Reduce speed smoothly only after
lateral separation, keep existing F1/Following/envelope/rate-limit constraints,
and retain separation until clearance before a checked return. Blocked
sections mean normal safe driving plus an explicit deferral status.

Freeze approach/retention/release distances, curvature/clearance rules,
speed fraction/ramp and compliance opportunity budget before implementation.
They require engineering choices derived from geometry and existing transition
feasibility, rather than choosing them from successful simulation outcomes.

## C: acceptance

Preregister fixture/model/seed/config identities, episode/opportunity/contact
definitions, exposure minimum and stop conditions before executing. The old
stub requires zero contact during lapping handling and a report of ignored
flags; it provides no ignored-count pass threshold.

Use normal Aoyama/gt_proto_a, 24 cars and 60 simulated minutes with default
wake/avoidance. Require nonzero genuine issued/completed events. Attribute
contact to flagged/yielding cars from issue through return using aligned
physical-boundary observations. Record deferral reasons, missed opportunities,
cancellations and recovery. Keep finite-state/recovery/containment checks.

First test ordinary two-car lapping, occupied lane, speed-only avoidance,
hazard during yielding, blocked return, unsuitable sections, multiple passers,
S/F wrap, stale signal, repeatability and flag-free regression. Full workspace
checks and the long scenario follow only after the behavioral contract passes.
Failures preserve evidence and stop acceptance without seed/threshold tuning.
