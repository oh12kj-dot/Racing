# Pit crew playback

The sim records when a car enters the pit box, becomes stationary and is allowed
to leave. The visual crew uses those same recorded frames. Pit art never writes
to simulation state and a paused/repeated seek renders the same work phase.

## Formula AX-26 tyre clearance

The removed and replacement wheels follow different paths. They clear the hub
along the axle before following the longitudinal path. The team keeps its knees
and boots outside the shoulder of the tyre; wrists grasp the upper tread rather
than following its center. The heavier, wider rear wheels have a distinct
cylinder and clearance from the live-lane line. Steering and suspension still
come from the recorded wheel positions.

The crew report includes the minimum sampled body-to-wheel clearance in
centimeters and a count of negative-clearance samples. The wheel model is
approximated by its outer cylinder and body parts by capsules; this is a
conservative pose check, not a full mesh collision test. Glove tips are allowed
to contact the tyre. The stop is still a fictional Formula service with a smaller
crew than a real F1 team.

Visual reference: [Formula 1 pit-stop anatomy](https://www.formula1.com/en/latest/article/anatomy-of-a-pit-stop-how-do-teams-service-their-cars-in-less-than-two.5p9LNdd8XJdvP4mRsXoGsB)
(Aston Martin rear jack/crouched tyre crew and Mercedes tyre crew). Reference
photos informed hand and boot positions; no photos were included in the app.
