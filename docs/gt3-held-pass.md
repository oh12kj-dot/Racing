# GT3: passing a rolling obstruction (R)

Baseline: desktop 9fe2690e, including K's off-road recovery. The stock
driver and this candidate use the same track, tyre/physics settings,
throttle and brake authority. The change is in green pass preparation,
which the GT3 desktop preset enables, not a replacement for ordinary
overtaking. No rank, grid side, car ID, track station or seed grants a pass.

## Reproduction and cause

On a long Aoyama straight, a slow, moving opponent can be a stable speed
constraint even when an adjacent path is empty. The normal following
controller matches the opponent's pace. Consequently the preparation
test that requires **closing** at >=0.65 m/s often never opens. The
stock green approach also requires a safe-speed cap of 8–29 m/s.
An attempt later in the regular engagement path may be suppressed by
avoidance. "Suppressed" describes the resulting state, not proof the
adjacent lane was free.

For instance, seed 3, two cars, 350 m station, 25 m/s, 19 m centres,
leader throttle limited to 10% starting at tick 90: at 3.0 s both cars
travel at about 32.1 m/s, 22 m apart. At 5.48 s stock enters pressure;
traffic safety then limits the follower. Stock never passes in 600 m.
R initiates preparation near 443 m (world position, not delayed
perception), reaches >2.6 m lateral separation near 505 m and clears
the opponent longitudinally by 5 m near 630 m.

## Decision

1. Preserve the existing early, closing-speed opportunity. Otherwise
   require a fresh, complete view, ordinary green conditions, no active
   avoidance-side request and no unfinished lateral path. Track one
   similarly paced, aligned leader continuously for >=1.25 s. Require
   a substantial deficit to the free reference, no brisk acceleration or
   sudden slowdown and no large closing speed. Losing a qualifying sample
   breaks continuity.
2. Test both sides against projected bodies. Reserve transition,
   passing and return distance before braking. Check the legal width of
   that corridor including the return every 5 m, the realised offset
   geometry and normal traffic gate at three speeds. A tail still in
   our own file can be excluded from that *admission* gate only if
   aligned, not rapidly closing and still >3 m clear bumper-to-bumper
   after snapshot age, reaction and lane-change time with 2 m/s²
   extra closing acceleration. A car already on the passing side
   remains a rival.
3. Start with the pace capped. Only after three observations of body
   separation plus margin may the preparation cap rise. It remains a
   cap, not a velocity command. The existing planner, traffic and
   overlap interlocks still apply. Sweep all peers, including the tail,
   every tick. Abort on a new conflict or a sharp slowdown before
   separation. If already alongside, preserve the side while yielding
   rather than deliberately merging into the other car. Bound the
   attempt and cool down before retrying.

This is not the rejected L/M/N approach to start merges and abort yields
(see [launch audit](gt3-launch-corridor.md)). In particular it does
not uncap an abort, disable a grid rule or grant speculative acceleration
before moving aside.

## Reproduce

Use the same example file in both builds. To get the baseline, copy
only the example into an unmodified 9fe2690e checkout. No DLL, media
assets or changes to the actual desktop installation are required.

~~~powershell
cargo build --release -j1 -p sim-core --example gt3_held_pass
$exe = "target/release/examples/gt3_held_pass.exe"
& $exe --controls  # fixed cases, both builds
& $exe             # speed x gap x throttle sweep, both builds
& $exe --check     # assertions on the candidate
& $exe 3 350 25 19 0.1 0 24  # a file of 24, not a race result
& $exe 3 350 25 19 0.1 0 3 closing
~~~

Set PASS_TRACE=1 for steering-plan decisions and RACING_PREP_TRACE=1
for admissions. The fixtures run balanced same-spec cars with full
physics, a rolling start without grid lanes, the GT3 preset, consumables,
venue walls and pass preparation on. Each run stops after the follower
travels 600 m or at 30 s. The pass station is the first sample where
the initial follower is >5 m ahead. The boxed_s proxy counts samples from tick
90 until 550 m with the initial opponent 0–30 m ahead, speed >8 m/s
below the **fixed** line speed profile, and the cars' lateral offsets
from the racing line at their own stations less than 2.6 m apart. This
is not lap time saved, or proof it was safe to pass. The older held_s
column is retained as a diagnostic only: it uses the controller's
gap-law reference (which includes explicit speed caps), regardless of
lateral separation.

## Paired evidence

* Four seeds (3, 8, 11, 42) and five layouts each: 2, 3, 4 in line
  and two cars with the front car offset ±0.75 m. At 25 m/s, 19 m
  centres and a 10% leader throttle cap, complete passes changed
  from 0/20 to 20/20. Mean boxed_s 17.55 → 3.71 s; candidate range
  3.47–5.75 s. The less comparable held_s changed from 17.55 to 2.86 s.
* A car beside the follower blocks preparation. With a faster car
  starting 48 m behind in the passing lane the follower waits; it
  initiates only once the other car is 29.38 m ahead. A lead brake
  command (85%, ticks 194–233) cancels the attempt; follower brake
  reaches 43.7% and the car later clears the opponent. An unimpeded
  three-car control gets no new preparation.
* In these 24 candidate cases, all-car positive last-solver-force samples
  at 60 Hz and follower solver samples >1 N at 240 Hz were zero;
  integrated follower car-contact impulse 0 N·s. Minimum projected
  follower body-edge margin 0.2325 m (0.2447 m for the 20 low-pace
  cases). This is a width projection, not a tyre or wall sensor.
* In the 27 two-car combinations of 25/40/55 m/s, 12/19/29 m gaps
  and 10/30/100% lead throttle, seven cases gained a complete pass.
  The nine unrestricted controls were unchanged. This is not zero
  baseline defects: e.g. 25 m/s, 12 m, 30% still has a centre beyond
  the line for 27 simulation ticks on both builds.
* In a 24-car controlled file (seeds 3 and 8), the first follower
  clears the slow car in both, previously neither. Only one car
  passes the obstruction within this window. This test is not an
  unconstrained 24-car race.

## Limits

* With a closely following **third** car at an initial 16 m/s and
  19 m centres, the same 10% lead limit still results in 21.33 s of
  holding. A moving car that coasts nearly to rest is also outside this
  speed-matched policy. Do not drop rear clearance to force a result.
* In the unmodified dry seed 8 race, the long-below-reference period
  for #18 behind #16 includes #19 alongside (22 s) and the front
  car accelerating away (24–32 s). Treating that entire period as
  a free opportunity would be wrong.
* In rain seed 42, #10 is at 14.87 m/s at 108 s, on release_yield
  despite a forward gap of 155.62 m. #12 is 1.59 m behind by centre
  and 2.11 m to the side; it is braking to avoid #10. A queue builds
  behind them. The CSV leadgap is a geometry proxy with a 2.2 m
  lateral filter; it does not identify the controller's perceived
  car. This is a two-way yield/side-space issue, not a lone slow car
  with an empty lane. Reconstruct both paths and edge room before
  changing it; earlier broad exemptions hurt later corners.

## Natural race gate

Sandboxed release build, drive_stage_check, desktop GT3 assets, 20 Hz
traces for all 24 cars. Baseline and candidate files matched byte for
byte (926,708,770 bytes across the seven paired traces); no rolling
admissions in this particular set. No change here to starts, passes,
contact, speed, off-track, pit or recovery traces. This is a regression
check, **not** evidence that general racing packs became faster.
All 24 drivers finished each run, with no stops in the five-lap
runs and one stop per car in the eight-lap runs.

| Laps | Surface | Seed | End (s) | Pass events | Trace SHA-256 prefix |
| ---: | --- | ---: | ---: | ---: | --- |
| 5 | dry | 3 | 466.35 | 14 | 93ae3a18c666625b |
| 5 | dry | 8 | 470.65 | 6 | 391bf686f677efc1 |
| 5 | dry | 11 | 460.25 | 11 | 020345d7f5cc978b |
| 5 | dry | 42 | 460.30 | 4 | dd15f8225cec7949 |
| 8 | dry | 1812594824 | 769.50 | 14 | 9c3590be613e69a2 |
| 8 | wet | 1812594824 | 872.30 | 8 | 0d3ad86494663953 |
| 8 | wet | 42 | 852.40 | 7 | 22d49b7cc2ee0208 |

To reproduce, run the same commands in the two worktrees with the same
asset files, then compare the CSV digests. Example:

~~~powershell
cargo run --release -p sim-session --example drive_stage_check -- 42 8 target/w42.csv assets - wet
Get-FileHash target/w42.csv -Algorithm SHA256
~~~

Library tests (sim-driver, sim-ffi, sim-session), wet_back_out and
green_preparation_fixture: 503 passed, 4 ignored. These do not count
the example's assertion run.
