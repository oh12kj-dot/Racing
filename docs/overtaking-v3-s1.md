# Overtaking v3 S1: the combined-slip tyre (Opus contract, 2026-11-26)

User OK 2026-11-26 to start Part S. Frozen crate `sim-vehicle`: **APPROVED for this scope only**. One bounded Opus audit covers S1-S5 together
(design section 3, S6).

## Change

- `TyreParams::combined_slip: CombinedSlip` (`Scaled` default, serde default, so every file and hash stays as it is). `Similarity`: both forces at the
  combined slip `sigma = sqrt((kappa/kappa_peak)^2 + (alpha/alpha_peak)^2)`, split by direction (`tyre-combined-slip-experiment.diff`). Identical to `Scaled` in
  pure slip; never above `mu N`.
- `Vehicle::set_combined_slip`, `World::set_similarity_tyre_enabled(bool)`, default `false`, for vehicles present and spawned later. Not a
  `VehicleState` write (it is a parameter, invariant 8 untouched).
- Why: `Scaled` gives `Fy = Fy0(alpha) |sa|/sigma`, which vanishes as `alpha^2` with drive slip present: the car weaves on every straight (`overtaking-v3-step8.md` D1).

## Rows (frozen before code)

1. **Off is bitwise:** `test-fast` 888 pass, no hash re-frozen.
2. **Unit (formula):** pure slip (kappa = 0 or alpha = 0) on equals off within 1e-12 relative; over a grid of 20 x 20 combined slips the force magnitude is at most
   `mu N (1 + 1e-12)`, and the force with `alpha -> 0` at `kappa = kappa_peak / 2` has a lateral slope (secant at 1e-4 rad) within 1e-9 of the formula, and off has a slope
   below 1 % of its pure-slip value.
3. **Weave:** the `weave` measurement, on: residual yaw rate rms at most 0.01 rad/s (0.005 measured before; about 0.1 off).
4. **Reported:** laps and `line_deviation` on against off; the tests of `test-fast` that fail with the switch forced on (the list of S5).
   Not gated (S5 and S6 judge them).

## Result (2026-11-26)

- Row 1 pass: `test-fast` 889 passed, 0 failed (one new test), no hash re-frozen. Row 2 pass.
- Row 3: residual yaw rate rms (beyond `v kappa` of the line), off 0.079-0.087, on 0.0005 / 0.0014 (s 400) and 0.0096 / 0.0096 / **0.0101** (s 2980). **One of six misses 0.01 by 0.0001.** The trace is a
  decaying response after the corner exit (0.034 at s 2980, 0.005 by s 3170), no sustained oscillation. The number came from the prototype, not from real data. Not relaxed here: listed in HANDOFF for the user.
- Reported: lap 88.50 / 87.70 / 87.18 off, 87.68 / 86.82 / 86.35 on (pace 0.4 / 0.65 / 0.9); the largest distance outside the line 6.4 / 6.3 / 7.3 m off, 3.8 / 3.5 / 4.8 m on (first corner).
- Forced on, `test-fast`: 883 passed, 6 failed: three bitwise traces (`frozen_pre_b1_trace`, `refreshed_signals...`, `a_deferred_maneuver...`), `t_core_task4_4_p1...` (hash), `fixture_11` (blue flag fixture),
  `t_core_task4_4_p4_p5...` (offset tracking bands, 0.13 against 0.12 and 1.61 against 1.50). The S5 list.
- **User decision 2026-11-26: row 3 accepted** with the one point at 0.0101 (a decaying response after the corner exit).
