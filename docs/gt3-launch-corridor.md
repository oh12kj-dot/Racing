# GT3 launch corridor experiment: gates before integration

Baseline: 948cdc75, including bounded off-track recovery. This is a separate
candidate, not a change to the deployed build.

1. Compare both routes at the same time, not the min/max over a complete
   merge against one snapshot. Sample our own proposed or active LaneMerge
   through its existing path function, anchored at the perceived position.
   Predict each neighbour only from the delayed TrafficView (signed speed,
   lateral drift, yaw, body dimensions) and the driver's observed deceleration.
   No future session data, opponent plan access, grid-side, ID or rank logic.
2. Use paired body extents in track coordinates. Test *simultaneous*
   longitudinal/lateral overlap, including intervals between sample times.
   Add clearance and uncertainty with time; retain closing from behind and
   a hard-braking lead. A closing rear car whose lane stays separate must
   not by itself block a merge. A third car in the swept path always wins.
3. Existing beside gate remains necessary. Deny a new merge for a predicted
   conflict. Once committed, do not snap back or ask for a second path.
   Continue the same forward sweep to authorize only coasting for a
   speculative crossing when the opening car is clear. Never override a
   stronger safety, bend, stale or real-overlap command. No stronger
   accelerator command. Preserve the conservative fallback for incomplete
   traffic; do not turn a missing observation into permission.
4. Verify reflected left/right cases, front crossing versus pulling away,
   rear closing versus safely separate, lateral overlap, a third car and
   different-time occupation. Compare controlled stock and candidate dry
   starts (3/8/11/42), dry 8-lap and wet 8-lap (1812594824 and 42).
   Observe per-row brake pulses, leader gap at 21 s, first contact times,
   elapsed slow time, veering, session passes and completed stops. Reject
   transfer of braking to a later row or curve, new pile-ups/queues, lost
   recovery and material degradation in normal racing. If that fails, leave
   the production rule intact and keep the evidence independent.

The held-up and hazard unit fixtures, the wet stall regression and full-race
checks are independent. Crossing projections use the same road coordinates
as the existing traffic gate; projected clearance is not physical mesh data.

## L result: reject, keep the paired tests and measurement only

K is 948cdc75. L was the intervention above, not an extra grip, power,
rank or timing change. The 0.10 s sweep steps span 1.5 s, clipping both
slabs within each step. L added that veto before accepting a proposed
merge, and allowed coasting rather than a speculative yield brake only
when the same forecast for the active path was clear, the separated
front car was opening and no stronger limit applied. It did not replace
the true traffic safety gate. The production hooks are **not included**.

The stock path transfer and the gap demand are decided separately. On
dry 5 seed 8, #2 changes to StartMerge at 12.00 s with ~5.1 m longitudinal
centre separation; #1 is still on HeldStart until 13.85 s. Delayed traffic
is not the same as the future position: neither a shadow on the desired
line nor a clear snapshot alone proves whether the move is safe. The
earlier F failure illustrates the opposite error. At 26.55 s on dry 11,
#7 began to merge at ~30.8 m/s with #8 about 13 m behind and gaining
~18 m/s, just outside the old ~11 m check. Contact followed at 27.55 s.
The recorded future simultaneous axis label reached about -0.29 m.
These are retrospective labels, **not** inputs to the simulated driver.

For all seven stock traces (dry 5 seeds 3/8/11/42; dry 8 seed 1812594824;
wet 8 seeds 1812594824/42), the 2-39 s diagnostic found 156 transitions
from HeldStart to StartMerge. 43 already had StartYield binding at
handover, all even displayed car numbers on this grid; 40 of those 43
also sampled brake >0.4 with that target during the next 1.5 s including
the handover. This is a side/row pattern, **not** proof all 40 were errors.

Full simulations used identical package assets, 24 starters and 20 Hz
logging. Each cell is K -> L. Gap is 1st minus 2nd station at 21 s (m).
SY is summed brake fraction while StartYield binds, in car-seconds;
#2 is just that displayed car's contribution, not always the runner-up.
Passes are the session counter. Force is car-seconds with positive contact
force, **not** a crash count. Slow is car-seconds below 2 m/s after 15 s.
Inactive cars and pit service are excluded as in summarize_drive_stage.py.

| Format / seed | Gap | SY | #2 | Passes | Force | Slow |
| --- | --- | --- | --- | --- | --- | --- |
| Dry 5 / 3 | 24.63 -> 24.63 | 3.203 -> 3.175 | 0 -> 0 | 14 -> 11 | 15.4 -> 21.4 | 0.55 -> 0 |
| Dry 5 / 8 | 64.89 -> 58.49 | 3.152 -> 3.601 | .228 -> .193 | 6 -> 6 | 6.1 -> 10.8 | 7.45 -> 23.6 |
| Dry 5 / 11 | 65.41 -> 57.25 | 4.289 -> 3.649 | .267 -> .001 | 11 -> 4 | 2.3 -> 10.6 | 0 -> 2.2 |
| Wet 8 / 1812594824 | 55.10 -> 50.03 | 2.612 -> 2.878 | .319 -> .205 | 8 -> 9 | 8.85 -> 14.15 | 34.1 -> 4.55 |
| Wet 8 / 42 | 54.23 -> 50.77 | 3.001 -> 2.897 | .162 -> .210 | 7 -> 6 | 11.7 -> 7.85 | 0 -> 3.85 |

All crossed and serviced under the same rules in these five pairs.
The other two L comparisons were not needed after failure. The earlier
gap gain is not a pass. Dry 3 gained contact at 34.50 s. Dry 11 avoided
the F launch incident through 41 s but worsened downstream: first
contact at 78.00 s, peak 38.7 -> 61.5 kN, completion 460.25 -> 503.00 s.
Slow close-following on dry 11 grew from 194.6 to 444.1 car-seconds
(post-15 s, running on track, speed <16.67 m/s, current strip nearest
lead <20 m ahead within 2.2 m laterally). Normal braking at s=3300-3399 m
explains 186.0 -> 192.7 of that; most of the growth is elsewhere. At
214 s #6 and #10 were both near 28 m/s at s=635/639 m with release_yield
while #11 was safety-limited behind. This does **not** prove those two
selected each other: opponent_id is not the return-side speed-cap source.

Next, separate lateral return permission from the longitudinal yield
obligation in a clean stock experiment. Keep genuine closing threats,
side-by-side and third-car conflicts binding. For launch, compare a
stable pair assignment over the whole entry, not another pointwise
threshold. Keep the independent full-race gates even when the first row
looks better.

Reproduce the stock labels on the full drive_stage_check traces described
in [the first audit](gt3-driving-audit-1213.md), plus seed 42 wet 8 laps:

~~~powershell
cargo test -p sim-driver --lib launch_sweep
python tools/audit_launch_pairs.py target/d3.csv target/d8.csv target/d11.csv target/d42.csv target/dry.csv target/wet.csv target/wet42.csv
~~~
