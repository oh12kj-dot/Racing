# Desktop GT3: driving loop audit and change gates (2026-12-13)

## What was actually exercised

Reproduction target: the Windows expanded GT3 session at 8757b70c. Native
simulation, not recorded video. Use the same Aoyama track, vehicle, pit and
venue inputs as the desktop package, including the barrier strips. Use stock
environment settings and the same seeds for both arms. No position, car,
station or random-seed exceptions in the recovery policy.

1. **Preset → world.** sim-ffi's app setup uses
   `Pb2Config::app_gt3(true, laps)`, not the generic app or bare pb2 settings.
   This enables the seeded 24-car field, five profiles, lane starts, incidents
   and the GT3-specific sustained tow look (3). Session wiring enables the
   green-preparation feature for 5/8 by default and quick tyre service for
   the 8-lap pit window. No 5-lap stop; one 8-lap stop on laps 3–5.
   Dry and LightRainWithWets are separate starting conditions. The previous
   stage diagnostic used Legacy pit calls and emitted only three line profiles;
   a separate wet check did not use the same traffic/pit settings. Diagnostics
   now use the desktop preset, with the race format defined in one place.
2. **Observe.** World ticks produce relative traffic snapshots. Driver::update
   delays/noises the self and traffic views, dead-reckons missing observations
   for a bounded time, then limits speed. Stabilisation separately retains
   short-delay signed forward speed. Preview speed is clipped at zero, so it
   cannot by itself measure the speed of backwards travel. A stale/held
   traffic view is not a clearance to move backwards.
3. **Predict.** Interaction compares the lead vehicle's near route as well as
   the projected meeting point. A braking opponent can remain in the lane
   through a bend. Preserve this safeguard and distinguish an adjacent path.
   The optional lateral-closing test in start_yield is **not** active in the
   current call (crossing=None). The separate parallel-launch predicate is
   active in a limited station interval. Do not infer activation from names.
4. **Decide.** The decision mode, engagement phase, lane/offset path owner
   and longitudinal limits are different things. Pressure is based on
   held-up evidence, manoeuvres on commitment, lane room and actual advantage.
   Eye avoidance, yellow/stopped cars, blue flags, pit procedure and return
   gates make different space claims. A FreeAir label does not imply a
   free speed target. The diagnostic lead is the nearest centre ahead inside
   a 2.2 m lateral strip, not necessarily the car selected by start_yield.
5. **Command.** Planner chooses the lowest applicable target; the controller,
   pedal rates, traction and anti-lock functions turn that into an actual
   command. Rejoin overrides, bay steering, pit limiter and box hold follow.
   Verify the actual pedal and motion; a cap alone is not a brake event.
   Wall dynamics and car contacts are separate; vehicle contact force is not
   a wall-contact counter. Session pass records, not position swaps at pit
   stops or the finish, count race passes.

## Matched baseline

|Laps / weather / seed|Seconds at stop|Crossed|One stop|Passes|P1–P2 at 21 s (m)|Slow car·s|Contact car·s|
|---|---:|---:|---:|---:|---:|---:|---:|
|5 dry 3|466.35|24|0|14|24.63|0.55|15.40|
|5 dry 8|470.65|24|0|6|64.89|7.45|6.10|
|5 dry 11|460.25|24|0|11|65.41|0.00|2.30|
|5 dry 42|460.30|24|0|4|66.97|0.00|13.75|
|8 dry 1812594824|769.50|24|24|14|65.89|0.00|8.60|
|8 wet 1812594824|1020.05 (timeout)|23|24|8|55.10|211.35|8.85|

Crossing the grid is not a racing lap. The finish criterion here is
lap counter > scheduled laps. All stop observations were on laps 3–5;
zero retirements in these six runs. Active, non-pit, pre-finish samples only:
slow = absolute forward speed <2 m/s after 15 s; contact = positive sampled
vehicle-contact force (one sample per affected car, **not** unique crashes).
Telemetry is sampled every third 60 Hz simulation tick. Neither a low contact
count nor a tight leader gap alone is a release criterion.

## Ranked decisions

### 1. Off-track immobilisation — independently reproducible

In the wet 8-lap trace the car displayed as #9 (index 8) reaches the
s≈3360 m area after completing its stop. At 818 s it points outward
(yaw 1.55 rad), t=9.92 m; at 829 s the return gate is no longer holding
it, yet the car is still pointing into the barrier. At 1020.05 s:
s=3362.09, t=10.1348 m, yaw 1.67 rad, v≈0.003 m/s. Running,
Recovering, RejoinSpeed target 10 m/s, no car directly ahead. Not a pit
miss or a queue. Reproduced with venue walls and one wet Ridge at the
terminal pose. The old forward-only steering law cannot create the missing
turning space. Ordinary gravel crawl and the race-control retirement path
are different mechanisms, not the fix for this case.

A single reverse attempt was not sufficient in the full field. At 829.55 s
the first command differed from stock; the car physically backed out to
832.65 s, turned, stalled again and still timed out at 1020.05 s with
23/24 across. A change successful only in a frozen terminal pose is not
an acceptable result.

The candidate uses the existing displacement history (under 2 m net
movement over a 10–11 s window), a fresh traffic view, the ordinary return
gate and short-delay signed motion. Require low forward and yaw rates,
nose pointing outward, a whole body outside limits, non-gravel surface,
over 1 m additional projected clearance from the white line and no sensed
car within 20 m plus 2.5 s closing travel. A pit command or retirement
excludes initiation. Reverse in one steering direction for up to 4 s,
reserving 0.32 m, reaction distance and braking distance at 4 m/s².
Brake for 24 ticks before first gear. No further attempt on loss of space
or an incomplete view during the reversing leg. At most one additional
leg after another stop, at least 8 s between starts, all the same guards,
and a measured reduction of at least 0.25 rad in same-sign heading error.
No teleport, changed grip, classification change, throttle boost or DNF.

The frozen-pose test checks each 60 Hz tick. Two legs; peak reverse
0.581 m/s and minimum projected clearance 0.257 m outside the white line;
returns under power and travels more than 138 m beyond the obstacle by
40 s. The unit regression checks an on-track spin, too little edge room,
a car facing inward, stale traffic, a fast approaching car, a newly occupied
path and no-progress timeout. In the summary, a reverse leg is contiguous
negative **commanded gear**, including the braking hold. Margin is the
body box projected in the local tangent frame, not a mesh-distance
measurement. The 20 Hz full-race samples are not a proof of clearance for
arbitrary tracks, barriers, delays or tyre conditions.

### Full-race release gate

| Case | Candidate | Compared with stock |
|---|---|---|
| Dry 5 seed 8 | 24/24 at 470.65 s, 6 passes, no stop or reverse | Every shared 20 Hz field identical through finish |
| Dry 8 seed 1812594824 | 24/24 at 769.50 s, 14 passes, 24 single stops, no reverse | Every shared 20 Hz field identical through finish |
| Wet 8 seed 1812594824 | 24/24 at 872.30 s, no retirements, 24 single stops in window | 23/24 at 1020.05 s timeout before; 8 passes, 8.85 contact car·s, 32 deep excursions and 2 heading-loss events unchanged |

In the wet race all shared fields match until 829.55 s, when index 8
first selects reverse. The only other reverse start in all three races
is the same car at 837.55 s. Peak backward speed 0.581 m/s, minimum
projected clearance 0.265 m, zero sampled vehicle contacts during
reverse and zero powered reverse samples with the return gate blocked.
At 852 s the car was in FreeAir at 10.90 m/s, at 857 s it reached 29.51 m/s,
then completed the last lap in 139.33 s. Aggregate slow exposure fell
from 211.35 to 34.10 car·s. This is physical motion and an actual crossing,
not a claim of 148 seconds gained: the stock run was censored by a timeout.
It does not fix the original spin, guarantee a safe escape from all walls,
or shorten normal race gaps. No race-result, grid, tyre or steering-physics
changes. Release tests: driver 470, session 11, FFI 17, physical regression
1 passed; four existing ignored cases not counted.

### 2. Paired release and actual merge — not solved by dropping a brake cap

Dry seed 8: indices 0 and 1 both briefly brake under BrakingHorizon
around 155 m (8.45 s and 8.35 s respectively). The conspicuous difference comes later. At 12.10 s,
s=300.06 m, index 1 is in FreeAir at 44.39 m/s with reference 51.43;
StartYield reduces target to 31.42. At 12.80 s the two centres are
still about 5.17 m apart laterally, with the leader pulling away. At
13.00 s the observed brake is 0.666; by 13.30 s speed is 37.10 m/s.
The parallel exemption requires an isolated pair between s=280–345,
a bumper gap ≤2.4 m and speed difference ≤3 m/s. The default yield
assumes crossing toward the reference line, not the opponent's committed
path. The target also subtracts a full-length-inclusive reach from a gap
already measured between bumpers. This is a conservative policy, not proof
that reducing a constant is safe.

**Rejected, not in the driving code:**

- A broad coast allowance for a lateral separation with an opening lead
  reduced the early pulse but on seeds 3, 8, 11 combined, passes went
  31→20, slow car·s 8.00→71.45 and contact car·s 23.80→40.75.
- Using a 0.4 s bumper gap alone gave 22 passes and 45.20 contact car·s
  across the same three. Extra acceleration, a deceleration/freshness
  guard, and a pressure/third-car guard had new braking or congestion
  in partial runs; those are not complete race comparisons.
- A more selective speed floor tightened the front gap to about 24–25 m
  at 21 s in tests, but in seed 11 brake commands for index 6 diverged
  at 13.90 s and index 7 at 14.30 s. Index 6 and 7 then made contact at
  27.55 s near s=967/964 m with StartMerge versus Offset. No stock
  contact that early. Evidence of downstream coupling, not proof of a
  single direct collision cause. Do not release a leader-pair fix that
  only transfers the problem to the next rows.

**Next:** compare both committed lateral paths and braking envelopes over
the same horizon, including trailing and third cars, before changing speed
or handing a lane to StartMerge. Carry a consistent right-of-way decision
through the hand-off. Keep hard braking, genuine crossings and occupancy
binding. Log the binding neighbour ID and predicted minimum body gap; test
the open pair, closing pair, third car, lane hand-off and first 40 s of
each row before rerunning complete dry and wet races.

### 3. Trains, ordinary overtakes and recovery at corner exits

No universal stopped queue was reproduced in these dry races. There are
long accumulated periods following the same opponent. In seed 8, index 2
spent 73.1 s in Following with index 1 the nearest current-strip lead
within 25 m (aggregate, not necessarily continuous). Pressure frequently
reports no_dive_or_tow_straight, commit_gap and path_in_motion. These are
not automatically missed passes. 647 of 680 sampled Recovering states in
seed 8 are at s=1900–1999 m; all 233 in seed 11 are there. Inspect
attack return, edge margin and steering history there, not an artificial
minimum speed. Log contiguous held-up intervals, available body-sized
corridors and whether each remains open through braking. Retain the
held-up→pressure→commit, anomalous opponent abort and yellow-zone tests.
A single path request must not bounce between avoidance and a return while
the car is still alongside; validate this hypothesis with ownership and
steering reversals before changing the state machine.

### 4. Pit traffic, wet load and observability

The two 8-lap stops/finish traces above do not establish safe pit exit in
every field. Keep tyre choice, gate, pit call and fast-lane release separate
from open-road behaviour. Extend coverage to other seeded wet fields,
rejoins with several passing cars and low-grip running near s=3300–3400 m.
Use per-tick event records for contact onset and steering lock where the
20 Hz summary is insufficient. These are follow-up checks, not assertions
that the current pit strategy or wet pace is wrong.

## Reproduce

Use a release build. Capture stderr next to each CSV as UTF-8 (PowerShell
7 or a subprocess with file redirection). Run the same command on the
baseline policy with the corrected diagnostic (3c3aeaa2) and candidate.
Pass the package's SimAssets directory instead of assets if external files
differ from the repository. No environment override of the race settings.

```powershell
cargo build --release -j2 -p sim-session --example drive_stage_check
$exe = "target/release/examples/drive_stage_check.exe"
foreach ($seed in 3,8,11,42) {
    & $exe $seed 5 "target/d$seed.csv" assets - dry 2> "target/d$seed.txt"
}
foreach ($weather in "dry","wet") {
    & $exe 1812594824 8 "target/$weather.csv" assets - $weather 2> "target/$weather.txt"
}
python tools/summarize_drive_stage.py 5 target/d3.csv target/d8.csv target/d11.csv target/d42.csv
python tools/summarize_drive_stage.py 8 target/dry.csv target/wet.csv
cargo test --release -j2 -p sim-driver -p sim-ffi -p sim-session --lib --test wet_back_out
```
