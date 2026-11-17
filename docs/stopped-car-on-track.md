# A car stopped on the track: retire behaviour and passing it

Design contract. Opus APPROVED (2026-11-17, CLAUDE.md section 2 gate: frozen crate `sim-driver`, contract of race control and Driver).
Observation that started it: commit b028442, HANDOFF "見つかった挙動".

## 1. Objective and scope

- A car that retires on the track (race control, reason "other": the inspection hook `RaceSession::schedule_retire` and the stall rule) behaves like a real mechanical DNF: it brakes moderately, pulls toward the nearer track edge and stops there. It is recovered (withdrawn) 120 s after it stops.
- Every other car treats a car that race control has retired on the track as a known hazard (a yellow-flag zone): it slows down, does not race other cars near it, and goes around it on the side that has room, at the speed its lateral path allows. It never waits behind it until the stall rule retires it.
- A car that cannot leave the line (it stops on the line, on the inside of a corner, or anywhere on the track) is passed the same way.

## 2. Non-goals

- A spun or stuck car that race control has not retired (no flag). The existing emergency Avoidance stays as it is for such cars. In about 500 accepted races there is no retirement at all, and this case is not changed here.
- Safety car, virtual safety car, flag display in the viewer, marshals, track-side graphics.
- Changing the Planner's transition length law (`compute_l_trans_n`) or the lateral controller.
- The test wirings (`tests/phase6b`, `blue_flag_stage_c`, pb2 runner) do not get the hazard flags. Their accepted races have no on-track retirement.
- Attack commits stay off by default. The yellow suppression below also covers them when they are on.

## 3. Root cause (evidence)

Read-only diagnostic: a temporary example (not committed) ran `RaceSession` (seed 0x6C0A0051, arm all), `schedule_retire(5, 7200)`, and printed s, t, speed, `Driver::intent()`, `Driver::plan().offset` for cars 5-8 every 15 ticks up to tick 8400.

1. The retire hook brake-tests the car. A retired car gets `STATIONARY_HOLD` (brake 1.0) at once (`crates/sim-session/src/lib.rs:681-684`, `708-711`; `crates/sim-core/src/world.rs:117-124`). Car 5 went from 58.8 m/s to 24.9 m/s in 150 ticks (about 13.6 m/s^2), on the line (t -6.3), at the end of the long straight before the left-hander at s 900-1090 (the line moves from t -6.4 to +5.5 there; limits are +-9.0, then +-8.5).
2. The followers enter emergency Avoidance and never get a lateral target. Cars 6, 7, 8 were `Avoiding` within 3 s of the retirement (car 6 after 0.75 s) until the end of the run, with `lateral_target: None` on every printed tick (no line of the 320 printed had a target). They stopped at a bumper gap of about 2.0 m (D0), centre gaps 6.6-6.8 m.
3. Why the target is always `None` (`evaluate_lateral_target`, `crates/sim-driver/src/decision.rs:347-424`): both sides fail.
   - Check (iii), `decision.rs:403`: the transition must fit the bumper gap minus the preview distance. The transition length (`planner.rs:231-247`) has two floors: a heading limit of 0.15 rad (37.8 m for the needed 3.05 m move) and the preview constraint `2.5 * (3 + (0.45 + reaction_time) * v_pk)`, where `v_pk` assumes the car accelerates at 1 g during the move. By hand from that formula (reaction time 0.25 s): about 70 m from standstill, about 100 m at 30 m/s, about 150 m at 60 m/s. A follower 30-90 m behind never has that room, and once stopped 2 m behind it can never have it.
   - Check (i), `decision.rs:372-390`: the line-relative offset `lt` is checked as if it were carried unchanged over the whole span to `s2 + l_ret` (`decision.rs:378`). Here the return span runs into the left-hander, where `t_ref + 3.05` exceeds the left limit minus margin (8.05 > 6.475 at s 1030). The planner's real return path decays to 0 there. The right side fails at once (target t -9.4 is outside the limit).
4. Once stopped, the car cannot even start a new latch: the stop predicate needs `c.s_dot < 0.5 * v_self` (`decision.rs:195`), which is false at `v_self = 0`. The old latch is kept by the hold rule, so the car sits in `Avoiding` with no target while the gap law holds it at D0.
5. Nothing else moves a car around a slower car with the defaults: attack commits are off (`driver.rs:718`), the lane bypass exists only with a pit call (`driver.rs:409`), yielding needs a blue flag, the room obligation only serves attackers.
6. The stopped car is shown to drivers as an ordinary car. It is not withdrawn, and the Driver has no information that it is out of the race (`NeighbourTruth`, `world.rs:1035`).

Conclusion: the fix belongs in both places. The retire hook is unrealistic (a full brake-test on the line), and the Driver has no way to pass a car that will not move, because emergency Avoidance is built for a car seen far ahead and its feasibility checks are wrong or too strict for this case. The Driver fix is the one that must hold in every case: even a car that pulls to the nearer edge often stays in the path (here the edge is only 1.45 m beyond the line's body edge).

## 4. Chosen approach and interfaces

All new behaviour is gated by a per-car hazard flag. With no flag set, no new branch runs, no arithmetic changes and no random number is drawn, so every default race is bit-identical by construction (to be confirmed by the digests, section 6).

### 4.1 Hazard flag (sim-session -> sim-core -> sim-driver)

- `sim-core`: `World::set_track_hazards(&mut self, flags: &[bool])`, stored like the blue-flag batch and passed unchanged to every Driver as `DriverObservation::track_hazards: &[bool]` (indexed by car id; an empty slice means none). sim-core does not interpret it (invariant 4). Do not add a field to `NeighbourTruth` (its `Debug` output is folded into digests, `perception.rs:91`).
- `sim-session` (`RaceSession::step_one`): `hazard[i] = rc.is_retired(i) && reason is other (not Beached, not the pit procedure) && !world.is_withdrawn(i) && the car's centre is inside the limits of its racing line's corridor`. Set each tick before the World step.

### 4.2 The retiring car (Driver reads its own flag)

When `track_hazards[ego_id]` is true and the car is moving:
- On the first such tick it fixes a stop point `s_stop = s + v^2 / (2 * A_RETIRE)`, `A_RETIRE = 4.0 m/s^2`, and a park side: the limit nearer to its current t.
- Speed cap every tick: `sqrt(2 * A_RETIRE * max(0, signed_delta_s(s, s_stop)))`, through the existing Planner speed cap (min with the other caps).
- Lateral: a scenario-level offset (lowest priority in `arbitrate_lateral`) equal to `t_park(s_stop) - t_ref(s_stop)`, where `t_park` is the park-side limit minus `half_width + 0.3 m` toward the track. The corridor clamp and side clearance stay in force.
- Its Engagement is suppressed (it does not race).
- `sim-session`: no `STATIONARY_HOLD` override for a flagged car until its speed first drops below 0.5 m/s; from then on the hold is latched as today. A car retired while already slower than that (stall rule) is held at once. The car is withdrawn (`World::withdraw`) 7200 ticks (120 s) after the hold starts (recovery). The timing tower keeps showing DNF.

### 4.3 The other cars (Decision Avoidance, flagged variant)

For a car `c` with `track_hazards[c.id]` (all other cars keep the current code):
- Range: `0 <= c.ds <= max(look_ahead(v), HAZARD_RANGE_M = 200 m)`.
- Entry: in path or overlapping on the entry path (`PathCtx::relation`). No stop, spin or closing predicate, so a stopped ego can latch.
- Hold: not entirely behind (`entirely_behind`) and (in path, overlapping or alongside) on the return path with the hold margin. No range or emergency term.
- Lateral target: the same two candidates `c.t +- w_clear` and the same choice rule, with three changes:
  - (i) the limit check follows the path the Planner will drive: approach transition from the current offset to `lt` over `l_app`, `lt` held until `c.s + hl_sum` (where the latch releases), then the quintic return to the scenario offset over `l_ret`. Steps of 5 m as now.
  - (ii) other cars are checked only from 20 m behind up to alongside (`ds <= ego_half_length + other.half_length`). A car ahead on the same target is handled by the in-path speed law, so cars can pass in a queue.
  - no target is chosen while `|c.t_dot| > 0.3 m/s` (the stopping car is still moving sideways).
  - (iii) is unchanged.
- The target is re-evaluated every tick while it is `None` (as now).

### 4.4 Speed near a hazard (driver.rs, through the Planner speed cap)

- Stand-off: while a flagged car ahead within the hazard range is in path or overlapping on the committed path, cap `v <= max(0, c.s_dot) + sqrt(2 * A_STAND * max(0, bumper_gap - S_STAND))`, `A_STAND = 4.0 m/s^2`. `S_STAND = offset_transition_length(d_geo, 0, reaction_time, envelope) + 5 m`, where `d_geo` is the smaller lateral move among the sides that pass the limit check at `c.s` alone. If neither side passes, `S_STAND = 8 m`. This keeps a car that cannot pass at speed far enough back to pass from low speed (about 75 m for a 3 m move) instead of stopping at D0. Once the committed path clears the car, it is no longer in path and the cap ends.
- Yellow: while a flagged car is within `ds in [-50 m, +200 m]`, cap `v <= 0.85 * v_profile(s_ego)` and suppress Engagement (no Assess, Pressure or attack).

### 4.5 Contingency C1 (preapproved, build only if row R1 fails this way)

If a follower stands (below 0.5 m/s for more than 2 s) inside `S_STAND` of a stopped flagged car: port the lane bypass (`pit.rs:545-658`) to the track for flagged cars only. Trigger: below 1 m/s for 60 ticks behind it within 25 m. Steer by eye to `c.t +- (hw_ego + hw_c + 0.6)` on the side the limits allow (more room first), cap 3 m/s until beside and 8 m/s alongside, the car excluded from `assess` while latched, end 2 m past it, then steer by eye back to `t_ref` (cap 8 m/s) until within the hand-back distance. Any other failure goes through the stop rule (CLAUDE.md section 4).

## 5. Acceptance (preregistered)

### 5.1 Fixtures

All on `RaceSession`, Aoyama Ring, `gt_proto_a`, seed 0x6C0A0051, arm all, 24 cars, retiring car 5.
- F0: `schedule_retire(5, 7200)` (the observed case; classify where it stops).
- FA, FB, FC are chosen by a scan run before any follower check is read. For `T = 7200 + 60k`, `k = 0..59`, run until car 5 stops and record its stop `(s_H, t_H)`, `t_line(s_H)`, `kappa(s_H)`, and the number of running cars within 400 m behind it. Take the first T in each class that has at least 3 such cars:
  - FA, on the line, low curvature: `|t_H - t_line| <= 1.5 m`, `|kappa| <= 0.002`. If F0 is in this class, FA = F0.
  - FB, inside of a corner: `|kappa| >= 0.004`, `t_H * sign(kappa) > 0`, `|t_H - t_line| <= 1.5 m`.
  - FC, off line: `|t_H - t_line| >= 3.5 m`.
  - Record the scan table and the chosen T in the results document before running the rows.
- Window W: from the retirement tick to 30 s after the recovery.

### 5.2 Rows (every fixture)

- R1 pass: every running car that comes within 200 m behind the hazard car while it is flagged is entirely past it (`ds < -(hl_sum)`) within 30 s of the later of (the hazard car's stop, that car's first tick within 200 m). For F0 this covers cars 6, 7, 8.
- R2 no contact: 0 contact events involving any car in W (the 6B/6C contact metric).
- R3 no excursion: 0 cars outside the track limits in W (the 6C metric), the hazard car included.
- R4 nothing else retired: only car 5 retires in W, and the stall rule retires nobody.
- R5 yellow: (a) no running car passes the hazard car's station faster than `0.85 * v_profile + 1.0 m/s`; (b) 0 order changes among running cars while either of the pair is in the yellow zone.
- R6 retiring car: it stops (below 0.5 m/s) within `v0^2 / (2 * A_RETIRE) + 20 m` of the retirement point, its mean deceleration is between 3 and 5 m/s^2, it ends on the park side, and it is withdrawn 7200 ticks after its hold starts.

### 5.3 Regression (blocking)

- G1: `cargo test --release` for the workspace passes, with no frozen digest changed (fixture 11 0x7c6e1ec346ba7172, blue_flag_transport 0xe5deb2a0ba5efafd, task4_4 (b) 0x6e780c1041b740cd, the 10 digests of the DetMath table, `pb2_session_equivalence` 0xe464f34bb119e614, `no_schedule_is_bit_identical`). If any digest moves, stop: that disproves the bit-identity argument and goes to Opus with the evidence.
- G2: clippy shows no new warnings (the 2 known ones stay). New math goes through `DetMath`.
- G3: `scheduled_retire_shows_as_dnf_other_and_moves_to_the_back` still asserts DNF "other" at the retirement tick and the last place. Assertions may be adapted to the car now moving for a while; none is removed.

## 6. Verification plan

1. Implement 4.1-4.4 with unit tests in `sim-driver`: (a) the flagged entry latches at `v_self = 0`; (b) the path-shaped check (i) accepts the F0 geometry (stop at s 899, t -6.3, the left-hander after it) where the old check rejects it; (c) (ii) ignores a car ahead on the target and rejects one alongside; (d) the stand-off cap and `S_STAND`; (e) with an empty `track_hazards`, `Driver::update` output is identical to before on a recorded observation.
2. G1 and G2 (digests first).
3. The scan, then F0, FA, FB, FC with rows R1-R6, one results document `docs/stopped-car-on-track-results.md` with the scan table, the rows and the evidence (per car pass time, min lateral clearance at the pass, peak speed in the zone).
4. Engineering View `?retire=5@120`: look at the pass on screen (screenshot in the results document).
5. A failed row follows the stop rule (CLAUDE.md section 4). C1 is the preapproved fix for the one failure named in 4.5.
6. After the rows pass: one bounded Opus audit (frozen crate, CLAUDE.md section 3) with the diff, this contract, and the evidence.

## 7. Recommended effort

Sonnet high (frozen crate, Avoidance latch details, three crates). Expected size: about 300-450 lines with tests.

## Amendment 1 (after failure 1)

Opus APPROVED (2026-11-18, CLAUDE.md section 4 stop rule, failure 1; section 2 gate: frozen crate `sim-driver`). Results of failure 1: [stopped-car-on-track-results.md](stopped-car-on-track-results.md) (implementation 54ba24c, doc d659f42). Fixtures F0/FA/FB/FC, the window W and rows R1-R6 (section 5 and the row definitions fixed in the results document section 1) are **unchanged**. No criterion is loosened.

### A1.0 Verified causes (code and the failure-1 traces `target/stopped-car/diag_*.txt`, `run_*.txt`)

1. R1 (F0, FB): the stand-off cap `max(0, v_c) + sqrt(2 A_STAND max(0, gap - S_STAND))` (`hazard.rs::stand_off_cap`) equals `v_c` inside `S_STAND`. F0 trace: car 6 holds 58-66 m behind the braking hazard with `v_free` equal to the hazard's speed, ends at centre 55.6 m (bumper about 50.9 m), `v_free 0.0`, Avoiding with no target to the end of the run. From there no Planner pass exists: `offset_transition_length(1.91, 0, 0.25)` is 67.3 m by the code's three fixed iterations (heading floor 23.7 m; preview floor `2.5 (3 + 0.7 v_pk)` with `v_pk = sqrt(2 g l)`), and check (iii) has 50.9 m. The stand-off law parks the car exactly where the transition can never fit, and it cannot creep. This is a design defect of 4.4, not an implementation deviation.
2. Check (ii) rejects the head of the queue because of the car standing behind it: car 7 at ds -18.7, t -5.65 against the left target -4.12: `|dt| = 1.53 < hw + w_obj + 0.3 = 2.3`. Code: `hazard.rs::evaluate_lateral_target` checks every car in `[-OTHER_CARS_REAR_M, alongside]` with no speed condition. A car behind that does not close on the ego cannot take the target.
3. C1 (4.5) cannot fire: its trigger is 25 m; the followers stand 50-80 m behind (F0) and the stand-off holds them there. In FB car 6 stands at centre 16 m, t -0.33, 4.25 m right of the hazard (t +3.92), laterally already clear, but "in path" because its committed path rejoins the line (+3.86) at the hazard's station. A line-relative offset path cannot express "keep this t through a hairpin"; a track-frame pass can.
4. R3 (FC): `RetireStop::offset` is `t_park(s_stop) - t_ref(s_stop)` held from the first tick (+12.9 m); upstream the line is at +2.6..+5.5, so the target is outside the corridor for the whole braking zone and only `clamp_limits` (centre up to the limit) bounds it: wheels 0.756 m out. Confirmed in code (`decision/hazard.rs`; `planner.rs::clamp_target` with `engaged = None`).
5. R6 side (FB): the park side is right (nearer at t0 -5.62), but the car follows the line to the hairpin inside (+3.93): the line-relative move to `t_park` is -10.1 m, whose heading floor alone is `1.875 * 10.1 / tan 0.15 = 125 m` against 29 m of stopping distance. In the track frame the move is 0.58 m (t0 -5.62 to `t_park` -6.2, limits -7.5 at the stop). The Planner's line-relative law is the wrong tool at low speed; the park side itself is reachable.
6. R5b (FB) and R2 (F0) arise inside the standing queue: cars 18 and 20 go round the standing cars (the unflagged emergency Avoidance, stop predicate 4-1), and the contacts (depth <= 0.006 m, pairs 7-8, 11-12, 14-15, 18-19, 20-21) are between standing queue cars; their exact mechanism is not diagnosed. The fix removes the standing queue; A1.5 removes the way round a slow train in a yellow zone (at 10 m/s on a straight, 4-1 fires for an arriving car: `10 < 0.5 v_profile` and `< 0.5 v_self`). If R2 recurs without a standing queue it is a new failure (stop rule).
7. Observed, not acted on: car 8 (F0) chose a target at 225 m (t7290) and lost the latch at t7320, because the flagged hold uses the predicted drift of a hazard still pulling to the edge. Its outcome is covered by A1.2-A1.3.

### A1.1 Check (ii), rear part (replaces the rear range of 4.3 (ii), flagged variant only)

A car with `ds` in `[-OTHER_CARS_REAR_M, -hl_sum)` (behind, no longitudinal overlap) rejects a side only if it closes on the ego: `other.s_dot - v_self >= 1.0 m/s`. A car alongside (`|ds| <= hl_sum`) rejects the side as now; a car ahead is not checked (as now). The same rule is the rear check of A1.3.

### A1.2 Speed behind a hazard (replaces the stand-off cap and `S_STAND` of 4.4)

For a flagged car `c` ahead (`0 <= c.ds <= hazard_range(v)`), in path or overlapping on the committed path, that the ego is not passing by eye (A1.3), with `g` its bumper gap:

`v <= max(0, c.s_dot) + min( sqrt(V_EYE^2 + 2 A_STAND max(0, g - D_EYE)), sqrt(2 A_STAND max(0, g - D_WAIT)) )`

`V_EYE = 10 m/s`, `D_EYE = 25 m`, `D_WAIT = 12 m`, `A_STAND = 4 m/s^2`. A car that can take the Planner pass (4.3 with A1.1) leaves this cap once its committed path clears the car (unchanged). Every other car arrives at `D_EYE` at no more than `V_EYE` and starts A1.3 there; if A1.3 finds no side it stops at `D_WAIT`, far enough back to start A1.3 later. The yellow cap of 4.4 is unchanged and also applies.

### A1.3 Low-speed pass by eye (replaces contingency C1, 4.5)

The C1 mechanism, ported from the lane bypass (`pit.rs`, procedure 7.4) to the track for flagged cars only:

- Trigger (no waiting time): flagged `c` standing (`|c.s_dot| < 0.5`), `0 < g <= D_EYE`, in path or overlapping on the committed path, ego speed `<= V_EYE + 1`, and a feasible side.
- Side, fixed by the hazard alone so that every follower takes the same side: the side with more room at `c.s` (room = distance from `c.t +- away` to that limit, `away = hw_ego + hw_c + 0.6`). A side is feasible if `c.t +- away` lies within `[r + hw_ego + 0.3, l - hw_ego - 0.3]` at `c.s` and passes the A1.1 rear check. If the roomier side fails, the other side if feasible; else no latch (A1.2 holds the car at `D_WAIT`; re-checked every tick).
- Target, fixed at the latch: right side `min(t_ego, c.t - away)`, left side `max(t_ego, c.t + away)` (a car already clear keeps its t and never steps toward the hazard). Each tick the aim is clamped to `[r + hw_ego + 0.3, l - hw_ego - 0.3]` at the ego's station.
- Steering: a new track-frame tracker (the pit's `steer_to_t` stays untouched): pure pursuit to the aim at `ahead = max(4 m, 0.6 v)`, curvature command `kappa_c / (1 - kappa_c t) + clamp(2 sin(alpha) / ahead, +- A_LAT_EYE / max(v, 1)^2)`, `A_LAT_EYE = 6 m/s^2`, `kappa_c` the centreline curvature as feed-forward (without it the pit tracker sits about `kappa ahead^2 / 2` outboard: 0.5-2 m in the FB hairpin). The steering command follows from the curvature as in the pit tracker (`steer_gain`), with `Controller::sync_steer` as in the pit.
- Speed while latched: `V_EYE`; until beside (`|t_ego - c.t| >= hw_ego + hw_c + 0.25`) also `sqrt(2 A_STAND max(0, g - 1.0 m))`. The car never touches the hazard; if it stands there not beside, that is a failure (stop rule), not a case for another rule.
- While latched: `c` is excluded from `assess` (as the pit's `bypass_id`); every other car stays in it (a car ahead on the same side is followed by the normal law); the Decision evaluates no lateral target for `c`; Engagement stays suppressed.
- Release: `c.ds < -(hl_sum + 2 m)`, or `c` no longer flagged. Then back to `t_ref(s)` with the same tracker, cap `V_EYE`, until the pit's hand-back test (`HANDBACK_DT_M`, `HANDBACK_PSI_RAD` against the line, `HANDBACK_TICKS`); then the Planner and Controller as usual.

### A1.4 The retiring car (replaces the lateral rule of 4.2)

Park side unchanged: the limit nearer to its t on the first flagged tick (the side R6 checks).

- Planner phase (speed `>= V_RETIRE_EYE = 16 m/s`): the scenario offset is recomputed every tick as the most park-ward constant offset that keeps the body `hw + 0.3 m` inside the park-side limit at every station still to be driven: park left `o = max(0, min over s' in [s, s_stop] in 5 m steps of (l(s') - hw - 0.3 - t_ref(s')))`; park right `o = min(0, max over s' of (r(s') + hw + 0.3 - t_ref(s')))`. The window only shrinks, so `o` only moves park-ward, and a Planner transition between two such offsets stays inside the bound at every station (the bound is an interval per station and both ends satisfy it): R3 holds by construction up to tracking error.
- By-eye phase (speed `< 16 m/s`; from the first flagged tick if `v0 < 16`): the A1.3 tracker steers to `t_park(s)`, the park-side limit at the ego's station moved `hw + 0.3` toward the track (per station). The aim never closes laterally on a car alongside (`|ds| <= hl_sum`) on the park side to less than `hw + hw_o + 0.3`. 16 m/s: the tracker's lookahead stays <= 9.6 m and the `A_LAT_EYE` budget still allows the remaining move in the remaining >= 32 m.
- Reachability, checked once on entering the by-eye phase: `D_reach = 5 m + |t_park(s_stop) - t| / tan(0.15)`. If `D_reach` exceeds the distance left to `s_stop`, the stop point moves to `s + min(D_reach, v^2 / (2 A_RETIRE_MIN))`, `A_RETIRE_MIN = 3.2 m/s^2`, and from then the speed cap is `sqrt(2 A_plan to_go)` with `A_plan = v^2 / (2 to_go)` fixed at that tick (the cap never exceeds the current speed). This stays inside R6's distance and deceleration windows by construction (from <= 16 m/s the extension is at most `v^2/6.4 - v^2/8` <= 8 m; for `v0 < 16` the whole stop is within `v0^2/6.4 <= v0^2/8 + 20`, mean deceleration >= 3.2). A car that still cannot reach the park side stops where its path got to; it is flagged like any other and passed by A1.2-A1.3.
- The speed cap of 4.2 (until a reachability extension), Engagement suppression, the hold, the 120 s recovery and the session part are unchanged.

### A1.5 No passing round a running car in a yellow zone

While a flagged car is within `ds in [-50 m, hazard_range(v)]` of the ego, the unflagged emergency Avoidance chooses no lateral target for a car whose spin predicate (4-2) is false (the latch may stand; its target stays `None`; the in-path speed law keeps the ego behind). A stopped unflagged car is passed once race control flags it (stall rule). Without a flag this branch is not reached (bit-identical).

### A1.6 Removed or superseded

`S_STAND`, `stand_off_distance` and the 4.4 stand-off formula (by A1.2); contingency C1 with its 25 m / 60-tick trigger (by A1.3); the fixed park offset of 4.2 (by A1.4). The non-goal of section 2 on `compute_l_trans_n` and the lateral controller stays: nothing here changes them; the by-eye tracker is new code reached only with a flag.

### A1.7 Verification (same order as section 6)

1. Unit tests in `sim-driver`: (a) A1.1: a car 18.7 m behind at 0 m/s does not reject the F0 left target, one closing at 2 m/s does, one alongside does; (b) A1.2 formula, continuity at `D_EYE`, zero at `D_WAIT`, absent once the committed path clears; (c) A1.3 trigger, fixed side (two followers of one hazard take the same side), the min/max target rule (FB geometry: a car at t -0.33 keeps -0.33), the beside guard; (d) tracker: curvature clamp and feed-forward, steady state on a 0.053 1/m arc within 0.2 m of the aim at 10 m/s; (e) A1.4: on the FC geometry (s 1010 to 1428, park left) the window offset keeps `t_ref + o` within `l - hw - 0.3` at every 5 m station for every window; the reachability extension and `A_plan` (FB: no extension; a 6 m move at 12 m/s: extended, cap <= current speed); (f) A1.5: no target in yellow for an unspun car, unchanged without a flag; (g) the empty-slice golden (`an_unflagged_hazard_slice_changes_nothing_and_a_flag_does`) unchanged.
2. G1-G3 of 5.3, digests first (session equivalence against 0xe928535caac4a0de, the value cd824ee produces).
3. One run of each fixture F0=FA, FB, FC with rows R1-R6 as preregistered (the same harness definitions; nothing re-run or tuned), appended to the results document as run 2 with per-car pass time, side, min clearance and peak zone speed.
4. Expected, stated before the run: F0 cars 6-14 pass in single file on the left by eye at <= 10 m/s, later cars by eye behind them or by the Planner at speed; FB the hazard stops at the right (outside) edge near t -6.2, out of the line's path; FC as before, the hazard inside the limits. Risk named in advance: R1 for the tail of the F0 train (car 23 enters 200 m 11.4 s after the stop; estimate about 1.8 s per car in the train, its pass about 27 s after its entry). This is not a reason to change any number before the run.
5. A failed row follows CLAUDE.md section 4. This is the second cycle of this contract: a second failure goes to Opus for a review of the whole design before any patch.
6. After the rows pass: the bounded Opus audit of 6.6.

Recommended effort: Sonnet high (frozen crate; A1.1-A1.3 in `decision/hazard.rs` and `driver.rs`, A1.4 in `RetireStop` and `driver.rs`, A1.5 in `decision.rs`). Expected size about 350-500 lines with tests.
