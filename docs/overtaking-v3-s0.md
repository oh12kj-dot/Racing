# Overtaking v3 S0: why the car leaves its own line (Opus, 2026-11-26)

Measured with the S1 tyre (`set_similarity_tyre_enabled`), alone, no mistakes, flat out on straights. Tools: `s0_steady_capacity` and
`s0_steer_map` (`crates/sim-line/tests/envelope_vs_vehicle.rs`), `line_deviation` (`TYRE_SIM=1`), `docs/evidence/overtaking-v3/s0-steer-map-experiment.diff`.

## Candidates, judged

| candidate | result |
|---|---|
| (a) the envelope is optimistic | small: a steady circle holds 0.92-0.96 of the envelope's lateral acceleration (15-60 m/s; 0.96 from 20 to 50), so 2-4 % in speed. It also has the wrong end: it says the rear limits, the car understeers at the limit (front roll share 0.513). A finding for S5, not the cause |
| (b) corner speed | the error falls smoothly with speed (first corner 3.5 m at full speed, 2.2 at 0.90, 1.2 at 0.85, 1.0 at 0.70 of the profile), so part is a steady law error growing with lateral acceleration |
| the delayed state of the older law (d) | not the cause: with the older law on the undelayed state 3.5 -> 3.5 m |
| the steering feed-forward `K_UNDERSTEER` | not the cause: the measured steer map (0.0002 at 4 m/s^2, 0.048 rad at 0.93 of the limit; the linear term is 0.0224 at 12.4 against the real 0.010) in the law gives 3.9 m; a larger constant (0.0034) only overcompensates |
| **the heading reference** | **the cause:** both lateral laws drive the body heading to the path tangent (`e_psi = 0`), but a car in a steady turn points inside it by its sideslip, 0.02-0.09 rad. The law fights that with a constant offset. With `e_psi` measured from the steady sideslip (table of the measured values) and the law at every speed: first corner 3.9 -> 1.2 m (0.8 m with the reference taken 0.12 s ahead), T3 2.2 -> 1.3 m, T2 1.4 -> 1.2 m, lap 87.0 -> 86.6 |
| course error instead of heading (sideslip measured) | unstable (a spin at T3, lap 111): the yaw stability needs the heading reference |

Both defects are in the same place: the older law (`K_HEADING` times the heading error, below 45 m/s) and the newer one (LQR `e_psi`). Neither has an integral.

## What is left

With the steady sideslip reference (the measured map, both laws replaced by the LQR at every speed): 0.6-1.4 m at the present line, all corners, outside at the entry (+0.9-1.1 under braking) and inside at the
exit (-1.0 to -1.4). On the time-optimal line the first corner is 0.6 m, but T2 swings +1.8 to -2.9 m and the lap is 0.55 s slower than without the reference: the remaining error is transient (trail braking, the curvature ramp) and not
fixed by the steady map. Design row S2 was 0.3 m; it is **not** reached by this alone.
