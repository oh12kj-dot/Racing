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
