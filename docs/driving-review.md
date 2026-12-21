# Spectator driving review – standing starts and first-turn traffic

## Scope and method

The source baseline was f92b17d1, the source marker on the desktop package. The
shipped DLL and its clean rebuild had different PE hashes, so they were compared
on output, not presumed identical. On Aoyama with the packaged venue barriers
enabled, clock, status, body poses, pedals, gears, RPM and pass streams matched
at every 60 Hz sample from staging to 45 s after green: 21 fields (three seeds
× seven modes), 2,821 frame groups per field. The acceptance metrics below
come from the same release-mode session, without any control overrides.

Run from the repository root. The diagnostic tag only selects the output file.

    cargo run --locked --release -p sim-session --example drive_review -- trial F5 3 600 6 assets
    cargo run --locked --release -p sim-session --example drive_review -- trial F8 42 850

The arguments are TAG MODE SEED [green seconds [CSV stride ticks [asset directory]]].
The duration defaults to 1,200 s and the CSV is disabled by default. Use the
package's SimAssets directory instead of assets to reproduce the desktop inputs.
Modes: F5/F8 single-seater, G5/G8 dry GT3, W5/W8 wet GT3, R5 production.
See target/exp/TAG-MODE-SEED.log and, if requested, .csv. Use different tags
per build; the tool replaces outputs with the same tag/mode/seed.

- chk is a latched valid crossing, not a lap read after the flag or the number of
  running cars. No checker by the test deadline is not a retirement (dnf).
  Times are simulation seconds, not wall time. Pits are 8-lap only.
- Launch times interpolate each car's first crossing of 0.1/20/50/100 km/h,
  relative to green, including the driver's reaction. n is how many crossed
  by 45 s. br is aggregate car-seconds with pedal >0.1 after the car first
  exceeds 2 km/h and before it first reaches 100. It excludes grid holding;
  not all such braking is unnecessary.
- off: centre outside the planning corridor (inset from the white lines by
  car half-width plus safety). centreOff: centre beyond the actual track
  width. Both count car-seconds outside pit phases. In CSV, edge and paint
  are their respective signed margins in metres: negative means outside.
  Neither determines whether all wheels left the track.
- slip: absolute
  heading error >0.4 rad, **not** wheel slip. spin counts excursions past
  1.3 rad, rearmed below 0.5; it need not mean a complete rotation.
- From 45 s to checker, active non-pit cars: slow <60 km/h, stuck absolute
  forward speed <7.2 km/h, longest one car's longest such spell. fastslow
  further restricts slow to static profile >110 km/h. tail samples a car
  within 0.5–20 m ahead by station and <2.5 m laterally at 10 Hz. slowlead
  also requires ego <70 km/h and profile >110 km/h. These are exposure
  screens (car-seconds), **not** proof of a legal pass. A changed profile
  changes the fastslow mask: always examine absolute slow/stuck as well.
- hit/hard count active-car observations with positive/>50 kN strongest
  contact, respectively. hitTicks counts race ticks with any contact; peak is
  kN and score sums strongest per-car samples divided by 60,000. It can count
  both participants. It is a pressure proxy, **not** an incident count or a
  true impulse. passes counts the session's credited events, not every
  change of classification. Each pass line gives seconds after green, passing
  car and opponent, one-based (0 if unknown). The raw checker ticks in the
  order line include staging. The grid changes below do not branch on a
  seed, vehicle number, rank or laps remaining.

## Formula: separate the trigger and the queue

The 5-lap seed 3 failure began independently of a blocked road. At 285.57 s
a car in FreeAir at s=222.6 m crossed 1.3 rad heading error with no contact
in that sample. More cars then lost orientation. Farther up the same queue,
a recovering car faced the forward car's TrafficSafety bound, while the
forward car stayed under a hazard cap for a stopped car now behind it.
Only six had a valid crossing at 600 s; the other 18 were still live. That
last mutual hold was not a tire-grip or rejoin-timer issue.

1. The conservative first-gear traction estimate previously applied rated
   peak torque at idle. Bound reachable torque by the map through a clutch
   speed preview, with greater initial engagement. Retire both changes at
   the first upshift; no changes to the torque curve, start signal or later
   standing restarts.
2. The paired grid and the lane planner now use the same lateral origin.
   Preserve the two columns through the first bend, then blend toward the
   existing route. Do not subtract the solo line twice on handoff.
3. The planner uses 88% of nominal friction in both profile families and
   driver forecast, not in physical tire forces. Under growing sideslip,
   anticipate rotation while trail braking and budget braking against the
   larger of geometric and yaw demand. Use the same existing bounded
   runoff recovery on 5 laps as on 8.
4. Scope: authored Aoyama geometry, bundled Formula spec and the app's
   real grid/start lanes. Reproduce at 5 laps seeds 3, 42, 1812594824
   (600 s) and 8 laps seed 42 (850 s). These are challenge cases,
   not a guarantee for arbitrary seeds.

| Metric | Original | Revised |
|---|---:|---:|
| Valid checkers | 78/96 | 96/96 |
| Stops, 8-lap field | 24 | 24 |
| Median 0–100, per field (s) | 5.88–5.89 | 4.52–4.60 |
| Slowest 0–100 (s) | 6.16 | 6.45 |
| Early brake exposure (car-s) | 0.00 | 4.11 |
| Large heading excursions | 45 | 0 |
| Stopped exposure (car-s) | 5,591.5 | 0 |
| Any-contact ticks | 1,807 | 267 |
| >50 kN car-samples | 78 | 42 |
| Peak observed (kN) | 681.58 | 137.31 |
| Credited passes | 11 | 10 |

The primary benefit is avoiding the spin cascade and finishing, not
manufacturing passes. The worst start and some drivers' braking did not
improve. Preventing the initiating spins does **not** prove that every
independently recreated mutual standstill can clear. No release through
a physical obstacle, teleport, fixed minimum speed or race-order override
was accepted. The final venue guard and the preceding unguarded build each
emitted identical 60 Hz status, pose, pedal, gear, RPM and pass streams from
staging through the last checkers on F5 seed 3 and F8 seed 42 (61,322
compared frame groups through +379 and +639 seconds, respectively).
