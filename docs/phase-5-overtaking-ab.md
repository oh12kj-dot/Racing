# Phase 5 overtaking A+B: slipstream in the driver, and a defender's room obligation

2026-10-29. **OPUS DESIGN CONTRACT: APPROVED.** This is a new design. The user decided it on 2026-10-29
("A＋Bで進めて") after the final failure of the committed-pass redesign
([redesign](phase-5-overtaking-redesign.md), redesign run 3 in [results](phase-5-overtaking-results.md)).

Scope: `crates/sim-driver/**` stays unfrozen for this scope. `crates/sim-vehicle/**` stays frozen.

## 1. Why A and B address the root causes

| Evidence (redesign runs 1–3) | Cause | Lever |
|---|---|---|
| Commits at bumper 11–18 m, which is `g_des = 2 + h·v` at about 58 m/s. Closing on the attack line 0–0.6 m/s. Gap at `s_x` unchanged. | **(i)** At speed the Pressure gap law holds the follower at `g_des`. In the tow (about 0.87 Cd at 13.6 m) the follower would close, but `v_G` turns the wake into held surplus. **(ii)** The free target `pace·v_cap` comes from the neutral-drag profile, so even a free follower cannot use the higher power-limited speed the tow gives. | **A** |
| 40k `not_in_tow` refusals per race. Setups catch up in the corner and are bound again at the exit (`closing_05` < 0 in 17 of 18). | The advantage made in corners is re-bound at the exit. The only straight-line source the physics offers, the tow, is unused, so nothing can rebuild closing. | **A** |
| 0 Alongside in the races. Every commit is aborted at `s_x`, which requires a half-car overlap. | **(iii)** A real dive that reaches the turn-in with a partial overlap must abort, because nothing obliges the lead to leave the inside. Side clearance only protects the *current* separation, not the attack line through the corner. | **B** |

**What is real.**

- The wake is physics in `sim-core/src/wake.rs`:
  - up to 15 % less Cd from 5 m, fading to 0 at 40 m;
  - half-width `1.2 + 0.05·gap` m.
- The driver already *feels* the wake applied to its own car: `DriverObservation::own_aero_wake`, the `AeroWake`
  passed to ego on the previous physics tick.
  - TASK-4-6b set the precedent: the braking capability reads it.
  - It is ego's own car state, like felt drag, not knowledge of other cars. A uses only this, and no ground truth
    about the lead.

## 2. Design A: tow-aware free speed and a tow run

### A1. Tow-aware power limit (planner)

- Let `m = obs.own_aero_wake.cd_mult` (felt, previous tick) and `k_tow = clamp(m^(−1/3), 1.0, K_TOW_MAX)`, with
  `K_TOW_MAX = 1.06`.
- The exponent comes from the power-limited terminal speed, which scales as `Cd^(−1/3)`.
- **Where:** only at stations where the reference is power-limited:
  - `|κ_ref(s)| < KAPPA_STRAIGHT`;
  - the profile is non-decreasing at `s`;
  - ego is not in a braking zone.
- **What:** in the planner's free target, `v_cap` and `v_pace` are multiplied by `k_tow`. The T-AI-04 clamp
  becomes `clamp(v_target, 0, k_tow·v_cap)`.
  - Opus approves this change to T-AI-04: the profile assumes neutral drag, and in a felt wake the physical power
    limit is higher by exactly this ratio.
  - `v_horizon` (braking reach), the corner margin and the offset-path lateral cap are unchanged. Braking from the
    higher speed is covered by the existing reachable-speed bound, and the controller's brake cap already reads
    the wake.
- **Bitwise guard:** when `m == 1.0` exactly, nothing runs.
  - Solo cars, and cars with no car within 40 m ahead in the wake, see `cd_mult = 1.0` exactly (`wake.rs` returns
    `1 − 0.15·0`).
  - So the solo invariant and the no-signal golden stay bitwise.

### A2. Tow run (Pressure gap law)

- **When it applies:** in Pressure, behind the latched opponent, and only on straights, defined as for A1 at ego's
  station.
- **Entry:** felt `cd_mult ≤ CD_TOW_ON = 0.97`.
- **Exit:** `cd_mult ≥ CD_TOW_OFF = 0.99`, the braking point of the next corner, or leaving the straight.
- **Effect:** the gap law uses `h = H_TOW_S = 0.05 s` and `extra = 0`, in place of `pressure_time_gap`.
  - That gives `g_tow = 2 + 0.05·v`: 4.9 m bumper at 58 m/s, about 9.5 m centre to centre.
  - Criterion 3 (centre gap < 6 m for more than 1 s) therefore keeps a margin.
- Safety stays `v_P`/`v_S`, unchanged.

### A3. Commit from the tow (replaces Setup and the exit commit)

**Measured drive** `M = max(closing_05, A_str)`:

- `closing_05` is the mean of `v − v_opp` over 30 ticks.
- `A_str` is the held surplus of the redesign's §2.1, now meaningful because `v_free` includes `k_tow`.

**Commit** when all of these hold:

1. **Tow run, close and with drive:**
   - the tow run is active;
   - `0 < gap ≤ g_tow + TOW_MARGIN_M`, with `TOW_MARGIN_M = 5`;
   - `M ≥ A_MIN_MPS = 1.0`.
2. **Window:** `d_start(C) ≥ l_trans + v·T_COMMIT_MIN_S` (1.0 s), with no upper bound.
3. **The existing checks of redesign §2.2, unchanged:** side, the clamped attack line, gate G, gate T, `s_x`,
   `two_wide_ok` and bail-out feasibility.

`AttackKind` labels the drive: `Straight` if `closing_05 ≥ A_str`, otherwise `Braking`. The label is used for
reporting only.

## 3. Design B: qualifying overlap and the room obligation

### B1. Qualifying overlap `Q` (attacker side)

- `Q` holds when:
  - `ds ≤ Σhl − Q_OVERLAP_M`, with `Q_OVERLAP_M = 1.0` (the attacker's nose at least 1 m past the lead's tail,
    about the front axle);
  - and `|t_ego − t_opp| ≥ Σ projected half widths`.
- **Before `s_x`:** Q waives `v_X`, replacing the half-car waiver.
- **At `s_x`:** the attack aborts unless Q or Complete holds, replacing the half-car test.
- **Re-arm:** `v_X` re-arms when `ds > Σhl`, as before.

### B2. Room obligation (every driver, a racing rule like D4)

**Trigger.** A car X perceived by ego (the defender) behind or alongside with:

- `−ds_X ≤ Σhl − Q_OVERLAP_M`;
- lateral separation of at least `Σ projected half widths`;
- on side `σ` (sign of `t_X − t_ego`);
- and ego not yet past the exit of its next corner C plus `HOLD_PROBE_M`.

**Obligation.**

- X's line is taken as its current offset held: `q_X = t_X − t_ref(s_X)`. This is the same construction as the
  attack line.
- Ego's lateral target offset `q_ego` must satisfy `σ·(q_X − q_ego) ≥ required`, with
  `required = Σ projected half widths + SIDE_CLEARANCE_M`.
- It is applied in `side_clearance_target` as one more bound, before the body-aware limit bound.
  - The limit bound still wins (Amendment 5 §2(ii)).
  - The commit's `two_wide_ok` makes that conflict geometrically absent for attacked corners.
- **Ownership:** when the arbitrated owner is Scenario, the bound target is owned by `SideClearance`, and the
  Amendment 5 §3 re-targeting applies.
- **Speed:** the defender's speed is its own profile on its own, wider line (the offset-path lateral cap applies).
  There is no brake rule, no blocking and no move toward X (defending stays P5-3).

**Release.** The obligation ends when:

- X falls back to `−ds_X > Σhl + SIDE_KEEP_OUT_LONG_MARGIN_M`; or
- ego passes `s_exit(C) + HOLD_PROBE_M`; or
- X is ahead by `Σhl + COMPLETE_MARGIN_M`.

**Determinism and noise.** The obligation uses perceived quantities only, which already carry noise and latency.
Avoidance keeps its priority over everything.

## 4. Kept and deleted

**Kept from the committed-pass redesign:**

- `conflict_station` / `s_x`;
- `two_wide_ok`;
- `v_X` (`conflict_bound`, `k_from`), with its arming and anomaly rules;
- the abort behaviour, the checked returns, the dwells and the counters;
- `COMPLETE_MARGIN_M` and `ABORT_RETURN_MARGIN_M`;
- side clearance (Amendment 5 §2/§3) and the body-aware clamp;
- gate G and gate T;
- ADR-0012 and REJOIN-1.

**Deleted:**

- the Setup sub-state;
- `setup_extra` (the parameter of `select_gap_law` goes);
- `SETUP_FRACTION`, `G_SETUP_MAX_EXTRA_M`, `T_SETUP_S` and `T_EXIT_COMMIT_S`;
- the exit-commit window and the `(b)` widened tow test of Amendment 2;
- `A_cor` as a trigger (`c_corner` is deleted unless reporting needs it);
- the half-car waiver and the half-car abort test, both replaced by Q.

## 5. Invariants

- **Controls only.** `drs` stays `false`. The design writes no state and generates no lap time or result
  randomly.
- **Safety bounds.** `v_P`, `v_S`, `v_X` and Avoidance are unchanged. A2 changes only the soft `v_G`, and only for
  the Pressure opponent.
- **Body-aware limits** win over side bounds.
- **Determinism.** There is no RNG. The felt wake is deterministic per tick.
- **Solo and no-signal bitwise** (the A1 guard).
- **Multi-car hashes** change wherever a wake is felt or Q/B2 acts. They are re-frozen with an old → new table. A
  change in a run in which no car ever felt `cd_mult < 1` is a defect.
- **Ordering** stays `(laps_completed, s)`.

## 6. Interfaces and files

- **`planner.rs`:** A1, which takes `own_aero_wake` through the existing observation path.
- **`driver.rs`:**
  - `select_gap_law(model, pressure, lead, lapped, tow_run: bool)`, replacing `setup_extra`;
  - the tow-run state (entry/exit hysteresis).
- **`engagement.rs`:**
  - A3 in `try_attack`;
  - Q in `attack_step` and the `v_X` waiver;
  - delete Setup;
  - add the counters `tow_run_ticks`, `q_reached`, `room_obligation_ticks` and `room_conflicts` (the limit bound
    overriding room).
- **`interaction.rs`:** B2 in `side_clearance_target`, with a pure helper `room_bound` that is unit-tested.
- **`attack.rs`:** unchanged, apart from the deletions.
- **Tests:**
  - `crates/sim-core/tests/phase5_p5b/spec.rs` and the fixtures;
  - the race runner, which reports every counter in the field sums.

## 7. Acceptance (preregistered, all required, committed before any run)

**U. Unit tests**, each with a negative case:

1. `k_tow`:
   - `m = 0.85` gives 1.0557;
   - `m = 1.0` gives the bitwise original path;
   - in a corner or braking zone it is not applied.
2. Tow run: entry at 0.97, held at 0.98, exit at 0.99, and exit at the braking point.
3. A3:
   - admitted with `M = 1.0`;
   - refused with `M = 0.9`;
   - refused beyond `g_tow + 5`.
4. Q:
   - `ds = Σhl − 1.0` qualifies; `Σhl − 0.9` does not;
   - an abort at `s_x` without Q; continuing with Q.
5. `room_bound`:
   - with X qualified on the left, the defender's target is pushed to `q_X − required`;
   - X 0.1 m short of Q leaves no bound;
   - release on falling back;
   - the limit bound wins and counts `room_conflicts`.
6. The solo invariant and the no-signal golden bitwise.

**F. Fixtures** (360 s, the seeds as now, unscripted unless stated):

- **S-03:** at least 1 completion, 0 contacts, heading ≤ 0.15.
- **S-04:** at least 1 completion, 0 contacts.
- **S-07:** every Alongside episode reaching `s_x` ends in Complete or Abort with 0 contacts.
- **S-09, equal cars:**
  - 0 contacts;
  - at most 2 completions (a tow pass between equal cars is legitimate);
  - no re-pass by the same pair within 30 s.
- **S-10, slower follower:** 0 completions, 0 contacts.
- **S-11a, defender room** (new; spawned state only, no control override):
  - two `gt_proto_a` cars, pace 0.5 each;
  - the attacker is spawned on the inside of the next corner, 150 m before its braking point, at equal speed,
    with its nose 1.5 m past the lead's tail;
  - required: Q holds at `s_x`; the room obligation is active; the minimum lateral body separation through the
    corner is at least 0.3 m; 0 contacts; 0 Avoiding entries.
- **S-11b, negative:** as S-11a with the nose 0.5 m past the tail.
  - Required: no room obligation; `v_X` armed; an abort at `s_x`; 0 contacts.
- **Abort safety (all F):**
  - `bailout_infeasible = 0`;
  - 0 Avoiding entries by an engagement pair during Attack or Abort;
  - `abort_min_gap_m` measured on body-overlap ticks only.

**R. Races R1, R2 and mixed** (60 min, 24 cars):

- Criteria 1–4 pass, with criterion 3 the centre-gap predicate. No deadlock.
- 0 contacts during Attack, Alongside, Complete or Abort. Rear-end contacts outside the excluded windows: 0.
- **At least 5 completions and at least 5 overtakes per race.**
  - An overtake is a `(laps, s)` order swap on the same lap that persists for 10 s.
  - Blue-flag, off-track and REJOIN episodes are excluded.
- Reported:
  - the minimum Pressure bumper gap;
  - tow-run ticks;
  - commits by label;
  - Q reached;
  - room-obligation ticks and conflicts;
  - all refusal reasons.

**W. Workspace and long gates.**

- `cargo test --release` green, with behavioural tests unchanged.
- Re-freeze tables as in §5.
- B2 v13: at least 10 of 11.
- The zero-tolerance grid test.
- The REJOIN-1 fixtures.

## 8. Verification order, effort and review

1. U.
2. W-bitwise (solo, no-signal).
3. The re-freeze table.
4. F.
5. **Mandatory bounded Opus audit.** Evidence: this contract, the diff, the U/F results, and the A1 and B2
   composition sites. Questions:
   1. Can A1 raise a speed outside the power-limited stations?
   2. Can the room bound ever push a target beyond the limit bound?
   3. Is the Q waiver of `v_X` safe under perception noise?
6. R.
7. B2 v13, grid and REJOIN.

**Sonnet effort: high.**

**Stop rule.**

- Failure 1 of any item allows one Opus amendment, with evidence.
- Failure 2 returns to the user. There are no further design cycles without the user.

## Amendment R (realistic risk and incidents, user requirement 2026-10-29)

**OPUS DESIGN DECISION.** The user requires racing with some risk: incidents should occur, but not too many
("accidents can happen … completely zero is strange … too many would also be strange"). This replaces every "0
contacts in attack phases" requirement of this contract. §2 and §3 are unchanged in structure. R adds one risk
parameter that scales margins inside an engagement pair only.

### R1. Risk appetite (causes only; no random results)

**Definition.**

- `r = saturate(0.6·risk_tolerance + 0.4·aggression)`, from `DriverModel`. It is fixed per driver.
- There is no new RNG.
- Uncertainty comes only from the existing per-driver seeded causes:
  - perception noise (`spatial_awareness`): the opponent's `ds`, `t`, speed and `t_dot`;
  - mistake biases (`error_rate`): steering and brake.
- `r` applies only between an **engagement pair**: the attacker and its latched opponent, or a defender and a
  car that triggers its room obligation (B2).
- Every other car keeps the full margins.

**Constants.** Every value goes from the unchanged base at `r = 0` to the smallest risk margin at `r = 1`.

| Margin | Formula with `r` | At `r = 0` | At `r = 1` |
|---|---|---|---|
| Side clearance between the pair | `SIDE_CLEARANCE_M·(1 − 0.5·r)` | 0.6 m | 0.3 m |
| Defender room `required` (B2): it may squeeze | `Σhw + max(0.1, 0.6 − 0.5·r_def)` | Σhw + 0.6 m | Σhw + 0.1 m |
| Attacker's own Q threshold (`Q_OVERLAP_M`); the defender keeps its own 1.0 | `1.0 − 0.6·r_att` | 1.0 m | 0.4 m |
| `v_X` margin, in place of `D_PRED_M` in `conflict_bound` | `1.0·(1 − 0.7·r_att)` | 1.0 m | 0.3 m |
| `two_wide_ok` extra | `1.4·(1 − 0.5·r_att)` | 1.4 m | 0.7 m |
| Late braking: the planner's braking decel on the attack line, in Attack and Alongside only | `× (1 + 0.05·r_att)` | × 1.00 | × 1.05 |

**Notes on the table.**

- The two Q thresholds can disagree (the attacker's is lower), and that mismatch is the dive misjudgement.
- The late-braking factor is applied to the conservative planning decel `a_min`, never to `v_cap`. It can run
  the car wide physically.
- The body-aware limit margin (0.5 m) is unchanged.

**What remains guaranteed for every car, whatever `r`:**

- `v_P`, `v_S` and `D_PRED_M` against in-path traffic;
- the predictive following of non-paired cars;
- Avoidance, with its priority and triggers;
- gate T against third cars;
- side clearance to non-paired cars;
- REJOIN-1;
- controls-only output, determinism, and solo and no-signal runs bitwise. `r` acts only while an engagement
  pair exists.

### R2. What happens on contact today

- `sim-core/src/contact.rs` applies a penalty spring-damper force on OBB overlap:
  - spring `3.0e5 N/m`;
  - critical damping on the closing speed;
  - the wrench enters `sim-vehicle` as an external force.
- Spins, run-offs and lost places therefore emerge physically, and REJOIN-1 handles a car that goes off track.
- There is no damage model and no retirement.
- **Ruling:** that is adequate for this scope.
  - Damage would need either a change to frozen vehicle parameters, or a new sim-core/race-classification
    contract.
  - It is out of scope and recorded as future work (R-DMG).
  - A car that has not rejoined within 60 s counts as **stranded**: the stand-in for a retirement in reporting.

### R3. Incident bands (they replace the zero-contact requirements)

**Definitions.**

- **Incident:** one contact run between the same pair, with runs merged if less than 1.0 s apart.
- **Major:**
  - within 5 s after the incident, either car has |heading error| > 60°; or
  - a wheel goes more than 1 m beyond the limits; or
  - a car is stranded.
- **Minor:** every other incident.

**Per 60-minute race, 24 cars (R1, R2, mixed).**

- Engagement-pair incidents, summed over the three races: in **[2, 24]**. Each race has at most **8**.
- The per-attack contact rate (episodes with an incident divided by attack episodes, over the three races): in
  **[2 %, 25 %]**.
- Major incidents: at most **2 per race**. Stranded cars: at most **1 per race**.
- At least **75 %** of incidents are minor.
- Contacts that involve no engagement pair, outside the excluded windows (following, rear-end): **0**.
- No deadlock.
- Criterion 1 integrity holds outside **incident windows**. An incident window runs from the incident to REJOIN
  exit plus 5 s, or to 10 s after the incident if there is no REJOIN.
- Criteria 2–4 are unchanged.

**Real-racing reasoning.**

- A 60-minute GT sprint with about 24 cars typically has a handful of contacts:
  - mostly door-banging and nudges at the dive points;
  - one or two spins;
  - occasionally a retirement.
- Contact in about one attack in ten is normal. Zero contacts in about 30 attacks looks staged. More than one in
  four looks like a demolition derby.
- Following accidents with no pass in progress are rare enough in that setting to require 0.

### R4. Composition with the A+B acceptance (§7)

**Still 0 contacts:**

- S-09 and S-10 (negatives);
- S-11b (no qualifying overlap; `v_X` armed);
- **S-11a with both cars at `r = 0`** (`risk_tolerance = aggression = 0`). This is the rule test.

**Bounded rate:**

- S-03, S-04 and S-07: incidents in fewer than 25 % of attack episodes, with 0 major incidents. S-07 still
  requires every Alongside episode to end in Complete or Abort.
- **New S-12, high risk:** S-11a's geometry with both cars at `r = 1`.
  - Contact is allowed.
  - Required: no NaN, 0 major incidents, and both cars finish the corner within the limits, or rejoin.

**Unit tests (added to §7 U).**

1. `r` and each scaled margin are correct at `r` = 0, 0.5 and 1.
2. Non-paired cars keep the full margins: negative.
3. With no engagement pair, the result is bitwise.

**Order and stop rule.**

1. Sonnet completes A+B as committed: U and W, with `r` absent.
2. Sonnet implements R: its U tests, then W.
3. **One** preregistered combined run:
   - the F fixtures;
   - the bounded Opus audit, which adds the question "can `r` reduce any margin to a non-paired car?";
   - the races;
   - B2 v13, the grid test and REJOIN-1.
- The races must meet both §7's targets (at least 5 completions and at least 5 overtakes per race) and the R3
  bands.
- **Stop rule:** failure 1 allows one Opus amendment. Failure 2 returns to the user.
- **Sonnet effort:** high.

### Amendment R.1 (probabilistic acceptance, user 2026-10-29)

The count bands of §R3 and the contact items of §R4 are superseded. Incidents have stochastic *causes*: the
per-driver seeded perception noise and mistakes. Each seed is deterministic, so a race is one sample. Acceptance
is therefore a statement about rates, estimated over preregistered seeds. The R1 risk model and its constants are
unchanged.

**Sample.**

- 6 seeds × 3 configurations (R1, R2, mixed) = **18 races**, 60 min and 24 cars each, 18 race-hours in all.
- That is about 2 h of wall time, in 6 parallel batches of 3.
- Seeds: `seed_k = base_cfg XOR (k · 0x9E37_79B9_7F4A_7C15)` for `k = 0..5`.
  - `base_cfg` is the configuration's current seed, so `k = 0` is today's race.
- The seed list is committed with the fixtures, before any run.

**Estimands, targets and decision rules** (pooled over the 18 races, all with 95 % intervals).

| Estimand | Point estimate | Target band | Interval rule |
|---|---|---|---|
| `p`: per-attack contact probability (attack episodes with ≥ 1 pair incident ÷ attack episodes) | `p̂` | `p̂ ∈ [0.03, 0.20]` | Clopper–Pearson CI ⊂ [0.01, 0.35] |
| `λ`: pair incidents per race-hour | `λ̂ = n/18` | `λ̂ ∈ [0.5, 6.0]` | Garwood CI ⊂ [0.2, 10.0] |
| `q`: share of major incidents | `q̂` | `q̂ ≤ 0.25` | CP upper bound ≤ 0.50 (applied when `n ≥ 4`) |
| `μ_s`: stranded cars per race-hour | `μ̂_s` | `μ̂_s ≤ 0.20` | Garwood upper bound ≤ 0.60 |

**Dispersion check.** Incidents must come from the process, not from one pathological race.

- With `n ≥ 6`, no single race holds more than 50 % of the incidents.
- The variance-to-mean ratio of the per-race counts is at most 3.0.

**Passes.**

- The mean number of completions per race is at least 5, and so is the mean number of overtakes.
- No race has 0 completions.

**Real-racing reasoning.**

- In GT sprint racing, wheel-to-wheel attacks touch perhaps one time in ten. Below about 3 % reads as staged, and
  above about 20 % as reckless.
- A handful of contacts per race-hour is normal. Below 0.5 means hardly anyone races. Above 6 is a demolition
  derby.
- Most contacts are minor. Major incidents are a minority, and retirements (here: stranded cars) are rare.
- The wide outer bounds of the interval rules reflect that 18 race-hours resolve these rates only to within a
  factor of about 2.

**Deterministic items** (every race, every seed):

- criteria 2–4;
- criterion 1 outside incident windows;
- no deadlock;
- no NaN;
- **0 contacts that involve no engagement pair** (outside the excluded windows).

**Fixtures.** Each fixture runs 3 seeds: the current seed and `k = 1, 2` derived as above.

- **Rule fixtures, 0 contacts on every seed:** S-09, S-10, S-11a (`r = 0`) and S-11b.
- **S-03 and S-04:** at least 1 completion on at least 2 of 3 seeds, and 0 major incidents. The incident rate is
  reported, not gated.
- **S-07:** every Alongside episode ends in Complete or Abort, with 0 major incidents.
- **S-12:** on every seed, no NaN and 0 major incidents. Contact is allowed.

**Unchanged:**

- the order of §R4 (A+B, then R, then one combined preregistered run);
- the bounded audit;
- B2 v13, the grid test and REJOIN-1, each deterministic on its own seed;
- the **stop rule**: failure 1 allows one Opus amendment, failure 2 returns to the user.

#### Amendment R.1a (lightweight verification for this run, user 2026-10-29)

This supersedes R.1's sample, its interval rules and its multi-seed fixtures **for this run**. The estimands are
unchanged.

**Sample.** The 3 preregistered races (R1, R2 and mixed, today's seeds, 3 race-hours) plus the fixtures, each on
its single preregistered seed.

**Gates (point estimates, pooled over the 3 races):**

- **Per-attack contact probability:** `p̂ ∈ [0.02, 0.25]`.
- **Pair incidents:** `λ̂ ∈ [0.33, 8.0]` per race-hour.
  - That is at least 1 incident over the 3 races, and at most 8 per race.
- **Major incidents:** `q̂ ≤ 0.25`, judged when `n ≥ 4`. Otherwise at most 1 major incident in total.
- **Stranded cars:** at most 1 over the 3 races.
- **Passes:** at least 5 completions and at least 5 overtakes per race (§7 unchanged).

**Information only, not a gate.** Report:

- the 95 % Clopper–Pearson interval for `p`;
- the 95 % Garwood intervals for `λ` and the stranded rate;
- the per-race counts.

**Deterministic items, unchanged:**

- criteria 2–4;
- criterion 1 outside incident windows;
- no deadlock and no NaN;
- 0 contacts that involve no engagement pair;
- S-09, S-10, S-11a (`r = 0`) and S-11b: 0 contacts;
- S-03 and S-04: at least 1 completion and 0 major incidents;
- S-07 and S-12 as in R.1, on one seed.

**Deferred future work.** The full multi-seed statistical verification of R.1 (18 races, interval-based gates and
the dispersion check) is recorded as R-STAT.

**Stop rule, unchanged.** Failure 1 allows one Opus amendment. Failure 2 returns to the user.

## Amendment 1 (A+B+R) (2026-10-29, Opus): ruling that no in-scope amendment can plausibly pass, returned to the user

Failure 1 is A+B+R combined run 1 (84cafdb). I am not spending the one allowed amendment on a run that the
evidence says will fail its race gates.

**Physics budget.**

- **Tow-run ticks** (S-03):
  - power-limited at full throttle on 79 % of ticks, with the free target 4–5 m/s above the actual speed;
  - mean bumper gap 16.7 m;
  - `cd_mult` 0.96–0.99;
  - mean closing 0.72 m/s.
- **What a pass needs.** From that gap, the overlap needs about 19 m to be gained (gap + `hl`) between leaving the
  tow and `s_x`.
- **What is available:**
  - closing of 0.72 m/s over a 10 s straight gives about 7 m;
  - the R1 late-braking factor (×1.05) gives about 2–5 m;
  - the total falls short by about 2×, before the tow is lost on pulling out.
- **Why the gap is about 0.3 s.** The faster car's corner advantage is re-bound by `v_P` before the exit. Both cars
  then accelerate power-limited, so the *time* gap is kept and the *distance* gap grows with speed: about 0.28 s,
  that is 16.7 m at 58 m/s.
  - The strong-tow range (5–10 m) at speed would need a time gap below 0.15 s. That is below what ADR-0012 safely
    gives a follower whose lead may brake.
- **No remaining in-scope lever.**
  - A, the driver using the tow, now uses all the tow that physics gives at these gaps.
  - The wake constants are sim-core physics, calibrated in TASK-4-6. Changing them to obtain passes would be
    tuning physics toward a result.

**Defects found (fix in whatever comes next; they are not enough on their own).**

- **(ii) Gap law after the commit.**
  - While the engagement phase is Attack or Alongside, the gap law against the opponent is the tow-run law
    (`h = H_TOW_S = 0.05`), or none once the opponent is out of path.
  - It must never revert to the Pressure `h` during the lateral transition.
  - `v_P`/`v_S`/`v_X` are unchanged.
- **(iii) S-11a/S-11b harness.**
  - Use a scripted-control start, as the REJOIN fixtures do:
    - both cars on scripted throttle and steering hold their lanes up to a common speed of 45 m/s, with the
      attacker's nose 1.5 m past the lead's tail (S-11a) or 0.5 m past it (S-11b);
    - control is released 150 m before the braking point.
  - The harness alone writes the controls; the driver code is untouched.

**Options for the user.**

1. **DRS in `sim-vehicle`** (unfreeze, with its own Opus contract):
   - DRS reduces Cd by about 10 % and rear downforce by about 15 % while `drs = true`;
   - the driver may set it only in preregistered DRS zones on straights, when it was within 1.0 s of the car ahead
     at the detection point;
   - estimated gain at 60 m/s: +2–3 m/s terminal speed, about 10–15 m per straight, which closes the gap together
     with the tow;
   - the AI keeps its controls-only output (`drs` is already one of them).
2. **Accept the current behaviour:** a safe field with rare, tow-only passes, and a lower pass target, for example
   at least 1 per race.
3. **Change the race content:** larger pace spreads in the fields, or tracks with longer straights. This is a
   product decision.

Opus recommends option 1, together with defect fixes (ii) and (iii). Option 1 then gets its own preregistered run
under the usual stop rule.
