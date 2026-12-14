# AX-26: isolated clutch-only launch ablation — HOLD

Trial against exact production c8706f04 and installed DLL
1924A2A2BB3EBE89D6D6BAD0689BD560C110D1AFE42D824F97E4897A606CC39B.
No production wiring or update, no audio/render work, no high-speed recovery change.

## Why this separate experiment

With samples at idle 3200 rpm, first-gear ratio 4.35×3.42, driveline efficiency .92,
rear radius .355 m and pedal .362, the torque curve gives 285.2 Nm instead of
the 568 Nm peak used by the steering/yaw-aware traction cap. The modeled net
engine torque is 93.89 Nm after engine braking, near 1.45 kN total theoretical
rear force at rest (40% engaged). The cap's peak-torque, fully coupled estimate
for the same pedal is 7.93 kN. These are requests inferred from the code,
not measured tyre force. This partly explains near-zero-RPM growth during the
first ~2.7 s even in clean air, and is independent of lateral forecasting.

Leave controller decisions entirely unchanged at the same input state. After
controller and race overrides but before the four 240 Hz physics steps,
only in a dry, armed AX-26 green start until 2 s, the trial can decrease
disengagement by one-sixth of the stock command (40%->50% initially, blending
to zero difference when clutch is fully locked at 3 m/s). Preserve hold,
gear, steer, throttle, brake, intent, and trajectory; no rank/car-id tune.
Check no hazard, pit call, override or nearby car on return side, physical
front occupancy and tight small steering/yaw; rear wheels grounded, measured
relaxed slip <.035, overrun <.30 m/s and conservative observed friction
reserve. This guard is previous-sample evidence, not a certified within-step
bound; stock throttle cap remains in force but tyre slack does not imply
whole-grid safety.

## Result

Clean-straight solo (straightest measured 260 m segment): thresholds 0.1/20/50/100
.067/2.150/3.900/5.650 -> .067/1.983/3.733/5.483 seconds. 75 changed clutch
samples, body inside, brakes zero. Two-second maximum positive relaxed
rear slip .02575 -> .02572, maximum positive driven-wheel speed excess
.1219 -> .1382 m/s. Near S/F solo was bit-identical (gate did not grant
extra bite). No inference of homologated acceleration.

Seed 3 five-lap dry first 18 s, all 24: 0–20 median 2.408 -> 2.275; 0–100 median
5.900 -> 5.775 and worst 6.167 unchanged. All 24 see some clutch change
(1035 car ticks total); pre-100 braking >10% still none; body excursion
102.083 -> 92.850 car-s and centred off-track 82.533 -> 71.967 car-s.
Two-second relaxed slip max .02603 -> .02601. Nevertheless the existing
#19/#21 contact advanced from frame 503 to 494, peak 47.847 -> 64.173 kN,
positive-force samples 12 ->12, force-time proxy 3141.5 -> 4386.5 N*s,
and low-speed exposure grew 146 -> 401 car ticks. One violation is enough
to reject. At frame 493 (before either impact), small initial velocity
perturbations have grown into 5.414m separation and 12.105km/h closure in
the candidate vs 5.834m/9.879km/h in baseline. Lateral separation .466/.553m;
both safety caps have the same logged owner (index 16), not proof it is the
root cause. The changed clutch is already zero; the all-grid speed and
arrival timing perturbation is the causal difference, not persistent
intervention. Do not assume conditions from safer single-car passages
apply to the standing grid.

## Reproduce

The tracked example and analysis artifacts are intentionally local to this
branch and use production assets (no new handling or circuit parameters).
Build via cargo build --locked --offline --release -j 1 -p sim-session
--example split_audit. In this worktree set AX26_BITE only on the test
calls. The runner starts individual BelowNormal examples serially, not
the actual customer desktop GUI. Both normal and trial use same binary;
the only switch is opt-in in the diagnostic harness. Compare the first
18s to native-matched CSVs in adjacent f1-paired-stock-1216/target.

## Completed three-start decision

All three current stock replays match the preceding verified native-matched
reference at every 60 Hz frame for speed, s/t, throttle/brake and RPM:
77,760 matched car frames. Both branches log current ground/rear slip,
applied brake, rectangular pre-impact body out and positive contact force.

| Dry grid | 0–20 median, s | 0–100 median, s | 0–100 slowest, s | Brake >10% before 100, cars | Contact peak kN |
|---|---:|---:|---:|---:|---:|
| seed3, 5 laps, first 18s | 2.408 -> 2.275 | 5.900 -> 5.775 | 6.167 -> 6.167 | 0 -> 0 | 47.847 -> 64.173 |
| 1812594824, 5 laps, first 18s | 2.408 -> 2.275 | 5.892 -> 5.767 | 6.067 -> 6.067 | 0 -> 0 | 0 -> 0 |
| seed42, 8 laps, first 18s | 2.408 -> 2.300 | 5.883 -> 5.808 | 6.100 -> 6.917 | 0 -> 1 | 0 -> 36.872 |

All first-motion medians .333s unchanged. No harmful early relaxed slip
increase across the three (maximum .02603 stock / .02601 candidate;
max per seed changed by at most .00003). This is measured at 60 Hz and
not evidence of substep maxima. The 8-lap start received no pit claim;
only the first 18s were run. No later race runs or deployment.

Recommended next isolated investigation is a read-only, chassis-footprint
time-to-contact witness in the existing merge: compare measured #19/#21
occupancy, the TrafficSafety owner and BrakingAvoidanceGap decision in the
last 2 s before contact, with only observation/pose changes between
counterfactuals and identical controller state. Include correct same-lane
braking, true near-parallel traffic, and nominal seeded merges. Solve a
confirmed occupancy authority bug before layering more mechanical bite
or RPM tuning. Do not reuse the broad paired-grid path changes or silently
bundle the known late high-speed loss of yaw stability.
## Read-only witness: seed 42 #22/#24 at the same stations

No new replay was needed. Both saved traces first differ for the pair at
+0.200 s, when the faster-releasing #24 is at s=3949.69 m, 16.00 m behind
#22. #24 shows 0.194 throttle on both builds and #22 is still on the
identical stationary hold. The clutch intervention then expires before
+2 s; the merge below is more than 5 s afterward.

The match is the nearest stock frame to the same candidate #24 station,
not the same time or instant controller state. Along-track closing is
the difference of the observed (one frame) ds/dt, not the difference
of the cars' forward speeds, which is misleading once the leader yaws.
SAT is a four-axis planar approximation using 5.40 by 1.90 m rectangular
footprints, logged centre (s,t) and yaw relative to the local track.
It ignores distinct track-frame headings, banking and chassis height.
Positive = separating margin, negative = estimated overlap. Actual
overlap at the impact is independently verified by positive pair forces
in the solver trace, not inferred from SAT alone.

| #24 station | Stock / trial time (s) | Stock / trial longitudinal separation (m) | Stock / trial closing (km/h) | Stock / trial inferred SAT gap (m) |
|---|---:|---:|---:|---:|
| ~4075 m | 7.733 / 7.700 | 9.16 / 8.32 | -0.55 / +11.24 | 3.754 / 2.914 |
| ~4098 m | 8.383 / 8.500 | 8.99 / 6.02 | +7.47 / +9.12 | 3.558 / 0.478 |
| ~4102 m immediately before trial contact | 8.517 / 8.683 | 8.72 / 5.59 | +7.04 / +8.05 | 3.287 / 0.015 |
| ~4102.6 m on trial contact | 8.533 / 8.700 | 8.68 / 5.56 | contact changes velocities | 3.254 / -0.016 |

At the penultimate candidate frame, lateral separation is only .12 m,
#22 yaw is .381 rad (~22 degrees), #24 yaw is .048 rad, both throttle zero
and braking .272/.292. #24 target is BrakingAvoidanceGap (62.48 km/h)
and the distinct hard safety-bound owner is #20, not the immediate #22.
Do not conflate the two owners or infer that the engine ignored #22
everywhere: at s~4040 both nominate #22 as #24's hard safety-bound owner,
and later choose different constraints. While the logged cap states
cannot prove the reason #22 yawed, they do show a real rapidly closing
occupied near-field pair, while the hard candidate was an upstream car.
The seed3 #19/#21 witness also shows a direct-ahead pair closing while
the upstream #17 owns the hard cap; that case already impacts on stock.

Look for the distinction between remote traffic pacing and an immediate
swept overlap constraint. If an identified omission is reproducible at a
frozen observation snapshot, one valid local fallback would tighten only
the emergency gap of a genuinely intersecting immediate pair, leave the
upstream cap intact, and retain overlapping/parallel decoy negatives. If
state never detects the yawed leader early enough, diagnose observation
latency/swept trajectory or loss of stability separately before any actuation
change. The witness does not validate a new controller.

Air-to-motion timings: for each of all three seeds the green-to-release
median is 18 frames (.300 s), release-to-0.1 km/h median 2 frames (.033 s),
green-to-0.1 median 20 frames (.333 s); all 72 release frames are unchanged.
Only one car per seed crosses 0.1 km/h a frame early. The unchanged first
motion median largely measures reaction and sampling resolution; it doesn't
contradict the measured acceleration gain by 20 km/h.

## Follow-up: the existing controller already recognizes the immediate lead

This read-only diagnostic adds single-target calls to the existing
assess_with_fix observer, not commands. One BelowNormal 12-second
seed42 clutch-only rerun matches all 17,280 original saved car rows
and the header exactly. No extra baseline or full race run. Use the
shipped minimum-authority structure rather than modifying this held trial.

Driver update tick 638 generates applied commands recorded at post-step
race frame 519 (+8.650s). Both #20 and #22 are admitted by relation(),
with lateral overlap true and no pass waiver, eye bypass, or pit bypass
applicable. #22 is already the nearest regulation lead while #20 is the
hard minimum. Isolated hard bounds at that exact same perception:
#20 = 19.44922 m/s and #22 = 20.81152 m/s; naive worst-case safe_speed
returns the same value in both independently evaluated calls. Giving #22
the hard-owner slot (rather than adding a min to the same scan) would
therefore loosen the genuine #20 bound by 1.36231 m/s. Adding these same
bounds via min is redundant. At +8.650s the actual BrakingAvoidanceGap
bound (from #22) is 17.81152 m/s, lower than either hard cap. #24 applies
29.44% brake; brakes are already classified SafetyFeedForward, not
missing or overridden by launch. #22 becomes hard minimum at update
tick 643, i.e., after the first positive force sample. Earlier logs also
record #22 as a recognized normal lead; this is not a missed owner.

True XZ rectangular contact footprints from existing chassis pose
(half length 2.70, half width .95, normalized actual forward XZ as the
axis, matching sim-core contact.rs) were tested against continuous SAT
at frozen yaw/constant measured velocity for 0.5s. In this model:
+8.167s gap 1.405m, no intersection in horizon; +8.333s gap .944m,
TTC .384s; +8.500s gap .478m, TTC .188s; +8.650s gap .09150m,
TTC .03955s; +8.683s gap .01445m, TTC .0064s; +8.700s rest state
negative gap -.01647m, matching the actual contact sample. Frozen yaw
under oversteer is approximate *prediction*, not the dynamic solver's
contact forecast. Mirrored true side-by-side controls hold headings
parallel, lateral separation 4.18m and the recorded forward closing in
both directions across all 8 samples; neither triggers within .5s, and
late cases retain 2.28m of lateral separation. This guards against
reintroducing the earlier erroneous neighbor-line warp.

The body poses above are true sampled states, not delayed driver inputs.
Observed delay is 10 ticks (.167s); separately the reaction+pedal estimate
in interaction::reaction_lag is .333s here. The first shown .384s
swept warning does not promise enough response at the actuators.
At +8.65 it is clearly too late. Adding a second controller or reassigning
bounds is not supported. A future distinct test must examine pre-contact
deceleration prediction and yaw/traction in one shared braking envelope,
using actual acceleration samples and a frozen ground state before loss
of clearance, not hard-owner reassignment. Hold all launch experiments.

To repeat just this supplemental replay: build example as above, set
AX26_BITE=1, then run split_audit witnessonly F 42 12 8 from this
worktree, redirect stderr to target/witnessonly.err, and run
python docs/evidence/formula-launch-exact/check-swept.py.

## Bounded offline prediction-horizon fixture

Run python docs/evidence/formula-launch-exact/check-horizon.py using the
saved artifacts above. No additional simulation, desktop edits, or physical
tuning. Exact sampled candidate world XZ with oriented chassis boxes,
constant velocities/frozen yaw; two consecutive positive observations
and 10-frame observation delay. Relative-state uncertainty is a local
sensitivity stress (16 corner combinations of plus/minus .15/.10 m
longitudinal/lateral position and .35/.15 m/s velocity), not calibrated
sensor noise or a continuous robust proof. At horizons .65/.75/.80 s,
nominal timely warnings lead contact by .550/.750/.783 s, while all
tested corner cases agree only .300/.417/.583 s ahead respectively.
For .80 s the first corroborated delayed decision is frame 487,
+8.117 s, before sampled contact at frame 522, +8.700 s.
There are zero positive warnings in both directions of the parallel
fixture (2.25 and 4.18 m lateral separation, equal speeds and matched
closing speeds, 57 samples and all tested perturbations). The stock
comparison also has zero warnings at every tested horizon but reconstructs
Frenet pose and causal 100 ms velocity, not exact XZ. This is not evidence
that arbitrary side-by-side cases are safe.

This is NOT simply waiting to brake. In the held trial #24's first 100 ms
of uninterrupted >5 m/s^2 body-forward deceleration begins at +7.700 s
and applied brake reaches sustained .20 at +7.717 s; #22's equivalents
are +7.483 and +7.517 s. Stock #24 first reaches these near +8.167 and
+8.200 s, with different station/speed; it does not collide with #22.
Peak 100 ms observed body-forward deceleration in sampled witness
window is 20.29 m/s^2 (#24) and 17.75 m/s^2 (#22) in the trial. Body
deceleration includes yaw/load/drag and does not establish incremental
brake capacity on the encounter path. Even the .583 s all-tested
warning gives only .417 s after the modeled .167 s pedal ramp component.
No proportional brake change or guarantee of avoided impact follows.

If the exact delayed input and incremental brake authority can be
validated, the minimal experiment is an early bounded swept-conflict
input to the existing per-target safety calculation, initially local
Formula-only, with .80 s as the shortest tested uncertain-case horizon.
Use it only for a persistent actual footprint conflict of a target
already admitted to the interaction calculation; leave the existing
min over all targets, brake owner/pedal ramp, and lateral planning
unchanged. Do not increase the global scan range, widen all overlap
envelopes, relax the other cap, or enable a parallel braking controller.
Before actuating, confirm exact causal delayed-pose reconstruction
and enough *incremental* reachable longitudinal decel under measured
yaw, slip and lateral load, plus genuine existing parallel stock cases.
Reject if only synthetic negatives pass or if the predicted warning
would add no reachable decel. The held clutch trial stays held.
