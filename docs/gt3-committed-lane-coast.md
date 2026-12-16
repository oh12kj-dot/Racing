# GT3 dry start handback: imagined crossing versus a committed path

Current production control: `87171c17`. Passive per-tick witness: `15ab126b`, identical behavior over the common prefix. Coast-only experiment: `e7352be0`. No launch controller, torque, grip, car selection, lane permission, start-yield cap or ordinary traffic-braking changes. The launch boost tested in the companion report is a separate rejected experiment.

## Causal observation

The production StartYield call receives the solo-line projection with crossing=None, even after the ego already owns a lane merge. For #2 it can paint an imaginary crossing by #1. Braking is applied while measured #1 is actually moving away longitudinally, outside #2's committed sweep and Normal TrafficSafety does not set a cap. This independently happens under four control seeds. 60 Hz passive record used current same-snapshot relative positions, longitudinal and lateral rates, yaw-projected extents, the ego's tracked (not perfect) path, moving body overlap and on-paint samples. A later case in 547197 technically looks similar but the adjacent vehicle starts converging laterally -2.99 m/s and no longer meets the conservative clearance screen. It should keep its brake.

| Condition | Production #2 brake peak among proved-clear frames | Forward opening speed | Minimum predicted envelope separation at that peak (diagnostic) |
|---|---:|---:|---:|
| G5/42 | 66.76% | 3.83 m/s | 2.28 m |
| G5/547197 | 68.55% | 0.62 m/s | 1.96 m |
| G8/44213 | 66.91% | 2.72 m/s | 2.37 m |
| G8/66231 | 66.82% | 0.73 m/s | 2.21 m |

The active check only grants the existing StartYield coast behavior during a dry GT3 committed paired merge with a fresh complete view, open ordinary traffic cap, an opening selected peer, no hazard, and a body-on-paint swept corridor physically separate from every observed vehicle. The selected bound is retained. The controller lifts; it is not released to accelerate by this feature. The same gate is not applied to earlier standing launch, approach for another hazard, or an uncommitted path.

## Initial grid results on stock launch

#2 minimum 280–430m speed, and #1 gap ahead at +17s, from native 60 Hz telemetry (km/h and metres respectively); +17 is not race finish.

| Condition | Minimum speed (base → coast) | +17s gap (base → coast) |
|---|---|---|
| G5/3 | 155.61 → 155.61 | -15.49 → -15.49 |
| G5/42 | 131.35 → 146.30 | 45.73 → 39.66 |
| G5/547197 | 130.62 → 134.23 | 43.31 → 41.44 |
| G5/57631 | 130.70 → 149.19 | 45.97 → 37.57 |
| G8/44213 | 132.14 → 147.12 | 45.27 → 39.21 |
| G8/66231 | 126.92 → 147.48 | 47.83 → 39.73 |

The regression test covers opening comfort, real convergence, a slower same-lane lead, a closing rear peer, and paint-width failure. Full-race evaluation and safety decision are separate: a no-contact 20 s grid or visual improvement cannot qualify the candidate alone.
