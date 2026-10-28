# REJOIN-1: off-track rejoin

2026-10-29. Contract: [Phase 5 Amendment 4 §4](phase-5-overtaking.md) (Opus). This note
records how it is implemented. `crates/sim-driver` only; outputs are the permitted controls.

## Why

In run 3 R1, car 20 left the limits after a side contact. It never came back: it ended 215 m
off the track. No off-track behaviour existed; `DriverMode::Recovering` was declared but unused.

## Implementation

`rejoin.rs` holds a per-driver state machine, `Rejoin`. It reads only perceived self data
(station, offset, speed, heading) and the delayed `TrafficView`.

- **Track-relative heading.** `psi = heading_error + trajectory.heading_offset_at(s)`, which is
  the body yaw minus the track tangent yaw.
- **Entry.** Either condition starts the rejoin:
  - a wheel corner is more than 1 m beyond the point-wise limits. The lateral extent is
    `t ± (hl·|sin psi| + hw·|cos psi|)`.
  - `|psi_traj| > 60°` while `v < 15 m/s`, where `psi_traj` is the perceived `heading_error`.
- **Rejoin point.** Ahead of ego at `s_rj = s + max(20 m, 2·|Δt|)`. Its offset `t_rj` is
  `t` clamped into the body-aware bounds of Amendment 4 §1 at `s_rj`; from outside, that is
  the nearest edge. `Δt` is the distance from `t` to that edge.
- **Gate T.** While ego is outside the limits, any perceived car with
  `−150 m ≤ ds ≤ Σ half lengths + 2 m` blocks crossing back. The test is deliberately
  conservative: it covers the whole width. While blocked, the aim point's offset is the
  limit edge pushed `half_width + 1.0 m` outward, so the car waits outside, parallel to the
  track.
- **Steering.** The aim point's bearing in the vehicle frame is
  `wrap(atan2(Δt_aim, Δs_aim) − psi)`, positive to the left. The command is
  `steer = clamp(−bearing / 30°, −1, 1)`. `ControlInput` steer is positive to the right. Hysteresis: while
  `|bearing| > 170°`, the previous turn direction is kept. This stops the full-lock
  alternation seen at 180°.
- **Speed.** The Planner's absolute speed cap is `min(yield cap, 10 m/s)`.
- **Traction on the run-off.** Gravel has grip 0.35 and rolling resistance 0.25. The
  Controller's launch output either spins the rear wheels or stalls the car there:
  - The driven-wheel slip ratio is read from the state, the way `lock_release` feels the
    front lock. Above a slip ratio of 1.0 the throttle ceiling falls by 0.05 per tick, and
    below it the ceiling recovers by 0.01, within [0.05, 0.5].
  - The clutch is capped at 0.3 (engaged = 0) instead of the launch bite of 0.6.
- **Mode.** The intent's mode is `Recovering`.
- **Exit.** Inside the limits with `|psi_traj| < 15°` for 60 ticks (1 s). Normal modes then
  resume.
- **Determinism.** There is no RNG. Without an entry condition, the driver output is bitwise
  unchanged, so on-track runs do not change.

## Fixtures (`crates/sim-core/tests/rejoin_fixtures.rs`)

Each scenario starts with a single car at 10 m outside the right limit on a straight. A
scripted override first turns it to a heading error of 0°, 90° or 180° at a standstill,
then releases it. Pass: back within the limits (and the rejoin finished) within 30 s, with
0 contacts.

The traffic fixture adds a second car approaching on track from behind. The off-track car
must not enter the limits before the approaching car has passed. It must rejoin within 30 s
of that, with 0 contacts.

## First-run record (2026-10-29)

The first runs failed, and the evidence led to four fixes. None of them changes a pass
criterion.

1. **Steering sign bug.** `ControlInput` steer is positive to the right. Steer +0.89 turned
   the car right while the aim was to its left. Both the rejoin and the fixture's scripted
   turn were fixed.
2. **Rear wheelspin.** With a slip ratio around 10, the yaw no longer followed the
   steering: the car spun under opposite lock. The traction limit above fixes it.
3. **Stall on gravel.** A 0.15 traction threshold stalled the car at walking pace.
   - A capability measurement showed that gravel is not the limit. With open-loop throttle
     0.5 and clutch 0.3 the car covers 127 m in 20 s, reaching 16.7 m/s at slip 0.06.
   - The launch bite of 0.6 was the limit. This led to the clutch ceiling and to the 1.0
     threshold.
   - Raising the throttle ceiling to 1.0 made the case worse (2,360 ticks against 1,622),
     so it was reverted.
4. **Harness fixes.**
   - Under an override the Driver does not run, so the scripted turn now sets every control.
   - The turn drifts the car sideways, so the spawn offset is corrected until the turn ends
     within 0.5 m of the registered 10 m.

**Results.**

| Fixture | Rejoined after release |
|---|---|
| Heading 0° | 826 ticks |
| Heading −90° (away from the track) | 1,205 ticks |
| Heading 180° | 941 ticks |
| Traffic | the car entered the limits at tick 806, after the traffic car was ahead at tick 408, and rejoined at 881 |

All four are under the 1,800-tick deadline, with 0 contacts.
