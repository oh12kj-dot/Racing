# GT3 loss of an actionable same-lane gap, independent of start torque

8-lap and 5-lap simulation use the same untouched launch physics. Native dry G5/42, local trial `e7352be0`, exercised a costly midrace failure that disqualifies this trial even though its start-specific change reduced false #2 braking. `1726746b` is a passive exact instrumentation of this trial; 100,320 shared rows match through +418 s. Do not deploy either commit on the basis of this note.

At +415.217 s #7 contacted #6 at 79.82 kN; +416.417 s #4 collided with #7 at 208.85 kN. #7 spun, #4 and #6 spun shortly afterward, and #6 took 255.55 s longer than control to finish. Without the opening redistribution, the stock #6 was roughly 138 m behind #7 in this part of the race, so there was no equivalent bumper encounter. The failed trial's later speeds are computed by the same published `87171c17` runtime laws; the start coast never runs at that stage.

#7's paired peer really was #6 on all 236 observed assessments. It remained the limiting peer and body footprints overlapped laterally. This was not an omission in the min-over-cars scan. In 225 paired-compression evaluations no alternative was returned. For the relevant 0.45 s short window, observed #5 did not threaten to physically compress #6 into that immediate envelope: at +414.6 s the full bumper headway 39.495 m would still be 35.059 m under the existing calculation. Requiring it to exceed the 1 m margin is not the problem.

| +green s | #7 same-view speed (m/s) | Physical #6 speed (km/h) | #7 same-view #6 speed (m/s) | #7 model #6 decel (m/s²) | #7 brake capacity (m/s²) | Adjusted gap (m) | Binding #6 target (m/s) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 414.2 | 66.815 | 239.082 | 66.238 | 0.000 | 15.845 | 2.968 | 69.244 |
| 414.4 | 66.353 | 232.414 | 66.456 | 0.000 | 15.802 | 3.099 | 66.873 |
| 414.6 | 65.916 | 218.256 | 65.812 | 4.373 | 15.764 | 3.085 | 63.780 |
| 414.8 | 65.519 | 204.502 | 62.339 | 16.697 | 15.710 | 1.906 | 58.056 |
| 415.0 | 62.768 | 193.218 | 58.294 | 19.630 | 15.347 | 0.663 | 51.393 |
| 415.217 | 58.773 | contact | 54.667 | 16.344 | 14.847 | -0.179 | 49.124 |

The same-time scan properly reasons about the vehicles it has seen. The distinct invariant missing here is that ~3 m of effective shared-path bumper headway at ~66 m/s does not survive onset of the leader's braking during perception and reaction. Merely widening upstream compression thresholds, ranking the second-place car differently, or restoring the near-universal hypothetical brake would not follow from this finding. Likewise, making a collision impossible or overriding normal driver error is not the aim. A subsequent separately qualified test would isolate an actionable reserve for provably same-path occupancy, not same-rank/same-line guesses; real side-by-side opportunities and the handback proof should remain separate. No runtime changes proposed by this note.
