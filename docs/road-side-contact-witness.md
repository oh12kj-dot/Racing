# Seed 42 ROAD side-contact witness

Read-only continuation of the held stock-brake candidate, not a release.
`cargo run --release -p sim-session --example road_recovery_witness -- contact`
logs the original 24-car dry race near the #12/#14 collision. The solver
always runs unmodified. The record includes both cars' poses, plan owner,
delayed observations, local side clamp decisions and applied controls.
Replay started from the exact grid and warmed through tick2805.

In XZ, the actual OBB margin is the largest SAT separation, with the same
vehicle dimensions and axes as core contact (not a predicted force). A
negative margin means overlap. The horizon projections keep measured station
velocity constant; geometry uses actual offset plus planned path displacement
or a stationary track strip for each preview. These are fixed-state geometric
alternatives, not physics rollouts and not exact driver proposals.

| Tick | Actual #14 behind #12 | Horizon | Chosen route clearance | Only #14 holds present strip | Only #12 holds |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2720 | 13.92m | +1.00s | −0.118m | +0.203m | −0.118m |
| 2740 | 10.70m | +0.75s | −0.112m | +0.217m | −0.113m |
| 2755 | 8.32m | +0.50s | −0.058m | +0.201m | −0.058m |
| 2784 | 4.37m | +0.15s | −0.082m | +0.029m | −0.082m |

The table does not mean a physical steering change is still possible at
2784, just that static nonoverlap remains. At 2784 the actual margin is
+0.02587m. At 2785 it is −0.05539m and #14/#12 report equal-and-opposite
contact force wrenches. #12 holds the Scenario strip, t≈−7.80m, yaw near
zero; #14 is already braking about 0.45 but closes around 9.7m/s. Its
SideClearance path aims progressively outward (t−5.82 to −6.10, actual
t−5.736 to −5.910), towards #12. The side clamp asks for more positive
offset at the *current* station (e.g. +.077 at 2720, +.237 at 2770)
but the path ahead rides the nominal reference outward underneath it.
#13 on the other side (t≈−3.56) does not make holding #14's strip
geometrically impossible: at 2740 the +1s clearance is still +.319m to
#13 if #14 holds, versus +.782m with the chosen path. This leaves room
to test a feasible absolute strip against the nominal reference drift.

Do not conclude that brake lag, physical power, or gravel tuning could
repair this initiating event based on the recovery outcome. The next check
is a controller-driven differential on route geometry, with identical
warm-up and the full surrounding field retained so an avoidance of #12
is not credited at the expense of #13 or #16.
