# S-02 — close-following wake scenario redesign

Status: aligned circle acceptance passed (2026-09-30). This document replaces neither
the fixed wake physics nor the TASK-4-6b braking contract.  It defines only the
test harness needed to make S-02 a non-vacuous closed-loop observation.

## Problem and objective

The former S-02 used two `DriverModel::balanced()` cars, an initial 20 m gap,
and evaluated laps 1--6.  A balanced driver derives a 0.65 s target gap, so at
30 m/s its desired centre-to-centre gap is 25.5 m (`6 + 0.65v`), already outside
the old 5--25 m close band.  On `0bcadb4`, the existing wake-on scenario records
1.3% close/aligned ticks, below the unchanged 20% non-vacuity condition.  It
therefore cannot distinguish a real wake test from an unvisited observation
region.

S-02 shall instead prove: in a normally driven, deterministic, close-following
two-car run, enabling the current wake model does not violate the existing gap
floor or produce contact.  It measures the net closed-loop model, not a
standalone dirty-air coefficient, lap-time advantage, or general race safety.

## Frozen candidate scenario

Use the existing Aoyama Ring, `gt_proto_a`, seed 402, product-default traffic
avoidance enabled, six follower laps, the current first-lap evaluation start,
and the 200,000 simulation-tick limit.  Spawn the follower at `s=40 m` and the
leader at `s=52 m`; each uses the racing-line `t_at` for its own `s`.

Both cars use the same deterministic clean close-following model:

```text
pace = 0.6
braking_skill = cornering_skill = consistency = spatial_awareness = 1.0
racecraft = risk_tolerance = aggression = 1.0
error_rate = 0.0
reaction_time = 0.20 s
all remaining ability fields = 0.5
```

The three confidence inputs imply the existing 0.4 s target-gap endpoint, so
the ordinary planner targets `6 + 0.4v` rather than changing the planner or
injecting a test-only gap controller.  The 12 m start is above the 6 m safety
floor and inside the pre-existing wake range.  The test must not override
inputs, teleport cars, force speeds, change wake constants, or search seeds or
parameters after results are known.

## Predicates and order

The old numerical non-vacuity contract is deliberately retained:

- close band: `5 <= gap_s <= 25 m` and `abs(gap_t) <= 1.2 m`;
- wake-on close share: at least 20%;
- among wake-on close ticks, at least 99% have both `cd_mult < 1` and
  `cl_rear_mult < 1`;
- wake-on `gap_s >= 6 m` for every evaluated tick;
- no OBB/SAT contact in either on or off run; and
- wake-off multipliers remain bitwise `AeroWake::NEUTRAL`.

Before interpreting wake-on, run wake-off with this frozen scenario.  It must
finish, collect a nonempty window, have no contact, respect the 6 m floor, and
meet the 20% close-share condition.  Otherwise the result is
`INVALID_BASELINE`, not a reason to weaken a threshold or select another seed.
Wake-on must meet the same completion/safety conditions plus the wake coverage
predicate.  On/off mean gap, p10, minimum gap, multiplier averages, and lap
times are reporting data only; no direction of their difference is an
acceptance condition.

## Boundaries and verification

This task may change only the S-02 test harness and this documentation plus
current-state records.  `wake.rs`, Driver/Planner/Controller behaviour,
vehicle physics, B2, and all production defaults are frozen.  The harness must
continue to use normal 60 Hz `World::step_sim_tick` operation (with its existing
four 240 Hz physics ticks); it must not make claims from an unsynchronised
simulation-tick gap / physics-tick wake pair.  If physical-tick alignment is
needed for a future stronger predicate, that is a separate design task.

Run the frozen wake-off feasibility check first, then wake-on, repeat the same
run for determinism, and finally run the targeted test, fmt, clippy, and the
workspace release suite.  Any failed feasibility, gap, contact, completion, or
finite-state condition stops this task.  It does not authorise a Driver or wake
physics change.

## Candidate result

The frozen candidate was measured wake-off before wake-on. It failed the
feasibility gate with a 1.7% close-band share (required: 20%). No initial gap,
model field, seed, threshold, or wake constant was adjusted after that result.
The candidate is therefore rejected and its temporary harness change is not
part of the accepted S-02 test. A subsequent design must use this observation
as input and either define a distinct causal scenario mechanism or explicitly
retire the 20% closed-loop predicate; it may not search parameters for a pass.

## Next frozen mechanism: constant-curvature fixture

The next and only proposed successor is a synthetic, flat 60 m-radius closed
circle using the existing `TrackDefinition`, `Track::build`, and
`RacingLine::generate` paths. It removes the changing straight/corner speed
regimes that make the Aoyama whole-lap share a poor exposure measure. It keeps
seed 402, the 12 m start, the deterministic close-following model, six laps,
normal Driver and physics, and traffic avoidance enabled. No input override,
teleport, speed forcing, gap controller, production API, or wake-physics
change is permitted.

Before dynamic execution, the generated line must be checked over one lap for
finite data, near-constant curvature and lateral position, and a speed-profile
maximum no greater than 47.5 m/s. The last limit is the feasibility implication
of `6 + 0.4v <= 25`, not a new outcome threshold. Then exactly one wake-off
baseline run must satisfy the existing 20% close share, 6 m gap floor, no
contact, finite completion, and neutral multipliers. Only then may the same
wake-on run check the unchanged safety and 99% wake-coverage predicates. A
failure of this single candidate permanently leaves S-02 diagnostic/pending;
it does not authorise a radius, seed, model, or threshold search.

## Constant-curvature result

### Bounded observer contract

The read-only design judgment permits `world.rs` to add
`step_sim_tick_observed(FnMut(u64, &Track, &[VehicleEntry], &[AeroWake]))` and
private shared stepping helpers. This is the sole exception to the previous
production-API prohibition. No stored telemetry, copied snapshots or World
fields are added. The observer runs after wake computation and before any
vehicle advances, borrowing the same wake buffer passed to `step_with_wake`.
Existing public step/manual/override methods use a no-op observer through the
same helpers. Driver remains 60 Hz and inputs remain held for four physics
ticks. Callback panic aborts stepping.

The circle coverage runner now samples geometry and applied wake at each
240 Hz boundary. Evaluation membership is determined from the callback's
follower lap count, `1 <= laps_completed < 6`. The 20% close share, 99% wake
coverage and 6 m gap floor are unchanged. Static, off/on and measurement
repeatability tests pass with this aligned sampling. Observed and ordinary
seeded AI runs match VehicleState, coordinates, laps, wakes and tick counters
for 120 simulation ticks under both wake settings; callback count/order and
initial geometry plus disabled neutrality are checked.

Integration: workspace release tests passed on `85be1b4`. A normal test now
compares every recorded gap, lateral-gap, cd/rear-cl sample bitwise across two
runs for both wake settings, plus first-lap times and the contact flag. It
passes; this establishes recorded-measurement repeatability. Normal versus
observed AI stepping also passes the VehicleState/coordinate comparison.

Follow-up: the circle runner now asserts finite position, velocity, angular
velocity, coordinates, engine rpm, downforce and forward speed, zero physics
recovery, and centre-point containment within road widths on every simulation
tick. Both cars must complete six laps. All four circle tests and targeted
clippy pass. This is 60 Hz centre containment, not full-body 240 Hz containment.
The observer exception above closes physical-tick alignment. Its focused
test recomputes wake from callback geometry, checks multiplier bits and the
retained applied buffer, and verifies moving geometry against the preceding
physical output. The workspace release suite passes with the shared stepping
implementation; the subsequently added focused unit test also passes.

The static fixture gate passed: racing-line lateral position was -4.5252 to
-4.5211 m (constant inner-line offset), and its maximum speed was 27.851 m/s.
The wake-off feasibility gate and the same wake-on acceptance run both passed.
The production model and wake constants remain unchanged. The new test remains
ignored because it is an explicit, long-form scenario acceptance; the former
Aoyama S-02 remains a separate failing diagnostic rather than being rewritten.
