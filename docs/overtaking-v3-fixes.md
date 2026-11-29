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
  refused at every age; `edge + 1e-6` and 40 m ahead (at the ego's time) are released. Fails before, passes after.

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
- **Fix.** A release hold. When an attack phase ends by any path other than the checked return or suppression, the machine keeps
  `release = Some((offset, tick))` with no belief: the target stays `offset`, and each tick it runs the checked return (gate G,
  gate T against every car, F1's exemption); it releases when the return passes, after `RELEASE_HOLD_MAX_TICKS` = 180 (3 s,
  the abort dwell), or when a higher lateral owner takes over. No speed bound, no pair clearance in the hold. A new belief can
  form during the hold; an attack commit cannot (`try_attack` requires no path in motion and no hold).
- **Tests.** Complete with the return blocked by a third car, then the opponent beyond 120 m: target kept, released when the
  third car leaves (one tick after); with the third car staying: released at tick 180, not before.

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
- **Fix.** Remove the field and its false branches; the machine always behaves as `live_abort = true`. Port the unit tests to that
  behaviour, with expectations taken from the module documentation and `docs/overtaking-v2.md` 6.13-6.48, not from the output of
  the code. A test that only covered a removed branch is removed and listed in the result document.
- **Bits.** Attacks on: identical (the branch taken is the same). Attacks off: unreachable. Checked by one attacks-on race digest
  before and after (any race of the 4-race set, `PB2_ATTACK=1`).

### F7 (process): one switch carries six behaviours

- **Defect.** `set_attack_commits_enabled` sets attack commits, the lead model's slow allowance, the gap floor at the lead, live
  abort (F5 removes it), the tow gap and the mirror rule. A result cannot be attributed to one of them.
- **Fix.** One `World`/`Driver` setter per behaviour; `set_attack_commits_enabled(b)` keeps its meaning by calling all of them with
  `b` (callers and harnesses unchanged). No default changes.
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
