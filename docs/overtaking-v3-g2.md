# Overtaking v3: P row and G2, the dive by ownership (Opus contract, 2026-12-04)

Order changed by the user on 2026-12-04: P, G2 and G1 come before S5. The reason is in
[diagnostics](overtaking-v3-diagnostics.md#抜けない原因の切り分け2026-12-04). With the attacker's safety layers off,
the follower gets ahead at the hairpin apex in every placed run. With them on, it is 10-15 m behind. In races, an attacker
in Attack drives at its own free target, 15 m (centre to centre) behind the car ahead, and reaches the conflict station
without M (152 of 229 aborts there, 57 at the turn-in).
Design: [v3 design §4.2-4.3](overtaking-v3-design.md#4-part-g-the-fight-second-version-after-the-independent-review), with
the prototype's changes ([prototype](overtaking-v3-prototype.md): ownership on the predicted paths, the dive to the limit).

`sim-driver` is frozen: this is the Opus contract. One bounded Opus audit after the implementation.

## Must preserve

- **Attacks off (default): every race is bitwise the same.** **Attacks on, ownership off: the attacks-on race digest is the
  same** (the new behaviour sits behind its own switch).
- CRITICAL §5: AI outputs only the six controls; no new randomness; fixed step; `s` continuous with `wrap_s` / `signed_delta_s`.
- Every other car keeps every safety layer. Body overlap now, anomaly abort, gate T, side clearance, room and pair clearance are kept for the opponent too.

## Switch

`AttackOptions::ownership` (new member, default `false`; `coupled(b)` leaves it `false`). `World::set_dive_ownership_enabled(bool)`
sets it for current and new drivers; the acceptance harness reads `PB2_OWNERSHIP=1`. It acts only on a **set-up attack** (the
dive window commit, `st.setup`), with `live_abort` on.

## P: the prediction (telemetry first)

`ownership_prediction(plan) -> Option<Ownership { m_meet, m_apex }>` in a new module `crates/sim-driver/src/ownership.rs`.

- Longitudinal only, 0.1 s steps (`PREDICT_STEP_S`), until the first of the two cars reaches the apex `s_a`, at most 10 s.
  It is a new function. `lead_trajectory_braking` and the 6 s horizon are not changed.
  - `s_a`: the station of the lowest reference speed between the braking point and the zone end (`braking_ahead`).
- **Opponent:** from its perceived `s`, `s_dot`, pace `p_c` (`LeadModel::pace`). Its expected speed is the mirror braking
  model at `k_c` = `K_C` = 0.9, the middle of the planner's range, in place of `k_b`. Once it is seen braking
  (`LeadModel::decel` above 2 m/s²), it is the measured decel, as `lead_trajectory_braking` does for 1 s. Its lateral
  position is the reference line plus its present shift `t_shift`.
- **Ego:** from its perceived `s` and speed, its pace scale, and its own plan on its own path (the set-up offset path, curvature
  capped as the planner does).
  - `plan = Normal`: braking at its planning decel (skill factor as the planner).
  - `plan = Dive`: at the deliverable decel with skill 1.0, i.e. the late-braking cap of the planner (`a_deliv`).
- `M(k) = (ego_hl - opp_hl + MIRROR_MINUS_AXLE_M) - ds(k)`, `ds(k) = ds0 + x_opp(k) - x_ego(k)`. This is the same `M` as `m_now`
  (positive: the attacker's front axle past the mirror).
- `m_meet` is `M` at the first step where the two lateral positions at their own stations are closer than
  `ego_hw + opp_hw + SIDE_CLEARANCE_M`, and `|ds(k)| < sum_hl + COMPLETE_MARGIN_M`. If the paths never meet before `s_a`, `m_meet = m_apex`.
  `m_apex` is `M` when the first car reaches `s_a`.
- `None` when the opponent is anomalous, the zone or the apex is not found, or 10 s pass first.
- Cost: at most one evaluation per 6 ticks per attacker. In between, the last result is held. It runs only in a set-up attack
  and in the commit check.

**P row (telemetry, no behaviour).** Two-car runs (below), ownership off: `m_apex(Normal)` at the ego's braking onset
against the realised `M` at the apex. `m_apex(Dive)` against the realised `M` when the follower is scripted to dive (brake scale
hook at the deliverable). `|median error| <= 0.3 m` for both. `sigma` (standard deviation of the error) is recorded for each.
`OWN_SIGMA_M` is set from the Dive sigma before G2 runs. If the bias fails, the prediction is fixed first.

## G2: the dive (behaviour, behind `ownership`)

In `try_setup` and the set-up attack of `engagement.rs`:

1. **Position (commit):** the existing set-up checks, plus `m_apex(Dive) >= 0` at commit. Otherwise refused, with the decision
   `no_ownership`.
2. **Go:** at the ego's braking onset (the first tick at which `braking_ahead(..).start <= v * reaction_time`, or in the
   zone), with `z = 1 - r`: dive if `m_meet(Dive) >= z * OWN_SIGMA_M` and `m_apex(Dive) >= z * OWN_SIGMA_M`. If
   `m_meet(Normal)` and `m_apex(Normal)` already meet the threshold, go without the dive braking. Otherwise there is no Go:
   `v_X` is armed at once and the attack ends by the existing abort and checked return (`abort_conflict`).
3. **Dive braking:** while diving, the planner's late braking factor is `1 / skill_plan`, so the plan reaches the planner's
   existing cap (`a_deliv`, the deliverable at skill 1.0). The cap is not raised. Raising it is P4, in S5.
   `late_braking_factor(r)` is not used while diving.
4. **Waived against the opponent only, while diving and `m_meet, m_apex >= 0`:** the predicted in-path overlap and `v_P`
   (the opponent leaves the pair and the expected-bound scan); `v_X` (disarmed); the pair gap law; the TI abort; the
   lines-met abort at `s_x`. Ownership replaces both aborts until `s_a`.
5. **Give-up:** a recomputed `m_meet(Dive) < 0` or `m_apex(Dive) < 0` ends the waivers at once. Before the point of no return, `v_X` is
   re-armed and the attack goes to Abort (`abort_ownership`). After it, the attacker holds its side and is capped at the
   opponent's `s_dot - ABORT_DROP_TURN_IN_MPS` while overlapped, then makes the checked return. It never steers out into the lead.
   - Point of no return: the last tick at which full braking from now (deliverable, skill 1.0) still puts the ego behind
     the opponent at the meet (`M` at the meet `< -1 m`).
6. **After `s_a`:** the existing Alongside / Complete / Abort paths. The patience bookkeeping counts an ownership give-up
   like a TI abort.
7. **Telemetry:** counters `ownership_go`, `ownership_no_go`, `ownership_give_up`, and the last `(m_meet, m_apex)` in the
   status and the overtake trace.

The defender is unchanged here. Room comes from the existing mirror rule (`mirror_rule` on with attacks); G1 replaces it.

## Rows

Two-car runs: the `two_car_dive` fixture changed into a both-real test `two_car_ownership` (in `overtaking_placed.rs`).
- Production drivers, attacks and ownership on, live safety on both.
- 20 fixed seeds per case. The abilities are drawn per seed from the demo ranges (0.3-0.8).
- Corners T2, T3 and the hairpin. The follower starts 0.10, 0.20, 0.30 and 0.40 s behind at `on - 65 m`, already in Pressure (test hook).
- The lead's normal braking is unchanged (no `TC_LEAD_BRAKE`).

| row | criterion |
|---|---|
| P | as above: bias at most 0.3 m, Normal and Dive; `sigma` recorded |
| G2-1 | the share of runs that end with the follower ahead 300 m after the apex falls with the gap (0.10 > 0.20 > 0.30 >= 0.40, pooled over corners), and is above 0 at 0.10 s at the hairpin |
| G2-2 | contacts (any body overlap) per pass at most 0.09 (pooled); no excursion of either car in a run with a Go |
| G2-3 | ownership off: the same runs give the follower ahead in no more runs than with it on (sanity) |
| G2-4 | 4 races of 26 min (1, 3, 10, 12), attacks and ownership on: contacts and excursions not above attacks on without ownership; passes, Go / no-Go / give-up reported |
| bits | attacks off: the 3 bit-identity races and `pb2_session_equivalence`; attacks on, ownership off: one race digest identical to before |

The pass shares are not judged against the real numbers here: that is the 26-race run after G1 and S5. Stop rule of `CLAUDE.md` §4.

## Implementation

Sonnet, effort high. Order:
1. `ownership.rs` and the telemetry (no behaviour), with unit tests: equal cars, equal speeds and a gap give `M` equal to the
   gap term; a faster ego gives a larger `M`; Dive `>=` Normal; and `None` for an anomalous opponent.
2. The P row and `OWN_SIGMA_M`.
3. The switch and G2 steps 1-7, with unit tests for each of Go, no-Go, give-up before and after the point of no return,
   and the waivers being only for the opponent.
4. G2 rows, then the bits checks, then `python -I tools/test-fast.py`.

One commit per step. The results go to `docs/overtaking-v3-g2-result.md`.

## Amendment 1 (Opus, 2026-12-04, after the user's decision)

**User decision 2026-12-04:** the P row is accepted as failing at the hairpin and T3 (bias -5.5 / -8.7 m at the hairpin, -0.4 / -0.6 m at T3;
[result](overtaking-v3-g2-result.md)). The measured bias is used as a correction, and G2 is judged by its own rows.

The bias comes from the slowest part of a corner, where the car drives faster than its plan (the foundation's tracking defect).
So the correction is a function of the zone's apex speed `v_a` (the reference profile at `apex_station`), not a per-corner table.
It holds until S5 fixes the tracking, and S5 re-runs the P row and removes it.
- Correction added to the predicted `M` (both `m_meet` and `m_apex`): `c(v_a) = b_plan * max(0, 30 - v_a)`, with
  `b_Normal = 0.34` and `b_Dive = 0.54` [m per m/s]. That is +5.5 / +8.7 m at the hairpin (14.0 m/s) and 0 at T2 (36.8) and T3 (30.0).
- Sigma of the thresholds: `sigma(v_a) = 2.1 + 0.24 * max(0, 30 - v_a)` [m], i.e. 2.1 m at T2 and T3 and 5.9 m at the hairpin
  (the measured Dive sigma). `OWN_SIGMA_M` is replaced by this function.
- Re-check (reported, not a gate): the P row with the correction must give `|median| <= 1 m` per corner. If it does not, the
  fit is wrong and is re-fitted before G2 runs.
