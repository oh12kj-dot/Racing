# Full-pair rejection of the isolated early GT3 coast

Production `87171c17` base and `e7352be0` candidate, identical car roster and dry conditions; six opening cases and five full races. The selected branch changed only the existing StartYield brake-to-lift exception on a proved clear committed path. It did not modify launch, lane permission, brake source targets, wet, Formula or ROAD behavior. 171,360 non-dry-GT3 common opening records matched exactly.

| Condition | 110+ profile and <60 car-s | Hard ≥50kN samples | Peak kN | Summed stopped car-s | Overtakes |
|---|---:|---:|---:|---:|---:|
| G5/42 | 89.1 → 82.9 | 12 → 38 | 157.56 → 208.85 | 4.7 → 298.2 | 8 → 8 |
| G5/547197 | 31.5 → 68.2 | 12 → 22 | 184.13 → 254.16 | 0.0 → 12.0 | 8 → 8 |
| G5/57631 | 99.5 → 15.0 | 20 → 4 | 231.63 → 59.19 | 0.0 → 0.0 | 7 → 6 |
| G8/44213 | 1.1 → 15.2 | 4 → 4 | 85.29 → 64.88 | 0.0 → 0.0 | 14 → 4 |
| G8/66231 | 3.9 → 7.8 | 2 → 2 | 61.92 → 56.29 | 0.0 → 0.0 | 14 → 11 |
| Overall | 225.1 → 189.1 | 50 → 70 | — | 4.7 → 310.2 | 51 → 37 |

All 120 cars eventually take checkered; both 8-lap races complete all legal stops. This is not sufficient: +255.55s for car #6 in G5/42 is a material loss, due to the late same-path pair compression chronicled separately. G5/547197 +82.367 #18 and #20 reached 254.16kN in BrakingAvoidanceGap; two separate severe regression seeds make this direction unsuitable for release. No launch change is included in either this candidate or the analysis. No deployment/push of e7352be0.
