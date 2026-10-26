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
