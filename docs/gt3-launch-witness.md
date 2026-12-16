# GT3 standing-start audit: speed, traffic and the handoff

The objective is to spend existing grip earlier without creating a queue or
solving a problem for one grid position by changing its rank. These are
Aoyama standing starts, **not** measured times from a rolling GT3 race.
Results below are experimental; a faster launch is not a release verdict.

## Isolating the loss

* The GT3 controller begins at idle with the clutch 60% open and closes
  it as the longer-delay speed signal approaches 3 m/s. Its traction cap
  already accounts for peak torque. The existing powertrain does not keep
  a free-rev benefit by itself: a dry seed-42 pre-rev test gave 5.682 s
  versus 5.683 s baseline. Switching in reflected inertia with the old
  clutch made this **8.246 s**. Raising an accelerator cap is not a causal fix.
* In a separate prepared-engine experiment, W5/42 at +4.7 s, #11 saw
  #10 about 4.39 m away laterally, with almost no lateral drift. Forecasting
  the solo line instead of the committed parallel columns put #10 just
  2.32 m away inside a 2.34 m threshold; #11's target fell from about
  117 to 71 km/h. Projecting the held columns while both the forecast
  horizon and observation delay fit before handoff reduced this trial's
  worst wet start from 9.194 to 7.193 s. Retain actual lateral velocity,
  car extents and the ordinary brake limits. Prepared revs are **not** used
  in the two candidates below.
* With corrected columns and a 23%-open initial clutch on short feedback
  alone (4610c6d8), G5/3 crossed 100 quickly but #24 hit #22 at +7.217 s
  (118.76 kN). At +6.800 s #24 still had full throttle, 135.56 km/h and
  a 144.76 km/h safety ceiling. #22 was braking at 113.92 km/h, only
  7.59 m centre-to-centre ahead. A forecast that assumes the column
  keeps accelerating spends the gap before the next car's brake wave.

## Single-scope experiments

The isolated branch starts at a7770c11. 4e96fa82 changes the held-column
projection. 4610c6d8 changes initial take-up only. On top, 0103ad98
limits **positive** demand while still held in the paired grid. It requires a
fresh, complete view and simultaneous current and projected lateral overlap.
For a closing car it reserves 2 m and compares available bumper gap over
the reaction time plus 1 s against the observed closing speed. It cannot
raise a lower target or request an extra brake. It changes no timing, grip,
pit, release or mistake parameters. G5/3 #24's first target difference
was at +3.000 s; the first actual throttle reduction was +4.650 s while
travelling at 91.0 km/h. By +6.800 s #24 was at 129.40, #22 at 130.30
and the centres 10.48 m apart; there was no launch contact.

| 60 Hz paired run | n | 20 | 50 | 100 | p95 100 | last 100 | pre-100 brake car-s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Dry control | 144 | 2.105 | 3.413 | 5.692 | 6.639 | 7.464 | 7.67 |
| Dry 0103ad98 | 144 | 1.642 | 2.983 | 5.162 | 5.511 | 6.468 | 2.20 |
| Light rain control | 120 | 2.690 | 4.454 | 8.689 | 10.818 | 11.499 | 37.67 |
| Light rain 0103ad98 | 120 | 2.104 | 3.892 | 7.049 | 8.376 | 8.590 | 3.03 |

The 20/50/100 columns are field medians in seconds from green, including
reaction. Compare each car against itself, not the position at the end of
the run: 138/144 dry and 117/120 wet starts improved. The largest individual
losses were 0.713 s (G5/66231 #24) and 0.533 s (W5/88579 #5). Neither
arm made contact in those first 17 s. The archived 17 s control is 766c86da;
the 120 s checks below use fresh a7770c11 controls. The latter's pit and
wall changes are not launch changes. Do not use a launch table alone as
evidence of race quality.

## Holdouts, not just the standing start

* In G5/3 #2 did not brake in the baseline handoff but reached 66.9%
  StartYield at 343.5 m with the trial, despite an infinite ordinary cap.
  A check ending at 340 m misses the peak. An infinite ordinary cap by
  itself is **not** proof of a safe merge: the proposed path can also conflict.
* At +95.617 s in G8/66231 #16, returning from a failed attack and 0.80 m
  outside the paint, touched #17 (53.81 kN). At +100 s #16 was in free
  air yet held a 54 km/h EngagementAbort / release_yield target with
  path_in_motion. #17 was 2.56 m behind and 2.10 m to the side, treating
  #16 as a lead with a 42.18 km/h BrakingAvoidanceGap target. This is the
  moving-return feedback in engagement/release_pace.rs: without a certified
  rear-clearance proof the front car yields against a peer already braking
  for it. The speed reaches the 15 m/s yield floor. Do not suppress this
  by globally ignoring lateral conflicts or freezing driver mistakes.
* Separately, at +118.550 s #9 was in CornerMistake at 145.4 km/h and
  #11 was following at 165.0 when they touched at 199.09 kN. This event
  is not the earlier yield queue. In W8/42 at +85.550 s #14 caught #15
  at 53.0 vs 40.0 km/h while both had BrakingAvoidanceGap (129.44 kN).

At the common +120 s checkpoint, exact vehicle seconds below 60 km/h
with profile above 110 km/h outside pits after +45 s (`fastslow`) are
not queue durations. Compare them to the existing 5 Hz
`tools/audit_release_queue.py` fixed-triple line duration. The peak is from
the 60 Hz log even when the contact falls between exported samples.

| Race | fastslow (control → 0103ad98) | longest line3 (s) | peak contact (kN) |
| --- | ---: | ---: | ---: |
| G8/66231 | 0.7 → 40.0 | 0.0 → 6.0 | 61.92 → 199.09 |
| G8/44213 | 0.3 → 2.9 | 0.0 → 0.2 | 61.36 → 31.17 |
| W8/42 | 7.9 → 6.6 | 0.6 → 1.0 | 57.81 → 129.44 |

Full 0103ad98 replays finished 24/24 with exactly one legal lap 3–5 stop
per car in all three races. There were no spins or stationary incidents in
these runs. G8/66231, G8/44213 and W8/42 ended at +773.50, +770.08 and
+843.28 s with 11, 11 and 3 completed passes respectively. The first race
still had a six-second fixed queue (#24, #22, #23 starting +100.2 s).
Finishing every car is not enough to call the launch fix ready.

The smaller e528950b ablation keeps the same gate and forecast but retains
the original 60%-open clutch. On four matched 17 s grids (G5 and W5, seeds
3 and 42) dry median improved 5.669 → 5.513 s (40/48 cars) and wet
8.473 → 7.705 s (41/48). But G5/3 #2 still had 66.9% StartYield at 343.8 m.
In W5/42 the slowest start went from 9.010 to 10.559 s and #15 lost
2.027 s individually. At +6.2 s #11 held off the throttle against #9,
#13 braked against #11 at 91.37 vs 79.62 km/h separated by 9.22 m
centre-to-centre, and #15 braked against #13 at +6.87 s and again in
the +8.10–8.65 s window. Changing clutch take-up alone does not remove
the following and braking wave.

The smaller change reduced the first 120 s of G8/66231 to 0.4 fastslow
car-s and a 0.4 s fixed line. It **moved**, not solved, the regression:

* G8/44213: 30.5 fastslow car-s and a 5.4 s fixed line, #17/#14/#15 from
  +95.8 s. At +97 s #10 had no lead and a 54 km/h release_yield cap.
  #12, only 2.21 m behind and 2.01 m to its side, had a 42.16 km/h target
  against #10. The original opponent in the CSV (`opp=13`) was 162 m ahead
  and thus ineligible. The routine selects the closest eligible return-side
  peer, not necessarily that original opponent. Observed coordinates
  identify #12 as the nearest; exact future traces should record the selected
  peer ID and whether the rear-clearance proof failed on paint or separation.
* W8/42: 59.0 fastslow car-s and a 4.6 s fixed line. #9 spun at +98.12 s,
  touched #10 while rejoining at +102.067 s (145.30 kN), and a line of
  #12/#17/#16 followed from +107.4 s. The reason to reject is the repeated
  traffic amplification across the dry and wet checks, not a ban on spins.

e528950b passed the sim-driver library run (500 passed, 2 ignored) and
the production `aoyama_launch` test. The seed-42 F5 and R5 controls each
matched all 24,480 rows through 17 s at CSV precision. The isolated release
FFI also matched station, lateral position, throttle, brake, gear and RPM
for 43,200 seed-42 G5/W5 car samples through +15 s. These validate the
test harness, not the quality of the race. Neither variant is recommended
for release before the moving-return feedback and handoff are addressed.

## Reproduction

Use separate checkouts for each revision. In each, build
`cargo build --locked --release -p sim-session --example drive_review`.
Run the resulting binaries from the same output directory, supplying the
matching asset directory explicitly. For example, in PowerShell:

```powershell
$runs = 'G5-3 G5-42 G5-547197 W5-3 W5-42 W5-547197 G5-66231 G8-44213 G8-57631 W5-88579 W8-1812594824'.Split(' ')
# Set $before and $trial to the two executables and $assets to the assets path.
foreach ($run in $runs) {
  $mode,$seed = $run.Split('-')
  & $before old $mode $seed 17 1 $assets
  & $trial new $mode $seed 17 1 $assets
}
py tools/compare_grid_launch.py old new @runs --handover
# Use the a7770c11 control for the matched race audit.
foreach ($run in @('G8-66231','G8-44213','W8-42')) {
  $mode,$seed = $run.Split('-')
  & $before stock $mode $seed 135 12 $assets
  & $trial race $mode $seed 1120 12 $assets
  py tools/audit_release_queue.py "target/exp/stock-$run.csv" "target/exp/race-$run.csv" --until 120
}
```

The launch script rejects missing or reordered samples, downsampled CSVs,
different initial coordinates, duplicate runs and a missed 100 km/h
crossing. It linearly interpolates crossings from the recorded speed,
counts brake input above 10% from first movement (0.1 km/h) to 100,
and labels those samples with the planner restriction, not the final pedal
limiter or necessarily the closest car. The optional handover view reports
the 280–430 m interval **as far as was observed within 17 s**; check the
entered and cleared counts before comparing partial grids. Full races
must be examined separately.
