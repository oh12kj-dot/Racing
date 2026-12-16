# GT3 grid convergence and held-return causal audit

Native Aoyama 24-car fixed seeds. No active policy edits.

The race-state replay establishes two different mechanisms:
1. The start handover has only one axis. Dry seeds 40493 / 547197
   and wet seed 57631 all set the first merge target to the solo
   reference (24/24 each, actual destination mt, not initial offset).
2. An alternative route can be physically usable yet expose a later
   slowdown which is controlled by a different engagement policy.

For dry 40493, the paired #9 opening states are identical at +15.3 s
(334.135 m, 154.777 km/h). The stock authored hold moves toward the
solo line even before its zero-target merge begins at s=407.108.
P52's monotone splice took a certified +3.326 m shoulder instead.
At +16 s stock follows #6 and sees a 129.463 cap, brake 66.37%.
The trial follows the open route with a 212.629 cap and 0.13% brake,
reaching 602 m rather than 578 m at +21 s. These are real trajectory
and pedal changes, not extra time in an attack mode.

At +90.4 s P52 #16 (59.80 km/h; no finite forward safety limit) adopts
a raw 56.74 km/h release bound from #14, 9.47 m BEHIND, because the
return is blocked. #14 itself follows #16. The original pass opponent
was #17, not the return speed reference. Dry 40493 slow triples at
+45..135 grew from 3.2 s to 14.2 s and P52 was rejected. See the prior
native artifact checksums at 02982d4f.

Production dry 40493 stock also exhibits reciprocal cap: +104.8 s
#10 s=3839.739, v=73.023, selected peer #17 ds=-7.781 and bumper
gap 3.187 m. Raw cap 60.977. All four observed rear peers passed
the existing short held-path separation test; no nearby peers ahead.
The stock gate did not identify a slow feedback regime. The P52
instance is already congested but sits above the exact 54 floor,
so that separate floor gate rejects evidence.

The read-only id trace was byte-identical through 36,000 stock samples.
The geometry logger in this branch independently separates current
route ownership, braking-horizon and full look-ahead paint and legal
margins (with yawed body and actual tracking error) from mere permission
to return. This is a diagnosis, not grounds to weaken paint, brakes,
side clearance or approved return envelopes.

## Continuous physical evidence

Opt-in stock shape replay SHA-256 `5c428a18…` exactly matches prior
frozen stock G5/40493 +135s. At stock #10's cap, the actual path is a
completed Engagement offset; raw paint room >=1.671 m over 71.43 m
and >=1.741 m over a 21.46 m response span. Actual tracking error is
-0.003 m. All seven nearby rear peers pass the short retained-route
segregation check. A nearby negative control under the same clock has
an ahead car in the prospective space and negative raw paint margin.

P52 #16 is different. At s3485.133, its *completed* old offset now
projects raw paint margin -1.67 m and legal edge -0.67 m at +18.79 m,
and the short response alone already has -0.55 m legal. It is drifting
out. It cannot gain pace from the new retained-path proof. The cause
can be seen earlier at s3400–3410: the route bends outward as the solo
reference changes, but the natural return conflicts with #14.

The P52 two-phase shadow compares 25%, 50%, 75% and full return at the
actual first loss of painted-road reserve. At s3400.179, 50% restores
+0.339 m, 75% +0.841 m, full +1.350 m. All conflict with #14 on the
generic boxed sweep at time zero. Preserving the common prefix
passes the initial inherited conservative box, but those same
candidates worsen separation once they begin diverging (50/75%
+0.20 s, full +0.183 s). A positive longitudinal body gap is not
enough. None is approved. Shadow is byte-identical across the first
10,920 common samples; no P52 policy was changed or deployed.

## Independent dry held-route ablation (not the opening change)

64c921ae requires fresh complete observations, same planner owner and
endpoint, paint and body reserve along the continuation and every
nearby rival accounted for; any unclear rival or path falls back.
In the first two laps only a completed route can qualify. Accepting
the pace on the already committed path does not grant a sideways
return. Hard safety caps and controller are unchanged.

G5/40493 matched control and candidate exactly through +102.0 s.
#10 at +102.2 s: brake 32.86%→0, throttle 0→81.92%, target
80.55→188.14 km/h, no finite forward cap either side. At +104.8 its
actual speed is 73.03→144.60; no artificial pass/position rule.

| Full-race paired case | Finishers | Slow triples (s) | Passes | Hard car-ticks | Peak kN |
|---|---|---|---|---|---|
| dry G5/40493 | 24→24 | 5.0→0.2 | 9→13 | 8→2 | 180.23→78.70 |
| dry G5/42 | 24→24 | 16.8→14.2 | 8→12 | 12→12 | 157.56→157.56 |
| dry G8/40493 | 24→24 | ≥3.2→0.2 | 9→8 | 2→2 | 78.70→78.70 |

42 total touch ticks rise 468→504 and centre-off time 36.72→40.75 s.
No elimination of the unrelated 9.2 s stock longest train at 42.
G8/40493 all 24 cars completed one mandatory stop on laps 3–5.
Formula F5, ROAD R5, wet W5 and W8 opening control outputs all matched
(21,600 rows sampled at 5 Hz through +45s, seed 40493).

## Final dry paired matrix

Exact native 24-car races, 5/8 laps x 42, 40493, 547197, 66231.
192/192 finished both sides; all 96 mandatory stops exactly once on
laps 3-5. All 547197 rows identical (54,531 G5 and 90,659 G8), and
G8/66231 all 90,500 rows identical.

| Case | Slow triple seconds | Classified passes | Hard car-ticks |
|---|---|---|---|
| G5/42 | 16.8 -> 14.2 | 8 -> 12 | 12 -> 12 |
| G8/42 | 16.8 -> 18.8 | 1 -> 10 | 10 -> 10 |
| G5/40493 | 5.0 -> 0.2 | 9 -> 13 | 8 -> 2 |
| G8/40493 | 3.2 -> 0.2 | 9 -> 8 | 2 -> 2 |
| G5/547197 | 6.4 -> 6.4 | 8 -> 8 | 12 -> 12 |
| G8/547197 | 4.0 -> 4.0 | 13 -> 13 | 4 -> 4 |
| G5/66231 | 10.8 -> 0.8 | 12 -> 11 | 2 -> 2 |
| G8/66231 | 2.0 -> 2.0 | 14 -> 14 | 2 -> 2 |
| All eight | 65.0 -> 46.6 | 74 -> 89 | 52 -> 46 |

Aggregate longest 10.8 -> 9.2s, contacts 3278 -> 3309, centre-off
386.22 -> 397.72 vehicle-s, both spins remain, peak 184.13 kN
unchanged. G8/42 shows the strongest adverse contact deltas (468 ->
736 ticks), but all ten hard car-ticks are the identical pre-change
incidents. Sampled added late touches stayed below 6.75 kN. This is a
limited net improvement, not a no-contact or every-seed guarantee.

Runtime commit d80a2338 is checked against 64c921ae excluding the
opt-in trace, and repeats the +135-second exact native output.
f292554b exercise: same complete held path can accelerate on two
mirrored sides, but actual forward occupancy, fast rear approach and
future loss of painted-road margin keep the cap; new test part of
512 pass and 2 ignored driver suite.

## Continued opening investigation (production baseline 2ae200e7)

Read-only P52 and production replays matched their prior first 11,280
sampled rows. #16 production follows #14 at 78s; moving path clears
by +88.6 without the P52 aborted #17 setup. P52 #16 is genuinely
suppressed at +78, then completes its Engagement correction between
s3392.141 and s3393.169. The first held-path sample has +0.117m
paint reserve; next at s3394.202 is already -0.021m. Even at the
first complete sample ordinary full and partial routes are blocked
by #14 at t=0 and a protected shared-prefix check still vetoes.
Potentials tested at +85 were not held back by timing alone.

At admission, observed controller tick 4485 and s2947.085,
v229.555 km/h, target +3.000 m from q0 over 134.567 m,
and its own abort conflict station +369.567 m. Raw reserved paint
on the offered route reaches -1.807 at the known abort station;
the held q0 path retains +0.081 over that interval. #17 was
+12.556m away and faster by ~0.30m/s; #14 was +28.963m ahead.
Buffered coast return is not certified: #17 threatens the swept
body at +3.083s. A shadow using an explicitly hypothetical
-4m/s^2 avoids marked overlap, but owns no such brake schedule.
This admission readout matched 9,240 rows exactly.

An isolated policy ablation deferred only successful dry GT3
braking setups where raw route violates legal bounds before its
abort, q0 follows a non-slower lead on paint, and coast retreat
is blocked with ordinary margins. The gate is not valid for
deployment. On exact 2ae stock/40493 it first changes #10's
successful setup at +34.6 s1239.8, target 205.49 ->181.78. This is
a valid local fallback: #11 centre gap grows 9.1 -> 14.5m by +37,
brakes still zero; through +45 neither baseline nor trial has a
new collision, and deferral is up 29.3m/25.7km/h. But it moves #10
123.3m ahead of its original path by +60, redistributing later
traffic. A different pair (#14/#16) has a new 81.71kN contact at
+78.8; another reaches 90.87kN at +98.033. Slow triples 0.2 -> 7.2s.
Local viability did not imply a superior race trajectory. No
component of the blanket veto is shippable.

On independent exact 2ae+P52 control, the same ablation retains
the opening pair then removes the specific #16 late attack,
bringing +45..135 slow triples 9.4 -> 0.6 seconds. It still adds
a later #7/#9 58.48kN hit at +133.55, and fails stock badly.
The remaining question is genuine observed downstream connectivity
between an offered route and its controlled alternative, not
finding a better static margin at the existing blocked return.
