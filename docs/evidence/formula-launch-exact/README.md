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
