# GT3: recover a stalled nose at a narrow divider

**Scope.** Expanded 5/8-lap GT3 spectator preset with incident flags and a configured physical venue. This changes only the already-spun driver's recovery, not how a spin happens, how another driver passes a hazard, or how a pit car is serviced or removed. No per-driver number, seed, lap, station, ranking or race-clock branch.

## Causal replay

Before: `766c86da`, release `drive_review`, G5 dry 547197. The app uses the expanded GT3 roster. In this run:

* +387.9 to +388.8 s: car 23 brakes for 24 under TrafficSafety; absolute heading error against the road rises from 0.18 to 0.51 rad, rear slip reaches −0.16 at +388.5 s. It countersteers but the slide develops. Rejoin owns the car at +390.6 s; the review's |heading| > 1.3 rad threshold trips at +390.65 s. No car/car contact in this spin.
* +391.05 s: |forward speed| falls below 7.2 km/h. That is **not** zero world velocity: the car still slides about 17 m along the divider before settling. A reverse based on forward speed alone here would be unsafe.
* +394.05 s: s ≈ 165.6 m, t ≈ +6.94 m, body yaw ≈ 1.646 rad (94°), speed 0.11 km/h. The +7 m paint is ~6 cm **outside** the car's centre. The two-sided divider face is 2.25 m beyond that paint. A 4.489 × 2.044 m car at this angle projects ~2.315 m across its centreline toward the wall. Its nose, not a braking target, blocks motion. The controller requests first gear, full steering lock and 50% throttle without a leader.
* The prior backing branch needs the whole body outside the track with over 1 m of clearance beyond the paint. Here even the centre is inside. A shoulder provision is separately restricted to narrow grass run-off, not this on-track incident. Forward tyre scrubbing gradually moves the car past the end of the finite wall at s = 170 m. Original stopped-time metric: 310.6 s; last crossing +789.67 s.

## Constraints and checks

The existing wall solver's local box has one source of truth. A tactile query uses the actual finite face and oriented chassis, including height. It requires the track-facing side of a two-sided divider, nearly head-on, at most 4 cm separation and world speed ≤0.15 m/s. This is neither a nearest-wall infinite plane nor a detection of a slow car ahead. Only an on-track, active incident without pit or control overrides is eligible. The ordinary driver already excludes retirement, a stale view, and pit control from the short-latency observation.

A qualifying car brakes instead of pushing the nose into the barrier. It must be near the paved edge (asphalt or kerb) and settled for 90 consecutive 60 Hz ticks. The local bend radius must be at least 100 m; the measured divider kink has κ ≈ 0.00767/m. A first, straight-only guard was rejected because it made no change here.

The driver requires a complete delayed view across the **whole width**, Gate T clear and no overlap, rather than assuming another driver will yield. For each car in either direction the station gap must exceed `40 + h × closing + 2 h²` metres, with `h` in seconds (remaining reverse plus four seconds for braking, perception delay and turning out). This includes a 4 m/s² acceleration allowance; it is a conservative look-ahead, not a physical guarantee against arbitrary direction changes.

One reverse leg uses the existing low-speed clutch and throttle law, ≤240 ticks. A circumscribed chassis radius plus stopping allowance must stay on the starting half. The check repeats while reversing; loss of flag, support, gap or fresh observation, insufficient room, angular progress, a speed limit or the timeout ends the leg. A minimum 24 ticks of braking, a settled car and a fresh protected gap precede forward rejoin under the existing steering/traction controller. No teleport, time adjustment, impulse, extra traction, forced pass, automatic deletion or flag relaxation.

## Matched checks

Release build, 24-car desktop presets, real Aoyama walls. Race counters accumulate at 60 Hz; traces sample every sixth tick. “Stopped” here means |forward speed| < 7.2 km/h outside the pits after 45 s. “Hard” counts **vehicle samples** over 50 kN of car/car contact, not unique accidents.

| G5 dry, seed 547197 | Before | Revised |
|---|---:|---:|
| Spin threshold / number | +390.65 s / 1 | +390.65 s / 1 |
| Longest stopped interval | 310.6 s | 10.0 s |
| First sample over 7.2 km/h after stall | +701.8 s | +401.1 s |
| Normal driving restored | +703.6 s | +403.4 s |
| First / last finish | +438.17 / +789.67 s | +437.78 / +489.15 s |
| Finishers, passes, invalid samples | 24, 8, 0 | 24, 8, 0 |
| Car/car samples, hard samples, peak | 982, 12, 184.13 kN | 982, 12, 184.13 kN |

The first 94,342 car-samples match. The first difference is 23 at +393.1 s (brake 0.65 instead of throttle 0.50). Reverse samples +395.6–399.9 s include braking; sampled peak reverse speed 2.93 km/h, minimum t +3.969 m. No further car/car contact for 23. The first other car to change is 1 at +434.1 s: stock LocalHazard still responds to 23 whereas the recovered car has already cleared the area. The **whole finishing order** is unchanged. This is not a fix for the pre-existing unrelated contacts.

Two independently seeded whole-race controls (including unrelated spins) produced **byte-identical CSV and log files** before and after; 24/24 finishers, no invalid samples in each.

| Control / seed | Last finish | Passes | Spins | Pit stops | CSV SHA-256 prefix |
|---|---:|---:|---:|---:|---|
| G5 / 42 | 475.70 s | 6 | 3 | 0 | `7792da43c1887943` |
| W8 / 57631 | 847.72 s | 3 | 1 | 24 | `6567ae59df778e11` |

The independent physical fixture starts a GT3 at 0.04 m/s, 8 cm short of the face, yaw 1.646 rad, with the normal vehicle and controller. Disabled or unmarked, the Ion moves only 0.087 m along the track in 15 s. With no wall it drives away without reverse. With the feature and the incident marker, every GT3 body in both dry and light-rain/wets tests brakes, reverses and rejoins under its own power. All ten hand back in 9.57–9.93 s, peak reverse speed ≤0.91 m/s, minimum clearance of the circumscribed body from the centreline ≥0.84 m. Separate tests cover missing or stale perception, loss of flag, approaching/overlapping traffic, the finite wall ends, and insufficient room.

An additional 70 releases across other angles on the same divider and along its opposite start/finish-line segment all backed out once, stopped before first, and handed back within 10.05 s. The least centreline clearance of the swept-radius bound was 0.76 m or more. These are controlled spin-end poses, not 70 separate full races. Other barriers, moving slides, normal queues and pit traffic are not granted this manoeuvre.

### Reproduction

```powershell
cargo test --locked --release -p sim-driver --lib rejoin::tests
cargo test --locked --release -p sim-core --lib --test divider_recovery --test venue_wall_runtime
cargo test --locked --release -p sim-core --test divider_recovery -- --ignored
cargo build --locked --release -p sim-session --example drive_review
$review = ".\target\release\examples\drive_review.exe"
& $review wall G5 547197 900 6 assets
& $review wall G5 42 900 6 assets
& $review wall W8 57631 1200 6 assets
```
