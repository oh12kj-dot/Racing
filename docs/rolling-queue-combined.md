# Rolling-queue repair: final combined qualification

The [release-only study](rolling-queue-release.md) isolates why drivers stayed
at approximately 54 km/h in free air after an abandoned attack. Those numbers
belong to that first change alone, not this combined build. A supplemental
dry five-lap run then exposed a separate failure to start braking. This record
covers both changes together, including results that regressed.

## Why the second change was necessary

In **GT3 dry 5/4**, the release-only change reduced the longest Pack4 from
28.0 to 3.8 s, but #16 hit #18 at +434.100 s with **300.51 kN**. The prior
race order had been different. Restoring the old release logic for the entire
field from +390 s did not remove the impact. The immediate cause was not
an unsafe exemption to let #16 go faster:

* At +431.600, #16 was travelling at 224.0 km/h. Its delayed, complete view
  showed #18 at 184.8 km/h, a 31.39 m bumper gap, just 4 cm of lateral offset
  and an estimated 15.61 m/s² of braking. #18 was both the lead and the
  selected safety reference. The following target was already 184.8 km/h.
* The predicted safe speed, however, was still 225.8 km/h. The softer
  following-gap mode was discarding the normal brake request, commanding
  **both pedals at zero**. With that rate of closure, waiting for the
  prediction to come down did not leave enough room to ramp up braking.
  The first more-than-5% pedal sample was at +431.65.
* In a timed diagnostic replay, retaining the requested brake for confirmed,
  aligned closing traffic only during +428 to +437 advanced #16's onset
  to +430.90. The original #16/#18 impact was absent; there was still a
  different 94.32 kN contact elsewhere in the field. The time switch and
  detailed logging are not in the product.

The change in `20d63ed4` asks whether one more response interval of coasting,
with the observed moving lead braking as measured, violates the normal
stopping-distance bound. It uses the lesser of response time and time for
the lead to stop. It requires the same selected lead, a positive gap, closing
speed above 1 m/s, lead deceleration above 4 m/s², fresh and complete
perception, a gap-based target and wide enough lateral overlap both now and
at the response horizon. Only then is the **ordinary** brake demand retained.
No extra braking force is injected. The prior Road safeguard is still
applied as well. No change to grip, traction, lane permissions, pit or
rejoin logic, driver mistakes or right of way. No hard-coded clock, car, corner, seed, class or rank in the
new condition.

## Whole-field comparison

Use the [paired drive_review procedure and definitions](rolling-queue-release.md#reproduce-the-paired-screen)
with the stock simulation (`c55a429e`, unchanged at `6454354e`) and
`20d63ed4` or its identical integrated simulation tree. Use the mode and seed
in each row, a 1,200 s limit, 12-tick CSV step, the same packaged assets and
24 starters. For the first row only, pass `--until 420`; it isolates the
queue **before** the unrelated stock pit-lane incident. All later rows are
full runs. For G8-44213 the finer 6-tick export was subsampled at multiples
of 12 ticks, with no interpolation. An arrow means stock → combined; a single number is unchanged.
This is a targeted second screen, **not** a rerun of every release-only case.

| Case | Pack4 s | Line3 s | Any 4 s | Any line s | Clear yield car-s | Slow lead car-s | Passes |
|---|---:|---:|---:|---:|---:|---:|---:|
| G8-66231 @420 | 80.6 -> 0.0 | 29.6 -> 0.8 | 81.4 -> 0.0 | 75.0 -> 0.8 | 85.2 -> 0.0 | 183.1 -> 7.2 | 1 -> 5 |
| G8-66231 | 80.6 -> 5.8 | 29.6 -> 5.8 | 85.4 -> 9.6 | 82.0 -> 11.4 | 86.6 -> 11.0 | 6096.5 -> 84.5 | 2 -> 11 |
| G5-4 | 28.0 -> 4.6 | 32.4 -> 5.8 | 48.4 -> 14.2 | 49.2 -> 14.8 | 49.2 -> 17.6 | 413.3 -> 94.4 | 5 -> 7 |
| R5-73129 | 3.8 -> 3.6 | 5.0 -> 4.4 | 9.8 -> 13.0 | 16.4 -> 17.8 | 7.4 -> 7.2 | 103.7 -> 111.5 | 11 |
| R5-57631 | 2.4 -> 2.6 | 2.8 -> 3.0 | 10.0 -> 6.2 | 14.2 -> 10.4 | 9.6 -> 5.6 | 75.8 -> 70.7 | 7 -> 9 |
| F8-44213 | 0.2 -> 0.0 | 1.0 -> 0.0 | 0.2 -> 0.0 | 1.6 -> 0.0 | 8.4 -> 2.0 | 18.6 -> 8.6 | 4 -> 6 |
| W8-80873 | 0.0 -> 0.2 | 0.0 -> 1.2 | 0.0 -> 0.2 | 0.0 -> 3.8 | 4.2 -> 4.8 | 15.4 -> 28.0 | 3 -> 8 |
| G5-547197 | 0.8 -> 3.0 | 1.2 -> 3.6 | 1.8 -> 3.4 | 1.8 -> 5.8 | 9.4 -> 21.6 | 36.5 -> 54.2 | 7 -> 8 |
| W5-547197 | 3.8 -> 0.0 | 2.8 -> 0.4 | 6.8 -> 0.0 | 6.8 -> 1.0 | 0.6 -> 2.2 | 54.9 -> 24.3 | 7 -> 5 |
| G8-44213 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 -> 2.2 | 5.2 -> 4.0 | 11 -> 14 |
| W8-42 | 0.2 -> 0.0 | 1.0 -> 0.6 | 0.2 -> 0.0 | 3.0 -> 1.2 | 0.6 -> 0.0 | 23.5 -> 30.3 | 7 -> 8 |

| Case | Finish/DNF | Spin | Contact ticks | Hard | Peak kN | Lap 2 s | End s |
|---|---:|---:|---:|---:|---:|---:|---:|
| G8-66231 @420 | - | 0 | 313 -> 118 | 0 -> 2 | 49.06 -> 61.92 | 86.9 -> 87.0 | - |
| G8-66231 | 0/21 -> 24/0 | 0 -> 2 | 4689 -> 417 | 28 -> 6 | 421.77 -> 89.43 | 86.9 -> 87.0 | 1200.00 -> 772.80 |
| G5-4 | 24/0 | 0 | 412 -> 517 | 10 -> 6 | 86.32 -> 57.68 | 86.2 -> 86.6 | 486.28 -> 461.93 |
| R5-73129 | 24/0 | 0 | 385 -> 398 | 28 -> 10 | 131.10 -> 84.57 | 116.6 -> 119.1 | 616.23 -> 614.33 |
| R5-57631 | 24/0 | 0 | 412 -> 671 | 20 -> 22 | 137.91 -> 126.08 | 116.7 -> 118.1 | 623.12 -> 615.83 |
| F8-44213 | 24/0 | 0 | 151 -> 97 | 8 -> 2 | 80.91 -> 65.45 | 71.3 -> 70.9 | 648.10 -> 641.45 |
| W8-80873 | 24/0 | 0 | 326 -> 469 | 2 -> 8 | 55.48 -> 165.73 | 98.5 -> 100.2 | 850.72 -> 850.22 |
| G5-547197 | 24/0 | 2 -> 1 | 453 -> 491 | 16 -> 12 | 167.13 -> 184.13 | 87.8 -> 85.9 | 468.12 -> 789.67 |
| W5-547197 | 22/2 -> 24/0 | 6 -> 0 | 491 -> 310 | 44 -> 12 | 197.14 -> 115.60 | 97.0 -> 95.4 | 537.00 -> 510.33 |
| G8-44213 | 24/0 | 0 | 439 -> 309 | 14 -> 4 | 110.69 -> 85.29 | 86.0 -> 86.2 | 781.65 -> 777.45 |
| W8-42 | 24/0 | 0 | 153 -> 215 | 8 -> 6 | 124.14 -> 57.81 | 96.0 -> 95.7 | 848.05 -> 847.07 |

All ten combined runs finished 24/24. In each of the five eight-lap runs
all 24 completed one stop with entry on laps 3–5. Excluding G8-66231 from
the aggregate because of its stock pit timeout, the remaining nine matched
races changed as follows:

* Time with any Pack4: 77.2 → 37.0 s; any Line3: 93.0 → 54.8 s.
  Slow-lead exposure: 746.9 → 426.0 car-s. Recorded passes: 62 → 76.
* Hard samples fell from 150 to 82 but **contact ticks rose from 3,222
  to 3,477**. These are different measures; neither is an accident count.
  Excursions fell from eight to one in this subset. The full ten runs
  still had three in the combined build, including two in G8-66231.
  The sample is a stress test, not a population estimate.

## Distinguishing a pace lock from a battle

A clear-yield record has no car within 30 m **ahead** in the track snapshot;
it need not be free to turn in or to accelerate. To check the long examples,
find the nearest active non-pit car up to 30 m behind by wrapped station.
Subtract both longitudinal half-extents
`(|cos(yaw)| × length + |sin(yaw)| × width) / 2` using the desktop roster
and car specs. Check for:

1. Overlap by station, a bumper gap ≤2 m, or remaining gap within one
   second of closing speed plus 1 m.
2. The ego footprint already reaching the edge of the paint.
3. The rear car getting ahead by both projected half-lengths within 6 s
   then staying ahead for another second at the 5 Hz samples.

A crossover is **not** a registered pass, and overlap in station does not
necessarily mean physical contact. This retrospective screen is not used
by the driver. The actual peer chosen from delayed perception may differ
from the closest physical neighbour.

* In G8-66231 through +420, the longest sequence with the same trailing
  peer, over 2 m clear, inside the paint, not closing imminently and no subsequent
  crossover fell from **34.4 s to zero**. No such sequence appeared in the
  full combined G8-66231, R5-73129, R5-57631, F8-44213, W8-80873,
  W5-547197, G8-44213 or W8-42. It lasted 1.2 s in G5-547197.
* Road 73129 still showed 7.2 clear-yield car-s. Of these, 5.6 were already
  overlapping by station and another 1.4 had at most 2 m bumper gap; 6.0
  were followed by a crossover. For Road 57631 the corresponding figures
  were 5.6 total, 3.0 overlapping, 2.6 close and 5.2 followed by a crossover.
  These sets are not additive. Actual Band60 exposure went **up** in 73129
  (13.4 → 15.6 s) and down in 57631 (13.0 → 10.6 s).
* G5-4 retained **4.2 s** of open-looking yield around +427, down from
  8.8 s in stock. #9 was protecting #7, the original opponent, then #7
  drew alongside at about +432.4. Do not classify the entire gap as a
  confirmed controller defect, or exempt the original opponent wholesale.
  Any further change needs a direct check of that attempted return.

## Safety tradeoffs and failed alternatives

Only the first divergence and narrowly timed replay comparisons can isolate
an immediate cause. A later change to an accident count after a different
opening is not, by itself, proof that a collision was fixed or unavoidable.

* **G8-66231**: at +93.100 there were two hard car-samples, one contact
  at 61.92 kN. #10 had gone 1.33 m past the paint and was coming back in,
  still yielding, not granted a pace exemption. #12 was already braking
  in avoidance. Replacing the new release logic with stock from green
  preserved the entire 5 Hz field through +98. Restoring stock coasting
  from +86 changed #24 at +86.4 but not a sample from either #10 or #12
  through +97, including the same impact. Removing the correction much
  earlier at +70 changed #12 at +74.4; #16 and #18 then collided at the
  same edge at +97.15 with 120.39 kN. Outer-edge recovery remains a risk.
* Later in that run #2 exceeded the yaw threshold after an 89.43 kN
  contact with #4 and #15 did so in traffic around +750. The late 5.8 s
  pack was in the resulting congestion. #16 was yielding to #5, its
  original opponent. #5 was 3 m back by station at +757, abreast at
  +758 and 5.7 m ahead at +759. A slow crossover, not an empty lane.
  Finishing this seed after earlier traffic and pit timing changed does
  **not** fix the separate +473 stock pit incident.
* **W8-80873**: #7 entered `CornerMistake` around +740.6. #4 had selected
  #7 under `TrafficSafety` at their +741.967 contact (165.73 kN). Removing
  only the new coast correction for all cars from +735 produced identical
  whole-field 5 Hz rows through +744 and the same impact. Neither local
  driver invoked it during that window. This does not excuse the increased
  contact exposure elsewhere in this run.
* **G5-547197**: the same #1/#2 incident during #1's corner mistake
  moved from +198.483 to +198.233. Peak force increased from 167.13
  to 184.13 kN. #2 already had #1 as its safety constraint and front
  lock release was active in both runs.
* **R5-57631**: 259 more contact ticks than stock, despite a lower peak.
  The largest was #16/#24 at +403.950, a closing pair near the edge during
  #24's attack. Shorter queues do not imply that side-by-side driving or
  re-entry prediction is solved.
* Requiring an additional speed bracket to retain ordinary braking reduced
  some slow-band observations, but the wet 8/80873 run reached 213.82 kN
  at +89.167 (#20/#18, selected bound #19); dry 5/4 reached 199.23 kN.
  This narrower alternative was rejected, not combined with the selected
  guard.

## Remaining isolated recovery fault

Dry 5/547197 is **not** a clean finish just because all cars crossed the
line. After crossing the start seam alongside #24, #23 was already braking
when the active constraint changed from pace to traffic safety (+388).
Front and rear longitudinal slips reached roughly −0.13, the front-lock
release activated and heading error grew from 0.20 to 0.61 rad in a second.
There was no car-to-car hit in that sequence. No rear-progress grant was
observed on #22, #23 or #24 from +340 through the loss of control.
Restoring the old coast policy for everyone from +370 changed #7 at
+383.2 but neither #23 nor #24 in the sampled field through +398.
Neither driver invoked the new gate. The same yaw and stop occurred.

At +390.65 #23 crossed the yaw threshold. In recovery it pointed outwards
near s=166 m at the left pit divider. The centre was still just inside
the paint, but the nose reached the divider 2.25 m beyond the paint.
Ordinary back-out requires the entire body to be clear of the track and
room behind. The separate narrow-shoulder manoeuvre is Formula-only.
The car kept applying 50% throttle and zero brake. It finally crawled to
the divider end (s=170 m), exceeded 5 km/h at +701.2 and finished at
+789.67 (winner +438.17). The runner recorded **310.6 s** nearly stationary.
This is a serious single-car recovery failure, not an open-lane rolling
queue. It was absent in the matched stock race. It remains unresolved;
do not respond by enlarging the legal run-off or blindly authorising reverse.

## Decision

Retain the combined fix for the two long rolling locks, not as a blanket
safety improvement. The original abandoned-pass feedback is no longer
sustained in the paired examples; the gap-coast witness now gets its
requested braking. Short slow battles and actual mistakes remain. In
particular, additional light contacts, outer-edge re-entry, the isolated
recovery fault above and the old pit incident need separate assessment.
No result here establishes a fix to starting-grid behaviour.

The 494 non-ignored sim-driver library tests passed (2 ignored), including
positive and negative braking-bound examples. Diagnostic clock switches
are not needed to reproduce the stock and combined tables, and they are
not compiled into either release.
