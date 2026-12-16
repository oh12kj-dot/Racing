# A held box ends the pre-stop attack

The driver suppresses new overtakes in the pit, but suppression alone does
not cancel a path the planner is still following. On the racing surface a
transition normally retains its owner until completion to avoid a steering
jump. That continuity is inappropriate across a service stop.

**Reproduction.** Aoyama Ring, GT3 dry, 24 cars, eight laps, seed 66231 on
`c55a429e`. A per-tick trace with the desktop presets showed:

- #21 had an old Engagement path from s=1106.46 m, transitioning from +3.003
  to +3.000 m over 136.62 m. At box hold (tick 27447, s=4119.75 m), its
  shortest signed distance from that origin was -1125.80 m. The path looked
  unfinished again after half a lap, although the car had covered over 3 km.
  There was no new attack request.
- Release was legal (tick 28165). At the handback from the bay tracker
  (tick 28425), #21 was aligned on t=15.031 m, heading error -0.007 rad.
  The ordinary controller inherited a target of **18.003 m** on a 15 m
  lane. #21 turned back towards the boxes, hitting stationary #24 at
  +473.00 s with 421.77 kN. #22 independently retained a -1.051 m offset.
- The failed service caused a later on-track retirement. Its recovery is
  [a separate problem](stopped-car-on-track.md#pit-penalties-adjudicated-after-rejoining).
  Recovery alone still had the 421.77 kN impact and two retirements.

**Scope.** Only the box-hold command cancels retained Engagement geometry.
The pit tracker owns the wheel at that boundary. Ordinary moving transitions,
safety, blue flags, fresh clearance requests, other path owners, forced-release
rules, collision detection and classification are unchanged. This does not
change how general racing paths age beyond half a lap.

**Result on that same archived fixture.** The release and handback ticks and
handback pose were unchanged. Both cars now aimed at t=15 m. At tick 28512
#21 passed #24 at t=14.98 vs 19.72 m. All 24 cars completed service without
a forced release or pit violation (3 / 17 / 4 stops on laps 3 / 4 / 5).
All finished by +812.90 s; no pit contact, race-wide peak 49.06 kN.

A separate read-only check used the simulator's planar oriented boxes
(length, width, heading and World position). For each nearby pair with
either car on pit tarmac, subtract one tick of relative translation and
both corner radii times their heading changes from the projected gaps.
A positive maximum over the separating axes bounds clearance for that
interpolated tick. Of 37,781 pair-ticks within 15 m none overlapped; the
minimum bound for #21 passing #24 was 1.907 m.

## Current controls

The changed traffic order in `766c86da` no longer produces the above contact.
Use the archived fixture for causality, not for current-branch pass counts.
Compared to `766c86da`, recovery alone and recovery plus prevention each
matched the *entire* race log and sampled driver CSV (12 ticks / 5 Hz)
byte for byte with the same cooked track, venue, pit and vehicle data:

| Desktop race | Seed | Sampled car rows | Stops by entry lap (3/4/5) | Finishers |
|---|---:|---:|---:|---:|
| GT3 dry | 66231 | 91,359 | 6/15/3 | 24 |
| GT3 light rain | 547197 | 100,214 | 0/13/11 | 24 |
| Formula | 42 | 74,731 | 6/14/4 | 24 |

These are no-regression results. They do not imply zero incidents on track.
The pit matrix also checks ownership every tick between a served release and
departure from the pit surface; this check cannot pass by skipping every car.

```powershell
cargo test --locked --release -p sim-driver --lib holding_in_the_box
$env:GT3_PIT_LAPS = '8'
foreach ($row in @('66231,0,0', '547197,1,0', '42,0,1')) {
  $env:GT3_PIT_SEED, $env:GT3_PIT_WET, $env:GT3_PIT_FORMULA = $row.Split(',')
  cargo test --locked --release -p sim-session --lib gt3_pit_timing_matrix -- --ignored --nocapture
}
```
