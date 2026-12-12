# Obstruction after the winner finishes

In a five-lap Aoyama replay generated during the pursuit experiments, car 12
stopped almost sideways at about 2.56 km. It had no effective lead car blocking
it, applied 50% throttle and no brake, and did not move for more than three
minutes. After the winner took the flag, the usual stalled-car retirement check
was disabled for the entire field. Following cars stopped behind the obstruction.

Continue recognizing genuine obstructions after the flag only in spectator GT3
incident mode. A candidate must be stationary, broadside, on the track, applying
power (not braking) and have no nearby car directly ahead. An unfinished car must
still exceed the unchanged ordinary stall timeout. The winner, waiting followers,
pit callers and any car already retired are not candidates. Do not reset a car's
pose, skip the existing 120 s marshal delay, or alter result timing.

The separate, **not shipped**, pursuit experiment produces the same obstruction
before and after the patch, with identical trajectories up to its retirement.
The patch retires only car 12 at 517.05 s and leaves the winner at 501.65 s. At
660 s the original has 22 of 23 unfinished cars effectively stopped; the
patched replay has all 22 still-active unfinished cars moving. This is
obstruction recovery only, not a claim of more overtaking. Stock racecraft
with the patch gives byte-identical full five-lap traces for 24 cars each
on seeds 1, 4, 1812594824 and 37. The Windows Shipping launcher passed with
24 actors and no starvation or non-finite values. State unit tests: 12/12.

Do not ship the pursuit variants on the strength of the added passes in the
calibration races: one raised true contact forces/events, and both of the
closest candidates produced a long queue on the independent seed 37.
