# GT3 runoff rollover: stop the powered roof-down crawl

This is distinct from the nose-first incident at the on-track pit divider.
The tyre solver, venue walls, launch calibration, racing-line controller, pit
procedure, and yellow-flag handling are not changed. The guard applies to the
existing expanded GT3 5/8-lap spectator presets with incident handling.

## Fault and causal checks

Full native G8/dry seed 66231, #13 (only with the **rejected**, opt-in slip trial
at 78c80543): the run at +131.32 s leaves the course without vehicle contact.
The outside-wall impact at about +132.2 s initiates a roll. The chassis up
vector's Y component changes from +0.999 at +132.0 s to -0.693 at +133.5 s and
-0.9989 at +150.0 s. This is an upside-down car, not a conventional spin or an
upright car trapped by its chosen line. At +150 it is 0.294 mm from the outside
wall, travelling 18.9 km/h in gear 1, steering -1.0 and applying 24.96%
throttle. Its four downward suspension probes still report grounding with
about 3.2--3.7 kN per wheel. The solver casts down from the mount and does not
check the tyre side of the chassis. The normal rejoin path does not know that
the car is on its roof, so the projected tyres remain powered and their
steering reverses relative to the track.

Read-only sample plus warmed-world A/B at exactly +150.000 s:
* Same wheel, body, control, traffic and surface state: with the wall the
  car keeps driving against it at nearly pi yaw; removing only barrier faces
  makes the same lock swing the inverted nose outward and cross the former
  wall. The wall constrains the bad motion but does not cause the inverted
  steering.
* Brake/open clutch arrests the car in roughly 1.33 s and 3.4 m without moving
  its pose directly. Returning control to the ordinary rejoin just restarts the
  wrong motion. A roughly four-second manual reverse trial on the model
  gained only ~0.6 m of lateral space and fell back into the same crawl;
  it is not a physical escape from a rollover. Nothing here attempts it.
* Without the slip trial, aa45073a G8/66231 does not roll #13. The equivalent
  failure is independently reachable on the *stock* controller/physics at
  s=1590 m, t=+17.5 m, yaw=+1.90 rad and speed 16 m/s, with the real venue
  wall and no control override. This is the closed-loop integration fixture;
  a 19 m/s variant momentarily inverts and then self-rights.

## Control and safety limits

A car already in off-track recovery must stay roof-down (up against the
**local road normal**, dot <= -0.80) for a continuous second with low angular
speed and no large vertical motion. Its conservatively expanded chassis
footprint has to be at least 5 m outside the paint, accounting for road width
ahead and behind and extra distance for any inward skid. A car on the racing
surface, a brief self-righting roll, an upright car beside a wall, and a pit
or flagged-stop command do not take this path.

Once confirmed, the driver removes drive, opens the clutch, centres the
steering and holds the ordinary brakes. Race control can retire it only after
another half second with actual three-dimensional speed and angular speed
below 0.12 m/s and 0.12 rad/s. Retirement uses the existing non-pit outcome
and keeps the stopped car in place; no custom withdrawal, relocation or
flag exemption. Loss of the proof before that point returns authority to the
ordinary path. The intervention produces no advantage for the disabled car
and leaves the spin and rollover themselves observable.

This does not implement a new roof-to-ground friction or crash-damage model.
It prevents the erroneous tyre-powered recovery; the suspension model's
representation of a resting overturned body is unchanged.

## Reproduce

From the workspace, with the bundled assets and no launch experiment enabled:

~~~powershell
cargo test --release -p sim-core --test overturned_runoff --test divider_recovery --test venue_wall_runtime -- --nocapture
cargo test --release -p sim-driver --lib
~~~

The diagnostic opt-in slip pair is a counterfactual fault reproducer only;
the release guard does not include or enable that trial. In that native pair,
all 34,812 rows before the +145.1 s command to #13 match at 0.1 s sampling.
Both original yaw events remain. The guard applies zero throttle from that
time; its last running sample is +146.8 s instead of the original wrong-way
run until roughly +292 s and later gravel-stuck retirement. There is no new
hard contact through +300 s.

The stock closed-loop witness powers on its roof for 1,010 of the first 1,200
steps and moves 105.65 m backwards. The guard keeps the preceding physical roll
unchanged, first brakes at +9.37 s, and requests retirement at +11.12 s;
net upstream travel is 29.69 m after 20 s. The brief rollover and the upright
wall-side dry/wet runs are identical with and without the guard. The existing
finite-divider and venue-wall tests still pass.

In the completed slip counterfactual, both versions have 23 finishers, one
retirement, 23 legal pit stops and no hard contacts. The longest stopped
streak falls from 43.8 s to 1.6 s; car-contact samples 776 to 388, peak contact
48.34 to 38.68 kN. Those secondary race metrics are specific to this trial,
not a claim that the rejected slip control is now qualified.

## Native application interface controls

Matched Windows ABI 3 runs from the default (no slip experiment) desktop
setup used the bundled barriers. Per-second race clock and all 24 native car
statuses matched: dry 5 laps/547197 finished with all 24 cars at +469 s;
wet 8 laps/57631 finished with all 24 cars at +848 s and all 24 visits served.
Dry 8 laps/66231 and wet 5 laps/42 also matched through +183 s with all
24 cars still running. The protected divider regression tests explicitly ran
with both safeguards armed, including the 70-case angle/station matrix; all
passed. Driver and physical verification totals: 526 passing tests across the
full sim-driver suite, rollover, divider, and static wall checks.

On the separate opt-in diagnostic DLL, #13 was still rolling 4.59 km/h at
+146 s; at +147 s the application status was a stationary, non-withdrawn
retirement (run state 1, DNF reason 3), at s=1593.72 m and t=+21.67 m.
Subsequent samples retain the same stopped position. This confirms that the
race-facing result is an ordinary retirement, not a disappearance or pit DQ.
