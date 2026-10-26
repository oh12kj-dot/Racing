# Controller throttle law: results record (Amendment 2 search, STOPPED)

2026-10-26. Record of the Amendment 2 search in `docs/controller-throttle-law.md`.
**Outcome: STOP RULE.** No configuration in (a) + (b) + (c) meets the stability
specification, so nothing was committed except the spec addition (aad62f9) and this
document. `controller.rs` / `planner.rs` are left as the uncommitted throttle fix only
(114 insertions, 7 deletions); `lateral.rs` is untouched. The re-acceptance (free-air
table, TASK-4-9, B2 v7 run 5, S-08, P5-2c run 2, mixed race) was **not** run, because it is
defined for a passing configuration.

## 1. Spec addition (aad62f9, committed before any change)

`controller_high_speed_stability.rs` gained one `Case::Settle` per v in {50, 60} m/s. It
reproduces the fixture_03 excitation with the production `Driver`, with no injected path or
steering (details in the test module docs):

- start s = 300 m on the reference at the held speed; a blue-flag signal is fed every tick;
  a fabricated passer (car 1, 25 m behind, +1 m/s) makes the production yielding machine
  start an Outward `OffsetPath` (148 m at 60 m/s);
- 30 ticks after the first Outward tick a stationary car 2 appears 250 m ahead on the lane
  the Outward path plans for that station, so Avoidance interrupts the path with an R5B
  settling. The first registered pair is chosen (span 0.25 L: 37 m at 60 m/s, 32 m in
  fixture_03), and a new `OffsetPath` follows;
- criteria 1, 3, 4 as written; criterion 2 (overshoot) is the excess of the realised `t`
  beyond the target of the path active at that sample, in that path's direction of motion
  (the settling terminal offset, then the following path's target), from the settling on.
  `t0` = end of the settling. Planned `t` is the active path's. The 70 m/s criteria are
  unchanged.

Fidelity note. The reproduction does **not** spin on the pre-fix tree at 50 or 60 m/s (yaw
amplitudes decrease; `slip_max` 0.066 / 0.074 rad). fixture_03 does: it accelerates at
0.8 to 1.0 throttle during the manoeuvre (see section 4), while the spec holds speed with a
P+I law. So the settle cases test the lateral loop under the settling excitation, not the
power-on coupling.

## 2. Spec results on the throttle-fix-only tree

22 cases (20 previous + 2 settle). Failing: 6/22.

| case | failing criterion |
|---|---|
| 50 settle | overshoot 0.899 m |
| 60 step+2.0 excited | overshoot 0.763 m |
| 60 settle | overshoot 1.142 m |
| 70 step+2.0 | overshoot 0.548 m, tracking 0.376 m |
| 70 step+2.0 excited | divergence, overshoot 1.256 m, tracking, slip 0.168 rad |
| 70 step-2.0 excited | divergence, overshoot 0.507 m, tracking, spin (slip 1.46 rad) |

B2 v7 fixture_03: FAIL, minimum limit clearance -0.240 m (tick 4471, s 503.7); the yaw
rate grows 0.5 to 2.1 rad/s after the settling (diag trace).

## 3. Configurations tried (spec result and fixture_03 observed afterwards)

All search hooks were temporary env-var reads (removed). `slope` = rise of the preview time
in s per m/s above 45 m/s (`T(v) = 0.45 + slope·(v−45)⁺`); `LOOKAHEAD_MAX_M` was raised to
120 m so it never binds. (b) = multipliers on the 48-to-60-to-70 m/s fall-off of
`K_HEADING` (H) and `K_YAW_DAMP` (Y), linear between nodes.

| configuration | spec fails | fixture_03 clearance |
|---|---|---|
| baseline (throttle fix only) | 6/22 | -0.240 FAIL |
| (a) slope 0.0025 | 8/22 | -0.045 FAIL |
| (a) slope 0.005 | 9/22 | -0.224 FAIL |
| (a) slope 0.0075 | 10/22 | -0.057 FAIL |
| (a) slope 0.01 | 10/22 | -0.010 FAIL |
| (a) slope 0.015 | 11/22 | +0.912, outcome FAIL |
| (a) slope 0.02 | 11/22 | +0.631, outcome FAIL |
| (a) slope 0.03 | 11/22 | -0.019 FAIL |
| (a) slope 0.04 | 12/22 | PASS |
| (a, outside the allowed direction) slope -0.005 (shorter preview) | 5/22 | -0.116 FAIL |
| (b) schedule A: H 1.0 / 1.1, Y 0.8 / 0.72 at 60 / 70 (previous best) | 3/22 (50 settle, 60 settle, 70 step+2.0 excited) | -0.170 FAIL |
| (a)+(b) schedule A + slope 0.0025 / 0.005 / 0.01 / 0.02 | 8 / 7 / 8 / 10 of 22 | -0.077 / -0.091 / -0.109 / -0.232 FAIL |
| (c) settling span >= 0.5 s·v alone | 6/22 (identical to baseline) | -0.240 (bitwise identical) |
| (c) + (b) schedule A | 3/22 (identical to (b)) | -0.170 |

Searches: 1,500 random gains-only samples (best 3 failing cases, the same three as
schedule A); 3,000 random (a)+(b) samples (slope 0 to 0.03, H, Y at 60 / 70 in 0.5 to 1.6 /
0.3 to 1.2, fall-off start 45 or 48; best 4 failing cases); two local searches started from
schedule A. The 62 of the 3,000 samples with fixture_03 PASS (slope 0.005 to 0.03) each
fail at least 10 of 22 spec cases. **No sample passes the spec.** The two local searches had
fixture_03 in their objective; they are exploratory, were not used to select anything, and
are recorded only because they show the clearance can be pushed to about -0.0001 m without
passing the spec (70 m/s excited: overshoot 0.68 m, tracking 0.338 m). Outcome-tuning is
excluded by Amendment 1 item 2, so no configuration was selected from them.

(c) is inert for these cases: the registered shortest spans are 32 m at about 50 m/s
(0.63 s), 37 m at 60 m/s (0.62 s), already above 0.5 s·v, so no pair is rejected and the
run is bitwise identical to the base.

## 4. Findings (evidence)

1. **Preview rise hurts.** Every slope above 0.002 increases the failing count (6 to 12 of
   22) and breaks the 60 and 70 m/s heading cases; a shorter preview helps. The structural
   hypothesis of Amendment 2 (a) is not supported by the spec.
2. **Settle overshoot is insensitive to every allowed lever.** Across all rows above the
   50 / 60 m/s overshoot stays at 0.90 / 1.12 to 1.30 m. Even at 40 m/s (a speed where the
   spec's other cases pass) the same case shows 0.76 m, and at 30 m/s the case never reaches a
   settling (the transition end is not reached). This is the realised lateral position running past a settling terminal that the
   plan reaches within about 0.7 s (a tracking-lag effect), not a stability margin. As
   written, criterion 2 for the settle case cannot be met by any gain or preview setting.
   It does not change the verdict: schedule A (the best gains-only result) also fails
   `70 step+2.0 excited` (overshoot 0.571 m), so the spec fails even if criterion 2 of the
   settle cases is ignored.
3. **fixture_03's divergence is power-on dependent.** Diagnostic (temporary
   `throttle_raw.min(cap)` after the existing caps, fixture_03 only, outside the allowed
   levers, removed): minimum limit clearance -0.240 m at cap 1.0, -0.010 m at 0.8,
   +2.113 m at 0.6 (the wheel-out disappears, the yaw rate stays bounded). The existing
   `traction_throttle_cap` evaluates the lateral load from the reference path curvature
   only (`v²·|κ_traj|`, about 0 on this straight), so a lateral manoeuvre at 0.9 to 1.0
   throttle is not limited. This is consistent with Amendment 1's note that speed decides
   (the car is accelerating through 51 to 53 m/s) and with the spec reproduction not
   spinning at a held 60 m/s.

## 5. Re-freeze table, behavioural results, re-acceptance

Not produced (no passing configuration; the working tree was not run through the workspace
as a commit candidate). The previous re-freeze values in `TODO.md` / `HANDOFF.md` are
unchanged.

## 6. Options for the Opus ruling (not decided here)

- Add a lateral-load term to the throttle's traction limit (use the Planner's lateral
  offset path curvature or the measured yaw-rate / lateral acceleration in
  `traction_throttle_cap`). Evidence for: finding 3. It is a controller change outside the
  Amendment 2 list.
- Redefine criterion 2 of the settle case (finding 2) and the 70 m/s excited case
  separately from the stability question.
- Lower-speed vehicle class, or revert the throttle fix (Amendment 2 item 3).

---

# Amendment 3 item 1: results (STOP RULE again)

2026-10-26. Implemented as specified in `docs/controller-throttle-law.md` Amendment 3 (with
its "Correction"), run on top of the uncommitted throttle fix, then reverted (see the end).
**Outcome: STOP RULE.** No configuration passes the spec, so only this record is committed;
`controller.rs` / `planner.rs` are left as the throttle fix only (uncommitted, 114 / 7).

## 7. The change that was tested

`traction_throttle_cap(speed, kappa_path, yaw_rate, mu_s)`: parameter renamed
`kappa_traj` to `kappa_path`; the lateral term subtracted from the rear axle is
`a_lat = max(v²·|kappa_path|, |v·r|)` with `r = stabilise.yaw_rate`, the same perceived
self (short stabilise delay) that already supplies the cap's `speed`. The call passes
the `kappa_path` it already passed. Everything else is unchanged. Unit tests added
(`controller::traction_cap_tests`, 3 tests, all pass): the cap equals the old formula
exactly when `|v·r| <= v²|kappa|` (r = 0, ±0.5·v·kappa, ±v·kappa); the cap is non-increasing in
`|r|`, sign-symmetric, strictly lower for large `|r|`, and never above the old cap; the
`max` helper (including negative speed clamped to 0). The patch is not committed (the stop
rule keeps the tree at the throttle fix only).

## 8. Spec, item 1 alone (22 cases, 6 fail)

Identical to the throttle-fix-only tree, value for value (overshoot 0.899 / 0.763 / 1.142 /
0.548 / 1.256 / 0.507 m, tracking 0.376 / 0.489 m, slip 0.168 / 1.460 rad). The spec holds
the speed with a P+I law at part throttle, so the traction cap (a throttle upper bound at
full-throttle demand) never binds in it: the spec result is **bitwise independent of item 1**.
That is why every spec result of the Amendment 2 search (section 3) carries over to this
configuration unchanged; the table below re-ran a sample to confirm it.

| case | result | failing criterion (value) |
|---|---|---|
| 40 step+2.0 / step-2.0 / head+0.05 / step+2.0 excited / step-2.0 excited | PASS (5) | |
| 50 step+2.0 / step-2.0 / head+0.05 / step+2.0 excited / step-2.0 excited | PASS (5) | |
| 50 settle | FAIL | overshoot 0.899 m |
| 60 step+2.0 / step-2.0 / head+0.05 / step-2.0 excited | PASS (4) | |
| 60 step+2.0 excited | FAIL | overshoot 0.763 m |
| 60 settle | FAIL | overshoot 1.142 m |
| 70 step+2.0 | FAIL | overshoot 0.548 m, tracking 0.376 m |
| 70 step-2.0 / head+0.05 | PASS (2) | |
| 70 step+2.0 excited | FAIL | divergence (amps 0.631 to 1.250), overshoot 1.256 m, tracking 0.489 m, slip 0.168 rad |
| 70 step-2.0 excited | FAIL | divergence (amps 0.762 to 2.421), overshoot 0.507 m, tracking 5.2 m, spin (slip 1.460 rad) |

Item 3 does not apply: the settle criterion 2 is not the only failing criterion (the
70 m/s cases and `60 step+2.0 excited` fail at criteria that item 3 does not cover and the
70 m/s criteria stay unrelaxed).

## 9. B2 v7 fixture_03 with item 1

Before (throttle fix only): FAIL, minimum limit clearance -0.240 m at tick 4471 (s 503.7),
yaw rate growing 0.5 to 2.1 rad/s after the settling.

After item 1: **still FAIL**, but the divergence is gone and the failure moved. Stop condition
at tick 5202 (s 1017.8, state Return): `wheel_out_of_limits = 1`, **minimum limit clearance
-0.0029 m**. In the diag trace (tick 4253-4553) the yaw-rate peaks now decay (about 0.68,
0.53, 0.46, 0.34 rad/s per half-cycle, speed 49-52 m/s, throttle limited to about 0.57
while the oscillation is active) instead of growing. The remaining 2.9 mm is a later
single wheel-out of the Return state about 540 m after the manoeuvre; the cause was not
investigated (outside the bounded task).

## 10. Amendment 2 levers on top of item 1

Spec results are those of section 8 plus the lever (the spec ignores item 1, section 8);
fixture_03 observed with item 1 active. Temporary env-var hooks (removed). `slope` as in
section 3 (`T(v) = 0.45 + slope·(v-45)⁺`, clamp 120 m); schedule A = multipliers on
`K_HEADING` 1.0 / 1.1 and `K_YAW_DAMP` 0.8 / 0.72 at 60 / 70 m/s, linear from 1.0 at 48.

| configuration | spec fails | fixture_03 |
|---|---|---|
| item 1 alone | 6/22 | -0.0029 m FAIL |
| (a) slope 0.0025 | 7/22 | -0.0010 m FAIL |
| (a) slope 0.005 | 9/22 | PASS |
| (a) slope 0.01 | 9/22 | -0.0238 m FAIL |
| (b) schedule A | 3/22 (50 settle, 60 settle, 70 step+2.0 excited) | FAIL (no Avoidance interruption: the scenario does not arise) |
| (a)+(b) schedule A + slope 0.005 | 7/22 | PASS (+1.127 m) |

(The slope counts differ by one from section 3 for 0.0025 (8 there) and 0.01 (10 there);
the two hooks are slightly different implementations of the same formula, and the search was
not repeated.) The only configuration that passes the 70 m/s excited case does not exist:
every row fails the spec, as in the Amendment 2 search (3,000 random samples of (a)+(b) with
no pass; the spec is independent of item 1). (c) is inert (section 3). No configuration
meets the spec.

## 11. Workspace with item 1 (not a commit candidate)

`cargo test --release --workspace --no-fail-fast`, item 1 on the throttle fix. Failures are
only: B2 v7 fixture_03 (above) and the frozen-hash tests: `fixture_11` in each of
`blue_flag_b2_fixtures`, `_v2` to `_v7`, `blue_flag_transport` (`frozen_pre_b1_trace`,
`a_deferred_maneuver_leaves_the_flagged_trace_unchanged`,
`refreshed_signals_reach_the_state_machine_deterministically`), `task4_4_inactivity`
(`t_core_task4_4_p1_offline_inactivity_matches_pristine_hash`) and `no_signal_golden`
(`no_signal_avoidance_matches_head`). All of the hash failures are re-freeze items. The
re-freeze table was not produced (no commit); re-acceptance was not run.

## 12. State left behind

- Commit: this document only.
- `controller.rs` / `planner.rs`: the throttle fix only, uncommitted (114 insertions,
  7 deletions), item 1 removed. The item 1 version of `controller.rs` is kept outside
  the repo at the session scratchpad (`controller_item1_full.rs`, not part of the repository).
- `crates/sim-core/tests/diag_b2_fx3_highspeed.rs` kept untracked (diagnostic).

## 13. Options for the Opus ruling (not decided here)

- The throttle cap now removes the fixture_03 divergence (growth to decay, -0.240 to
  -0.0029 m). The remaining -2.9 mm is a different, later event (Return state at s 1017.8).
  Opus may rule on whether it is investigated as a separate cause or accepted as a
  fixture-level result.
- The spec cannot pass with the allowed levers; the 70 m/s excited cases and the
  60 m/s excited / settle overshoot depend on the structure of the lateral loop, not on the
  throttle. Options: redefine the spec criteria or its excitation for those cases, a
  lower-speed vehicle class, or revert the throttle fix.
