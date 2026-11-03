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

## P5-B: attack, alongside, complete, abort (2026-10-28)

Implementation `73b5392` (phases `Assess → Pressure → Attack → Alongside → Complete | Abort`, contract items 1 to 6).
Fixtures S-03 and S-04 (spec and runner `20fb7d9`, run once afterwards), then the race-level runs. **Result:
acceptance items 2, 3 and 5 FAIL, and item 4 (S-07) passes only vacuously. No attack ever started, in any run.** No
constant was tuned after any result. Items 1 and 6 hold.

### Implementation (what the contract left open)

`crates/sim-driver/src/attack.rs` (pure geometry) and `engagement.rs` (phases). The Driver arbitrates the lateral
target as Avoidance > BlueFlag > Engagement > Scenario (`PathOwner::Engagement`); the P5-A side clearance still
clamps whatever the owner. Interpretations made before any run:

- **Braking zone** = a run of the reference speed profile that decreases over the 5 m scan step; `s_brake_exit` is the
  end of that run. **Corner exit** = the first station after it from which the reference curvature stays below
  0.002 /m for 30 m. **Inside** = the sign of the curvature at its largest magnitude from the zone start to the exit.
  **Straight** = not in a braking zone and `|kappa| < 0.002`.
- **closing_1s** = mean of `v - v_lead` over the last 60 Assess/Pressure ticks (perceived). Trigger (a) uses it,
  trigger (b) uses `c_corner`; both need `>= 1.0 m/s`. The tow uses the Pressure law's `g_des` (with the extra gap).
- **Gate G (attack)** = `check_geometry` body, denominator and heading gates over the transition and the constant
  offset held **to the corner exit** (the envelope ratio is left to the Planner's offset-path lateral cap).
  **Gate T** = the transition plus the 5 m probe, every car except the latched lead. Both read the same noisy view
  as the Driver.
- The Attack dwell is the time spent in Pressure before the next trigger. The abort station must be ahead of the ego
  at the trigger (an attack that would abort on its first tick is not started). The abort test (neither Complete nor a
  half-car overlap, `ds > sum of half lengths - min half length`) runs at the station and on every later tick. An
  Abort that ends with the lead `sum of half lengths + 2 m` ahead returns by the same checked return as Complete
  (gate T on every car, the lead included), then dwells 3 s; an Abort that ends with the ego `sum of half lengths +
  3 m` ahead is Complete. Suppression by Avoidance/BlueFlag or loss of the opponent/view ends the attack with the
  target released (counted separately: `attacks_suppressed`, `attacks_lost`).
- Unit tests: 14 for the machine (`engagement/attack_tests.rs`, every rule and its negative case) and 6 for the
  geometry (`attack/tests.rs`).

### Workspace and invariants (item 1)

`cargo test --release --workspace --no-fail-fast`: 57 test binaries, no failure; behavioural tests unchanged. Solo
digests bitwise unchanged. **No multi-car digest changed, so there is no re-freeze table** (no attack starts in the
tests that hash multi-car runs). fmt, clippy `-D warnings` and `git diff --check` are clean.

### S-03 and S-04 (items 2, 3, 4), one run each

| | S-03 straight pass (`gt_proto_b` pace 1 vs `gt_proto_c` pace 0, seed `0x5B000003`) | S-04 braking pass (`gt_proto_a` pace 1 vs pace 0, seed `0x5B000004`) |
|---|---|---|
| verdict | **FAIL** | **FAIL** |
| attack episodes (triggers a / b) | 0 (0 / 0) | 0 (0 / 0) |
| completed passes | 0 | 0 |
| contact / contact episodes | none (no overlap tick) | none (0 of 0 episodes; the rate predicate needs at least one) |
| heading_add max | 0.0000 (the engagement never started a path) | 0.0000 |
| S-07 Alongside episodes (reaching a corner) | 0 (0), vacuous | 0 (0), vacuous |
| Pressure entries / ticks | 20 / 6735 | 11 / 7007 |
| `side_blocked_geometry` / `side_blocked_traffic` | **1241 / 0** | **998 / 0** |

Failed predicates: S03-P1 (`PassByTriggerA`), S04-P1 (`PassByTriggerB`) and S04-P2 (`ContactRate`, no episode).
Repeatability, no contact and the lateral predicate hold trivially. Evidence: `target/phase5-p5b/{s03_straight_pass,
s04_braking_pass}.log`.

**Cause (evidence).** The trigger conditions (Pressure, dwell, tow, `closing_1s` or `c_corner`, fresh view, free
Planner) were met 1241 and 998 times, and **every one was refused by gate G over the span to the corner exit**
(`side_blocked_geometry`); gate T was never reached. The racing line of Aoyama runs close to the limits (it keeps only
0.57 m of body clearance above the 1 m margin at its tightest, and `t` is about -6.3 m on the long straight, 0.7 m
from the right limit), and the attack line is a **constant** offset of 2.5 m from it, held through the corner. A
read-only survey over all 506 straight stations that precede a braking zone (offset path to the corner exit at 60 m/s,
lead on its racing line) gives:

| side | passes gate G to the corner exit | first failure before the braking zone | inside the braking zone | after the zone, before the exit |
|---|---|---|---|---|
| left (+t) | 130 | 33 | 68 | 275 |
| right (-t) | 59 | 265 | 84 | 98 |

So gate G over the whole span passes at 26% (left) and 12% (right) of the stations, and the fixtures' Pressure/tow
states (where `closing_1s` or `c_corner` reach 1 m/s) fall at stations where it does not. The constant-offset hold
through the corner is what fails (the racing line is on the inside kerb at the apex and at the exit, so 2.5 m further
in, or out, leaves the limits). Whether "the span to the exit of the next corner" is meant to be shortened (for example
to the abort station, after which the return begins), or the attack line is meant to rejoin the racing line before the
corner, is a design question for Opus. Nothing was changed.

A second observation for the braking pass (b): the abort station `s_brake_exit - L_ret - 5 m` lies before the zone
start whenever the braking point is nearer than about `L_ret` (about 140 m at 60 m/s), so a (b) attack that passes
gate G would have to reach a half-car overlap within roughly the first 60 to 100 m of its pull-out.

### Race level (item 5): TASK-4-9 R1, R2 and mixed (scratch runner, deleted)

Registered harness plus the `mixed` option, the deadlock monitor and the attack counters; criteria unchanged; 216,000
ticks, 24 cars, blue flags wired; seeds R1 `0x5C000001`, R2 and mixed `0x49000001`. The digests are **identical to
the P5-A table**: nothing changed because no car ever attacked.

| | R1 | R2 | Mixed |
|---|---|---|---|
| digest | `0xe4be138f5ca63b89` | `0xe0df14afad79c7f3` | `0xa6bc98af5e00cae9` |
| criteria 1 / 2 / 3 / 4 | PASS x4 (flags 32, started 0) | PASS x4 (flags 31) | PASS x4 (flags 29) |
| deadlock | 0; slowest 10.45 m/s | 0; 10.92 m/s | 0; 11.86 m/s |
| Pressure entries | 214 | 209 | 174 |
| attacks / alongside / completions / aborts | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 |
| `side_blocked_geometry` / traffic | 3003 / 0 | 3481 / 0 | 7006 / 0 |
| overtakes (after start) | **0 (0)** | **0 (0)** | **0 (0)** |
| contacts, all kinds | 0 | 0 | 0 |
| contacts during Attack/Alongside, per Attack episode | n/a (0 episodes) | n/a | n/a |

Item 5 fails on "overtakes after the start phase above 0" (and the 15% predicate has no episode). Criteria 1 to 3 and
the deadlock check pass.

### B2 fixtures v11 (item 6)

Unchanged runner: 10 of 11 (fixtures 1 to 7, 9, 10, 11 pass; #8 is the known fixture limit). No regression.

### Deviations and notes

(1) The abort station must lie ahead at the trigger (a precondition added before any run). (2) Gate T is evaluated
over the transition plus the probe only, not the whole span (a gate T over seconds of constant-speed prediction with
`t^2` uncertainty would refuse almost every state in a 24-car field). (3) The race-level runner is a scratch copy; the
digests are current-code digests, not re-registered. (4) Stop rule: this is the first failure of items 2, 3 and 5;
the cause above is a design question, so an Opus ruling is requested before any amendment.

## P5-B run 2 (Amendment 1 implemented, 2026-10-28)

Implementation `4c41554` (Amendment 1 items 1 to 3). Fixtures S-03 and S-04 re-run once with the preregistered specs
unchanged (`20fb7d9`, evidence `target/phase5-p5b/`), then the race-level runs. **Result: acceptance items 2, 3 and 5
FAIL again, and item 4 (S-07) is again vacuous. This is the second failure of items 2, 3 and 5, so the stop rule
applies: an Opus redesign proposal comes before any further amendment.** No constant was tuned after any result.

### What changed (interpretations made before the run)

- **Attack line = realised path.** `lateral::check_geometry_realised` evaluates gate G on
  `clamp_limits(t_ref + q) - t_ref`, the target the Planner drives. Where the clamp is inactive the path's own
  `(q, q', q'')` are used (bitwise the old values); where it is active they are central differences (2.5 m) of the
  clamped offset. Containment is the clamp itself; the body-clearance (`limit_bounds - 1 m`) test is removed for
  attacks and for the checked return. The offset denominator (`>= 0.5`) and the heading change (`<= 0.15 rad`) hold
  over the span to the corner exit. The curvature/envelope ratio holds over the transition and its 5 m probe at
  `min(v, reference speed)`; beyond it the Planner's offset-path lateral cap sets the speed, as before. Gate T is
  unchanged. The return check uses heading and denominator only.
- **Abort station.** Trigger (b): the braking point (distance to the start of the braking zone). Trigger (a):
  unchanged. After a braking-pass Abort the ego keeps the inside line (`target = offset`) until the corner exit, then
  the checked return runs (it still needs the lead `sum of half lengths + 2 m` ahead, gate T on every car), then the
  3 s dwell.
- Unit tests: gate G on the realised path (containment by the clamp, the heading gate, equality with the plain gate
  where the clamp is inactive, the inside line passing at most straight stations before a corner), and for the machine
  the braking abort station, the half-car rule at it, and the inside-line hold to the corner exit.

### Workspace (item 1) and B2 (item 6)

`cargo test --release --workspace --no-fail-fast`: 57 binaries, no failure; behavioural tests unchanged (two unit tests
of the machine changed only for the removed body gate and a float-equality margin). Solo digests bitwise unchanged.
**No multi-car digest changed, so there is no re-freeze table.** fmt, `clippy -D warnings` and `git diff --check` are
clean. B2 fixtures v11: 10 of 11 (#8 is the known fixture limit), no regression.

### S-03 and S-04 (items 2, 3, 4), run 2

| | S-03 (`gt_proto_b` pace 1 vs `gt_proto_c` pace 0, seed `0x5B000003`) | S-04 (`gt_proto_a` pace 1 vs pace 0, seed `0x5B000004`) |
|---|---|---|
| verdict | **FAIL** (S03-P1 only) | **FAIL** (S04-P1 only) |
| attack episodes (trigger a / b) | 12 (6 / 6) | 8 (3 / 5) |
| Alongside entries | **0** | **0** |
| completed passes | **0** | **0** |
| aborts / attacks_suppressed counter | 9 / 11 | 8 / 8 |
| contact / contact episodes | none | 0 of 8 episodes (rate 0 < 0.15) |
| heading_add max | 0.0900 (limit 0.15) | not gated |
| `side_blocked_geometry` / traffic | 0 / 0 | 61 / 0 |
| Pressure entries | 30 | 23 |

The Amendment did what it was meant to do at the gate: attacks now start (run 1: 0 and 0). They do not become passes.
Per episode, the attack starts with a centre gap of **18 to 56 m** (S-03 30.9 to 52.2 m, S-04 18.0 to 56.5 m; all but
one at least 30 m), because the tow condition is `g_des + 5 m` with the Pressure law's `g_des` (the regulated gap at
60 m/s plus the corner extra gap). The measured closing at the trigger is 1.0 to 4.1 m/s for trigger (a); trigger (b)
fires on the corner closing (`c_corner` 1.0 to 8.8 m/s) while `closing_1s` is between -4.1 and +0.0 m/s. After the
pull-out the ego leaves the lead's path, `v_G` releases, and the gap does not close: the centre gap at the abort is
31.9 to 51.7 m (one hairpin episode: 18.7 m). The Abort comes 0.15 to 4.9 s after the trigger (S-03 episode 1: trigger
tick 1222 with a centre gap of 41.7 m, Abort at tick 1350 with 40.1 m). Closing a gap of 30 m or more at 1 to 4 m/s
takes at least 7 s, so no episode reaches a half-car overlap by its abort station, and none reaches Alongside. The
abort station itself (the braking point for (b)) is not the limiting factor: the gap at the trigger is. Evidence
`target/phase5-p5b/{s03_straight_pass,s04_braking_pass}.log` (`episode N:` lines).

### Race level (item 5), run 2: TASK-4-9 R1, R2, mixed (scratch runner, deleted)

The registered harness plus the `mixed` option, the deadlock monitor and the attack counters; criteria and metric code
unchanged; 216,000 ticks, 24 cars, blue flags wired; seeds R1 `0x5C000001`, R2 and mixed `0x49000001`. The digests
differ from run 1 (attacks now happen).

| | R1 | R2 | Mixed |
|---|---|---|---|
| digest | `0x4b20c949da142c1c` | `0x4f0aafa987b43eb5` | `0xb8c018acbe1c01c0` |
| 1 integrity | **FAIL** (wheel points > 1 m beyond the limits: 606 wheel-ticks, 185 car-ticks) | PASS | PASS |
| 2 rear-end outside excluded windows | PASS (0) | PASS (0) | **FAIL** (34 ticks, 9 runs) |
| 3 bunching | PASS (centre 0) | PASS (centre 0) | **FAIL** (bumper definition: 2 intervals, longest 92 ticks; centre definition 0) |
| 4 blue flag | PASS (flags 25, started 0) | PASS (flags 32, started 0) | **FAIL** (attributable contact 50 ticks, 6 runs) |
| deadlock (< 2 m/s for > 300 ticks) | 0; slowest 12.04 m/s | 0; 10.49 m/s | 0; slowest 3.24 m/s (tick 200011, car 21, s 3297.7, hairpin) |
| Pressure entries | 115 | 203 | 242 |
| attacks (a / b) | 24 (0 / 24) | 40 (1 / 39) | 61 (22 / 39) |
| Alongside / completions / aborts | **0 / 0 / 17** | **0 / 0 / 31** | **0 / 0 / 50** |
| attacks_suppressed counter | 24 | 40 | 61 |
| `side_blocked_geometry` / traffic | 12 / 27 | 51 / 52 | 131 / 109 |
| overtakes (after start) | 2 (2) | 0 (0) | 1 (1) |
| contacts, all kinds (start / rear-end / side / other, ticks) | 0 / 0 / 0 / 7 | 0 / 0 / 0 / 0 | 0 / 34 / 228 / 14 |
| contacts during Attack/Alongside/Complete/Abort | 0 of 24 episodes | 0 of 40 | 0 of 61 |

Item 5 fails: no attack completes, so the overtakes that exist are incidental (R1: car 21 passes car 20 at tick 3402
and car 22 passes car 20 at tick 3583; mixed: car 22 passes car 21 at tick 200134), and criteria 1 (R1) and 2 to 4
(mixed) fail. The 15% contact-rate predicate passes trivially (no contact in any attack phase).

**Race-level regressions (evidence, cause not isolated).**

- R1 criterion 1: car 20 (phase Assess, never in an attack) is at 20 to 25 m/s at s 1550 to 1640 and runs out to
  t = -12 m (worst 4.74 m beyond the limit at tick 3507, s 1622.9) while car 21 and then car 22 pass it. The P5-A
  baseline had no such points and a different field at the same tick (cars 2 and 18 had each made one attack entry
  before tick 3300, so the fields had already diverged). The mechanism is consistent with the P5-A side clearance
  pushing the passed car right while the passer moves back toward its racing line, but this was not isolated.
- Mixed criteria 2 to 4: the rear-end and attributable contacts are between cars 21 and 22 at the hairpin (s 3336 to
  3375). Car 21 is the attacker with 42 attack entries and 34 aborts by tick 151500; at ticks 151500 to 151800 it is in
  Pressure (not in an attack phase) at 6 to 16 m/s at the apex, with car 22 closing from 36 m to 1.5 m in 150 ticks. No
  contact is inside an attack phase, and the P5-A mixed run had none. Whether the repeated pull-out and Abort at hairpin
  braking points (34 aborts for one car) contributes is the question for the redesign.

### Deviations and notes

(1) Gate G's envelope ratio is evaluated over the transition and probe at `min(v, reference speed)`; the return check
omits it (Amendment text: "existing heading, curvature/envelope and denominator gates"). (2) The race runner is a
scratch copy, deleted; its digests are current-code digests, not re-registered. (3) Two diagnostic reruns (R1 to 3,700
ticks, mixed to 152,000 ticks) only printed per-car phases and positions; they are prefixes of the same deterministic
runs and changed no code. (4) Stop rule: this is the second failure of items 2, 3 and 5.

## Run 3 (2026-10-29, PB-2 on the predictive base, commit 95e14bb)

Failure 1 of 2 on the PB-2 base ([Amendment 4](phase-5-overtaking.md#amendment-4-2026-10-29-opus-after-run-3-on-pb-2)).

The workspace was green before the run, including the zero-tolerance grid test. Amendment 3 needed no hash
re-freeze.

**Fixtures.**

| Fixture | Result | Digest | Detail |
|---|---|---|---|
| S-03 | PASS | `0x2c3d7395a5812a9d` | 17 attack episodes (6 straight, 11 braking); 1 completion by (a); 16 aborts; 0 contacts; max heading_add 0.0694 |
| S-04 | FAIL (S04-P1) | `0xa5a8d1bc1654a3bf` | 4 episodes, all trigger (a) straight entries, 0 braking entries; 1 completion by (a), 3 aborts |

**Races (60 min, 24 cars).**

| | R1 | R2 | mixed |
|---|---|---|---|
| digest | `0x89728cf66ae1511b` | `0xc87aa7c3d673f53f` | `0x18e8eb356c1a9edb` |
| criterion 1 integrity | FAIL (842,306 wheel-ticks, stranded car) | FAIL (148 car-ticks, worst 1.78 m) | FAIL (521 car-ticks, worst 2.34 m) |
| criterion 2 rear-end outside windows | FAIL (24 ticks, 1 run) | PASS | PASS |
| criterion 3, centre gap < 6 m for > 1 s | PASS (0) | PASS (0) | PASS (0) |
| criterion 4 blue flag | PASS (372 flags, 0 episodes) | PASS (0 flags) | PASS (0 flags) |
| attack entries (straight / braking) | 80 (14 / 66) | 120 (34 / 86) | 143 (32 / 111) |
| completions / aborts / suppressed | 0 / 74 / 20 | 0 / 105 / 35 | 0 / 130 / 48 |
| alongside entries | 0 | 0 | 0 |
| return_blocked ticks | 6,881 | 8,235 | 8,359 |
| side_blocked geometry / traffic | 1,290 / 5,422 | 1,764 / 6,431 | 1,056 / 4,557 |
| contacts during Attack/Alongside/Complete/Abort | 0 | 0 | 0 |
| min Pressure bumper gap | n/a | 5.2 m | n/a |

The scratch runner printed criterion 3 with the legacy bumper-gap predicate (FAIL in all three runs). The
preregistered centre-gap predicate, the one PB-1 reported, has 0 violations.

**Traces (deterministic prefixes, observation only).**

- **Mixed criterion 1.** Car 21 in Attack against car 20 drives out to t = −9.95 at s 2585 to 2615, at 58 to
  59 m/s, with |steer| < 0.035. It is tracking its target, not losing control. The engagement clamp puts the car
  centre 0.5 m inside the point-wise limit, so the wheels are about 0.5 m outside it by construction.
- **R1.** At ticks 5286 to 5289, cars 19 to 22 enter Avoiding at 59 m/s in the braking zone into the corner at
  s ≈ 3270 to 3300. No car is in Attack, and car 20 has no engagement belief. Car 21 drifts right from t −3.1 to
  −5.4 while car 20 holds the right edge at t −6.6. At tick 5463 they make contact, of kind other, depth 0.083 m,
  inside an excluded window. Both commit full right lock at 20 m/s. Car 20 leaves the limits at tick 5526 and never
  rejoins: it alternates full lock with throttle 0.5 and clutch 0.6, and ends 215 m off track. The later contacts
  (ticks 145,417 to 145,731, cars 19, 21 and 22) occur at that place.

## Run 4 (2026-10-29, Amendments 4 and 5 and REJOIN-1, head 4a74286)

**Failure 2 on the PB-2 base.** Under the stop rule of Amendment 5 §5, Opus now writes a redesign
proposal, and there are no further amendment cycles.

Before the run:

- The workspace was green, including the zero-tolerance grid test, the B2 v13 fixtures (10 of 11,
  with #8 the known limit) and the four REJOIN-1 fixtures ([rejoin.md](rejoin.md)).
- Re-frozen:
  - B2 v13 #11, TASK-4-4 (b) and the no-signal avoidance golden, each isolated to the clamp
    changes;
  - the no-signal capture golden (its harness moved inside the limits).

**Fixtures.**

| Fixture | Result | Digest | Detail |
|---|---|---|---|
| S-03 | FAIL (S03-P1) | `0x8a09dbddc7b2bed0` | 3 straight attacks, 0 alongside, 0 completions, 3 aborts; `overlap_unreachable` 1,002; side geometry blocked 652. Run 3 had passed. |
| S-04 | FAIL (S04-P1) | `0xcdab7d29155c3f79` | 3 straight attacks, 0 braking entries, 0 completions; `overlap_unreachable` 676; side geometry blocked 237 |

**D3 (information).** These are the ticks with the braking point within `v·T_OPEN`, measured as the
bumper gap minus the tow window:

| Fixture | Ticks | Min | Median | Max | Inside the tow |
|---|---|---|---|---|---|
| S-03 | 9,401 | −11.3 m | 2.1 m | 38.5 m | 3,225 ticks |
| S-04 | 8,849 | −9.7 m | 3.9 m | 38.4 m | 2,171 ticks |

**Races (60 min, 24 cars).**

| | R1 | R2 | mixed |
|---|---|---|---|
| digest | `0x338dd6ebc981a359` | `0x0f5b4099f11c85dd` | `0xd0a69da1d7dd84eb` |
| criteria 1, 2, 3 (centre gap), 4 | PASS ×4 | PASS ×4 | PASS ×4 |
| wheel beyond 1 m (car-ticks) | 0 | 0 | 0 |
| contacts, all kinds | 0 | 0 | 0 |
| attack entries (straight / braking) | 8 (8 / 0) | 12 (12 / 0) | 16 (16 / 0) |
| completions / aborts / suppressed | 0 / 6 / 2 | 0 / 4 / 8 | 0 / 12 / 4 |
| side blocked geometry / traffic | 4,010 / 4,312 | 4,614 / 4,140 | 5,755 / 4,096 |
| overtakes | 0 | 0 | 0 |
| min Pressure bumper gap | 5.55 m | 6.06 m | 6.07 m |

Notes:

- The races' `overlap_unreachable` reads 0 only because the scratch runner's per-field sum omits
  the new counter. The fixtures count it directly.
- The R2 car 22 window has no criterion 1 car-ticks: §3 is resolved.

**Reading.** Safety and integrity now hold everywhere, with 0 contacts and 0 limit breaches. But
the admission predicate (`ds0 − c·t_ab ≤ Σhl − hl_min + 2`) refuses nearly every attack:

- With trigger (b) there is no gain under braking, so it requires an almost-overlap that the tow
  never gives.
- The straight attacks it admits do not reach an overlap either.

## Redesign run 1, fixtures (2026-10-29, committed pass, db72eb5; fixtures preregistered 4bd26b0)

**Failure 1 of the redesign.** The ruling is [Amendment 1 (redesign)](phase-5-overtaking-redesign.md).

| Fixture | Result | Attacks (Straight / Braking label) | Alongside | Completed | Other |
|---|---|---|---|---|---|
| S-03 | FAIL (S03-P1) | 8 (3 / 5) | 1 | 0 | refused: not in tow 8,350, window 3,340, no advantage 266; `v_X` binding 231 ticks; `abort_min_gap_m` +0.29; heading 0.079; 0 contacts |
| S-04 | FAIL (S04-P1) | 17 (6 / 11) | 0 | 0 | refused: not in tow 3,750, window 3,198, no advantage 604; `v_X` binding 765; `abort_min_gap_m` −1.34 (side by side, no contact); 0 contacts |
| S-09 | PASS | 0 | — | 0 | 0 contacts |
| S-10 | PASS | 0 | — | 0 | 0 contacts |

Avoiding entries during Attack and Abort: 0 in every fixture. No hash was re-frozen by the implementation, and the
solo and no-signal runs are bitwise unchanged.

**Evidence.**

- **Gap at commit and at `s_x`.** Commits came at a centre gap of 15.6 to 23.0 m (the tow window). At `s_x`, about
  6 s later, the gap was essentially unchanged, at 13 to 34 m.
- **What limited the attacker during Attack.** This was measured read-only, with a scratch accessor since
  reverted:

  | Binding limiter | S-03 | S-04 |
  |---|---|---|
  | Own free target | 78 % | 76 % |
  | `v_G` | 12 % | 13 % |
  | `v_safe` | 10 % | 11 % |

- **Closing speed and free target.**

  | | S-03 | S-04 |
  |---|---|---|
  | Mean closing on free-bound ticks | +0.60 m/s | +0.05 m/s |
  | `v_free / v_ref` | 0.953 | 0.964 |

  The attacker's lap advantage of 5 % is made in the corners and is lost behind the lead before the 1–6 s commit
  window.

## Redesign run 2, fixtures (2026-10-29, Amendment 1 exit setup, bcc6c73 plus the logging in 72ef089)

**Failure 2 of the redesign.** Under the stop rule (redesign §6, Amendment 1), Phase 5 overtaking work in the driver
stops, and the next step is the user's decision. The audit, races, B2 v13 and grid runs of run 2 were not started.

**Fixtures.**

| Fixture | Result | Digest | Detail |
|---|---|---|---|
| S-03 | FAIL (S03-P1) | `0x69fbf50e3fe600fc` | setups 23, expired 15; refused not in tow 2,550; 1 commit (Straight), aborted, 0 alongside, 0 completions; `abort_min_gap_m` 15.5; 0 contacts |
| S-04 | FAIL (S04-P1) | `0xbb72bb537b429d16` | setups 20, expired 12; refused not in tow 2,622; 1 commit (Braking), aborted, 0 alongside, 0 completions; `abort_min_gap_m` 0.87; 0 contacts |
| S-09 | PASS | `0x9a08bda93f990e4a` | 0 attacks, 0 contacts |
| S-10 | PASS | `0x899c83e7ca0b056c` | 0 attacks, 0 contacts |

Avoiding entries during Attack and Abort: 0 in every fixture.

`v_G` binding with the opponent out of path: 0 of 396 Attack ticks in S-03, 0 of 354 in S-04. The item 3 reopen
condition does not hold.

**Observed cause.** The setup widens the desired gap by up to 20 m before C0. Amendment 1 kept the §2.2 tow check
unchanged, on `g_des + TOW_MARGIN_M` without the setup extra. So, after C0, the attacker usually sits outside the
tow window during the 3 s exit-commit window, and the commit is refused as `not_in_tow` (2,550 / 2,622 refusals).
That conflict lies in the amendment as specified, not in the implementation, so it is reported here, not changed.

## Redesign run 3 (2026-10-29, exceptional Amendment 2, db1f971): final failure, stop

**Final failure: S-04 fails, and the races make 0 passes.** Under the final stop rule of Amendment 2, Phase 5
overtaking work in the driver stops, and the result goes back to the user.

- The races were run once for information, after the fixture failure. The bounded audit, B2 v13 and the grid
  test were not run.
- Before the run: the workspace was green (658), the solo and no-signal runs were bitwise unchanged, and no hash
  was re-frozen.

**Fixtures.** S-07 holds in every fixture: 1 alongside episode in S-03, completed. No fixture had a contact.

| Fixture | Result | Attacks | Completed passes | Setups |
|---|---|---|---|---|
| S-03 | **PASS** | 5 | 1 (labelled Braking) — the first completed pass of Phase 5 | — |
| S-04 | FAIL (S04-P1) | 3 (Braking), all aborted | 0 | 23 (3 committed, 12 expired, 8 dropped) |
| S-09 | PASS | 0 | 0 | — |
| S-10 | PASS | 0 | 0 | — |

Other fixture figures:

- S-03: heading 0.054; `abort_min_gap_m` 7.63; `bailout_infeasible` 0; 0 contacts.
- S-04: refused not in tow 1,333 and window 519; `bailout_infeasible` 0; 0 contacts.
- Avoiding entries during Attack and Abort: 0 in every fixture.

**S-04 setup log.** The attacker closes through C0: the gap at the braking point drops, for example from 29.3 to
13.2 m and from 50.2 to 32.1 m. At C0's exit, though, `closing_05` is negative in 17 of the 18 setups that
reported it (−0.5 to −5.9 m/s; the two positives, 11.2 and 11.7 m/s, came from far back). Having caught up in the
corner, the attacker is bound behind the lead at the exit, so the exit commit has no closing to use.

**Races (60 min, 24 cars, for information).**

| | R1 | R2 | mixed |
|---|---|---|---|
| digest | `0x72ee6858fed87497` | `0xb72f2dd6077a3d0c` | `0x9fb545d8443f532e` |
| criteria 1–4 | PASS ×4 | PASS ×4 | PASS ×4 |
| contacts, all kinds | 0 | 0 | 0 |
| setups / expired | 574 / 210 | 590 / 202 | 614 / 175 |
| attack entries (Straight / Braking) | 35 (2 / 33) | 23 (1 / 22) | 49 (1 / 48) |
| alongside / completions / aborts | 0 / 0 / 15 | 0 / 0 / 10 | 0 / 0 / 38 |
| refused not in tow / window | 42,661 / 5,829 | 41,632 / 5,684 | 37,450 / 6,576 |
| `bailout_infeasible` | 0 | 0 | 0 |
| overtakes | 0 | 0 | 0 |
| min Pressure bumper gap | 4.95 m | 5.88 m | 5.33 m |

**State.**

- **Holds.** Safety and integrity hold throughout: 0 contacts of any kind in any race or fixture, 0 limit breaches,
  REJOIN-1 working.
- **Fails.** The machine produces passes only in the two-car S-03 setting. In a 24-car field it produces none,
  falling short of the target of at least 5 per race.

## A+B+R combined run 1 (2026-10-29, b233b22 + 8a81a28, preregistered ed6fc23)

**Failure 1 of the A+B+R design.** One Opus amendment is allowed, with evidence.

**Fixtures.**

| Fixture | Result | Attacks | Completed passes | Other |
|---|---|---|---|---|
| S-09 | PASS | 0 | 0 | 0 contacts |
| S-10 | PASS | 0 | 0 | 0 contacts |
| S-11b | PASS (vacuous) | — | — | the cars were 49 m apart at the corner |
| S-12 | PASS (vacuous) | 0 | — | — |
| S-03 | FAIL (P1) | 2, both aborted | 0 | tow-run ticks 3,017; refused not in tow 2,660 |
| S-04 | FAIL (P1) | 2, both aborted | 0 | tow-run ticks 5,068; refused not in tow 4,686 |
| S-11a | FAIL (P1) | — | — | Q did not hold at the braking point, see the harness note |

The S-11a harness spawns both cars at rest side by side, so they separate under equal acceleration. At the braking
point the attacker was 63 m back.

**Races (60 min, 24 cars).**

- Criteria 1–4: PASS in all three races.
- Contacts not involving an engagement pair: 0. Stranded cars: 0.
- R.1a: FAIL. Attack entries were 0 / 0 / 3, with 0 completions and 0 overtakes, so p = 0/3 and λ = 0 are both
  outside their bands.

| Race | Tow-run ticks | Refused not in tow |
|---|---|---|
| R1 | 24,021 | 23,128 |
| R2 | 16,113 | 15,945 |
| mixed | 12,762 | 12,312 |

**Evidence.** Measured read-only on S-03's tow-run ticks; the scratch instrumentation was reverted.

- **Free target binding.** The free target binds on 79 % of tow-run ticks. It lies 4–5 m/s above the actual speed,
  so the attacker is at full power. `v_G` binds on 2 % of ticks (`v_gap` is infinite, because the attacker is not in
  Following); `v_safe` binds on 19 %.
- **Gap and tow strength.** The mean bumper gap is 16.7 m, where `cd_mult` is 0.96–0.99. The strong tow (0.85 at
  5 m) is never reached.
- **Closing.** The mean closing is 0.72 m/s.
- **After the commit.** The attacker leaves the tow-run gap law and returns to the Pressure gap of about 14 m. While
  the lead is still in path during the lateral transition, the attacker brakes, for example from 61.1 to 53.6 m/s in
  1.7 s, and loses the gain.

## GT-style run 1 (2026-10-29, 3ceeec0; preregistered 1a21197)

**Failure 1 of the GT-style design.** One Opus amendment is allowed.

**Fixtures.**

| Fixture | Result | Detail |
|---|---|---|
| S-03 | PASS | 1 completion, 2 attacks, 0 contacts, heading 0.052 |
| S-09 | PASS | — |
| S-10 | PASS | — |
| S-12 | PASS | 1 minor pair incident |
| S-04 | FAIL | 9 attacks, 0 alongside, 0 completions, Q reached 0; mirror-pair ticks 14,900; refused not in tow 1,764, window 468, no advantage 379; `v_X` binding 516. Commits came at a centre gap of 11–19 m, and the gap at the aborts was about the same. |
| S-11a, S-11b | FAIL | Harness: the rolling-start cars overlap at tick 21 (minor contact), then sit 36–44 m apart at the corner. |
| S-13 | FAIL | Harness: the gap at the lead's braking point was 43.7 m; the attacker was never in Pressure. |
| S-13b | FAIL | Harness: no anomaly was latched; the attacker was never engaged. |

**Races.**

| Race | Attack entries | Alongside | Completions | Overtakes | Pair incidents | Mirror-pair ticks |
|---|---|---|---|---|---|---|
| R1 | 10 | 0 | 0 | 0 | 0 | about 270,000 |
| R2 | 10 | 0 | 0 | 0 | 0 | about 270,000 |
| mixed | 36 | 1 | 0 | 0 | 3, all minor | about 270,000 |

**R.1a gates, pooled over the three races.**

| Gate | Result | Value |
|---|---|---|
| Contact probability p | PASS | 3/56 = 0.054 (95 % CI 0.011–0.149) |
| Incident rate λ | PASS | 1.0 per race-hour (95 % CI 0.21–2.92) |
| Major share | PASS | 0 |
| Stranded | PASS | 0 |
| Completions and overtakes ≥ 8 per race | FAIL | 0 in every race |
| Non-pair contacts | PASS | 0 |

**Mixed race, criteria 2 and 3: FAIL.**

- Criterion 2: 34 rear-end contact ticks in 8 runs, all car 21 into car 20 at the hairpin (s ≈ 3290). The cars were
  pair-following at `h_pair`, and the touches had a depth of at most 0.011 m.
- Criterion 3: one centre-gap interval below 6 m for more than 1 s (82 ticks).

**Pressure followers.** The minimum bumper gap was 3.2 m in all three races.

## GT-style run 2 (2026-10-29, Amendment 1: dive window 3d278a1, paced-lap harness 96cbb18)

**Failure 2 of the GT-style design.** Under the stop rule this returns to the user. The races were run once, for
information only; the bounded audit was not run.

**Fixtures.**

| Fixture | Result | Detail |
|---|---|---|
| S-03 | PASS | 14 attacks, 1 completion, 1 minor incident, 2 alongside episodes |
| S-09 | PASS | — |
| S-10 | PASS | — |
| S-12 | PASS | — |
| S-04 | FAIL | 7 attacks (5 Braking), 0 alongside, 0 completions |
| S-11a | FAIL | Q did not hold at the braking point: 12.5 m apart |
| S-11b | FAIL | room obligation on for 472 ticks without qualification |
| S-13 | FAIL | the attacker braked 24 m later than the lead, but the gap at the lead's braking point was 19.5 m (limit 6 m) |
| S-13b | FAIL | the anomaly was latched 21 ticks after the scripted braking (limit 12) — safety-relevant |

**Races.**

| Race | Attack entries (Braking) | Alongside | Completions | Overtakes | Pair incidents |
|---|---|---|---|---|---|
| R1 | 18 | 0 | 0 | 0 | 0 |
| R2 | 12 | 0 | 0 | 0 | 0 |
| mixed | 23 | 0 | 0 | 0 | 0 |

Braking-label entries summed over the races: 40 of 53.

- **R.1a:** FAIL. p = 0/53 and λ = 0, so both are below their bands, and the completion gates fail.
- **Criterion 1:** FAIL in two races. In R2 and mixed, engagement cars ran up to 36.6 m beyond the limits at
  s ≈ 3597, mostly while REJOIN was active: "Engagement+rejoin" 1,301 and 1,187 car-ticks. These are dive
  overshoots, not contacts.

## S-13b timing definition check (2026-10-29, after GT run 2)

**Result: a time-base mismatch, not a safety regression. No safety code changed.**

- S-13b counted its 12-tick limit (0.2 s) from the tick the lead's scripted braking began.
- The ADR-0012 anomaly fixture (`predictive_safety/spec.rs`, F-P2) counts the same 12 ticks
  from the moment the braking first becomes perceivable: `T_d - T0 - D <= 12`, where the
  perception delay is `D = ceil(reaction_time / dt) = 15` ticks for `reaction_time = 0.25 s`.
- The S-13b attacker is `DriverModel::balanced()` apart from its skills, so its
  `reaction_time` is also 0.25 s and `D = 15`.
- The measured S-13b value, 21 ticks, is exactly the value the accepted ADR-0012 fixture
  recorded (`predictive-safety-results.md`: "T0 + 21 ticks = delay 15 + 6"). Under the
  ADR-0012 time base S-13b is 6 ticks, within the limit of 12.
- Correction: `spec::DUEL_PERCEPTION_DELAY_TICKS = 15` and the S13B-P1 verdict now subtracts
  it, with a dated corrigendum in `phase5_p5b/spec.rs`. The threshold, seed and script are
  unchanged. The GT run 2 table above keeps its recorded FAIL under the original wording.

## Overtaking pause (2026-11-03, study §4.2)

**Switch.** `World::set_attack_commits_enabled(bool)`, **default `false`** (applied to every driver,
`Driver::set_attack_commits_enabled`). With it off the engagement machine receives no `AttackEnv`, so
it never leaves Pressure for Attack; Assess/Pressure, the room obligation, REJOIN and every ADR-0012
safety layer stay on. The GT-style fixtures (`phase5_p5b_fixtures.rs`) set it to `true`.

**Regular suite.** `cargo test --release --workspace`: all pass. The solo and no-signal goldens are
bitwise unchanged (no commit happens without a lead). No digest was re-frozen.

**24-car races (pb2_acceptance R1/R2/mixed, 60 min each, one run).**

| Race | Crit. 1 | Crit. 2 | Crit. 3 | Crit. 4 | Attack entries | Pressure entries | Pair incidents | Non-pair incidents | Digest |
|---|---|---|---|---|---|---|---|---|---|
| mixed | PASS | PASS | PASS | PASS | 0 | 590 | 0 | 0 | `0x67b0b499b79e0bed` |
| R2 | PASS | PASS | PASS | PASS | 0 | 572 | 0 | 0 | `0x3a3cf58ca5119ea8` |
| R1 | PASS | PASS | PASS | PASS | 0 | — | 0 | 0 | `0x78c8279932d1ed9c` |

Criterion 1: 0 wheel points beyond the limits (the GT run 2 dive overshoots of up to 36.6 m are gone).
Smallest Pressure bumper gap 2.96 m (R2) / 3.49 m (mixed), no tick below 2 m. Overtakes 0, as expected.

**Stale frozen digests.** Ignored long tests whose frozen digests contained commits (TASK-4-9 R1/R2,
task4_4 (b)) are expected to differ under the pause. They are not re-frozen: that needs isolation
evidence (switch on reproduces the old digest, switch off gives the new one).
