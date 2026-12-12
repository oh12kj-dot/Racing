# Green-flag pass preparation

This behavior is enabled for the expanded GT3 spectator 5- and 8-lap
formats. The original line is not mandatory when a leader is slower: on
a clear green segment the driver can request an adjacent line in advance,
hold a bounded pace while moving laterally, then accelerate once the
vehicles' actual footprints are separated. It shares the ordinary
Planner, braking, avoidance and lane-priority machinery. No direct pose
control or change to yellow / pit behavior is made.

Admission checks relative stopping reserve, a reachable in-bounds
transition, and neighboring traffic along the transition and continuation.
The observed front gap is a moving, braking-aware gap, not a clear
100-metre stretch. A change in hazard/peer state can abort the request
before the boost; the existing smooth lateral path and safety laws remain
in charge. The heavy admission check uses a corridor cache and rate limit;
active safety checks are evaluated on each driver tick.

Controlled 240-Hz rolling comparison (Aoyama, real GT3 physics):
initial car-centre gap 38 m, ego 24 m/s, lead 20 m/s. The old driver did
not pass in 9 s (202.04 m). The new request began at 0.70 s, physical
lateral clearance at 3.15 s, sustained positive pedal at 3.417 s, and
pass at 6.917 s. Travel 272.11 m (+70.1 m), zero solver contact and zero
off-asphalt substeps. At this relatively tight observation-only case,
a pre-existing race queue with ~3 m bumper gap was not a valid safe
pullout. Do not interpret this test as a guaranteed pass in a dense field.

Hard-braking tests after the lane request at 1.20 and 2.60 s both caused
fallback, with no contact or off-asphalt substeps. With an additional
rear car in the conflict corridor the result is exactly stock. The
controlled fixture can be run with
`cargo test --release -p sim-core --test green_preparation_fixture`.
