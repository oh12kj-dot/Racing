# Phase 5 overtaking redesign: the committed pass

2026-10-29. **OPUS REDESIGN PROPOSAL** under the stop rule of
[phase-5-overtaking.md](phase-5-overtaking.md) Amendment 5 §5. Run 4 was failure 2 on the PB-2 base
([results](phase-5-overtaking-results.md#run-4-2026-10-29-amendments-4-and-5-and-rejoin-1-head-4a74286)).

Scope: `crates/sim-driver/**` stays unfrozen for this scope. `crates/sim-vehicle/**` stays frozen. This is
not Amendment 6: it replaces the P5-B trigger, admission and abort rules. It keeps the P5-A prerequisites, the
ADR-0012 safety layer, the PB-2 safety fixes (Amendments 2–5 §2/§3) and REJOIN-1.

## 1. Root cause: why the attack machine cannot produce an overlap

The evidence from run 3, the D1/D3 diagnostics and run 4 gives one structural cause, plus two physical facts that
make it worse.

**C1. The trigger asks for two things the base makes mutually exclusive: "close" and "closing".**

- In Pressure, the follower in the lead's path is speed-bound by `v_P` (and `v_G`).
  - Whatever surplus it has (pace, tow) is clamped away.
  - Its measured closing speed is therefore ≈ 0 exactly when it is close.
- Measured closing ≥ 1 m/s (`closing_1s`, `c_corner`) appears only when the follower has fallen back and is
  catching up again.
- So the admitted attacks started 17–31 m back (centre), with a mean closing of 0.33 m/s (run 3, D1).
- Amendment 5 then correctly refused those, because they cannot reach an overlap.
- The conjunction (tow) ∧ (closing ≥ 1) ∧ (overlap reachable) is nearly empty by construction.
- Five amendments narrowed the gates and never changed this.

**C2. The braking pass is required to be overlapped before its gain exists.**

- The physical gain of a dive is emergent:
  - the faster-cornering car targets a higher apex speed, so it needs less braking distance;
  - it brakes later on its own line and carries more speed to the conflict point.
- The abort station of trigger (b) is the braking point (Amendment 1 §3), and the admission predicts the overlap
  from the measured closing only (Amendment 5 §1). So the attack has to be overlapped *before* braking starts.
- No braking pass can satisfy that. S-04 never had a braking entry.

**C3. Physically, the follower is held back where a pass is decided.**

- ADR-0012's anticipation window expects the lead to brake up to 1 s early, so the in-path follower backs off
  before each braking zone.
- D3 (S-04): within `v·T_OPEN` of the braking point, the median bumper gap is 3.9 m *beyond* the tow window.
  Only 2,171 of 8,849 ticks are inside it.
- This is correct safety behaviour for a car *in path*. It is wrong to make the pass decision there and then.

**C4. Facts that constrain the speed sources** (checked in code):

- **DRS has no effect.**
  - `VehicleInput::drs` is accepted and ignored by the frozen `sim-vehicle`.
  - It is not a speed source in this scope.
- **Slipstream exists physically.**
  - `sim-core/src/wake.rs` gives up to 15 % Cd reduction from 5 m, fading to 0 at 40 m.
  - The wake half-width is `1.2 + 0.05·gap` m.
- **But the driver discards the tow gain.**
  - The free target is `pace·v_cap`, from the neutral-drag profile.
  - A towed follower just uses less throttle, or is held by `v_P`.
  - Its gain shows up as *held surplus* (`v_free − v`), not as speed.
  - Pulling out ≥ 2.5 m sideways loses the tow. That is real, and it is not modelled away here.
- **Pace differences are real and large.**
  - Pace scale ranges 0.90–0.98 of `v_cap` (`planner.rs` `PACE_SCALE_*`).
  - The S-03/S-04 attackers are pace 1 against a pace 0 lead.
  - The advantage is mostly corner and braking pace (S-04 has one spec), plus Cd for S-03.

**Conclusion.** The surplus exists, but the base stores it as *held surplus* behind the lead. The old machine
looked for it as *closing*, which only appears far back. The braking-pass gain was also forbidden to count before
it happens. The fix is not another gate. It is a different manoeuvre:

1. **commit from the tow** on *measured advantage*, not measured closing;
2. **leave the lead's path before the braking zone**, so `v_P` against the lead releases and the surplus turns
   into position by itself;
3. **decide at the geometric conflict point** of the target corner, not at the braking point;
4. **make bail-out safety an explicit speed bound**, rather than a refusal to start.

## 2. Chosen design: the committed pass

The phases keep their names (`Assess → Pressure → Attack → Alongside → Complete | Abort`). `Attack` now means a
*commitment to one target corner C*. Lateral ownership is unchanged: Avoidance > BlueFlag > Engagement > Scenario.

### 2.1 Measured advantage `A` (replaces `closing_1s ≥ 1` and `c_corner ≥ 1` as triggers)

- **`A_str`, held surplus:**
  - the mean over the last 1 s (`CLOSING_1S_TICKS`) of `max(v_free − v, 0)`;
  - only ticks on which the binding limiter is the opponent's bound (`v_P`/`v_S`/`v_G` of the latched lead)
    count; other ticks contribute 0;
  - `v_free` is the planner's free target before interaction (`Planner::gap_speeds().0`), so this is the ego's
    own measured quantity, not a predicted gain.
- **`A_cor`:** the existing `c_corner`, unchanged. It is the mean realised closing in Pressure corners while
  unbound, over 20 s.
- **`A = max(A_str, A_cor)`.**
- **`AttackKind`** becomes a *label of the advantage source*:
  - `Straight` if `A_str ≥ A_cor`, otherwise `Braking`;
  - it is used for counters and fixtures only. There is no separate trigger path.

### 2.2 Commit (entry from Pressure)

All of these must hold on a fresh, complete TrafficView, opponent latched, after the existing Attack dwell:

1. **Tow:** bumper gap `0 < gap ≤ g_des + TOW_MARGIN_M`. This is unchanged.
2. **Advantage:** `A ≥ A_MIN_MPS = 1.0`.
3. **Commit window:**
   - ego is not in a braking zone;
   - the next braking point (the start of corner C, from `braking_ahead`) is at
     `d_start ∈ [l_trans + v·T_COMMIT_MIN_S, v·T_COMMIT_MAX_S]`;
   - `T_COMMIT_MIN_S = 1.0`, `T_COMMIT_MAX_S = 6.0`;
   - `l_trans` is the production transition length for the move.
4. **Side:**
   - the inside of C first, then the other side;
   - offset `attack_offset(…, required)` with `required = ego_hw + opp_hw_proj + SIDE_CLEARANCE_M`;
   - this is unchanged, and so are the corridor/body-aware clamp (Amendment 4 §1) and gate G on the realised
     path (Amendment 1);
   - gate T applies against every car except the latched lead.
5. **Conflict station `s_x` exists.**
   - The lead's expected line is `t_L(s) = clamp_corridor(t_ref(s) + (t_lead − t_ref(s_lead)))`.
   - The attack line `t_A(s)` is the realised, clamped attack target.
   - `s_x` is the first station in `[s_brake(C), s_exit(C) + HOLD_PROBE_M]`, scanned at `SCAN_STEP_M = 5 m`,
     where `|t_A(s) − t_L(s)| < required`.
   - If there is none, `s_x = s_exit(C) + HOLD_PROBE_M`.
   - A new function, `attack::conflict_station`, computes it.
6. **Two-wide:**
   - over `[s_x, s_exit(C)]`, the track-limit width is at least
     `2·(ego_hw + opp_hw) + SIDE_CLEARANCE_M + W_TWO_EXTRA_M`, with `W_TWO_EXTRA_M = 1.4`;
   - the 1.4 m is 2 × (0.5 m body-aware margin + 0.2 m corridor safety);
   - a new function, `attack::two_wide_ok`, checks it.
   - A corner that cannot hold two cars is never attacked.
7. **Bail-out feasible:** the conflict bound `v_X` (§2.3), evaluated now, is at least `v`. Committing must never
   demand immediate braking.

Each refusal is counted by reason:

- `not_in_tow`
- `no_advantage`
- `window`
- `geometry`
- `traffic`
- `not_two_wide`
- `bailout_infeasible`

A refusal does not start the dwell.

### 2.3 Conflict bound `v_X` (new safety term: bail-out guaranteed)

Once ego is on the attack line, the lead is out of its path, so `v_P`/`v_S` against it release. That is the
intended effect. `v_X` restores the one guarantee that release removes: **if ego is not alongside by the time the
lead reaches `s_x`, ego can be behind it there.**

**Definition.**

- Use the ADR-0012 lead expectation `xc = lead_trajectory(…)` for the latched opponent, with the same pace
  estimate.
- `k_x` is the first prediction step at which the lead's predicted station reaches `s_x`.
- `v_X` is the largest `u ∈ [0, v_cap]` (24 bisection steps) for which
  `gap + xc[k] − x_e[k] ≥ g_req` holds for every `k ≥ k_x`:
  - `x_e` is ego's predicted trajectory of `min_predicted_gap`: hold `u` for τ, then the lower of braking at
    `a_b` and its own profile;
  - `gap` is the bumper gap along s;
  - `g_req = min(D_PRED_M, max(gap, 0))`.
- `v_X = +inf` if `k_x > PREDICT_STEPS`, or if `u = v_cap` is feasible.

**Implementation.**

- Generalise `min_predicted_gap` with a `k_from` argument.
- Existing callers pass `k_from = 0` and must stay bitwise.
- Add `predictive::conflict_bound(ctx, track, ego_s, c, gap, s_x, a_brake, tau)`.

**Anomalous lead (ADR-0012 latch).**

- Abort at once.
- Until the waiver or return below, `v_X` is the worst-case `safe_speed` against the lead's bumper gap, as if the
  lead were in path.

**Arming and waiver.**

- `v_X` is armed from Commit.
- It is *waived* while ego is at least half-car overlapped: `ds ≤ Σhl − hl_min`, measured.
  - From then on, side clearance (P5-A1 and Amendment 5 §2) governs both cars.
- It re-arms only when `ds > Σhl`, which is a positive bumper gap.
- It is disarmed:
  - at Complete;
  - when the Abort's checked return has released the target, because ego is then back in path and `v_P`
    governs;
  - when the belief is dropped.

**Composition.**

- `v_safe = min(v_safe, v_X)` in `interaction.rs`, where `v_safe` is assembled today.
- `v_X` can only lower speeds. `v_P`/`v_S` for every other car are unchanged.

### 2.4 Attack → Alongside → Complete | Abort

- **Attack.**
  - Hold the attack target.
  - Speeds come from ego's own profile on its own line, minus `v_X`.
  - The planner's offset-path lateral cap applies as today. The inside line pays for its own curvature.
  - Nothing credits a gain. Whatever late braking and corner speed the attacker has comes from the physics and
    from its own speed law.
- **Alongside:** `ds ≤ Σhl`. This is unchanged.
- **Abort station = `s_x`** for every attack.
  - At `s_x`, and on every tick after it, abort unless Complete holds or a half-car overlap holds.
  - This replaces both `d_end − l_ret − 5 m` and `d_start`.
- **Further aborts:**
  - the opponent becomes anomalous;
  - the opponent leaves the TrafficView for longer than the existing hold;
  - Avoidance takes ownership.
- **Abort behaviour** is unchanged from Amendments 2/3:
  - keep the side while overlapping;
  - once behind by `Σhl + ABORT_RETURN_MARGIN_M`, run the checked return, with gate T and the cars-ahead
    exemption;
  - then a 3 s dwell, then Pressure.
  - `v_X` stays armed until the return releases, so ego arrives behind the lead by construction rather than by
    luck.
- **Complete:** ego is ahead by `Σhl + COMPLETE_MARGIN_M`, then the checked return. This is unchanged.
- **Defender:** none in this slice (P5-3). The lead only obeys side clearance.

## 3. Deleted (no patchwork)

- `overlap_reachable` and `E_ADMIT_M` (Amendment 5 §1), with their tests and the `overlap_unreachable` counter.
- The trigger split (a)/(b):
  - `closing_1s ≥ CLOSING_TRIGGER_MPS` and `c_corner ≥ CLOSING_TRIGGER_MPS` as conditions;
  - the `T_OPEN_S` braking-point test in `try_attack`;
  - `on_straight` as a trigger condition (delete the function if it has no other user).
  - `CLOSING_TRIGGER_MPS` is renamed `A_MIN_MPS`.
- The two abort stations and `ABORT_STATION_MARGIN_M`.
- `closing_1s` and its window, if no non-diagnostic user remains. The D1/D3 scratch instrumentation is not ported
  into production.
- The Amendment 1 §3 rule "abort at the braking point unless half-overlapped" (subsumed by `s_x`).

**Kept as they are:**

- P5-A1 side clearance, with the Amendment 5 §2 look-ahead and limit bound;
- the Amendment 5 §3 SideClearance re-targeting;
- the body-aware engagement clamp (Amendment 4 §1);
- gate G on the realised path;
- gate T;
- the checked return (Amendment 3);
- the Attack dwell, `ABORT_DWELL_TICKS`, `COMPLETE_MARGIN_M`, `TOW_MARGIN_M`;
- `v_P`/`v_S`/`v_G`, ADR-0012 including `T_EARLY_S`;
- REJOIN-1.

## 4. Invariants preserved

1. **Controls only.** AI outputs only steering, throttle, brake, gear, clutch and drs. `drs` stays `false`. There
   is no state write and no lap-time or result randomness (CRITICAL 1–3, 8).
2. **Safety bounds.**
   - `v_P`/`v_S` are unchanged for every car in path.
   - `v_X` is an additional minimum.
   - Avoidance keeps its priority and triggers.
3. **Side clearance and body-aware limits** apply to every owner, as after Amendment 5. The engagement targets keep
   the 0.5 m body-aware margin.
4. **REJOIN-1** is unchanged. Its fixtures stay green.
5. **Determinism:**
   - no RNG;
   - the fixed step;
   - bisection and scans are fixed-iteration and fixed-step;
   - track position stays in `s` via `wrap_s`/`signed_delta_s`.
6. **Solo and no-engagement bitwise.**
   - With no latched opponent, nothing new runs.
   - The solo invariant, the no-signal golden and every hash in which no Attack entry occurs stay bitwise.
   - Pressure is unchanged. `A_str` sampling is passive state.
   - A hash change in a run with no Attack entry is a defect, not a re-freeze.
7. **Ordering.** Ordering stays `(laps_completed, s)`. Simulation Core does not know rendering.

## 5. Interfaces and files

- **`crates/sim-driver/src/engagement.rs`**
  - Rewrite `try_attack`: §2.1 and §2.2.
  - Rewrite the `attack_step` abort logic: §2.4.
  - `AttackState` gains `s_x`, `armed: bool` and the advantage label.
  - `EngagementMachine` exposes `conflict() -> Option<ConflictReq { opp_id, s_x }>` while `v_X` is armed.
  - `EngagementInput` gains `v_free` and `opp_bound: bool`, the binding-limiter flag of the previous tick.
  - Counters:
    - add the §2.2 refusal reasons, `bailout_infeasible`, `v_x_binding_ticks` and `abort_min_gap_m`;
    - remove `overlap_unreachable`.
- **`crates/sim-driver/src/attack.rs`**
  - Add `conflict_station` and `two_wide_ok`, both pure and unit-tested.
- **`crates/sim-driver/src/predictive.rs`**
  - Add `k_from` to `min_predicted_gap`. Existing behaviour is bitwise.
  - Add `conflict_bound`.
- **`crates/sim-driver/src/interaction.rs`**
  - Compose `v_X` into `v_safe`.
  - Report the binding limiter. It is already sampled for `HeldUpWindow`; reuse it.
- **`crates/sim-driver/src/driver.rs` and `planner.rs`**
  - Plumbing only: `v_free` from `gap_speeds()`, and the `ConflictReq` handed to interaction.
  - There is no speed-law change in the planner.
- **`crates/sim-core/tests/phase5_p5b/spec.rs` and `phase5_p5b_fixtures.rs`**
  - The new and updated fixtures of §6.
- **The race runner** (the PB-2 acceptance runner) reports the §6 race counters, with the field sums including
  every new counter.

## 6. Acceptance (preregistered, all required)

Fixtures and their criteria are committed before any run. No constant from §2 is tuned after a result. Failures
are reported with evidence.

**P0. Feasibility measurement (before implementation; measurement only, no code change to `sim-driver`).**

- Run each fixture car solo for 360 s with the fixture's seed.
- Report:
  - lap times;
  - apex speed per corner;
  - maximum speed per straight;
  - the fraction of straight ticks at full throttle.
- **Rule.** If an attacker's solo lap is less than 1.0 % faster than its lead in S-03 or S-04, that fixture is
  ill-posed.
  - Stop and report to Opus before implementing.
  - The machine is not changed for it.
- This is the only gate that may reclassify a fixture, and it runs before any redesign result exists.

**U. Unit tests**, each with a negative case:

1. `A_str` counts only ticks bound by the opponent. Held at the lead's speed with `v_free = v + 2` gives 2.0. The
   same surplus with the profile binding gives 0.
2. The commit window: inside it, admitted; at `d_start < l_trans + v·1.0`, refused (`window`); at
   `d_start > 6·v`, refused.
3. `conflict_station`:
   - crossing lines give the first station below `required`;
   - parallel lines give `s_exit + HOLD_PROBE_M`;
   - the result is invariant across the lap boundary (`wrap_s`).
4. `two_wide_ok`: a 14 m corner passes; a corner 0.1 m below the threshold fails.
5. `conflict_bound`:
   - monotone in `u`;
   - `+inf` when `k_x` lies beyond the horizon;
   - waived at half-car overlap and re-armed only at `ds > Σhl`;
   - a scripted lead braking to `v_ref` at `s_x` leaves ego with a predicted gap of at least `D_PRED_M` from
     `k_x` on;
   - negative: with `v_X` removed, the same script predicts a gap below `D_PRED_M`.
6. `min_predicted_gap` with `k_from = 0` is bitwise equal to the current function on the existing predictive
   tests.

**F. Fixtures (two cars, 360 s, unscripted, seeds as now).**

- **S-03:** `gt_proto_b` pace 1 against `gt_proto_c` pace 0.
  - At least 1 completed pass, of any advantage label.
  - 0 contacts.
  - Heading ≤ 0.15 rad.
- **S-04:** `gt_proto_a` pace 1 against `gt_proto_a` pace 0.
  - At least 1 completed pass labelled `Braking` (`A_cor > A_str` at commit).
  - 0 contacts during any engagement phase. This tightens the original < 15 %.
- **S-07:** every Alongside episode that reaches `s_x` ends in Complete or Abort with 0 contacts.
- **S-09, negative, equal cars:** `gt_proto_a` pace 0.5 against `gt_proto_a` pace 0.5, same abilities.
  - 0 completions.
  - 0 contacts.
  - Commit entries reported.
- **S-10, negative, slower follower:** `gt_proto_a` pace 0 behind `gt_proto_a` pace 1.
  - 0 Attack entries.
  - 0 contacts.
- **Abort safety, all fixtures and all races:**
  - For every Abort, the realised bumper gap to the opponent after `s_x` stays above 0, so there is no contact.
  - There are 0 Avoidance entries by either car of an engagement pair during Attack or Abort.
  - `abort_min_gap_m` is reported.

**R. Races: TASK-4-9 R1, R2 and mixed, 60 min, 24 cars.**

- Criteria 1–4 pass, with criterion 3 the centre-gap predicate. No deadlock.
- **0 contacts during Attack, Alongside, Complete or Abort.**
- Rear-end contacts outside the excluded windows: 0.
- **At least 5 completed passes in each race**, counting Engagement Complete with the checked return released.
- **At least 5 overtakes after the start phase in each race**:
  - an overtake is a `(laps_completed, s)` order swap of two cars on the same lap that persists for 10 s;
  - blue-flag yields, off-track and REJOIN episodes are excluded.
- Reported:
  - commits by label;
  - refusals by reason;
  - alongside entries, completions, aborts;
  - `v_X` binding ticks;
  - contacts by kind;
  - the minimum Pressure bumper gap.

**W. Workspace and long gates.**

- `cargo test --release` green, with behavioural tests unchanged.
- The solo invariant and the no-signal golden are bitwise.
- Hash re-freezes only for runs that contain an Attack entry, with an old → new table.
- The zero-tolerance grid test and the REJOIN-1 fixtures are green.
- B2 v13: at least 10 of 11.

**Stop rule.** This design restarts the two-failure rule.

- Failure 1 of any item allows one Opus amendment, with evidence.
- Failure 2 stops Phase 5 overtaking work in the driver. Opus then reports to the user that the remaining levers
  are outside this scope, for example a DRS effect in the frozen `sim-vehicle` or the pace model. That is a user
  decision, not another design cycle.

## 7. Verification plan (order)

1. P0 measurement (a scratch harness, not committed as a gate).
2. Implement §2 and §3.
3. U tests.
4. `cargo test --release`, with the bitwise checks of §4.6.
5. Commit the fixtures (S-09, S-10 and the updated S-03/S-04/S-07 criteria), then run F.
6. Bounded Opus audit (§8).
7. The races R.
8. B2 v13 and the grid test.
9. Record the results in `phase-5-overtaking-results.md` as "Redesign run 1".

## 8. Effort and review

- **Sonnet effort: high.** The architecture is fixed here. The difficulty is in the implementation: the
  `k_from` refactor must stay bitwise, the arming and waiver must be correct, and the plumbing crosses
  engagement → interaction.
- **Review:** a **mandatory bounded Opus audit** (CLAUDE.md §3: a sim-driver safety-term change and multiple
  subsystem contracts).
  - It runs after U, W-bitwise and F, and before the races.
  - Evidence package: this document; the diff; the U/F results; the bitwise evidence; the `v_X` composition site.
  - Specific questions:
    1. Can `v_X` ever raise a speed or skip a car in path?
    2. Is the waiver hysteresis safe?
    3. Does the two-wide check use limit width, not corridor width?
  - Recheck only for a blocking finding.

**Verdict:** APPROVED for implementation, subject to the P0 gate.

## P0 result (2026-10-29, measurement only)

Each fixture car was run solo for 360 s with the fixture seed (scratch harness, not committed). Laps are listed
after the first crossing.

| Fixture | Lead (variant, pace) | Lead laps [s] | Lead vmax | Attacker (variant, pace) | Attacker laps [s] | Attacker vmax | Attacker faster by |
|---|---|---|---|---|---|---|---|
| S-03 | `gt_proto_c`, 0 | 92.18 / 91.38 / 91.37 | 62.3 m/s | `gt_proto_b`, 1 | 87.02 / 86.68 / 86.68 / 86.72 | 68.8 m/s | 5.31 % |
| S-04 | `gt_proto_a`, 0 | 92.10 / 91.28 / 91.37 | 63.1 m/s | `gt_proto_a`, 1 | 87.28 / 86.93 / 86.93 / 86.92 | 67.7 m/s | 4.99 % |

Both fixtures are well posed (≥ 1.0 %). The attackers are about 4.6 s per lap faster, yet the old machine made 0
passes. This is consistent with §1: the surplus is held behind the lead, not converted.

## Amendment 1 (redesign) (2026-10-29, Opus, after redesign run 1)

**Failure 1 of 2 on the redesign.** The F results are from db72eb5, with the fixtures of 4bd26b0.

- S-09 and S-10 pass. Safety holds:
  - 0 contacts;
  - 0 Avoiding entries in Attack or Abort;
  - `bailout_infeasible` 0.
- S-03 and S-04 have 0 completions.

**Evidence.**

1. **Commits work, but nothing gains on the straight.**
   - Commits start 11–18 m back (bumper), at the tow window `g_des + 5 m` at about 58 m/s.
   - About 6 s later, at `s_x`, the gap is unchanged: closing averages +0.02 / −0.16 m/s over all Attack ticks.
2. **The attacker is not held by anything on the attack line.**
   - Its own free target binds on 76–78 % of Attack ticks.
   - `v_free / v_ref` is about 0.96.
   - So it is accelerating, power-limited, from the speed it was held to.
3. **The advantage is real and large.**
   - P0: the attacker is about 4.6 s per lap faster solo.
   - Solo top speed is 68.8 / 67.7 m/s for the attacker against 62.3 / 63.1 m/s for the lead.
   - That speed is made in corners (pace 0.98 against 0.90 of `v_cap`) and carried down the following straight
     from a higher exit speed.
   - Behind the lead, the attacker is bound through every corner. It exits at the lead's speed, and with one spec
     at full throttle that means equal speed for most of the straight.

**Ruling.** The advantage is realised in corners and at their exits. §2's commit window (1–6 s before the braking
point) only looks at the end of the straight, where no advantage remains. The cause is where the commit happens,
not the gates or `v_X`. The single amendment is the **exit setup**:

1. **Setup** (a sub-state of Pressure; it only lowers speed).
   - **Entry:** opponent latched, `A_cor ≥ A_MIN_MPS`, and ego within `v·T_SETUP_S` of the braking point of the
     next corner C0, with `T_SETUP_S = 4.0`.
   - **Requirement:** the corner after it, C1, passes `two_wide_ok`.
   - **Gap target:** from entry to the exit of C0, the gap law's desired gap is
     `g_setup = g_des + min(SETUP_FRACTION·A_cor·t_C0, G_SETUP_MAX_EXTRA_M)`:
     - `SETUP_FRACTION = 0.8`;
     - `G_SETUP_MAX_EXTRA_M = 20.0`;
     - `t_C0` is `corner_time` of C0, the profile time from the braking point to the exit.
   - The attacker then runs C0 at its own pace and reaches the exit closing, instead of bound.
2. **Exit commit.**
   - The only commit path. The §2.2 window of 1–6 s before the braking point is deleted.
   - Allowed within `T_EXIT_COMMIT_S = 3.0` after C0's exit station, targeting C1.
   - All §2.2 checks stay, except item 3, which becomes `d_start(C1) ≥ l_trans + v·T_COMMIT_MIN_S` with no upper
     bound. `v_X`, `s_x` and the abort rules are unchanged.
   - If nothing is admitted by the end of the window: back to Pressure and start the dwell. Count it as
     `setup_expired`.
3. **No other changes.**
   - `A_MIN_MPS`, `TOW_MARGIN_M`, `v_X`, the abort rules and the waiver are unchanged.
   - `v_G` on the attack line (12 % of ticks) is *not* changed. Before run 2, Sonnet checks read-only whether those
     ticks are within the lateral transition, where the opponent is still in path. A v_G binding with the opponent
     out of path by at least `required` is a defect, reported to Opus, not patched.
4. **Criterion clarification (definition, not a weakening).**
   - The abort-safety "bumper gap" is evaluated only on ticks where the bodies overlap laterally.
   - Run 1's S-04 value of −1.34 m (laterally separated) is re-reported under this definition.

**Sonnet steps (effort high).**

1. Implement items 1 and 2.
2. U tests:
   - the setup gap is applied only with `A_cor ≥ 1`;
   - the setup gap is capped at 20 m;
   - the setup expires after 3 s;
   - an exit commit with no upper bound is admitted;
   - negative: no setup without a two-wide C1.
3. W: green, with solo and no-signal bitwise.
4. Do the item 3 read-only check.

**Run 2 re-runs** the full redesign §6, preregistered and unchanged except items 2 and 4:

- U, W, and F (S-03, S-04, S-07, S-09, S-10, abort safety);
- a bounded Opus audit of the diff;
- R (R1, R2, mixed: at least 5 completions and 5 overtakes per race, 0 attack contacts);
- B2 v13 and the grid test.

A second failure of any item stops the work, and it goes to the user.

## Amendment 2 (redesign, exceptional, user-authorized 2026-10-29)

**Context.** The user authorised this one exceptional amendment after redesign failure 2 (b64ec63). It is the last
one.

**Evidence from run 2.**

- Setups happen: 23 in S-03 and 20 in S-04.
- Most setups expire (15 and 12), and the exit-commit `not_in_tow` refusal fired about 2,600 times.
- There was 1 commit in each fixture, and both aborted.
- There were 0 contacts.

**Cause: Amendment 1 contradicts itself.**

- Item 1 widened the desired gap by up to 20 m until the exit of C0. The attacker therefore regulated *to* that
  gap through C0 instead of closing.
- Item 2 then demanded the unwidened tow window at the exit.
- The setup must create the room *before* C0. Through C0 the attacker must be free to use it.

**Ruling.**

1. **The setup extra ends at C0's braking point.**
   - `g_setup` applies from Setup entry until ego passes the braking point of C0.
   - From there the desired gap is the normal Pressure `g_des`. The attacker closes through C0 under its own pace
     and `v_P`.
   - `SETUP_FRACTION = 0.8`, `G_SETUP_MAX_EXTRA_M = 20.0`, `T_SETUP_S = 4.0` and `T_EXIT_COMMIT_S = 3.0` are
     unchanged.
2. **The exit-commit tow test** within the 3 s window admits either of two cases:
   - (a) `0 < gap ≤ g_des + TOW_MARGIN_M`, as now; or
   - (b) `gap ≤ g_des + e_setup + TOW_MARGIN_M` and `closing_05 ≥ A_MIN_MPS`.
   - `e_setup` is the extra fixed at Setup entry.
   - `closing_05` is the mean of `v − v_opp` over the last `T_CLOSE_TICKS = 30` ticks (0.5 s), which is a
     measurement.
   - All other §2.2 checks and `v_X`, `s_x`, the abort rules, the waiver and the safety layer are unchanged.
3. **Safety of commits from further back.**
   - `v_X` guarantees, from any start gap, that ego can be at least `D_PRED_M` behind the lead from the lead's
     arrival at `s_x` onwards.
   - A larger start gap only makes that easier. Gate G and gate T are unchanged.
   - Commits from up to `g_des + 25 m` back are therefore bail-out-safe by the same argument as §2.3.
   - The evidence must show this (see the preregistration).

**Sonnet steps (effort high).**

1. Implement items 1 and 2.
2. U tests:
   - the extra is applied before C0's braking point and not after it;
   - case (b) is admitted with closing ≥ 1 m/s and refused at 0.9 m/s;
   - case (b) is refused beyond `g_des + e_setup + 5 m`.
3. W: green, with solo and no-signal bitwise.
4. Add read-only reporting for each setup: the gap at C0's braking point, the gap and `closing_05` at C0's exit,
   and the commit outcome.

**Preregistered re-run (run 3).** The full redesign §6, unchanged:

- U, W, F (S-03, S-04, S-07, S-09, S-10, abort safety);
- a bounded Opus audit of the diff;
- R (R1, R2, mixed: at least 5 completions and at least 5 overtakes per race, 0 contacts during attack phases, criteria 1–4);
- B2 v13 (at least 10 of 11) and the grid test.
- **In addition:** `bailout_infeasible` stays 0 in F, and there are 0 Avoiding entries by an engagement pair during
  Attack or Abort in F and R.

**Final stop rule.** Any failure of run 3 is final. Phase 5 overtaking work stops, and Opus returns the result to the
user with the evidence. There are no further amendments.
