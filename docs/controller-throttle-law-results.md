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
