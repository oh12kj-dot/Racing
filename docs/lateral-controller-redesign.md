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
