# ROAD #13→#9: isolated longitudinal authority proof

No production build. This branch tests brake authority of a genuine currently occupied path, after the U9 full-race candidate was held. No tyre, torque, clutch, grid, Formula, GT3 or art changes. Live full-race raw data and branch ancestry are diagnostic only.

## From the actual seed42 failure

Every tick through the native race, first samples at or above the noted threshold (all times from #9's braking onset):

| Event | Green tick | Offset |
|---|---:|---:|
| Nissan Z #9 pedal first ≥.2 (s742.029, 52.467m/s) |2249|0.000s|
| First finite follower hard safety cap, still 61.247m/s while actual ~52|2283|0.567s|
| #13 FollowingGap target 50.770 vs actual 51.910m/s, brake owner GapCoast, brake zero|2301|0.867s|
| #13 applied brake ≥.04 (0.127; PedalRateLimit)|2363|1.900s|
| #13 sum of wheel longitudinal forces below −3kN|2364|1.917s|
| #13 applied brake ≥.38 (0.381; PedalRateLimit)|2365|1.933s|
| First safety feed-forward request|2367|1.967s|
| Both bodies contact; #13 direct peak 22.505g|2504|4.250s|

This is not a slow simulated brake actuator. Once the pedal cmd is authorized, meaningful wheel braking follows within one tick. #13 has an explicit slower following target before 1s, but the gap-only coasting rule is allowed until the old safety forecast or its own upcoming curve begins to brake.

## Two-car reproduction (not an exact raw full-race replay)

Take the #13 Supra / #9 Z actual seed42 DriverModels and vehicle specs, make an open flat 1200m road with constant t, sensor delays intact, no safety-law disablement. No third car, tactical side move, wake, random mistake or nominal racing-line curve. Warm up 40 ticks with the same scripted controls; release actual starting centre gap 43.0569m, speeds 50.2454 and 51.8789m/s. Brake the Z from .36→.447 on the observed ramp; the Supra is native other than the timed diagnostic.

Notes on A: at +1.000s lead ~44.86m/s after ~7.06m/s² deceleration while follower is still accelerating at ~51.92m/s, bumper space ~36.24m. Existing safety says ~63.87m/s and no active gap target. +1.417s the cap still permits 59.76m/s against actual 52.85; later abrupt hard brakes. Unlike the original full race, no living gap-coast target is needed for the underlying high safety-bound failure.

| Case | First applied follower brake | First meaningful wheel braking | Closest bumper gap before/end | Contact |
|---|---:|---:|---:|---|
| A native before correction (U9 selector off or on) | +1.467s | +1.500s | −0.054m | +5.667s; peak 6.534g |
| Timing discriminator: same .445 pedal from +.283s with native Driver still observing | +.283s | +.283s | +22.734m | none |
| B corrected same-ribbon stopping reach, native actuators | +.933s | +.950s | +16.807m | none |
| B braking car in adjacent lane, t=3.5m | none | none | longitudinal order crosses without lateral conflict | none |
| A no-braking-lead counterfactual | +5.300s ordinary eventual following | +5.317s | +8.650m | none |

Drift in the corrected occupied case: 0.1mm. Adjacent case has the same actual release speeds; it overtakes without braking. The controlled 6s episode shows a valid local improvement, not proof for every pack or a production release.

## Local invariant under test

For a measured currently occupied ribbon that also intersects the *same candidate's* path, advance the observed lead only through perception-age delta (no negative speed). If the lead is observably braking, compare its own remaining braking travel with ego reaction + braking travel. Use the observed slowdown, actual bumper room, and actual available brake deceleration. Charge remaining reaction/actuation only once. Rear or separated donors do not receive authority because an old line or a stored rival would have forecast them. Add this bound **before** the candidate's timed progress resweep so space and final pace have consistent authority. Keep ordinary path, hazard, and actuator limits. No synthetic common speed floor/ceiling, or rank-specific rule.

Repro: `cargo run --release -p sim-session --example road_two_car_brake -- stock` and `selector`, `adjacent`, `control`, `selector_control`, `timed`. Repro native incident: set `ROAD_WITNESS_EVERY_TICK=1` then `cargo run --release -p sim-session --example road_opening_witness -- 42 2650 2220 13:9 9:13`. Functional unit cases in road_selector; independent geometry witnesses `python -X utf8 tools/diagnostics/road_strip_contract.py`. Keep target directories separate across worktrees (Cargo may reuse outputs with identical relative source paths).

Matched native seed42 first 60 seconds (dry ROAD, 24 cars, actual venue walls): stock → this proof **39→28** contact frames, **16→7** >1.2g, **10.13→9.87g** peak. No U9 #13→#9 around s897. Median 0–100 for the field **29.35→27.77s**; pole remains 24.38s (powertrain untouched), median 0–50 **12.45→12.56s**. The maximum centre beyond the body-margined white corridor remains slightly worse, **1.772→1.900m**. Hold on strict paint criterion (and no other candidate full seeds run). In the isolated no-braking-lead control, all 400 state/control rows are identical to stock.

 The originally scheduled stock-only comparator finished seed42 at tick 38507 with 24 actual checker results, zero DNF/pits/nonfinite, 2 passes, 134 contact / 37 strong / 10.13g, 866 clear-under-60 car-ticks (longest 198), train 377. Those are full-race comparator metrics, not comparable to 60 seconds without matching windows.
