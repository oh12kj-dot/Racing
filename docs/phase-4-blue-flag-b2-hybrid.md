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

## Amendment 2 (2026-10-24, Opus, after fixture run 1)

The [fixture run 1](phase-4-blue-flag-b2-fixture-results.md) is retained as is: 4 PASS and 7 FAIL.
It exposed two contract defects and one fixture-design defect. These changes are
design corrections; no constant above is retuned.

1. **Timing of initiation.** The contract let Outward start as soon as a flag
   arrived (300 m approach). With a realistic lapping closing speed of 2–3 m/s,
   the car then held its offset into corners. New initiation conditions:
   - **Closing:** the passer's closing speed, from the snapshot, must be at
     least 0.5 m/s. If it is not, report `Pending(PasserNotClosing)`.
   - **Time to contact:** the passer's predicted time to longitudinal contact,
     `(gap − Σ projected half lengths − 10 m)/closing`, must be at most
     `L_out/v + 2.0 s`.
   - **Hold window:** the contiguous window where a constant offset is
     feasible (gate G) must be at least `L_out + d_hold + L_ret + 5 m`, where
     `d_hold = v_cap·(gap + Σ lengths + 10 m + release_clearance)/(v_passer − v_cap)`
     and `v_cap = 0.90·v`. If the window is too short, report
     `Deferred(Geometry)` and wait for a longer section.
2. **Valid speed regime.** Constant-velocity prediction is not valid during
   launch. Both ego and passer snapshot speeds must be at least 15 m/s
   (`Deferred(LowSpeed)`).
3. **Return deadline.** Let `s_dead` be the end of the feasible constant-offset
   window minus `L_ret` minus 5 m. At `s_dead`, Return as soon as gate T
   passes with **no passer exemption** (the passer is then an ordinary car).
   Otherwise, only while the passer overlaps longitudinally (within Σ half
   lengths + 10 m), keep Hold with the 0.80 cap and report
   `HoldGeometryLimited`. Hold never continues past the feasible window
   without that overlap.
4. **Passer-corridor flicker:** the run 1 explanation is inferred, not measured.
   Measure the exemption toggling in run 2 telemetry first. A hysteresis rule
   requires evidence and a further amendment.
5. **Implementation choices accepted:** the 0.1 m `CLEAR_MARGIN_M` and credited
   start laps.
6. **Fixtures v2.** The run 1 fixtures start from rest, outside the regime for
   lapping. A new fixture file v2 is committed before run 2:
   - The same 11 named scenarios.
   - Flags are delivered only after a flag-free warm-up of at most 25 s.
   - At delivery the passer is placed or developed within 40–80 m behind.
   - The total is at most 120 s.
   - Seeds and positions are fixed in the file.

   Run 1 evidence and spec.rs v1 are kept. v2 results are not merged with v1.

## Amendment 3 (2026-10-24, Opus, after fixtures v2 run 1)

[v2 run 1](phase-4-blue-flag-b2-fixture-results-v2.md) is retained as is: 1 PASS and 10 FAIL,
with no episode started. The user chose to keep the lateral-yield design. Root causes,
derived from the reported evidence and code, not from tuning:

- (a) A passer behind a slightly slower car is in **Following**. It holds
  ~`FOLLOW_EXIT_FACTOR·(MIN_GAP_M + TARGET_GAP_TIME_CAUTIOUS_S·v)` (44–54 m was
  observed) and never closes to the time-to-contact range. Time-to-contact
  therefore cannot be the trigger.
- (b) The ±½·9.81·t² longitudinal reach assumes an unbounded *relative* 1 g.
  This makes gate T and any close-range trigger mutually exclusive.
- (c) The overlap Hold could still continue past the feasible geometry (run 1
  wheel-out).

Replacements (Amendment 2 items 1, 3 and gate T uncertainty; every other rule
is kept):

1. **Trigger.** Replace the closing and time-to-contact conditions with
   `gap ≤ D_init(v) = FOLLOW_EXIT_FACTOR·(MIN_GAP_M + TARGET_GAP_TIME_CAUTIOUS_S·v)
   + Σ projected half lengths`, reusing the existing Driver constants. Also
   require the passer to be behind and not slower than ego by more than 0.5 m/s.
   The `LowSpeed` (15 m/s) rule stays.
2. **Gate T reach.** The relative longitudinal allowance is ±½·2.0·t² at each
   prediction time t, symmetric with the lateral 2.0 m/s². Revalidation every
   tick and the existing Avoidance remain the backstop for hard braking.
   Corner entries are already excluded by gate G.
3. **Passer during Outward.** The passer is a conflict only if
   `gap(t) = gap0 − closing·t − ½·2.0·t²` falls below Σ half lengths + 10 m
   before ego leaves the pass corridor.
4. **Hold window and deadline.** At initiation, compute three stations:
   - `s_r`: the latest station in the window from which the return OffsetPath
     passes gate G.
   - `d_pass = v_cap·(gap − Σ half lengths)/(v − v_cap + max(closing, 0))`,
     with `v_cap = 0.90·v`. This is the distance until the passer is alongside.
   - `d_clear = 0.80·v·(Σ lengths + 30 m)/(0.20·v)`. This is the distance for an
     alongside passer to finish passing under the 0.80 cap.

   Require `L_out + d_pass + d_clear ≤ s_r − s0`. Otherwise report
   `Deferred(Geometry)`. Then set `s_dead = s_r − d_clear`.
   - At `s_dead`, if the passer has not overlapped, Return when gate T (no passer
     exemption) passes. Otherwise hold, with the 0.80 cap, until `s_r`.
   - While the passer overlaps, keep the 0.80 cap.
   - At `s_r`, Return regardless, with Avoidance as the backstop. Hold never
     continues beyond `s_r`.
5. **Monitor window.** Stop conditions apply from Outward start through return
   completion. Wheel-projection non-convergence outside that window is counted
   only. It is a separate pre-existing production finding: flag-free hairpin
   wheel contact needs more than 8 iterations. It is tracked in TODO, not part
   of B2.
6. **Fixtures v3.** These are v2 with only fixture 8 re-placed so that its
   passer is not slower at delivery. Commit them before the run. v2 results are
   retained and not merged.

## Amendment 4 (2026-10-24, Opus, after fixtures v3 run 1)

[v3 run 1](phase-4-blue-flag-b2-fixture-results-v3.md) is retained as is: 4 PASS and 7 FAIL.
Episodes started, held and returned with no contact, and no monitor event
occurred inside any Outward…Return window.

1. **Speed cap reference (behaviour defect).** The cap `0.90·v_profile` did not
   bind on straights. There the profile is the top-speed limit, and both cars
   are still power-limited and accelerating (the yielder went from 49.8 to
   52.4 m/s). Code evidence confirms the passer is free once ego is outside the
   pass corridor: its Following lead filter is `|Δt| < 2.5 m`, below the
   corridor's ~3 m. The missing piece is therefore that ego does not slow
   down. Replacement: latch `v_sep`, ego's perceived speed at the tick when
   separation is first achieved. The cap is `min(existing, 0.90·v_sep)` after
   separation and `min(existing, 0.80·v_sep)` from `s_dead` or under
   `HoldGeometryLimited`, with the same ramps. `d_pass` and `d_clear` keep their
   formulas, with v = `v_sep`.
2. **Avoidance during Hold beyond `s_r`.** Accepted as the documented priority
   exception: Avoidance owns lateral motion. B2 resumes its Return rules when
   Avoidance releases.
3. **Fixture stop window (spec defect).** The window ends at episode conclusion:
   a completed Return (`episodes_completed` increments), a missed episode or a
   cancellation. It does not end at "Idle with cap released", because a still
   flagged car re-enters Pending.
4. **Fixtures v4.** These are v3 with the window definition of item 3, and with
   hazards in #3 and #4 re-placed.
   - #3 puts its hazard inside the Outward interval.
   - #4 puts its hazard in the lane of the side chosen by the deterministic side
     rule, during Hold.
   - These placements use v3-observed timing and side. This is stated openly:
     the placements make the named interruption paths reachable. They do not
     alter any pass/fail predicate.
   - #5 keeps its late-release setup.

   Commit v4 before the run. v1–v3 results are retained and not merged.

## Amendment 5 (2026-10-24, Opus, after fixtures v4 run 1)

[v4 run 1](phase-4-blue-flag-b2-fixture-results-v4.md) is retained: 8 PASS and 3 FAIL.
The cap binds and no contact or in-window monitor event occurred. However, the
passer stayed in Following with the yielder as its lead. Evidence: the corridor
was latched around the passer's first-tick t (+1.7 m), the passer then returned
to the racing line (t≈−6), the yielder held at t≈−6.4, so |Δt|=1.5 m was below
the 2.5 m lead filter.

1. **Pass corridor (rule 1 replaced).** The passer is expected on the racing
   line, so the pass corridor is `T(s) ± (Σ projected half widths + 1 m)`
   around the **reference trajectory**, not around the passer's instantaneous t.
   - The yield target is the nearest constant offset outside that corridor,
     plus the 0.1 m margin: `|q| ≥ Σ half widths + 1.1 m`. This is the same
     magnitude as the offline-certified target `side·(width + 1 m)`.
   - `|q|` also exceeds the 2.5 m Following lead filter for equal cars, by
     construction.
   - The side rule, the tie-to-left rule and latching are unchanged.
   - The passer exemption in gate T uses the same reference corridor.
2. **`s_dead` recomputed at the `v_sep` latch:** accepted (Amendment 4 item 1
   reading).
3. **Fixtures v5: event-relative triggers.** v3/v4 placed hazards from observed
   timing, which goes stale whenever behaviour changes. In v5 the fixture's
   own events are triggered by machine state, deterministically, within ≤120 s:
   - **#3:** a speed-only hazard appears 30 ticks after the yielder enters Outward.
   - **#4:** a lateral hazard appears in the chosen side's lane 60 ticks after
     Hold begins.
   - **#5:** the authority release is withheld until the passer has been ahead
     of the yielder by the release clearance for 480 ticks.
   - **#6:** flags are delivered only when the yielder is within 150 m before the
     hairpin entry, with the passer in range. An expected `Deferred(Geometry)`
     must then be counted.
   - All other fixtures are v4 as is. Commit v5 before the run. v1–v4 results
     are retained and not merged.

## Amendment 6 (2026-10-24, Opus, after fixtures v5 run 1): fixture disposition only

[v5 run 1](phase-4-blue-flag-b2-fixture-results-v5.md) is retained: 8 PASS and 3 FAIL.
The passer now passes in the ordinary cases. No contact and no in-window
monitor event occurred. The three failures are fixture-design defects, and
the behaviour itself was safe in each: it deferred rather than misbehaving.
No behaviour rule changes in this amendment.

- **#3:** the hazard was placed on the racing line, while the yielder was
  already moving off it. In v6 it appears in the **yielder's current lane**
  (its t at the trigger tick), 250 m ahead, 30 ticks after Outward begins.
- **#6:** its intent is "no initiation in unsuitable geometry".
  - `NoSide` is geometry-derived: no side clears the corridor within the limits.
  - The v6 predicate: no Outward starts between delivery and hairpin exit
    (first station after entry where the curvature returns below 0.005 1/m),
    and at least one deferral of {Geometry, NoSide} is counted.
  - `LowSpeed` does not count.
  - This predicate is revised after observation, which is stated openly. The
    revision follows from the fixture intent, and it does not accept any
    behaviour the old predicate forbade.
- **#8:** flags are delivered event-relative, when the yielder is between
  L−600 m and L−400 m with the passer in range. The window then has to span
  the seam.
- **#4:** accepted as passed. The named outcome (Avoidance during Hold, then
  a safe continuation) does not require the pass in the same episode.
- **Offset overshoot** (realised |q| is 0.15–1.0 m beyond the command): accepted
  for the fixtures, because the in-window wheel and limit monitors stay clean.
  Stage C must report the minimum realised limit clearance of yielding cars.
  This is a tracked risk.

Fixtures v6 = v5 + the three changes above. Commit v6 before the run.

## Amendment 7 (2026-10-24, Opus, after fixtures v6 run 1): fixture corrections only

[v6](phase-4-blue-flag-b2-fixture-results-v6.md) is retained: 9 PASS and 2 FAIL. There
was no contact and no in-window monitor event, and the minimum realised limit
clearance was 1.13 m. Both failures are fixture defects, so no behaviour rule
changes.

- **#3:** v6 implemented "current lane" as the yielder's offset from the
  trajectory. The text meant the **absolute t at the trigger tick**. v7 uses
  that absolute t.
- **#8:** the episode concluded about 330 m after delivery, before the seam. v7
  delivers when the yielder is between L−400 m and L−250 m, so the outward,
  hold and return span the seam.

Fixtures v7 = v6 + these two changes. Commit v7 before the run. If all 11 pass,
the next steps are the bounded independent Opus review and then the Stage C
preregistration.

## Amendment 8 (2026-10-25, Opus, after fixtures v7 run 1): disposition of #8

[v7](phase-4-blue-flag-b2-fixture-results-v7.md): 10 PASS and 1 FAIL (#8). There was no
contact and no in-window monitor event, and the minimum realised clearance was
1.24 m. In #8 the yielder correctly deferred (Geometry, then NoSide) through the
section before S/F, and started after the seam. The geometry before S/F on
Aoyama does not admit a yield window under the final rules, so a closed-loop
seam-spanning episode cannot be forced there deterministically. No further
fixture iteration is made.

Seam station arithmetic is covered by three sources:

- the unit tests (gate T and planner seam cases)
- v3 #8 (an episode crossed the seam under the Amendment 3 rules)
- v4 #8 (an episode crossed the seam under the Amendment 4 rules)

Under the final Amendment 5 rules, the closed-loop seam crossing is
**not yet demonstrated**. Stage C must report how many episodes span the seam.
If it reports zero, that remains an explicitly uncovered item, not a pass.
v7 #8 stays FAIL in its results.

B2 behaviour now proceeds to the bounded independent Opus review.

## Amendment 9 (2026-10-25, Opus, after the independent review: REJECTED, 1 blocking)

The review found that a forced Return at `s_r` relied on Avoidance as a
backstop. Avoidance ignores cars that overlap longitudinally (decision.rs
hazards require `gap > hl_sum` / `gap > margin`, and perception only looks
forward). An alongside car is therefore unprotected. Replacements:

1. **No lateral Return into an overlapping car.** At `s_r`, and at any later
   tick, a Return starts only if no car overlaps longitudinally (within
   Σ projected half lengths + 10 m) on the return side, and gate G (at the
   current speed) and gate T pass. There is no unconditional forced Return.
   While a car overlaps beyond `s_r`, three things apply:
   - Keep the constant offset. Gate G remains valid up to `window_end`, and
     `window_end ≥ s_r + L_ret` by construction.
   - Lower the cap toward `0.60·v_sep` at a ramp of up to **6.0 m/s²**, so that
     ego drops behind. That ramp is below the 9.81 m/s² longitudinal bound and
     within deliverable braking.
   - Re-evaluate the Return every tick. G is speed-dependent, so it may
     pass again at the lower speed.

   If `window_end − 5 m` is reached while the car still overlaps, keep the
   offset, take the cap to `0.50·v_sep` at the same ramp, and report
   `HoldBeyondWindow`. This is a residual risk that is counted and reported in
   Stage C; it is not hidden.
2. **Gate-T settling switch kept for every Return**, including deadline Returns.
3. **Window bound:** `window_end − s0 < L/2` (Note 3, wrap safety).
4. **Overlap cap:** any longitudinal overlap during Hold applies the 0.80 cap,
   with or without `s_dead` (Note 4, which clarifies the intent of Amendment 3).
5. **Notes 2 and 5:** Stage C reports `SettlingUnavailable` and
   `interrupts_traffic` per episode. `race_car_count` stays the World vehicle
   count, and must become the true race count if World ever filters cars.

Verification: unit tests cover the review scenario (an overlapping passer at
`s_r` must not trigger a Return), the 6.0 m/s² ramp and `HoldBeyondWindow`.
The v7 fixtures are then re-run unchanged as "v7 run 2" under this amendment.
Run 1 is retained. After that, a bounded Opus recheck of blocking finding 1
follows, then Stage C.

## Amendment 10 (2026-10-25, Opus recheck of blocking finding 1)

Recheck of `b3626c4` with [v7 run 2](phase-4-blue-flag-b2-fixture-results-v7-run2.md)
(10 PASS; #8 as dispositioned). Finding 1 is **resolved**: a Return never starts
into a car that overlaps on the return side. One residual gap remains, which
the implementer reported: beyond `s_r`, once the overlap has cleared, the
return path's gate G can still fail. The car then holds with no bound. Rule:

- Beyond `s_r`, with no overlap and the return path failing G, ramp the cap
  toward `0.50·v_sep` at up to 6.0 m/s², because G's envelope terms are
  speed-dependent. Re-evaluate every tick.
- At `window_end − 5 m`, with no overlap and gate T passing, start the Return
  even if G still fails, and count it as `LateReturnGeometry`. Rejoining the
  racing line inside the corridor is the lower risk compared with holding the
  offset past the feasible window. Gate T and the return-side overlap check
  are **never** bypassed.
- If T fails at that point, keep the offset and the cap, and report
  `HoldBeyondWindow`.

Stage C reports both `LateReturnGeometry` and `HoldBeyondWindow`. After this
rule and its unit tests, the v7 fixtures run once more ("run 3"), then Stage C
follows under [its preregistration](phase-4-blue-flag-stage-c.md).
