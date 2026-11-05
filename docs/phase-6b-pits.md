# Phase 6B — Pit stops and DNF: Design Contract (Opus, 2026-11-05)

Current-state contract. ADR-0015. Replaces the outline in `docs/phase-6-tyres-fuel.md` §8. Scope set by the user: pit stops, gravel-stuck cars recorded as DNF (Beached), and re-judging R1/R2/mixed from the 6A notes. Not in scope: overtaking v2, the deep low-speed slide, strategy (6C).

## 1. Verdict

**APPROVED WITH NOTES** (Opus gate, CLAUDE.md §2): `crates/sim-vehicle/**` and `crates/sim-driver/**` are unfrozen for exactly the boundary below.

- sim-vehicle may add `Vehicle::request_service(ServiceRequest)`, service progress applied inside `Vehicle::step`, and read-only getters. No new field in `VehicleState` or `ConsumableState`, so the state's `Debug` output and every digest stay as they are.
- sim-driver may add an optional `DriverObservation::pit` and a small `pit.rs` machine that produces controls only.

Binding notes:
1. **Off path is bitwise.** A World without `enable_pit_lane` runs no new arithmetic. No golden is re-frozen. A changed existing golden is a 6B bug.
2. Invariants 1-8 are unchanged. The Driver outputs controls only. World never writes `VehicleState`. Service runs inside `Vehicle::step`.
3. Invariant 7: classification stays `(laps, s)` only. **Violations are recorded and judged, never applied to the order** in 6B, so there are no time penalties.
4. sim-race keeps depending only on sim-math and sim-track. This corrects the outline's "sim-core calls it": the wiring layer connects them, as with blue flags.

## 2. Geometry (`assets/tracks/aoyama_ring.pit.json`, separate asset)

The lane is described in the main track's `(s, t)`, so `s_pit -> s_main` is the identity and is monotone by construction. Laps, timing and order keep working with no mapping. Evidence for the location (`RacingLine` probe, gt_proto_a): `t_ref` is +6.0 on the straight's left side at s 3700-3860 and T1 is a left turn; `t_ref` is -6.5 on the right from s 300, so the exit merges on the side the racing line has left. No other part of the circuit lies within 60 m of the lane.

| Item | Value |
|---|---|
| Entry road | t blends from `t_ref` to the fast lane over s 3660 -> 3780 (C2 smootherstep) |
| Limit zone | s 3780 -> 120 (across S/F), 60 km/h = 16.667 m/s |
| Fast lane | t = +15.0, half width 3.5 |
| Boxes | 24, at s = 3820 + 15 k (k = 0..23, the last ones past S/F), stop t = +20.0, bay half width 2.5 |
| Exit road | t blends from the fast lane to `t_ref` over s 120 -> 520 |
| Line cap | 16.0 m/s from 20 m before the zone to the zone's end (limiter margin) |

`Track::attach_pit_lane` adds an overlay: where the base surface is the runoff and `(s, t)` is in the road strip or a bay, `surface_at` returns `PitLane` (grip 0.95, within limits). Asphalt and kerb always win. **Base racing lines and corridors are generated before attaching.** A track with no overlay is bitwise unchanged. This asset is not merged into the track file for the same reason.

## 3. Pit line (sim-line, sim-core)

The car drives the lane with the whole existing driver, not with a special path follower: following, safety and belief all keep working.

- `Trajectory::derived(base, track, kind, f)`: same stations, lateral `f(s, t_base)`, curvature from the same formula. It is bitwise equal to the base where `f` returns `t_base` and the neighbouring stations do too.
- `SpeedProfile::generate_capped` and `ProfileFamily::generate_capped`: a station cap after step 1 of `generate`. `generate` itself is unchanged.
- `Corridor::widened(left_min)`: the left bounds extend to include the lane and bay.
- `World::enable_pit_lane(PitLaneDef)`, after the racing lines and `set_consumables`, before any spawn. It builds one `PitLine` per spec and attaches the overlay.
- `World::set_pit_call(id, Option<PitCall>)`: while `Some`, that car's Driver receives the pit line's corridor, trajectory, speed profile and family, and the pit observation. The call is made well before the entry road and cleared after the exit road, where both lines are identical, so no discontinuity reaches the Driver.

## 4. Driver (`pit.rs`)

`DriverObservation::pit: Option<PitInstruction { box_s, box_offset_m, released }>`. `None` touches nothing.

| Phase | Behaviour |
|---|---|
| Approach | Scenario offset 0 until the box is within the entry length, then `box_offset_m`. Speed cap `sqrt(2 a d)`, a = 2.5 m/s^2, d to the box |
| Hold | At d <= 0.25 m or v < 0.3 m/s within 1.5 m of the box: outputs exactly `STATIONARY_HOLD` values until released |
| Leave | Offset back to 0, normal driving on the pit line |

While the instruction is present, Engagement is suppressed. The wiring does not flag a pitting car. Entry length is 30 m. Cars do not read `consumables` (U11 stays).

## 5. Vehicle service

```rust
pub struct ServiceRequest { pub tyre_time_s: Option<f64>, pub refuel_kg: f64, pub fit_temp_c: f64 }
```
- Applied only with |v| < 0.1 m/s and brake >= 0.5, in `Vehicle::step`, only with consumables on.
- Progress pauses, and never resets, if the condition lapses.
- At `tyre_time_s`: all four tyres take wear 0, temperature `fit_temp_c`, and a recomputed `grip_factor`. `slip_energy_j` is kept.
- Fuel rises at 2.5 kg/s, clamped to `capacity_kg`. Done when both finish.
- `Vehicle::services_done()` and `service_active()` are read-only. Progress is in the step's rollback snapshot.
- The dash's `stint_laps` counts from the last fit, in World.

Race default: 4 tyres, refuel 0 (GT sprint format; 70 kg covers 60 min per 6A F2), fit 60 C (as the race start, no blankets).

## 6. Race control (sim-race `pit.rs`) and DNF

`PitRules { window_open_s: 1500, window_close_s: 2100, min_stationary_s: 25, limit_mps, zone, boxes }`.

`PitPlan::for_field(seed, ...)`: each car draws from its own derived RNG one stop lap uniform over the window's laps and one tyre time, normal(24, 1.5) clamped to 20..32 s. This is a **placeholder for 6C**. Randomness acts on the cause (crew time, the call), never the result. The plan draws from its own series, so no driver series moves.

`PitControl` per car: `Out -> Called -> Serviced -> Done`, or `Dnf`.
- Called when laps reach the plan's lap and `s` passes s 3300 (before the entry road).
- Released when service is done, `min_stationary_s` has passed, and no car is on the fast lane within 40 m behind or 5 m ahead of the box (the crew's release).
- Records per car: stop count, stationary time, and violations (`Speeding`, `MissedWindow`, `UnsafeRelease`, `StoppedOutsideBox`).

**DNF.** `RaceControl::retire(i)`. The wiring calls it on the tick `Driver::beached()` is first `Some`. Retired cars are held, leave the classification and are not blue-flag eligible (all existing paths). A DNF car has no pending stop.

## 7. Acceptance (preregistered; nothing below changes after the first run)

Stop rule: failure 1 -> one Opus amendment; failure 2 -> back to the user. The counter starts at 0 for 6B. Every changed row after a run is labelled.

**Unit.**
- U1 workspace bitwise, no re-freeze.
- U2 overlay only when attached; asphalt and kerb win.
- U3 `derived` equals base outside the windows; uncapped profile bitwise; cap honoured.
- U4 service gated on stationary, tyre and fuel results, capacity clamp, pause without reset, ignored with consumables off.
- U5 plan determinism and window; release gate; each violation.
- U6 `retire` removes from classification and holds.
- U7 Hold output equals `STATIONARY_HOLD`.
- U11 unchanged.

**Fixtures** (`crates/sim-core/tests/phase6b_fixtures.rs`, gt_proto_a, balanced, rolling start, `race_default`, seed `0x6B00_0001`, tyre time fixed at 24 s unless stated).

| id | set-up | criterion |
|---|---|---|
| P1 | solo, stop on lap 3 | stationary within 1.0 m of `box_s` and 0.5 m of box t; max speed in the zone <= 16.667; 0 wheels outside limits from call to clear; 0 recoveries, 0 suspect; pit loss against a no-stop twin 45..80 s |
| P2 | P1 plus refuel 20 kg | after the stop wear 0, T = 60, `stint_laps` 0 at the first sample; fuel rise = 20 kg within 0.5 kg; stationary >= 24 s |
| P3 | solo, 30 laps, stop on lap 20 | mean of laps 23-25 at least 0.3 s faster than laps 17-19; 0 off-track on the out-lap |
| P4 | gt_proto_b, c, d: P1 | the P1 gates |
| P5 | 4 cars in adjacent boxes, called the same lap | 0 contact ticks among them; P1 limit and limits gates; 0 `UnsafeRelease` |
| P6 | 12 cars, varied, grid start, 15 min, stops planned over laps 3-5 | 1a; 1b; every car 1 stop; 0 violations; 0 contacts after the start phase |
| P7 | D1 pose on gravel, one other car lapping | Beached recorded -> retired on that tick; classification excludes it; 0 blue flags to it afterwards; the other car completes laps |

**Races.** R1, R2, mixed: original seeds, field, duration, `race_default`, pits on, one run each.
- **Unchanged thresholds:** 1a, 1b, 12, 2, 3, 4, 5.
- **Labelled consequence:** on the overlay a wheel is within limits, so the lane is no excursion. C6 guards it.
- **C6 pit (new):** every non-DNF car exactly 1 stop, called inside the window; 0 violations of any kind; no car other than a called one on the overlay for more than 2 s.
- **C7 DNF (new):** at most 3 per race, each with a Beached record. An episode open at the finish is exempt from 1b only for a DNF car (labelled, new).
- **C8 isolation (new):** R2 car state hashes equal the pits-off final-code samples at every sample before the first call.
- **Information:** worst lap, slope, max T, wear, rank changes, pit loss per car, and the 6A note: R1's late collapse (repeated exits after 32 min, 143.8 C) and mixed's car.
- Perf: pits-on 24-car step <= pits-off x 1.10 (measured once, reported).

**Audit.** One bounded Opus audit after the runs (frozen area): diff, this contract, evidence.

## 8. Non-goals

Strategy, undercut, pace modes (6C); compound choice; applying penalties to the order; pit wall, crew or jack visuals; safety car; a second stop.

## 9. Amendment 1 (Opus, 2026-11-05): the one amendment after fixture failure 1

**Trigger.** Run 1 (`docs/evidence/phase-6b/fixtures-run1.txt`, 175f016 preregistered): P2 and P3 pass. P1, P4, P5, P6 fail. Pit loss 61-61.5 s, zone speed and stop accuracy pass solo. P7 not yet run.

**Evidence** (`docs/evidence/phase-6b/diag-failure1.txt`, read-only on the fixture seed, no threshold changed):
- *Limits (P1, P4, P5):* 63 wheel-ticks, all at s 3808.6-3813.3, t 17.6-19.8, entering box 0. The bay surface started at s 3812.5, half a spacing before the first box, but the car enters over 20 m. A geometry error of this contract.
- *Stuck cars (P5, P6):* car 5, released, stops at s 3903, t 17.67, 7 m behind car 6 parked in the next bay. Car 4 stops behind it on the lane. Car 6 cannot be released because cars stand on the lane behind it. A deadlock with two causes: the safety layer brakes for a parked car the bay layout clears, and the release gate counts standing cars.
- *Speeding (P6):* 16.56-16.89 m/s mid-lane, only in traffic, on t 15.0; solo stays at 15.7-16.0 m/s. The profile's cap is not an absolute cap on the target.

**Changes (exactly these).**
1. The bay surface runs 25 m before the first box and after the last (`bay_lead_m`).
2. The release gate counts only moving cars on the lane.
3. With a pit call, the assessment ignores a car slower than 0.5 m/s within 1.5 m of the box line. The contact gates of P5, P6 and the races still judge this.
4. The limiter is an absolute cap in its zone, through the pit machine.

**Not changed:** every threshold, seed and fixture of section 7. Run 2 runs all of P1-P7 once. **Any fixture failure in run 2 goes to the user.**

## 10. Amendment 2 (Opus, 2026-11-05): the one extra amendment the user allowed after fixture failure 2

**Authority.** The stop rule's allowance was spent, so run 2 went to the user, whose words (relayed): "1回追加する". It is limited to the three changes below. **Criteria, seeds and fixtures of section 7 are unchanged.**

**Trigger and evidence.** Run 2 failed P5 and P6 (`docs/evidence/phase-6b/fixtures-run2.txt`, `diag-failure2.txt`, causes in `docs/phase-6b-results.md`). Amendment 1's reading of the speeding was wrong: the target was already 15.5 m/s, and the Controller overshoots by about 1.2 m/s while re-accelerating in first gear.

**Changes (exactly these).**

1. **Exit give-way (`sim-driver/src/pit.rs`, perception only, through the existing offset and speed cap).** In `Leave`, past the end of the limit zone, a perceived car is a conflict when all of these hold:
   - it is on the side the car merges to, by at least 1.5 m (closer than that, the car has already merged, and the other car follows it);
   - it is at most 8 m ahead, or behind within `max(25 m, its speed x 1.0 s, closing speed x 4 s)`;
   - the pit line 3 s ahead comes within 4 m of it;
   - the pit line plus the 4 m offset fits inside the white line at the car (before that the road is apart from the track).

   With a conflict the car takes a constant scenario offset of +4 m (left, away from the line) instead of merging, and holds it until no conflict remains. If the conflicting car is within 25 m behind or 8 m ahead, the car also lifts: speed cap `max(its speed - 5, 15)` m/s. No steering override.

   **Consequence:** the pit call now ends 300 m after the exit road (s 820) so a car still holding off the line is not handed to normal driving next to the other car. Both lines are identical there (section 3). The sim-race unit test's `Done` position moves with it, and this is the only existing test changed. A train of cars cannot hold a car forever: the call ends at s 820 and normal racing rules apply.

2. **Release gate (`sim-race/src/pit.rs`).** The band runs from the fast lane's edge (t 12.5) across the bays (t 22.5), for moving cars. A car already released counts as moving even before it rolls, so two cars in adjacent boxes are not released together. Standing cars still do not hold a release (Amendment 1 item 2).

3. **Limiter (`sim-driver/src/pit.rs`, `driver.rs`).** In the cap zone, the throttle command is 0 at or above `cap_mps` (16.0) on the vehicle's true speed, as a real pit limiter reads it. It is a final control limit on top of the speed target. Only the throttle is touched.

**Off path.** No pit call: no new arithmetic, every golden as it was (section 1, note 1).

**Pre-run checks allowed.** Unit tests and exploration on seeds other than the fixtures'. They can change the constants above only before run 3, and any change is labelled here.

**Pre-run corrections (labelled, exploration seeds `0x6B0E_0011..13`, before run 3).** Two things were added to the gate in item 1 above, both from exploration: the offset pushed cars off the pit road early (t 16 at s 280, `Recovering`), hence the white-line condition; and a slowed car merged in front of a car 51 m behind closing at 25 m/s, hence the arrival term. No criterion changed. Exploration also showed a separate cause, not one of the three changes and not touched: in a dense train of stopping cars on the entry road, a car arriving at about 40 m/s rear-ended one already slowed to about 10 m/s for the queue (seed `..13`, s 3760). If this appears in run 3 it is a failure and goes to the user.

**Run 3.** All of P1-P7 once, then R1, R2, mixed once each, the 6A re-judgement and the audit.

**Stop.** **Any preregistered check that fails after this amendment goes to the user. No further amendment without asking.**

## 11. Amendment 3 (Opus, 2026-11-05): gentle braking for the pit entry

**Authority.** Run 3's races failed, so the decision went to the user, whose words (relayed): "修正を追加する". It is limited to the one change below. **Criteria and seeds of section 7 are unchanged.**

**Trigger and evidence.** R1, R2 and mixed failed criterion 6 (R2 and mixed also 1b and 12), `docs/evidence/phase-6b/races-run3.txt`. In the read-only replay of R2 (`diag-failure3.txt`) cars in far boxes reach s 3735 at 33-36 m/s, because only the line's cap binds them and its profile brakes at the car's limit. Six of them run wide to t 19-28 and enter the zone at 18-23 m/s.

**Change (exactly this).** The pit line's station cap gains an approach ramp: before the cap zone the cap is `sqrt(cap_mps^2 + 2 a d)`, with `d` the distance to the zone and `a = entry_decel_mps2 = 8.0` m/s^2 (`PitLaneDef::cap_at`), for every box and every spec. The profile generator takes it as it takes the cap today. The asset gains the field. The constant may change only on exploration seeds before run 4, labelled here.

**Exploration before run 4 (labelled, `8.0` unchanged).** On seeds `0x6B0E_0011..13` (12 cars) the three small races have 0 contacts, 0 violations and every stop done, including seed `..13`'s earlier pile-up. On `0x6B0E_0021` (24 cars, to tick 110000) no `Speeding` is recorded, but **a separate cause blocks the lane, not touched here because it is out of this amendment's scope**: car 16, braked in the lane just before its box, enters the bay too fast, reaches t 21.5, REJOIN takes over and steers it back, the pit machine's `Hold` latches, and it stands at t 17.1 forever. It is not in the box, so it is never serviced, and the queue behind it stops. If it appears in run 4 it is a failure and goes to the user; if not, the audit is told.

**Added after the fact, labelled.** Fixture **P8 far box**: gt_proto_a, solo, the only box moved to the last box's position (s 27), stops on lap 3 and on lap 18, with the P1 gates. It does not replace or change P1-P7, and it was written after run 3's races failed.

**Run 4.** P1-P7 once each and P8, then R1, R2, mixed once each, and the perf row measured apart from the races. The audit follows if they pass.

**Stop.** **Any preregistered check that fails after this amendment goes to the user, with no further amendment**, together with Opus's view of the entry design as a whole.
