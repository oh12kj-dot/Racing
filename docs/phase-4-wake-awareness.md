# TASK-4-6b — Driver wake awareness design contract

## Objective

Make a Driver conservatively account for the `AeroWake` actually applied to
itself when estimating **longitudinal braking capability**.  This is the
narrow correction required before `World::aero_wake_enabled` can return to its
product default of `true`.

## Scope

The World supplies each Driver only its own last-applied `AeroWake`; the Driver
uses it in its braking horizon, backward braking pass, F-1 kinematic cap,
Decision braking estimate, and Controller brake cap.  A private braking-only
adapter copies `PerformanceEnvelope` and scales only its aerodynamic
coefficients:

```
cd_a'       = cd_a       * wake.cd_mult
cl_a_front' = cl_a_front * wake.cl_front_mult
cl_a_rear'  = cl_a_rear  * wake.cl_rear_mult
cl_a_total' = cl_a_front' + cl_a_rear'
```

It reuses the existing axle-load and friction-ellipse calculation.  The
effective tyre deceleration is the minimum of the neutral and adjusted values,
so wake awareness cannot make braking more optimistic.  The drag contribution
uses the adjusted aerodynamic coefficient.  The lead vehicle's braking
estimate remains neutral: the follower must not assume that the leader is in
the same wake.

At low speed, `wake.rs` will return `AeroWake::NEUTRAL` for a follower below
the pre-registered `V_WAKE_MIN_MPS = 0.5`.  The existing `v_follow > 0`
branch already avoids literal `0/0`; this is a near-zero hygiene boundary, not
a claim that the current code divides zero by zero.

## Non-goals and invariants

- No lateral `mu_s` wiring, steering, traction, speed-profile regeneration,
  future-wake prediction, extra RNG, or reading another vehicle's wake.
- The eight wake-physics constants, clamps, pairwise maximum selection, and
  physical tick ordering remain unchanged.
- S-02 remains a separate scenario-design task after TASK-4-6b.
- `AeroWake::NEUTRAL` and wake disabled must preserve the current Driver path
  bit-for-bit, including RNG consumption and control output.
- Existing Cbeta, F-1, traffic-avoidance behavior, Following proportional law,
  minimum gap, and start/deadlock safeguards remain unchanged.
- `sim-line`, `sim-vehicle`, vehicle JSON, and public FFI/WASM APIs remain
  frozen.

## Permitted implementation surface

- `crates/sim-core/src/{world,wake}.rs`
- `crates/sim-driver/src/{driver,decision,planner,controller}.rs`, a new
  private `braking.rs`, and its `lib.rs` module declaration
- Directly corresponding `sim-driver` unit tests, `grid_spawn.rs`, and a new
  `task4_6b_wake_awareness.rs` integration test

`DriverObservation` may add `own_aero_wake: AeroWake`.  `Driver::update` keeps
its public signature.  Existing public Planner/Controller entry points retain
neutral delegating wrappers; wake-aware entry points are crate-private.

## Data flow

At the 60 Hz Driver phase, World passes the last wake actually delivered to
that car at the preceding physics tick.  Before a physics tick, and whenever
wake is disabled, the observed value is neutral.  Disabling wake must supply
neutral immediately even if the diagnostic cache still contains an old value.
The value is an observation held across the Driver preview, not a prediction
of future wake conditions.

## Acceptance and stop conditions

1. Before modifying Driver behavior, record the current HEAD's wake-on B2
   seed 7, 8, and 9 baseline.  Historical pre-Cbeta/F-1 values are not a
   baseline for this task.
2. Unit tests cover neutral bit identity, low-speed/finite boundaries,
   front/rear asymmetry, tyre and brake-torque limiting, Planner/Decision/
   Controller propagation, and neutral lead braking.
3. Wake-on B2 seeds 7, 8, and 9 pass B2-1 through B2-4 and B2-4c with both
   avoidance-off regression and avoidance-on product configurations.  Existing
   predicates, thresholds, and exclusions may not be changed.
4. Run the existing Following, T-RACE-10, performance, workspace release,
   clippy, and fmt gates with wake explicitly selected where appropriate.
5. Only after these gates pass may the default change to wake enabled; retain
   an explicit wake-off regression configuration.

If the B2 gate remains red, keep the default false.  Do not tune safety
coefficients, wake physics, minimum gaps, or classification rules.  Any need
for lateral control, traction changes, future prediction, or new safety
constants is outside this contract and requires a new design gate.
