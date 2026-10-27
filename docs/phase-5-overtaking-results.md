# Phase 5 overtaking: results

## P5-A2 lateral robustness (audit N8): FAIL, stopped

2026-10-27. Tests are in `crates/sim-driver/src/lateral_control.rs` (the robustness check,
committed `#[ignore]`d because it fails) and
`crates/sim-core/tests/controller_high_speed_stability.rs` (the large-step cases). No gain,
weight or model change was made.

**Robustness design check** (7-state plant `[e_y, e_y', e_psi, e_psi', delta, F_f, F_r]` with
separate front and rear tyre relaxation `sigma/v`, steering actuator `tau_act` only; nominal
5-state delay-compensated LQR gains, the real `x_hat` prediction, `delta_hat` and input
history; the augmented closed loop of 38 states; specs A-D x precision {0, 0.5, 1} x all 31
grid speeds 5-80 m/s x cornering stiffness x{0.6, 0.7, 0.8, 0.9, 1.0}; poles with
`|z| < 0.2` are the delay-line zero cluster and are excluded):

| stiffness | worst zeta (all poles) | at | worst zeta, v>=40 | worst zeta, poles `|z|>=0.7` only |
|---|---|---|---|---|
| x0.6 | 0.3365 | c p=1 v=80 | 0.3365 | 0.3458 |
| x0.7 | 0.3459 | c p=1 v=52.5 | 0.3459 | 0.3942 |
| x0.8 | 0.3498 | c p=1 v=45 | 0.3498 | 0.3958 |
| x0.9 | 0.3523 | c p=1 v=42.5 | 0.3523 | 0.3730 |
| x1.0 | 0.3106 | c p=1 v=80 | 0.3106 | 0.3537 |

Required `zeta >= 0.45`. 1828 of 1860 cases fail; the loop stays stable (max `|z|` 0.9909).
The nominal 5-state design check is unchanged (worst zeta 0.636).

Validation of the check itself: the eigenvalue solver recovers known roots; with the plant set
to the 5-state nominal the augmented system reproduces the `Phi - Gamma K` poles (+ the
`delta_hat` real pole + the zero cluster); and with `sigma -> 1e-3` the 7-state result equals the
nominal one (for example c v=80 p=1: 0.678 vs 0.677). So the deficit comes from the front/rear
split of the relaxation (`sigma` = 0.3 m) that the lumped `sigma/v` lag in the 5-state design
model does not represent, including at stiffness x1.0. The low-zeta poles are a fast pair
(`|z|` 0.34-0.46, wn 120-180 rad/s) and, at low speed (v=5, p=0), a slower pair (`|z|` 0.86,
wn 22-25 rad/s, zeta 0.35-0.40).

**Large-step spec cases** (4 m and 6 m, both signs, 50 and 60 m/s, clean start, criteria
unchanged): all 8 PASS (overshoot 0.13-0.31 m, tracking error 0.02-0.21 m, body slip at most
0.070 rad, no wheel out). The whole 30-case spec passes.

The contract stop rule applies: the lateral model is revised by Opus before any attack move at
speed. Side clearance (P5-A1) was not started.

## P5-A2 ruling items 1 and 2: seven-state LQR design: FAIL, stopped

2026-10-27. Nothing was committed to the controller: the design was implemented and evaluated in the
working tree and then reverted (patch kept outside the repo). No simulation was run for weight selection.

**Item 1 (design on `[e_y, e_y', e_psi, e_psi', delta, xi_f, xi_r]`).** `xi = F/C_alpha` is the relaxed
axle slip angle (`xi' = (v/sigma)(alpha - xi)`, front and rear separately); the actuator is `tau_act` only; the
5-tick predictor uses `K*Phi^d`; the controller estimates `xi_hat` with the exact discrete model rows
(`Phi_xi`, `Gamma_xi`) from the delayed measured states, `delta_hat` and its own inputs. Q is unchanged on the
first four states and 0 on the rest; R is unchanged. Unit checks passed (the augmented loop reproduces the
`Phi - Gamma*K` poles plus the estimator modes; `xi_hat` equals the true `xi` on the nominal plant).

| criterion | result |
|---|---|
| robust zeta (x0.6 / 0.7 / 0.8 / 0.9 / 1.0), all grid speeds | 0.319 / 0.336 / 0.359 / 0.365 / 0.347 (required 0.45) |
| robust zeta, v >= 40 only | 0.319 / 0.336 / 0.359 / 0.398 / 0.638 |
| nominal zeta, all grid speeds | 0.3465 at v = 5 (required 0.6); v >= 40: 0.638 |
| max abs(z) | 0.9912 (stable) |

At v = 5 the open-loop plant has two tyre-relaxation pairs (abs(z) 0.87, wn 22-25 rad/s, zeta 0.35-0.37). They
are unchanged in closed loop: the cost does not see them and the input reaches them only through `tau_act`.
Weights on delta/xi do not remove them (best nominal zeta over the search below: 0.378).
At v = 80 and stiffness x0.6 the binding poles are the delay-predictor poles (abs(z) 0.42, wn 164, zeta 0.32;
abs(z) 0.50, zeta 0.42) and a slow pair (abs(z) 0.969, wn 5.3, zeta 0.35).

**Item 2 (one re-weighting by the design criterion only).** The search is `weight_search` in the discarded
patch: single-factor sweeps (x0.1 to x100 for each of q_y, q_ydot, q_psi, q_psidot, R: best robust zeta 0.333),
then 1500 log-uniform random samples over all eight weights (q_delta, q_xi_f, q_xi_r allowed to be 0) within
+-2 decades, then coordinate descent on the margin `min(nominal/0.6, robust/0.45, 2*pi/omega_max)`.

- All grid speeds: 0 of 1500 feasible; best margin 0.63 (nominal 0.378, robust 0.288).
- Restricted to v >= 40 m/s (where the table is applied; this is already a change of the criterion): best random
  margin 0.98 (robust 0.441) at R x42 and q_y x0.02; coordinate descent then drives the gains to zero
  (omega_n 0.04-0.07 rad/s, robust zeta 0.84-0.95), which is a null controller, not a design.
- With a lower bound on the slowest mode (v >= 40, baseline slowest omega_n 2.64 rad/s): floor 100% gives robust
  zeta 0.397, 70% gives 0.415, 50% gives 0.416 (all below 0.45, nominal 0.70-0.72).

So the robust zeta >= 0.45 at stiffness x0.6 with a 5-tick delay is reachable only by giving up bandwidth, and
the nominal zeta >= 0.6 at v = 5 is not reachable by any weights. Per the contract (re-weight once, then stop) the
work stopped before the controller wiring, the spec, the workspace run and P5-A1. Needs an Opus ruling on: the
speed domain of the criteria (gains act only at v >= 45), the robust zeta criterion or the stiffness range, or a
different structure (for example a lower-order predictor or a gain-scheduled `K` with explicit robustness).

## P5-A prerequisites: side clearance (N6) and ego prediction with tracking error

2026-10-28, commit `2175d5b`. Both P5-A prerequisites are in. Item 2 (lateral robustness) was accepted for the
nominal grip by the third P5-A2 ruling; grip robustness moved to Phase 7.

**What changed.**

- **Side clearance** (`interaction.rs::side_clearance_target`, wired in `driver.rs` before `planner.update`).
  A car with `|ds| < Σ half lengths + 2 m` is a lateral keep-out. The lateral target keeps
  `|t - t_other| >= Σ yaw-projected half widths + 0.6 m`, on the side the ego is on (`ego_t >= t_other` is left).
  Ego yaw is the perceived heading error. Only the target is clamped, so the Planner enters it through an
  OffsetPath. A target that already satisfies every bound is returned unchanged.
- **Ego prediction with tracking error** (Opus ruling 2026-10-28, `PathCtx::predicted_ego_t`). With an active
  OffsetPath, `t_e(s_c) = t_path(s_c) + e_track * max(0, 1 - Δs/L_conv)`, with `e_track = t_ego - t_path(s_ego)` and
  `L_conv = transition_len(|e_track|)`. On the path (`e_track = 0`) the result is the path value, bitwise. Without
  a path the existing convergence rule is kept literally.
- **Cause of the ruling.** The race-start diagnosis found that a 0.2 to 0.7 m side-clearance path was started while
  P2 was still 2.1 m off the line. The old rule treated P2 as already on the path, put the pole car in its path at
  a negative bumper gap and delayed the launch by about 80 ticks.

**Tests.** New unit tests: the prediction is bitwise the path value on the path, the error decays linearly to the
path off it (including a zero transition length), and the race-start geometry (the pole car is not in P2's path
while P2 is off the new path, and is in it with the ego on the path). The two `race_start` tests pass with their
assertions unchanged. The workspace passes (`--no-fail-fast`). The solo digests are bitwise unchanged
(`no_signal_golden` scenario and capture, `task4_4` (a) and (c)). fmt, `clippy -D warnings` and `diff --check`
are clean.

**Re-frozen multi-car digests** (the only two that changed; the B2 fixtures v1 to v11, the transport and the
other goldens are unchanged):

| digest | before | after |
|---|---|---|
| `task4_4_inactivity` (b) | `0x8f2aaf4bbd4456f4` | `0x3c46d9c498c4547e` |
| `no_signal_golden` avoidance (stopped car 90 m, 2 cars) | `0xe8ff07a852fc2b2a` | `0x944686d1f2c1b5d6` |

**TASK-4-9 R1, R2 and the mixed field** (scratch runner, untracked and deleted: the registered harness plus the
`mixed` option, the deadlock monitor and the Pressure counters; criteria and metric code unchanged; 216,000 ticks,
24 cars, blue flags wired; seeds R1 `0x5C00_0001`, R2 and mixed `0x4900_0001`). Evidence
`target/s5-p5a/{r1,r2,mixed}.{summary.txt,log,digest}`.

| | R1 | R2 | Mixed |
|---|---|---|---|
| digest | `0xe4be138f5ca63b89` | `0xe0df14afad79c7f3` | `0xa6bc98af5e00cae9` |
| 1 integrity | PASS | PASS | PASS |
| 2 rear-end outside excluded windows | PASS (0 ticks) | PASS (0) | PASS (0) |
| 3 bunching, centre gap | PASS (0 violations) | PASS (0) | PASS (0) |
| 4 blue flag | `NO_EXPOSURE` (flags 32, started 0; the accepted S3 note) | PASS (flags 31, started 0) | PASS (flags 29, started 0) |
| deadlock (< 2 m/s for > 300 ticks, on track, not held) | 0; slowest 10.45 m/s at s 3340.5 | 0; 10.92 m/s | 0; 11.86 m/s |
| contacts, all kinds (start phase / rear-end / side / other) | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 |
| Pressure entries | 214 (car 21: 115, car 2: 56) | 209 (car 21: 124, car 2: 57) | 174 (car 21: 119, car 17: 33) |
| min Pressure-follower bumper gap (>= 2.0 m) | 12.36 m (tick 16778, car 21 behind 20, s 3291.4, `\|dt\|` 5.1 m); 0 ticks below 2.0 | 12.83 m (`\|dt\|` 5.3 m) | 9.40 m (tick 3959, car 21 behind 20, s 1897.7, `\|dt\|` 1.9 m) |
| overtakes | 0 | 0 | 0 |
| laps per car / retirements | 40 to 41 / 0 | 40 to 41 / 0 | 40 to 41 / 0 |

Start-phase contacts: the ADR-0011 audit runs had 344 / 273 / 278 ticks (R1 / R2 / mixed, side axis, depth below
0.03 m, inside the excluded window); with side clearance there are none in any run. Blue flags are issued (32 / 31 /
29) but none reaches Outward (`PasserNotClosing` dominant, about 52,000 R1 ticks), the unchanged S3 pattern.
Overtakes stay 0: no attack behaviour exists yet (P5-B).

**B2 fixtures v11** (unchanged runner, `B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v11-p5a`):
10 of 11 PASS, #8 (`start_finish_wrap`) fails as in v10 and v11 (the known fixture limit: `wrap_crossed` false),
0 contacts, 0 monitor events in any window. Fixtures 1 to 7, 9, 10 and 11 pass.

**Deviations.** (1) The no-path branch of `predicted_ego_t` keeps the old convergence rule as written (error measured
against `t_plan(s_c)`, not `t_plan(s_ego)`); the ruling's single formula would differ from it on a curved line, and
the prerequisite is to leave that case unchanged. (2) The TASK-4-9 runner is a scratch copy, as in the ADR-0011
audit, because the registered harness refuses the changed sources; the digests above are current-code digests and
are not re-registered.
