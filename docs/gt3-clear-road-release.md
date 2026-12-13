# GT3: clear road, slow pack

This is a correction to release behaviour on dry grip, **not** a minimum race speed, a bonus to the first follower, or a rule to manufacture lead changes. The wet case is not resolved by this policy.

## Reproduce

Use the Windows release build, stock desktop GT3 preset and assets, no experimental environment override. Compare against the R driving logic in 85f27b4a (identical for this purpose to 822599c8), not the rejected side-by-side tests. Keep each run and its stderr in a separate directory. Example:

```
cargo run --release -p sim-session --example drive_stage_check -- 3 5 target/d3.csv assets target/d3-lines.csv dry 2>target/d3.txt
python tools/audit_clear_road.py 5 target/d3-lines.csv target/d3.csv --details target/samples.csv
python tools/summarize_drive_stage.py 5 target/d3.csv
cargo test --release -p sim-driver --lib release_maintains
cargo run --release -p sim-core --example gt3_held_pass -- --check
```

For wet use 42 8 and wet. Keep the first line and timing intact; the CLI clock starts at green, two seconds after the native simulation clock starts. The diagnostic script requires one 24-car frame every 3 ticks (20 Hz). Use the session summary in addition to the screen to verify the final tick. Car numbers below are one-based, **not** positions.

## Cause

* Dry 3: at 83.00 s #9 is doing 36.94 m/s. On an aborted attack its path still holds lateral offset. At 85.983 s the nearest car on the return side changes: #6 is now **13.15 m behind**, not #7 about 13.1 m ahead (delayed perception). #6 is slowing in response to the traffic in front. Treating #6 as a car to yield to lowers #9's cap toward the 15 m/s floor; the follower in turn slows for #9. This is a reciprocal command, not a limitation of horsepower. At 93.35 s #9 is doing 52.7 km/h with 174.94 m clear and five nearby slow cars behind. The dry change holds the same return gate but #9 is now doing 110.9 km/h there, with Profile rather than EngagementAbort controlling its target.
* Wet 42: near 100.55 s #10 similarly switches to #12 behind, but a **real overlap** follows. At 110.35 s #10 is doing 53.5 km/h, with 248 m of clear road and six slow cars behind. This needs lateral separation planning before a change in pace. A clear road in front does not necessarily mean an open lane for a follower. Removing all caps in this situation is unsafe.
* Source of the peer identities: diagnostic logging of the delayed snapshot at the nearest-side selector. Unmodified 20 Hz exports reproduce the queue and control decisions, **not** the unpublished peer variable. Diagnostic instrumentation produced the same exported trajectories for the first 142 s. First sampled low speed is not first cause.

## Decision

In the dry expanded GT3 5/8-lap session only, keep lateral release blocked as usual. While the held path is in motion, in FreeAir with fresh perception (at most 450 ms), normal yaw, profile at least 35 m/s, sufficient road margin and no car within 30 m forward, omit an unrelated, completely trailing non-closing peer **only from the yielding speed calculation**. Compare yaw-projected lengths with a positive reserve and charge any closing over observation delay plus 650 ms; take no credit for future separation. Preserve the original opponent, lateral obligations, other cars, traffic safety, avoidance, yellow, pits, rejoin and physics. The mirrored fixture verifies a 15 m/s false cap with policy off and no cap while holding the same offset when on, plus forward, side, closing, original opponent, stale, third-car and recovery controls. Abandoning the attack does not compel acceleration.

## Paired observations

The full dry comparison uses the same policy before weather dispatch was restricted; the final guard selects that policy on dry and R on wet. All seven baseline and all seven trial fields completed 24/24, with no stop in 5 laps and exactly one stop per car in laps 3–5 for 8 laps. No seed, car or grid branch is present in the logic.

* Confirmed exposure: after 15 s, active non-pit car, no incident or sampled contact, centre margin >0.2 m, absolute yaw <0.28 rad, 9–20.5 m/s on a matching static profile ≥35 m/s. No active car in the next 30 m, at least two cars below 25 m/s in the previous 0.5–65 m, with release_yield and EngagementAbort. These decisions exclude local yellow and intervening higher-priority states; other causes are reported separately, not classified as errors. “Clear rear” also requires >5 m behind by centre station. The stricter controller test uses projected bodies instead.
* Broad slow-follow exposure: below ~60 km/h with a lead gap under 20 m, excluding the 3300–3399 m hairpin. This is not proof of an available pass. All durations in the table are **car-seconds**, not incident counts. Whole out is a projected entire-body excursion. Pressure and order at the front are measured separately after 30 s outside pits with equal stop counts.

|Dry seed/laps|Confirmed|Clear rear|Broad slow|Contact|Whole out|Scored passes|
|---|---:|---:|---:|---:|---:|---:|
|3/5|3.50 → 0.40|2.55 → 0.40|74.65 → 12.70|15.40 → 11.15|8.10 → 4.00|14 → 11|
|42/5|2.30 → 1.85|0.45 → 0.05|40.25 unchanged|13.75 unchanged|2.60 unchanged|4 unchanged|
|8/5|0|0|37.60|6.10|29.45|6|
|11/5|0|0|8.60|2.30|13.45|11|
|1812594824/8|0|0|6.15|8.60|4.80|14|

The last three dry traces were byte-identical. In the first two the winners (#4, #1), front changes (1, 0), time under 20 m (72.85, 1.70 s) and finish gaps (5.65, 6.20 s) were unchanged. This does not solve the separate front-row advantage.

**Trade-offs, dry 3:** peak sampled load fell 113.0 → 75.4 kN and samples over 100 kN fell 2 → 0, but samples over 40 kN rose 8 → 14, over 50 kN rose 2 → 4. Sum of sampled forces times 0.05 s rose 105.06 → 106.54 kN·s. These are per-car 20 Hz proxies, not unique collisions or solver impulses. The largest previous event included #10/#14 near a standstill at 97.45 s; the largest new group was at 382.10 s. Heading losses fell 4 → 1. Seven pass events are shared, seven old-only and four new-only. At the previous #9-over-#8 pass at 177.32 s, #9 is already 27 m ahead after the change. But the normal #22-over-#23 move at 273.73 s is also lost (4.6 versus 41.4 m gap ten seconds before). A new #15-over-#12 move occurs at 347.17 s with neither car contacting for the preceding 25 s. Do not attribute all lost passes to removal of the jam.

**Rejected wet application:** wet 42 improves confirmed exposure 7.90 → 4.95 and peak load 177.1 → 60.2 kN but worsens broad slow following 93.10 → 98.20, whole-body departures 10.00 → 12.65 and finish gap 2.60 → 9.90 s. Wet 1812594824 retains #9 recovery and reduces confirmed exposure 3.60 → 0, but broad slow increases 49.85 → 50.05. These changes are not enabled on wet grip. Earlier more permissive experiments also increased contacts or excursions. Next gate: make space for a real overlapping pair without crossing the shoulder or cutting across an approaching third car, then evaluate both wet races end to end.
