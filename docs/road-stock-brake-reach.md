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
