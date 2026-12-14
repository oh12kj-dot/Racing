# ROAD strip with transition feasibility — diagnostic candidate

The prior geometric candidate solved the straight-side contact but failed a
matched actual-checker race. This trial requires a feasible *occupied tube*
while steering the car onto a candidate strip, rather than assuming the
center jumps to a constant track offset. It uses short-delay body-forward
speed, yaw and sideslip to reconstruct lateral motion; the actual driver's
steering model and closed-loop bandwidth for response time; the vehicle's
banked tyre acceleration envelope reduced by current braking and required
constant-strip curvature. The option is rejected if the forecast transition
intersects an observed car or crosses track bounds before it can settle.
This is a bounded predictor, not a guarantee of stability under arbitrary
new inputs. No physics, telemetry timing, engine torque or brake authority
is modified.

## Exact paired results (seed 42 / dry ROAD / terrain and walls enabled)

| Witness | Geometric V1 | Transition-screen candidate |
| --- | --- | --- |
| Whole 0–2880 early trace | #14 holds tick2708→2858, no contacts | Byte-identical trace (same hold and outcome) |
| Late 0–10934 warm-up | Full V1 from grid | 162 timed output rows exactly matched |
| Late #8 new hold at tick10940 | Starts despite +3.72m/s lateral travel | Refused, no lateral command substitution |
| #8/#9 contact through 11205 | 27.21g peak | Neither car contacted another car |
| Whole bounded run through 11205: all contact / strong / peak | 84 / 18 / 27.21g | 48 / 2 / 2.65g |
| Passes / train ticks / longest clear-slow | 1 / 27 / 99 ticks | Same |

The geometric guard runs unchanged before tick10935 in the exact late
counterfactual; this is test-fixture orchestration, not an analytic gate
condition. When enabled by the fixture from grid, the policy has no car,
seed or time filter. The feature is not enabled in the normal build. Three
unit tests cover complete projected permission, sufficient steering lead
time, and rejecting a statically clear strip with too much arrest motion.

```powershell
cargo build --release -p sim-session --features side-strip-witness --example road_occupied_race_audit
$env:ROAD_STRIP_TRACE='8,9,10880,11205'
$env:ROAD_STRIP_DYNAMICS_FROM='10935'
.	argeteleaseexamplesoad_occupied_race_audit.exe 42 11205 strip
```

A matched actual-checker release suite is still required. Keep the
launch/brake and 9-car work separate, do not publish from these sectors.
