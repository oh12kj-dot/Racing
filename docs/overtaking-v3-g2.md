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

## Amendment 2 (Opus, 2026-12-05, after the first G2 row failure)

**Evidence.** G2-1 failed: no run ends with the follower ahead (0 of 240, ownership on and off). In the races there were
6 overtakes against 2, and 8 Go decisions.
- At T3, `m_apex(Dive)` is -2 to -10 m in every committed attempt. T2 is mostly a no-Go.
- The placed runs with the attacker's safety off ([diagnostics](overtaking-v3-diagnostics.md)) never put the follower ahead at the T3 apex,
  even at a brake scale of 1.15. They put it at about 0 at T2.
- The design after the prototype ([design §6](overtaking-v3-design.md), [prototype run 2](overtaking-v3-prototype.md)) says: **the Dive
  goes to the car's limit in the zone**, 1.15 of the deliverable at T2 and T3 and 1.03 at the hairpin.
  This contract's step 3 capped the Dive at the deliverable. That is a contract error, not an implementation error.

**Change.**
1. **Dive limit per zone, baked.** An offline tool (`crates/sim-core/tests/bake_dive_limits.rs`, ignored test, the pattern of `bake_lines.rs`)
   finds the limit for each heavy braking zone (`HEAVY_DROP_MPS`) of a track and each spec. One car, alone, no mistakes, foundation on,
   3 m inside, brake scale `f` from the onset, `f` in 1.00 to 1.30 in steps of 0.01. The limit is the largest `f` that keeps the car
   within track limits and loses no time 300 m after the apex against `f = 1.00`; the prototype's `limit` test
   (`docs/evidence/overtaking-v3/overtaking_proto.rs`) is the reference.
   - Stored in `baked_dive_limits.rs`, keyed by `braking_zone_key`, with the hash of track, spec, tyre and line, as `baked_lines.rs`
     does. A hash mismatch is an error. A zone without an entry uses 1.00.
2. **Dive plan:** skill `f_lim(zone)` in place of the skill plan (the planner's `mistake_brake_scale` path, which already plans beyond
   the deliverable). The ownership prediction's Dive uses the same `f_lim`. The Amendment 1 correction for Dive is re-measured with
   it: re-run the P row with the Dive at `f_lim`, and if the Dive median per corner is beyond 1 m, refit `b_Dive` (reported).
3. **Harness:** every corner starts the pair where the braking point is at least 4.0 s ahead (the set-up window is 2.5-3.5 s). The
   gaps, seeds and rows are unchanged.

**Registered prediction (falsifier).** G2-1: the follower is ahead in more than 0 runs at 0.10 s at the hairpin and at T2, and the
pooled share falls with the gap. G2-2: contacts per pass at most 0.09. G2-4: pair incidents and contact ticks not above
ownership off (14 / 111 measured against 10 / 87 now; this row stays as registered). If G2-1 is still 0 everywhere, depth is not the
cause and the next suspect is Position/Go gating (refusal reasons logged per run).

## Amendment 4 (Opus, 2026-12-05, after the review of the third failure; user: "hairpin first, make failures attributable")

Evidence: `target/g5/diag_hairpin2.stdout` (hairpin rows with the Gate G experiment switch and the per-run event log `OWN_DIAG=1`:
Go and give-up ticks, the lead's braking onset, the predictions at each phase change, the realised `M` at the meet and the apex,
every contact with both cars' `t` and lateral speeds, the follower's phase and its return decisions).

**Q2, the contacts (answered).** 34 of 36 contact episodes have the follower in `abort_wait_return`, on the inside (`t` +4.1 to +6.5 m)
within 15 m of the apex, the lead at +2.4 to +4.1 m and moving away (lateral speed toward the follower -0.1 to -2.5 m/s), the
follower moving toward the lead (+0.3 to +4.8 m/s). They happen with ownership off as well (no Go). The follower is 5-6 m (centre,
along `s`) behind: inside `[sum_hl + ABORT_CLEAR_M, sum_hl + ABORT_RETURN_MARGIN_M)` it is neither capped below the lead (the cap
holds only below `sum_hl + 1 m`) nor allowed to return (`opponent_still_alongside` below `sum_hl + 2 m`): a dead band in which it
drifts up beside the lead into the apex. Earlier in the zone its return is refused (`traffic`, `closing_on_opponent`), so it is
still on the inside when it gets there.

**Q1, the Go bias (answered).** The 6 Go runs that gave up took the Go -2 to +9 ticks from the lead's braking onset; the 4 that kept
it took it +8 to +14 ticks after. The opponent's deceleration estimate has the time constant `DECEL_TAU_S` 0.1 s, so a Go taken in
the first ticks of the lead's braking uses a partly measured (or no) deceleration and predicts the lead too fast to be caught;
the next evaluations flip the sign (Dive `m_meet` +4 to +9 m at the Go, -1.7 m at the give-up). In the kept runs the Go Dive
`m_meet` (3.7 to 6.7 m) against the realised `M` (-2.2 to +8.8 m, mean bias +2.6 m) is inside one sigma (5.9 m).

**Changes (all behind `ownership`; ownership off and attacks off are bit-identical):**
- **A. Gate G at the bound.** In `check_geometry_realised` the heading test is not applied to samples clamped at the engagement
  bound when the context comes from the engagement machine with ownership on (the realised path there runs along the bound, i.e.
  along the track edge; the denominator and envelope tests still apply). The returns and the non-engagement callers keep it.
- **B. Go after the lead's braking is measured.** In Pending, the Go decision at the ego's braking onset waits until the
  opponent has been seen braking (its model deceleration above `OWN_BRAKING_DECEL_MPS2` 2 m/s^2) for `OWN_GO_SETTLE_TICKS` = 18
  ticks (3 `DECEL_TAU_S`, the estimate at 95 %; chosen from the filter, not fitted to the runs). If the turn-in abort is due
  first, the decision is taken then as before.
- **C. No dead band in the Abort.** Until it has returned, an aborting attacker within `sum_hl + ABORT_RETURN_MARGIN_M` of the
  lead, or whose return is refused for any reason, is capped at the lead's `s_dot` minus the drop (`ABORT_DROP_TURN_IN_MPS` after a
  turn-in abort or a give-up, `ABORT_DROP_MPS` otherwise). It drops behind, then returns.

**Registered predictions (hairpin rows, then all rows).**
- P4-A: the hairpin has Go decisions (more than 0, as in the experiment: 10).
- P4-B: give-ups after a Go at most 2 of the Go runs (was 6 of 10); the Go Dive `m_meet` minus the realised `M` at the meet, over
  the Go runs without a give-up, has a mean inside one sigma (5.9 m).
- P4-C: contact episodes with the follower in `abort_wait_return` at most 3 at the hairpin, both modes together (was 34).
- Then the registered rows G2-1 to G2-4, G1-1, and the bits checks, unchanged.

**Attribution of a failure (from the event log, before any further change).** A contact is classified by the follower's phase at
the contact (dive / abort / other) and, for an abort contact, by the return decision held and the bumper gap: an abort contact
with the follower capped and still closing points at the cap's speed (the lateral geometry next); a dive contact points at the
Go (its timing against the lead's onset and its prediction against the realised `M`). A missing pass with a kept Go and a
negative realised `M` is a prediction error of the size measured; with a give-up, the give-up tick against the lead's onset.

### Amendment 4b (Opus, 2026-12-05, after the amendment-4 rows)

Evidence (`target/g5/a4_rows.stdout`): with A-C the hairpin Go runs kept their Go (no give-up) and still ended 2.8-2.9 m short at
the meet; the Go Dive `m_meet` was +3.8 m (bias +6.7 m, n = 2, above one sigma: P4-B fails). The event log of seed 13 shows the
cause: at tick 469, 9 ticks after the realised meet, the prediction with the meet at its first step (`entry_in_path`, `M`
observed, nothing predicted) is still +4.6 m against an observed -2.8 m: the Amendment-1 correction (+8.7 m Dive at the hairpin)
is added at every horizon, including zero. It was fitted at the braking onset, where the whole slow part of the corner lies ahead.
- **Change:** the correction is scaled by the share of the zone's slow part (reference speed below 30 m/s, contiguous before the
  apex, at most 400 m) that lies between the ego now and the evaluated step (the meet step for `m_meet`, the apex for `m_apex`).
  At the onset before the slow part the `m_apex` correction is unchanged; at zero horizon it is 0. T2 and T3 (no correction) are
  unchanged.
- **Registered:** the P row with 4b keeps `|median| <= 1 m` at the hairpin for `m_apex` (re-check of Amendment 1); the hairpin Go
  bias (Go Dive `m_meet` minus realised `M` at the meet, Go runs) inside one sigma; P4-C still at most 3. Then the rows.

### Amendment 4c (Opus, 2026-12-05, G2-4 race 12 with ownership on: the field stopped)

Evidence (`target/g5/ft/r12_o1.stdout`, `target/g5/r12t/trace.stdout`): from tick 10914 car 9, in `release_wait` / `release_yield`
after a suppressed attack (return refused for `traffic`, held at t +7 m), had the cap `v.min((speed - 1).max(15))`. Below 15 m/s
this is its own speed: the free speed followed the speed down (14.9 -> 4.5 m/s over 1700 ticks) and the queue behind it stopped;
all 24 cars stood from tick 24000 to the end. The ratchet is old code (audit finding 2 of the release); ownership on makes the
suppressed attacks at the hairpin exit more frequent.
- **Change (behind ownership; off unchanged):** the release yield cap is `(speed - ABORT_DROP_MPS).max(15)` without the own-speed min.
- **Registered:** race 12 with ownership on has no interval of 10 s with 3 or more cars below 1 m/s after the start phase, and the
  four G2-4 races are re-run. The off path keeps the defect (bit identity); it is listed for the next off-path change.
