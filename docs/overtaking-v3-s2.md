# Overtaking v3 S2: the car follows its line (Opus contract, 2026-11-26)

Frozen crates `sim-driver` (and `sim-line`, not frozen): **APPROVED for this scope only**; the audit is the one of S1-S5. Cause: `overtaking-v3-s0.md`.
Only with the S1 tyre (the maps are measured with it).

## Change (switch `World::set_line_tracking_enabled`, default `false`, bitwise off)

1. `sim_line::HandlingMap`: per spec, the steady steer beyond `L kappa` and the steady sideslip by speed (10-70 m/s, step 10) and lateral acceleration, measured by a
   closed-loop steady circle of the real `Vehicle` (the S0 method), built when the racing lines are attached, cached per spec and tyre mode by the parameter bits. Same on native, WASM and FFI (`DetMath`, no threads).
   `Driver` reads it from the observation; `None` keeps today's laws.
2. With the map: the heading reference of the LQR is the steady sideslip (`e_psi = he - beta_ss(kappa)`), with the map read at the path's curvature 0.12 s ahead; the feed-forward is
   `L kappa + us(v, a)`. The blend to the LQR law goes from 45-55 to 10-14 m/s.
3. A disturbance observer on the yaw acceleration (nominal single-track model, time constant 0.2 s, gain 1).
   Nothing else changes: no tyre or planner change, no new randomness, AI output still the six controls.

## Rows (frozen before code)

1. Off: `test-fast` 0 failed, no hash re-frozen.
2. Map: values at two points not in the grid (35 m/s, 0.6 of the envelope; 25 m/s, 0.85) within 5 % of a direct measurement for the sideslip, and within 0.003 rad for the steer. The same
   bits for two builds. Build time at most 0.5 s per spec in release.
3. Stability: `controller_high_speed_stability` (22 cases) with the switch and the S1 tyre: all pass. The design check unchanged.
4. Behaviour: `test-fast` with the switch and the S1 tyre forced on: failures only among the bitwise traces, `fixture_11`, and tests that fix the old law or laps (listed in the result).
5. Line: `line_deviation`, off against on, pace 0.4 / 0.65 / 0.9, lap time not slower (S0 experiment: 86.5 against 86.8 at 0.65). The 0.3 m of the design is known not to be reached
   (about 1.2 m) and is **reported, not judged**: the side clearance (0.6 m) stays and its effect is judged by the races at S6.

## Result (2026-11-26): all rows pass

- Row 1: 890 passed, 0 failed (two new tests), nothing re-frozen. Row 2: pass (two builds and two direct measurements in 0.58 s).
- Row 3: the 22 nominal cases pass. Beyond the row: with the tyre lateral stiffness scaled 0.8 (an ignored case that fails today in 6 cases) all pass; 0.6 fails in 1 case against 5.
- Row 4: 884 passed, 6 failed, all in the class named: four bitwise traces (`frozen_pre_b1_trace`, `refreshed_signals...`, `a_deferred_maneuver...`, `t_core_task4_4_p1...`), `fixture_11`, and
  `solo_run_fuel_dash...` (at least 5 dash changes in a solo run; a lap fact). The offset-tracking test that fails with the tyre alone (S1) passes.
- Row 5: laps 87.37 / 86.57 / 85.85 on against 87.68 / 86.82 / 86.35 with the tyre only (pace 0.4 / 0.65 / 0.9). Largest distance from the line 1.2 / 1.1 / 1.1 m on against 3.8 / 3.5 / 4.8 m. The design's 0.3 m is not reached
  (reported, see above): the remaining part is transient.
