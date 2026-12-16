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

## Amendment 2 (after failure 2: review of the whole design)

Opus APPROVED (2026-11-18, CLAUDE.md section 4 stop rule, second failure of this contract: whole-design review before any patch; section 2 gate: frozen crate `sim-driver`). Results of run 2: [stopped-car-on-track-results.md](stopped-car-on-track-results.md) section 6 (implementation f9c0e48, doc 794753f). Fixtures F0/FA/FB/FC, the window W and rows R1-R6 (section 5, results section 1) are **unchanged**. No criterion is loosened.

### A2.0 Review of the design

Kept: the hazard flag (4.1), the retiring car (4.2 with A1.4), the flagged Avoidance variant with the path-shaped check (4.3, A1.1), the approach cap (A1.2), the pass by eye (A1.3), A1.5. Run 2 shows these parts doing their job: R1, R4 and R6 pass in every fixture, FC passes every row, and no contact or excursion involves the hazard car or a car passing it.

Wrong in structure, and replaced or extended here:
1. The yellow zone was a **station** cap `0.85 v_profile(s_ego)`. A real yellow is a limit **on the zone**, met on entry: the car has slowed before it reaches the zone's stations. A2.2 makes the cap a braking-aware limit over the zone's stations, anchored upstream.
2. Nothing in the design said "no passing under yellow". Order is kept only by the in-path relation, which misses a car 2 m to the side, and by the expected-behaviour bound, which predicts the lead keeps its pace when in fact it is about to stop. A2.3 adds the real rule: in the zone every running car ahead is a car to follow, whatever its lateral position, with a worst-case law at a gentle deceleration. The same rule protects the tail of a standing queue and makes a car passing by eye a car ahead for the line cars.
3. The way back to the line after a pass by eye had no heading bound and no yawed footprint. A2.4 bounds both.

Considered and rejected: dropping the Planner pass at speed (it is the realistic pass of a car parked at the side, and FC passes with it); a separate queue detector (A2.3 covers the queue without one); changing A1.2 to the worst-case form (it passed, and A2.3 leaves the followers their full braking in reserve).

### A2.1 Verified causes (code and `target/stopped-car/diag2_*.txt`)

1. F0 R2 (then R3 and R5b, which follow from it). Car 14 is on the flagged Planner pass (`Avoiding`, committed offset +1.91 m latched at s 1077, target t about -4.1). Car 13 is in the queue at t -5.4 to -6.0, decelerating from 20.1 m/s, and is 1.7-3.3 m to the side of car 14. From tick 8310 to 8345, car 14's safety bound is set by cars 10 and 11 (`v_safe` 32.5-33.6 m/s, `v_safe_car` 10/11) while it runs at 27-29 m/s, 22-24 m behind car 13. Car 13 binds it only from about tick 8350 (`v_safe_car` 12, 13), when the room is already gone: at tick 8370 car 14 is at 22.5 m/s against a bound of 11.1 m/s, then comes the contact at 8391. The ordinary longitudinal law missed car 13: either the in-path relation (reach `hw + hw + 0.3`, about 2.3 m, against the lateral offset) or the expected-behaviour bound (`predictive.rs::expected_bound`, which predicts the lead's pace, not a stop) did not treat it as a car about to stop. The spin, the REJOIN slide off (R3, 6.45 m) and the 4 order changes round the stranded car 14 (R5b) are consequences. The yellow cap (about 55 m/s on that straight) gives no bound.
2. FB R5a. `near_hazard` (`hazard.rs:443-446`) caps at `0.85 v_profile(s_ego)`. Car 14 at tick 11328: ds 9.6 m, `v_free` 17.5 (= 0.85 x 20.6 at its own station) against 0.85 x 16.4 = 13.9 at the hazard's station. It crosses at 17.3 m/s. The cap only follows the falling profile. Its own braking lag adds to this.
3. FB R3. In the back phase (`eye.rs:278-296`) the aim is `t_line(s + max(4, 0.6 v))`: a lateral error of 9 m over a 6 m look-ahead asks for about 1 rad of heading. Car 6 at 10 m/s reaches psi 0.784 (tick 16488). `body_bounds` (`eye.rs:114`) uses the unyawed half width. At 0.78 rad the projected half width is `hl sin + hw cos`, about 1.3 m more, which uses up the 0.3 m margin: the wheels end 0.105 m out.
4. FB R5b. A car in the back phase is capped at `V_EYE` (`eye.rs:294`), and a line car at the yellow cap is not in path of it, so the line car passes it. No rule forbids this.

### A2.2 Yellow limit over the zone (replaces the yellow cap of 4.4; the Engagement suppression is unchanged)

For each flagged car H ahead within `look_ahead(v) + 200 m`, the zone stations are `S_H` = {`s_H`} together with the stations in 5 m steps from `max(s_ego, s_H - 200)` to `s_H + 50` (the R5b zone). The cap is

`v <= min over s' in S_H of sqrt( (0.85 v_profile(s'))^2 + 2 A_Y max(0, signed_delta_s(s_ego, s') - v tau) )`,

with `A_Y = 4.0 m/s^2`, `tau` the driver's `reaction_lag`, and the minimum taken over every such H. `v_profile` is the reference speed profile, the one R5a reads. At a station inside the zone this is at most the old cap (the `s' = s_ego` term). At the hazard's station it is `0.85 v_profile(s_H)`, which R5a allows plus 1 m/s, and the `v tau` term takes up the speed loop's lag. No station of a zone that is behind the ego counts.

### A2.3 No passing in a yellow zone (new; the ego is not the retiring car)

The ego takes a car `c` into account when:
- `c` is not flagged;
- its centre is inside the track limits at its station (this excludes a car off the track and the pit lane);
- `c` is ahead with a positive bumper gap `g` and `c.ds <= look_ahead(v)`;
- any lateral position;
- and either the ego is in a yellow zone (`ds_H` in `[-50, +200]`), or `c` is: `ds_H - c.ds` in `[-50, +200]`, or in `(+200, +400]` with `c.s_dot < 0.5 v_profile(s_c)` (the tail of a long queue).

For each such car: `v <= safe_speed(c.s_dot, g, v, A_Q, tau) = sqrt(max(0, c.s_dot)^2 + 2 A_Q max(0, g - D0 - v tau))` with `A_Q = 4.0 m/s^2`. It goes through the same Planner speed cap, the minimum with the others.

Reasons:
- At equal speed it does not bind once `g >= D0 + v tau`, so following is unchanged.
- It binds only on closing, which yellow forbids, and so it also serves R5b.
- Every car in the zone now brakes at about `A_Q` (A1.2, A1.3, A2.2 and this rule are all 4 m/s^2 laws), so a follower keeps its full braking in reserve.
- `look_ahead(v) = v^2/8 + 20` is exactly the reach that this law needs.

A car alongside (`g <= 0`) is left to the existing laws. Holding both cars there could deadlock with the A1.1 side check, and this is a named residual risk for R5b. A running car standing anywhere in the zone holds the field behind it until race control flags it. This is the accepted consequence of R5b, the same as A1.5.

### A2.4 Way back after a pass by eye, and the yawed body (eye.rs only)

- Back phase: the aim is `t + clamp(t_line(s + a) - t, -a tan(PSI_BACK), +a tan(PSI_BACK))` with `a = look_ahead_m(v)` and `PSI_BACK = 0.15 rad` (the heading of `REACH_HEADING_RAD`). The cap `V_EYE` and the hand-back test are unchanged. A2.3 holds the cars behind it.
- Every per-tick aim clamp of the pass (latched phase and back phase) uses the yaw-projected half width `projected_half_extents(hl, hw, psi)` of the ego at its current yaw to the track. The back phase also clamps at the aim's station and uses the tighter of the two. `choose_side` and the retiring car's aim (A1.4) are unchanged.

### A2.5 Unchanged, and bit-identity

A1.1-A1.5 stay unchanged except for the yellow cap (A2.2) and `eye.rs` (A2.4). Everything new is reached only with a flag set (`any_hazard`). Without one, nothing new is read or computed.

### A2.6 Verification (same order as A1.7)

1. Unit tests in `sim-driver`:
   - (a) A2.2: on the FB geometry the cap at `s_H` equals `0.85 v_profile(s_H)`. Upstream it is at most `sqrt(V_H^2 + 2 A_Y max(0, d - v tau))`. It is never above the old station cap inside the zone. It is `None` past `s_H + 50`.
   - (b) A2.3 on the F0 snapshot of tick 8310: car 13 at 20.1 m/s, 1.9-3.3 m to the side, bounds car 14 to at most `safe_speed(20.1, g, v, 4, tau)`. It does not bind at equal speed beyond `D0 + v tau`. It skips a flagged car, a car with its centre off the track, a car alongside, and a fast car 200-400 m upstream of H, but takes a slow one. It applies when only `c` is in the zone. It returns `None` without a flag.
   - (c) A2.4: kinematic integration of the tracker in the back phase at 10 m/s for a 9 m lateral move keeps `|psi| <= 0.2 rad`. The aim clamp shrinks with yaw by the projected half width.
   - (d) the empty-slice golden is unchanged.
2. G1-G3 of 5.3, digests first (session equivalence 0xe928535caac4a0de).
3. One run of each fixture F0=FA, FB, FC with rows R1-R6 as preregistered, appended to the results document as run 3. Nothing is re-run or tuned.
4. Expected, stated before the run:
   - F0: car 14 joins the queue behind car 13, with no contact, no excursion and no order change.
   - FB: every crossing at or below 14.93 m/s, and the cars coming back from a pass by eye at no more than about 0.2 rad. No line car passes them in the zone.
   - FC: as in run 2.
   - Named risks: R1 for the F0 tail (the cars that went round the queue now wait in it: last pass 24.6 s in run 2, deadline 30 s); R5b for two cars arriving alongside (A2.3); R1 in FB from the slower way back.
   These are not a reason to change any number before the run.
5. A failed row follows CLAUDE.md section 4 (Opus decides the next fix without asking the user).
6. After the rows pass: the bounded Opus audit of 6.6.

Recommended effort: Sonnet high (frozen crate). Where the work goes: A2.2 `hazard.rs::near_hazard` (pass the profile and `tau`); A2.3 a new `hazard.rs::queue_cap` called from `driver.rs` next to `near_hazard`; A2.4 `eye.rs`. Expected size about 150-250 lines with tests.

## Amendment 3 (after failure 3: review of the whole design)

Opus APPROVED (2026-11-18, CLAUDE.md section 4 stop rule, third failure of this contract: whole-design review before any patch; section 2 gate: frozen crate `sim-driver`). Results of run 3: [stopped-car-on-track-results.md](stopped-car-on-track-results.md) section 7 (implementation f85258c, doc bb562ff). Fixtures F0/FA/FB/FC, the window W and rows R1-R6 (section 5, results section 1) are **unchanged**. No criterion is loosened.

### A3.0 Review of the design

Kept: everything of A2.0 and Amendment 2. F0 and FC pass every row, and FB passes R1, R4 and R6. The FB failures come from three gaps, not from the parts that work:
1. A2.3 compares the ego's **speed** with the lead's **station rate** `s_dot`. Two cars at different `t` in a tight corner are then in different frames, and the car on the inside closes in station while it "follows". This is how the overlap (`g <= 0`) that A2.3 left to the existing laws arose. It was not two cars arriving alongside.
2. Nothing keeps two cars that overlap in station apart in a yellow zone. The car coming back by eye steers to the line without looking at other cars, and the line car only matches the speed of a car it overlaps. Real racing has the rule: under yellow the car behind drops back, and a car rejoining the line gives way to cars on it.
3. Two ownership and enforcement defects: the eye tracker keeps the steering while REJOIN is active, and a flagged speed cap is a Planner target, not a limit at the pedals.

### A3.1 Verified causes (code and `target/stopped-car/diag3_fb*.txt`)

The implementer's chain (R2, R3 and R5b are one event at cars 15-16) is confirmed. Two points of the diagnosis are corrected.

1. **Car 15 was never handed back to the Planner.** The hand-back test needs `|t - t_line| <= 0.4 m` and `|heading_error| <= 0.07` for 15 ticks (`eye.rs`, `HANDBACK_*`). Car 15 was 4.5-4.9 m off the line the whole time: car 16, on the line with offset 0, is at t +4.48 at almost the same station. Car 15's `v_tgt` and `v_free` are exactly 10.0 (`V_EYE`) at every sample from 11655 to 11970, before REJOIN. The `off` printed from 11865 is the Planner's plan for side clearance (target -2.77 m, away from car 16), and the eye tracker overrides its steering. The diag `psi` is the heading error against the line, not against the track. So the steering through the contacts was the back phase of A2.4. Its aim reads no other car.
2. **How the overlap arose.** At tick 11760 the centre gap was 12.9 m (bumper about 8 m). By tick 11880 it was 4.4 m, so g < 0 (length 4.72 m, so `hl_sum` = 4.72). Car 16 was at or below car 15's speed for most of this (8.2-11.9 m/s against 9.2-10.6). In the hairpin (kappa about 0.053), car 16 is on the inside at t +4.5 (`1 - kappa t` about 0.76). Its station rate was 13.6 m/s at 10.5 m/s, while car 15 at t -0.4 covered 9.2 m/s of station (ds of each, 15 ticks apart). Through `safe_speed(c.s_dot, g, v, ...)`, A2.3 and the ordinary law bound car 16's speed by car 15's station rate, so car 16 closed by about 4 m/s in station while "following".
3. **The contact.** Car 15's back aim moved it left, about 0.44 m per 15 ticks. Over the same ticks the line runs right across the exit, from +4.5 to about 0, with car 16 on it. The lateral gap fell 4.9, 4.2, 3.5, 2.8, 2.2, 1.8, 1.3, 0.3 m (ticks 11865-11970), with the station overlap held at a 3.9-4.4 m centre gap. Car 16's cap from car 15 with `g <= 0` is `safe_speed = v_c`, so it matches speed and never opens the gap. A1.5 forbids it a lateral target. The contacts at 11919-11977 come next, then car 15's spin (psi 0.37 to 1.2, speed 9.7 to 2.9).
4. **R3 (car 15, 4.72 m out).** REJOIN starts at 11985. The back phase ends only on hand-back or when no flag is left, so it stays latched. In `driver.rs` the eye tracker writes `input.steer` (the block after the bay and bypass trackers, about lines 1091-1100) after the REJOIN block has set it (about lines 1027-1060). The tracker, with its 10 m/s cap and pure pursuit to the line, steers a car that is spun (psi -1.9 to -2.9) or rolling backward. REJOIN never owns the steering, and the car slides out at 13069. This is code-path evidence. A3.8 item 1 confirms it before the patch.
5. **R5a (car 6, 15.36 against 15.22).** From 10564 to 10584 car 6 runs with throttle 0.53-0.64 while it is already above its own planned speed (v 14.1 to 15.6, `v_free` 13.7 to 14.4). Brake is 0.0 until 10588. This is not brake lag. The speed loop accelerates out of the apex against the cap, because the flagged cap only sets the Planner's target and nothing enforces it at the pedals.
6. The other 37 contacts and the R5b change (car 16 past the stranded car 15, tick 12078) are consequences of items 3-4.

### A3.2 Following in the station frame (replaces the formula of A2.3; its car selection is unchanged)

For every car `c` that A2.3 selects (with `g > 0`), with `f = clamp(1 - kappa_c(s_ego) t_ego, 0.5, 1.0)` (`kappa_c` the centreline curvature, `centreline_curvature`):

`v <= f * sqrt( max(0, c.s_dot)^2 + 2 A_Q max(0, g - D0 - (v / f) tau) )`

- The bound is on the ego's **station rate** (`v / f`), the frame of `g` and `c.s_dot`.
- `f <= 1` keeps it never above the A2.3 value. On a straight (`kappa_c` about 0) it is the A2.3 law.
- `cos psi <= 1` is left out, which errs toward the tighter cap.

### A3.3 No overlap in a yellow zone (new; extends A2.3 to `g <= 0`)

A car `c` that passes every A2.3 condition except `g > 0`, with `g <= 0`, whose centre is ahead of the ego's (`c.ds > 0`, or `c.ds == 0` and `c.id < ego_id`), at any lateral position, bounds the ego at

`v <= f * max(0, c.s_dot - V_DROP)`, `V_DROP = 1.0 m/s`.

The car behind drops back until `g > 0`, and A3.2 takes over from there.

No deadlock: of two overlapping cars exactly one has the other's centre ahead (a total order in station, with the id as tie-break), and only that one is bound. This replaces the sentence "a car alongside (`g <= 0`) is left to the existing laws" of A2.3. The flagged car stays excluded.

### A3.4 The car coming back gives way (`eye.rs`, back phase; the A2.4 aim stays its upper bound)

A car `o` counts as traffic to give way to when all of these hold:
- it is running, unflagged, not the ego, and its centre is inside the limits;
- `ds_o` is in `[-(hl_sum + D_GIVE), +hl_sum]` (overlapping, or behind within `D_GIVE = 5 m` of bumper gap, which is at least `D0 + V_EYE tau`);
- it is on the line side of the ego: `sign(t_o - t_ego) = sign(aim_A2.4 - t_ego)`.

For every such car, the back-phase aim lies between `steady.t` and the A2.4 back aim, as far toward the line as keeps `|aim - t_o| >= hw_ego + hw_o_proj + 0.5 m`. Here `hw_o_proj` is the yaw-projected half width of `o`, and the ego's own yaw is in the A2.4 bounds. If no such point exists, `aim = steady.t`: the car holds its lane. The cap `V_EYE`, the body bounds of A2.4 and the hand-back test are unchanged.

Together with A3.3: a line car overlapping from behind drops back, the returning car holds its lane until that car is `D_GIVE` behind, and then merges ahead of it. A3.2 makes it follow. A line car whose centre is ahead makes the returning car drop back (A3.3). Once it is clear ahead, the returning car merges behind it (A2.3). Order is kept in both cases.

### A3.5 REJOIN owns the steering (`driver.rs`, `eye.rs`)

When REJOIN is active (`rejoin_cmd` is `Some`):
- the eye machine ends any latch or back phase (`EyePass` reset) and gives no command, so no cap and no aim;
- neither track-frame tracker (the eye pass and the retiring car's `aim_t`) writes `input.steer`.

Once REJOIN ends, the Planner and Controller drive as usual. A flagged car still ahead can latch A1.3 again through the normal trigger.

### A3.6 Flagged caps at the pedals (R5a; `driver.rs`)

Let `v_hz` be the minimum of the eye cap, the `near_hazard` cap (A1.2/A2.2) and the queue cap (A2.3, A3.2, A3.3). The retiring car's cap, REJOIN and the pit are excluded. When `v_hz` exists, `rejoin_cmd` and `pit_cmd` are `None`, and the ego is not the retiring car, then after the Controller and before `lock_release`:
- if `stabilise.speed > v_hz`, `throttle = 0`;
- if `stabilise.speed > v_hz + 0.3 m/s`, `brake = max(brake, min(0.5, 0.3 * (stabilise.speed - v_hz - 0.3)))`.

A car at its cap is untouched. Only an overshoot is cut, the way a driver lifts and dabs the brake under a yellow. Car 6 in run 3 would have had throttle 0 from 10564, at 14.1 m/s against the 15.22 limit. The cap values (A2.2's `0.85 v_profile(s_H)` and the `v tau` term) are unchanged.

### A3.7 Unchanged, and bit-identity

- A1.1-A1.5, A2.2 and A2.4 are unchanged except as stated.
- Not changed: the approach cap (A1.2, against a standing car), the ordinary longitudinal law (unflagged, a non-goal), and the retiring car's stop.
- Everything new is reached only with a flag (`any_hazard`). Flag-free races stay bit-identical.
- F0 and FC numbers may move slightly where `f < 1` in a curve. This is a flagged branch.

### A3.8 Verification (same order as A2.6)

1. **Before the patch (evidence of A3.1 items 1 and 4).** Add the eye phase (latched, back or idle) and whether the tracker wrote the steering to the harness `diag` line (an example change, not production). Rerun `diag` for FB 11640-12100 on f85258c, then confirm:
   - car 15 is in the back phase from about 11725 through 11985 and later;
   - the tracker writes its steering while `rejoin` is true.

   If either is false, stop and return to Opus before any patch.
2. **Unit tests in `sim-driver`:**
   - (a) A3.2: on the FB tick-11760 geometry (ego t +3.3, kappa 0.053, lead t -3.2 at `s_dot` 9.4), the cap equals the A3.2 formula with `f` about 0.83 and is below the A2.3 value. On a straight it equals A2.3.
   - (b) A3.3: an overlapping car whose centre is ahead binds at `f (v_c - 1)`. One whose centre is behind does not bind. Of a pair, exactly one binds, including at `ds == 0`. A flagged car does not bind, and nothing binds without a flag.
   - (c) A3.4: the back aim never closes on an overlapping line-side car below `hw + hw_o + 0.5`. It holds `steady.t` when the car is already nearer. It ignores a car on the far side and a car more than `D_GIVE` behind. It equals the A2.4 aim with no such car.
   - (d) A3.5: with REJOIN active the tracker does not write the steering and the back phase is cleared.
   - (e) A3.6: throttle 0 above the cap, the brake law, inactive at the cap, without a flag, with REJOIN, and for the retiring car.
   - (f) The empty-slice golden and the A1/A2 tests are unchanged.
3. **G1-G3 of 5.3, digests first** (session equivalence 0xe928535caac4a0de).
4. **Run 4.** One run of each fixture F0=FA, FB and FC with rows R1-R6 as preregistered, appended to the results document as run 4. Nothing is re-run or tuned.
5. **Expected, stated before the run:**
   - FB: car 16 never overlaps car 15 in station in the zone. Car 15 holds its lane, then merges ahead of car 16. No contact and no excursion. Every crossing is at or below about 14.5 m/s.
   - F0 and FC: as in run 3.

   Named risks:
   - R1 for the FB tail: car 23 at 28.0 s of 30 s in run 3, and cars now drop back and give way.
   - R1 if a car stands overlapping a standing unflagged car (A3.3 with `v_c = 0`).

   These are not a reason to change any number before the run.
6. **A failed row** follows CLAUDE.md section 4. Opus decides the next fix without asking the user, and since this contract has failed more than twice, another whole-design review comes before any patch.
7. **After the rows pass:** the bounded Opus audit of 6.6.

Recommended effort: Sonnet high (frozen crate). Where the work goes:
- A3.2 and A3.3: `hazard.rs::queue_cap` (pass `t_ego`, `kappa_c` and `ego_id`);
- A3.4: `eye.rs` back phase (the view is already passed);
- A3.5 and A3.6: `driver.rs`.

Expected size about 150-250 lines with tests.

**Question for the user (row R5a, not changed here).** R5a checks every crossing of the hazard's *current* station from the retirement tick onward. The one violation in run 3 is car 6 passing the retiring car while it was still rolling to the side at 3.9 m/s, about 0.4 s after the flag. Should the yellow speed limit apply while the retiring car is still moving, or only once it has stopped (below 0.5 m/s)? A3.6 aims to pass the row as written. The row stays unchanged unless the user decides otherwise.

## Amendment 4 (after the audit of run 4: the two open notes; Opus APPROVED, 2026-11-18)

The audit of run 4 approved the design with two notes. Neither happened in F0, FB or FC. This amendment closes both. No row and no fixture changes.

### A4.1 A retiring car that never stops is recovered anyway (`sim-session`)

The flag ends only through the hold: the car must fall below `STOPPED_MPS`, then `RECOVERY_TICKS` later it is withdrawn. A car that keeps rolling (for example in REJOIN Roll, whose throttle ignores the retire cap) would carry the flag to the end of the race.

New rule: the session records the tick the retirement was classified (`retire_tick`). A latched hazard car that has not started its hold `STOP_TIMEOUT_TICKS` = 2700 ticks (45 s) after that tick is withdrawn at once. 45 s is twice the time a car at 90 m/s needs to stop at the retire profile's 4 m/s², plus the pull to the edge. A car that stops in time is unchanged (recovered 120 s after it stopped).

### A4.2 The way back stops crawling after 10 s (`eye.rs`, back phase)

A3.4's give-way can keep the returning car off the line for as long as line traffic keeps coming, and the back phase caps it at `V_EYE` all that time.

New rule: the back phase counts its ticks. After `BACK_CRAWL_TICKS` = 600 ticks (10 s) the eye command carries no speed cap of its own (`EyeCmd::cap` becomes `Option`, `None`). The aim is unchanged: the A2.4 aim with A3.4's give-way, and the hand-back test is unchanged. The car picks up speed beside the line and merges when the line side is clear. The yellow-zone, approach and queue caps (A1.2, A2.2, A2.3) still apply, so this does not let a car speed in the zone. The A3.6 pedal cut uses the same flagged caps without the eye cap.

The back phase is not ended by the timeout: handing the car to the tracker while it overlaps a line car was the FB failure of run 3 (A3.1).

### A4.3 Unchanged, and bit-identity

- Flag-free races are bit-identical (both rules are reached only with a latched hazard car or an active eye pass).
- F0, FB and FC are expected to be unchanged unless a back phase lasted over 10 s or a retiring car took over 45 s to stop. Rerun all three with rows R1-R6; a changed number is reported, a failed row follows CLAUDE.md section 4.

### A4.4 Verification

1. Unit tests: (a) the session withdraws a latched car still rolling at `retire_tick + 2700` and keeps the hold path otherwise; (b) the eye cap is `V_EYE` for the first 600 back ticks and `None` after, and resets with a new latch.
2. Regression: workspace tests, session equivalence `0xe928535caac4a0de`, clippy no new warnings.
3. F0, FB and FC rerun (run 5), rows R1-R6 as preregistered.

## Pit penalties adjudicated after rejoining

The exclusion of pit retirements in section 4.1 applies on the **pit surface**.
A failed service may instead become a retirement after leaving the pit road.
At the retirement tick, a car whose centre is in the racing corridor and not
on the pit surface now uses the existing yellow, pull-aside, hold and recovery
sequence, even when the recorded reason is `DNF_PIT`. The result stays
`DNF_PIT`. The pit-specific 60 s withdrawal, beached cars, ordinary live spins
and the existing 45 s / 120 s recovery clocks are unchanged.

Reproduction: desktop GT3, 24 cars, dry, eight laps, seed 66231, from
`c55a429e` (before the traffic changes). At +473.00 s, #21 hit #24 in its
box. #21 beached off track; #24 missed service and was disqualified on
asphalt at s=820.77 m (+582.50 s). The old pit-only withdrawal could never
clear it there. The archived unmodified race recorded zero finishers at
1200 s; a fresh replay matched that collision and queue through 610 s.

Applying **only** the retirement change to the same fixture leaves the impact
and the two DNF results intact. The first 69,645 sampled driver rows (5 Hz)
are identical, until adjudication. #24 stops at the edge at tick 36008 and
is recovered at 43208, exactly 7200 ticks later. The other 22 cars finish by
+814.23 s. This is recovery evidence, not prevention of the original contact.
The newer traffic timing on `766c86da` does not reproduce the original contact.

Focused check: `cargo test --release -p sim-session --lib pit_penalty_after_rejoin`.
