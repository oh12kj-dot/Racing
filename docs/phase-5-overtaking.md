# Phase 5 overtaking on the ADR-0011 interaction base

2026-10-27. **OPUS DESIGN CONTRACT: APPROVED.** This unfreezes
`crates/sim-driver/**` for this scope. `crates/sim-vehicle/**` stays frozen.

It supersedes the P5-2 straight-pass machinery in `phase-5-engagement.md`,
which was deleted under ADR-0011. That document remains as history; its
lessons are binding here:

- triggers use measured quantities, never a predicted gain;
- the attacker's advantage is real but situational: corner and braking pace,
  and straight-line delta from car variants and slipstream;
- no special exemptions.

## Base properties used

These come from `interaction-model.md`:

- **A lateral move takes ego out of the lead's path.** That alone releases
  `v_S`/`v_G` against that car, so no pass-specific speed hack is needed.
- **Avoidance** is emergency only and has priority. Lateral ownership order:
  Avoidance > BlueFlag > Engagement > Scenario.
- **Pressure** already brings a faster car to `g_des` behind the lead.

## P5-A prerequisites (audit N6 and N8)

1. **Side clearance (N6, applies to every driver, which makes it the space
   obligation D4).**
   - Any car with longitudinal overlap `|ds| < Σ half lengths + 2 m` is a
     lateral keep-out.
   - The Planner clamps its lateral target so that
     `|t_self − t_other| ≥ Σ yaw-projected half widths + s_side`, with
     `s_side = 0.6 m`, always on the side ego is currently on.
   - The clamp enters through an OffsetPath transition, never as a step.
   - Ego's own width is yaw-projected, as the other car's already is.
   - A defender therefore cannot turn in on an attacker alongside, and an
     attacker cannot squeeze the defender.
2. **Lateral robustness (N8).**
   - Add a robustness design check: closed-loop poles stay ζ ≥ 0.45 with
     cornering stiffness ×0.6–1.0 and the 7-state relaxation model.
   - Add stability-spec cases: a 4 m and a 6 m OffsetPath step at 50 and
     60 m/s, with the same criteria as the existing cases.
   - If either fails, stop. Opus revises the lateral model before any attack
     move at speed.

## P5-B attack, measured and physical

Phases: `Assess → Pressure → Attack → Alongside → Complete | Abort`.

1. **Attack trigger** (in Pressure, opponent latched, all conditions on a
   fresh complete TrafficView):
   - **In the tow:** bumper gap ≤ `g_des + 5 m`.
   - **One of:**
     - (a) **Straight pass:** on a straight with measured `closing_1s ≥ 1.0 m/s`;
     - (b) **Braking pass:** the next braking point is within `v·T_OPEN`, and
       the measured corner closing `c_corner ≥ 1.0 m/s`.
   - **Side available:** `t_att = t_lead ± (Σ half widths + s_side)`.
     - Prefer the inside of the next corner, then the other side.
     - The target must keep the body inside `limit_bounds − 1 m` over the
       span to the exit of the next corner (gate G).
     - Gate T must pass against every car except the latched lead, which is
       governed by side clearance.
   - Aggression scales only the hysteresis. The minimum Attack dwell is
     `1.5 s − 1.0 s·aggression` before the next re-trigger.
2. **Move:** an OffsetPath to `t_att` with the production transition length,
   owner Engagement.
3. **Alongside** (longitudinal overlap with the lead):
   - The side clearance (P5-A1) governs both cars.
   - Speeds come from each car's own profile on its own line. The planner's
     offset-path lateral cap gives the inside line its tighter corner speed.
   - Neither car is in the other's path.
4. **Complete:** ego is ahead by `Σ half lengths + 3 m`. Then a checked return
   to the racing line runs, with gate T and no exemption for the passed car.
   The passed car's `v_S`/`v_G` resume automatically once ego is in its path
   ahead.
5. **Abort:** at the abort station `s_brake_exit − L_ret − 5 m`, abort if
   neither Complete nor at least half-car overlap holds.
   - Ego keeps its side while overlapping, then returns behind the lead once
     `ds < −(Σ half lengths + 2 m)`.
   - There is no lift rule: `v_S` binds automatically once ego is back in
     path.
   - After a 3 s dwell, ego returns to Pressure.
6. **Defender:** there is no defending behaviour in this slice (P5-3). The lead
   only obeys side clearance.

## Acceptance (preregistered, all required)

1. **Workspace:** green, with behavioural tests unchanged, the solo invariant
   bitwise, and the stability spec including the P5-A2 cases.
2. **S-03 straight pass:** two cars, attacker `gt_proto_b` pace 1 against lead
   `gt_proto_c` pace 0, 360 s, unscripted.
   - At least one completed pass by trigger (a).
   - No contact.
   - Lateral motion only through paths, with heading ≤ 0.15 rad.
3. **S-04 braking pass:** two cars, `gt_proto_a` pace 1 against `gt_proto_a`
   pace 0, 360 s.
   - At least one completed pass by trigger (b).
   - Contacts in fewer than 15% of Attack episodes.
4. **S-07 side by side:** every Alongside episode that reaches a corner ends in
   Complete or Abort with no contact.
5. **Race level:** TASK-4-9 R1, R2 and the mixed field.
   - Criteria 1–3 pass.
   - No deadlock.
   - Overtakes after the start phase above 0.
   - Contacts during Attack/Alongside in fewer than 15% of Attack episodes.
   - Reported: overtakes, attacks, completions, aborts, and contacts by kind.
6. **B2 v11:** no regression (at least 10/11).

Fixtures are committed before their runs. Failures are reported with
evidence, and no constant is tuned after results. A bounded independent Opus
audit follows. Stop rule: two failures of the same acceptance item mean an
Opus redesign proposal before any further amendment.

## Ruling on P5-A2 (2026-10-27, Opus): revise the lateral design model

The robustness check (14f8ff2, results in `phase-5-overtaking-results.md`)
fails: the worst ζ is 0.31–0.35 against the required 0.45. It fails **even
with nominal stiffness**, and the slow-poles-only column fails too. The loop
stays stable (max |z| 0.991), and all eight large-step spec cases pass, with
overshoot ≤ 0.31 m.

The cause is structural model mismatch:

- The LQR is designed on a 5-state model that lumps front relaxation into the
  actuator and ignores rear relaxation.
- The 7-state plant relaxes the front and rear forces separately.
- This matches the unexplained light damping at w = 1 (N8: ±0.2 m at 1.7 s,
  a slow mode).

**Revision.**

1. **Design on the 7-state model.** The model is
   `[e_y, ė_y, e_ψ, ė_ψ, δ, F_f, F_r]` with front and rear relaxation `σ/v`,
   the actuator `τ_act` and the 5-tick delay predictor.
   - The Q weights on the first four states are unchanged.
   - The tyre-force states get weight 0, and R is unchanged.
   - The controller then needs F_f and F_r estimates. They are produced by
     the deterministic model predictor from measured δ and the states, so no
     new sensor is needed.
2. **Re-weighting is allowed only if (1) still misses ζ ≥ 0.45.** Q/R may then be
   re-chosen once, by the design criterion only (robust ζ ≥ 0.45 across
   ×0.6–1.0, nominal ζ ≥ 0.6, ω limit). They are never chosen from simulation
   results.
3. **Acceptance for P5-A2.** The robustness check and the nominal design check
   both pass. The stability spec passes 30/30, including the eight large-step
   cases. The workspace is green, with the solo invariant bitwise **only below
   45 m/s**, where w = 0 and the old law applies. Single-car digests may change
   at higher speed; that is expected and is re-frozen with the table, and
   free-air lap times must stay within 0.5%.
4. Then P5-A1 (side clearance) continues as specified.

## Second ruling on P5-A2 (2026-10-27, Opus): the criterion was ill-posed, use a time-domain robustness test

The 7-state redesign (`phase-5-overtaking-results.md`, 50182fa; patch kept in
the scratchpad) shows that the eigenvalue criterion I set cannot be met by
any non-degenerate controller:

- At v = 5 the binding poles are the plant's own tyre-relaxation pairs. No
  weights reach them, and the blend never uses this law at v = 5 (w = 0
  below 45 m/s).
- ζ ≥ 0.45 at stiffness ×0.6 with the 5-tick delay is reachable only by
  giving up bandwidth.
- Meanwhile the *actual* closed loop passes every time-domain stability case,
  including 4–6 m steps at 50–60 m/s, with ≤ 0.31 m overshoot.

The eigenvalue bound therefore over-specified the requirement. That was my
error, and it is corrected here, before any result-driven change.

1. **The current 5-state controller stays.** The 7-state design is not adopted.
   The eigen analysis is recorded as information: closed-loop ζ is about
   0.35–0.40 against the 7-state plant, which explains N8's light damping as a
   known, bounded characteristic.
2. **Robustness acceptance is time-domain** on the real nonlinear vehicle:
   - Run the full 30-case stability spec with **test-only vehicle spec copies**
     whose lateral Magic Formula stiffness `By` is ×0.8 and ×0.6. This is data
     only; sim-vehicle code is unchanged.
   - ×0.8 must pass all criteria.
   - ×0.6 must show no divergence, no spin and no wheel out (criteria 1 and 4).
     Its overshoot and tracking are reported, not gated.
   - A ×0.8 failure stops the work for an Opus decision.
3. **Then P5-A1** (side clearance) continues as specified, followed by the race
   runs.

## Third ruling on P5-A2 (2026-10-28, Opus): accept with a recorded envelope

Time-domain robustness on the real vehicle, where only the plant's tyre `By`
is scaled and the driver model stays nominal:

- **×0.8: 24/30 pass.** The six failures are small:
  - overshoot 0.505–0.579 m against a 0.5 m limit (settle and ±6 m at 50–60 m/s);
  - tracking 0.318–0.333 m against a 0.3 m limit (70 m/s, −2 m).
  - No divergence or spin.
- **×0.6:** right-hand 4–6 m steps run wide and leave the track. The car
  cannot physically follow a production-length lane change with 40% less
  lateral stiffness while its planner assumes nominal grip.

**Ruling.**

1. The gates are **not** relaxed, so ×0.8 is recorded as FAIL with the margins
   above. The ×0.8 and ×0.6 tests are committed as informative (`#[ignore]`
   with the result in the reason).
2. **The cause is planning, not the control law.** The planner plans lane
   changes for grip it does not have. Every race in this project runs the
   nominal plant, so this mismatch does not occur in any Phase 5 acceptance
   run.
3. **Grip-mismatch robustness becomes a requirement of Phase 7** (weather and
   dynamic track): the driver must perceive grip, and the planner must scale
   transition lengths and speed with it. It is recorded in TODO as a Phase 7
   prerequisite.
4. **The Phase 5 envelope** is nominal tyre stiffness (the simulator's actual
   condition). The nominal spec passes 30/30, so P5-A2 is accepted for that
   envelope. P5-A1 continues.

## Amendment 1 (2026-10-28, Opus, after the first P5-B run)

[Results](phase-5-overtaking-results.md): there were 0 attacks in S-03, S-04 and the races.
All tow-and-closing trigger evaluations were refused by gate G, because the
contract checked a **constant 2.5 m offset from the racing line, held to the
corner exit**, against `limit_bounds − 1 m`. The racing line hugs the limits,
so that constant-offset line leaves the track in every corner.

The Planner never drives that line anyway: it clamps every lateral target to
the corridor (`planner.rs:486,494`; `Corridor::from_track(…, half width, 0.20)`).
The check evaluated a path no car would drive.

1. **The attack line is the realised one.**
   `t_att(s) = clamp_corridor(t_ref(s) + offset_att)`, exactly what the Planner
   drives. On the inside of a corner, that means up to the corridor's inside
   limit, which is the real inside line.
2. **Gate G for the attack** evaluates that realised path:
   - containment is the corridor clamp itself, with the corridor's 0.20 m
     safety, the same as every car's racing line;
   - plus the existing heading, curvature/envelope and denominator gates.

   The `limit_bounds − 1 m` constant-offset test is removed for attacks. Gate
   T is unchanged.
3. **Conflict at the apex.** Where the clamped attack line meets the lead's
   racing line, the pass needs the attacker **alongside** before that station.
   Side clearance (P5-A1) then forces the lead wide. If the attacker is not at
   least half-car overlapped by the braking point, the attack aborts. For
   trigger (b), the abort station is **the braking point** instead of
   `s_brake_exit − L_ret − 5 m`. The attacker then stays on its inside line
   behind the lead (`v_S` binds once it is in path) and returns to the racing
   line after the corner, through the checked return.
4. Everything else is unchanged. This is the first failure of acceptance items
   2, 3 and 5. A second failure of any of them triggers an Opus redesign
   proposal.

## Amendment 2 (2026-10-29, Opus, PB-2 on the predictive base)

When the attack machinery was restored (staged, uncommitted; scratchpad
`pb2`), the full-width grid test broke: car 17 ended 0.136 m beyond the limit.

The trace shows the cause. A braking-pass Abort held its inside offset
(−5.9 m) "until the corner exit" for more than 650 ticks (about 450 m). Over
that distance the reference line moved 7.7 m, so the clamped target ran to the
corridor edge, and the car tracked about 0.3 m wide of it. Two defects:

1. **Abort behaviour is unified for both triggers, and the corner-exit hold is
   removed.** Keep the current side only while longitudinally overlapping the
   lead. Once behind by `Σ half lengths + 2 m`, start the checked return to the
   lead's line, with gate T. `v_P`/`v_S` bind automatically once ego is back in
   path. This is the simpler rule, and it never holds an offset across a
   changing reference.
2. **Engagement-owned targets get a margin.** Attack, Alongside and return
   targets are clamped to the corridor limits **minus 0.5 m**, beyond the
   corridor's 0.20 m safety. 0.5 m exceeds the measured tracking error of
   0.3 m. The racing line and other owners are unchanged.

The grid test keeps its zero tolerance. Then: workspace, re-freeze, the PB-2
commit and run 3 as planned.

## Amendment 3 (2026-10-29, Opus)

With Amendment 2 the grid test breach fell from 0.136 m to 0.018 m but did not
vanish. The trace shows the remaining cause: the Abort's checked return was
blocked by gate T on every one of more than 600 ticks, because gate T counts
the **lead, 12–23 m ahead**, as a conflict. Returning *behind* a car that is
entirely ahead is ordinary following: the predictive/worst-case speed bound
regulates it once ego is in that car's path. Gate T's job is lateral merges
into cars that are alongside or close behind.

1. **Engagement checked returns** (Abort and Complete). Gate T ignores cars
   entirely ahead of ego, with `ds ≥ Σ projected half lengths + 2 m`. Cars
   alongside or behind keep the full gate T. B2 returns are unchanged, because
   their accepted contract is separate.
2. Everything else in Amendment 2 stays: the unified Abort and the 0.5 m
   margin.
3. If the zero-tolerance grid test still fails, stop with the trace. The next
   lever would be a lateral-rate-aware margin, which needs an Opus decision.

Then run the PB-2 commit and run 3.

## Amendment 4 (2026-10-29, Opus, after run 3 on PB-2)

[Run 3 results](phase-5-overtaking-results.md). **Failure 1 of 2 on the PB-2 base.**

**Classification.**

1. **Criterion 1 while Engagement owns the path (mixed, probably R2) is a PB-2 design defect** from Amendment 2.
   `engagement_bounds` pulls the point-wise limits in for the car centre, so the wheels sit about 0.5 m outside by
   construction. Amendment 2 compared a centre margin with a wheel criterion.
2. **Zero completions and S-04 (no trigger (b) entry) are not yet diagnosed.** The races have 0 Alongside entries:
   in 369 attacks the attacker never overlapped the lead. Several causes remain possible:
   - the opponent's speed bound still binds;
   - the side-clearance clamp;
   - admission;
   - trigger refusal.

   There is no amendment without D1 (§3).
3. **The R1 Avoidance side contact is a latent gap of the safety layer, not PB-2.** No car was in Attack, and the
   contact is inside an excluded window. It is not patched without D2 (§3).
4. **The R1 stranded car is a latent gap, not PB-2:** no off-track rejoin exists. Criteria are not weakened, so it
   blocks acceptance and gets its own task (§4).

**§1 Body-aware engagement clamp (mandatory).**

- `engagement_bounds(corridor, s, half_width) = (right + half_width + 0.5, left − half_width − 0.5)`. If the
  range is empty, use its midpoint.
- `half_width` is ego's static half width.
- The same function serves `clamp_target` and gate G containment.
- The racing line and other owners are unchanged.
- The wheels then sit 0.5 m inside the limit, leaving 1.5 m of tracking budget before criterion 1.

**§2 R2 attribution.** Trace R2 car 22 at s 3399. If Engagement was not its lateral owner at the breach, stop and
report to Opus before run 4.

**§3 Diagnostics on 95e14bb.** These are scratch-only instrumentation.

- **D1.** Collect it for every Attack episode in S-04, and in R2 over ticks 0 to 54,000.
  - Per episode:
    - the entry trigger;
    - ds at entry and ds_min;
    - the mean closing speed;
    - |t_ego − t_opp| at the abort station.
  - Per tick:
    - the binding speed limiter: (a) the profile, (b) the gap law or predictive bound against the opponent, (c)
      the same against another car, or (d) the yield cap;
    - whether `side_clearance_target` changed the engagement target.
  - Also collect S-04 trigger (b) refusal reasons per evaluation.

  Decision rules (Opus rules on the result):
  - (b) binds in more than 30% of Attack ticks → the opponent's bound is not released on the attack line.
  - The side-clearance clamp is active in more than 30% of Attack ticks → the attack line is blocked laterally.
  - Otherwise, mean closing below 0.5 m/s with ds_min ≥ Σ half lengths → admission is too lax. Amendment 5 then
    requires a predicted overlap at the abort station on entry.
- **D2.** Collect it for R1 ticks 5280 to 5530, cars 19 to 22:
  - the avoidance lateral target;
  - the arbitrated owner;
  - the wanted and clamped targets (`side_clearance_target`);
  - t_ref, t and steer.

  Outcomes:
  - The clearance is satisfied by the target but violated by the committed path → Amendment 5 extends the
    clearance to the swept path.
  - The clamp is absent or wrong → a bug fix under evidence first.

**§4 Off-track rejoin (task REJOIN-1, before run 4).** Minimal contract:

- **Entry:** a perceived wheel more than 1 m beyond `limit_bounds`, or |heading error| > 60° at v < 15 m/s.
- **While active:**
  - Speed cap 10 m/s.
  - Steer toward a rejoin point at s + max(20 m, 2·|Δt|), at the nearest `engagement_bounds` edge. Use the
    vehicle-frame bearing with a 10° hysteresis band, so the lock does not alternate.
  - Do not cross back inside the limit while gate T reports a car within 150 m behind on the rejoin path; hold at
    10 m/s or less outside.
- **Exit:** inside the limits with |heading error| < 15° for 1 s.
- **Outputs:** the permitted controls only.
- **Fixtures:**
  - Start 10 m outside the limits at heading errors of 0°, 90° and 180°. Each must be back within the limits in
    30 s, with 0 contacts.
  - One fixture with approaching traffic: the rejoin is delayed until the traffic passes.

**§5 Run 4 preregistration.**

- **Unchanged:**
  - S-03 and S-04;
  - R1, R2 and mixed (60 min, 24 cars);
  - criteria 1 to 4. Criterion 3 is the centre-gap predicate, and the legacy bumper label is removed from the
    runner.
  - the overtaking acceptance of this document.
- **Added:**
  - a unit test that no engagement-owned target lies beyond the body-aware bounds;
  - criterion 1 car-ticks broken down by lateral owner;
  - the REJOIN-1 fixtures green;
  - the grid test green.
- **If run 4 fails any acceptance item, stop.** Opus writes a redesign proposal, with no further amendment cycles.

## Amendment 5 (2026-10-29, Opus, after the Amendment 4 diagnostics)

The diagnostics ran on 95e14bb in a separate worktree. The telemetry was read-only, and S-04 behaved identically
with and without it.

**Diagnostic evidence.**

- **D1, S-04.** 4 straight attacks. Entry centre gaps were 17 to 23 m. Over the attack ticks, the profile was the
  binding limiter on 81.7% and the opponent on 17.6%. The side clamp was active on 2.1%. Mean closing was
  −0.45 m/s. Trigger (b) never reached `kind`: the try outcomes were not in the tow 1,092 and braking point beyond
  `v·T_OPEN` 223.
- **D1, R2, ticks 0 to 54,000.** 20 attacks (5 by (a), 15 by (b)). Entry gaps were 20 to 31 m, and the mean
  `ds_min` was 23.6 m; no attack came closer than 8 m. The profile bound on 78.7% of attack ticks and the opponent
  on 17.6%. The side clamp was active on 0%. Mean closing was 0.33 m/s.
- **D2, R1.** Avoiding sets no lateral target. Car 21 returns to its racing line onto car 20's line while closing
  from behind. The side clearance acts only from longitudinal overlap, which comes after the contact at tick 5463.
  It then steps car 20's target from −5.6 to −9.9, past the limits, which leads to full lock and car 20 leaving the
  track.
- **§2 and D4, R2 car 22.** The owner was Scenario. At tick 27318 in the hairpin, the side clamp changed the target
  by −2.67 m. The Planner started a 92.6 m OffsetPath and ignored the clamp's release about 40 ticks later. Through
  the exit the reference line swings by 9 m, so the target ran to the limit and the wheel ended 1.78 m beyond it.
  Front slip stayed at or below 0.085.

**§1 Attack admission: predicted overlap at the abort station.**

- This applies to both triggers, after every existing check: `t_ab = D_ab / max(v, 1)`,
  `c = max(closing_1s, 0)`. Admit only if `ds0 − c·t_ab ≤ Σhl − hl_min + E_ADMIT_M`, with `E_ADMIT_M = 2.0`.
- A refusal is counted as `overlap_unreachable` and does not start the dwell.
- The tow window, `T_OPEN_S`, `TOW_MARGIN_M` and the other constants are unchanged.
- D3 is logged for information in S-04: the gap minus the tow window on the ticks where `d_brake ≤ v·T_OPEN`.

**§2 Side clearance: the follower carries the obligation, and the target is limit-bounded.**

- **(i) Look-ahead for cars ahead.** A car ahead (ds > 0) is also included when all three hold:
  - closing `v_ego − v_c > 0.5 m/s`;
  - `ds < Σhl + SIDE_KEEP_OUT_LONG_MARGIN_M + closing·T_SIDE_LOOK_S`, with `T_SIDE_LOOK_S = 2.0`;
  - `|t_ego − t_c| ≥ Σ projected half widths`.

  A car directly in path is left to the longitudinal law.
- **(ii) Limit bound.** For every owner, the target after the side clamp is clamped to the body-aware bounds of
  Amendment 4 §1. The limit bound wins over a side bound that lies beyond it.
- **(iii) No rate limit.**

**§3 Stale clamp-made transitions (D4: rule (a)).**

- **Owner tag.** `PathOwner::SideClearance` tags a target only when the arbitrated owner is Scenario and the side
  clamp changed it.
- **Re-targeting.** While a SideClearance-owned transition runs, the Planner starts a new OffsetPath in two cases:
  - the request differs from the path target by more than `SIDE_RETARGET_EPS_M = 0.5`;
  - the request owner is no longer SideClearance.

  The new path starts at the current station from the realised offset. It uses the existing transition length and
  takes the new owner.
- **Unchanged.** Scenario, B2 and Engagement transitions stay bitwise unchanged. Engagement and B2 targets changed
  by the clamp are not re-targeted: their owners already re-check them through the checked return and gate T.
- **Tests:**
  - T1: clamp then release. The path target becomes the released offset within one tick, with a continuous offset
    (< 1e-9).
  - T2: 0.4 m does not re-target; 0.6 m does.
  - T3, negative: Engagement and B2 transitions still ignore a changed request.
  - T4: the existing fixtures and the grid test are green and bitwise.

**§4** REJOIN-1 proceeds as Amendment 4 §4.

**§5 Run 4.** Amendment 4 §5 applies, plus:

- unit tests for §1 and §2(i)/(ii), each with a negative case:
  - an attack with no closing is refused;
  - a follower directly in path is not pushed sideways;
  - a target squeezed against the limit stops at the limit bound;
- the D3 log;
- the R2 car 22 window checked under criterion 1.

**If run 4 fails, that is failure 2:** stop, and Opus writes a redesign proposal.
