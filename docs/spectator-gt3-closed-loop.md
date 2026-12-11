# GT3 live 2–3 car checks on Aoyama Ring

## What is now exercised

- Eight attack episodes with paired go/retreat trajectories from the guarded
  replay study, one rejected hard-braking third-car episode, and five known
  hairpin departures were exported to 14 fixtures. Each starts twice: ego and
  the rival, then also includes a selected nearby third driver.
- Use the actual GT3 vehicle specs, steering/brakes, tire model, line, walls,
  and 240 Hz physics. Other cars make their own decisions at 60 Hz and react to
  the ego. The ego's stock AI also keeps updating in commanded variants. Only
  its steering/pedals can be overridden in this example; no pose is written
  after spawning. A cold rolling spawn is not the warmed-up replay, and the
  omitted cars do not influence the traffic. This is not a race-level proof.
- The read-only contact diagnostic samples the solver's actual nonzero
  car-to-car contact forces before the next step, not track-coordinate box
  overlap. It can miss very short events between samples; its event count
  separates contiguous reads per ego. Center outside uses the white line and
  is separate from minimum projected body clearance. Sustained ahead requires
  the full car plus a margin, not an engagement label. The end-of-run gap
  filters temporary passes. “Returned behind” indicates a state reached, not
  that a real withdrawal was necessarily triggered.
- The follow fixture is also exercised on the rejected scenarios, because the
  rejected attacking branch is not sent to the car.

## Finding and iteration

Using the recorded-time forecast as a steering and speed reference was not
safe in the vehicle. It could be laterally close for the first seconds while
longitudinally late, and then turn at the wrong point. The initial implementation
also inadvertently reused its own first-gear output as the next gear source;
the comparisons below use the corrected stock AI's proposed gear, not that
faulty implementation.

The first revision indexes the path by actual station, adds a bounded steering
correction to the normal controller, leaves side-room constraints authoritative,
and only takes power away or adds braking. The second revision also latches back
onto the normal controller if lateral tracking differs by >0.65 m, time/position
alignment by >3.5 m, body reserve is <0.35 m, or the driver is braking for
traffic. Returning to stock uses the live driver's continuously evaluated
controls; it does not restart the maneuver or move the car.

| Mode | Trials | Direct: trials with white-line excursion | Guided: trials with white-line excursion | Guarded: trials with white-line excursion |
| --- | ---: | ---: | ---: | ---: |
| Go | 16 | 16 | 2 | 0 |
| Retreat | 16 | 16 | 2 | 0 |
| Follow | 28 | 28 | 4 | 0 |

Guided retreat had contact in one three-car trial, where the contact solver
reported several short force episodes. The guarded revision had **no sampled
ego car contact and no car-center crossing of the white line** in all 60 branch trials.
Stock had 2 contact episodes and no center excursions in the 28 control
trials. Guarded go ended sustainably ahead in 6 of 16, but guarded retreat
also ended ahead in 6 of 16, rather than returning behind. That is evidence
for the handover, not a claim that the planner correctly executes every
planned retreat.

## Reproduce

From the workspace root: `python tools/gt3_closed_fixtures.py`,
`cargo run --release -p sim-session --example gt3_closed_loop -- build/gt3-closed-20261212 build/gt3-closed-20261212/direct-closed.csv`,
then `python tools/summarize_gt3_closed.py build/gt3-closed-20261212/direct-closed.csv`.
Replays and forecasts are the trace and static line inputs from the prior
shadow-planner evaluations. A filename stem after the output path picks one
fixture; adding `--guarded-only` after that limits that fixture to the control
and guarded alternatives. Fallback telemetry is -1 when the latch did not
fire, otherwise the first simulated second of handover.

## Whole-field checks

The standalone steering experiment is not an app feature. For the desktop
path, compare independently configurable, existing race AI settings with the
same weights, geometry, grid and seeds. In three one-lap comparisons, applying
all five settings unconditionally reduced sustained hairpin excursions from
8 to 1 and contact proxies from 31 to 22, but increased deep excursions from
22 to 27. On one seed the median crossing time degraded from 106.0 s to 127.9 s.
On two matched five-lap comparisons it increased the measured contact proxy
and lost some finishes and pass decisions. Do not deploy the unconditional
setting based on the otherwise favorable one-lap hairpin metric.


### Station re-anchoring check

The fully latched guard yielded in 60/60 trials, so zero sampled contact was
not enough to claim it drove the planned attack. A subsequent revision
re-anchors the reference by real station and lets the stock controller take
over temporarily for tight road margin, tracking error, or traffic braking.
It also prevents any correction from resuming for 0.40 s after such a
condition. That design again had zero sampled contact and center-line
excursions in 60 trials, while driving the corrected controls for a mean
2.63 s in go, 4.27 s in retreat, and 4.83 s in follow. Ten go runs still
ended behind rather than ahead, and five nominal retreats ended ahead. Do
not enable the steering prototype as a general race controller.

### Final five-lap brake results

| Setting | All white-line departures | Hairpin departures | Contact proxy | AI pass decisions | Five-lap finishers |
| --- | ---: | ---: | ---: | ---: | ---: |
| Matched control | 234 | 32 | 72 | 20 | 69/72 |
| Brake with the lead | 232 | 26 | 73 | 14 | 63/72 |
| Brake only on confirmed hard deceleration with closing | 262 | 27 | 79 | 20 | 71/72 |

The second setting looks better by finishers and time but worse for
deep departures and contact. It reduced no-halt safety margins in races
that already ran well. Neither setting passes the release gate.
The follow-up restricts the intervention further to a short bumper
gap and the overlapping lateral corridor; it does not alter safe
side-by-side running by the planned time window alone.

### Narrow braking window: rejected

The gap- and lateral-overlap-gated version ended with 242 departures, 30 at
the hairpin, 169 deep departures, 83 geometric contact-proxy episodes and
68/72 finishers, versus 234, 32, 162, 72 and 69/72 for the matched control.
The two traces for seeds 1 and 4 were numerically identical in sampled
driver controls and vehicle state. The changes were concentrated in the
third seed. Its first observable difference was car 11 at race time
129.55 s and s = 1436.26 m: brake 0.0664 to 0.0950. Lap 2 then had
13 sustained white-line excursions instead of 8 after that point. Do not
interpret this as direct evidence of a hairpin-entry fix.

Before tuning a fourth version, trace the pending rival and speed cap at
decisions, and measure pair-specific force and impulse from the actual
contact solver each 240 Hz substep. A passive trace must produce the same
CSV as its uninstrumented counterpart. Neither the OBB approximation nor
a single seed's race outcome proves a mechanism on its own.

### Failure isolated using solver data

The tested proximity guard actuated **no pending target-speed caps** in the
affected five-lap run. A follow-up with the two BP1 effects isolated traced the
other branch: it removes the late-braking scale on a still-active lateral
engagement classified as NoGo. At race time about 129.5 s car 11 was rejecting
a move against car 10 near s=1422 m; this scaling changed the later pedal
command even though no cap was sent. The same-seed divergence cannot be
credited to fixing the subsequent 3.3 km hairpin.

Direct pair forces at 240 Hz instead of sampled OBB proxies corroborate the
rejection on that seed: 32 to 42 contact episodes (grouped by pair with <=2 s
between touches), 28 to 39 at >=500 N*s, and 132277 to 144768 N*s summed
normal impulse. Both passive-instrumented driving CSVs matched their
uninstrumented runs byte-for-byte.

### Realised steering path trial (pending 5-lap results)

At first crossing in five reproducible sustained departures the aim was
3--5 cm inside the white line, typically at 33 km/h (one at 43 km/h). Four
were aborting and one alongside. The Controller drew the pursuit point from
the body-clamped path, but used the raw lateral path for heading feedback,
yaw rate, curvature feed-forward and traction demand. The experiment feeds
the derivatives of the clamped path to those steering/controller inputs
under 22 m/s during Engagement, with the existing target and room logic
unchanged, and does not use either of the brake interventions. Derivative
blend-in is smooth over 2--20 cm of clamping. This is isolated in a research
DLL. Do not alter the production shortcut until 24-car race tests confirm
an improvement without sacrificing passing or contact safety.

Realised-path steering in the three one-lap tests: total sustained centre
departures 45 to 47, hairpin 8 to 8, deep departures 22 to 22, sampled
contact proxy 31 to 26, completed AI passes 3 to 3. Do not rely on the
aggregate count alone: the deepest excursion improved in each of the five
preidentified repeat cases: 0.285 to 0.215, 0.545 to 0.522, 0.521 to 0.476,
0.521 to 0.486, 0.141 to 0.075 m. Outside time summed 5.15 to 4.45 s.
The effect did not fully eliminate departures, and the three
longer-race comparisons determine whether there is a net benefit.

A separate shared-path arm also supplies those realised derivatives to the
speed Planner's corner preview and slope/cap calculations, under the same
eligibility as the steering arm. The 24-car, one-lap runs of
`sharedpath` with seeds 3, 8 and 1812594824 were started separately, using
shared-path.dll and the same stock controls. Test the whole-race gate with
that arm only if its short tests warrant it; keep both interventions isolated
from the existing desktop app unless a candidate meets the release gate.

A more focused second steering arm, `edgepath`, limits the derivative
correction to engagements whose actual pursuit point is within 0.40 m of
the paint, smoothly reaching the full correction at 0.10 m. This avoids
changing steering in other turns solely because an invisible corridor
constraint clipped an offset; it is width-based, not keyed to a sector
or seed. It keeps the pursuit point and all speed/room logic untouched.
On this Windows checkout edge-path.dll is the isolated experimental DLL.
The matching 1-lap (3/8/1812594824) and 5-lap (1/4/1812594824) jobs were
started as PID 7132. After files close, evaluate with
`python build/gt3-closed-20261212/eval_gate.py edgepath`. If a candidate
passes, port only that arm and stage against the *current* desktop
shortcut; do not promote the lab DLL.

The full realised-steering arm was rejected: in three five-lap runs it
reduced hairpin departures 32 to 26, but increased all departures 234 to
263, deep departures 162 to 188 and contact proxies 72 to 101. The
median timed finish moved from 484.93 to 495.90 s; 69/72 finished in both
arms; net sustained passes were 67 to 100. The 3.40--3.50 and 3.60--3.70 km
bins each added ten departures, so a measured reduction at the hairpin
apex alone is not enough. Inspect those exits separately in the next
trial. The 18 lateral module tests passed for the steering+speed
experimental code; unit tests do not override a race regression.

Braking ablation is conclusive on the affected seed: with speed-cap-only,
the CSV was byte-identical to stock; with removal of late-braking
scale only, it was byte-identical to the rejected imminent arm. There
were 15 ticks of the NoGo scale change and no pending speed-cap action.
The desktop shortcut still points to the sky presentation build, with all
15 benchmark assets identical and the old sim DLL hash unchanged.

Three one-lap matched totals (departures / deep / hairpin / contact proxy /
passes / finishes): stock 45 / 22 / 8 / 31 / 3 / 71; sharedpath
44 / 22 / 8 / 32 / 3 / 71; edgepath 47 / 24 / 8 / 25 / 3 / 71.
Neither is a demonstrated race improvement from the first lap. The
three edgepath five-lap runs remain running; follow-up is scheduled at
01:21 JST. Keep current AI unchanged until the final comparison.

### Edge-only result and stop-chain diagnosis

Edge-only (0.40 m outer gate, full blend inside 0.10 m) failed five-lap
release: 165 vs 234 departures, but 47/72 vs 69/72 finishers. Seed 4
retired all 24 before the finish, so fewer events are exposure-confounded.
The original summary previously errored on the empty lap-time median;
the gate now treats missing per-seed finish times as failure.
With the passive DNF column recorded, every retirement in that seed was
DNF_OTHER. The first was the 18th car at time 351.50, station 158.61 on
lap 4; the next two at about 354.4 s and stations 155.16 and 148.89;
later retirees reached nearly to station 19.23. This is a travelling queue
on the main straight, not 24 unrelated handling failures, and it is
not a pit-rule or beached classification. Inspect why the lead blockage
cannot clear and why followers with a valid stopped car ahead qualify for
DNF_OTHER before adjusting any track-limit or passing policy. Experimental
builds are not installed.

While the driver comparison was running, the user requested a separate
product-only expansion to five car families. It was shipped independently
without an AI-rule change. The new desktop shortcut now targets
RaceSpectator-five-gt3-20261212-r3; runtime defaults to L_Expanded /
APP mixed=3, while the test baseline pins mixed=2. The live DLL hash is
60294A8C1D27882EBDD0531C0DE2558A25D2BB15EEF89293233B1B41AB8860CB.
Do not use an old stage script to overwrite this release; carry both new
specs and the expanded world through any future AI build.

## Queue wait vs independent stall

In the seed-4 pileup a spun car (#11 display number) sat at s≈169.6 m and
t≈+7.1 m nearly across the straight (heading error about 1.52 rad at
300 s) while requesting 50% throttle, with no car ahead in its lane.
Several following cars had near-zero throttle at close fixed spacing.
The first DNF (#18) had itself rotated; the first cause and first timer
expiry are not the same. Subsequent on-line waiting cars (#15, #20, #19,
#24) were identified by the old criterion as independent stalls and then
became additional yellow hazards. Do not assume all 24 were healthy, or
that pair-contact was the cause of the initial spin.

The isolated `qedge` arm refreshes only the running aligned follower's
stall timer when the real field still shows a stationary blocker ahead
and steering/engine intent is consistent with waiting. It does not move
the cars, stop physical contact, alter the yellow flag, or shorten the
recovery period. In the seed-4 stress test, 5 finished by the old 660 s
cap, 4 were DNF, and all 15 others had restarted and were moving in the
last 800 m of their fifth lap at cutoff. The old unguarded arm retired
all 24. This is mechanism evidence, not sufficient to promote edgepath.
`qstock` seed 4 matches the unmodified control trace byte-for-byte, as
it did not activate where the control did not require it.

The `qyellow` follow-up recognises a driver's explicit very-low-speed
yellow queue cap (with a real stopped blocker ahead), rather than relying
only on a lateral-overlap approximation. A separate 760 s diagnostic
tail of qedge seed 4 was started to see whether the 15 delayed cars finish;
do not substitute that tail for the 660 s release gate. Current desktop
after the cosmetic task is `RaceSpectator-mesa-fascia-20261212`, with the
same five-family sim DLL; never revert its cooked graphics when releasing
a later AI fix.

## Queue experiment: yellow-flag-aware waiting
In seed 4, edge steering alone caused 0 finishers and 24 DNFs; simply distinguishing queue waiters gave 5 finishers, 4 DNFs and 15 still running at the matched 660 s limit. Reaching 20 finishers in extended replay at 679.85 s does not pass the fixed limit. Tying queue protection to the driver's existing yellow pace decision gave 21 finishers, 2 DNFs and 1 timed out, but 64 overlap proxies vs 32 stock and a 588.4 s median vs 484.93 s stock. Waiting alone was byte-identical to the stock records for the three 5-lap comparisons. No variant is installed; verify the yellow variant on the other two matched seeds before any release, then address the lead-car stopping or clearance in isolation.

The remaining two fixed-seed runs completed. Across all three seeds, the yellow-aware variant reduced total road departures 234 to 174 and hairpin departures 32 to 15. It nevertheless raised geometric contact proxies 72 to 115, produced 68 versus 69 finishers, and reduced the timing-pass count from 20 to 18. The experiment is rejected by the unchanged gate and the app simulation is retained.
