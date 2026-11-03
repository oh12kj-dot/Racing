# Phase 6A-5 calibration evidence (gates FAILED, nothing frozen)

Date 2026-11-03. Contract: `docs/phase-6-tyres-fuel.md` §3.2, §11 Amendment 1 (c) and the §11 procedural note.
Harness: `crates/sim-core/tests/phase6a_calibration.rs` (`#[ignore]`, env-driven: `P6A_ETA`, `P6A_KW`, `P6A_MIN`, `P6A_OUT`).
Run: solo gt_proto_a, aoyama_ring, rolling start (s = 40 m, 20 m/s), `ConsumablesConfig::race_default()` (fuel 70 kg,
tyres 60 C), balanced driver, seed 0x6A05, 60 min, belief on. One 60 min run takes about 15 s.
Slip power is split into longitudinal `|Fx (v_long - spin r)|` and lateral `|Fy v_lat|` parts by the new read-only
`Vehicle::slip_energy_split_j()` (accumulated only on the tyre-model-on path; physics and `consumables` untouched; the
summed slip power is evaluated by the same expression as before, so the off path and the on-path physics are unchanged).

**Result: the Amendment 1 (c) gates cannot be met by the two scalars.** Per the procedure the model, the asset
(`gt_slick_medium.tyre.json`) and `DEG_PER_LAP_NOMINAL_PLACEHOLDER` are left unchanged, nothing is frozen, S1 was not re-run.
This goes to Opus.

## 1. Why the search degenerates (the finding)

At `eta_heat = 0` (no slip heating at all) with the race-default start the rear axle already sits at about 98 C and the
front at about 74 C (laps 3.. mean; steady lap-means 95/102 C rear, 71/78 C front). Flex heating alone explains this:
mean per-wheel `P_flex = c_flex * Fz * |v|` is 2.1 kW front and 3.3 kW rear (mean Fz 3.8 kN front, 5.8 kN rear,
mean speed 44 m/s), and `h = h0 + h1 |v|` is about 48 W/K, so `T_env + P_flex / h` = 74 C front and 98 C rear.
Slip power per wheel (race pace) is 4.8 kW front and 7.8 kW rear, i.e. 2 to 2.4 times the flex power, so every
non-zero `eta_heat` pushes the rear further above the target:

- hotter-axle lap-mean `T_hot` is about 97.85 + 145 * eta_heat (eta 0 -> 97.8, 0.02 -> 100.8, 0.1 -> 114.7), so the
  target 95 +/- 3 (92..98) is met only for `eta_heat` in [0, about 0.001]; the centre 95 would need eta < 0;
- both heat channels are about 1.6 times larger on the rear (flex 1.56, slip 1.6) with the same `h` and `C_th` for both
  axles, so `T_rear - T_env` is about 1.6 times `T_front - T_env` for any `eta_heat` and `c_flex`. With that ratio the
  gates "cooler axle >= 80 C" and "axle spread <= 15 C" are jointly infeasible: spread <= 15 needs
  `T_front - T_env` <= 25 K, i.e. T_front <= 55 C;
- wear is similarly unbalanced: RR wears about 2.8 times FL (slip power and `k_hot`), so mean wear 0.60 puts RR at 0.96,
  past the cliff and over the "max wheel w <= 0.80" gate.

The rear slip is not a wheelspin pathology: mean rear |slip ratio| is 0.029 (0.037 at eta 0.1) and the rear slip power
is 56 % lateral. A traction/wheelspin cause is therefore not indicated; the cause is the axle-independent thermal
parameters against a rear that carries 1.5 times the load and 1.6 times the slip power.

## 2. Trials (every trial run; `kw` = `k_wear_per_j`)

The two scalars interact weakly through grip (wear and temperature move grip, grip moves slip power), so the search was
alternated: eta scan at provisional kw, then kw bisection at the in-band eta, then eta re-checked at the found kw.

### 2a. eta_heat search (target: hotter axle lap-mean, laps 3..end, 95 +/- 3 C)

Columns: laps = completed laps in 60 min; Tf/Tr = front/rear axle lap-mean (laps 3..); off = off-track ticks.
Rows with the car leaving the track (off > 0) are not valid race-pace measurements (the run goes into the wear cliff or spins).

| eta | kw | laps | Tf | Tr (= T_hot) | spread | max lap-max | wear mean | wear max | off ticks |
|---|---|---|---|---|---|---|---|---|---|
| 0.40 | 8e-8 | 3 | 90.1 | 169.5 | 79.4 | 213.7 | 0.621 | 1.000 | 186339 |
| 0.30 | 8e-8 | 3 | 90.2 | 136.7 | 46.5 | 156.0 | 0.595 | 1.000 | 189631 |
| 0.20 | 8e-8 | 5 | 80.3 | 128.1 | 47.7 | 160.4 | 0.699 | 1.000 | 157515 |
| 0.12 | 8e-8 | 12 | 75.3 | 116.4 | 41.1 | 133.3 | 0.878 | 1.000 | 107015 |
| 0.40 | 5e-9 | 15 | 118.5 | 227.4 | 108.9 | 270.1 | 0.564 | 1.000 | 77276 |
| 0.30 | 5e-9 | 6 | 86.9 | 171.0 | 84.1 | 233.7 | 0.269 | 0.516 | 125961 |
| 0.20 | 5e-9 | 5 | 85.8 | 125.6 | 39.8 | 162.3 | 0.105 | 0.191 | 152283 |
| 0.12 | 5e-9 | 17 | 79.4 | 121.8 | 42.4 | 136.0 | 0.252 | 0.468 | 27472 |
| 0.10 | 5e-9 | 36 | 80.7 | 114.7 | 34.0 | 121.5 | 0.195 | 0.361 | 0 |
| 0.08 | 5e-9 | 37 | 80.0 | 110.2 | 30.3 | 116.7 | n/r | n/r | 0 |
| 0.06 | 5e-9 | 38 | 78.8 | 106.8 | 28.0 | 113.2 | 0.153 | 0.265 | 0 |
| 0.04 | 5e-9 | 38 | 77.3 | 103.6 | 26.4 | 109.9 | n/r | n/r | 0 |
| 0.02 | 5e-9 | 38 | 75.6 | 100.8 | 25.1 | 106.9 | 0.134 | 0.218 | 0 |
| 0.00 | 5e-9 | 38 | 73.8 | 97.85 | 24.0 | 103.7 | 0.126 | 0.197 | 0 |
| 0.001 | 2.2254e-8 | 38 | 73.9 | 97.96 | 24.1 | 103.8 | 0.603 | 0.964 | 0 |
| 0.02 | 2.2254e-8 | 37 | 75.6 | 100.9 | 25.3 | 106.9 | 0.637 | 1.000 | 1236 |
| 0.05 | 2.2254e-8 | 36 | 77.8 | 106.3 | 28.4 | 112.9 | 0.676 | 1.000 | 54 |
| 0.10 | 2.2254e-8 | 16 | 79.8 | 113.4 | 33.6 | 125.9 | 0.526 | 0.981 | 105671 |

(n/r = wear columns not recorded in that sweep. The kw 8e-8 rows are the first scan of the first harness version, before
the order was changed to hold kw at a lower provisional value, because 8e-8 sends the rear tyres into the wear cliff and
the car off the track within the first laps.) `T_hot` is monotone increasing in eta wherever it is measurable; on the
bracket [0, 0.1] `f(eta) = T_hot - 95` is > 0 at both ends (+2.85 at eta 0, +19.7 at eta 0.1), so there is no root for
eta >= 0. The lower bound eta = 0 gives 97.85 C (inside the band at its upper edge) and is the only admissible point;
it is a degenerate "no slip heating" model, not a calibration.

### 2b. k_wear bisection at eta = 0 (target: four-wheel mean wear at 60 min = 0.60 +/- 0.05)

Geometric bisection on [5e-9, 5e-8]:

| iter | kw | wear mean | wear max |
|---|---|---|---|
| 0 | 5e-9 | 0.1255 | 0.197 |
| 1 | 1.5811e-8 | 0.4122 | 0.653 |
| 2 | 2.8117e-8 | 0.7274 | 1.000 |
| 3 | 2.1085e-8 | 0.5625 | 0.895 |
| 4 | 2.4348e-8 | 0.6518 | 1.000 |
| 5 | 2.2658e-8 | 0.6129 | 0.977 |
| 6 | 2.1857e-8 | 0.5872 | 0.934 |
| 7 | **2.2254e-8** | **0.5999** | 0.956 |

Re-check of eta at the found kw: the 0.001 / 0.02 / 0.05 / 0.10 rows of 2a (kw 2.2254e-8). `T_hot` at eta 0 moved
97.85 -> 97.80 (negligible); it stays inside the band only for eta <= 0.001.

## 3. Best-effort point and the Amendment 1 (c) gate table

Point: `eta_heat = 0`, `k_wear = 2.2254e-8` (the only admissible point; **not written to the asset**).
Full per-lap output: `docs/evidence/phase-6a/calibration-eta0-kw2.2254e-8-60min.txt`.
Reference with a non-degenerate eta: `docs/evidence/phase-6a/calibration-eta0.10-kw5e-9-60min.txt`.

| gate | requirement | eta 0, kw 2.2254e-8 | result |
|---|---|---|---|
| hotter axle lap-mean (laps 3..) | 95 +/- 3 C | 97.80 C | pass at the band edge (eta = 0, degenerate) |
| four-wheel mean wear at 60 min | 0.60 +/- 0.05 | 0.5999 | pass |
| cooler axle lap-mean | >= 80 C | 73.77 C | **FAIL** |
| axle lap-mean spread | <= 15 C | 24.03 C | **FAIL** |
| wheel lap-max | <= 125 C | 103.7 C | pass |
| per-wheel lap-mean T slope, laps 5..end | within +/- 0.5 C/lap | -0.022 / -0.026 / -0.002 / -0.008 (FL FR RL RR) | pass |
| max wheel wear at 60 min | <= 0.80 | 0.956 (RR; FL 0.339, FR 0.430, RL 0.675) | **FAIL** |
| off-track | 0 | 0 ticks | pass |

Other numbers of this run: 38 laps, lap time 93.2 .. 94.3 s (lap-time slope over laps 3.. +0.025 s/lap), fuel 12.5 kg left
(1.5 kg/lap), `recovered_steps` delta 0, g at the end FL/FR/RL/RR 0.936/0.945/0.930/0.835. Mean grip loss per lap from wear
(`(1 - mean f_w(60 min)) / 38`) = 0.00190, which would replace `DEG_PER_LAP_NOMINAL_PLACEHOLDER` (0.0015) if a calibration
were accepted; it is not applied.

Also observed (relevant to S1, not re-run because the gates failed): in this clean run the belief fires about 26 slide
events per lap (23..32) and lap-mean `c_feel` is 0.924 with in-window tyres (front 70..77 C, `g_plan` about 0.88).
S1's thresholds are <= 1 event/lap and `c_feel` >= 0.98, so S1 will not pass on these thermal values either; the slide
detector fires with the tyre model on although it did not with the tyre model off (`diag-s1-discriminating.txt`).
That is a belief/detector question for Opus alongside the thermal one.

## 4. Slip-power split (race-pace laps 3.., axle totals of the two wheels, mean W)

| run | front long | front lat | rear long | rear lat | mean rear abs slip ratio |
|---|---|---|---|---|---|
| eta 0, kw 2.2254e-8 | 4073 | 5517 | 6845 | 8709 | 0.0289 |
| eta 0.10, kw 5e-9 | 3283 | 4237 | 8106 | 10267 | 0.0368 |
| eta 0.02, kw 5e-9 | 3738 | 5264 | 6512 | 8099 | 0.0275 |

Mean wheel load F/R 3.79 / 5.81 kN; mean per-wheel flex power F/R 2.09 / 3.26 kW (eta 0 run).
Rear/front ratio: slip power 1.6, flex 1.56, load 1.53. The lateral share is 58 % (front) and 56 % (rear).

## 5. Per-lap summary of the best-effort run (eta 0, kw 2.2254e-8)

| lap | time s | T mean FL/FR/RL/RR | T max (max wheel) | wear FL/FR/RL/RR | g mean | g_plan | c_feel | slides | off | fuel kg |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 94.15 | 62.3 / 64.1 / 67.7 / 69.8 | 76.1 | 0.008 / 0.010 / 0.014 / 0.016 | 0.955 | 0.885 | 0.9468 | 23 | 0 | 68.45 |
| 2 | 93.57 | 65.7 / 69.6 / 78.6 / 82.7 | 86.2 | 0.017 / 0.021 / 0.027 / 0.031 | 0.976 | 0.879 | 0.9240 | 25 | 0 | 66.98 |
| 3 | 93.57 | 67.9 / 72.9 / 85.2 / 90.6 | 93.1 | 0.026 / 0.032 / 0.041 / 0.047 | 0.982 | 0.884 | 0.9239 | 26 | 0 | 65.45 |
| 5 | 93.20 | 70.0 / 76.2 / 91.8 / 98.5 | 100.0 | 0.044 / 0.054 / 0.069 / 0.088 | 0.980 | 0.888 | 0.9238 | 26 | 0 | 62.47 |
| 10 | 93.38 | 71.0 / 77.8 / 95.2 / 102.6 | 103.6 | 0.087 / 0.109 / 0.154 / 0.210 | 0.968 | 0.884 | 0.9235 | 27 | 0 | 54.95 |
| 15 | 93.40 | 70.9 / 77.7 / 95.2 / 102.6 | 103.6 | 0.131 / 0.164 / 0.242 / 0.337 | 0.961 | 0.877 | 0.9238 | 27 | 0 | 47.46 |
| 20 | 93.55 | 70.7 / 77.5 / 95.1 / 102.4 | 103.4 | 0.175 / 0.219 / 0.332 / 0.467 | 0.953 | 0.871 | 0.9240 | 26 | 0 | 40.01 |
| 25 | 93.65 | 70.5 / 77.3 / 94.8 / 102.0 | 103.0 | 0.219 / 0.273 / 0.423 / 0.596 | 0.945 | 0.863 | 0.9234 | 29 | 0 | 32.57 |
| 30 | 93.93 | 70.3 / 77.0 / 94.5 / 101.6 | 102.6 | 0.263 / 0.329 / 0.514 / 0.726 | 0.938 | 0.856 | 0.9237 | 26 | 0 | 25.12 |
| 35 | 93.93 | 70.2 / 76.8 / 94.3 / 101.4 | 102.4 | 0.308 / 0.383 / 0.605 / 0.856 | 0.929 | 0.849 | 0.9238 | 26 | 0 | 17.69 |
| 38 | 94.08 | 70.1 / 76.6 / 94.2 / 101.2 | 102.2 | 0.334 / 0.423 / 0.664 / 0.939 | 0.917 | 0.844 | 0.9232 | 32 | 0 | 13.20 |

Lap 1 is the partial rolling-start lap. Lap time is flat (93.2 .. 94.3 s). Axle temperatures saturate by lap 5 and stay
flat (slopes above), so there is no runaway at eta = 0; the failure is the level and the front/rear ratio.

## 6. Not done / handed to Opus

- No value frozen: `gt_slick_medium.tyre.json` (eta 0.5, k_wear 8e-8) and the placeholder `deg_per_lap` are unchanged.
- S1 not re-run (procedural note: only after a successful calibration). F1..F7, A6 and the race are not preregistered.
- Question for Opus: the thermal model needs an axle/load-dependent term (for example `C_th` and/or `h` scaled with the
  wheel's static load or a per-axle compound parameter, and/or `c_flex`) so that the rear heat input of 1.6 times the front
  is matched by proportionally larger heat capacity or cooling; with a common `C_th`, `h` and `c_flex` for both axles the
  gates are infeasible for every `eta_heat >= 0`. The wear model likewise needs an axle-balanced term (RR wears 2.8 times FL).
  Then re-run the two-scalar calibration with the harness above.

---

# Amendment 2 (docs/phase-6-tyres-fuel.md §12): STOP at the pre-check

Date 2026-11-03. Code: ae7ed1a (`feat: Phase 6A Amendment 2 ...`). Nothing tuned, no asset value changed beyond the fixed
§12 (B) defaults, S1-neg/S1-pos, the falsifier, the calibration and the original S1 were **not run** (stop condition).

## A2.1 Implemented (§12 (A), (B), (C))

- (A) `tyre_size_factors(static_load)`: `s_i = Fz_nom_i / mean_j(Fz_nom_j)` from the dry static corner loads
  `VehicleParams::static_wheel_load` (`Derived::static_load`; `d.nominal_load` is one scalar for all four wheels, so it cannot
  give a per-wheel factor). `s_i` is a constructor-time parameter held by `Vehicle`, used only in the tyre-model step:
  `s C dT/dt = eta P_slip + P_flex - s h (T - T_env)`, `dw/dt = k_wear (P_slip / s)(1 + k_hot max(0, T - T_opt))`.
  `s = 1` is bitwise the old update (unit test).
- (B) fixed defaults `c_th_j_per_k` 18000, `h0_w_per_k` 16, `h1_w_per_k_per_mps` 1.8 in `TyreCompoundParams` and
  `assets/tyres/gt_slick_medium.tyre.json`; `eta_heat` 0.5 and `k_wear_per_j` 8e-8 remain the uncalibrated placeholders.
- (C) slide event = perceived `|beta| > 10 deg` for 9 decision ticks, refractory 1 s, lateral-error branch removed
  (`GripBelief::feel(sideslip)`); unit tests updated (9.9 deg never, 10.1 deg x 9 ticks once, refractory, negative beta).
- `ConsumablesConfig::start_tyre_wear` (default 0) for S1-pos; ignored instruments `s1_neg_...`, `s1_pos_...` and the
  post-calibration `s1_in_window_...` in `crates/sim-core/tests/grip_belief_world.rs` (compiled, **not run**).
- Off path: `cargo test --release --workspace` passes (751 passed, 0 failed, 121 ignored), goldens untouched.

## A2.2 Pre-check (§12 (A)): FAIL

gt_proto_a (and b/c/d, same value) has `mass.distribution_front = 0.45`, so the dry static corner loads are 0.225 W front and
0.275 W rear per wheel:

| quantity | value |
|---|---|
| s_front | 0.9 (0.8999999999999999) |
| s_rear | 1.1 |
| **r_s = s_rear / s_front** | **1.2222** |
| required | >= 1.23 |

`r_s = 0.55 / 0.45 = 1.2222 < 1.23` (short by 0.7 %). Per §12 ("If < 1.23: stop, return to Opus; do not substitute another load
definition") no S1, falsifier or calibration run was made. Test: `tyre_size_factors_come_from_dry_static_corner_loads`
(`crates/sim-vehicle/tests/consumables.rs`, prints `PRECHECK ...`).

Note for the decision (not acted on): the measured mean dynamic wheel load ratio rear/front over race laps is 1.53 (§4 of the
previous section), while the dry static ratio is 1.222; the §12 pre-check is defined on the static load. `r_s >= 1.23` would
need `distribution_front <= 0.4484`. The 1.23 threshold was derived from the heat ratio 1.6 and the spread gate; with
`r_s = 1.2222` the same arithmetic gives a hot-axle/cool-axle spread slightly above the 15 C gate at a 95 C hot axle.

Not done / for Opus: confirm or amend the pre-check threshold or the load definition behind `s_i`; then S1-neg, S1-pos,
the eta = 0 falsifier, the two-scalar calibration and the original S1 run in the §12 order.
