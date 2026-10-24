# TASK-4-8 B2 hybrid yielding contract

2026-10-24. **OPUS DESIGN CONTRACT / B2 FROZEN FOR IMPLEMENTATION UNDER ADR-0008.**
This unfreezes `crates/sim-driver/**` only for the B2 behaviour specified here
(the CLAUDE.md §2 gate, decided by Opus). It does not unfreeze
`crates/sim-vehicle/**`. Acceptance is hybrid:

- Offset algebra is exact at runtime (R5B).
- Geometry is checked by runtime samples, and the registered starts carry offline proofs.
- Closed-loop behaviour is accepted by preregistered tests and runtime monitors.

Where this conflicts with the B2 section of
[the driver contract](phase-4-blue-flag-driver-contract.md), this contract wins.
Its B1 transport and the A authority stay frozen and unchanged.

## Must preserve

- CLAUDE.md §5 invariants. The AI outputs only steering, throttle, brake, gear,
  clutch and DRS. Ranking, laps and fixed-step determinism are untouched.
- No new RNG. With no blue-flag signal, every Driver output and RNG stream is
  **bitwise identical** to HEAD for every existing test and seed.
- Existing Avoidance, Following, F-1, wake, envelope, rate-limit and pedal
  constraints. Priority is active Avoidance > BlueFlag > Scenario.
- sim-core stays ignorant of sim-race types. Translating authority output to
  signals stays in the wiring layer.

## Production authority values (engineering choices, fixed before closed-loop runs)

| Parameter | Value | Derivation |
|---|---|---|
| `approach_m` | 300 m | ≥ 2× the largest outward `offset_transition_length` at 50 m/s with reaction .35 (~110–130 m), leaving time for eligibility |
| `retention_m` | 400 m | approach + 100 m hysteresis |
| `release_clearance_m` | 20 m | ≥ projected half lengths + 10 m, the avoidance rear margin |
| `max_progress_m` | 100 m | unchanged Stage A test scale; ≫ 50 m/s × tick |

## Maneuver states (Driver-owned, latched)

`Idle → Pending(reason) → Outward → Hold → Return → Idle`. Separate branches:
`Interrupted → Settling → Hold`, and `Deferred(reason)` for blocked, coverage,
geometry, stale or avoidance cases. Side, passer ID and episode are latched
from initiation through the completed return. Losing feasibility defers or
interrupts; it never switches side.

1. **Side and target.** The pass corridor is the passer's perceived t ± (sum of
   projected half widths + 1 m). Candidates are the nearest constant offsets that
   clear the corridor on the left and on the right and keep the yaw-projected
   half width + 1 m inside `limit_bounds`. The smaller |Δt| wins, and an exact
   tie goes to +t (left).
2. **Initiation gate**, checked on the current tick only, with fresh data:
   - The signal is valid and not stale.
   - Avoidance is inactive.
   - The full traffic snapshot is complete.
   - The outward production `OffsetPath` (length `offset_transition_length`)
     plus a 5 m hold probe passes the geometry gates (G) and the traffic gate (T).
3. **Outward.** The production OffsetPath to the target, as Planner
   already supports.
4. **Speed reduction** starts only after *perceived achieved* separation: ego
   t is outside the pass corridor. The cap is `min(existing limits, 0.90·v_profile(s))`.
   It enters with a ramp ≤ 2.0 m/s² of cap decrease. That is below deliverable
   braking and pedal-rate limits, so existing Controller constraints can follow.
   The cap is released by an equal ramp after Return begins.
5. **Hold** at constant offset. Each tick revalidates G for the constant offset
   over the next `offset_transition_length + 5 m`, and T. When the hold
   geometry ahead becomes infeasible, and return is blocked, keep the offset
   while the constant-offset G still holds. Otherwise lower the cap to
   `0.80·v_profile` with the same ramp, so the passer completes, and report
   `HoldGeometryLimited`. There is no blind timeout.
6. **Return** requires all of the following on a fresh tick:
   - The passer is perceived ahead by its projected half lengths + 10 m.
   - Authority has released the flag, or the passer's flag episode ended.
   - The return OffsetPath passes G and T.
   If any is missing, the car stays in Hold and reports `ReturnBlocked`.
7. **Interruption by Avoidance during Outward or Return**, including
   speed-only avoidance. Avoidance takes ownership. The current lateral path is
   replaced by an R5B forward settling from the current (y,d,e):
   - Try the registered 16 (H,D) pairs in the registered order, with H/L ∈
     {¼,½,1,2} and D/(width+1) ∈ {⅛,¼,½,1}.
   - Take the first whose exact R5B certificate passes and whose sampled G passes.
   - If none passes, keep the existing incomplete OffsetPath (current
     production behaviour) and report `SettlingUnavailable`.
   - After settling completes, the car is in Hold, and leaving it requires the
     Return checks.

## Gates

**G (geometry, runtime-sampled; acceptance by test).** Sample the existing
≤5 m grid plus crossed knots, endpoints and the path's polynomial extrema.

- 1−Kq ≥ .5 (unfloored).
- |heading_add| ≤ .15 rad.
- |k_production|·v² ≤ .95·min(a_actual, a_planner).
- Yaw-projected body inside `limit_bounds` with 1 m clearance.

**T (traffic, from a separate full snapshot).**

- **Snapshot:** every other car, excluding self by ID, delayed by the existing
  perception delay, with an exact sample tick. It is capped at the race car
  count. Missing, duplicate, invalid or overflow coverage makes it incomplete,
  and an incomplete snapshot defers. It does not alter avoidance perception.
- **Prediction:** each car keeps constant s-speed and constant t-rate over the
  horizon `τ = (remaining maneuver length)/v + reaction_time`.
- **Uncertainty:** ±½·9.81·τ² longitudinally, and ±½·2.0·τ² laterally (a
  2 m/s² lateral-acceleration allowance).
  **Amendment (2026-10-24, Opus, before any closed-loop run):** the
  uncertainty is evaluated at each prediction time t, measured from the
  snapshot sample tick: ±½·9.81·t² and ±½·2.0·t². The bound is not the
  full-horizon τ at every sample. τ only sets the horizon end. This reading is
  the reachable set the formula intended. The full-horizon reading would give
  a lateral box of about ±10–16 m at every time, which spans the whole road
  and makes yielding impossible by construction. The correction comes from
  analysing the formula, not from observed outcomes.
- **Conflict:** a car conflicts when its uncertain box comes within the sum of
  projected half lengths + 10 m longitudinally, and the sum of projected half
  widths + 1 m laterally, of ego's planned path at the same time.
- **Passer exception:** the passer is exempt only when it is inside its own
  pass corridor and ego's path stays outside that corridor.
- **Revalidation:** T is revalidated every tick. A failure during Outward is
  handled like an interruption (rule 7). During Hold it keeps holding, and
  during Return it switches to settling.

These values are engineering choices fixed now. They are **not** tuned from
outcomes. A closed-loop failure triggers a design change, not a constant tweak.

## Runtime monitors (observation feature and tests; no behaviour change)

- A `Track::world_to_track_checked` variant returns (coord, converged, iterations).
  It is a new function, and the existing one stays bitwise unchanged.
- Per tick, for flagged and yielding cars, check the following:
  - The reference and wheel-contact projections converged (`|g| ≤ 1e−9`).
  - Every wheel is within limits.
  - No contact with any car.
  - No non-finite state, recovery or teleport.

## Acceptance (hybrid)

**Unit and planner tests:**

- No-signal outputs are bitwise identical across the existing suites.
- R5B settling selection follows the fixed order.
- C2 continuity at the interruption handover: (y,d,e) matches, within the
  R5B J1/J2 bound.
- Side latch, ramp limits and every deferral reason.

**Scenario fixtures:** each is ≤120 simulated seconds, at 240 Hz physical and
60 Hz telemetry, on Aoyama/gt_proto_a with default wake and avoidance. Seeds and
starting positions are fixed in a fixture file *before* the first run, and no
seed is retried. The fixtures are:

1. ordinary two-car lapping
2. occupied yield lane
3. speed-only avoidance during outward transition
4. lateral hazard during hold
5. blocked return
6. unsuitable geometry
7. two candidate passers
8. S/F wrap
9. stale or replaced signal
10. a repeated run, bitwise
11. flag-free baseline, bitwise against HEAD

The positive fixtures complete ≥1 genuine episode, including a checked return.
Each blocked fixture shows its named deferral or interruption. A run stops on
any of the following:

- contact involving either participant from issue through return
- a non-finite state
- recovery or teleport
- a monitor violation

**Stage C:** after the fixtures pass, a separate preregistration document is
committed first: 24 cars, 60 simulated minutes, the identities fixed. It
requires zero contact attributable to flagged or yielding cars, and a nonzero
number of completed episodes. It reports deferrals by reason, missed and
cancelled episodes, and monitor counts.

**Review:** one bounded independent Opus review of the interruption, traffic
and priority behaviour after root verification. Findings go through the normal
fix cycle.

Every test-accepted item is labelled `ACCEPTED_BY_TEST (ADR-0008)` in the
results. That label is not a proof.

## Implementation slices (sequential Sonnet tasks)

1. **B2-1, planner and path layer:**
   - an owner-aware lateral path that is either the production OffsetPath or an
     R5B settling (a production module from `blue_flag_r5b` logic)
   - interruption replacement
   - bitwise no-signal check
2. **B2-2, full delayed traffic snapshot and gates G/T**, with unit tests, plus
   `world_to_track_checked`.
3. **B2-3, the state machine, speed cap, wiring and authority values in the
   app/test orchestration, and monitors.** Then the scenario fixtures and the
   Opus review, followed by the Stage C preregistration and run.
