# Predictive safety bound (ADR-0012)

2026-10-28. **OPUS DESIGN CONTRACT: APPROVED.** The user chose this direction
on 2026-10-28 ("予測ベースに変更"). It replaces the worst-case safety bound
`v_S` of `interaction-model.md` §3 as the normal-case bound.
`crates/sim-driver/**` is unfrozen for this scope; `crates/sim-vehicle/**`
stays frozen.

## Why

`v_S` assumes the lead may brake at ego's full capacity at any moment. With
ego's reaction lag it requires a gap of at least `d0 + v·τ` behind an aligned
lead: about 20 m at 50 m/s. Measured Pressure gaps never fell below 9–13 m.
P5-B attacks then started 18–56 m back and never reached an overlap (two
failed runs, reverted in 811c62c).

Racing drivers follow at 0.2–0.3 s because they know where and how hard the
car ahead will brake: both see the same corners. The worst case is reserved
for anomalies.

## Design

### 1. Lead expectation

For each in-path car c:

- **Pace estimate.** `p_c` is the observed ratio of c's perceived speed to the
  reference speed profile at c's station. It is an exponential mean with a
  3.0 s time constant, clamped to [0.80, 1.05], and initialised at 1.0 when c
  first appears. Inputs come from the TrafficView only.
- **Expected speed** at a station s ahead of c:
  `v_c,exp(s) = min(p_c·v_ref(s), v_c + a_acc·Δt)`. That is c's own
  pace-scaled profile, with its acceleration limited by the existing
  envelope's longitudinal acceleration.
- **Predicted trajectory** `x_c(t)`: integrate `v_c,exp` forward along s from c's
  perceived position, at 0.1 s steps over a horizon `T_h = 6 s`.

### 2. Expected-behaviour bound (normal case)

`v_P` is the largest current ego speed v (bisection, 24 iterations, over
`[0, v_cap]`) for which ego's predicted trajectory keeps a predicted bumper
gap `≥ d_pred = 1.0 m` to `x_c(t)` for every t in `[0, T_h]`. Ego's trajectory
is constant speed for τ, then the **minimum** of braking at `a_b` and its own
profile.

### 3. Anomaly fallback (worst case)

c is anomalous if any of these holds:

- its perceived deceleration exceeds what its expected profile implies by
  more than 3.0 m/s² for 0.1 s;
- its speed is below `0.85·p_c·v_ref` at its station;
- the existing spin or stop predicates (4-1 / 4-2) hold;
- it is outside the track limits.

The anomaly is latched until it has been clear for 2.0 s. While c is
anomalous, the existing worst-case `v_S` applies to it, and the Avoidance
emergency trigger is evaluated as now.

### 4. Composition

The safety term for car c is `v_P(c)` if c is normal and `v_S(c)` if it is
anomalous. `v_int` is the minimum over in-path and overlapping cars. Gap
regulation `v_G` is unchanged. The Pressure time gap floor `h ≥ τ + 0.1`
existed only for `v_S`, so it is removed; h stays
`0.20 + 0.20·(1 − aggression)`.

### 5. Removed

The Pressure corner extra gap (`c_corner·t_corner`, `T_OPEN` look-ahead, 2 m/s
release) was a stand-in for the missing lead prediction, and is deleted. The
prediction now covers a lead that is slower in corners. `c_corner` remains as
a measurement for the attack trigger (b).

### 6. Determinism

No new RNG. Bisection and integration are deterministic. The solo invariant
must stay bitwise: with no car in path, there is no change.

## Acceptance (preregistered, all required)

1. **Workspace.** Green, with behavioural tests unchanged and the solo
   invariant bitwise. Multi-car hashes are re-frozen with an old → new table.
2. **TASK-4-9 R1, R2 and the mixed field (60 min).**
   - Criteria 1–3 (centre gap), no deadlock.
   - Rear-end contacts outside the excluded windows: 0.
   - Reported: anomaly count, the minimum bumper gap of a Pressure follower
     (expected to fall well below the current 9–13 m; floor `d_pred`
     violations reported), contacts by kind.
3. **A two-car anomaly fixture.** A lead that brakes at full capacity
   unexpectedly on a straight (a scripted control override of the lead only)
   while a Pressure follower is at its gap.
   - The follower must not contact the lead.
   - The anomaly is detected within 0.2 s.
   - Committed before its run.
4. **Long gates.** grid_spawn B2, S-08 (no worse than its previous result), and
   B2 v11 (at least 10/11).

Then **PB-2**: restore the reverted attack machinery (73b5392 + 4c41554,
including Amendment 1) on this base. Run S-03, S-04 and the race-level
overtaking acceptance of `phase-5-overtaking.md` as **run 3**. The two-failure
stop rule restarts under this new base, and a bounded independent Opus audit
follows.
