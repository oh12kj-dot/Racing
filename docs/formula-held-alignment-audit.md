# Formula: stop braking for a slower rear car during a held correction

Release candidate **0de4dbda95893f8b623e49828753c4b617a1c7cc**, parent **61e1e63c**. This note is a test
record, not part of the shipped runtime. The branch adds no weather, vehicle, ranking, seed, corner or
lap-specific shortcut. Prepared Formula grids opt into the behaviour; no change to start, pit, tyre
model, or general braking rules.

## What goes wrong

On lap 1, after backing out of a pass, a small correction to an attack offset can take 75–81 metres of
path to settle (e.g. F8/57631 #10, #23). The merge planner correctly withholds a lane change during that
interval. A separate pace rule then treats a slower *following* car on the return side as a brake
reference even though the ordinary safety constraint is infinite. The follower is in turn braking for
us. Example #10 at about +70.45 s near s=3389 had #13 approximately 10.92 m behind, at 51.8 km/h. The
pace rule takes max(15 m/s, peer forward speed minus 1 m/s), causing a prolonged 54 km/h target. The old
early-field exception barred the settled-path proof even when the remaining movement was purely an
alignment.

## What the change permits

The remedy is forward progress on the already occupied line, not permission to merge, force an overtake,
or accelerate to an imposed speed.

- Require an owned, fresh and complete FreeAir decision, a floor-level feedback/congestion signature,
  non-overlapping rear body gap of at least 2 m and uninterrupted proof for the same rear peer for 0.20
  s. The existing checks include all relevant return-side cars, projected motion and reaction delay,
  front gap and closing rate, and ordinary side-threat exclusion.
- Admit only a correction smaller than or equal to half a car width, not a new lateral move. Sample the
  unclipped path through its endpoint and a further 5 m at intervals no greater than 1 m. Reserve the
  larger of actual and predicted body half-spans, observed tracking error and 0.30 m. Keep the checked
  endpoint rather than resurrecting a superseded attack path after a side adjustment. A changed peer or
  hazard revokes evidence; re-confirmation on the same return may hold speed, not grant fresh
  acceleration.
- During the held manoeuvre and the checked return, account for achievable steering response, measured
  sideslip, yaw, predicted drift and the feed-forward tangent. Neighbour room takes priority. Normal
  traffic protection and checked return are unchanged. No new brake ceiling, forced minimum speed or
  acceleration override.

See also [the earlier floor recurrence](formula-return-floor.md). Those examples used delayed driver
frames; measured positions in the timing tables below are world or CSV samples unless specifically
marked as controller state. The original wider proof was rejected because a locally faster exit merely
moved the queue to the outer edge.

## Race results

Identical race setups, 24 cars, Aoyama desktop assets, 60 Hz simulation and 5 Hz diagnostic samples;
1,200 s timeout, run to the actual flag. F5/547197 and six F8 grids. Fast-sector slow exposure =
vehicle-seconds below 60 km/h on a local solo profile above 110 km/h after +45 s, outside pit. Hard
episodes count recorded >50 kN car-samples grouped temporally within 0.5 s of each episode start, not a
claim of unique real-world crashes.

| Mode/seed | Fast-sector slow s, before → after | Hard episodes | Peak kN | Passes |
| --- | ---: | ---: | ---: | ---: |
| F5/547197 | 33.8 → 10.0 | 1 → 1 | 57.97 → 57.97 | 5 → 4 |
| F8/42 | 5.2 → 6.0 | 0 → 1 | 44.25 → 61.89 | 2 → 4 |
| F8/57631 | 5.7 → 1.8 | 3 → 2 | 114.49 → 110.71 | 4 → 3 |
| F8/44213 | 3.9 unchanged | 1 | 65.45 | 6 |
| F8/66231 | 46.6 unchanged | 3 | 130.90 | 4 |
| F8/88579 | 24.6 unchanged | 1 | 74.18 | 3 |
| F8/121621 | 1.0 unchanged | 1 | 77.82 | 4 |

Total fast-sector slow exposure: **120.8 → 93.9 vehicle-s**. Slow following (<70 km/h on the same
high-profile sectors, live car between 0.5 and 20 m ahead within a 2.5 m lateral difference, sampled at
10 Hz): 142.4 → 120.4 vehicle-s. Any vehicle-contact ticks: 806 → 591. Sum of reported car-contact
forces over time: 150.40 → 133.43 kN·s. Above-threshold car samples: **24 → 26**, grouped episodes 10 →
10. Passes: 28 → 28. Off-paint centre time **210.51 → 217.59 vehicle-s**, including lap 8 and all other
driving, not just the alignment. No artificial spin removal. Both builds finish 168/168 starters with no
invalid samples or DNFs, 144/144 pit visits in laps 3–5 of the six F8 races and no F5 stops.

A narrower first-lap test asks whether the *same group* travels at ≤70 km/h within 50 m, while the first
named car's view reports release_yield, path_in_motion, no safety lead, and target ≤55 km/h. Longest
uninterrupted durations at 5 Hz during the first transit of s=3350–3550 (except the last group:
s=3650–3850). Times in parentheses are the broader low-speed group with **no** controller filter. These
are diagnostic witnesses, not runtime eligibility rules.

| Mode/seed and cars | Floor-linked train seconds | Any slow group seconds |
| --- | ---: | ---: |
| F8/42 #14,15,16,17,19 | 3.0 → 2.2 | 3.2 → 3.0 |
| F8/57631 #10,12,13,14,15 | 2.4 → 1.4 | 3.4 → 3.0 |
| F8/57631 #23,24 | 2.6 → 1.6 | 3.6 → 3.0 |
| F5/547197 #14–18 | 0.8 → 0.4 | 3.2 → 3.2 |
| F5/547197 #20–24 | 4.2 → 0.0 | 5.4 → 0.0 |

The clear-road yield diagnostic (tools/audit_release_queue.py) falls from 7.4 to 0.4 vehicle-s in
F5/547197, from 3.6 to zero in F8/57631 and from 4.0 to 1.6 in F8/42. This is **partial** improvement.
F8/66231 is unchanged: this patch deliberately does not waive actual side overlap. No claim that all
60-km/h groups disappeared, that overtakes increased overall, or that every seed improved.

## Direct action versus shifted race order

A separate, logging-only copy of the candidate recorded every tick in which the alignment was retained
or its proof remained active, including the hand-back to the initial racing line. That build's exported
rows are byte-identical to the release binary for 500 s of each F8 case (60,000 car rows per case) and
the full F5 case (44,440). Independently, the unchanged release candidate exported every tick to 100 s.
Every twelfth tick exactly reproduces the 5 Hz samples. For each control window, including one tick on
either side, the lower-bound clearance estimate uses the local nearest painted edge minus the projected
half-span 0.95·|cos(heading)| + 2.70·|sin(heading)| metres. Since the exported values are rounded and
the road curves, these figures describe the local cross-section, not an exact tyre or body mesh
collision test.

| Case and car | Active from green +s | Min projected paint clearance, m | Peak car contact while held |
| --- | ---: | ---: | ---: |
| F8/42 #14 | 71.783–81.800 | 0.580 | 0 |
| F8/57631 #10 | 70.167–78.617 | 0.577 | 0 |
| F8/57631 #23 | 78.833–84.767 | 0.560 | 0 |
| F5/547197 #14 | 74.733–90.100 | 0.517 | 8.50 kN |

- **F5/547197**: #12/#14's 57.97 kN event at +70.933 s precedes the first intervention and is unchanged.
  With the new controller, #14 and #16 touch at +83.267–83.533 s (17 ticks, peak 8.50 kN), at 90.3 vs
  93.2 km/h. #14 is yielding against a traffic-blocked return, not accelerating under a moving-path
  waiver. This light touch was not in the original. Conversely the original #15/#18 (10 ticks) and
  #20/#22 (143 ticks across +88.117–91.917 s, peak 11.80 kN) contacts disappear. The +70–99 s window
  falls from 165 to 29 ticks with contact. #20's first observed change at +75.4 s is no longer being
  constrained by #14; at +91 s it reaches 117.707 vs 53.453 km/h. No artificial rank adjustment.
- **F8/42**: the new >50 kN event is #7/#24 at +493.150 s, s≈111–117, 188.1 vs 178.2 km/h. Neither car
  ever received the new control through +500 s. The only activation was #14 more than 411 s earlier.
  #24's first exported difference is Avoiding instead of FreeAir at +75.6 s; #7's first is a target
  change of 0.034 km/h at +137.0 s. In a separate controller trace reproducing the same first 60,000
  release rows, #7's measured speed is 68.007 vs a 73.242 m/s safety bound at +491.6. At +492.1 its
  speed reaches 64.749 vs a 63.034 m/s bound under about 35.18 m/s² lateral load. The existing sideslip
  reserve (above 0.075 rad) and tyre envelope leave **zero** available brake pedal at that point. The
  target is not a 54 km/h yield cap. The new trajectory can still alter subsequent timing; no claim that
  the event is statistically independent.
- **F8/57631**: #22/#20 at +291.617 s (50.53 kN) and #19/#21 at +491.133 s (110.71 kN) are also outside
  every observed intervention. #19 shows the same separate high-speed, late-brake issue at +490.4 s:
  speed 63.630 versus safe 59.633 m/s, sideslip 0.0846 rad, lateral load 34.624 m/s², pedal ceiling
  zero. The original had three >50 kN episodes including #14/#17 at +82.350 s while yielding beyond the
  white line. Broad early-brake changes were **not** included. Future investigation should separate
  anticipation of combined tyre demand from any change to tyre grip.

The original #17 release on lap three of unchanged F8/66231 can already move over paint; an existing
release_rear_progress label alone is **not** evidence that this new alignment logic fired. All
comparative safety and efficacy statements are limited to the sampled grids. The simulator's existing
steering, braking and contact models are still approximations.

## Reproduction and isolation

In separate clean worktrees on 61e1e63c and 0de4dbda, respectively, set CARGO_BUILD_JOBS=2, use the same
cooked RaceSpectator/SimAssets and the following commands (example for F8/42):

    cargo build --locked --release -p sim-session --example drive_review
    cargo build --locked --release -p sim-ffi
    cargo test --locked --release -p sim-driver --lib -- --test-threads=1
    target/release/examples/drive_review.exe tag F8 42 1200 12 <cooked-SimAssets>
    py tools/audit_release_queue.py target/exp/tag-F8-42.csv

Use 100 1 in place of 1200 12 for full-rate early telemetry. Result: 508 driver tests passed, 2 ignored.
The deployment DLL from the unchanged 61e1e63c desktop was tested in a separate process without touching
the desktop shortcut. The candidate DLL is a private release build. SHA-256 values for comparison, not a
statement about release packaging or publishing:

- Stock DLL: D9463A81747F9500463D67AC46C795FCF1005BBC585AE3ED7113C5B792F6235B
- Candidate DLL: 390EE772C03B1384D5529377E3637E33AEA094BB2931FBBA49A259F259C39602

Full-race exported rows: **493,965 control**, **494,098 candidate**. Each full CSV matched its
corresponding original isolated run on 766c86da or that base with the Formula patch applied. The four
inactive F8 holdouts are also byte-identical *between* old and new. Non-Formula controls R5/121621,
G8/66231, W8/42 paired for the first 120 s each, with every 32-field CSV row and complete native
aggregate logs identical (43,200 compared car rows).

| Setup | Rows control / candidate | Control CSV SHA-256 (first 16) | Candidate CSV SHA-256 (first 16) |
| --- | ---: | --- | --- |
| F5/547197 | 44461 / 44440 | 73620796fbe54dc4 | a92783d41f31eafc |
| F8/42 | 74731 / 74712 | 7f33783f6abb891c | c605591d216720e7 |
| F8/57631 | 74700 / 74873 | 5e74983655b5cf3a | ce9801fbcd0aee80 |
| F8/44213 | 75027 / 75027 | bda97d1fc204ad3d | bda97d1fc204ad3d |
| F8/66231 | 75049 / 75049 | 869474374d144164 | 869474374d144164 |
| F8/88579 | 75019 / 75019 | 40eacfa6f609c7e3 | 40eacfa6f609c7e3 |
| F8/121621 | 74978 / 74978 | 574b02b76ed5e5f9 | 574b02b76ed5e5f9 |
| R5/121621 | 14400 / 14400 | ba7a736cacf597de | ba7a736cacf597de |
| G8/66231 | 14400 / 14400 | 85cf9f8125c190d8 | 85cf9f8125c190d8 |
| W8/42 | 14400 / 14400 | 8d7884c058ec7812 | 8d7884c058ec7812 |

### DLL verification

For the stock desktop binary and the isolated candidate binary, the app FFI probe advanced to green,
then sampled totals of 120 seconds at 12-tick intervals. The setup was app preset 2, follow-gap 1/1,
field 0 for Formula, field 3 for GT3 (weather 0 dry and 1 rain), field 4 for Road. Strategy arm All
except None for Road. Each session loaded its venue walls and the packaged track, vehicle and pit files.
At every sample, all 24 cars' s/t coordinates (m) and speeds (km/h) at three decimals, brake and
throttle at four decimals were compared to the matching native export, not to the other Formula binary.
There were **144,000 matching rows per DLL**, 100,800 Formula and 43,200 non-Formula. This is telemetry
verification, not image or audio evaluation.

The final desktop package has SOURCE_COMMIT 0de4dbda and a separately built DLL:
99156705FA520088C98061AE0FD159C57EB6F2041F8224F3D3EFBE24987E2D3B.
The two packages have identical track, pit, venue and primary vehicle input files. Using this final DLL
with its own packaged assets, F5/547197, F8/42 and F8/57631 matched all **36,000** exported car samples
at 5 Hz over the first 100 seconds, covering all four observed intervention intervals. No shortcut or
running app was changed by the verification process.

### Reading the remaining failures

After +45 s, with pit cars excluded, the clear-yield screen is a FreeAir/EngagementAbort/release_yield
sample between 5 and 75 km/h, absolute yaw below 0.4, profile at least 110 km/h and no car ahead in the
next 30 m. This is an exposure screen, not proof the driver should accelerate. For example F8/66231
retains 10.2 s of clear-yield exposure and a 4.6 s four-car low-speed event; F8/88579 retains 11.6 s of
clear-yield exposure. The unchanged holdouts matter as much as the improved witnesses. The F8/42 late
event and off-paint total remain caveats.

## Backlog, not part of this patch: brake build-up near 3.2 km

Do not confuse this upstream compression with the slow rear-yield loop, or with the later
high-lateral-load turn at s≈100 m. F8/66231 is byte-identical on both branches. At +64.0 s, s=3139.55,
the measured centre gap from #17 to #14 is 25.32 m, with speeds of 299.68 vs 286.50 km/h. The safety
bound is still 315.66 km/h; throttle is 100% and brake is 0.07%. By +64.4 the speed difference has grown
to 43.13 km/h, centre gap 21.35 m, brake 87.16%. At +65.6 #15 temporarily controls the bound while #14
remains 10.09 m ahead. By +66.2 the pair has 6.10 m between centres (about 0.70 m longitudinal bumper
gap before yaw), difference 21.11 km/h. #17/#14 contact is at +66.333 s, 85.61 kN. This precedes the
eligible alignment entirely.

Separately F8/57631 #22/#20 is not an instance of ignoring the closest car. At +289.6, near s=3153.44 m,
#22 travels at 300.04 vs #20's 282.95 km/h and centre gap 16.13 m. #20 controls the safety cap (298.74
km/h), but brake is still building (50.53%, pedal rate limited). At +290.4, #22 is already 16.79 km/h
over its safety bound. At +291.6, centre gap 5.43 m, the difference remains 14.50 km/h. The +291.617 s
hit is 50.53 kN. No alignment was applied to either car.

Next investigation: determine at which tick the measured lead slowdown and closure become infeasible
given perception delay, actual brake build-up and available combined tyre force. Compare one
intervention at a time at that pre-turn point. Retain nearest and farther hazards, avoid simply
replacing the binding peer, weakening the tyre envelope, or blindly advancing all braking; earlier broad
changes caused other queue/contact failures. Hold out full grids including F8/42, 57631 and 66231. Keep
opening-grid and vehicle-launch policy separate.
