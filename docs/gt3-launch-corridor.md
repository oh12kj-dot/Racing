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

## Isolated release trial: holding an offset vs braking for a receding car

After rejecting L, both release experiments start again from K, **not**
from the altered launch. The affected path is the release of a lost or
suppressed attack after its dwell. The old rule first checks whether
returning to the preferred line is safe. If it is not, it retains the
lateral target and then selects the nearest return-side car by absolute
station difference within max(15 m, distance driven in one second).
Absent a separate long-standing low-speed queue exception, even a
receding car entirely **behind** sets a speed ceiling of its pace minus
1 m/s (floor 15 m/s). That longitudinal choice, not the lateral veto, is
the isolated defect.

Mirrored machine fixture: with a path still in motion, 60 m/s ego,
52 m/s other car 12 m behind and receding, stock sets 51 m/s. Change
only the sign of the lateral offset and the result is the same. Require
current complete observations, non-skew poses, projected length clearance
plus the abort return margin and a delay/acceleration allowance. All cars
in the side window must be receding behind. Do not change any return,
braking horizon, hazard, bend, traffic safety, pit or recovery gate. Front,
alongside, insufficient margin, closing rear, third car and held/stale
views must retain the old yield. M removes the cap; N holds perceived
pace (same 15 m/s floor) rather than immediately returning to full pace.

Dry 8, seed 1812594824, car #18 at 90.70 s, s ~3396 m: first differing
CSV row after an identical prefix including 90.65 s. #19 21.46 m behind
is doing 21.93 m/s vs #18 at 26.12 m/s, while #16 is 21.93 m ahead and
pulling away on the opposite side of the offset. These are logged
physical states, not exact delayed driver samples. The lateral check is
still path_in_motion for every arm at the event.

| Policy | Target m/s | Peak brake, first 0.50 s | Brake integral s | km/h after 0.40 s | Min centre edge m, 8 s | Whole body out s | Contact s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| K stock | 18.79 | .5149 | .1963 | 77.38 | -1.043 | 0 | 0 |
| M free | 29.11 | 0 | 0 | 103.09 | -1.335 | .40 | 0 |
| N hold | 25.18 | .1511 | .0181 | 92.97 | -1.026 | 0 | 0 |

M is rejected despite the apparent brake win. A negative centre edge is a
centre outside the marked road, not necessarily a whole car off it.
body_out_m accounts for lateral body projection including yaw. N reduces
the spurious brake impulse without the new full excursion **at this
site**; the baseline edge issue is not solved by this change.

### N result: reject for rollout

The same initial-conditions comparison for each 24-car race is below.
Close is the slow close-following proxy above, excluding the 3300-3399 m
hairpin. Out is projected **whole-body** time outside the marked road,
not elapsed centre-edge excursions. Both are active, non-pit car-seconds
after 15 s. Deep is sustained centre exposure (edge < -0.5 m for at
least six consecutive samples). Contact and slow use the same definitions
as in L. No change to P1-P2 gap at 21 s or field StartYield integral.
All races crossed 24/24; zero dry 5 stops and 24 single stops on laps
3-5 in every 8-lap arm. "Same" means an identical complete CSV and
matching last session summary.

| Format / seed | Finish clock s | Passes | Contact | Slow | Close | Deep | Out |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Dry 5 / 3 | 466.35 same | 14 | 15.4 | .55 | same | 35 | same |
| Dry 5 / 8 | 470.65 same | 6 | 6.1 | 7.45 | same | 34 | same |
| Dry 5 / 11 | 460.25 same | 11 | 2.3 | 0 | same | 25 | same |
| Dry 5 / 42 | 460.30 -> 465.95 | 4 -> 6 | 13.75 -> 17.05 | 0 -> 0 | 40.25 -> 43.20 | 26 -> 33 | 2.60 -> 3.15 |
| Dry 8 / 1812594824 | 769.50 -> 770.15 | 14 -> 11 | 8.60 -> 6.60 | 0 -> 0 | 6.15 -> 22.60 | 45 -> 31 | 4.80 -> 5.55 |
| Wet 8 / 1812594824 | 872.30 -> 872.00 | 8 -> 8 | 8.85 -> 8.65 | 34.10 -> 34.00 | 49.85 -> 49.30 | 32 -> 33 | 50.95 -> 50.85 |
| Wet 8 / 42 | 852.40 -> 849.05 | 7 -> 7 | 11.70 -> 9.50 | 0 -> 0 | 93.10 -> 87.95 | 32 -> 34 | 10.00 -> 9.35 |

Wet 8 seed 1812594824 #9 retained the previous two controlled reverse
legs, no contact or blocked-power samples, peak 0.581 m/s back. In this
race the first motion difference was #12 at 646.55 s, first-half-second
brake peak .3582 -> .1121, with a minimum centre margin of .515 m over
the next 8 s in N. For seed 42, the first differing label in each weather
arm was a 15 m/s floor, not a motion change. First motion changes affect
#16 at 101.30 s dry and 278.30 s wet. These local brake wins do not
establish global safety or ordinary passing quality. N passed 503 release
tests (4 ignored, including long races), but the observed additional
road exits in both dry 42 and dry 8 and the lost dry 8 passes fail the
road test. Neither the launch change nor the release change should ship.

### Next gate: side room on a moving reference line

A reproducible **downstream** dry 8 N case is #20 while next to #21 on
lap 3. At 209.00 s the cars are 1.03 m apart longitudinally and 2.93 m
apart laterally. At 210.00 s #20 is at s=286.57 m on a section with a
right edge t=-8.0 m. Its reference is -6.29 m, wanted -5.93 m,
side-clamped request -8.50 m, logged aim -8.98 m, and actual t=-9.54 m.
The projected body is completely over the line for 2.00 s (209.85 to
211.80 s inclusive at 20 Hz), up to 1.05 m clear of it. K has zero
whole-body-out samples for this car on lap 3 over s=200-410. The offset
owner is SideClearance at the onset, then Scenario, not release_hold_pace.
This does not prove a direct causal edge from the earlier #18 release.
It identifies a violated path-space requirement that the old summary
could hide behind fewer sustained *centre* excursions.

Before another pedal change, replay these two independently mirrored
poses with both cars' lateral commitments and tracking errors. Record
perceived body limits, any active transition, closest legal centre,
reachable swept corridor and actual footprint together. Distinguish
where the request, tracking or conflicting ownership first loses
feasibility. The shared side-space rule must preserve a legal moving
path for **both** cars across the bend or decide which must tuck in
before the space disappears. Do not clip an offset at the last instant
into a neighbour. Require no new contact, zero full excursions here,
no rear-induced brake for an opening lane and no weakened protection
for a closing car, then repeat all seven controlled comparisons.

Use stock and trial traces from the procedure above. The --motion option
selects the first differing kinematics or control sample, skipping labels.
The audit tools use recorded rows for measurement, never live control.

~~~powershell
python tools/audit_release_pairs.py --motion target/stock.csv target/trial.csv
python tools/summarize_drive_stage.py 8 target/stock.csv target/trial.csv
~~~
