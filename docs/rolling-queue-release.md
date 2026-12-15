# Rolling queues after abandoned overtakes

> **Release-only experiment, not the final combination.** For the additional
> aligned-braking fix, new matched results and remaining risks, see
> [combined qualification](rolling-queue-combined.md).

This is a longitudinal decision change, not a new racing line. The driver still
needs the normal geometry and traffic approvals to come back across the track.
The fix neither awards a pass nor imposes a minimum race speed.

## Reproduction before changing the policy

Stock: `c55a429e`, candidate code: `9680b518`, 24-car desktop presets,
Aoyama Ring, no overrides. The subsequent `6454354e` desktop presentation
update left `crates/` and `assets/` unchanged. Times below
are from the green, not the two seconds of simulation before it. Car numbers
are one-based, **not positions**.

* **GT3 dry 8/66231.** In a 60 Hz trace #21–24 were all below 70 km/h for 4,838
  successive samples (+278.700 to +359.317) despite a reference above 127 km/h.
  The first decision was earlier. #21 had abandoned an attack on #20. Its
  lateral path was still held. Its speed limit was based on a different car:
  #22, 3.1–11.1 m **behind**. #22 in turn braked in response to #21. #23
  and #24 were held in avoidance by very low pace relative to the line. The
  limited pace made that condition self-sustaining. There was no pit service,
  yellow or collision in this rolling group. Blue-flag handling eventually
  disturbed it. A later #21/#24 pit collision at +473 s is a **different**
  failure; use the +420 comparison to separate it from the rolling queue.
* **Road 5/73129.** #24 had abandoned an attack on #22. At a corner exit its
  nearest return-side neighbour was #19 behind; #16 was even farther back.
  The fixed speed difference rule in an intermediate prototype still vetoed
  progress at +124.40: #16 was 17.71 m behind, closing at 1.65 m/s, moving
  apart laterally at 3.09 m/s. After allowing for body lengths, 0.67 s of
  observation and response and acceleration uncertainty, the projected
  remaining longitudinal clearance was 11.53 m. The closer #19 also passed
  the swept-body test. The rule confused closing speed with imminent overlap.
* **Pit-lane false reference.** In an intermediate GT3 run a car in a pit box
  16 m off the racing car's line could still be the nearest return-side car by
  station. A drop to the 15 m/s yield minimum on track resulted. Removing
  the rear-feedback condition alone is not enough: this created a separate
  upstream cause of braking.

Peer identity and rejection predicates above came from diagnostic-only logging
of the delayed observation at the selection point. It did not override controls;
the matching standard trace was compared for parity. Stock CSV `opp` is the
original opponent, not necessarily that speed-reference car. The screen below
can reproduce the symptoms and decisions; it cannot infer an unexported peer or
a local yellow from speed alone.

## Policy

1. Preserve the dry clear-road special case for fully trailing, non-closing
   traffic, and the existing checked return. Replace the older course-name,
   elapsed-time and follower-count workaround with evidence about the cars.
2. Ignore a car **only for this speed calculation** when it is fully outside
   the driving corridor inside the separated pit speed zone. Include body
   extent, motion and acceleration allowance; keep both blends and any car
   approaching the usable track. All other traffic decisions still see it.
3. With complete fresh perception, when a held path or traffic vetoes the
   return, recognise speed low enough to trap following drivers. Include the
   rising speed profile on a corner exit. Require FreeAir, no forward threat,
   the same release and nearest peer for 0.20 s, and independent clearance of
   all other relevant neighbours. Keep the original opponent protected.
   While the car is still moving across lanes, retain the existing 30 m
   clear-road margin and keep the opening pack on its original policy.
   A path still in motion is not yet a rejected merge. For that case require
   the projected rear bumper gap to be no greater than the existing shortest
   Pressure headway (`2 m + 0.20 s × follower speed`) during confirmation.
   Opening a gap after proof does not by itself cancel an escape.
   The initial proof needs both a meaningful relative pace deficit **and**
   the braking distance to the existing yield floor to fit in the observation,
   confirmation and response distance at current speed. Use the lesser of
   available braking and the normal 4 m/s² look-ahead reference. This gate
   is only for *entry*: never re-apply the cap just for getting moving again.
4. At five samples through observation lag plus reaction, test the actual held
   planner trajectory, retaining its observed tracking error, against road
   bounds and projected vehicle extents. A faster approach from behind needs
   an extra reaction interval and half a car of additional longitudinal room.
   Use no credit for a gap expected to open. The same full-body and acceleration
   checks still apply. Loss of evidence revokes the proof immediately.
5. Never begin proof moving outward over the paint. If this happens **after**
   proof, while the swept bodies and usable road remain clear, pause the
   acceleration at current perceived speed rather than command another yield.
   Otherwise drop only the abandoned-pass speed cap. The planner,
   following law, avoidance, yellow, pit and physical controls retain their
   authority. No change to startup ownership, collision handling, ranks, classes,
   seeds, collision randomisation or corner mistakes.

## Why a broad uncap failed

* **GT3 wet 8/80873**: using only a fraction of reference pace incorrectly
  allowed #9 to lift the 117 km/h target to 175 km/h at +163.3 s. By +600 s
  this trial had five yaw excursions and a 366.65 kN peak, compared with
  none and a 55.48 kN peak over the entire stock run. This is not proof the
  one input change directly caused all later contacts; it **is** a failed
  matched trial.
* **Formula 8/44213**: using full available braking to recognise a slow queue
  still allowed #6 to free its speed at +166.8 s. The delayed observation
  showed about 24.6 m/s and over 13 m/s² available deceleration. In a later
  accordion at +220.5 s #24 hit #20 although both were constrained by #16.
  The trial reached 242.83 kN and 38 hard samples vs stock 80.91 kN and 8.
  A driver capable of emergency braking from racing speed is not evidence
  of a queue. Neither trial was accepted.
* **GT3 dry 5/547197**: a slow in-flight lane change alone allowed #11 to
  free its pace at +174.4 s while the nearest car was about 10 m behind by
  station. In the same trial a later genuine excursion by #8 was followed by
  an accordion of secondary impacts and a second rolling queue. Pack4 exposure
  grew from 1.8 to 14.8 s and hard samples from 16 to 28. Limiting the new
  target to the acceleration reachable within one response interval changed
  the target but did **not** change the physical outcome here: the existing
  torque and pedal limits already governed acceleration. Requiring actual
  rear pressure instead kept the stock inputs through this first event. The
  first sampled motion difference is now #16 at +184.0 s, with #17 about 6 m
  behind and the next car ahead 45 m away.

## Reproduce the paired screen

From each worktree, use the same toolchain, same packaged `SimAssets` directory
and separate tags. The runner writes `target/exp/TAG-MODE-SEED.csv` and the
matching `.log`. Example, with `$assets` pointing to the common `SimAssets`
directory and `$stockCsv` the absolute path of the baseline CSV:

```powershell
cargo run --offline --locked --release -p sim-session --example drive_review -- stock G8 66231 1200 12 $assets
# In the candidate worktree:
cargo run --offline --locked --release -p sim-session --example drive_review -- trial G8 66231 1200 12 $assets
py -3 tools/audit_release_queue.py $stockCsv target/exp/trial-G8-66231.csv --until 420
py -3 tools/audit_release_queue.py $stockCsv target/exp/trial-G8-66231.csv
cargo test --offline --locked --release -p sim-driver --lib
cargo run --offline --locked --release -p sim-core --example gt3_held_pass -- --check
```

Use the same steps with R5 (road), G5/G8 (dry GT3), W5/W8 (light rain on wets)
and F5/F8 (Formula). `--until` is an exact common log checkpoint; omit for the
whole run. The CSV is decimated at a fixed 12 simulation ticks (5 Hz). The
tool rejects mismatched scenarios, missing log trailers and cadence gaps.

* **Pack4**: same four moving non-pit cars, 5 < speed < 70 km/h, line profile
  ≥110 km/h, |heading error| <0.40 rad, consecutive station gaps ≤21 m. Includes
  parallel shelves, not just single file. **Line3**: same ordered three with
  speeds up to 75 km/h and nearest same-lane gaps 0.5–20 m, lateral separation
  <1.75 m. Both start screening at 45 s. Durations count occupied samples,
  not the difference of first and last timestamps. `any` counts elapsed
  exposure with any group of that type, avoiding simultaneous double counts.
* **Band60**: a second same-lane measure closer to the reported symptom.
  Use the same geometry and profile check as Line3 but require all three
  cars in [40, 80) km/h, and at least one in [60, 70) km/h.
* **Clear yield**: car-seconds in the Line3 speed regime below 75 km/h,
  FreeAir + EngagementAbort + release_yield, no active non-pit car within
  30 m forward. This is a symptom screen, not permission to pass. `slowlead`
  and `fastslow` are broader car-second screens from the full runner, including
  incidents and stops: `slowlead` is speed <70 km/h on profile >110 with a
  non-pit car 0.5–20 m ahead and under 2.5 m across (10 Hz); `fastslow` is
  speed <60 on profile >110, with or without a lead (60 Hz). Lap 2 median
  is the first flying lap at 5 Hz.
* **Contact ticks** are 60 Hz ticks with any car contact; **hard** counts
  car-samples over 50 kN, not distinct crashes. **Peak** is kN. **Spin**
  counts excursions beyond 1.3 rad of heading error outside pit service,
  rearmed below 0.5 rad; not necessarily full rotations. No zero-spin target.
  For an eight-lap run, **window** counts cars with exactly one stop that
  entered during laps 3–5. A 1,200 s timeout is not a finish.

## Primary witness before the separate pit incident

At +420 s in GT3 dry 8/66231 the longest Pack4 changed from **80.6 to
2.8 s**, Line3 from **29.6 to 1.4 s**. Any Pack4 exposure fell from 81.4
to 3.6 s, any Line3 from 75.0 to 1.8 s. Clear yield fell from 85.2 to 7.2
car-s, slow lead from 183.1 to 14.7 car-s, and fastslow from 327.6 to 17.1
car-s. Both runs had 313 contact ticks, no hard samples, a 49.06 kN peak,
zero excursions and a lap-2 median of 86.9 s. Completed stops by this point
were 16 and 17 respectively. The primary change at +281.0 s was #21 gaining
speed on its existing path, not a forced lane change or artificial pass.

## Full-race paired screen

Stock → trial; one number means unchanged. The end time is the last car's
finish or the time limit, not the winner's time. All queue lengths below
use the 5 Hz export. Active cars still running at a timeout are not DNFs.

| Case | Pack4 s | Line3 s | Any 4 s | Any line s | Clear yield car-s | Slow lead car-s | Passes |
|---|---:|---:|---:|---:|---:|---:|---:|
| G8-66231 | 80.6 → 2.8 | 29.6 → 1.4 | 85.4 → 3.6 | 82.0 → 1.8 | 86.6 → 7.2 | 6096.5 → 15.6 | 2 → 4 |
| R5-73129 | 3.8 → 2.4 | 5.0 → 3.0 | 9.8 → 9.2 | 16.4 → 15.4 | 7.4 → 1.6 | 103.7 → 105.8 | 11 |
| R5-57631 | 2.4 → 1.4 | 2.8 → 2.0 | 10.0 → 8.2 | 14.2 → 12.8 | 9.6 → 6.2 | 75.8 → 70.8 | 7 |
| R5-40493 | 3.8 → 1.2 | 2.8 → 1.6 | 10.8 → 4.8 | 14.6 → 9.2 | 8.2 → 4.2 | 91.1 → 69.8 | 7 → 6 |
| R5-88579 | 0.8 | 1.0 | 2.4 | 8.6 | 0.0 | 62.5 | 15 |
| G5-42 | 1.2 | 1.4 | 3.2 | 3.4 | 6.6 | 34.5 | 4 |
| G5-547197 | 0.8 → 0.4 | 1.2 | 1.8 → 1.4 | 1.8 | 9.4 | 36.5 → 35.7 | 7 → 9 |
| W5-42 | 0.2 | 1.0 | 0.2 | 3.0 | 1.6 | 22.0 | 6 |
| W5-547197 | 3.8 | 2.8 | 6.8 | 6.8 | 0.6 | 54.9 | 7 |
| W8-80873 | 0.0 | 0.0 | 0.0 | 0.0 | 4.2 → 3.0 | 15.4 → 17.7 | 3 |
| W8-42 | 0.2 | 1.0 | 0.2 | 3.0 | 0.6 | 23.5 | 7 |
| G8-44213 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 5.2 | 11 |
| F8-44213 | 0.2 | 1.0 | 0.2 | 1.6 | 8.4 → 8.2 | 18.6 → 18.5 | 4 |
| F5-42 | 0.2 | 1.0 | 0.2 | 2.4 | 0.0 | 20.9 | 0 |
| F5-547197 | 0.0 | 0.6 | 0.0 | 1.0 | 0.0 | 14.7 | 2 |

| Case | Finish/DNF | Spin | Contact ticks | Hard | Peak kN | Lap 2 s | End s |
|---|---:|---:|---:|---:|---:|---:|---:|
| G8-66231 | 0/21 → 24/0 | 0 | 4689 → 354 | 28 → 0 | 421.77 → 49.06 | 86.9 | 1200.00 → 779.73 |
| R5-73129 | 24/0 | 0 | 385 → 290 | 28 → 22 | 131.10 → 102.52 | 116.6 → 116.9 | 616.23 → 611.65 |
| R5-57631 | 24/0 | 0 | 412 → 425 | 20 → 22 | 137.91 | 116.7 | 623.12 → 622.25 |
| R5-40493 | 24/0 | 0 | 464 → 466 | 24 → 22 | 112.39 | 116.5 | 621.93 → 622.45 |
| R5-88579 | 24/0 | 0 | 328 | 30 | 150.50 | 116.8 | 611.63 |
| G5-42 | 24/0 | 0 | 374 | 0 | 40.10 | 85.9 | 460.30 |
| G5-547197 | 24/0 | 2 | 453 → 429 | 16 | 167.13 | 87.8 | 468.12 → 468.92 |
| W5-42 | 24/0 | 0 | 235 | 10 | 124.14 | 96.0 | 508.55 |
| W5-547197 | 22/2 | 6 | 491 | 44 | 197.14 | 97.0 | 537.00 |
| W8-80873 | 24/0 | 0 | 326 → 321 | 2 → 4 | 55.48 → 59.40 | 98.5 | 850.72 → 853.77 |
| W8-42 | 24/0 | 0 | 153 | 8 | 124.14 | 96.0 | 848.05 |
| G8-44213 | 24/0 | 0 | 439 | 14 | 110.69 | 86.0 | 781.65 |
| F8-44213 | 24/0 | 0 | 151 → 148 | 8 | 80.91 | 71.3 | 648.10 → 647.98 |
| F5-42 | 24/0 | 0 | 44 | 18 | 137.31 | 71.0 | 377.73 |
| F5-547197 | 24/0 | 0 | 51 | 14 | 308.34 | 70.6 | 379.22 |

The complete sampled CSVs were byte-identical for R5-88579, G5-42, W5-42, W5-547197, W8-42, G8-44213, F5-42, F5-547197.

## Scope of the result

* All five eight-lap candidate races have 24 finishers, all with one stop
  entered on laps 3–5. The GT3 8/66231 candidate gets to the chequered flag
  but does **not** repair the original pit collision. The race order diverged;
  #21's entry moved from lap 4 to lap 5. Exclude this run when comparing
  aggregate full-race safety and pace because the baseline timed out.
* In the other 14 primary races, total Pack4 exposure fell from 45.6 to 36.8 s
  and total Line3 from 76.8 to 69.0 s. Contact ticks were 4,306 → 4,194,
  hard samples 236 → 232, heading excursions 8 → 8, recorded passes 91 → 92.
  These are sensitivity checks on a fixed suite, not a frequency estimate for
  the game. The clock still runs during legitimate low-speed recoveries.
* In the four Road races, Band60 exposure changed from 49.6 to 41.2 s.
  Individual results (any / longest, in seconds): 73129 13.4 / 2.0 →
  10.8 / 1.4; 57631 13.0 / 2.4 → 12.4 / 2.4; 40493 14.0 / 3.8 →
  8.8 / 1.6; 88579 9.2 / 1.0 unchanged. The longest episode is **not**
  a statement that another one cannot occur.
* Not every metric improves in every race. In 73129 the broad slow-lead
  metric rose 2.1 car-s. In 57631 #17 and #20 already touched around
  +532.8 s in stock; the trial crossed the hard threshold (58.41 kN).
  In wet 8/80873 #10/#15 made an extra 59.40 kN contact at +626.317 s.
  The GT3 dry 5/547197 #11/#17 impact following #8's excursion rose
  from 91.25 to 128.84 kN; total hard samples and maximum force in that
  run did not change. All four pairs with hard contact in stock remained
  the four pairs in the final run. Wet 5/547197 still had two retirements.
  Neither honest mistakes nor actual avoidance of a blocked road are counted
  as controller bugs merely because they slow traffic.
