# Lateral controller redesign: results

2026-10-26. Contract and rulings: [lateral-controller-redesign.md](lateral-controller-redesign.md) (Amendment 2 and
"Ruling after Amendment 2 verification"). Implementation commit `bb19dd0`; B2 fixtures v8 spec `b480af6`, v8 results
`5e9e827`. `crates/sim-vehicle/**` was not touched. Failures below are reported with evidence and were not fixed
(the ruling and the task say they go to an Opus disposition).

## 1. Design as committed

- Command: `delta = (1 - w) * delta_old + w * delta_new`, `w = smoothstep(45, 55 m/s, v)`. At `v <= 45 m/s` (`w = 0`)
  the command is bitwise the HEAD law (golden test over 8,000 ticks).
- `delta_new`: the 5-state LQR plus delay predictor (the model-based law of the design check); the integral state is
  removed. `plan_settling` allows above 45 m/s only the `(H, v)` pairs with `H/v >= 2.5/omega_n,min(v)`
  (`Planner::set_settle_bandwidth`, wired in `Driver::new`).
- The throttle-law fix and the lateral-aware traction cap (item 1 of `controller-throttle-law.md`) are part of the
  same change set. The constants (45, 55, 2.5) are the fixed ones of the contract and were not tuned on results.

## 2. Spec and design check

- Stability spec `controller_high_speed_stability.rs` (un-ignored): **22/22 PASS** (v = 40, 50, 60, 70 m/s: steps,
  heading offset, excited steps, settle; including 70 m/s, not relaxed; yaw_max at most 0.533 rad/s, speeds held).
- Design check (`lateral_control.rs`, specs A to D x precision {0, 0.5, 1}, every grid speed): PASS, worst zeta 0.636,
  worst omega_n 2.95 rad/s.
- Bitwise HEAD law at <= 45 m/s: PASS (`no_signal_golden`). All behavioural workspace assertions pass (P4/P5, grid
  start, race start, T-AI, `t_drv_05`).

## 3. Re-freeze (hash tests only; each value confirmed by running the test before it was changed)

| Test | Previous | New |
|---|---|---|
| `blue_flag_b2_fixtures` fixture 11 (v1) | `0x2ac1702d75660de0` | `0x4caa2075d3846eff` |
| `blue_flag_b2_fixtures_v2` to `_v7` fixture 11 | `0x82d473146badbe1b` | `0x98b12850ae8011ff` |
| `task4_4_inactivity` (a) | `0x95f230247865c568` | `0x2bbc031c4c3b08aa` |
| `task4_4_inactivity` (b) | `0x8239a4f7919a7db3` | `0xbe7ed3f1051a97ef` |
| `task4_4_inactivity` (c) | `0x584b9010c234f1be` | `0xeabdf31e7fc46e82` |
| `blue_flag_transport` `frozen_pre_b1_trace`, `a_deferred_maneuver_leaves_the_flagged_trace_unchanged` | `0x9ac0a1b58ed05100` | `0xc9a23b6e349097ab` |
| `blue_flag_transport` `refreshed_signals_reach_the_state_machine_deterministically` | `0xfca7601119a1e674` | `0x2e00811bc3c9231a` |

B2 v4 to v7 fixtures #1, #3, #4, #7 fail only by non-initiation (episodes started 0) and are `#[ignore]`d as superseded by
v8 with predicates unchanged (v4: #1, #7; v5, v6: #1, #4, #7; v7: #1, #3, #4, #7). The five pre-existing dead-code errors
of `phase5_p5_2c/spec.rs` got `#[allow(dead_code)]`. After the commit: `cargo test --release --workspace` has 0 failures.

## 4. Free-air table (Aoyama, solo, 3 laps after the first crossing, pace 0 / 1)

Reference: the throttle-fix free-air table (same code with the old lateral law). New values are from
`diag_free_air_table` on `bb19dd0`; hairpin minimum is the minimum speed within +-100 m of s = 3310 m.

| spec pace | best lap new / ref [s] | lap delta | hairpin min (best lap) new / ref [m/s] | delta | hairpin min, 3-lap mean new / ref | delta |
|---|---|---|---|---|---|---|
| A 0 | 91.333 / 91.383 | -0.05% | 12.97 / 13.36 | **-2.92%** | 13.240 / 13.287 | -0.35% |
| A 1 | 86.867 / 87.017 | -0.17% | 14.19 / 14.23 | -0.28% | 14.307 / 14.290 | +0.12% |
| B 0 | 90.983 / 91.067 | -0.09% | 13.38 / 13.20 | +1.36% | 13.307 / 13.247 | +0.45% |
| B 1 | 86.683 / 86.950 | -0.31% | 14.19 / 14.12 | +0.50% | 14.190 / 14.103 | +0.61% |
| C 0 | 91.367 / 91.417 | -0.05% | 13.31 / 13.17 | +1.06% | 13.347 / 13.327 | +0.15% |
| C 1 | 86.817 / 86.900 | -0.10% | 13.89 / 14.20 | **-2.18%** | 14.197 / 14.333 | -0.95% |
| D 0 | 91.317 / 91.350 | -0.04% | 13.17 / 13.31 | -1.05% | 13.180 / 13.253 | -0.55% |
| D 1 | 86.833 / 86.867 | -0.04% | 14.17 / 14.32 | -1.05% | 14.320 / 14.397 | -0.53% |

Lap time is faster in all 8 cells (0.04% to 0.31%). The straight peak speeds are 62.2 to 68.5 m/s (reference 62.2 to
68.6). **Hairpin criterion (ruling item 1):** applied as written to the best-lap cell, A0 (-2.92%) and C1 (-2.18%) fail the
2% limit and this is recorded as a FAIL of that measure, non-blocking by the ruling (the hairpin minimum lies in the
`w = 0` region, which is bitwise the HEAD law; the lap-to-lap spread is 2% to 4%, so the single-lap measure is
noise-dominated). On the lap mean, the future measure, the worst cell is C1 at -0.95%, inside the 2% limit.

## 5. B2 fixtures v8 (one run)

[Results](phase-4-blue-flag-b2-fixture-results-v8.md). Delivery tick 1388 (yielder at s 2431.6 m; its speed is the
55.5 m/s profile speed, not the 46.8 m/s of v7, which cannot be matched by placement). **6/11 PASS (#2, #5, #6, #9, #10,
#11); #1, #3, #4, #7 FAIL by non-initiation (episodes started 0): `Deferred(Geometry)` already at s 2446.5 m, 55.8 m/s,
then `PasserNotClosing`; #3 does not reach its Avoidance-interruption scenario (the hazard is never spawned); #8 FAIL
as in v7.** Monitors in windows: 0; contacts 0.

## 6. Re-acceptance (scratch runner copy of the TASK-4-9 harness, deleted after; evidence in `target/reaccept-lateral/`)

The scratch runner is the TASK-4-9 runner (24 cars, 3600 s) with the engagement counters summed over cars; the mixed field
uses `variants::mixed_field_params(i)` (A/B/C/D by `i mod 4`) and `attach_variant_racing_lines`. Reference values are the
pre-redesign ones of [TASK-4-9](phase-4-task-4-9-results.md) and [car variation](phase-5-car-variation-results.md).

| | R1 (seed `0x5C00_0001`) | R2 (seed `0x4900_0001`) | Mixed 24-car (seed `0x4900_0001`) |
|---|---|---|---|
| digest | `0x7f20b3ee260064d0` | `0x6563924eded2215a` | `0x154d726d34da0873` |
| criterion 1 integrity | **FAIL**: wheel points > 1 m beyond the limits 825,151 (209,234 car-ticks, worst -196.6 m, car 13, tick 129532); recoveries 0, non-finite 0, Suspect crossings 2 | **FAIL**: 6,792 (3,571 car-ticks, worst -2.15 m, car 2, tick 38752, s 810.5) | **FAIL**: 1,306 (743 car-ticks, worst -2.54 m, car 19, tick 149670, s 2729.1) |
| criterion 2 rear-end outside excluded windows | **FAIL**: 260 ticks (42 runs) | **FAIL**: 425 ticks (65 runs) | **FAIL**: 157 ticks (29 runs) |
| criterion 3, centre gap | 1 violation (longest 116 ticks) | 0 | 0 |
| criterion 3, bumper gap (reported) | 104 (longest 245) | 119 (longest 359) | 105 (longest 236) |
| criterion 4 | **FAIL** (flags 405, episodes started 0; R1 needs >= 1 flag and >= 1 completed Return); attributable contact 0, in-window monitor events 0 | PASS (flags 1, episodes 0; zero episodes is not a failure) | PASS (flags 0) |
| contacts: start-phase / rear-end / side / other [ticks] | 1560 / 287 / 0 / 284 | 1479 / 425 / 0 / 2 | 1354 / 157 / 9 / 45 |
| overtakes (position swaps of near pairs, after the start) | 871 (299 of the 300 listed are passes of the stopped car 13) | 0 | 0 |
| Commit / completed passes / aborts / AbortLate | 84 / 0 / 84 / 0 | 87 / 0 / 87 / 0 | 99 / 0 / 98 / 0 (1 dropped) |
| pre-redesign reference | criteria 1, 2 PASS, centre 0, flags 0 (NO_EXPOSURE), Commit 0 | criteria 1, 2 PASS, centre 0, Commit 0, digest `0xa001cf04f9e6cb7a` | criteria 1, 2 PASS, centre 0, Commit 0, overtake 0 |

Evidence (not a fix, no change made):

- **Rear-end contacts.** Every rear-end contact outside the excluded windows is at the hairpin entry (s 3250 to 3350 m):
  R2 65/65, mixed 29/29, R1 40/42. Examples: R2 tick 5046 cars 13-14 s 3283.3, depth 0.100 m (modes FreeAir/Following);
  mixed tick 5274 cars 16-17 s 3295.4, depth 0.001 m. The cars arrive faster at the braking zone: the
  free-air straight peak is 62 to 69 m/s with the change set (throttle-fix and lateral redesign), against 52 to 57 m/s and a
  full-throttle fraction of 0 on the tree before `bb19dd0` (measured with the same diagnostic). The redesign itself changes
  lap time by at most 0.31% against the throttle-fix reference (section 4).
- **R1 wreck.** After the rear-end contact at the hairpin, car 13 is stopped (v about -1 m/s) at s about 3385 m from tick
  about 10,900 and is passed by the other 23 cars repeatedly (871 swaps); 405 blue flags are issued to it, all episodes
  missed (the flagged passers never get a yield episode); it ends up 196 m beyond the limits at tick 129532.
- **Off-limits wheel events.** The first integrity event in R1 and R2 is the same: car 2 at s about 430 m (R1 tick 6342,
  R2 tick 38332). A dump of R2 car 2 (ticks 38100 to 38400) shows it in a Phase 5 Commit pass (side Left) at 45 to 55 m/s
  with throttle 1.0, track coordinate t going from -1 to -10.2 over 160 m (the right limit is about -9), steering
  -0.03 to -0.08 with a positive yaw rate while it still drifts right: a lateral overshoot of the offset path at
  `w` near 1.
- **R1/R2 TASK-4-9 and the 24-car field are therefore not re-accepted**: criteria 1 and 2 fail in all three fields and
  criterion 4 fails in R1. The pre-redesign values pass.

## 7. S-08 and P5-2c

- **S-08 matrix** (`t_core_task4_7_s08_matrix`, 201 s): stops at the registered non-vacuity gate **N-2** (avoidance off,
  realised collisions: secondary or blocked 50.0%, n = 16, a per-type share below 30%): the harness says to stop and return
  to the Architect. The N-0 speed realisation is 1.000 at straight/braking/corner (n = 36/32/27) and the declared-collision
  straight pool is 16/16. **The throttle-fix reference tree (old lateral law) stops at the same gate with the same numbers**
  (50.0% n = 16; pools 36/34/30), so the stop is not caused by the redesign; the avoidance-on matrix did not run on either
  tree.
- **P5-2c fixture, run 2** (one run, evidence `target/phase5-p5-2c/fixture.log`, run 1 kept as `fixture_run1.log`):
  **FAIL on P1 only** (no completed pass). P2 now holds (min Commit cd_mult 0.880 over 1,351 ticks), P3 (max `heading_add`
  0.0727 rad), P4 (no contact), P5 (AbortLate 0) and P6 (repeatable) hold. Commits 4 (run 1: 0), aborts 4 (all
  AbortedToPressure), passes completed 0; evaluations 9,908: not in tow 4,684 (47%; run 1: 96.6%), gain short 4,900,
  gate T blocked 143, too late 172. Attacker/lead free-air ratio on straights 0.9512 / 0.9998 (run 1: 0.9353 / 0.9994).

## 8. Phase 5 numbers

Commit (R1 / R2 / mixed): 84 / 87 / 99; completed passes 0 in all; aborts 84 / 87 / 98; AbortLate 0. P5-2c: Commit 4,
completed 0, AbortLate 0. Before the redesign the same runs had Commit 0 in R2 and the mixed field (not in tow 96.6% to 98.1%).
Pass attempts now start but none completes; the attempts abort to Pressure.

## 9. Open items for the Opus disposition

1. Re-acceptance criteria 1 and 2 fail in R1, R2 and the mixed field (hairpin-entry rear-end contacts; an off-limits
   lateral overshoot at s about 430 m during a Commit pass).
2. B2 v8: 5/11 fail by non-initiation; the placement-only correction did not reproduce the v7 conditions (the speed
   differs; Geometry is already infeasible at the v7 delivery station).
3. S-08 stops at N-2 on both the redesign and the reference tree.
4. P5-2c run 2: P1 only.
5. Independent Opus audit of the lateral redesign (TODO NEXT).

## 10. After the F-1 lead-deceleration and Commit-span fixes (2026-10-27)

Opus ruling: "Ruling after the F-1 / Commit fixes" in [lateral-controller-redesign.md](lateral-controller-redesign.md).

### 10.1 Re-freeze (commit 8941d41)

Hash-only changes (the behavioural effects were verified by the 60-minute R1/R2/mixed runs; workspace 657 passed, 0
failed, 192 ignored; fmt, clippy `-D warnings`, `git diff --check` clean).

| Test | Previous | New |
|---|---|---|
| B2 v1 `fixture_11` | `0x4caa2075d3846eff` | `0xc811ae8b0fea1f14` (14416495794480357140) |
| B2 v2 to v8 `fixture_11` | `0x98b12850ae8011ff` | `0xb25915785a9b626b` (12851326618338812523) |
| `blue_flag_transport` `frozen_pre_b1_trace`, `a_deferred_maneuver_leaves_the_flagged_trace_unchanged` | `0xc9a23b6e349097ab` | `0x3e092147db7b910f` (4470140697650630927) |
| `blue_flag_transport` `refreshed_signals_reach_the_state_machine_deterministically` | `0x2e00811bc3c9231a` | `0x88b1c0cac0823aab` (9849865837081672363) |
| `task4_4_inactivity` (b) | `0xbe7e_d3f1_051a_97ef` | `0x6c88039ac6861727` |
| `no_signal_golden` `no_signal_avoidance_matches_head` | `0xad6c_69b4_9566_ac2d` | `0xeee7627d153d2dc1` |

B2 v6, v7, v8 fixture #6 are `#[ignore]`d as superseded by v9 (predicates untouched; earlier results are history).

### 10.2 B2 fixtures v9 (a019346 spec, one run)

[Results](phase-4-blue-flag-b2-fixture-results-v9.md): **9 of 11 pass** (#1, #2, #4, #5, #6, #7, #9, #10, #11); #3 and #8
fail. Re-placement from the rule's own geometry window, flag-free (passer 35 m closer for #1/#3/#4/#7 and the delivery at
tick 1300; passer 50 m closer for #6). Initiation now happens in #1, #4, #7 (Outward, Hold, Return, completed), and #6
passes with no Outward before the hairpin exit. **#3 does not reach its Avoidance-interruption scenario**: the episode
completes, but the hazard (the yielder's absolute `t` at the trigger tick, 250 m ahead) lies 4 m beside the outward/hold
path, so Avoidance never becomes active; the hazard geometry was outside the ruling's re-placement list. #8 fails as in v8
(delivery with the passer 3.7 m/s slower).

### 10.3 Mixed-field rear-end touch (tick 60239, cars 16 and 17, s 3292.0, depth 0.028 m): diagnosis, no fix

Method: seed 0x4900_0001, mixed field (variants), scratch runner as before, re-run to tick 60300 (identical digest path:
the touch reproduces at tick 60239, cars 16-17), per-tick trace of both cars and temporary stderr instrumentation of the
Planner and the Engagement exit setup (reverted; diff kept in the scratch directory). No source change is kept.

Cars: car 16 is the lead (variant 0, FreeAir), car 17 the follower (variant 1: torque x1.03, Cd x0.95, Cl x0.94, mass
1250 kg; intent Following, **Engagement phase Setup until tick 60109, then Pressure**; the ruling's "not Pressure" presumably
refers to the Driver mode: the Pressure hold applies to Setup too, `in_pressure`). Pressure hold time gap 0.271 s.

| Quantity | Value |
|---|---|
| Straight before the hairpin (ticks 60036 to 60060) | both at 58.4 to 59.5 m/s, centre gap 27.5 m (0.46 s), the follower closes 0.4 to 0.5 m/s; hold `ph_speed` = inf (gap 27.47 m > `g_close` + 5 m = 27.05 m, not binding); Following law not applied (Pressure replaces it), `v_target` 63.3 to 63.6 m/s |
| Lead brake onset | tick 60069 to 60072 at s 3192 to 3194 (v 59.2), brake pedal 0.36 to 0.70, deceleration 19.6 m/s2 (0.33 m/s per tick) at peak, 16.4 m/s2 average to 17.0 m/s at s 3291. Normal hairpin braking: no lock release, no pedal spike, same pedal range (0.5 to 0.7) as the follower |
| Follower brake onset | throttle off at tick 60096 to 60099 at **s 3191**: the same station as the lead's onset (3 m earlier), **24 to 27 ticks (0.4 to 0.45 s) later**, from 60.6 m/s |
| Perception (Planner uses perceived, 0.33 s old state) | perceived relative speed -2.39 m/s at 60096 while the true one is -9.4 m/s; `a_lead` (12-tick history) 7.2 at 60096, 16.6 at 60102, 19.7 at 60108 |
| F-1 | binds from the start (closing) but `v_f1` 64.8 > `v_target` 63.6 until 60096; from 60102 `a_lead` (16.6 to 19.7) >= `a_f` 17.9: `a_net` = floor 0.5, so `v_f1` = perceived lead speed + 0.15 (e.g. 53.9 at v 60.6, tick 60108). It asks for the follower to be at the lead's speed at once; the follower brakes at the same 19 m/s2 as the lead (pedal 0.7), so the relative speed is not recovered |
| Relative speed | 9 to 10 m/s from tick 60120 (true), 7 to 9 m/s until 60239; the centre gap falls 27.4 m (60060), 26.0 (60090), 21.3 (60120), 16.7 (60150), 12.3 (60180), 8.2 (60210), 4.7 (60239) |
| Speed at equal station | follower minus lead: +1.4 m/s at s 3182, +2.3 at 3214 and 3251, +3.5 at 3283 (lead 19.8, follower 24.7) |
| Contact | the follower's brake pedal falls to 0.33 as the hairpin turn-in loads the tyres (steer -0.09 rad, q -2.3 m; planned `a_f` 11 m/s2): 22.0 m/s at tick 60239 against its own `v_target` 15.4 m/s; the lead releases at tick 60239 (v 17.5 and accelerating from 60240) while the follower is still at 22.0 m/s: 4.7 m centre gap = body length |

**Cause.** Both cars brake at the same station with the same deceleration; the follower at a Pressure hold gap of 0.46 s
starts 0.4 s later, so its time offset to the lead persists through the whole braking: the gap loss is about
`h * (v_entry - v_corner)` = 0.4 s x (59 - 17 m/s) = 17 m, measured 22.7 m (27.4 to 4.7 m). The engagement already measures
this: `c_corner` = 6.76 m/s (mean closing speed in Pressure corners with the hold not binding, last 20 s) and the corner's
`t_corner` = 3.2 s, i.e. an extra hold gap `c_corner * t_corner` = 21.6 m, almost exactly the loss. But the extra gap is never requested here
(`g_exit_extra` 0.00 throughout), for two reasons found by instrumentation:

1. `engagement.rs:1720` (`exit_setup`): `exit_extra = c_corner * t_corner` is set only `if leads_to_pass_straight`; the
   hairpin exit (s 3308 to 3311) leads to no pass straight (`leads_to_pass_straight` = false on every tick).
2. `engagement.rs:1702` (`exit_setup`): `corner_run(...)` returns `None` until the profile decreases at the perceived
   station (first `Some` at tick 60110, s 3186), i.e. after the braking has started; a gap cannot open during the braking
   (both cars at the pedal limit), so the extra gap would have to be in force on the straight before the braking point.

Contributing: `planner.rs:746` (pressure hold replaces the Following law in Setup/Pressure, so the follower's `v_target`
is not limited to the lead's speed on the straight), and the F-1 `a_net` floor (`planner.rs:935`: `a_f - a_lead` < 0.5 when the
lead brakes harder than the follower plans, so F-1 cannot demand more than "the lead's speed at once").

**Minimal fix candidate (not applied; an Engagement contract change, Opus decision):** (a) request the extra hold gap
`c_corner * t_corner` for every corner the Pressure/Setup car approaches (drop the `leads_to_pass_straight` gate for the
extra gap; keep it for the exit-setup pass logic), and (b) apply it from a look-ahead before the corner's braking point,
`corner_run` evaluated at `s + v * t_open` with `t_open` the time the P hold needs to open the extra gap (to be sized in the contract:
the P hold opens a 21.6 m gap error over a few seconds), not at the perceived station. Predicted effect on this event: hold gap 27.4 m + 21.6 m
= 49 m before the braking point, so the 22.7 m loss leaves about 26 m. Cost: more standoff in Pressure before every
corner (less attempt pressure; pass straights are untouched when exit setup already applies); the digests of every
Pressure run change. Verification plan: re-run mixed to tick 60300 (contact at 60239 absent, min centre gap > 6 m), then the
three 60-minute runs (criteria 1 to 4), B2 v9 and the P5-2c fixture.

## 11. Open items for the Opus disposition (updates section 9)

1. Opus ruling on the mixed-field touch (candidate in 10.3), then the independent audit of the whole controller and
   Engagement change set (including the w = 1 light-damping mismatch).
2. B2 v9: #3 (hazard placement relative to the yielder's path) and #8 (seam delivery with a slower passer) remain open
   fixture-design items.
3. S-08 N-2 stop and P5-2c run 2 (P1 only) as in section 9.

## 12. After the corner-gap amendment (Phase 5 Amendment 8 and refinement, 2026-10-27)

Opus: [Amendment 8 and refinement](phase-5-engagement.md). Implementation commit 2a38a07: the extra hold gap
`c_corner t_corner` for every corner (no `leads_to_pass_straight` gate), with `t_corner` the largest over the current
corner run and every run whose start lies in `[s, s + v T_OPEN]` (`T_OPEN` = 2.0 s), rising at once and falling at most
2.0 m/s (state per engagement, reset when Pressure was not stepped on the previous tick). The first single-point version
flapped between 18.5 m and 27.4 m at the junction of adjacent runs and broke the zero-tolerance grid test
(`t_core_grid_b1_full_grid_start_one_lap_zero_corridor_deviation`); with the refinement that test passes unchanged.

### 12.1 Re-freeze (hash only; the value was confirmed by running the test before it was changed)

Workspace `cargo test --release --workspace --no-fail-fast`: one failure, `task4_4_inactivity` scenario (b); all
behavioural assertions pass unchanged (grid_spawn zero-tolerance included). fmt, clippy `-D warnings` and
`git diff --check` clean; sim-driver engagement unit tests 93 passed (4 new: span maximum against an independent
brute force over the whole lap, no flap across adjacent runs with the 2.0 m/s limit, release at exactly 2.0 m/s, rise at
once when the span reaches a corner).

| Test | Previous | New |
|---|---|---|
| `task4_4_inactivity` (b) | `0x6c88039ac6861727` (7820504716219389735) | `0xf37f22b70e88319f` (17545780842876907935) |

B2 fixture 11 (`0xb25915785a9b626b`), the transport traces and `no_signal_golden` are unchanged.

### 12.2 B2 fixtures v10 (10a1bb4 spec, one run)

[Results](phase-4-blue-flag-b2-fixture-results-v10.md): **10 of 11 pass**; #3 now passes (hazard on the yielder's
candidate lane: Avoidance interruption 1, settling 1, episode completed); **#8 fails**: the realised pass ends 180 m before
the seam (the passer gains 10 m/s to 26 m/s on the capped yielder), although the passer is closing at the delivery and
the rule's `s_r`/`s_dead` lie past the seam. Monitors clean in every fixture.

### 12.3 Re-acceptance (scratch runner copy of the TASK-4-9 harness, deleted after; evidence in `target/reaccept-a8/`)

24 cars, 3600 s; mixed field = `variants::mixed_field_params`; seeds R1 `0x5C00_0001`, R2 and mixed `0x4900_0001`. The
scratch runner reports in addition the centre gap of Pressure followers while the profile is decreasing at their station
(a corner). Reference column: after the F-1 / Commit fixes, before this amendment (section 10).

| | R1 | R2 | Mixed 24-car |
|---|---|---|---|
| digest | `0x40caaca167343197` | `0xe692d56d8241feba` | `0x266c32873a1ca3bb` |
| criterion 1 integrity | PASS | **FAIL**: 3 wheel points beyond the limit by more than 1 m (worst -1.0011 m, car 21, tick 24685, s 280.3; rear-right) | **FAIL**: 14 wheel points (worst -1.0345 m, car 21, tick 30128, s 280.2; ticks 30121 to 30134) |
| criterion 2 rear-end outside excluded windows | PASS (0) | PASS (0) | PASS (0) |
| criterion 3 bumper gap < 6 m for more than 1 s | **FAIL**: 1 interval (car 11 behind 10, tick 5084, s 3269.0, 65 ticks); the centre-gap version: 0 | **FAIL**: 1 interval (car 20 behind 19, tick 33949, s 3330.2, 77 ticks); centre-gap version 0 | PASS (0) |
| criterion 4 | PASS (flags 70, started 2, completed 2) | PASS (flags 68, 2/2) | PASS (flags 50, 5/5) |
| contacts by kind [ticks / runs] | start-phase 1582/120, rear-end 0, side 28/8 (cars 18-19, ticks 5531 to 5589, s 3183 to 3205, excluded), other 0 | start-phase 1022/53, rear-end 0, side 0, other 0 | start-phase 871/49, rear-end 0, side 0, other 2/1 (cars 22-23, tick 17443, s 3306.8, excluded) |
| overtakes after the start | 2 (car 0 passes cars 23 and 22) | 1 | 5 |
| Commit / completed / aborts / AbortLate | 7 / 0 / 7 / 0 | 1 / 0 / 1 / 0 | 10 / 0 / 10 / 0 |
| min centre gap of a Pressure follower in a corner | 8.67 m (tick 5115, car 11 behind 10, s 3266.1); 121 car-ticks below 12 m of 29,694 | 9.20 m (tick 33992, car 20 behind 19, s 3325.5); 47 of 32,601 | 11.87 m (tick 16336, car 9 behind 8, s 3349.7); 3 of 35,209 |
| reference (before this amendment) | criteria 1, 2, 4 PASS, 3 FAIL; Commit 15 | criteria 1 to 4 PASS; Commit 16 | criteria 1, 4 PASS, 2 and 3 FAIL (the tick 60239 touch); Commit 26 |

Evidence (no change made):

- **The target of the amendment is met**: no rear-end contact outside the start-phase windows in any of the three fields,
  and the mixed-field touch is gone (criteria 2 and 3 pass there). Attempts fall (Commit 15/16/26 to 7/1/10); no
  completed pass, as before.
- **Criterion 3 fails in the hairpin for R1 and R2.** The bumper gap is below 6 m for 1.08 s and 1.28 s at s 3269 and
  3330 while the centre gap stays above 6 m (the corrected criterion has 0 violations): followers in Pressure arrive at the
  hairpin at an 8.7 m to 9.2 m centre gap, i.e. a bumper gap of about 4 m to 4.5 m (car length 4.72 m).
- **Criterion 1 fails by 1 mm to 35 mm beyond the 1 m limit** in R2 (3 wheel points) and the mixed field (14 wheel points)
  on the same car (21) at the same place (s 275 to 285, the exit of the last corner onto the main straight), rear-right
  wheel; R1 has 0. No recovery, no non-finite state, no Suspect crossing. Not diagnosed.
- Contacts: all contacts in the three runs are inside the excluded start-phase windows (the early first lap).

### 12.4 Stability specification and P5-2c

- **Stability specification** (`controller_high_speed_lateral_stability_spec`): 22 of 22 cases PASS.
- **P5-2c fixture, run 4** (one run, `target/phase5-p5-2c/fixture_run4.log`; run 3 saved as `fixture_run3.log`, identical
  to run 2 byte for byte): **FAIL on P1 and now also P4.** P1: Commit 1, abort 1 (AbortedToPressure), completions 0
  (commit_not_in_tow 4,906, gain short 2,155, too late 151 of 7,213 evaluations). **P4 NoContact: the two cars overlap at
  tick 9889** in the hairpin (lead s 3289, v 22 m/s at tick 9840, attacker 8.6 m (centre) behind at 29.6 m/s; at tick 9730 the
  attacker, 22.2 m behind, requested an extra gap of 12.97 m with `c_corner` 4.03 m/s and was at 58.6 m/s against the
  lead's 51.3 m/s). Runs 2 and 3 had no contact (P4 held).

### 12.5 Open items for the Opus ruling (updates section 11)

1. The three 60-minute fields do not all pass criteria 1 and 2 (R2 and mixed fail criterion 1 by up to 35 mm; criterion
   3 fails in the hairpin for R1/R2): Opus ruling before the independent audit.
2. P5-2c run 4 has a hairpin contact (P4) that runs 2 and 3 did not: the extra gap is requested (12.97 m) but the
   follower arrives 7.3 m/s faster at a 22 m gap; the late perception of the lead (`gap=None` until 11 m at -20 m/s in the
   grid test) is recorded and unchanged.
3. B2 v10 #8 (seam-spanning episode) is not demonstrable by placement; Stage C reports the count.
4. S-08 N-2 stop as in section 9.

## 13. After the Avoidance latch release and the safe-distance rule (Phase 5 Amendment 9 and second correction, 2026-10-27)

Opus: [Amendment 9, correction and second correction](phase-5-engagement.md). Two commits, one causal variable each:
`8c61886` (the latch release alone, on the previous HEAD) and `b95eb9c` (the responsibility-sensitive safe distance on top).

### 13.1 Commit A: Avoidance latch release (decision.rs)

The Avoidance hold releases the latch when the latched car is entirely behind ego, `ds < -(ego half length + projected
half length of the car)`. A new unit test covers the boundary (alongside, overlapping, just clear, yawed car). Workspace
(`--no-fail-fast`): 708 passed, 1 failed; all behavioural assertions pass unchanged.

| Test | Previous | New |
|---|---|---|
| `no_signal_golden` avoidance | `0xeee7627d153d2dc1` | `0x5191e80f93207c3d` |

Hash only: the scenario (a stopped car at 90 m) now releases the latch once it is passed. B2 fixture 11, the transport
traces, `task4_4_inactivity` and `grid_spawn` are unchanged by commit A alone.

### 13.2 Commit B: safe distance (planner.rs, engagement.rs, driver.rs)

`v_cap^2 = v_lead^2 + 2 a_f (gap - FOLLOW_MIN_GAP - v tau_f)` for an aligned (not laterally clear) Following or Pressure
lead, min-composed with the existing F-1. Workspace: 713 passed, 0 failed after the re-freeze below; before it 15 hash
failures and no behavioural failure (`grid_spawn` passes unchanged, the B2 delivery preconditions pass). fmt, clippy
`-D warnings` and `git diff --check` clean.

| Test | Previous | New |
|---|---|---|
| B2 fixture 11 v1 (`spec.rs`) | `0xc811ae8b0fea1f14` | `0x25db7823282a3dae` |
| B2 fixture 11 v2 to v10 (`spec_v2..v10.rs`) | `0xb25915785a9b626b` | `0xd097ec5b2fef835d` |
| `blue_flag_transport` frozen pre-B1 trace (2 tests) | `0x3e092147db7b910f` | `0xf9b60dc25683ce45` |
| `blue_flag_transport` straight launch | `0x88b1c0cac0823aab` | `0x716da2c1228a1046` |
| `task4_4_inactivity` (b) | `0xf37f22b70e88319f` | `0x0d1f8d39e8bea616` |
| `no_signal_golden` avoidance | `0x5191e80f93207c3d` | `0xe7a91209359f1f78` |

### 13.3 B2 fixtures v10, run 2 (`B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v10-run2`)

**10 of 11 pass; #8 fails as in run 1**: Outward at tick 903 (s 3606.6), Return from tick 1387 (s 3860), the episode
concluded at tick 1573 (s about 3960), 180 m before the seam, `wrap_crossed` false. Monitors in the stop window: 0 violations,
0 contacts in every fixture; smallest limit clearance 0.87 m (#3), then 1.22 m (#10). Evidence in
`target/blue-flag-b2-fixtures-v10-run2/`.

### 13.4 P5-2c run 5 (`P5_WRITE_EVIDENCE=1`, evidence `target/phase5-p5-2c/fixture_run5.log`; runs 1 to 4 kept)

**FAIL on P1 and P2; P4 (no contact) holds** (run 4 had the hairpin contact). Commit 0: 8,011 evaluations, 7,859
`commit_not_in_tow`, 152 too late; Pressure 15,959 ticks, 4 entries, Setup 25 entries, aborts 0. P3, P5, P6 pass.

### 13.5 Re-acceptance (scratch runner copy of the TASK-4-9 harness, deleted after; evidence `target/reaccept-a9/`)

Seeds and fields as in section 12.3. Reference column: section 12.3 (before this change).

| | R1 | R2 | Mixed 24-car |
|---|---|---|---|
| digest | `0x2db6646c40d7973f` (a second full run reproduces it) | `0x0961968a48dd3684` | `0x932c729a904b6ba9` |
| criterion 1 integrity | **FAIL**: 662,034 wheel points beyond the limit by more than 1 m (166,409 car-ticks), 1 Suspect lap crossing; first: car 18, tick 5692, s 3241 (hairpin), then car 2 (tick 159870, worst -113.4 m, s 2787) | **PASS** (0) | **FAIL**: 24 wheel points (worst -1.0929 m, car 21, tick 30032, s 277.2, rear-right; ticks 30020 to 30043) |
| criterion 2 rear-end outside excluded windows | PASS (0) | PASS (0) | PASS (0) |
| criterion 3 bumper gap < 6 m for more than 1 s | FAIL (2 intervals, longest 130 ticks); **centre gap: 0** | FAIL (2 intervals, longest 107 ticks); **centre gap: 0** | PASS (0) |
| criterion 4 | **FAIL**: flags 497, episodes 11/11 (8 ordinary or deadline), attributable contact ticks 114 (15 runs), in-window monitor events 6,265 | PASS (flags 79, 3/3) | PASS (flags 37, 8/8) |
| contacts by kind [ticks / runs] | start-phase 1063/115, rear-end 189/10, side 186/17, other 17/2 (all inside excluded windows); of these 114 ticks are blue-flag attributable | start-phase 961/54, rear-end 0, side 42/6 (cars 19-20, ticks 5639 to 5778, s 3195 to 3235, Avoiding/Avoiding, excluded), other 0 | start-phase 943/54, rear-end 0, side 0, other 0 |
| contact locations (outside the start) | hairpin s 3195 to 3235 (cars 19-20, tick 5722); s 290 to 305 (cars 2-23, 3-23, tick 114048/114120); s 637 to 799 (cars 9-11, 9-13, 9-14, ticks 115754 to 116648); s 2543 to 2584 (cars 1-21, 2-21, ticks 148681 to 148863; rear-end) | hairpin only (above) | none |
| overtakes after the start | 722 (a pile-up of passes in the stuck hairpin queue, e.g. cars 19, 20, 21 pass the stopped car 18 at s 3300) | 5 | 7 |
| Commit / completed / aborts / AbortLate | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 | 1 / 0 / 1 / 0 |
| min centre gap of a Pressure follower in a corner | 0.02 m (tick 8873, car 19 behind 18, s 3292.9; 2,303 of 24,263 car-ticks below 12 m) | 9.97 m (tick 39575, car 21 behind 19, s 3349.7); 18 of 20,603 below 12 m | 13.40 m (tick 34002, car 21 behind 20, s 3349.8); 0 of 28,622 |
| reference (section 12.3) | criteria 1, 2, 4 PASS, 3 FAIL (centre 0); Commit 7 | criteria 2, 4 PASS, 1 and 3 FAIL; Commit 1 | criteria 2, 3, 4 PASS, 1 FAIL; Commit 10 |

Evidence (no change made, no tuning):

- **Criterion 1 in R2 now passes**; the s about 280 excursion remains in the mixed field only (24 points, up to 1.09 m).
  Rear-end contacts outside the excluded windows are 0 in all three fields (criterion 2 PASS).
- **R1 regressed with commit B** (not with commit A). At tick 5690 on the commit A tree car 18 is in FreeAir at t -5.6,
  15.6 m/s and criterion 1 passes through tick 5800. On the commit B tree cars 17 to 20 enter the hairpin in a chain
  of Avoiding states (gaps 15 to 25 m at 27 to 37 m/s); car 17 brakes from 27 to 6 m/s, car 18 runs to t -8.2 (beyond
  the limit) and stops (v 0) at s 3242 from tick 5692; the flag authority later issues episodes to the cars queued
  behind it (e.g. tick 9364, car 18 itself at v -0.9). Car 2 reaches t -116 m at s 2781 (v about 2 m/s, FreeAir,
  stationary off the track) before tick 159700. The attributable blue-flag contacts at s 2543 to 2584 are a BlueFlag
  Hold lane (car 21, t -7.9 to -8.4, 23 to 25 m/s) with car 1 (Avoiding, 34 to 29 m/s, gap 1 m). R2 and the mixed field
  do not show the hairpin chain. The mechanism inside the hairpin chain is not proven (only the attribution to commit B
  and the sequence are recorded).
- **Criterion 3**: the centre-gap version has 0 violations in all three fields; the bumper version fails in R1 and R2 as before.
- **The s about 280 excursion (mixed, car 21)**, diagnosed without a change (the requested item 2): car 21 is an
  Engagement attacker (Following, gap about 30 m) whose Engagement-owned alignment path sweeps it from t +3 (s 154) to
  t -7.5 (s 238) at 43 m/s, a lateral speed of about 6.7 m/s, towards the lead's line next to the right limit. At about tick
  29975 the opponent is dropped (gap 112 m, FreeAir) and the path becomes a Scenario-owned settling that starts
  from t -7.5 with the outward lateral velocity. The target t is clamped to -8.0 (limit -9.0 with a 1.0 m clearance), but the
  car reaches t -9.21 (a tracking overshoot of about 1.3 m beyond the clamped target), so the rear-right wheel is 1.09 m
  beyond the limit from s 268 to 285. In R2 the sweep ends earlier or does not occur. Fix candidates (not applied, not
  tested): (a) bound the lateral rate of an Engagement alignment path at high speed (a longer transition), (b)
  clamp the Engagement and settling target with an extra clearance that grows with the lateral speed at the release.
- **Open items**: R1 criteria 1 and 4 fail (a hairpin jam on the commit B tree); the mixed field criterion 1 fails by 0.09 m
  through the Engagement sweep; the P5-2c fixture still fails P1/P2 (Commit never reached, 98% outside the tow) but P4 holds.
