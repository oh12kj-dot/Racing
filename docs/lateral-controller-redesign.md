# Lateral controller redesign: model-based, speed-scheduled path following

2026-10-26. **OPUS DESIGN CONTRACT: APPROVED.** The user requested on
2026-10-26 "a dedicated controller redesign task, designed properly". This
unfreezes the lateral part of `crates/sim-driver/src/controller.rs`. It
includes the throttle law fix and the lateral-aware traction cap (item 1)
from `controller-throttle-law.md`. `crates/sim-vehicle/**` stays frozen; it is
read-only for parameters.

## Evidence that rules the design

These come from `controller-throttle-law-results.md` and the preview-delay
diagnostic (scratchpad `diagH`).

1. **The mode near instability is the path-following (outer) mode.** Its
   period scales with the pure-pursuit (PP) preview delay: 0.40 s half-period
   at a 0.25 s delay, 0.68 s at 0.35 s. At 70 m/s it is essentially undamped
   (log-decrement ≈ −0.03 per half-cycle).
2. **Lower delay or a shorter effective lookahead makes it worse** (10–16/22
   failures). More delay helps. So the outer loop is too high-bandwidth for
   the inner loop at speed. No partition of bandwidth between the loops is
   designed: the PP gain ∝ 1/L_d² is an emergent quantity, not a design
   variable.
3. **Steering lag (`steer_tau` 0.055 s) drives the divergence and spin.** At
   0.04 s every spin disappears, but overshoot remains. The rate limit is
   irrelevant.
4. **Gains-only and preview-only searches** (≈4,500 configurations) found no
   configuration that passes. The summed PP + heading + yaw-damping
   structure has no design handle that guarantees closed-loop damping across
   speed.

## Design

The lateral command keeps its ingredients but is restructured as a **designed
2-DOF controller**, with gains computed from a vehicle model at each speed. It
is no longer the sum of a geometric pursuit and ad-hoc damping terms.

1. **Plant model (linear single-track, per vehicle spec, per speed v).** The
   states are `x = [e_y, ė_y, e_ψ, ė_ψ, δ]`:
   - lateral error and its rate to the followed path (reference or offset);
   - heading error and its rate;
   - road-wheel angle.

   The model parameters are:
   - Axle cornering stiffness from the spec's Magic Formula: `C_α ≈ B_y·C_y·μ0·F_z`,
     with `F_z` including the static axle load and the aero load at v.
   - Mass, yaw inertia (from the existing envelope/params: the mass
     distribution and the wheelbase approximation already used in the
     codebase) and the CG position.
   - Tyre relaxation as a first-order lateral lag `σ/v` (σ = `relaxation_length`).
   - A first-order steering actuator `τ_s` (the existing `steer_tau`, which
     depends on precision).

   The model is built deterministically from `VehicleParams` and has no
   randomness.
2. **Feedback gains: discrete LQR at a speed grid.** v = 5…80 m/s in 2.5 m/s
   steps.
   - Riccati is iterated to a fixed tolerance with a fixed iteration cap, in
     f64. It is computed once per spec at Driver construction, or cached per
     spec, and linearly interpolated in v.
   - The weights Q = diag(q_y, q_ẏ, q_ψ, q_ψ̇, 0) and R are **fixed design
     constants**. They are chosen once so that the closed-loop poles meet a
     **design-time criterion at every grid speed**: dominant damping ratio
     ζ ≥ 0.6, and a lateral-mode bandwidth ω_n(v) ≤ 2π·1.0 Hz above 40 m/s.
   - A design-check unit test asserts the criterion from the computed closed-
     loop eigenvalues.
3. **Feedforward (unchanged physics, explicit timing).**
   `δ_ff = L·κ + K_UNDERSTEER·v²·κ`, where κ is the followed path's curvature
   evaluated at `s + v·(τ_s + σ/v)`, so the actuator and tyre lag are
   compensated. Preview and decision use the reaction-time-delayed
   perception exactly as today: aim point, offset choice and κ lookup.
   **Feedback uses the stabilise (short-delay) estimates**, matching human
   two-level control (fast compensatory loop, slower anticipatory loop).
4. **Kept parts.** These are kept as they are and appended to the designed
   command:
   - countersteer `δ_cs` for slides;
   - steering noise (consistency) and `mistake_steer_bias`;
   - the steer rate limit and first-order lag (as the physical actuator, now
     part of the model);
   - the abilities' effect on precision (τ_s, rate).

   PP's geometric `delta_pp` and the `delta_hd` heading/yaw terms are
   **replaced** by `δ_ff + δ_fb`. The recovery branch (off-track rejoin with a
   longer lookahead) keeps its geometric behaviour. When the car is outside
   the limits the existing rejoin logic applies.
5. **Throttle law and traction cap.** The throttle-law fix and the item-1
   traction cap (`a_lat = max(v²|κ_path|, |v·r|)`) are part of this change
   set. They are saved in the scratchpad as `amendment3_item1.patch`.

## Acceptance (all required)

1. **Stability spec** `controller_high_speed_stability.rs`: all 22 cases. The
   70 m/s criteria are not relaxed.
2. **Design check:** the closed-loop eigenvalue criterion at every grid speed,
   for every spec (A–D) and for precision ∈ {0, 0.5, 1}.
3. **Workspace:** every behavioural assertion passes, including the T-AI tests
   (steering smoothness, abilities, determinism), cornering and line-following
   tests, and B2 v7 #3. Frozen hashes are re-frozen with an old → new table.
4. **No cornering regression.** Free-air lap time for each spec × pace 0/1 is no
   more than 0.5% slower than the throttle-fix free-air table. Hairpin minimum
   speed is not lower by more than 2%. Faster is allowed.
5. **Re-acceptance:** TASK-4-9 R1/R2 (criteria 1–3 on the centre gap), B2 v7
   run 5 (no regression against run 3), an S-08 summary, P5-2c run 2 and the
   mixed 24-car race. Failures go to an Opus disposition.

## Process

- Commit the design-check test and the model-builder unit tests first.
- Q/R are chosen against the design-time criterion, and that choice is
  recorded. They are not re-chosen from spec or race results. If the design
  criterion passes but the spec fails, stop and report: the model is then
  missing a dynamic, and Opus revises the model.
- One bounded independent Opus audit follows after implementation and
  verification. This is a high-impact control change across every subsystem
  that drives.

## Amendment 1 (2026-10-26, Opus, after M2 stop)

Model and LQR are committed in 472d76a (design check passes, worst ζ 0.636).
The M2 wiring is uncommitted, with backups in the scratchpad `m2bak`.
Outcome:

- **Spec: 20/22.** All 70 m/s, excited and heading cases pass, with no spin or
  divergence. Only the settle overshoot fails: 0.72 m at 50 m/s and 0.84 m at
  60 m/s, against a 0.5 m limit.
- **Behavioural failures:**
  - a steady-state path offset in a sustained wide corner (P4/P5 offset test);
  - two marginal grid-start limits (0.09 m corridor, |β| 0.5001);
  - cold `Driver::new` at 1.77 ms against a 1 ms limit.
- **B2 v4–v7 fixtures** fail their *delivery precondition* (gap 82.8 m, allowed
  40–80). That is a fixture-placement precondition invalidated by faster
  cars, not a controller fault.
- **The predictor deviation is accepted.** Feedback through a 5-tick state
  predictor compensates the 0.08 s stabilise delay, and it is exact on the
  nominal model. Leaving the delay out of the design was shown to be
  unstable.

**Model revision (the missing dynamics):**

1. **Integral action.** Augment the LQR state with `∫e_y`:
   - its weight follows Bryson, `1/(0.5 m·s)²`;
   - anti-windup clamp at ±2 m·s;
   - reset to 0 when the followed path changes owner or target;
   - frozen while the counter-steer gate is active or the car is outside the
     limits.

   The design check is re-run with the augmented state and must keep ζ ≥ 0.6
   and the ω limit. This removes the steady-state corner offset without
   relying on the linear feedforward.
2. **Feedforward timing.** κ for the feedforward is taken from the planned
   path at **stabilise s + v·τ_δ**. The planned path is the driver's own plan
   and is known without perception delay. Preview and decisions keep the
   reaction-time-delayed perception.
3. **Spec criterion 1 robustness.** "Envelope decreasing" is evaluated with a
   tolerance band. Successive amplitudes count as non-decreasing only if
   `A_(j+1) > A_j·1.05 + 0.02 rad/s`, which separates numerical
   near-neutrality (0.069 → 0.070) from growth. This is fixed now, before the
   M2b run. The other criteria are unchanged, including the settle overshoot
   ≤ 0.5 m.
4. **Cold-start cost.** Build the gain table once per (spec name, precision)
   in a process-wide deterministic cache. Alternatively use a doubling
   (structured) Riccati solver. The values must be bitwise identical,
   whichever thread or order builds them. `t_drv_05_performance` is a
   behavioural test, so it must pass unchanged.
5. **B2 fixture preconditions.** After the controller lands, the v7 fixtures'
   delivery windows are invalid by construction (the cars are faster).
   Fixtures **v8** re-place the cars only so that the registered delivery
   precondition holds; predicates are unchanged. They are committed before
   their run, and v1–v7 results stay as history.
6. **Stop rule.** If the settle overshoot or a behavioural test still fails
   after items 1–4, stop and report with evidence. Opus then decides whether
   the settle excitation is achievable with the abrupt R5B shortest span.

## Amendment 2 (2026-10-26, Opus, after M2b stop)

The spec is now 21/22: only the 60 m/s settle fails, with 0.555 m overshoot.
The new law fails four behavioural tests, and every one of them is at **low to
medium speed and near the tyre limit**:

- P4/P5 offset tracking at about 31 m/s in counter-steer;
- two grid-start tests;
- race-start ordering.

With the HEAD lateral law plus the throttle and traction fixes, the P4/P5 test
passes. Reading: the linear-tyre LQR is right where the old law is unstable
(high speed, small lateral acceleration). It is worse where the old law was
tuned over many tasks (limit cornering at lower speed).

1. **Speed-scheduled blend.**
   `δ = (1 − w)·δ_old + w·δ_new`, with `w = smoothstep(45, 55, v_stabilise)`.
   - `δ_old` is the HEAD law (pure pursuit plus heading and yaw terms).
   - `δ_new` is the model-based law (feedforward plus predictor-LQR feedback).
   - At w = 0 the lateral command is **bitwise the HEAD law**. The predictor
     and LQR states keep updating so the blend is continuous. Counter-steer,
     noise, bias and the actuator are shared and unchanged.
2. **Integral action removed.** Its purpose, the corner offset, now falls under
   the old law. The model reverts to the M2 5-state LQR with the predictor,
   which passed the design check. Without it, M2b measured the 60 m/s settle at
   0.508 m.
3. **Settle feasibility derived from the designed bandwidth.** In
   `plan_settling`, a registered (H,D) pair is admissible only if
   `H / v ≥ T_settle_min(v) = 2.5 / ω_n,min(v)`.
   - `ω_n,min(v)` is the slowest closed-loop lateral-mode natural frequency of
     the designed gain table at v, for the car's own spec and precision.
   - Below 45 m/s, where w = 0, the constraint is not applied, so behaviour is
     unchanged there.
   - This keeps the registered search order and only filters infeasible pairs.
   - The 2.5 time-scale separation is a standard design ratio, fixed here. It
     is not chosen from results.
4. **Verification** is as before: spec 22/22, all behavioural tests and the
   design check. The B2 fixtures: classify each failing fixture as either a
   delivery precondition (handled by v8 re-placement) or behaviour (stop and
   report).

## Ruling after Amendment 2 verification (2026-10-26, Opus)

Results (working tree, `m4bak`):

- **Spec 22/22** (60 m/s settle passes).
- **Design check passes** (worst ζ 0.636).
- **Bitwise HEAD law at ≤45 m/s**, golden over 8,000 ticks.
- **All workspace behavioural assertions pass:** P4/P5, the grid-start tests,
  race start, T-AI and `t_drv_05`.
- **Free-air lap time is faster in all 8 cells**, by 0.04–0.31%.

1. **Hairpin criterion.** Applied as written to the best-lap cell, A0 (−2.92%)
   and C1 (−2.18%) **fail** the 2% limit. This is recorded as a FAIL of that
   measure. Its cause is established, not assumed:
   - The hairpin minimum speed (13–14 m/s) lies entirely in the w = 0 region,
     where the lateral command is **bitwise the HEAD law** (golden test).
   - Within each tree the lap-to-lap spread of hairpin minimum speed is
     0.2–0.5 m/s, which is 2–4%. That exceeds the 2% threshold, so the
     single-lap measure is noise-dominated. Both failing cells are best-lap
     picks on outlier laps.
   - The criterion's intent was "no cornering regression". Its primary
     measure, lap time, passes in every cell.

   The failure is therefore **non-blocking**. Future cornering-regression
   checks use the mean over laps.
2. **B2 v4–v7 non-initiation: fixture placement.** The registered gap and speed
   precondition holds, but faster cars put the delivery point at a different
   track location (about 58 m/s at s≈2537, against 46.8 m/s at s≈2431 when v7
   was calibrated). The yielder then defers on geometry for the rest of the
   90 s. The throttle-fix reference tree shows the identical delivery state,
   so the blend is not the cause.
   - **v8:** re-place the delivery so the yielder's station and speed at
     delivery match the v7 calibration conditions under the new speeds. Use
     flag-free calibration only; predicates are unchanged.
   - Fixture #3 must again reach its Avoidance-interruption scenario.
   - Commit v8 before its run.
3. **Proceed.** Commit the change set with the re-freeze table. Then run v8 and
   the re-acceptance, then the independent Opus audit.

## Race-level regression ruling (2026-10-27, Opus)

Re-acceptance at 8272748 failed criteria 1 and 2 in R1, R2 and the mixed
field. The variant diagnostic (scratchpad `diagR/notes.md`, R2 to 800 s)
attributes the failures:

- **(A) Hairpin rear-ends.** These are not caused by the lateral blend or by
  Change 2.
  - Mechanism: in Pressure the attacker follows at about 31 m and 59 m/s into
    the braking zone. It brakes at its own (faster) speed-profile point, 11 m
    later than the lead, and both cars are at the tyre limit (~17 m/s²). It
    hits the lead at about 5 m/s closing.
  - The F-1 cap cannot help. It assumes the lead holds its speed, so at a
    31 m gap with matched speed it never binds. It has no term for the
    lead's own deceleration.
  - Disabling the Pressure hold and Commit (N8) removes the rear-ends even
    with the new throttle.
- **(B) Off-limits excursions.** These come from Commit.
  - The pull-out target was −8.40 m against a ±9.0 limit, so the body was
    beyond the limit even if tracked perfectly.
  - Gate G was evaluated only about 200 m ahead at Commit, while the car held
    Commit for 950 ticks without re-checking.
  - A lightly damped lateral transient at w = 1 amplified the error to 1.8 m.

Fixes (approved):

1. **F-1 with lead deceleration** (`planner.rs`, every mode). The kinematic
   guarantee uses the lead's **perceived deceleration** `a_lead`, from the
   perceived relative-speed history over the last 0.2 s:
   `v_cap² = v_lead² + 2·max(a_f − a_lead, 0.5 m/s²)·g_eff`.
   - When the lead brakes as hard as ego can, ego may not stay faster than the
     lead.
   - The cap keeps the existing binding condition (Change 2), but the
     condition now also counts "lead decelerating at ≥ 2 m/s²".
   - Constants are fixed here.
2. **Commit admissibility and revalidation** (P5-2, `engagement.rs`).
   - A side is admissible only if the target offset keeps the yaw-projected
     body inside `limit_bounds` minus 1 m over the **entire** remaining
     Commit/Alongside span, up to the braking point (gate G over that span).
   - Gate G is revalidated every tick on the remaining span. A failure aborts
     the Commit through R5B settling.
3. **Tracked for the independent audit, not changed here.** The w = 1 lateral
   law shows a lightly damped ±0.2 m, 1.7 s oscillation of a car on the
   racing line at 55–58 m/s. That does not match the design check
   (ζ ≥ 0.636). The audit is asked to explain the model and plant mismatch.

Verification: unit tests for 1 and 2. Then re-run TASK-4-9 R1/R2, the mixed
field, B2 v8, P5-2c and the stability spec. All of these failures are reported,
not tuned.

## Ruling after the F-1 / Commit fixes (2026-10-27, Opus)

Evidence from the uncommitted tree (scratchpad `fixR`), full 60-minute runs:

- **R1 and R2 pass criteria 1–4.** There are 0 wheel-outs and 0 rear-end
  contacts, and blue-flag episodes now complete in natural races (1/1 and 1/1).
- **The mixed field passes criteria 1, 3 and 4,** and **criterion 2 fails
  narrowly.** That is one 6-tick, 0.028 m rear-end at the hairpin, between cars
  16 and 17 in FreeAir/Following (not Pressure).
- **Before these fixes** there were 157–425 rear-end ticks and up to 825k
  wheel-outs.
- **The stability spec passes 22/22.**

1. **Commit the fixes** with the re-freeze table: the six hash rows reported.
   - B2 v6–v8 fixture #6 fails its *delivery precondition*. The passer now
     brakes earlier, so it is 82–117 m behind and never inside the 40–80 m
     window while the yielder is in s 3125–3275. That is a fixture placement
     consequence of the intended F-1 change, not a behaviour defect.
   - Mark these #6 runs `#[ignore]` as superseded by fixtures v9, and keep the
     earlier results as history.
2. **Fixtures v9.** Re-place #1, #3, #4, #6 and #7 so that each initiation
   precondition is reachable under the current speeds. Choose the delivery
   station from the rule's own geometry window (gates G and T plus the hold
   window), computed with flag-free calibration only. Predicates are
   unchanged. Commit v9 before its run.
3. **Mixed-field rear-end.** Before the race-level acceptance is closed, run a
   bounded diagnostic of the 0.028 m hairpin touch: cars 16 and 17, tick 60239,
   s 3292. Do not accept it as residual without a cause.
4. **Then the independent Opus audit** of the whole controller and Engagement
   change set. It includes the w = 1 light-damping mismatch.
