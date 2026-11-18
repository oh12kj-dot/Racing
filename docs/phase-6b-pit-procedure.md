# Phase 6B — Pit procedure: Design Contract (Opus, 2026-11-05)

Current-state contract for the whole stop, from lane to box and back. Written by an Opus specialist who did not write the code. Evidence read: `docs/phase-6b-results.md`, `docs/evidence/phase-6b/`, code at 02b4965 (behaviour of 0df75d8).

**Replaces in `docs/phase-6b-pits.md`:** section 4 (Driver), section 6's release, `in box` and violation rules, section 7's fixtures-and-races acceptance as the 6B gate, section 9 items 2 and 3 (release gate wording stays as amended by 10.2; item 3's filter is removed). **Stays in force:** sections 1-3, 5, section 6's plan, window and DNF, section 8, 9 items 1 and 4, 10 items 1 and 3, 11 (geometry, pit line, service, plan, exit give-way, limiter, entry ramp). The amendment count of that document no longer applies.

## 1. Verdict

**APPROVED WITH NOTES** (Opus gate, CLAUDE.md section 2).

- **`crates/sim-driver/**`: unfrozen for sections 5-7 of this contract only:** `pit.rs`, the pit branches of `driver.rs`, `Rejoin::end_episode` made `pub(crate)`, one `Controller::sync_steer` used only under a pit call. Rejoin's law, the Controller's law and the safety layer's law do not change.
- **`crates/sim-vehicle/**`: no change is needed and none is approved.** Service already pauses without reset (section 5 of the old contract).
- Binding notes:
  1. **Off path is bitwise.** No pit lane, or no pit call: no new arithmetic; no golden re-frozen. A changed existing golden is a bug. C8 guards it.
  2. Invariants 1-8 hold. The AI outputs controls only. `World::withdraw` (section 8) writes no `VehicleState`.
  3. Classification stays `(laps, s)` only. Violations and outcomes are recorded, never applied to the order.
  4. sim-race depends only on sim-math and sim-track. It receives positions, never Driver state.

## 2. Objective and non-goals

**Objective.** Every stop ends, with a recorded outcome, whatever happens in the box area, and no car stands forever on the lane or blocks it. Normal stops stay as they are: entry speed, service, release, exit give-way and limiter work and are not redesigned.

**Non-goals.** Overtaking v2, the deep low-speed slide, strategy and a second stop (6C), penalties applied to the order, reversing, crew visuals, damage. The entry road's remaining wide runs (s 3748-3778) are judged by 1b and not touched.

**Must preserve.** P1-P8 gates; every race criterion except the rows labelled in section 11; the plan's draws; the pit line and overlay.

## 3. The four questions

**Q1. Is the lack of a recovery path the real flaw? Yes, but it is two defects, and "recovery" should not mean a manoeuvre.** (a) `Hold` latches on `d <= 0.25` with no look at `t`, so a car can "arrive" at t 17.1 on the lane. (b) Driver and race control each judge the stop by a separate rule (latch against a 2.5 m tolerance), and nothing ends a stop that the two disagree on. A car off its mark should do what a real one does when it cannot be repositioned: **be served where it stands if that is inside its own box and clear of the lane, and otherwise leave unserved.** No re-aim manoeuvre and no reversing. They add a phase and a new failure mode for a rare event. Applied to the evidence: R2 car 18 (2.7 m past, t 20.4) is served off-mark; car 16, standing at d 2.9, t 21.5 on `0x6B0E_0021`, rolls on under the tracker and stops inside its box, on or off mark, instead of being steered onto the lane by REJOIN.

**Q2. Too many owners? Yes.** Pursuit overwrites the Controller's steering while the Controller's own steering state runs on (`prev_steer`, `steer_filt`, `delta_hat`), so the hand-back at d = -20 is a step; this is the leading explanation of the exit weave (t 14.2 -> 17.0, car 16 at 8-10 m/s, then contact). REJOIN can also take the car inside the bay and work against the machine. Fix: one lateral owner per stretch (section 6), a hand-back only once converged, and REJOIN off in the box area. The safety layer's brake stays on everywhere: it may always slow a car, and it never steers there.

**Q3. Are parked cars effectively invisible? Yes.** `parked_in_bay` removes any slow car near the box line from the assessment for every pit-called car, whatever it is doing. It solved a deadlock by blinding the driver. A driver should see a parked car always and disregard it only when his own predicted path clears it (section 7.3).

**Q4. Is coverage too narrow? Yes.** No fixture has a car pass or leave next to parked neighbours in every box, on worn tyres, or from an off-mark pose; the one failure that matters was found by exploration. Section 10 gives the sweep. Also, the old race criteria did not count pit-area contact at all (car 18's displacement passed criterion 2), so a row is added.

**Another finding, not asked.** On `0x6B0E_0021` car 16 is at s 4048.87, t 18.06. A car parked in box 15 (s 4045, t ~20) would overlap it: 3.9 m apart along (under 4.72) and 1.94 m across (under 2.05). The pursuit's 7 m look-ahead cuts inside the bay path (t 16.84 at that station). Whether box 15 was occupied and whether this contact caused the jump to t 21.5 is not shown (30-60 tick trace). D1 decides; the shorter look-ahead and lower turn-in speed in section 6 are justified by the geometry either way.

## 4. Real pit lanes, and what this model takes from them

Marked **[sourced]** where a retrieved document supports it, otherwise **[memory]**: recalled, not checked, treat as approximate. **No sourced stop-level incident rate was found; the rates below are my order-of-magnitude estimates.**

| Real practice | Status | Model |
|---|---|---|
| Limit set per series and venue: GTWC Europe event notes 50 km/h, GTWC Australia 40 km/h [sourced]; F1 usually 80, 60 at tight venues [memory]. Limiter is a driver-pressed device | Speeding happens: GTWC notices show 50.1 and 58.7 km/h cases [sourced] | 60 km/h and a hard limiter that needs no button, so speeding stays 0 |
| Fast lane by the wall and a working lane by the garages; work only in the working lane; no stopping in the fast lane except emergencies [memory, F1 wording] | | t 15 fast lane; bays are the working area. A stop is valid only clear of the lane |
| Team releases the car; unsafe release is penalised, time penalties since 2019 even with no gain, some cases a fine instead [sourced]. Miami 2024: a release that collided, 10 s [sourced] | Several decisions in a typical F1 season [estimate] | Crew gate; recorded, never applied |
| A car must be serviced in its pit stop position. Qatar 2025: a car at the end of its box was penalised (stop-go), so the position matters [sourced] | Overshoots are seen a few times a season in F1; crew push back [memory] | Crew cannot push here: off-mark costs extra time, in its box only |
| Minimum stop time in GT: 61 s (GTWC Europe Pro-Am, some events), 90-125 s (Australia), varies [sourced] | | 25 s stationary stays (6C topic) |
| Stranded car: marshals or mechanics push it away, usually within a minute or two [memory]; others pass slowly on the free side [memory] | Rare [estimate] | Bypass and `withdraw` (section 8) |

**Estimated per-stop rates (my judgement, wide uncertainty, about a factor of 3 either way):** F1 has about 800 race stops per season [estimate]. Unsafe-release decisions about 0.3-1%; car-to-car contact in the lane about 0.1-0.5%; visible off-mark stops about 1-3%; a stop abandoned or left unserved under 0.5%; a car stranded on the lane under 0.1%. GT crews and tight boxes are likely no better.

Consequence: over 216 stops (section 10), about 1 unsafe release and about 0.5 contacts are expected, so zero is plausible and no lower bound is set. The gates are upper limits, somewhat above the real range because this model has no crew to fix a stop.

**Sourced update (2026-11-18, 6B Open 5).** Two of these numbers now have sources.
- **Stops per season:** 890 stops in F1 2023, "for tire changes or repairs" ([Motorsinside](https://www.motorsinside.com/en/f1/news/32715-pit-stops-in-2023-in-numbers)) [sourced]. Its scope is the Grands Prix; whether sprints are included is not stated.
- **Unsafe-release rulings:** counted from the dated stewards' list at [timepenalty.com](https://timepenalty.com/offence/unsafe-release) [sourced; the per-season totals are my count of the list]:
  - 2021: 2; 2022: 9; 2023: 8; 2024: 13.
  - These include fines, reprimands and no further action, not only penalties.
  - The list gives only the Grand Prix, not the session, so some are from practice or qualifying.
- **So the 2023 rate is at most 8 / 890, about 0.9% of race stops,** and the race-only rate is lower by an unknown share. That fits the estimate above (0.3-1%).
- **The other rates** (contact in the lane, off-mark, unserved, stranded) **remain estimates.** No sourced count was found.

**What this says about the model.** The latest design-2 run had 576 stops and 0 unsafe releases, 0 pit contacts and 0 off-mark stops.
- At a race-only rate of 0.3%, 0 unsafe releases in 576 stops has a probability of about 18%. At 0.9% it is about 0.6%.
- So zero is plausible only if most rulings are outside races. The crew gate never releases into traffic, which is cleaner than real crews.
- This is a realism gap, not a defect. Adding crew errors would be a new feature, and that is the user's decision. No change is made here.

## 5. Interfaces

**sim-track, `PitLaneDef` (one definition, used by Driver and race control):**
```rust
pub enum BoxClass { OnMark, OffMark, Outside }
pub fn box_class(&self, s: f64, t: f64, box_s: f64, length: f64) -> BoxClass;
```
`ds` signed `s - box_s`, `dt = t - box_t`. OnMark: `|ds| <= 1.0`, `|dt| <= 0.75`. OffMark: `|ds| <= 5.0`, `t` in `[17.5, 22.5]` (expressed as `box_t - 2.5`, `box_t + bay_half_width`). Otherwise Outside.

**sim-race, `PitControl`:**
```rust
pub enum StopOutcome { Served, ServedOffMark, Unserved }
pub fn outcome(&self, i: usize) -> Option<StopOutcome>;
pub fn forced_release(&self, i: usize) -> bool;
pub fn wants_retire(&self, i: usize) -> bool;
```
`PitPlan` gains `box_index: Vec<u32>` (`for_field` sets `i`, so nothing moves; fixtures set any box). `PitViolation` gains `StopUnserved`. `stops()` counts a stop that ended Served or ServedOffMark, as today; `PitCarInput` is unchanged.

**sim-race, `RaceControl`:** `hold_progress(i, s, tick)`: marks the car as having progressed. The wiring calls it each tick for a car holding a pit call, so the 60 s stall rule does not apply to it (the deadlines of section 7.2 do).

**sim-driver:** `PitInstruction` unchanged. `Controller::sync_steer(applied)`: sets `prev_steer`, `steer_filt` to the applied value, and `delta_hat` from it; called only while the bay tracker owns the steering.

**sim-core:** `World::withdraw(id)`, `World::is_withdrawn(id)` (section 8).

## 6. Ownership by stretch

`d` = distance to the box along `s` (positive before). "Box area" = Approach with `-5 <= d <= 20`, Hold, and Leave until hand-back.

| Stretch | Lateral owner | Speed | REJOIN | Safety layer | Other |
|---|---|---|---|---|---|
| Entry road, called | Planner/Controller on pit line | Line cap with ramp | Active | Full | As today |
| Lane, `d > 20`, and past the box after hand-back to s 120 | Planner/Controller; bypass offset | Limiter; box cap below | Active | Full | |
| Approach, `0 <= d <= 20` | **Bay tracker** | Box cap, turn-in cap | **Off** | Brake only | Parked rule 7.3 |
| Approach, `-5 <= d < 0` (passed the line, not stopped) | Bay tracker | Creep 1.5 m/s | Off | Brake only | Ends in Hold, or Leave at `d < -5` |
| Hold | None: `STATIONARY_HOLD` | 0 | Off | None | Hold wins all |
| Leave to hand-back | **Bay tracker** | Cap 8 m/s, limiter | Off | Brake only | Hand-back rule below |
| Exit road | Planner/Controller, give-way | As today | Active | Full | As today |

- REJOIN off means `rejoin.update` is not called; on the tick the box area begins, an active episode is ended with `end_episode`. A spun car in the box area needs no other law: the tracker's bearing law works from any pose at low speed.
- Avoidance and side clearance run but their lateral output is overwritten in the tracker's stretches, as it is today.

**Tracker.** It reads the `stabilise` self state (0.08 s) rather than the delayed preview state (0.25 s, about 1.5-2.5 m at these speeds). Look-ahead `max(4.0, 0.6 v)`. Same bay path, `BAY_LENGTH_M = 20`. In Leave it pursues `offset_at` for `d < 0` and, past the path or when released before the box (`d >= 0`), the lane.

**Hand-back (Leave -> Controller).** When `|t - lane_t| <= 0.4` and `|psi| <= 0.07 rad` for 15 ticks, or at `d < -45`, or when the bypass (7.4) triggers. `sync_steer` runs every tick the tracker owns the steering, subject to D2.

## 7. Behaviour

### 7.1 Driver machine (three phases, as now)

- **Approach -> Hold:** either `d <= 0.25` and `box_class != Outside`; or `v < 0.3` for 60 consecutive ticks and `box_class != Outside`.
- **Approach -> Leave:** `d < -5`, or `released`.
- **Hold -> Leave:** `released`. Displacement does not leave Hold; race control decides.
- **Caps in Approach:** `min(sqrt(2 * 2.5 * d), 6.0)` for `0 <= d <= 20`; `sqrt(6^2 + 2 * 2.5 * (d - 20))` for `d > 20`, floor as today; 1.5 for `d < 0`. Driver uses truth `s`, `t`, `speed`, as `update` already does for `s`.

### 7.2 Race control: every stop ends

In `Called`, each tick, using `box_class`:

| Condition | Action |
|---|---|
| Stationary and OnMark or OffMark | Counts as stationary; service requested as today |
| Service done, `stationary >= min_stationary_s` (+3 s if OffMark on this tick), lane clear | Release. Outcome Served (OnMark) or ServedOffMark (OffMark) |
| Stationary, `|ds| <= 5`, Outside, for 5 s | `StoppedOutsideBox` and `StopUnserved`; release; outcome Unserved |
| `ds > 5` (past the box) while Called | `StopUnserved`; release; outcome Unserved |
| 180 s after first entering the limit zone, not released | Release at once, ignoring the lane gate; `forced_release`. Outcome by service state: done -> Served or ServedOffMark by class; else Unserved with `StopUnserved` |

In `Released`: if the car has moved under 0.5 m along `s` for 60 s, `wants_retire`. The wiring calls `rc.retire(i)` and logs reason `PitStuck`. Standing in a queue before the box is no longer `StoppedOutsideBox` (labelled, section 11); it is bounded by 7.4 and the 180 s deadline, and judged by F2.

Total bound for any car: 180 + 60 + 60 s (section 8). A service left pending after Unserved does nothing further: the car does not stop again.

### 7.3 Parked cars

Remove `parked_in_bay`. Every car is in the assessment unless all of these hold, tested per car with a pit call in the box area or on the lane:

- `|c.s_dot| < 0.5` and `|c.t - box_t| <= 2.5`;
- with `T = min(2.0, c.ds / max(v, 0.5))` for `c.ds > 0` and ego lateral rate `t_dot = v sin(psi)`: `|c.t - (ego_t + t_dot * T)| - (ego_hw + c_hw) >= 0.25` **and** the same with `T = 0`.

Rationale: a car moving along the lane or leaving its bay on the path still ignores it; a car swinging towards it brakes. A car stopped behind a parked neighbour inside its own bay is in no one's way, and the neighbour leaves within about 40 s; a car on the lane is handled by 7.4.

### 7.4 Lane bypass (standing car ahead)

**Pre-registration corrections (labelled, from exploration `0x6B0E_0031`, implementer's findings, for the audit to judge).**

- **Stand-off.** A car in the zone slows for a standing car in the lane's band within 60 m, to keep 8 m of bumper gap (`sqrt(2 * 2.5 * gap)`). Without room it cannot turn past: from the safety layer's short standing gap the bypass hit the dead car (P10 t 15).
- **Release gate.** Amendment 2's "a released car counts as moving" is limited to 5 s after its release. Otherwise a released car that stands, waiting for the parked car ahead, holds that car's release, and each waits for the other (P10 t 20).
- **Parked rule (7.3).** On the bay path and within 0.5 m of it, **the path decides**: the car is disregarded if the path's nearest point during body overlap clears it by 0.25 m. Elsewhere the rule below applies, with its `T` running to the bodies' overlap, and the present lateral test only within 1 m of overlap. As written, the `T = 0` test at any distance stopped a car on its path at t 17.83, 6.4 m from a neighbour at t 19.86, for good.
- **Bypass steering.** The contract had this through the scenario offset. An offset path is parametrised by `s`, so it cannot move a standing car, and the safety layer holds it behind the obstacle: in P10 every follower waited 180 s and left unserved. So the **bay tracker** steers the bypass (the table in section 6 is amended for this stretch), the latched car leaves the assessment, the cap is 3 m/s until beside it (clearance 0.25 m) and 8 m/s after, and past it the tracker returns to the lane (within 0.4 m) before the Controller takes over. Trigger, side and end are as written. `sync_steer` runs here as well. The approach, `d <= 20`, ends a bypass.

- **Trigger:** car has a pit call, is in the limit zone, in Approach with `d > 20` or in Leave, has been under 1.0 m/s for 5 s (300 ticks), and a perceived car under 0.5 m/s is ahead within 25 m with `|c.t - lane_t| < ego_hw + c_hw + 0.5`.
- **Offset:** to the right of it if `c.t >= lane_t - 0.5`: `t_target = c.t - (ego_hw + c_hw + 0.6)`; else to the left: `c.t + (ego_hw + c_hw + 0.6)`. Clamp `t_target` to `[lane_t - lane_half_width + ego_hw, box_t + bay_half_width - ego_hw]`. Offset = `t_target - lane_t`.
- **Speed:** cap 8 m/s while active.
- **End:** when that car's `ds < -(sum of half lengths + 2 m)`. Latched on that car's id.

The 5 s wait means normal queuing behind a car turning in stays a queue. A car in Approach with `d <= 20` behind a standing car does not bypass: it waits, bounded by the 180 s deadline, and then leaves through Leave, where the bypass applies.

## 8. Retired cars on the pit surface

No car can be moved by writing state, and sim has no push. What is done:

- **While it stands** (up to 60 s): it holds `STATIONARY_HOLD` as any retired car; called cars pass by 7.4. Its body cannot close a 7 m lane unless it stands across it.
- **After 60 s on `PitLane` surface: marshals have cleared it.** The wiring calls `World::withdraw(id)`, for any retired car, called or not, whose centre is on `SurfaceKind::PitLane`. A withdrawn car stays in `vehicles` and is still stepped, held. It is skipped in the contact and wake pairs (a mask parameter; all false is the existing path), and `NeighbourTruth` gains `withdrawn: bool` so perception drops it while the snapshot stays complete. `is_withdrawn` is for rendering, which must hide it (a note for the view layer, no work here).
- Beached cars on gravel are not affected: they are never on the overlay. Retired cars elsewhere on the circuit are unchanged.

60 s is a judgement from memory of real recoveries, and it is what the pit stall rule already allowed.

## 9. Constants

| Constant | Value | Reason |
|---|---|---|
| OnMark `ds`, `dt` | 1.0, 0.75 m | P1's `ds` gate; run 4 stops were within 0.5 across |
| OffMark `ds` | 5.0 m | Box half length 7.5 less half a car, 2.36 |
| OffMark `t` low | 17.5 | Lane car's edge 16.03 plus a car's half width and 0.4 m |
| OffMark extra | 3 s | Crew moves equipment; a guess of the real cost, stated as such |
| Turn-in cap | 6 m/s | Bay path's peak curvature 0.075 1/m: about 2.7 m/s^2 lateral, leaving grip for braking on worn tyres. Was 10 m/s, 7.5 m/s^2 |
| Tracker look-ahead | `max(4.0, 0.6 v)` | 7 m cuts inside by over 1 m where the neighbour clearance is about 0.3 m |
| Creep past the line | 1.5 m/s | Reach `t` in a few metres, at no risk |
| Stop dwell | 60 ticks | A brief safety stop is not a stop |
| Outside timer | 5 s | The existing violation's time |
| Stop deadline | 180 s | Run 4's longest stationary is about 36 s, plus about 30 s of zone; far from normal |
| Stuck after release | 60 s | The stall rule's value |
| Bypass wait, range, margin, cap | 5 s, 25 m, 0.6 m, 8 m/s | Longer than a normal turn-in; lane fits two cars |
| Parked clearance | 0.25 m | Bay path's own margin to a neighbour is about 0.3-0.6 m |

Constants in this table may change only from exploration seeds, before the preregistered run, each change labelled here. Not after.

## 10. Implementation order and preregistered acceptance

### 10.1 Diagnostics first (read-only, seen seeds, before any behaviour change)

| id | Run | Question | Effect |
|---|---|---|---|
| D1 | `0x6B0E_0021`, ticks 96300-96800, every tick | Car 16: `psi`, steer, brake, rear slip, REJOIN entry reason (`d_in` or `spun`), `bodies_overlap` with any car, who is in boxes 15 and 17. Did it touch a parked car? | Recorded in `docs/evidence/phase-6b/` |
| D2 | R2, ticks 98250-98430, every tick | Car 16: applied steer against the Controller's raw and state values. Is there a step at the hand-back? | If refuted: drop `sync_steer` only, labelled. Convergent hand-back stays |
| D3 | Mixed, ticks 110200-110600, every tick | Section 13 | Label for car 7 |

A D result that contradicts another mechanism here uses the one amendment.

**Results (read-only, code 02b4965 plus diagnostics; `docs/evidence/phase-6b/diag-procedure-d1-d3.txt`). None contradicts a mechanism here, so the amendment is not used.**

- **D1:** car 16 touched nobody (first touch at tick 96703, later, with car 2). Box 15 was occupied (t 20.17), and the pose did not overlap it. It turned in at 9.7 m/s, heading reached 1.0 rad, rear slip above 1, it ran to t 21.5, and REJOIN entered on heading (-1.1 rad, 0.16 m/s). The Controller's own state sat at full opposite lock meanwhile. **So the "another finding" of section 3 is refuted as a cause; the cap and look-ahead stay on the speed and heading evidence.**
- **D2:** confirmed. At the hand-back (ticks 98362-98370) the applied steer jumps from -0.19 to +0.98, the Controller's stale state. Contact with car 18 at tick 98404 (`touch true`), 10.1 m/s. `sync_steer` stays. The inference in `phase-6b-results.md` is now observed.
- **D3:** section 13.

**Other pre-registration implementation notes (labelled).** `NeighbourTruth` has the `withdrawn` field as specified, with `Debug` written out so a car not withdrawn prints as before: the off-path digests fold that output (fixture 11 failed on the derived form, and passes unchanged without re-freezing). P10's dead car is called with `PitControl::call_now`, because a call gate at its station would call the followers too; P9 uses it too.

**Exploration before preregistration, on seen and exploration seeds (not evidence for acceptance).** `0x6B0E_0031`: S1 0 of 120 failed, 120 on mark; S2 0 of 44 failed; S2b, P9, P10, P11 pass. Races to tick 126000, `0x6B0E_0031`, `..32`, `..33` (mixed field) and `..21` (the seed that lost 19 of 24): all rows pass, 0 retired, 0 off-mark, 0 unserved, 0 contacts.

### 10.2 Seeds

- **Already seen, not held-out evidence:** `0x6B00_0001` (fixtures), `0x5C00_0001` (R1), `0x4900_0001` (R2, mixed), `0x6B0E_0001`, `0x6B0E_0011..13`, `0x6B0E_0021`.
- **Exploration, free before the run:** the seen seeds above and `0x6B0E_0031..38`.
- **Acceptance, not to be run or replayed before the run:** `0x6B0A_0001..06` (T1-T6).
- **Named regression check REG:** `0x6B0E_0021`. Its earlier use as exploration is on record.

### 10.3 Unit (run with the workspace)

- U1 workspace bitwise, no re-freeze. Existing tests pass; a pit-path test whose stated rule this contract changes is updated and listed.
- `box_class`: each boundary, across S/F.
- Machine: Approach at `d <= 0.25` with `t = 17.1` does **not** Hold; at `t = 20` it does; `v < 0.3` for 59 ticks does not, 60 does; `d < -5` Leave; Hold stays when displaced.
- Control: each row of 7.2; off-mark +3 s; forced release at exactly 180 s; `wants_retire` at 60 s; no second outcome; `hold_progress` prevents the stall retire, and without it the stall rule works as before.
- Parked: a slow car in a bay is ignored on a clearing path, seen on a converging one, seen at `T = 0` overlap.
- Bypass: trigger needs the full 300 ticks; side choice; clamp; end.
- `withdraw`: masked out of contact, wake and perception; view stays complete; no mask -> bitwise.

### 10.4 Fixtures (`phase6b_fixtures.rs`, gt_proto_a unless stated, `0x6B00_0001`, one run each)

**P1-P8: gates unchanged.** New:

| id | Set-up | Criterion |
|---|---|---|
| S1 | Solo, every box 0-23, stop on lap 3 and lap 18; specs b, c, d every box on lap 18 (120 stops) | Each: 0 wheels outside limits from call to clear, zone max <= 16.667, 0 recoveries, 0 suspect, pit loss 45..80 s, Served or ServedOffMark. At least 118 of 120 OnMark. P1's 1.0 / 0.5 m reported |
| S2 | Box k = 1..22, lap 3 and lap 18, with cars held parked at their marks in boxes k-1 and k+1. **S2b:** k = 1, 11, 12, 22, lap 18, those neighbours held at `ds` +2.7 / -2.7, `t` 20 | S2: each ends Served or ServedOffMark, 0 contact ticks, 0 wheels outside, left within 60 s of service end. S2b: 0 contact ticks and the stop ends with any recorded outcome by the 180 s deadline. These neighbours intrude on the bay path (at d 7.6 the path is 1.6 m from them), so the driver must wait and may leave unserved; a real neighbour would have left |
| P9 off-mark poses | Called, spawned stationary at `(ds, t)`: `(+2.7, 20.4)`, `(-2.9, 21.5)`, `(+1.4, 17.1)`, `(-5.5, 20)`, `(+4.5, 18)`, `(0, 15)` | First and fifth: ServedOffMark. Second and fourth: Served or ServedOffMark. Third and sixth: any outcome, recorded. All: the stop ends within 95 s of the spawn plus the service time, the car completes the next lap, 0 retire, 0 wheels outside |
| P10 dead car | A car called and held by override in the zone, 40 m before the following cars' boxes: at t 15; at t 17.1; at t 20 (three runs). 3 following cars called | All following cars complete stops; 0 contacts; each passes within 30 s after first standing; zone max holds. The dead car: retired by 240 s, withdrawn by 300 s after zone entry; afterwards it takes part in no contact and no view |
| P11 weave guard | 2 cars: one released from box k, one parked at k+2; lap 18 | Trace of the first: `|t - 15| <= 1.0` for `d` from -20 to -60; 0 contact |

P10's third case tests the parked rule against an obstacle beside a path.

### 10.5 Races

R1, R2, mixed (original seeds, 60 min, 24 cars). T1-T4 (24 cars, R2 field, `race_default`), T5-T6 (mixed field): ticks 126000 (past the window's last call). REG: `0x6B0E_0021`, ticks 126000, R2 field. One run each. A stop still open when a T or REG run ends is a failure.

**Forbidden, per run, zero tolerance (name by name).**

| id | Event |
|---|---|
| F1 | A car holding a call with no recorded outcome at the end of the run (unless retired) |
| F2 | A car standing (v < 0.1) with `t < 17.5` in the limit zone for more than 60 s (a retired car: until it is withdrawn) |
| F3 | Invariant breach, non-finite state, Suspect crossing, recovery (1a's zero rows) |
| F4 | Non-determinism: T1 run a second time (the one extra run) gives a different digest |
| F5 | Speeding (section 11) |
| F6 | A contact with closing speed >= 12 m/s between cars on the pit surface |

**Existing criteria.** See section 11: all thresholds as written in the old section 7, on all 10 runs. R1 keeps its report-only rows.

**Rated rows (pool: T1-T6, R1, R2, mixed = 216 stops, plus per run). Fail if over the limit. REG is reported apart and has F1-F6, the criteria and its named check, no rated rows.**

| Row | Per run | Pool | Basis |
|---|---|---|---|
| ServedOffMark | <= 3 | <= 10 (4.6%) | Real about 1-3% |
| Unserved | <= 1 | <= 2 (0.9%) | Real under 0.5%; no crew here |
| UnsafeRelease | <= 1 | <= 2 (0.9%) | Real about 0.3-1% |
| Pit contact event (a car pair overlapping with at least one holding a call, on the pit surface; one event until 60 ticks clear) | <= 1 | <= 4 (1.9%) | Real about 0.1-0.5%, doubled for no crew and low-speed bay geometry; run 4 had 1 in 2 of 3 races |
| Forced release | <= 1 | <= 2 | Should be rare |

Report the T-only pool beside it. Rates are not expected to be above zero: no lower limit.

**REG named check.** 0 retired by the stall rule (was 19 of 24); every car a recorded outcome; F1-F6; C6's "lane" row; C7.

**Also required evidence, information only:** per-run outcome table per car, pit loss per car, contact list with pose, episodes classed by location, largest `|t - lane_t|` after hand-back.

**Perf:** pits-on 24-car step <= pits-off x 1.10, measured once alone (R2).

## 11. Existing race criteria, row by row

| Row | Status | Reason |
|---|---|---|
| 1a integrity | Unchanged | |
| 1b episodes | Unchanged. Exempt only as before | |
| 12 | Unchanged | |
| 2, 3, 4, 5 | Unchanged | |
| C6 every non-DNF car exactly 1 stop | **RELAXED, labelled:** exactly 1 ended stop with an outcome; Unserved counts as ended and is rated | The user's requirement: a stop may end unserved with a violation. Rated above |
| C6 called inside the window | Unchanged (MissedWindow: 0) | Race control's own rule |
| C6 0 violations: Speeding | **Unchanged: 0** (F5) | The limiter is a hard device; real speeding is a driver's button timing, not modelled |
| C6 0 violations: UnsafeRelease | **RELAXED, labelled:** rated | Real rate is not zero. Observed 0 in runs 3-4, so this is not relaxed to pass; a gate that a real series would fail is the wrong gate |
| C6 0 violations: StoppedOutsideBox | **NARROWED, labelled:** only near the box (7.2), then Unserved, rated. A queue stand is judged by F2 | Standing in a queue is not an offence anywhere; the old row could only pass if queues were short. New: `StopUnserved` is counted the same way |
| C6 no uncalled car on the overlay > 2 s | Unchanged, except a withdrawn car is exempt (labelled) | A withdrawn car is gone |
| C7 at most 3, each with a Beached record | **Unchanged** | A `PitStuck` retire in a race is a failure. The path exists for P10 and for safety |
| C8 isolation | Unchanged | R2 hashes equal pits-off at every sample before the first call |
| Perf | Unchanged | |
| Pit contact | **New, tightening** | Not counted before |

## 12. Stop rule and order of work

1. D1-D3. Exploration as wanted.
2. **Preregister:** commit this contract and any labelled constant changes, the new fixtures and rows, before any acceptance seed runs. After that nothing in sections 9-11 changes.
3. Run: workspace, P1-P8, S1, S2, P9-P11, then R1, R2, mixed, T1-T6, REG, perf.
4. **Failure 1 (any preregistered check): one Opus amendment. Failure 2: back to the user. No third.** The count is new for this contract and starts at 0. After a fail, a rerun runs everything from the failed set forward, on the same seeds, labelled, and T seeds are then seen: the amendment names two further unseen seeds `0x6B0A_0007..08`, added to the pool at 24 stops each, pool limits being the table's percentages rounded down.
5. **After passing, one independent Opus audit** (frozen area): diff, this contract, evidence. Findings: Opus -> Sonnet fix -> Sonnet verify.
6. Update `docs/phase-6b-results.md`, `HANDOFF.md`, `TODO.md`.

**Recommended effort:** Sonnet `high`. The design is settled, but low-speed vehicle behaviour under handovers is hard to debug.

## 13. Task: mixed car 7

**Open: at 64.8 m/s it brakes in `Avoiding` at s ~900, leaves at s 917, stops 117 m off.** s 917 is 97 m past where a pit call ends (s 820). Tick 110400 is within reach of late-called cars' out-laps, so a car on cold tyres, or still holding off the line, is a reasonable suspect. That is a lead, not a finding.

**D3 (replay of mixed, read-only).** At ticks 110300-110480, every tick, list each car within 300 m ahead of car 7: `s, t, v`, pit state, ticks since release, fit age, mode. Print car 7's `lead`, `v_safe`, `v_safe_car`, Avoidance's target.

**Label:**
- **PIT-RELATED** if the car 7 reacts to holds a call, or was released within the last 120 s.
- **NOT PIT-RELATED** if it reacts to a car with neither, or to none.
- Otherwise **OPEN**.

**Result: PIT-RELATED (known out-lap interaction, not fixed here).** Car 7 reacts to car 15, released at tick 108389, 34 s earlier, on its out-lap. Car 15 is at s 858, t -3.13, 57 m/s, 3.5 m off the line and moving onto it, with car 7 6 m behind at 65 m/s on the line. Touch at tick 110430, s 887. Car 7 brakes from tick 110420 and leaves at s 917. **Reading, not proven:** s 858 is just past the call's end at s 820, where the exit give-way's offset ends and the car returns to the line with nothing looking behind it. For the audit.

It is not fixed under this contract in any case: it passes 1b and 12, and a fix would belong to the driver's high-speed avoidance. If PIT-RELATED, it goes in the results as a known out-lap interaction and to the audit. Also report any episode over 8 m within 500 m after s 520 in all 10 runs with the same labels, so one case can be read against the others.

## Sources for section 4

- [Qatar 2025, car 87, released in an unsafe condition](https://www.fia.com/system/files/decision-document/2025_qatar_grand_prix_-_infringement_-_car_87_-_released_in_an_unsafe_condition.pdf)
- [Miami 2024, car 31, unsafe release](https://Www.fia.com/sites/default/files/decision-document/2024%20Miami%20Grand%20Prix%20-%20Infringement%20-%20Car%2031%20-%20Unsafe%20release.pdf)
- [Autosport: unsafe releases to be punished with time penalties](https://www.autosport.com/f1/news/145134/unsafe-releases-to-be-punished-with-time-penalties)
- [GTWC Europe, Valencia briefing notes](https://www.gt-world-challenge-europe.com/documents/notice/6644/Briefing+Notes+Valencia+V2.pdf), [Barcelona briefing notes](https://www.gt-world-challenge-europe.com/documents/notice/4519/Briefing+Notes+Barcelona.pdf)
- [GTWC Australia bulletin](https://www.gt-world-challenge-australia.com/documents/notice/60/GT3+Bulletin+1.pdf)
- [GTWC Europe, speeding in the pit lane, 2026](https://api.gt-world-challenge-europe.com/documents/notice/10764/notice-board_8-speeding-in-the-pit-lane_document-number-563_6a4011b85e5fd9b1fd23ec3e_27062026-18-08-56.pdf)

## 14. Amendment 1 of this contract (Opus, 2026-11-06): the one amendment after failure 1

**Trigger.** Run on f210d62: P1-P8, S1, S2, S2b, P9-P11 pass. R1, R2, T1-T3, T5, T6 and REG pass every row. The pool passes: 216 stops, all Served on mark, 0 pit contacts, 0 unsafe releases, 0 forced; F4 digest equal; C8 passes (1554 samples through tick 93180; first call tick 92363-92400). **Failed:** mixed 1b (car 0, s 899, 86.2 s) and criterion 4 (113 monitor events, following from it); T4 criterion 2 (1 rear-end tick, from car 5 s 1119). `docs/evidence/phase-6b/proc-races-run1.txt`.

**Evidence (read-only replays, `diag-procedure-failure1.txt`).** The same event three times, also mixed car 7 of the previous run (section 13):
- T4: car 11, released 37 s earlier, holds the exit give-way's offset at t -2.7, 58 m/s, s 812-831. A car on the line closes from 6 m behind at 65 m/s (car 5). The call ends at s 820, the offset ends, car 11 returns to the line in `FreeAir`. Touch at tick 110254, s 864, t -4.2 against -6.4. Car 5 leaves.
- Mixed: car 2 and car 0, the same at s 861, ticks 108800.

So **section 13's reading is observed, and the exit give-way (old contract 10.1) stops looking at the wrong time.** It is an issue of this phase and of the procedure "from lane to box and back", not of the driver's high-speed avoidance.

**Change (exactly this).** If the give-way is holding the car when the pit call ends, it **goes on after the call**, with the same conflict test, offset and lift, until no conflict remains or for at most 20 s, then the car returns to the line as usual. The state lives in `PitMachine`; a car that never held a call runs no new arithmetic (C8, goldens). The call's end at s 820 is unchanged.

**Not changed:** every threshold, seed and fixture of sections 9-11. No row is relaxed.

**Rerun (section 12.4).** Everything, labelled run 2: workspace, P1-P8, S1, S2, S2b, P9-P11, R1, R2, mixed, T1-T6, REG, F4, and the perf row. **New unseen seeds:** T7 `0x6B0A_0007` (R2 field), T8 `0x6B0A_0008` (mixed field), which enter the pool. Pool of 264 stops, the table's percentages rounded down: ServedOffMark <= 12, Unserved <= 2, UnsafeRelease <= 2, pit contact <= 5, forced <= 2. **T1-T6, R1, R2 and mixed are seen seeds in this rerun.**

**Stop.** **Any preregistered check that fails in run 2 goes to the user. No further amendment without asking.**

**Correction after run 2.** The reading in this section's evidence ("the call ends at s 820, the offset ends") was wrong, and the change did not act on the failure. The give-way had already let go at about s 800: its 3 s preview found the path clear of the other car. See `docs/phase-6b-results.md`. Failure 2 went to the user.

## 15. Amendment 2 of this contract (Opus, 2026-11-06): allowed by the user after failure 2

**Authority.** Failure 2 went to the user, whose words: "修正して再実行". It is limited to the one change below.

**Evidence.** `docs/evidence/phase-6b/diag-procedure-failure2.txt`: in T4 the give-way holds from at least s 530 and lets go at about s 800, with the other car 6 m behind, because its test looks only at the pit line 3 s ahead (s 986), where the racing line is moving away.

**Change (exactly this).** The exit give-way's third condition (old contract 10, item 1) looks along the whole path: the pit line **anywhere from the car to 3 s ahead** comes within 4 m of the other car. Sampled every 10 m. Everything else of the give-way is unchanged, including section 14.

**Not changed:** every threshold, seed and fixture of sections 9-11. No row is relaxed.

**Pre-run check:** read-only replays of T4 and mixed (seen seeds) show the car still holding at s 860.

**Rerun, labelled run 3.** Everything: workspace, P1-P8, S1, S2, S2b, P9-P11, R1, R2, mixed, T1-T8, REG, F4, perf. **New unseen seeds:** T9 `0x6B0A_0009` (R2 field), T10 `0x6B0A_000A` (mixed field), in the pool. Pool of 312 stops, the table's percentages rounded down: ServedOffMark <= 14, Unserved <= 2, UnsafeRelease <= 2, pit contact <= 5, forced <= 2. T1-T8 and R1, R2, mixed are seen seeds.

**Stop.** **Any preregistered check that fails in run 3 goes to the user. No further amendment without asking.** After a pass, one independent Opus audit.

**Result of run 3.** Mixed and T4 pass. T8 fails criterion 2 by one light contact. It went to the user, no further amendment. See `docs/phase-6b-results.md`.

**Decision.** The user accepted 6B with notes (2026-11-06), T8 recorded as failed. Audit APPROVED WITH NOTES. Open items in `docs/phase-6b-results.md`. In section 14, Amendment 1's code acts only with the white-line guard not tripping.

## 16. Fixes of the audit's three heaviest notes (Opus, 2026-11-06, at the user's request)

**Authority.** The user's words: "3件を修正". Limited to the three changes below. Written by the session that wrote the code, so it is **not an independent design**; section 16.6 requires an independent audit.

### 16.1 The white-line guard ends the give-way with a live conflict

**Evidence.** `diag-procedure-t8-guard.txt`: at T8 tick 104588 the hold ends with the other car 6.9 m ahead. **Change.** The guard keeps its meaning only on the road (`PitLaneDef::on_road`): there the road is apart from the track. Past the road it never ends the hold: the offset becomes `clamp(width_left - line_t, 0, 4)`, equal to 4 m wherever the old guard passed, and continuous at the old guard's edge. Nothing else of the give-way changes.

**Falsifier.** In a T8 replay the hold goes on past tick 104588 until the conflict ends. If it does not, the guard was not the cause (the record says timing and elimination), and this goes to the user.

**Known limit, not fixed.** The offset is taken at the car, the target ahead of it, so a line swinging left can carry the car somewhat past the white line, as in the old trace (t 7.45 against 7.0). Criteria 1b and 12 judge it.

### 16.2 The bypass's latch is not bounded

**Change.** The latch ends also when (a) the latched car moves at 1.0 m/s or more and is ahead of the bodies' overlap, or (b) the car leaves the limit zone, which also ends the return to the lane. A car moving alongside stays latched until (a), the existing end, or (b). In (b) the Controller has the car, which has been the case for the existing end too. **Corrects section 7.4's "End".**

### 16.3 A called car before the limit zone has no deadline

**Change.** A called car that has not entered the limit zone 180 s after its call `wants_retire`, by the wiring's existing path. It is not a forced release: released far before the box, the bay tracker would own the car on the track. It has no outcome; retired, it is `Dnf` (F1 exempts it).

**Corrects section 7.2's bound:** from the call to the zone at most 180 s, then retired. In the zone, 180 + 60 s, then retired. A retired car on the pit surface is withdrawn after 60 s. A retired car off it stays as any retired car on the circuit (section 8), and the bound is on the car's stop, not on the car's presence. A queue reaching back past the zone's start waits under this deadline; that is a judgement, a stop of 180 s before the zone having no sign in any run.

### 16.4 Preregistered acceptance

**New fixtures** (`phase6b_procedure.rs`, seed as 10.4):

| id | Set-up | Criterion |
|---|---|---|
| P12 | Car leaving box 8, a car standing on the lane 50 m on, called when the first is beside it (t < 14), so that it leaves along the lane | Back within 0.4 m of the lane within 10 s of the other moving; `|t - lane_t| <= 3.5` in the zone while called; 0 wheels outside while called; 0 contact; next lap completed; no retire. **Shown to fail with 16.2 taken out: 125 ticks outside, 6.96 m off the lane** |
| P13 | A called car held standing at s 3500 (track) and s 3770 (entry road) | Retired at 179.9-181 s; on the pit surface withdrawn by 241 s; off it not withdrawn; state `Dnf` |

**Races, labelled run 4.** Everything: workspace, P1-P8, S1, S2, S2b, P9-P13, R1, R2, mixed, T1-T10, REG, F4, perf. New unseen seeds: T11 `0x6B0A_000B` (R2 field), T12 `0x6B0A_000C` (mixed field), in the pool. Pool of 360 stops, the table's percentages rounded down: ServedOffMark <= 16, Unserved <= 3, UnsafeRelease <= 3, pit contact <= 6, forced <= 2 (a fixed count, as before). All other seeds are seen. **No row is relaxed. T8's criterion 2 must pass; it failed in run 3.**

**Off path.** No call, or no pit lane: no new arithmetic. C8 and the goldens guard it.

### 16.5 Stop

**Any preregistered check that fails in run 4 goes to the user. No further amendment without asking.** The acceptance of 6B stands as it was; a failed run 4 means these fixes are not accepted, and it does not reopen the rest.

### 16.6 After the run

One independent Opus audit (frozen area): diff, this section, evidence.

### 16.7 Correction of 16.2 (b), after run 4's audit

**Evidence.** Run 4 passed every preregistered check. Its audit (APPROVED WITH NOTES) said 16.2 (b) can leave a car with no way past a car standing just past the zone's end, and a read-only probe of 6e21aa1 showed it: a car standing on the lane's line 2 m past `limit_end_s` is hit (55 contact ticks), and at 5 m and 10 m the leaving car stands behind it and retires by the stuck rule at about 119 s. With the clear taken out, the same four cases (0, 2, 5, 10 m) have no contact and no retire, and the lap is completed. **The fix made this worse. No race showed it: no car stood there.**

**Change.** Leaving the limit zone ends only the way back to the lane, not the latch. A latch ends by (a), by the existing end, or by the car going out of sight. **Corrects 16.2 (b).** A standing car stays latched past the zone until it is passed: a latch starts with it at most 25 m ahead, so this ends about 32 m past the zone, on the road.

**Corrected after run 5, by its recheck; no code changed.** This paragraph first said the latch was within the 60 s stuck bound. It is not: the stuck rule fires only below 0.5 m of progress in 60 s, so it never applies to a car moving at the bypass's cap. **Known limit:** a car moving alongside, speed-matched, on the exit road has no time bound on the latch; if its `t` falls below 14.5 (about 57 m past the zone) the target flips across it, with that car out of the assessment. Not seen in any run or fixture.

**New fixture P14.** A car standing on the lane's line at `limit_end_s` + 0, 2, 5, 10 m; a car leaves box 8: 0 contact, 0 wheels outside while called, no retire, next lap completed.

**Known limit, not changed.** At 15 m and 22 m the leaving car reaches the standing car past the zone, where no bypass starts, and it retires by the stuck rule at about 111 s, without contact. The probe gives the same with and without this change.

**Audit's finding 1, not changed.** On release the way back to the lane does not check the car that has just moved, which could close on it if the car is still alongside. Not reproduced: 21 probe cases over two set-ups, 0 contact, smallest lateral centre distance 1.56 m, car speed about 3 m/s at the moment of release. The audit's own scenario, up to 8 m/s and under 1 m of bumper gap, was not reached in them.

**Run 5.** Everything as in 16.4, with P14. No row is relaxed, the pool stays 360 stops with the same limits. **All seeds are seen, T11 and T12 included.** 16.5 applies to run 5. One bounded Opus recheck of this correction after the run.

## 17. The small open notes (Opus, 2026-11-18, at the user's request "3の小さいものを全て片付けて")

These rules close 6B Open 1, 2, 7, 8 and 10 (`phase-6b-results.md`) and 6C audit N4 (`phase-6c-results.md` item 11). Nothing here changes a fixture, a row or a threshold. Every rule is reached only in the situation its note names, so the races must not move. That is checked by digests, not assumed (17.6).

### 17.1 Bypass side and the parked-car path rule (Open 1, the two thin margins)

- **Side, with room.** The bypass side is chosen once, at the latch, by `bypass_side`. It is the usual side (below the car when `c.t >= lane_t - 0.5`), unless the clamped target leaves the bodies less than `BYPASS_BESIDE_M` (0.25 m) apart. Then it is the other side, if that side leaves them that far apart. With neither, nothing is latched: the stand-off keeps the car behind, and the stuck rule applies as before. This replaces the clamp that could leave up to 0.09 m of overlap for a car standing at t 14.5-14.59.
- **Path rule.** On the bay path the parked-car test (`path_clears`) adds the car's own deviation from its path toward the parked car, `max(0, ego_t - path_t)`, to the path's worst `t`. A car 0.4 m off its path toward a parked car no longer disregards it.

### 17.2 The way back checks the car it let go of (Open 7, run 4 audit finding 1)

On the way back to the lane after a latch ends, the aim is `way_back_t`. That is the lane, but never closer than `BYPASS_BESIDE_M` between the bodies to the car the latch let go of, while that car is alongside (centres within the half lengths plus `BYPASS_CLEAR_M`) and on the lane's side. The aim is never back past the car's own `t`. With no such car, the aim is the lane, as before. The memory of that car ends with the way back.

### 17.3 The exit-road latch (Open 8, the 16.7 known limit)

- **Side fixed at the latch** (17.1). A car that moves while latched cannot flip the target across itself.
- **Past the zone a moving latched car is let go of** (at or above `BYPASS_RELEASE_MPS`, wherever it is). It is then ordinary traffic, which the Controller assesses. Inside the zone the 16.2 rule is unchanged: a car moving alongside stays latched on its side. A standing car past the zone stays latched until passed (16.7). This bounds the latch on a speed-matched car alongside on the exit road.

### 17.4 Hold cap bound per Hold (6C audit N4)

- **Changed.** `hold_since` is cleared whenever the state is not Hold. A second Hold in one episode gets its own `HOLD_CAP_BOUND_S` instead of being released at once. The counter `hold_cap_releases` still counts episodes, not Holds (`hold_released` is reset at the episode's start).
- **Not changed, by decision:**
  - *The release still lifts the `Overlap` cap past 30 s.* That is the purpose of the hold bound (`phase-6c-hold-bound.md`: a car on the tail inside the overlap margin otherwise holds a slow cap with no end). Keeping the overlap cap fails its test `a_car_on_the_tail_does_not_hold_the_cap_past_the_bound`.
  - *A `Limited` cap past 30 s stays while the hold geometry does not fit.* Lifting it would let the car run at the offset faster than the offset fits, trading a slow car for an excursion. The car keeps 0.8 of its speed, not a stop, and the Hold still ends by the ordinary Return gates.

### 17.5 Closed without code (Open 2, 10)

- **Open 2.**
  - `psi_true` and `released_tick` were fixed in 743f25a and 851f9f0.
  - The `controller.rs` doc comment is in place (`sync_steer` and `steer_state` carry their own comments, and `gear` its own).
  - The read-only telemetry beyond the list stays: it is read-only.
  - `parked_clear` applying wherever a call is held stays. It needs a car standing within 2.5 m of the box row's `t`, which is off the circuit, so it cannot act on the track.
- **Open 10.** Done by B2 (851f9f0): the deadlines do not run while the race is held. `SafetyCar` and `RedFlag` are still unreachable.

### 17.6 Verification

- Unit tests (`pit.rs`):
  - the side choice, including the 14.6 case and no room on either side;
  - `way_back_t`;
  - the deviation term of the path rule (fails on the old code);
  - past the zone a moving car is let go of and the side stays fixed (fails on the old code, where the target flips and the latch holds).
- Workspace tests and session equivalence `0xe928535caac4a0de`.
- The 6B procedure fixtures S1, S2, S2b, P9-P14.
- The 26 races of acceptance design 2, compared digest by digest with the last accepted set: identical digests mean no accepted race moved. A moved digest is reported and judged as section 4 of CLAUDE.md says.

## 18. The exit give-way into a corner (Opus, 2026-11-18; 6B Open 13, the out-lap incidents)

**Evidence** (race 10 all, ticks 106106 and 106125, cars 5 and 19; read-only replay, traces reverted):
- Car 19 is on its out-lap (released at tick 104146). Its exit give-way is on because car 5 is behind it on the right, within reach.
- From s 1007 the give-way adds 4.0 m to the left as one Scenario transition (149 m long) into a left-hand corner. There the room left of the line falls to about 1.5 m, and the white line is at t 7.0.
- The Planner does not re-target a running Scenario transition (`planner.rs` "遷移中"), so the car is asked for line + 4 m, beyond the white line, through the corner. It cannot hold that: it slides about 5 m to the right in 1.2 s and touches car 5, which is alongside (0.016 m and 0.006 m deep).
- This is not the N1/N2 in-path family. It is the give-way sized by the room *at the car's station* only (`give_way_now`, section 16.1).

**Change** (the reach amended to 6 s in run 2, 18.1). Past the road, the give-way offset is `min(room here, least room over the 3 s preview)`, with `room = width_left - line_t` sampled every 10 m. That is the stretch the transition is driven over (`path_least_room`, the preview `path_lowest_t` already uses).
- Where the room does not narrow ahead, the offset is unchanged (test `with_more_room_than_the_offset_...`).
- The Planner rule is unchanged.

**Verification:**
- unit tests: the narrowing case now gives the least room over the preview, and failed on the old code;
- the workspace and the 6B procedure fixtures;
- the 26 races of design 2: digests are expected to move where a give-way meets a narrowing; every gate must pass, and the race 10 all contact is expected to go.

### 18.1 Runs

**Run 1** (least room over the 3 s preview): RUN PASS, 21 digests moved. The race 10 all contact stayed, shallower (0.008 m, was 0.016 m), and race 9 none was 0.024 m (was 0.037 m). That missed the expectation.

Evidence, from a replay of the new code with temporary prints (reverted):
- As the preview reached the narrowing, the offset shrank a little each tick (4.0, 3.874, ... 1.48).
- The first small drop started a transition (planner.rs "first change"), and every later drop was ignored ("遷移中"). So car 19 still aimed at about line + 3 m in the corner.

**Change for run 2:** the least room is taken over `GIVE_WAY_ROOM_REACH_S` = 6 s of road (the preview plus about a 3 s transition), so the first change already aims at the corner's least room.

**Run 2:** **RUN PASS.**

| check | run 2 | before (3eb5f64) |
|---|---|---|
| race 10 all, car 5-19 contact | gone | present |
| race 9 none, car 6-19 contact | gone | present |
| pit-merge contact races (strategy, control) | 0 and 0 of 12 | 1 and 1 |
| controls failing an incident criterion | 0 | 1 (race 9) |
| contact incidents after tick 1000 (strategy, control) | 4 and 3 | 4 and 5 |

One new contact, race 9 all, tick 104276, cars 9-19, 0.023 m at s 3330. That is about 160 s after car 19's call, so not its out-lap. It is at the corner where the recurring 20-21 contacts happen, and it is an ordinary incident in a race whose bits changed.

Workspace 912 passed. The 6B procedure fixtures S1, S2, S2b and P9-P14 pass.

**Audit** (independent Opus, bounded): **APPROVED WITH NOTES**.
- Negative room clamps to a 0 offset, and the lift cap still acts.
- Conflict detection and the give-way's end are unchanged.
- The cost is at most about 31 samples per tick while a give-way is on.
- The early narrowing before a far corner is conservative.

Notes applied:
- this section states the 6 s reach;
- the test comment is corrected;
- the look-ahead also applies before the road ends: a give-way that has not started yet on the road starts at the size it can hold, so this is intended.

## 19. A car standing on the exit road (6B Open 9, Opus, 2026-11-18)

Asked by the user ("３を順に進めて": the remaining heavy 6B notes, in order). A frozen-crate change (`sim-driver/src/pit.rs`), designed and approved by Opus as the gate.

### 19.1 Evidence (read-only probe; the trace is reverted)

- **Probe:** P14 at more distances (`P14_CASES`, now a test option). Before this change a car standing on the lane's line 15, 22, 40, 80, 90, 100 or 110 m past `limit_end_s` made the leaving car stop behind it and retire by the stuck rule, with no contact. At 120 m and beyond it was driven around. So the gap is not 15-25 m (Open 9's wording) but 15-110 m.
- **Trace at 40 m:** the leaving car is in `Avoiding` with `lateral_target` None (no side) from 50 m out, and stops 6.4 m behind.
  - The Controller's avoidance looks for room within the track's limits, and the standing car is beyond them, on the pit road.
  - The bypass (section 7.4) could not help, because it starts only in the limit zone.
  - From about 120 m the strip bends back toward the track, and the avoidance finds a side.
- **Trace at 110 m, first version of the fix:** the standing car is at t 15, the strip's centre there is 12.2. A trigger on "the lane's line" missed it while the leaving car, on the strip's centre, still overlapped it.
- **First version, with no stand-off on the exit road:** the car stopped 6.4 m short. A bypass at full lock from there touches the standing car (contact at 15-100 m). The zone's stand-off (8 m bumper gap) gives the room.

### 19.2 Rule

On the exit road (past `limit_end_s`, up to `exit_end_s`), as in the zone:
- the wait (5 s below 1 m/s), the latch and the stand-off (`STAND_OFF_*`) apply;
- "in the way" means the standing car overlaps the leaving car's own `t` (plus `BYPASS_TRIGGER_M`), since the strip bends there. In the zone it stays the lane's line, as before;
- the side and the target use the strip at the standing car: its centre (`road_center_t`), the lane's half width below, and `left_bound` above (the bays where they are, else the strip's edge). In the zone they stay `lane_t`, `lane_half_width` and `box_t + bay_half_width`, as before.
  - *Correction (audit note 1):* this is decided by the standing car's station, not the ego's. So an ego still in the zone, with the standing car just past `limit_end_s`, now uses the exit road's bounds (upper bound `left_bound`, the strip's edge, in place of `box_t + bay_half_width`). That keeps the target on the pit surface; the old bound (22.5 m) lay 4 m beyond the strip's edge (18.5 m) there, past the bays' end. Zone behaviour is unchanged only while the standing car is in the zone. P14 at 0, 2, 5 and 10 m covers this case and passes.

Unchanged: the release past the zone of a moving latched car (17.3), the way back (it means nothing past the zone), the zone's rules, and everything before the zone. Only the pit-lane bypass's `target_t` and cap reach the controls (ControlInput only). No RNG.

### 19.3 Verification (preregistered)

1. **P14** with distances 0, 2, 5, 10, 15, 22, 40, 80, 110 and 200 m: no contact, no wheel outside the limits while called, no retire, lap done. It failed at 15-110 m on the old code.
2. sim-driver unit tests, the workspace, the 6B procedure fixtures (S1, S2, S2b, P9-P14).
3. The 26 races of design 2, digest by digest, against the run of 26d6bcc. Expected bit-identical: no race has had a car standing on the exit road. A moved race must be explained by a diagnostic replay.
4. A failure follows CLAUDE.md section 4.

### 19.4 Result

- P14, all 10 distances: contact 0, outside 0, retire none, lap done.
- sim-driver 366 passed; the 6B procedure fixtures, 9 of 9, pass.
- Race 1 all with this rule alone: bit-identical to the 26d6bcc run (0xde16095a0de4802d). The 26 races ran together with section 20 (20.4).

## 20. The entry's wide runs (6B Open 4, Opus, 2026-11-18)

Asked by the user ("３を順に進めて"). A frozen-crate change (`sim-driver/src/decision.rs`, `driver.rs`), designed and approved by Opus as the gate.

### 20.1 Evidence (read-only replays of race 1 all of the 26d6bcc run; the prints are reverted)

- **Where:** the 25 races have 59 pit-entry episodes (s 3660-3830), up to 5.4 s, and 1 elsewhere.
- **Geometry:** the entry road's strip leaves the track's left edge (7.5 m) at about s 3724. Up to the zone (s 3780) a strip of grass lies between the track and the strip's lower edge, which reaches 9.8 m at s 3742.
- **Car 5, the 4.0 s episode at tick 99016:**
  - At s 3677 it entered `Avoiding`. Its lateral target was −3.07 m off its pit line.
  - The avoidance ended within a second. But the offset path had started, and a running transition keeps its target, so the car held about 3 m right of the pit line to s 3784 (owner `Avoidance`, then a slow `Scenario` return).
  - Meanwhile the pit line sweeps 9 m left, so the right wheels ran over the grass gap: 3.0 m beyond the limits at s 3784.
- **What it avoided:** a print where an Avoidance latch starts, for cars at s 3600-3830 (44 latches in the race). Car 5 latched car 1, 173 m ahead, on the pit lane at t 16.1, at 7.5 m/s: a car already slowing in the lane. Most of the 44 latches have the same form: a called car on its way in latches a car ahead on the pit surface, which is slowing to the limit or to its box, 20-170 m ahead.

So the wide runs come from Avoidance on the way in, not from tracking the pit line.

### 20.2 Rule

While the ego is called and in `PitPhase::Approach` (on its way to the box), **a car on the pit surface** (`PitLaneDef::contains` at its station) **does not start an Avoidance latch**.
- *Narrowed after the audit (note 2), for run 2:* the car must also be **beyond the track's limits** there, and **not flagged** as a track hazard. Where the strip overlaps the track (s 3660-3724, and near `exit_end_s`), a car within the limits is ordinary traffic, and a stopped car with a flag is passed as before. `pit_queue` holds from the call on, since `Approach` is the default phase.
- The ego queues behind such a car under the interaction law, as a real car on the entry does. Inside the zone a standing car is still passed by the bypass (sections 7.4, 19).
- Cars on the track are avoided as before. A latch that already holds is not changed. After the stop (`Leave`) nothing changes.
- No RNG. The controls stay ControlInput only.

### 20.3 Verification (preregistered)

1. sim-driver unit tests; the workspace; the 6B procedure fixtures (S1, S2, S2b, P9-P14); session equivalence.
2. The 26 races of design 2, against the run of 26d6bcc (target/pb2-accept-gw2):
   - **RUN PASS** (every gate);
   - **pit-entry episodes (s 3660-3830): at most half of 59 (so 29 or fewer)**, each at most 7 s (prediction: most go);
   - **pit contact, rear-end and forced, and criterion 2 (contacts) of every race:** no worse in sum than the baseline;
   - pit-lane time per stop: the median within ±1 s of the baseline, since the queue may slow a car behind another.
3. Digests are expected to move in races with stops. Section 19's rule is in the same run; race 1 all was bit-identical with it alone.
4. A failure follows CLAUDE.md section 4.

### 20.4 Result (run 1, target/pb2-accept-pq, with section 19)

| check | baseline (26d6bcc) | run 1 | verdict |
|---|---|---|---|
| RUN PASS (every pool gate, 33 rows; C8; workspace) | pass | pass: 33 of 33 rows; C8 PASS; workspace 778 passed, 0 failed | PASS |
| pit-entry episodes (s 3660-3830) | 59, longest 5.4 s | **0** | PASS (limit 29) |
| other 1b episodes | 1 (race 9 all car 19, s 3319, 0.6 s) | 2: race 10 all car 20, s 900, 25.3 s, right after its rear-end contact; race 2 all car 6, s 3307 (the hairpin), 24.7 s | report (criterion 11 passes in both races) |
| pit contact, forced (576 stops) | 0, 0 | 0, 0 | PASS |
| pit-merge contact races (strategy, control) | 0, 0 | 0, 0 | PASS |
| **criterion 2 (rear-end) failing races** | 0 | **2** (race 10 all: 2 runs; race 6 none: 1 run) | **FAIL** |
| criterion 4 failing races | 2 (race 3 all, race 9 all) | 1 (race 6 none) | report |
| contact incidents after tick 1000 (strategy, control) | 4, 3 | 4, 5 | report (pool gate passes) |
| call to release per stop (600 stops), median | 64.43 s | 64.58 s | PASS (±1 s) |
| 6B procedure fixtures; sim-driver | pass | 9 of 9; 366 passed | PASS |
| session equivalence (runner vs session) | 0xe928535caac4a0de | 0x518e5c1017055ae3 on both (moved with the races) | PASS |

Every one of the 25 races moved, as expected: each has stops whose entries changed.

**The criterion 2 failure, evidence:**
- **Race 10 all**, ticks 122658 and 122667, at s 859 and 868: car 20 (Following) runs into car 18 (FreeAir). Car 18 was called at tick 116587, so this is about 45 s after its release, on its out-lap.
- **Race 6 none**, tick 99687, at s 920: car 0 (Following) runs into car 13 (FreeAir). Car 13 was called at 93584 and had just been given a blue flag for car 0 (tick 99590). The same incident fails criterion 4 there.
- **Neither rule can act there.** Section 20 acts only on candidates on the pit surface, which runs from s 3660 to 520. Section 19 acts only while the ego is on the exit road (s 120-520).
- **Both are 6B Open 13's kind:** an incident with a car in its first 50 s after a stop, at s 330-1530. They are new because every race's history changed from its first pit entry on, not because of a local action of either rule.
- The earlier runs compared here (gw, gw2, hw, rejoin6, 6bnotes) are largely the same races bit for bit, so they are not independent samples of the rear-end rate.

**Unchecked path (audit note 3):** a lateral offset started by a section 19 bypass on the exit road could outlive the bypass as a running transition (the effect of 20.1). Race 1 all was checked with section 19 alone; races 10 all and 6 none were not.

**Audit** (independent Opus, bounded, of a5b8dce): **APPROVED WITH NOTES**, none blocking. Notes 1 and 3 are stated above. Note 2 (the rule also skipped cars on the track where the strip overlaps it, and flagged cars) is fixed in 20.2, and the races are run again (run 2).

**Decision (Opus, under CLAUDE.md section 4):** no further patch to sections 19 or 20, since the evidence gives them no part in the contacts. The failing row stays recorded. Whether to accept it is the user's decision. The out-lap incidents (Open 13) remain the open question behind it.

### 20.5 Run 2 (the audit's note 2): void, the rule never fired

- The first narrowing tested "beyond the track's limits" with `Track::is_within_limits`. But the pit-lane surface counts as within the limits (`SurfaceKind::PitLane`, `within_limits: true`), so no car was ever skipped.
- Run 2 (target/pb2-accept-pq2): all 25 races bit-identical to the 26d6bcc run, 59 entry episodes as before. RUN PASS, but it tests nothing.
- **Correction for run 3:** "off the track" is decided by the track's own edges at the car's station (`t > width_left` or `t < -width_right`).
- A unit test now shows the rule fires: `pit_queue_tests::only_cars_on_the_pit_surface_beyond_the_track_edges_are_skipped`. A car in the lane and one on the entry strip past the edge are skipped; a car on the track where the strip overlaps it, and a car on the racing line, are not. The run 2 version fails it.

### 20.6 Run 3 (target/pb2-accept-pq3): every preregistered row passes

The code: section 20 with the edge-based narrowing (20.5), section 19 unchanged.

| check | baseline (26d6bcc) | run 3 | verdict |
|---|---|---|---|
| RUN PASS (33 pool rows; C8; workspace) | pass | pass: 33 of 33; C8 PASS; workspace 779 passed, 0 failed; fixtures pass | PASS |
| pit-entry episodes (s 3660-3830) | 59, longest 5.4 s | **0** | PASS (limit 29) |
| criterion 2 (rear-end) failing races | 0 | **0** | PASS |
| pit contact, forced (576 stops) | 0, 0 | 0, 0 | PASS |
| pit-merge contact races (strategy, control) | 0, 0 | 0, 0 | PASS |
| call to release per stop (600), median | 64.43 s | 64.57 s | PASS (±1 s) |
| session equivalence (runner vs session) | 0xe928535caac4a0de | 0x349e3ea7bc9117db on both | PASS |
| criterion 4 failing races | 2 (race 3 all, race 9 all) | 2 (race 3 all, race 6 none) | report (the N1/N2 family, as accepted before) |
| other 1b episodes | 1 | 5: race 2 all car 6, s 3307, 24.7 s (the hairpin); race 6 none cars 21 and 10, s 2492-2533, 12.7 s and 18.7 s; car 22 twice at s 2068-2069, under 1 s | report (criterion 11 passes in every race) |
| contact incidents after tick 1000 (strategy, control) | 4, 3 | 3, 6 | report (the pool gate passes) |

Every race moved, as expected.

**Run 1's criterion 2 failure is gone in run 3.** That fits run 1's evidence that those contacts were incidents of a changed race history, not an action of either rule. The control arm's incidents after tick 1000 are 6 (3 in the baseline). The pool's relaxed gate passes and the contract set no tighter row, so this is reported, not judged.
