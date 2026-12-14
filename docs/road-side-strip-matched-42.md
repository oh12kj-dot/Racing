# ROAD matched strip evidence (seed 42)

These are matched runs of the same diagnostic executable/configuration, on
the five-car-family ROAD preset with 24 cars, five laps, no pits, and venue
walls. The baseline includes the isolated same-ribbon brake proposal under
investigation; it is not a claim about the installed desktop package.

| Metric | Same-source control | Geometric absolute strip |
| --- | ---: | ---: |
| First checker / all result tick | 37224 / 39201 | 37224 / 40442 |
| Finished / DNF / nonfinite | 23 / 1 / 0 | 23 / 1 / 0 |
| Completed passes | 2 | 6 |
| Contact ticks / strong ticks | 525 / 65 | 365 / 79 |
| Peak simulated contact load | 16.10g | 27.21g |
| Train ticks | 490 | 1383 |
| Longest clear-strip low-speed spell | 151 ticks | 240 ticks |
| Deepest center beyond white line | 15.350m | 7.398m |

The first 12,000 ticks are already a matched failure on contact severity:
9.12g peak without the strip versus 27.21g with it. No release. No additional
full seeds were run after the first pair failed the severity/tail gate.
The overall improvement in total touches, completed passes and initial #12
excursion does not offset the regressions. Neither candidate has qualified.

Read-only native V1 dynamics witnesses establish a much stronger distinction
than an arbitrary curve cutoff:

- Early positive: #14 at tick2708, s845.03 m, vs41.847m/s, vt+0.015m/s,
  yaw+.0044rad; estimated lateral acceleration to hold strip −.054m/s².
  #14 holds until 2858 with no new contact, using the normal Controller.
- Late negative: #8 at tick10940, s1457.30 m, vs28.299m/s, vt+3.721m/s,
  yaw+.1532rad; current constant-strip acceleration demand is **only**
  +.059m/s². It is already crossing sideways despite acceptable local
  curvature. At strip release 10988, the car has moved 1.686m laterally.
  The #8/#9 peak follows at 11169. The exact contact effect of correcting
  the handoff is a separate counterfactual, not implied by that correlation.

A genuine second trial must include the transition's occupied swept tube:
short-delay ground lateral velocity, the existing actuator response and
controller bandwidth, and residual banked tyre acceleration once the
strip's curvature consumes its share of tyre authority. Decision safety
applies to the whole tube, not just the target center. This requirement is
scoped to local selection; it is not a recommendation to modify brakes,
tyre grip, engine maps, or race-control settings.
