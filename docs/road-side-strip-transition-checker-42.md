# ROAD transition-strip full race witness, seed 42

This is a single full matched comparison on the same 24-car, five-lap, dry
Aoyama setup with venue walls. Not a production or overall-class
qualification. Existing stock here is the isolated same-ribbon-brake base,
not the installed desktop release or the later nine-family roster.

| Measured at the actual checker | Stock experiment base | Transition strip |
| --- | ---: | ---: |
| First finisher (tick / car) | 37224 / #1 | 37224 / #1 |
| All official results at tick | 39201 | 38768 |
| Finished / DNF | 23 / 1 | 24 / 0 |
| Pit stops / nonfinite samples | 0 / 0 | 0 / 0 |
| Completed passes | 2 | 2 |
| Field contact ticks / strong ticks | 525 / 65 | 277 / 25 |
| Peak simulated vehicle contact load | 16.10g | 7.26g |
| Train ticks | 490 | 261 |
| Longest clear-strip low speed | 151 | 135 ticks |
| Total clear-strip low-speed car-ticks | 484 | 560 |
| Extreme center distance beyond white | 15.350m | 2.577m |

Each field contact tick has at least one applied inter-car force; a strong
tick has at least one simulated force divided by configured vehicle mass
at or above 1.2g. Train ticks count at most once per tick after tick1800
and before the first checker: vehicle travelling below 16.667m/s while its
free profile is above 27.8m/s, with at least two other similarly slow cars
within 30m ahead and 2m lateral. The train count is thus about 8.17→4.35
seconds of race time, not a number of separate incidents. Clear-slow is
a different measure: within painted white +0.65m margin, no recovery,
no peer ahead within 30m and 2m lateral, with the same speed/profile
thresholds. Candidate longest drops slightly, total rises 484→560, so
do not claim it eliminates all slow running.

The candidate entered and left 14 temporary holds; maximum absolute
lateral center movement over those holds was 0.188m, vs 1.999m in the
rejected geometric-only case. With the motion screen all-on from the
grid the original #14 strip is still selected at tick2708 as expected.
All measured gameplay statements below this experiment require wider
matched seeds and the later roster's validation. No launch improvement,
new winner variety or release is claimed.
