# Car interaction model: holistic redesign (replaces the patched rule stack)

2026-10-27. **OPUS DESIGN CONTRACT: APPROVED (ADR-0011).** This is the user's
instruction of 2026-10-27: delete everything unnecessary, no patchwork, and
redesign as a whole. It unfreezes `crates/sim-driver/**` for the scope below.
`crates/sim-vehicle/**` stays frozen. Base: HEAD e1b69f8 (safe-distance
reverted, latch release kept). The inventory is in the scratchpad
`redesign/inventory.md`.

## Why

Five longitudinal rules each answer "do not hit the car ahead":

- the Following law;
- the Pressure hold (+ extra corner gap);
- F-1 (+ lead deceleration, binding gate);
- Avoidance `v_haz`;
- yield/abort caps.

They read three different perception channels (a noisy Following gap, noisy
hazard slots and an exact snapshot), so they can disagree about the same car.
Lateral "lane" membership is a fixed ±2.5 m filter, unrelated to the planned
path. Every fix to one rule moved the failure to another. That happened six
times in Phase 5, culminating in the R1 hairpin pile-up.

## Design

### 1. One perception channel for other cars: `TrafficView`

It is built every Driver tick from the delayed all-car snapshot:

- exact perception delay, self excluded;
- the existing per-car perception noise model, driven by `spatial_awareness`;
- the existing forward/rear ranges.

Every consumer reads it: interaction, Avoidance, Engagement, Yield and gates
G/T. The separate Following-gap channel and the hazard-slot channel are
**deleted**. There is no new RNG stream: noise draws come from the existing
Perception stream in a fixed per-car order.

### 2. Path-relative relation

A car c ahead (0 < ds ≤ horizon) is **in path** if
`|t_c − t_plan(s_c)| < (w_ego + w_c)/2 + 0.5 m`. Here `t_plan` is ego's planned
lateral position (the followed path, including any offset path) at c's
station, and the widths are yaw-projected. The **lead** is the nearest
in-path car. Cars not in path never limit ego's speed. Moving out of path
(a pull-out, an evasive move, a yield) therefore *structurally* releases the
car-following constraints. No special exemptions are needed.

### 3. One longitudinal interaction law

`v_int = min over in-path cars of v_S(c)`, further limited for the lead by
`v_G`.

- **Safety bound (hard, every in-path car).** This is the responsibility-
  sensitive safe distance:
  `v_S = sqrt(v_c² + 2·a_b·max(0, g − d0 − v·τ))`.
  - `g` is the bumper gap (`signed_delta_s` minus the half lengths).
  - `d0 = 2.0 m`.
  - `a_b` is ego's deliverable braking at the current speed (the existing
    `plan_brake_accel_with_wake`). The lead is assumed able to brake as hard.
  - `τ` is the perception delay plus pedal lag (the existing `tau_f`).
- **Gap regulation (soft, lead only).**
  `v_G = v_c + k·(g − g_des)`, with `k = 0.6 s⁻¹`.
  - It is active while `g < 1.5·g_des`, the Following region, with the existing
    hysteresis: enter at `g < g_des`.
  - `g_des = d0 + h·v`.
  - `h` is the driver's following time gap `lerp(0.9, 0.4, confident)` (the
    existing ability mapping).
  - In Pressure, `h = max(0.20 + 0.20·(1 − aggression), τ + 0.1)`.
  - Also in Pressure, `g_des += c_corner·t_corner`. That is the measured corner
    closing over the max corner time in `[s, s + 2v]`. It rises at once and
    falls at most 2 m/s.
- **Composition.**
  `v_target = min(free target, v_int, v_G (lead), yield speed cap)`, then
  clamp. The free target is the profile, pace, corner margin and the offset-
  path lateral cap, unchanged. The Controller is unchanged.
- **Driver mode.** It is Following iff `v_G` is active. Held-up evidence (for
  Pressure entry) is the fraction of the last 5 s in which `v_G < v_free`.
- **Solo invariant.** With no car in path, `v_target` is **bitwise** today's
  free-air value.

### 4. Avoidance: lateral only, emergency only

- **Trigger:** an in-path car for which satisfying `v_S` would need more than
  `0.9·a_b`, or the existing stopped (4-1) or spinning (4-2) predicates within
  stopping distance.
- **Action:** the existing `evaluate_lateral_target` evasive path, latched per
  episode.
- **Release:** the car is no longer in path along the evasive path, or it is
  entirely behind.
- **Avoidance has no speed rule of its own:** `v_haz` is deleted. Braking comes
  from `v_S`, which stops binding once the evasive path takes ego out of path.

### 5. Engagement: Pressure only (base for later slices)

- **Entry:** Assess, then Pressure on held-up evidence (≥50% of the last 5 s,
  same lead).
- **Exit:** held-up below 20% for 10 s, the gap above 120 m, or the opponent no
  longer ahead, lapped or suppressed.
- **Effect:** Pressure changes only `h` and `g_des` (§3). The opponent is
  latched from `TrafficView`.
- **Deleted:**
  - the Setup line move;
  - Commit, Alongside, Resolve and Abort;
  - pass straight, tow, the gain estimate, target straight, the abort cap,
    `pass_pace`, `PassState`/`PassAttempt`/`PassInfo`;
  - the `held_up` counterfactual (replaced by the `v_G` fraction).

  Overtaking is redesigned later as lateral moves on this base: a pull-out
  leaves the path, so the lead stops limiting ego.

### 6. Blue Flag B2

The B2 behaviour (accepted under ADR-0008) is kept: state machine, gates G/T
and its ego speed caps. It now reads `TrafficView`. Its lead-related braking
comes from §3.

### 7. Deletions beyond the replaced rules

- **Production:**
  - duplicated gap constants (`MIN_GAP_M`/`FOLLOW_MIN_GAP_M`, `HOLD_BAND`,
    `TOW_MARGIN`, `F1_GUARANTEE_MARGIN`);
  - the never-consumed `DriverIntent.risk_budget` and `.engagement`, the
    risk jitter, and `Decision.rng` if then unused;
  - `w_defensive`/`w_overtake`, and the unreachable `Defending` branches;
  - `EngagementRole::Defender`, until P5-3;
  - test-only counters not used by any acceptance test.

  The `DriverMode` enum stays complete (ARCHITECTURE §6).
- **Test/history** (git history and docs/evidence keep the record):
  - the observation chain (`blue_flag_scalar/**`, the test-only
    `blue_flag_r5b.rs` copy plus observation, `blue_flag_settling.rs`,
    `blue_flag_feasibility.rs`), the `observation` features and their accessors;
  - B2 fixture runners and specs v1–v9 (v10 made self-contained);
  - all Phase 5 fixtures (p5_1 … p5_2c);
  - `diag_*` and the other diagnostic or scratch tests;
  - unit tests of deleted functions.

  Production R5B (`r5b.rs`) stays.

## Acceptance (preregistered; all required)

1. **Workspace:** default `cargo test --release --workspace` is green.
   Integration behaviour tests pass unchanged: `core`, `race_start`,
   `grid_spawn` (A1–A4, B1), `world_ai`, `blue_flag_traffic_snapshot`,
   `no_signal`, and the stability spec 22/22. Hash tests may be re-frozen,
   with an old → new table. A unit test may be deleted only together with the
   function it tests, and each deletion is listed.
2. **Solo invariant:** the single-car digests (`task4_4` (a) and (c), and the
   free-air lap tables) are **bitwise unchanged**.
3. **TASK-4-9 R1, R2 and the mixed field (60 min each):** criteria 1–4 PASS
   (criterion 3 on the centre gap). In addition:
   - no deadlock: no on-track car slower than 2 m/s for more than 5 s outside
     the start phase;
   - Pressure entries above 0;
   - minimum bumper gap of a Pressure follower ≥ `d0`.
4. **Long gates:** `grid_spawn` B2 ten-lap, S-02, S-08 (gate result no worse than
   before), and the Stage C configuration (criteria). The B2 fixtures v10 must
   pass at least 10/11, with #8 a known fixture limit.
5. **Size:** report the lines removed and added.

## Process

- **S1:** delete the test/history code only (no behaviour change; all
  digests bitwise unchanged).
- **S2:** add `TrafficView`, the interaction law and the Avoidance and
  Engagement reductions, together with the production deletions.
- **S3:** run the acceptance, then a bounded independent Opus audit.

If a criterion fails, report it with evidence; nothing is tuned. A design
question goes to Opus.

## S1 removed paths

Code deleted in the commit "chore: delete history-only observation code and superseded fixtures (ADR-0011 S1)"; the result docs under `docs/` and
`docs/evidence/` that describe it are kept as the record.

- `crates/sim-driver/src/`: `blue_flag_scalar.rs`, `blue_flag_scalar/**`,
  `blue_flag_r5b.rs`, `blue_flag_r5b/**`, `blue_flag_settling.rs`,
  `blue_flag_feasibility.rs`; the `r5b.rs` test `production_equals_test_only_bitwise`.
- `observation` features of `sim-driver`, `sim-track`, `sim-line`, and the
  accessors `Track::{geometry_knots_for_observation, frame_banking_table_for_observation,
  frame_geometry_table_for_observation}`, `Corridor::limit_table_for_observation`,
  `Trajectory::tables_for_observation`, and the track test
  `geometry_knots_equals_the_observation_version`.
- `crates/sim-core/tests/`: `blue_flag_b2_fixtures.rs` and `_v2` to `_v9`;
  `blue_flag_b2/spec_v2` to `spec_v9` and the old `wiring` (v10 now holds the
  items it re-exported; `wiring_v5` became `wiring`); the v10 test
  `v10_differs_from_v9_only_in_fixtures_3_and_8`.
- `phase5_p5_1`, `_1b` to `_1g`, `_2a` to `_2c` runners and their spec directories.
- `diag_car5_hairpin`, `diag_car5_lockrelease`, `diag_free_air_table`,
  `diag_p5_reachability`, `diag_p5_straight_limiter`, `diag_projection_stage_c`,
  `diag_projection_synth`; `task4_6_g3_{causation_check,departure_check,stall_trace}`,
  `task4_7_b2_hazard_census`, `task4_7_q3_diag_b2_trace`,
  `task4_7_s08_geometry_scan`; `controller_high_speed_stability::hs_dump`.

## S2 status (2026-10-27, stopped by the stop rule)

- **M1 is committed** (bda2ba8): TrafficView and the path-relative lead.
- **M2 is unaccepted.** It sits on branch `wip/adr-0011-s2` (59d8442): the full
  §1–§7 work, with 1,233 lines added and 7,808 removed.
- **On that branch the solo invariant holds bitwise.** Five integration tests
  fail:
  - **race_start (×2):** P2 never passes. Grid slots sit ±2.117 m from the
    line, so a 0.5 m in-path margin puts the pole car in P2's path.
  - **task4_5 B1:** a spin.
  - **B2 v10 #7:** contact, depth 0.004 m.
  - **B2 v10 #5:** zero blocked ticks.

  Setting the margin to 0.0 fixed task4_5 B1 and #7 but not the others. That
  result is not kept.
- **Open Opus question.** The in-path definition must use the other car's
  predicted lateral motion, plus a margin consistent with grid spacing, rather
  than a static margin against `t_plan`. Also open: how to treat race-start
  passing without a lateral move. Decide before resuming S2.
- Notes are in the scratchpad `s2/notes.md`.

## Ruling on the in-path definition (2026-10-27, Opus), replacing §2's test

The static test `|t_c − t_plan(s_c)| < (w_ego + w_c)/2 + 0.5 m` compares the other
car with ego's *target* line, not with where ego will actually be. On the grid
(columns ±2.117 m, cars 2.05 m wide), every car converging onto the line was
therefore "behind" the car in the other column, and race-start passing
became impossible. The 0.5 m margin also exceeded the clearance used
everywhere else.

**Replacement (fixed constants):**

1. **Ego's predicted lateral position** at the other car's station:
   `t_e(s_c) = t_ego + (t_plan(s_c) − t_ego)·min(1, Δs/L_conv)`, where
   `Δs = signed_delta_s(s_ego, s_c)` and `L_conv` is the existing production
   `offset_transition_length` for `|t_plan − t_ego|` at the current speed.
   With an active OffsetPath, `t_e` is that path's value at `s_c`, which is
   exact.
2. **Other car's predicted lateral position** at the time ego reaches it:
   `t_c' = t_c + clamp(ṫ_c·Δt, ±1.0 m)`, with `Δt = Δs/max(v_ego − v_c, 1 m/s)`
   capped at 2 s. Both values come from the TrafficView.
3. **In path** iff `|t_c' − t_e(s_c)| < (w_ego + w_c)/2 + 0.3 m`. The 0.3 m is
   the existing Avoidance entry clearance, so one value is used everywhere.
4. **The safety bound v_S** is applied to in-path cars, and also to any car whose
   *current* lateral interval overlaps ego's with that margin. Physical overlap
   now always counts, whatever the prediction says.

**Resume S2 on `wip/adr-0011-s2`** with this test.

- If B2 v10 #5 still shows zero blocked ticks, diagnose it before any change:
  compare the TrafficView's noisy passer estimate with the exact one in the
  return gate.
- The race-start tests keep their existing assertions.

## S2 result (2026-10-27)

S2 is **accepted and merged** (`feat: unify car interaction ...`, then `merge: ADR-0011 S2`).

**In-path change.** `interaction.rs` implements the ruling: the ego's predicted
lateral position `t_e(s_c)` (the offset path's value if one is active, else the
convergence towards `t_plan` over the production `offset_transition_length`), the
other car's drift `t_c' = t_c + clamp(ṫ_c Δt, ±1 m)` with `Δt = Δs / max(v_ego − v_c, 1)`
capped at 2 s, and the margin 0.3 m. `v_S` also applies to any car whose current
lateral interval overlaps the ego's. The lead (gap regulation) needs the predicted
in-path test. The Avoidance latch's own static test (committed and return lines)
keeps its 0.5 m margin (`LATCH_IN_PATH_MARGIN_M`), unchanged from the M2 branch.

**Results.** Workspace `--no-fail-fast`: no failure. Solo invariant bitwise:
`task4_4` (a) `0x2bbc031c4c3b08aa`, (c) `0xeabdf31e7fc46e82`, and the `sim-driver`
golden scenario/capture digests (`0xe107d2e6e30902cc`, `0x2e8bb6ad0c8364ce`). Required
integration tests unchanged-passing: core, race_start (5), grid_spawn, task4_5 (B1
included), world_ai, blue_flag_traffic_snapshot, controller stability,
classification_equivalence, phase5_variants, B2 v10 (#5 and #7 pass; #8 stays a known,
ignored fixture limit).

**Re-frozen digests (old to new).**

| Test | Old | New |
|---|---|---|
| `task4_4_inactivity` (b) | `0xf37f22b70e88319f` | `0xaa8fa0aba7ffca0b` |
| `blue_flag_transport` frozen pre-B1 trace (2 tests) | `0x3e092147db7b910f` | `0xd9d313fca69f0754` |
| `blue_flag_transport` straight launch | `0x88b1c0cac0823aab` | `0x6529d026b9523d2d` |
| B2 v10 `fixture_11` flag-free baseline | `0xb25915785a9b626b` | `0x3da150341f7beb3e` |
| `sim-driver` avoidance golden | `0x5191e80f93207c3d` | `0xd76a18cae952d79d` |

**Fixture fix (not a behaviour change).** `blue_flag_transport::real_timing_authority_to_driver_transport`
failed its precondition (no authority signal in four laps). Evidence: the held car sits
on the start/finish line; the free car's first drive-past displaces it by about 1 mm
(wake force) and it settles 4 micrometres backward, then jitters at the 1e-10 m level
for about 100 ticks. The authority's exact highwater rule (`travel >= highwater`)
disables a car that has moved backward, for good. The test now makes one more explicit
`reanchor` at tick 1500 (free car 150 m behind, no episode active), like the one it
already makes at tick 1.

**Size.** Against the M1 commit (`bda2ba8`), `crates/`: 25 files changed, 1,444
insertions, 7,845 deletions.


## Audit result and fixes (2026-10-27, Opus)

The independent audit returned **APPROVED WITH NOTES**. Nothing is blocking:
the design is coherent and deterministic, and the CRITICAL invariants hold.
The rule is Opus finding, then Sonnet fix, then Sonnet verification.

**Fix now (one change set):**

- **N1 (brake law vs. the `a_b` assumption).** When `v > v_safe` (the bound is
  violated or binding), the Controller commands the brake pedal that yields
  `a_b`. That is a feed-forward from the existing tyre brake cap, which stays
  the ceiling, and it is floored by the current proportional law. The
  guarantee then holds with the brake actually achievable after `tau`.
- **N2 (horizon vs. braking capacity).** The assess horizon becomes
  `max(look_ahead(v), d0 + v·tau + v²/(2·a_b,straight))`, capped at 750 m.
  `a_b,straight` is the straight-line deliverable braking, the same as the
  planner's `a_ref`.
- **N3 (fail-open).** While the TrafficView is incomplete, the last complete
  view is kept, aged by dead reckoning at constant speed for at most 1.0 s.
  After that, `v_target` is capped at the current perceived speed until a
  complete view returns.
- **N4 (one lateral predictor).** Avoidance entry and hold use `PathCtx::relation`,
  which means in path or currently overlapping, with the ruling's 0.3 m.
  Hold keeps +0.2 m of hysteresis, so 0.5 m in total. The lateral-target
  drift uses the same clamped prediction.
- **N5.** Gap regulation `v_G` applies only in Following. In Avoiding, the
  safety bound alone limits speed.
- **N7.** `MIN_GAP_M` becomes the blue-flag-only `BLUE_FLAG_INIT_GAP_M` (value
  unchanged, because the authority values are preregistered). The stale doc
  on `follow_exit_range` is corrected.

**Deferred to the overtaking slice (recorded, blocking for it):**

- **N6:** side clearance for alongside cars, and ego width adjusted for yaw.
- **N8:** light lateral damping at w = 1. Add a robustness design check
  (stiffness ×0.6–1.0 with the 7-state relaxation model) and a 4–6 m step
  case at 60 m/s to the stability spec.

**Verification.**

- The workspace passes with behavioural tests unchanged and the solo
  invariant bitwise. N1 may change single-car digests only if a lone car
  would ever be at `v > v_safe`, which needs another car; any change is
  reported.
- TASK-4-9 R1, R2 and the mixed field (criteria 1–3 plus the extras), and B2
  v10 at 10/11 or better.

Failures are reported, not tuned.

**Ruling on B2 v10 #5 after the audit fixes (2026-10-27, Opus).**

- The fixes keep the solo invariant bitwise and pass every behavioural test
  except B2 v10 #5 (`blocked_return`).
- The single-variable toggles isolate N5 ("v_G only in Following"). With N5
  the passer follows the yielder with −1.6 m/s closing, so the trigger is
  never met inside the 90 s. There are no contacts and no monitor events.
- N5 is the contract's coherent design (Avoidance has no speed rule but the
  safety bound), so it stays.
- #5 is path-sensitive to the passer's trajectory. It is re-placed in
  **fixtures v11**: re-place #5 only, from the rule's own trigger geometry,
  with flag-free calibration and the predicate unchanged. Commit v11 before
  its run.
- If #5 cannot be placed so that a closing passer exists without scripting,
  report it as a fixture limit, as with #8.

## Ruling: ego prediction with tracking error (2026-10-28, Opus)

The diagnosis (scratchpad `p5a/launch_diag.md`) found a latent flaw in the
in-path ruling's item 1. With an active OffsetPath, `t_e(s_c)` returned the
path's value as if ego were already on it. During the side-clearance race-start
case, a 0.2–0.7 m path was started while P2 was still 2.1 m off that line. The
pole car was then judged in path at a negative bumper gap, so `v_S` was 0 and
P2's launch was delayed by about 80 ticks.

**Replacement (continuous, no threshold):**
`t_e(s_c) = t_path(s_c) + e_track·max(0, 1 − Δs/L_conv)`, where
`e_track = t_ego − t_path(s_ego)` and `L_conv` is the existing production
transition length.

- Without a path, `t_path` is `t_plan` and the formula reduces to the existing
  convergence rule.
- On the path, `e_track = 0` and the result is the path value (bitwise:
  `+ 0.0`).

It lands together with P5-A1 side clearance. The race-start tests keep their
assertions.
