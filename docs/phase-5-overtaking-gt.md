# Phase 5 overtaking, GT style: braking duels and close following

2026-10-29. **OPUS DESIGN CONTRACT: APPROVED.** This is a new design, and the stop-rule count restarts.

- The user chose a GT/endurance style without DRS (2026-10-29, "後者でお願いします").
- It builds on the implemented A+B+R code (b233b22, 8a81a28; contract [phase-5-overtaking-ab.md](phase-5-overtaking-ab.md)).
- `crates/sim-driver/**` is unfrozen for this scope. `crates/sim-vehicle/**` stays frozen.

## 1. Why

The A+B+R run 1 measured the following (Amendment 1 (A+B+R)).

- On a straight both cars are at full power, and the follower sits about 0.28 s back: a 16.7 m bumper gap at
  58 m/s.
- At that gap the wake is weak (`cd_mult` 0.96–0.99) and the closing averages 0.72 m/s.
- The time gap is set *before* the straight. Through the braking zone and the corner, `v_P` against the lead uses
  the ADR-0012 anticipation window (`T_EARLY_S = 1 s`): the follower assumes the lead may start braking up to 1 s
  early.
  - So it backs off into every braking zone (D3: the median gap is 3.9 m beyond the tow window).
  - Its corner-speed advantage is then clamped before the exit.

Real GT passes come from two sources, and this design models both:

1. **Braking duels.** Everyone knows the fixed braking points. The follower closes into the braking zone and
   brakes later on the inside.
2. **Risk-taking close following**, at 0.1–0.2 s, then door to door. The user's requirement that incidents occur
   at a realistic rate (Amendment R, R.1a) is part of this.

## 2. Design

All engagement-pair rules apply only between the attacker and its latched, non-anomalous opponent. Every other
car stays under ADR-0012 and the A+B+R rules, unchanged. The risk appetite is `r` from Amendment R:
`saturate(0.6·risk_tolerance + 0.4·aggression)`.

### G1. Braking-point expectation for the opponent (the braking duel)

**The expected speed of the opponent c**, in `lead_trajectory` for the pair only, replaces
`p_c·min_W v_ref` with the **mirror braking model**:

- `v_c,exp(s) = min(p_c · v_mb(s), v_acc)`.
- `v_mb(s) = min over stations s' in [s, s + H] of sqrt(v_ref(s')² + 2·k_b·a_plan(s')·(s' − s))`:
  - the scan step is 5 m, and `H` is the planner's braking horizon at `v_c`;
  - `a_plan` is the planner's planning deceleration (`deliverable_brake_decel` with κ, skill 1.0), from ego's
    envelope.
- **`k_b = 0.8 + 0.2·r`.**
  - At `r = 0` this assumes the lead is the earliest-braking driver: 0.8 is the planner's floor skill factor.
  - At `r = 1` it assumes the lead brakes at the latest physically planned point.
- That is "the lead brakes where the track says it brakes, at its pace". There is no 1 s early window.

**Anomaly detection for c is unchanged** (ADR-0012 Amendment 1, with its window `W`).

- A lead that brakes earlier than the mirror model expects, but within `W`, is not anomalous.
- Ego re-predicts from the lead's perceived speed every tick. Braking earlier than expected only reduces the
  predicted gap, and ego responds.
- A real anomaly still latches and switches c to the worst-case `v_S`.

**Predicted-gap requirement for the pair:** `d_pair = D_PRED_M·(1 − 0.7·r)`, which runs from 1.0 to 0.3 m (as in
Amendment R).

**Late braking.** In Attack and Alongside on the attack line, the planner's scan deceleration is
`a = min(a_min·(1 + 0.05·r), a_deliv(v, κ))`.

- The R factor is kept.
- It is now capped by the deliverable deceleration at the current speed and curvature, so it never exceeds the
  car's own capability.
- Overshoot and running wide stay possible physically, which is a cause of incidents.

### G2. Risk-scaled pair gap law (replaces the tow-run law)

Behind the opponent the desired gap is `g_pair = D0_M + h_pair·v`, with `h_pair = 0.20 − 0.10·r` (0.20 to 0.10 s).

- It applies in Pressure, Attack, Alongside and Abort, up to the checked return, everywhere on the track.
- At 58 m/s with `r = 1` that is 7.8 m bumper (0.13 s); with `r = 0.5`, 10.7 m.
- The real gap results from `g_pair`, from `v_P` under G1, and from the physics.

**Still guaranteed for the pair:**

- `v_P` with a predicted gap of at least `d_pair ≥ 0.3 m`;
- the anomaly fallback to `v_S`;
- Avoidance with its priority and triggers;
- `v_X` bail-out until Q;
- the room obligation (B2);
- side clearance (scaled by R).

**Guaranteed for every non-pair car:** ADR-0012 unchanged, with full margins, gate T and side clearance.

### G3. Wake reach: deferred

The sim-core wake was calibrated in TASK-4-6: up to 15 % from 5 m, fading to 0 at 40 m. No external source is
cited in this contract, so changing it would be tuning toward results.

- Deferred as **W-CAL**: a review only against a cited external measurement (for example published CFD or
  wind-tunnel data for GT-class cars following one another), under its own contract.
- In this design the tow acts through A1's `k_tow` with the existing wake, unchanged.

### G4. Defect fixes

- **(ii) The gap law never reverts during the lateral move.** The G2 law applies across the whole engagement. There
  is no phase in which the Pressure `h` binds while the lateral transition is still in path.
- **(iii) Scripted-control start for S-11a, S-11b and S-13.**
  - The harness, never driver code, writes throttle, brake and steer to hold lanes up to the release state.
  - Control is then released to the drivers 150 m before the stated station.

### G5. Kept, changed, deleted (relative to A+B+R)

**Kept:**

- A1 (`k_tow`);
- B1 (Q) and B2 (room obligation);
- `v_X`, `s_x` and `two_wide_ok`;
- the abort behaviour and the checked returns;
- the R risk table, except the side items;
- R.1a's gates;
- side clearance, the body-aware clamp, gates G and T;
- REJOIN-1.

**Changed:**

- A3's commit tow condition becomes: on a straight, felt `cd_mult ≤ 0.97`,
  `0 < gap ≤ g_pair + TOW_MARGIN_M` and `M ≥ 1.0`.
- `d_pair` and the late-braking cap, as above.

**Deleted:**

- the tow-run state and its hysteresis;
- `H_TOW_S`, `CD_TOW_ON` and `CD_TOW_OFF`;
- the Pressure `pressure_time_gap` behind the opponent. It stays only for the lapping approach (ADR-0012
  Amendment 2).

## 3. Invariants

- Controls only, with `drs = false`.
- No new RNG. The causes are the existing seeded perception noise and mistakes.
- The fixed step, and track position in `s`.
- **Solo and no-signal bitwise.**
- **Hashes change only where an engagement pair exists** or a wake is felt. They are re-frozen with an old → new
  table. Any other change is a defect.

## 4. Interfaces and files

- **`predictive.rs`:**
  - `lead_trajectory` takes an expectation mode, `Normal | Mirror { k_b }`;
  - `Normal` stays bitwise;
  - `expected_bound` takes the required gap.
- **`interaction.rs`:** selects Mirror and `d_pair` for the pair opponent only.
- **`driver.rs`:** `select_gap_law(…, pair_h: Option<f64>)`, with the tow-run argument removed.
- **`engagement.rs`:**
  - the commit condition (G5);
  - exposing the pair to interaction across all engagement phases.
- **`planner.rs`:** the late-braking cap.
- **Tests:** `phase5_p5b` spec and harness (the scripted start) and the race runner.

## 5. Acceptance (preregistered, committed before any run)

**U. Unit tests**, each with a negative case:

1. Mirror model:
   - `v_mb` equals the reachable-speed curve;
   - `k_b` is 0.8 at `r = 0` and 1.0 at `r = 1`;
   - the `Normal` mode is bitwise.
2. A non-pair car keeps the ADR-0012 expectation (negative).
3. `d_pair` and `h_pair` are correct at `r` = 0, 0.5 and 1.
4. The late-braking cap: `a ≤ a_deliv`.
5. G4 (ii): a commit during the transition keeps `h_pair` (negative: the Pressure `h` never binds).
6. Solo and no-signal bitwise.

**F. Fixtures** (one seed each; rule fixtures 0 contacts):

- **S-09 and S-10:** 0 contacts. S-10 also 0 completions.
- **S-11a** (`r = 0`, scripted start, Q holds at `s_x`): room obligation active, minimum lateral body separation
  ≥ 0.3 m, 0 contacts.
- **S-11b** (nose 0.5 m past the tail): no obligation, abort at `s_x`, 0 contacts.
- **S-12** (`r = 1`): no NaN, 0 major incidents.
- **S-03 and S-04:** at least 1 completion each, 0 major incidents.
- **S-07:** every Alongside episode ends in Complete or Abort, with 0 major incidents.
- **S-13, braking duel (new):**
  - two `gt_proto_a` cars, attacker pace 1 with `r = 0.5`, lead pace 0;
  - scripted start at 55 m/s, with a 6 m bumper gap, released 150 m before the lead's braking point;
  - required:
    - bumper gap at the lead's braking point ≤ 6.0 m;
    - the attacker's braking start at least 3 m later in `s` than the lead's;
    - 0 major incidents.
- **S-13b, negative:**
  - as S-13, but the lead's controls are scripted to brake fully 1 s before its braking point;
  - required: the anomaly is detected within 0.2 s, and there is no contact.

**R. Races R1, R2 and mixed** (60 min, 24 cars):

- Criteria 1–4, with criterion 1 outside incident windows. No deadlock.
- 0 contacts not involving an engagement pair.
- R.1a gates:
  - pooled `p̂ ∈ [0.02, 0.25]`;
  - `λ̂ ∈ [0.33, 8]` per race-hour;
  - major share ≤ 0.25 (or ≤ 1 if `n < 4`);
  - at most 1 stranded car.
  - 95 % intervals are reported as information.
- **At least 8 completions and at least 8 overtakes per race**, with overtakes as defined in §7 of the A+B
  contract.
  - **Basis:** a 60-minute GT sprint with about 24 cars and a pace spread typically sees a few dozen on-track
    passes. 8 is a conservative floor that shows the mechanism works field-wide (about 1 pass per 3 cars per
    hour).
  - **Upper sanity bound:** at most 120 overtakes per race, and no pair swapping more than 3 times within 2 laps
    (no ping-pong).
- Reported: completions by label, Q reached, mirror-pair ticks, the minimum pair bumper gap, incidents by kind.

**W. Workspace and long gates.**

- `cargo test --release` green.
- Re-freeze tables as in §3.
- B2 v13: at least 10 of 11.
- The zero-tolerance grid test.
- The REJOIN-1 fixtures.

## 6. Order, effort, review and stop rule

**Order:**

1. U.
2. W-bitwise.
3. The re-freeze table.
4. F.
5. **Mandatory bounded Opus audit.** Evidence: this contract, the diff, U/F, and the G1/G2 composition sites.
   Questions:
   1. Can Mirror or `d_pair` reach a non-pair car?
   2. Does the anomaly fallback still bind against the pair?
   3. Is the late-braking cap respected?
6. R.
7. B2 v13, grid and REJOIN.

**Sonnet effort:** high.

**Stop rule (restarts):** failure 1 allows one Opus amendment, with evidence. Failure 2 returns to the user.

## Amendment 1 (GT) (2026-10-29, Opus, after GT run 1)

**Failure 1 of 2.** The risk gates pass: `p` = 3/56 = 0.054, `λ` = 1.0 per hour, all incidents minor, 0 stranded
cars, 0 non-pair contacts.

**(1) Why the commits do not convert.**

- G1 works: there are about 270k mirror-pair ticks per race, and the minimum pair bumper gap is 3.2 m. The follower
  now closes up *into* the braking zone.
- But the A3 commit window forbids exactly that position:
  - the commit must be on a straight, not in a braking zone, with `d_start ≥ l_trans + v·1 s`;
  - so every commit is taken early on the straight, at 11–19 m centre gap;
  - the attacker then leaves the tow at equal pace and aborts at the same gap.
- The braking duel is never entered as an attack. The cause is the window, nothing else.

**Ruling: one change, the dive window.**

- A second commit interval is added: `s ∈ [s_brake − v·T_DIVE_PRE_S, s_brake + DIVE_FRAC·L_brake]`, where:
  - `T_DIVE_PRE_S = 1.0`;
  - `DIVE_FRAC = 0.3`;
  - `L_brake` is the length of the profile's decreasing run of C.
- In this interval:
  - the conditions "on a straight", "felt `cd_mult ≤ 0.97`", "not in a braking zone" and
    `d_start ≥ l_trans + v·1 s` do not apply;
  - they are replaced by the **fit**: `l_trans + 10 m ≤ distance to s_x`;
  - the remaining checks are unchanged: `0 < gap ≤ g_pair + TOW_MARGIN_M`,
    `M = max(closing_05, A_str, A_cor) ≥ 1.0`, side, gate G (including the envelope under braking), gate T,
    `two_wide_ok` and bail-out feasibility.
- A3's straight interval is unchanged.
- The label `Braking` marks a dive-window commit.
- Everything else is unchanged: G1, G2, `v_X`, Q, the room obligation, and the abort at `s_x`.

**(2) Criteria 2 and 3 for engagement pairs.**

- **Ruled:** contacts and close gaps *within an engagement pair* are judged under the R incident bands (R.1a), not
  under criteria 2 and 3.
  - This includes a rear-end nudge while pair-following.
  - It follows from the user's realistic-risk requirement: a hairpin nudge between duelling cars is normal in GT.
- Criteria 2 and 3 stay unchanged for every non-pair combination, together with the 0 non-pair contacts item.
- Pair centre-gap < 6 m episodes are reported.
- Every pair contact counts as an incident and is classified minor or major as before.

**(3) Harness for S-11a, S-11b, S-13 and S-13b.**

- **Paced lap.** For lap 1 the harness alone commands both cars:
  - a speed PI to `v_pace = 0.85·min(v_ref)`, lane PD to the target `t`, and a gap PI to the target `ds`;
  - the drivers run and perceive, but their outputs are discarded.
- **Release** on lap 2, at the preregistered station: 150 m before the braking point.
- **Preconditions at release:**
  - `|ds − target| ≤ 0.5 m`;
  - `|Δv| ≤ 0.5 m/s`;
  - `|t − target| ≤ 0.3 m`;
  - for S-13 and S-13b, the attacker's engagement phase is Pressure.
- **If a precondition fails**, the fixture is INVALID: fix the harness and re-run. It does not count as a pass or a
  failure.
- S-11a and S-11b test the room obligation (B2, every driver) and contacts only.

**Sonnet steps (effort high).**

1. Implement the dive window.
2. Implement the paced-lap harness.
3. Change the criteria 2/3 classification in the runner.
4. U tests:
   - dive-window admission at `s_brake − 0.5·v`;
   - refusal when the fit fails;
   - the straight-interval commit is unchanged (bitwise on S-09 and S-10);
   - a harness precondition test.
5. W: green, with solo and no-signal bitwise.

**Run 2 re-runs** the full §5 (U, W, F, the bounded audit, R, B2 v13, grid, REJOIN). The pass targets are
unchanged: at least 8 completions and at least 8 overtakes per race. **A further failure returns to the user.**
