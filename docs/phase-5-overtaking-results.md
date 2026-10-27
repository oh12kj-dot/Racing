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
