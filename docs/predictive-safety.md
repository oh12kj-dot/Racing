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

## Amendment 1 (2026-10-28, Opus, after PB-1)

[Results](predictive-safety-results.md): every gate passes, with zero contacts
of any kind in R1, R2 and the mixed field. But some car was latched
*anomalous* on 99.9% of ticks, so the worst-case `v_S` stayed in force and
Pressure gaps did not shrink (R1/R2 minimum 10.9 m).

The diagnostic shows that the expectation compared the lead with the profile
**at its exact station**. Real braking starts earlier than the profile's
braking point and is gentler. Of the deceleration-excess ticks, 59% were
where the profile implies no braking at all. The speed criterion also fired
in braking zones and at the start.

The fix uses one consistent **anticipation window**, for both the expectation
and the anomaly test: `W(s, v) = [s − 30 m, s + v·T_early]`, with `T_early = 1.0 s`.
Drivers start braking up to 1 s before the profile's braking point.

1. **Expected speed:** `v_c,exp(s) = min(p_c·min_{s'∈W(s, v_c)} v_ref(s'), v_c + a_acc·Δt)`.
2. **Deceleration anomaly:** perceived deceleration greater than
   `a_exp,max + 3.0 m/s²` for 0.1 s, where `a_exp,max` is the largest
   deceleration the profile requires anywhere in `W`. On a straight far from a
   braking zone that is about 0, so a sudden full brake is still detected. In
   a braking zone, normal braking is allowed.
3. **Speed anomaly:** speed below `0.85·p_c·min_{s'∈W} v_ref(s')`.
4. **The pace mean `p_c`** is updated only where the profile is non-decreasing
   in `W`, so a braking lead does not drag it down. It still starts at 1.0 and
   is clamped to [0.80, 1.05].
5. **Starting grid.** During the first 30 s of a race (the start phase of
   TASK-4-9) the speed criterion is suspended. The deceleration and 4-1/4-2
   criteria remain active.

Constants are fixed here. Re-run the anomaly fixture (same preregistration),
then the PB-1 acceptance runs. Also report the anomaly latch fraction, now
expected to be rare, and the minimum Pressure gaps.

**Amendment 1 ruling after the first implementation (2026-10-28, Opus).**

1. **Item 5 (30 s start suspension) is withdrawn.** The discriminating
   experiment shows it alone causes the full-width grid spin (task4_5 B1) and
   the B2 v11 #1 loss. On a standing start every car is legitimately below
   profile, and worst case is the right regime there, so the speed criterion
   stays active from tick 0. Items 1–4 stand.
2. **The B2 fixture failures are not safety findings** (v11 #4 and #5, and the two
   v9-calibrated precondition tests). Items 1–4 let followers track closer, so
   the tick-calibrated delivery conditions no longer hold. This is the fifth
   time a behaviour change has invalidated B2 placements. The fixtures are
   therefore made **robust instead of re-placed again**: fixtures **v12** deliver
   every scenario's flag **event-relative**, on the first tick the registered
   delivery precondition (passer gap and closing window) is met. They give a
   bounded wait and report `NO_DELIVERY` if it never holds. Predicates are
   unchanged.
   - The calibration-precondition tests that pin tick numbers are deleted
     together with the v11 calibration they tested.
   - Commit v12 before its run. v11 stays as history until v12 passes, then it
     is removed.
3. **Proceed:** the workspace (re-freeze the hash rows), the anomaly fixture,
   the PB-1 acceptance runs and B2 v12.

## Amendment 2 (2026-10-29, Opus, after the Amendment 1 runs)

[Results](predictive-safety-results.md), Amendment 1 section:

- Contacts are 0 of every kind, and criteria 1–3 pass.
- Pressure gaps fell to 4.9–5.5 m, the intended effect.
- The anomaly fixture passes.
- Open issues:
  - **(a)** Deceleration anomalies still cause about 83% of latches; some car
    is latched on 72–77% of observer ticks.
  - **(b)** B2 v12 #4/#5: a lapping passer sits at its *normal* following gap
    (43–46 m, closing about −0.5 m/s), so the yield never triggers.
  - **(c)** No blue flags were issued in the 60-minute races.

1. **(a) Deceleration estimate from a fit, not a difference.** The perceived
   speeds carry low-pass noise of about 1 m/s. A per-tick derivative held for
   0.1 s turns that noise into false decelerations.
   - The lead's deceleration becomes the **least-squares slope of its perceived
     speed over the last 0.2 s** (12 ticks).
   - Evidence first: in the same task, count deceleration-anomaly onsets over
     R1's first 300 s with the old and the new estimator. Adopt the new one
     only if onsets fall and the anomaly fixture still detects within its
     preregistered bound.
   - If onsets do not fall, stop: noise is then not the cause.
2. **(b) Lapping approach.** When the in-path lead is a lapped car (fewer
   confirmed laps, from the race-public data Engagement already uses), the
   gap regulation uses the Pressure time gap `h_press` instead of the normal
   following gap.
   - A lapping car closes on a backmarker; it does not settle behind it.
   - Safety is still `v_P`/`v_S`.
   - This also makes natural-race lapping reach the blue-flag trigger range.
3. **(c)** No action beyond (b). Blue-flag exposure is reported again after (b).

Re-run: the workspace (re-freezes), the anomaly fixture, B2 v12 (run 2,
unchanged spec), and TASK-4-9 R1/R2/mixed with the same metrics.

**Amendment 2 ruling (2026-10-29, Opus).** The evidence gate for item 1 went
against the noise hypothesis. With the least-squares estimator,
deceleration-anomaly onsets **rose** from 5,665 to 6,353 (R1, first 300 s). The
fitted decelerations are real (median 13 m/s²) and occur where the profile
window requires about 0, clustered at s 1000–1200, 2800–2900 and 100–200.

- **Item 1 is withdrawn.** The one-tick estimator stays: it detects faster
  (T0+21 against T0+25 ticks).
- **The latches are not false alarms of a noisy estimator.** They are real
  decelerations that the track profile does not explain, most plausibly
  braking caused by the lead's own traffic, which the model deliberately
  does not predict. Falling back to the worst case there is the intended
  safety behaviour.
- **The latch fraction is therefore a reported metric, not a gate.** What
  counts is that close Pressure following now happens (4.9–5.5 m) with zero
  contacts.
- The station clustering is recorded for the audit, which should check
  profile alignment at s 1000–1200 and 2800–2900.
- **Item 2 (lapping approach) proceeds** from the saved patch, without the
  estimator switch or the diagnostic print. Then run the workspace,
  re-freezes, B2 v12 run 2 and R1/R2/mixed as planned.

**Ruling after the lapping approach (2026-10-29, Opus).**

The lapping approach works as designed: the passer now closes to 27–37 m. B2
v12 then failed 5/11, all `NO_DELIVERY`, because v12's delivery window (gap
40–80 m) is a fixture-owned constant left over from the old following gap.
The production yield trigger accepts the passer at that range (`gap ≤ D_init(v)`,
about 76 m at 50 m/s, with the passer behind and not slower by more than
0.5 m/s).

Fixture delivery conditions must not be separate tunable windows; this is the
sixth placement failure. **Fixtures v13** therefore deliver each scenario's
flag on the first tick that the **production trigger predicate itself**
(`yielding.rs` `in_init_range` and the passer-behind and not-slower checks,
called directly) holds for the registered pair. The station windows of v12
stay, and predicates are unchanged. Commit v13 before its run.

- v11 and v12 remain history; their failing fixtures are already `#[ignore]`
  with reasons. Once v13 passes ≥10/11, delete v11 and v12.
- Races are unchanged. Nobody is lapped in 60 minutes, so blue-flag exposure
  stays an accepted note.
- **Then proceed to PB-2.**
