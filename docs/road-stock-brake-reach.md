# Stock ROAD braking reach, isolated port
Base: packaged `acab6a9e`. The old tactical steering/route states, road spec, drivetrain and all non-ROAD setup remain unchanged. This is the port of the same-ribbon stopping-distance proof, **not** the U1–U9 combined steering experiments. Candidate: `64c90283`, held pending qualification.

The lead brake is considered only on a dry ROAD opening, with a complete fresh observation and an actual current and selected-route overlap for a genuinely braking front body. The external lead observation is advanced to the same near-present clock as the ego; do not charge that elapsed part of reaction time again. The calculated attainable speed is another operand of the existing traffic safety brake, with the stock controller and traction envelope unchanged. It does not set a cruise speed for the start, force a clutch/rev change, or reassign a lateral owner. It does not authorize a brake to a rear or separated car. Yellows, pit/rejoin, retire and other classes continue their original logic.

## Native controlled replay
Actual seed 42 #13 Supra and #9 Z drivers/specs, scripted leading brake on a flat road, no tactical lateral maneuver. Starting observed centre distance 43.057m, speeds 50.245 and 51.879m/s. Same native fixture toggles just the guard:
- Off: follower first brake +1.467s, tyre braking +1.500s, touch +5.667s, peak 6.534g, minimum bumper gap −0.054m.
- On: follower first brake +0.933s, tyre braking +0.950s, no touch, minimum bumper gap +16.807m and measured lateral drift 0.1mm.
- Identical 400 telemetry rows when lead coasts, and identical 400 rows with a braking lead moved to adjacent t=3.5m. The latter has the same legacy pedal request +1.8s in both arms and no safety feed-forward. Do not claim the entire old controller never brakes during that later parallel pass; the new guard introduces no brake.
- Independently frozen geometry witnesses pass. This is not a full-race claim, and solving unsafe following is not in itself making the engine launch faster.

Run `road_two_car_brake` with `stock`, `selector`, `stock_adjacent`, `adjacent`, `control` and `selector_control`. The `timed` arm is an actuator/cause discriminator, not a production rule. Matched c4 and acab source have identical Rust engine code before this port. Do not use a shared Cargo output directory across worktrees when comparing binaries. Compare packaged native off-class telemetry and each seed's meaningful sector prospect before any candidate full races.

## Matched qualification: held

Packaged `acab6a9e` native off-class parity is exact for the 1,200-step FFI digest over all 24 cars' pose, status, pedals and clock, in GT3 dry 5, GT3 wet 8, and Formula dry 8. Candidate native DLL SHA-256: `A8EB154214DF702789ED72C2CA260DBC5E3861E8095544C8E64936D5F3C8D09B`. Not a distribution build.

Exact matched first 60 green seconds, dry ROAD, 24 cars, same venue walls:

| Seed | Stock contacts/strong/peak/paint m | Port contacts/strong/peak/paint m | Stock→port median 0–100 s | Pole 0–100 s |
|---|---|---|---|---|
| 3 | 75 / 7 / 8.57 / 1.818 | 26 / 3 / 3.03 / 1.417 | 30.07→31.14 | 25.02 unchanged |
| 1812594824 | 27 / 10 / 11.08 / 1.498 | 47 / 8 / 10.46 / 1.397 | 28.73→30.56 | 24.85 unchanged |
| 42 | 39 / 16 / 10.13 / 1.772 | 14 / 7 / 9.12 / 15.336 | 29.35→30.63 | 24.38 unchanged |

Contact frames are not collision counts; strong >1.2g equivalent contact-force/mass; paint is centre beyond the body-margined ribbon. No contact in the first ten seconds in any of these runs. Strong frames and peak fall in all seeds, but the strict paint gate clearly fails, and the field delivered slower 0–100 in all three. No claim of actual launch improvement.

Seed 42 outlier: at green+44.417s (absolute sim tick 2785) #12 takes ~9.12g at s896.66, t−7.79m; #14 is close behind by 4.28m and about 1.87m transverse, ~110km/h vs #12 ~95.5km/h. #12 had nominal Scenario and BrakingHorizon pace, not the new guard. The body moves farther outside after that side/rear contact. RejoinSpeed takes the pedals/steer and remains near full lock while the car keeps drifting away along the shoulder: by absolute 3566 it is at s1060.87, t−21.259m (15.3358m beyond the body-margined white edge). This is a contact/recovery and route-geometry interaction, not a standalone brake-actuator timing failure. The same proof's first 3720 sim ticks have 106 clear-under-60 car-ticks with longest 70 and 21 slow-train ticks; stock's worst of 198 on that seed was already reached by tick 3243. The positive isolated proof is retained but **no candidate whole races, no package/shortcut/master/origin change**.
