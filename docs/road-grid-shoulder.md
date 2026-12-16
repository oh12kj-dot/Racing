# Choosing a shoulder on the mixed road grid

## Why a queue formed

ROAD SPORT starts the nine production families in reverse clean-lap pace order.
A quick car can legitimately catch the car from the other grid column before
either has settled onto the solo line. The former planner had only a yes/no
answer to the question "can I return?". Its only destination was offset zero.
Even if the shoulder was clear, it either converged onto the rival's tail or
stayed in the gridded lane waiting for the crossing to become free. Merely
holding both lanes longer moves the same conflict further down the straight.

## Decision and handover

* Leave the paired start and its existing release trigger intact. On a fresh,
  complete observation in a mixed road race, check for a rival actually covering
  the destination and losing ground. Reject a car alongside our door, an opening
  gap, a yawed rival and a gap we cannot realistically close. There is no
  branch by car, grid position, race seed or desired finishing order.
* Consider **only the shoulder we already occupy**, never a cross-grid dive.
  A blocked conventional release needs one identified blocker, enough space
  beside that blocker throughout the move, and independent clearance from all
  other cars. Check body widths, closing rates, lateral drift, traffic behind,
  and the supporting car beyond the lead. If a return would be pinched from both
  ends, do not cross an approaching car's path.
* Sample the actual gridded-lane easing and a plausible return, not just their
  endpoints. Screen body width plus yaw against the paint and speed against
  the available lateral grip. Preserve the original transition duration. A
  nonzero endpoint transfers to the ordinary offset planner with continuous
  position, slope and curvature; it is not a permanent second line.
* Keep existing braking and side-clearance limits. The legacy coast-only
  waiver does not apply to this new route. Before overlapping a second car,
  a narrowing verge can restrict closing speed using the usual following
  bound. No minimum speed, forced passing, rank compensation or collision
  suppression was added.
* Formula and GT3 are not reverse-pace production grids. Their other launch
  decisions remain in place. This is **not** a claim that either of those
  grids, or every road start, has stopped converging.

## Reproduce

Run `cargo test --release -p sim-driver --lib` and
`cargo test --release -p sim-session --test launch_shoulder --test aoyama_launch`.
The ROAD test uses the normal 24-car desktop preset, venue walls and no
overrides. It interpolates each crossing of the same track station; a
single frame at a fixed time would mix different sections of the circuit.

For the opening metrics, set `$assets` to the same deployed SimAssets directory
in both worktrees. Export each trace under a separate tag and compare it with
its matching log, for example:

```powershell
# Baseline and trial worktree respectively
cargo run --offline --locked --release -p sim-session --example drive_review -- stock R5 40493 45 3 $assets
cargo run --offline --locked --release -p sim-session --example drive_review -- trial R5 40493 45 3 $assets
py -3 tools/audit_road_shoulder.py $stockCsv target/exp/trial-R5-40493.csv
```

For completed 5-lap replays use separate tags, `1200 12` instead of `45 3`,
and [the existing rolling-queue audit](rolling-queue-release.md#reproduce-the-paired-screen).
Do not substitute a reduced field, a no-contact scenario or a shorter checkpoint.

## Paired native evidence

Aoyama Ring, 24 cars, dry R5 with venue walls, 60 Hz physics. Eleven paired
starts and eleven paired five-lap races. Control: `766c86da`; code staged on
`a7770c11` after the independent pit fix. The latter's R5 full CSVs for 42,
121621 and 1812594824 were byte-identical to the former's. No trial mixed in
GT3 launch or Formula recovery experiments.

* First 45 seconds, 20 Hz. Time alongside on the 380–995 m straight rose
  **102.20 → 126.55 pair-seconds**. A pair needs at least 0.30 s with
  longitudinal separation <4.55 m, lateral separation 2.2–7 m and both
  travelling above 40 km/h. The densest 1.5 m band at 25 m stations from
  500 to 700 m eased only **19.79 → 19.30** cars, at 600 m **20 → 19.73**.
  The line is still crowded; the change creates opportunities, not two
  permanently occupied lanes. Ticks with a contact fell 489 → 430; car-ticks
  above 50 kN stayed at 16 (maximum 147.44 kN on both). Seed 42 gained a
  short 46.45 kN contact around +38.45 s.
* A gain is a sampled longitudinal order reversal from >5 m behind for at
  least three 5 Hz samples to >5 m ahead for five, each within the surrounding
  three seconds, without reversing back in that window. At crossing require
  2.15–7 m lateral separation. Within ±1 s require both centres inside paint,
  >40 km/h, yaw error <0.39 rad, no pit state, no sampled contact or logged
  >50 kN impact. This is an observational screen, not proof of zero touches
  between samples. **104 → 127** such gains in the opening kilometre,
  **388 → 408** over all laps; separately **103 → 112** classified passes.
* Example, 40493: #13 draws even with #8 at +24.30 s / 519.5 m,
  166.7 vs 135.5 km/h and 2.91 m lateral separation. Two seconds later
  #13 is 23.54 m ahead instead of 13.26 m behind. It passes #11 at +27.20 s.
* Full races: **264/264** finished in both arms. Contact ticks 4678 → 3965,
  >50 kN episodes 86 → 77 (combine impacts ≤0.5 s apart), hard car-ticks
  192 → 182. Counting individual wheel contact positions at 20 Hz, any
  wheel beyond white 1812.3 → 1661.0 car-s, all four 19.0 → 7.0. Against
  the wider legal limits, any wheel 167.5 → 128.4, all four 3.5 → 0.7 car-s;
  the latter 0.7 was already present on 1812594824. Centre beyond white
  655.4 → 595.8 car-s. The wheel observer projects the wheel centre down
  one tyre radius along vehicle up, as in the test; these are not counts
  of sporting violations.

### Per-seed checks, stock → trial

The last four columns are seconds. After +45 s, at 5 Hz, sort non-pit cars
below 70 km/h with reference speed >110 by station; require at least three,
adjacent gaps ≤20 m and lateral gaps <2.5 m. “Any” counts time once even
when two groups coexist. “Max” can change membership; “fixed” retains the
same three cars (moving >5 km/h, yaw error <0.4 rad). “Approach” is any
exposure on lap one at 3000–3500 m. Neither screen alone diagnoses a fault.

| Seed | Opening gains | All gains | Classified | Hard episodes | Any | Max | Fixed | Approach |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 42 | 2→8 | 30→28 | 12→11 | 8→5 | 13.4→8.8 | 6.2→5.6 | 4.2→3.0 | 6.6→5.6 |
| 57631 | 9→11 | 31→41 | 9→11 | 11→5 | 8.6→12.6 | 6.0→4.4 | 2.8→3.2 | 2.6→4.2 |
| 88579 | 7→7 | 19→19 | 10→10 | 8→8 | 6.4→6.4 | 3.0→3.0 | 1.6→1.6 | 3.4→3.4 |
| 547197 | 2→4 | 18→35 | 11→11 | 12→10 | 14.6→6.2 | 4.2→4.8 | 2.2→3.2 | 5.8→5.6 |
| 40493 | 16→23 | 65→49 | 3→13 | 5→12 | 9.4→7.0 | 3.8→2.4 | 3.0→1.8 | 0.2→3.8 |
| 80020 | 13→16 | 37→49 | 9→6 | 12→8 | 7.4→1.6 | 4.4→0.4 | 3.4→0.4 | 1.8→0.4 |
| 73129 | 9→8 | 38→36 | 11→14 | 5→5 | 16.6→11.6 | 8.0→4.0 | 3.6→2.0 | 9.0→6.6 |
| 121621 | 12→16 | 40→41 | 9→7 | 4→3 | 6.6→7.2 | 2.8→4.6 | 2.6→3.4 | 3.8→4.6 |
| 1812594824 | 19→19 | 43→43 | 8→8 | 5→5 | 1.4→1.4 | 1.0→1.0 | 1.0→1.0 | 0.0→0.0 |
| 314159 | 7→7 | 23→23 | 7→7 | 8→8 | 3.2→3.2 | 0.8→0.8 | 0.8→0.8 | 0.8→0.8 |
| 271828 | 8→8 | 44→44 | 14→14 | 8→8 | 6.2→6.2 | 3.6→3.6 | 2.2→2.2 | 3.6→3.6 |

* Full exposure 93.8 → 72.2 s; longest changing group 8.0 → 5.6 s.
  The independent project screens also improve overall: Pack4 64.2 → 50.4 s,
  Line3 121.0 → 93.0 s, Band60 118.6 → 86.0 s. This does **not** fix the
  distinct braking compression around 3.2 km. First-lap approach exposure
  is mixed (37.6 → 38.6 s); across all laps there, 57.8 → 62.4 s.
  In 42 at +111 s, 13 cars are still below 70 in both runs, five on
  profile/pace and eight following or braking. No release-yield target.
* 40493 has more late hard contacts, starting at +101.73 s approaching
  that corner, despite more classified passes. 80020 and holdout 121621
  show **fewer** classified passes despite more sustained on-track gains.
  121621's peak increased from about 80 to 106 kN near +100 s / 3125 m.
  73129 loses one opening gain. These are paired stress cases, not a
  guarantee that every seed improves.
* Independently exercised the desktop DLL's session API on five R5 traces
  (42, 40493, 80020, 121621 and 1812594824): all 108,000 position, speed
  and pedal samples matched the 20 Hz observations to CSV precision.
  On F5, G5 and W5 seed 57631, 64,800 car-status and pedal rows were
  byte-identical to the unmodified a7770c11 desktop DLL. Removing the ROAD
  gate experimentally on five seeds per class changed no 600 m density
  average in those classes and no trajectory in dry G5. The stock other-class
  policies are retained; no claim is made about their long-run queues.
