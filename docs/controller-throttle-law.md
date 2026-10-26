# Controller longitudinal law: track the target (no proportional throttle droop)

2026-10-26. **OPUS DESIGN CONTRACT: APPROVED.** This unfreezes the
`crates/sim-driver/src/controller.rs` throttle law and the `planner.rs` F-1
use. `crates/sim-vehicle/**` stays frozen.

## Evidence

The diagnostic is `diag_p5_straight_limiter` (5fe0d74).

1. **Throttle is a pure P-law, so cars never go flat out.**
   - The law is `throttle = saturate(2.2·e/max(v,5))` (controller.rs:411).
     Full throttle needs `e ≥ v/2.2`, which is about 23 m/s at 50 m/s.
   - Free-air straight "top speed" is therefore a P-law equilibrium (throttle
     ≈0.58, gear 4 at 6,850 rpm, v_cap ≈72). It is not a power limit.
   - Steady-state error is large everywhere. That is consistent with the
     unexplained ~0.94 "own free-air ratio".
   - A racing driver is flat out whenever well below target, so this is a
     realism defect at the core of Phase 2 longitudinal control. It hides car
     power and drag differences (ADR-0010) and makes straight passes
     impossible.
2. **F-1 acts as a speed target, not a stopping guarantee.** `v_free` includes
   the F-1 cap even when ego is slower than the lead (planner.rs:739-746).
   With the P-law this becomes a gap regulator with an equilibrium of about
   35–40 m. The attacker never reaches the Pressure hold.

## Change

1. **Throttle law.** In Throttle mode,
   `throttle_raw = saturate(e / E_FULL_MS)` with `E_FULL_MS = 2.0 m/s`.
   - The driver is flat out when 2 m/s or more below target, and modulates
     linearly within the last 2 m/s.
   - The deadband (0.3 m/s), hysteresis, the brake law and every downstream
     cap are unchanged. Those caps are traction, slide, pedal rate, lock
     release and the tyre brake cap.
   - `E_FULL_MS` is a fixed engineering value, one of the order of the
     existing speed-tracking tolerances. It is not tuned from results.
2. **F-1 as a guarantee only.** The F-1 kinematic cap limits `v_target` only
   when ego is closing (`v > v_lead`) or the gap is within `FOLLOW_MIN_GAP_M +
   (v − v_lead)⁺·tau_f + 5 m`. Otherwise it does not bind. The formula is
   unchanged, so the stopping-distance guarantee is preserved whenever it can
   matter.

## Consequences (deliberate, global)

Lap times, top speeds and every multi-car trace change. All frozen digests,
goldens and acceptance hashes are re-frozen and listed old → new. **Behavioural
assertions** (not hashes) must keep passing. If any fails, for example a
T-AI-02 steering oscillation, a T-AI-05 ability ordering, a line-following
error, Following stability or a contact-free test, **stop and report it**.
Do not adjust the test. Phase 4 acceptance evidence documents are kept as
history.

## Verification

1. **Unit tests:** flat out when `e ≥ 2`, linear in (0.3, 2), unchanged brake
   path, and the F-1 binding condition.
2. **Workspace:** the full workspace (behavioural assertions pass; hashes are
   re-frozen with a table).
3. **Free-air table:** before and after, per spec and pace 0/1: lap time,
   longest-straight peak speed, throttle fraction at ≥0.99 on straights, and
   hairpin minimum speed.
4. **Phase 4 re-acceptance (regression):** with the new law, run TASK-4-9 R1/R2
   (criteria 1–3 on the centre gap; report criterion 4 exposure), the B2
   fixtures v7 (no regression against run 3), and S-08 (report). Any criterion
   failure is reported with evidence and goes to an Opus disposition.
5. **Phase 5 effect:** run P5-2c once more, as "run 2" under this contract, and
   the mixed 24-car race (seed `0x4900_0001`). Report overtakes, commits,
   aborts, `AbortLate` and contacts by kind. No threshold applies beyond
   criteria 1–2.

## Amendment 1 (2026-10-26, Opus): high-speed lateral stability

Under the throttle fix, B2 v7 fixture_03 fails (wheel out by 0.24 m). The
diagnostic (untracked `diag_b2_fx3_highspeed.rs`) finds a **latent lateral
instability** that the old throttle droop hid:

- The yaw/heading loop diverges at about 1 Hz above ≈51 m/s during a lateral
  manoeuvre. Yaw-rate peaks grow ×1.5 per half-cycle, ending in a spin.
- The plan kept 11 m of clearance and the Avoidance target was sane, so
  neither caused it.
- Speed is the variable that decides it: capped at ≤51 m/s it is stable, at
  51–53 m/s it spins.
- `controller.rs` already notes "1 Hz yaw divergence at 50 m/s"
  (`K_HEADING`, `K_YAW_DAMP`, `loop_gain_scale`, `GAIN_SCHED_V_REF = 48`).

Cars now reach 62–69 m/s, so this is a blocking realism and safety defect for
every lateral move at speed. The fix is in the controller, not a speed cap.

1. **Stability specification (preregistered before any gain change).** On the
   longest straight (s 240–982) of Aoyama, for v ∈ {40, 50, 60, 70} m/s
   (held with a constant `v_target`), apply a lateral offset target step of
   ±2.0 m (OffsetPath with the production transition length) and separately
   a 0.05 rad heading disturbance. Each case must satisfy all of:
   - no divergence: the yaw-rate envelope decreases after the first peak;
   - lateral overshoot ≤ 0.5 m beyond the target;
   - |realised − planned t| ≤ 0.3 m within 3.0 s of the transition's end;
   - no wheel beyond the limits and no spin (|body slip| < 0.1 rad).

   The existing T-AI-02 steering-smoothness tests, and every other
   behavioural test, must keep passing.
2. **Design freedom.** Implementation may change only the lateral inner-loop
   gain schedule: `loop_gain_scale` and its high-speed fall-off, plus the
   `K_HEADING`/`K_YAW_DAMP` speed dependence. That means a high-speed fall-off
   of the heading gain relative to yaw damping, keeping the existing
   structure. Gains are chosen **to meet the preregistered specification**.
   This is controller design against a spec, not tuning to a race outcome.
   Each tried schedule and its spec result is recorded.
3. **Commit.** Commit throttle fix + lateral schedule together, with the full
   re-freeze table, once the specification and the workspace pass, including
   B2 v7 #3. Then continue with step 5 (re-acceptance) of the original
   contract.

## Amendment 2 (2026-10-26, Opus): structural high-speed fix allowed

The gains-only search (spec commits d1b4b36/5e6d784, controller unchanged) shows:

- The two inner-loop gains leave only a narrow valley. At 70 m/s the outer
  path-following mode is only ≈0.15 damped.
- The best schedule passes 19/20 spec cases and still fails fixture_03, which
  spins at ≈51 m/s after a 32 m Avoidance settling interruption.

A structural cause is consistent with this. The pure-pursuit preview is
`3 m + 0.45 s·v`, clamped to `LOOKAHEAD_MAX_M = 45 m`. At 70 m/s that is
0.49 s of preview, short for a driver at that speed. PP's effective lateral
gain grows ∝ 1/L_d², and the steering lag and rate limit add phase loss.

1. **Spec, as amended by the implementer, accepted.** Use the baseline
   offset, the s=300/330 starts and the excited variants. Add **one** case
   per v ∈ {50, 60}: an OffsetPath interrupted by an R5B settling with the
   shortest registered span. This is the fixture_03 excitation. Criteria are
   unchanged, and **the 70 m/s criteria are not relaxed**. Commit the
   addition before any change.
2. **Allowed changes, in order of preference.**
   - **(a) Speed-scheduled preview.** `LOOKAHEAD_TIME_S` is unchanged up to
     45 m/s and rises linearly above it. `LOOKAHEAD_MAX_M` is raised so that
     the clamp does not bind below 75 m/s. The low-speed and cornering
     behaviour (≤45 m/s) is therefore bitwise unchanged.
   - **(b) The inner-loop gain schedule (Amendment 1).**
   - **(c) Settling start smoothness:** require the R5B settling span to be
     ≥ 0.5 s·v, by rejecting shorter registered pairs at that speed.

   (c) is a lateral.rs change, allowed only if (a)+(b) cannot pass the
   settling case. Record every configuration tried with its spec result.
3. **Stop rule.** If no configuration in (a)+(b)+(c) meets the spec and the
   workspace (including B2 v7 #3), stop and report. Opus then decides with
   the user. Options include a lower-speed vehicle class or reverting the
   throttle fix.

## Amendment 3 (2026-10-26, Opus, user-approved option 1): lateral demand in the traction cap

The Amendment 2 search found no configuration that meets the spec
(42cd91a). Its new evidence:

- The fixture_03 divergence is **power-on**: cleared at throttle ≤0.6, not
  at ≥0.8.
- `traction_throttle_cap` evaluates the friction ellipse with the
  **reference** curvature `kappa_traj`, which is ≈0 on a straight. A lane
  change at full throttle therefore saturates the rear axle.

The user chose this fix on 2026-10-26.

1. **Change.** The traction cap's lateral term uses
   `a_lat = max(v²·|kappa_path|, |a_lat_perceived|)`.
   - `kappa_path` is the curvature of the path actually followed (offset path
     incl. Δt'', the same value the steering feedforward uses).
   - `a_lat_perceived` is the perceived lateral acceleration (|v·yaw_rate|,
     from the existing perceived self, at its existing delay).
   - The rest of the formula, `rear_axle_long_force` and the drive-force
     estimate are unchanged. With no offset path and |v·r| ≤ v²|κ_traj|, the
     result equals the old cap exactly.
2. **Allowed in addition.** The Amendment 2 levers (a) and (b) only if the
   spec still fails with item 1 alone. Record the result of item 1 alone
   first.
3. **Spec criterion 2 for the settle case.** Overshoot is measured as the
   implementer defined it. If it is the only failing criterion and every
   other criterion passes, it is reported for a separate Opus ruling. The
   70 m/s criteria stay unrelaxed.
4. **Verification.** As in Amendment 2 step 3–4: the spec, the workspace
   (behavioural assertions incl. B2 v7 #3 and the T-AI tests), the re-freeze
   table, then re-acceptance. That covers the free-air table, TASK-4-9 R1/R2,
   B2 v7 run 5, the S-08 summary, P5-2c run 2 and the mixed 24-car race.

**Correction (same day).** Code check: the cap is already called with
`kappa_path`, at controller.rs:450. Its parameter name `kappa_traj` is
misleading. The planned lateral demand of an offset path is therefore
already included. The effective addition of item 1 is the **perceived** lateral
acceleration term `|v·yaw_rate|`, which captures a lateral demand the plan does
not predict: the developing oscillation. Rename the parameter to
`kappa_path`. Item 1 is otherwise unchanged.
