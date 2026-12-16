# Verify the remaining GT3 launch issue before changing the controller

The existing `launch_shoulder.rs` integration tests check ROAD and Formula only. Their density samples are 500–700 m, contacts and wheels are not tested below s=280 m, and they stop at the 700 m timing line (or +35s). They cannot detect a GT3 false StartYield at an individual handoff or a first-lap queue around +90–110s.

## Opening pair, deterministic native replay

Run at the repository root:

```powershell
cargo test --release -p sim-session --test gt3_start_regression -- --nocapture
cargo test --release -p sim-session --test gt3_start_regression reproduce_start_yield_for_a_separate_path -- --ignored --nocapture
cargo test --release -p sim-session --test gt3_start_regression clear_gt3_launch_pair_does_not_brake_for_an_imaginary_crossing -- --ignored --nocapture
```

1. The default release test is a **negative control**, not a claim the bug is fixed: G5/547197 #1's real lateral convergence still requires caution from #2. The ground-motion projection samples both the installed steering path plus actual tracking error and continued measured motion. It uses yaw-projected body extents, acceleration allowances, same-time actual vehicle poses and velocities, and white paint margins. This is diagnostic evidence, not a new runtime safety authority.
2. The first ignored test **reproduces** the G5/42 bug on purpose: #2 really brakes hard with no normal safety bound and ample separation from #1. It should PASS while this symptom is present.
3. The second ignored test is the **desired contract**, and currently FAILS. When a fix removes the defect, run this test and the genuine convergence test together before removing the ignore. Do not count an empty opening/no-green replay as a pass: the genuine control must still find physical convergence, and recheck the same station and routes using the displayed telemetry.

Tests print simulation tick and green-relative tick, last tick the published steering route changed, route owner and setup, selected yield peer and final target, actual pedals/steer, actual bodies and short projected gap, signed longitudinal and relative lateral motion, and yaw-projected chassis paint clearance along the steering and nominal solo routes. The latter is only an alternative target sketch, not a certified release maneuver. Steering and cap are recorded as the *published outputs of the same update*. A published route tick does not assert which internal pre-update route the cap used. No production trace is enabled, nothing is written by the application, and there are no physics/AI changes.

## Dry 40493 late replay and full-race gate

Keep mode, seed, rules/desktop pits, Aoyama venue walls, sampling, comparison interval, assets and parent commit identical. Use git worktrees and keep this reviewer out of the Race Spectator install.

```powershell
# Repeat on both base and candidate with distinct tags.
cargo run --release -p sim-session --example drive_review -- base G5 40493 135 12 assets
cargo run --release -p sim-session --example drive_review -- candidate G5 40493 135 12 assets
python tools/gt3_queue_review.py target/exp/base-G5-40493.csv target/exp/candidate-G5-40493.csv --mode G5 --seed 40493 --through 135
# Optional local rejection gate +45..135s, bracketed by measurements below:
python tools/gt3_queue_review.py target/exp/candidate-G5-40493.csv --max-total-under70 7
# Separate full-race replay; compare both final .log summaries, including
# checkered/retired, legal mandatory stops, contact peaks and drivers involved.
cargo run --release -p sim-session --example drive_review -- basefull G5 40493 650 12 assets
cargo run --release -p sim-session --example drive_review -- baseeight G8 40493 1120 12 assets
```

The +45..135s reviewer samples every 0.2s and asks whether three or more non-pitting cars below the chosen speed on a >110 km/h profile are chained by neighbouring longitudinal gaps ≤20m and lateral separation <2.5m. It reports elapsed time with a train and longest continuous run, **not car-seconds**. It rejects the wrong mode or seed, incomplete results, missing sampled ticks and incomplete fields. It lists actual cap reasons, sampled impacts and how often a physically free leader is still in release yield. Read the official replay's per-contact entries too: a 5 Hz CSV does not see every impact. A train can legitimately be caused by a corner, pit, natural error, or collision; do not classify every low speed or isolated contact as bad. These cause labels and the sustained episode are used alongside the complete guarded replay.

Reference: on the published dry G5/40493 baseline the <70 metric over +45..135 is **3.2s total, longest 2.6s**. The rejected P52 G5/40493 replay gives **14.2s total, longest 6.0s**, no >50 kN samples and no spins in that run, and repeated free-leader release yield followed by other cars' TrafficSafety. The main episode is not explained by an initial hard hit. Fraction of lap slowed, peak load and overtakes must still be checked over a full race. The original P52 artifact was an isolated experimental branch, not part of this worktree or the accepted runtime; use its separately retained native CSV/log if reviewing it. The G8 baseline can be measured separately, but **no claim is made about P52's G8 result**. For a full run, compare +45..135 using the same analyzer and then the final native log; do not extend the all-24 train sampler through checkered finish or retirement frames.

## Frozen control artifacts (1dcc7db8)

| Native file basename | Exact run | CSV SHA-256 |
|---|---|---|
| gt3FixtureStock-G5-40493.csv | 5 laps, dry, +135s, stride 12 | 5c428a18d93fec4990efe1ff14b08f017d54b98149b7ea456be454f4bbf5f0d4 |
| p52mid-G5-40493.csv | rejected P52, 5 laps, dry, +135s, stride 12 | 1546e5d7430fbe94ca41ceea8d0b356ea0988dba5d7d59acc40dcabf02b7ea44 |
| gt3GateFullStock-G8-40493.csv | 8 laps, dry, +1120s limit, stride 12, complete | 6394fe2fb96c32b87adc241f43c3b887fc5b120d16295472c02be61d99c3092e |

The uninstrumented G8 full replay had 24 finishers, 24 legal single stops across laps 3–5, 9 passes, 0 spins, 2 hard-contact car-ticks, peak 78.70 kN. Last sampled position at +781.4s; 90,734 common CSV rows matched the independently captured published GT3 run exactly. The +45..135s stock G8 subset returned 3.2s total, longest 2.6s, independently from G5. This is **not** a G8 candidate comparison. The routine validated the stock G5 local threshold (exit 0), rejected the preserved G5 P52 race artifact at the same threshold (exit 1), and rejected labelling that G5 artifact as G8 or using an incomplete run (exit 2).