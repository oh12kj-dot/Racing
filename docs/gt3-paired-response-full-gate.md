# Final dry gate: hold the paired response lift and keep GT3 launch open

Exact production control `87171c17`, independent lift-only `ded2b212`. No tests use a launch boost. Full dry 6-pair comparison; zero code changes to live desktop or GitHub from this work.

| Race | <60 on 110+ profile (car-s) | ≥50kN player-car samples | Peak kN | Passes |
|---|---:|---:|---:|---:|
| G5/42 | 89.1 → 44.6 | 12 → 10 | 157.56 → 157.56 | 8 → 9 |
| G5/547197 | 31.5 → 25.4 | 12 → 48 | 184.13 → 184.13 | 8 → 12 |
| G5/57631 | 99.5 → 77.5 | 20 → 14 | 231.63 → 188.49 | 7 → 7 |
| G8/44213 | 1.1 → 16.2 | 4 → 8 | 85.29 → 74.41 | 14 → 6 |
| G8/66231 | 3.9 → 1.2 | 2 → 2 | 61.92 → 71.63 | 14 → 12 |
| G5/40493 holdout | 23.5 → 35.1 | 8 → 14 | 180.23 → 294.66 | 9 → 10 |
| Aggregate | 248.6 → 200.0 | 58 → 96 | — | 60 → 56 |

All 144 finish both times and all 48 required stops legal. Four non-GT3-dry comparison grids 97,920 native rows equal through directly sampled 17 s; 510 unit tests passed, 2 ignored. Acceleration milestones 20/50/100 km/h unchanged in the six full tested dry grids. Reduced high-profile low-speed exposure does not justify the +38 hard-impact samples or the held-out 294.66 kN new chain and connected <70 longest 3.2→5.8s, <60 longest1.4→4.6s. Do not promote.

The 40493 first behavior change occurs at +33.8s #12; the +425 chain is outside the short reserve (much larger inter-car speed differences, substantially longer bumper clearance when #16 has already applied hard brake, later drivers all <180 km/h). At +425.2 two close same-lane cars are avoiding and #16's displayed reference becomes farther #15. No attribution solely from the displayed lead or assumption this is the previous two-ahead defect; no further scope here.

**Dependency for any future GT3 start deployment:** keep `87171c17`'s narrow proven midrace response intact. Before retesting launch acceleration, qualify an actual-path handback independently of the launch controller and independently of altered post-start traffic distribution. The rejected `e7352be0` reduced demonstrably unnecessary #2 braking but produced two separate serious full-race regressions. The rejected early launch `b8c60e38` both reinstituted the user-reported #2 gap on a counterfactual seed and failed dry/wet full gate. The independent `ded2b212` reduces the exact high-speed paired headway witness, but is not a verified substitute for a broader physically sound moving-return and near-car response. Retain the real mistakes and overtakes; this agenda concerns repeated planner artifacts and the ability to act during actual driver lag, not making each run perfect. No more clutch or threshold tuning in this iteration.
