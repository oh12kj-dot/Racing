# Overtaking: fixes for the defects of the 2026-11-29 audit (Opus contract)

Scope: the present attack logic (v2, `attack_commits` switch, default off) in `crates/sim-driver/src/{engagement,room,attack}.rs`
and `driver.rs`. `sim-driver` is frozen: this document is the Opus contract; one bounded Opus audit after the implementation.
Part G of [overtaking-v3-design.md](overtaking-v3-design.md) is not in scope, but F1, F2 and F5 sit in parts G reuses (the checked
return, the latched pair, the test harness), so they go in before G.

**Global must-preserve: with attacks off (the default) every race is bitwise the same.** Each fix below is reachable only in an
attack phase, in the mirror-rule branch or in the set-up commit, all of which need `set_attack_commits_enabled(true)`. Checked
by the existing bit-identity runs (3 races) and `pb2_session_equivalence`.

## Defects and fixes (in implementation order)

### F1 (high, reproduced): the checked return drops a car alongside from gate T

- **Defect.** `checked_return` (`engagement.rs:1581`) exempts "cars entirely ahead" with
  `ds = signed_delta_s(s, c.s + c.speed * age)`: the car is moved to *now*, the ego stays at its perceived station, which is
  delayed by the same `age` (`Perception::preview_delay` = the snapshot ring's delay). The car appears `v age` further ahead.
- **Evidence (audit, reverted).** Harness with a delayed snapshot, V = 60 m/s, car 2 on the line:
  age 0 alongside: refused; age 12 alongside: **released**; age 12, 4 m behind: **released**; age 21, 8 m behind: **released**.
  With the ego also moved by `v age` all four are refused.
- **Fix.** Both at the ego's time, as `traffic_ok` does (`start_s = s + v age`):
  `ds = signed_delta_s(s + v * age, c.s + c.s_dot * age)` (`s_dot`: gate T's own prediction rate).
- **Tests.** (1) The harness gets a snapshot age (`Scene::snap_age`, default 0; the frame is pushed at `tick - age` and at
  `tick`). (2) `the_checked_return_ignores_cars_entirely_ahead_only` runs at age 0, 12 and 21: alongside, 4 m and 8 m behind are
  refused at every age. Keep a car barely beyond the static edge in the sweep, even at equal speed.
  In the fixture, 40 m ahead is released. Fails before, passes after.

### F2 (medium, code path): an attack is lost when the ego crosses the line first

- **Defect.** In every phase `step()` drops the belief when `lapped_by(laps, ego, opp)` (`other < ego`, World's counter).
  Alongside or in Complete with the ego's centre ahead, the ego crosses the S/F line first and, for the ticks until the opponent
  crosses, the opponent reads one lap down: the attack ends (no completion, no checked return).
- **Fix.** The lapped test decides who may become an opponent, not whether a running pass continues. In the attack phases
  (`in_attack()`) the latched opponent is not re-tested; at belief creation and in Assess/Pressure the test is unchanged (the
  opponent is ahead there, so it crosses first and cannot read lapped). A pair cannot truly go a lap apart within
  `OPPONENT_RANGE_M` during one attack.
- **Not here.** The two lap-count sources (World's counter, `lap_timer`) are the separate item of the program audit; F2 does
  not depend on it.
- **Test.** Attack -> Alongside with the ego 1 m ahead (centre); one step with `opponent_laps_down` true for the opponent:
  phase stays Alongside, target kept; next step false: unchanged. Fails before.

### F6 (low; also the residue of F2): an attack that ends without its checked return releases unchecked

- **Defect.** Every exit from an attack phase except the checked return (belief dropped: opponent beyond 120 m in Complete,
  opponent gone, view incomplete) clears the target in one tick; the lateral target falls back to the scenario offset with only
  the side clearance, never gate T against a third car.
- **Fix.** Retain the planner's current attack side when the opponent is lost. Keep the geometry and
  traffic checks available if commits are switched off. A missing snapshot cannot clear the hold.
  At 180 ticks, yield speed if the path is still blocked and the view is complete. Release the target
  after a checked return, after the car is already back on the scenario path without an owned path,
  or when a higher-priority lateral owner takes over. No new engagement starts during the hold.
- **Tests.** A third car remains alongside after the opponent leaves range. Keep the side past 180 ticks
  and reduce speed. With no complete view, continue holding. When the view is complete and the third
  car has cleared the return, release the hold.

### F3 (medium): the mirror rule releases the room on any tick behind the mirror

- **Defect.** `room.rs:122`: with the mirror rule on, an obligation ends on the first tick the attacker's front axle is
  perceived behind the mirror. At the boundary this toggles (perception noise and the cars' own relative motion), and the
  defender's target moves toward the attacker and back.
- **Fix.** Hysteresis: an existing obligation ends on the mirror rule only when the axle is behind the mirror by more than
  `ROOM_MIRROR_HYST_M` = 0.5 m. The stationary longitudinal perception noise is at most about 0.1 m (sigma_ds <= 0.8 m through
  the 0.5 s low-pass: std = sigma sqrt(a/(2-a)), a = 1 - exp(-dt/tau)), so 0.5 m is about 5 std; a car that truly drops back
  loses it within a few ticks. The trigger is unchanged (axle at the mirror). The other releases are unchanged.
- **Superseded by G1** (decided once, kept to the exit). Kept small for that reason.
- **Test.** Attacker axle at the mirror (obligation held), then 0.3 m behind: held; 0.6 m behind: released; back to 0.3 m behind:
  no new obligation (the trigger needs the mirror).

### F4 (low): the set-up patience key depends on where the car is when it scans

- **Defect.** `zone_key = round((s + d_start) / 10)`, where `d_start` comes from a 5 m scan started at the car's own station: the
  braking point is found 0-5 m late depending on `s`, and for about half the zones the two possible values round to different
  keys. The patience after an aborted set-up (2^n laps for that zone) is then missed on the next lap.
- **Fix.** The key is the braking point on the absolute 5 m grid: the first `k` with `decreasing(5k)` and not `decreasing(5(k-1))`,
  searched over `k` in `[floor((s + d_start)/5) - 2, ... + 1]`; `zone_key = k`. `braking_ahead` itself is unchanged (the default-on
  corner mistakes read it).
- **Test.** The same zone approached from 20 stations spaced 0.25 m apart before the window: one key.

### F5 (important for G): the attack's unit tests run a configuration production never runs

- **Defect.** `set_live_abort` is set only by `set_attack_commits_enabled`, so with attacks on `live_abort` is always true, and with
  attacks off no attack phase is reached. The `live_abort == false` branches (no set-up commit, no R2 run test, no late pull-out,
  `lines_met = true`, no re-anchoring of `s_x`, no abort speed cap) are production-dead. All unit tests in
  `engagement/attack_tests.rs` use `EngagementMachine::new()` (`live_abort` false): they verify the dead configuration. In it a
  passed `s_x` makes `v_X` an in-path bound (`conflict_step` returns 0), i.e. full braking beside the lead.
- **Compatibility evidence.** The standalone public `Driver::new` constructor enables commits with
  `live_abort == false`. The World path configures the bundled switch when adding the driver. Removing
  the false branches would also change the standalone constructor's reachable behavior.
- **Current coverage.** Explicitly exercise the live World configuration in targeted tests and race
  traces. Revisit retiring the legacy branches when replacing the attack rules under Part G.

### F7 (process): one switch carries six behaviours

- **Defect.** `set_attack_commits_enabled` sets attack commits, the lead model's slow allowance, the gap floor at the lead, live
  abort (F5 removes it), the tow gap and the mirror rule. A result cannot be attributed to one of them.
- **Fix.** `AttackOptions` selects each behavior independently for current and newly spawned drivers.
  `set_attack_commits_enabled(b)` still sets all six to `b`. No default changes.
- **Test.** Bit identity of the attacks-on race digest (as F5).

### Not changed

- **Closing speed mixing forward speed and `s_dot`** (audit item 8): the difference is `1 - cos(heading)`, about 0.1 % at 0.05 rad
  (0.06 m/s at 60 m/s) against a 1 m/s threshold. No effect worth a change.
- **Module documentation, `engagement.rs` line 67**: the missing line break before "Qualifying overlap" is fixed (text only).

## Verification

| step | check | wall |
|---|---|---|
| each fix | its regression test fails before and passes after (recorded in the result document) | - |
| all | `python -I tools/test-fast.py`: every test passes | 3 min |
| attacks off | the 3 bit-identity races and `pb2_session_equivalence`: identical | 5 min |
| attacks on | F5 and F7: one race digest identical before/after. Then all fixes: the 4 races of 26 min (`PB2_ATTACK=1`): contacts and excursions not above the present run, completions and aborts reported | 7 min |

The attacks-on races are a sanity check of a logic that G replaces, not an acceptance; no pass-rate row. Stop rule of `CLAUDE.md` §4.

## Implementation

Sonnet, effort medium. Order F1, F2, F6, F3, F4, F5, F7 (F1 and F2 first: small and independent; F5 before F7 because it
removes one of F7's behaviours). One commit per fix. Then one bounded Opus audit (`CLAUDE.md` §3) with the diff, this document and
the verification evidence.

## Audit (Opus, 2026-12-04): APPROVED WITH NOTES

- Finding 1 (medium, fixed): the F6 hold survived a retire or a pit call (a scenario offset that Engagement outranks).
  `EngagementInput::scenario_move` (pit call or retire) now ends the hold at once; test `a_scenario_move_ends_the_release_hold`
  fails before, passes after.
- Finding 2 (low, fixed): after 180 ticks the hold yields only to a car on the return side; with nobody there it keeps the
  side without the 15 m/s cap.
- Finding 3 (recorded): in Abort with the return blocked by traffic or by closing on the opponent, speed is capped at the
  lead's `s_dot - 1` m/s. Not in the original contract; kept (safe direction).
- Finding 4 (recorded): F1 also subtracts the closing distance and `LON_ACCEL_ALLOWANCE` over the age plus the sweep, so
  more cars stay in gate T than the contract's formula alone (safe direction).
- Finding 5 (fixed): `§` restored in the `engagement.rs` doc comments. F3's 0.5 m is now `ROOM_MIRROR_HYST_M`.
- Note 6: `Driver::release_attack_gap_for_tests` is public (doc-hidden) and clears the lead; tests only.
