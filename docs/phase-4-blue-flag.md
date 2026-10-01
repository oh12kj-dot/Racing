# TASK-4-8 — Blue Flag / lapping

Status: authority design proposed; yielding policy not frozen (2026-10-01).

## Objective and stages

Implement deterministic race-authority detection of an upcoming lapping pass,
then connect a delayed discrete signal to safe Driver yielding, then run the
preregistered 24-car/60-minute acceptance. Authority alone does not complete
TASK-4-8. Existing physics, ranking, confirmed-lap semantics, wake constants
and traffic avoidance gates remain fixed.

## A: race authority

Allowed files: new `crates/sim-race/src/blue_flag.rs`, module exports and focused
race tests. Keep sim-race dependent only on sim-math/sim-track. Neither race
nor core gains a dependency on the other.

Proposed input: stable car-indexed snapshots containing confirmed race laps,
track coordinate `s`, and eligibility (green, released, neither retired nor
checkered). Configuration contains approach/release distances and maximum
plausible progress per update. Output is a car-indexed optional flag with
passer identity, episode identity and issue tick. Authority owns bounded pair
history; no RNG or wall time.

Race progress must be S/F-relative:

```text
p = confirmed_laps * track_length + wrap_s(s - start_finish_s)
gap = forward_distance(passer.s, yielding_car.s)
upcoming_lapping = passer_progress - yielding_progress + gap >= track_length
```

Require passer physically behind within the approach window, strictly less
than half a lap. Lap inequality alone is insufficient across S/F. Choose the
nearest eligible passer, ties by stable identity; latch that passer until
release/cancellation. Clear after passing with release clearance, cancel on
eligibility loss or genuine retreat, and suppress reissue for the completed
pair/lap episode while permitting a subsequent additional lapping pass.

Validate finite coordinates, configuration, fixed car count, increasing ticks
and plausible progress before updating. Invalid input clears stale flags and
returns an error. Caller supplies laps from RaceTiming; do not modify World
lap counting, Classification, standings or LapTimer.

Before implementation, freeze the retention window and completed-episode
representation, coordinate validation rules and progress/rollback semantics
with explicit boundary cases. These details are not specified by the old stub.

Tests: first upcoming lap-down pass; same-lap approach across S/F; nonzero S/F;
distance boundaries; multiple deficits; ties/latching; release/reissue;
retreat; eligibility changes; NaN/count/tick/teleport errors; reverse and S/F
oscillation. Include a RaceTiming fixture for confirmed-lap provenance.

## B: Driver/core yielding (not implementation-ready)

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
