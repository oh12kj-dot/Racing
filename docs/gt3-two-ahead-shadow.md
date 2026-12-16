# Same-state shadow: two-ahead GT3 compression

This supplements the late G8/66231 witness. The narrow endpoint runtime
trial c60e0865 remains rejected. The shadow makes **no** trajectory or
pedal changes and does not fetch positions from later in the race.

Near and far observations are from the same ego snapshot. Require the
nearer car to be in the ego's path and physically overlapping laterally.
For the nearer and farther cars require a positive yaw-projected bumper
gap and an independently witnessed lane overlap throughout the response
interval (linear relative lateral motion at both endpoints, with a
projected half-width reserve). No use of opponent IDs to select traffic.
Do not treat a car in the other lane as somebody the near car has to
brake for.

Let response time be its ordinary reaction interval with a conservative
0.45 s floor. Use observed far braking and the near/far longitudinal
closing speed to evaluate the bumper-gap trend at response. If it spends
the existing 1 m prediction reserve, compare a bounded shadow lead
trajectory with the actual normal forecast. No artificial immediate
speed jump. The shadow retains measured near braking; after response a
nearer car may brake up to the 4 m/s2 ordinary reference, limited by
already observed far braking when greater than its own. This is a
prediction of a plausible response, not a suspicion that every braking
car triggers a full emergency queue. The downstream ego remains on its
existing response and grip/conservative braking calculation.

The offline preliminary approximation at +748.200 estimated the
#18??#12 gap about 1.183 m, closing 1.346 m/s, and projected gap about
0.464 m after reaction. Its approximate conservative cap was
33.722 m/s including the restriction on near acceleration, vs the
production winning 37.724 m/s. The offline number alone is not evidence
the change is needed: the standard production predictor already has a
lead-braking cap, and an approximate model might double-count it or
confuse peer forecasts. The deterministic Rust observer compares both
using the same code and snapshots before any actuator is considered.

The read-only commit `9b38e34f` is on top of observer 03fb9ce0 and only
for this reproduction (explicit diagnostic green-window/car selection;
the prediction itself has no ID-specific gate). Build the native
drive_review example from that worktree and run:
```powershell
$env:GT_BOUND_TRACE = "1"
& $observer twoAheadExact G8 66231 753 60 $assets 2> two-ahead.log
```
`twoahead` lines show baseline/candidate speed bounds and the same
observation with the farther car shifted laterally a full ~4 m
(control). `split` lines record actual pairs for which an upstream
longitudinal compression criterion passes but route overlap does not.
Compare the 1 Hz CSV with the prior exact runtime replay; a pure
observer must not alter it.

## Exact unpaired comparison

The run matched 17,984 car records from the earlier c60e0865 observer
through +753 s. Exact unpaired normal vs shadow on #21 -> #18 -> #12
at +748.200 is **33.7209 -> 33.7209 m/s**; both lead trajectories
have advanced 14.7774 m by +0.5 s. Both stay unchanged on +748.0?.30;
the peak shadow reduction is 0.2996 m/s at +748.350, after more
upstream braking is finally observed. The full-lane counterfactual
disables every shadow. In addition 9 genuinely observed near/far
pairs passed the gap-only decision but failed the lateral certificate:
at +747.500 #18 sees #12 and #16 respectively at 5.905 and 8.172 m,
while the longitudinal projection alone would fall to 0.971 m.
Normal protection remains in charge; no shadow is calculated for them.

The native assessment for #18 at +748.200 still returns 38.0674 m/s.
This is **not** an observed 4.35 m/s improvement from the shadow:
the exact unpaired calculation already gives 33.7209. Before any
implementation reconcile the actual assessment parameters. Observer
d4486b7c records the real pair/margin selection and uses the same
mode for its stock comparison. No result here authorizes changes to
driving, and none of these observer commits belong on the release branch.

## Matched pair-mode attribution

The second native observer d4486b7c still matched all 17,984 records.
At +748.200, the real production assessor names #18 as #21's paired
opponent (mirror factor 0.98, required bumper reserve 0.370 m).
#12 is unpaired. Restoring those exact options in the stock shadow
reproduces #18's 38.0674 m/s exactly. The matched constrained trajectory
drops it to **34.3509 m/s**, retaining the original 0.370 m reserve
(ordinary stopping bound was 29.8145 m/s, which the shadow does not
apply). At +748.000 and +748.300 the pair stock vs constrained caps
are 39.3179 -> 35.5430 and 37.2112 -> 33.6138 m/s. At +748.400
the separate farther-car cap 31.7209 m/s remains stricter than
the shadow's 32.6938 and would still win. The shadow's maximum
local change is 3.8814 m/s at +748.083. A second actual aligned
pair sequence, #18's view of #12 approaching #16, shows a smaller
1.9452 m/s maximum reduction. It remains absent when independently
measured crossing geometry fails: nine actual observations and
the same full-lane-shift counterfactual.

The matching discrepancy was therefore meaningful, not numeric:
the normal predictor respects mild measured braking below the 2 m/s2
mirror threshold; the latched pair at this instant assumed a plausible
but unearned resumption of acceleration despite being boxed in.
At +748.200 the stock paired trajectory advanced 15.7379 m in 0.5 s
versus 14.7774 m with the local headway constraint. A direct unconditional
ordinary stopping cap or general removal of the pair model is not supported.

Experiments b59204a7 (on exact 0de4dbda) and ddfd9408 (same delta on
c60e0865 positive fixture) actuate only on a fresh complete dry GT3
view, while there is no hazard, pit, rejoin or retirement. They do not
alter lateral commands, upstream observations, the current reserve,
ego reaction, or emergency braking. The affected ramp still goes
through the ordinary planner/control path. Full-race qualification
is separate; neither is a release commit.

## First actuating tests: independent and compound

The same paired-only delta has different full-race outcomes on
different engagement policies. The isolated latest-base test is
**rejected**, despite shrinking the 66231 slow queues. It instead
caused a same-line contact chain from +726.5 s (#3/#8), followed by
#5/#9 and #16/#5, and finally #22/#16 at +731.633 s. At that last
contact the speeds were 66.9 and 31.8 km/h, both on the road, both
under BrakingAvoidanceGap. This is not a tolerated random mistake.
The early stock +93.100 s and +656.650 s events did not disappear.

On the c60e0865 positive fixture, the later +748.767 and +749.067
rear-end events are absent. At +748.000 #21 brakes at 38.5% and
106.88 km/h, versus zero brake, 89.0% accelerator and 119.05 km/h
in c60. At +748.200 it brakes at 47.9% and 97.92 km/h, versus zero
brake, 91.1% accelerator and 122.76 km/h. The full trajectories had
already diverged at +104.2 s; it is a full causal replay plus an
exact frozen-state prediction witness, not a claim of identical inputs
at +748.00 under both actuators.

| G8/66231 | Finishes and legal stops | Passes | Fastslow vehicle-s | Hard samples | Peak kN |
| --- | ---: | ---: | ---: | ---: | ---: |
| Existing base (a7770c11 GT3 control) | 24/24 | 11 | 89.8 | 6 | 89.43 |
| Standalone paired-only b59204a7 (0de4dbda) | 24/24 | 13 | 19.4 | 34 | 351.99 |
| Endpoint-only c60e0865 | 24/24 | 13 | 6.1 | 10 | 125.91 |
| Compound ddfd9408 endpoint + paired cap | 24/24 | 14 | 3.9 | 2 | 61.92 |

The endpoint compound preserves the earlier +93.100 s #10/#12 event
and is not a fix for that failed wide path. Its comparative main
queue is at most 2.0 s below 70 km/h and no connected triple below
60, but that improvement is strong only for the witness condition.
The compound was rebased as 87171c17 (0de4dbda -> 76b78c20 -> 87171c17)
for independent full ordinary checks. Do not merge the standalone or
use the positive fixture as proof of a safe driving change. No change
here alters 0–100 calibration or deploys to Race Spectator.
