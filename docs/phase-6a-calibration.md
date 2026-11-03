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

---

# Amendment 2b (docs/phase-6-tyres-fuel.md §12b): pre-check passes; calibration gate FAILS (max wheel wear)

Date 2026-11-03. Contract: §12 + §12b (c036d23). Code: `tyre_design_loads` (static wheel load + axle downforce at
`v_ref = 50 m/s` from `cl_front` / `cl_rear`, split equally L/R), `s_i = Fz_design_i / mean`, computed once at init
(`crates/sim-vehicle/src/consumable.rs`, `vehicle.rs`). Harness unchanged except per-wheel `P_long/P_lat` columns
(`phase6a_calibration.rs`). Seed 0x6A05, solo gt_proto_a, aoyama_ring, race default, 60 min, balanced driver.

## A2b.1 Pre-check (§12 (A)): PASS, all four specs

| spec | s_front | s_rear | r_s = s_rear / s_front |
|---|---|---|---|
| gt_proto_a | 0.86412 | 1.13588 | **1.3145** |
| gt_proto_b | 0.86555 | 1.13445 | 1.3107 |
| gt_proto_c | 0.86254 | 1.13746 | 1.3187 |
| gt_proto_d | 0.86333 | 1.13667 | 1.3166 |

Required >= 1.23. Test `tyre_size_factors_come_from_the_design_load` (`crates/sim-vehicle/tests/consumables.rs`).

## A2b.2 S1-neg / S1-pos (constant-grip compound: eta_heat = c_flex = k_wear = 0, T_env = T0 = 90 C, fuel off, seed 0x6A05)

| run | events per lap (1/2/3) | lap-mean c_feel | min c_feel | off-track ticks | perceived \|beta\| p50 / p90 / p99 / max | verdict |
|---|---|---|---|---|---|---|
| S1-neg (wear 0, g = 1) | 0 / 0 / 0 | 1.000 / 1.000 / 1.000 | 1.0000 | 0 / 0 / 0 | 1.48 / 5.22 / 8.95 / 9.65 deg | **PASS** (<= 1 per lap, c_feel >= 0.98, 0 off) |
| S1-pos (wear 1.0, g = 0.82, belief 1.0) | 38 / 36 / 8 (82 total) | 0.947 / 0.931 / 0.931 | 0.9200 | 4941 / 4546 / 32 (logged, allowed) | 3.50 / 28.2 / 90 / 90 deg | **PASS** (>= 3 events, min c_feel <= 0.97) |

(The S1-pos beta tail is the car spinning off the track at g = 0.82 with a belief of 1.0; allowed and logged.)

## A2b.3 Falsifier at eta_heat = 0 (60 min; k_wear 5e-9 so that wear stays small; evidence `docs/evidence/phase-6a/a2-falsifier-eta0-kw5e-9-60min.txt`)

| axle | measured lap-mean (laps 3..) | prediction | difference | |
|---|---|---|---|---|
| front | 55.60 C | 30 + 22 / s_front = 55.46 C | +0.14 | within +/- 5: **PASS** |
| rear | 60.23 C | 30 + 34 / s_rear = 59.93 C | +0.30 | within +/- 5: **PASS** |

(Measured mean flex power F/R 2.09 / 3.27 kW, mean wheel load 3.80 / 5.81 kN.) 0 off-track, 38 laps. The flex-only temperature
structure is as derived: no implementation bug.

## A2b.4 Trials (every trial run; `kw` = `k_wear_per_j`; Tf / Tr = axle lap-mean laps 3..; hot axle is the rear throughout)

eta scan at kw 5e-9 (low wear, so the cliff does not intervene):

| eta | kw | laps | Tf | Tr (= T_hot) | spread | lap-max | wear mean | wear max | off ticks |
|---|---|---|---|---|---|---|---|---|---|
| 0.00 | 5e-9 | 38 | 55.60 | 60.23 | 4.63 | 62.6 | 0.120 | 0.135 | 0 |
| 0.30 | 5e-9 | 39 | 74.53 | 81.67 | 7.14 | 87.4 | 0.117 | 0.135 | 0 |
| 0.40 | 5e-9 | 39 | 80.45 | 88.97 | 8.52 | 96.2 | 0.122 | 0.155 | 0 |
| 0.45 | 5e-9 | 39 | 83.38 | 93.11 | 9.72 | 101.0 | 0.129 | 0.181 | 0 |
| 0.47 | 5e-9 | 39 | 84.44 | **94.73** | 10.30 | 102.8 | 0.133 | 0.191 | 0 |
| 0.50 | 5e-9 | 39 | 85.77 | 97.13 | 11.35 | 105.3 | 0.139 | 0.205 | 0 |

`T_hot` is monotone in eta; the 95 +/- 3 C target is met for eta in about [0.44, 0.50]; chosen eta = 0.47 (root of `T_hot - 95`
near 0.47; not tuned further). eta is in the sanity band [0.2, 0.8].

kw search at eta 0.47 (target: four-wheel mean w(60 min) = 0.60 +/- 0.05):

| kw | laps | Tf | Tr | wear mean | wear max | max/mean | off ticks |
|---|---|---|---|---|---|---|---|
| 1.90e-8 | 39 | 85.30 | 96.55 | 0.5500 | 0.8007 | 1.456 | 0 |
| 2.00e-8 | 39 | 85.42 | 96.55 | 0.5816 | 0.8430 | 1.450 | 0 |
| **2.05e-8** | 39 | 85.55 | 96.64 | **0.6023** | 0.8692 | 1.443 | 0 |
| 2.20e-8 | 39 | 85.78 | 96.85 | 0.6565 | 0.9455 | 1.440 | 0 |
| 3.00e-8 | 33 | 86.80 | 98.47 | 0.8389 | 1.0000 | 1.192 | 24590 |

Eta re-check at the found kw: T_hot 96.64 C (inside 92..98), so eta = 0.47 stays. Full per-lap output with per-wheel
long/lat slip power: `docs/evidence/phase-6a/a2-calibration-eta0.47-kw2.05e-8-60min.txt`.

## A2b.5 Gate table at the calibrated point (eta 0.47, kw 2.05e-8)

| gate | requirement | result | |
|---|---|---|---|
| eta_heat sanity | in [0.2, 0.8] | 0.47 | pass |
| hotter axle lap-mean (laps 3..) | 95 +/- 3 C | 96.64 C | pass |
| four-wheel mean wear at 60 min | 0.60 +/- 0.05 | 0.6023 | pass |
| cooler axle lap-mean | >= 80 C | 85.55 C | pass |
| axle lap-mean spread | <= 15 C | 11.09 C | pass |
| wheel lap-max | <= 125 C | 104.9 C | pass |
| per-wheel lap-mean T slope, laps 5..end | within +/- 0.5 C/lap | +0.007 / +0.132 / +0.122 / +0.102 (FL FR RL RR) | pass |
| **max wheel wear at 60 min** | **<= 0.80** | **0.869** (FL 0.384, FR 0.594, RL 0.562, RR 0.869) | **FAIL** |
| off-track | 0 | 0 ticks | pass |
| prediction (not a gate): wear max / mean <= 1.3 | | 1.44 | not met |

Other numbers: 39 laps, fuel left 10.95 kg, `recovered_steps` delta 0, lap-time slope over laps 3.. +0.031 s/lap,
mean grip loss per lap `(1 - mean f_w) / n_laps` = 0.00161 (**not applied**; the placeholder stays), 60 slide events
over the 39 laps (about 1.5 per lap in this run, perceived |beta| > 10 deg).

The two wear conditions cannot both be met by `k_wear`: with the wear distribution above, `max <= 0.80` needs the
four-wheel mean <= about 0.55 (1.90e-8 gives mean 0.5500 and max 0.8007 in the same run), i.e. the lower edge of the
0.60 +/- 0.05 band is the only candidate and the wear max/mean ratio (1.44) is the cause.

## A2b.6 Evidence for the gate failure (per Amendment 1 (c): no model change; return to Opus)

Mean slip power per wheel over laps 3.. (W, long + lat; lateral part in brackets): FL 4502 (2425), FR 6309 (4185),
RL 7913 (4443), RR 9346 (5879). Wear rate is `k_wear (P / s_i)(1 + k_hot (T - T_opt)+)`: dividing by s_i (0.864 / 1.136)
gives 5211 / 7302 / 6966 / 8227 W, and RR runs at about 100 C (lap-mean) so its `k_hot` factor is about 1.4 (FR / RL about 91-92 C, factor about 1.04). The
imbalance is mostly **left/right** (a circuit-direction effect I did not trace further): the right wheels carry 1.4 times the slip power of the left wheels on the front and
1.18 times on the rear, FR/FL wear 1.55 and RR/RL
wear 1.55; the symmetric (L/R-equal) size factor of §12/§12b cannot absorb it. Rear mean abs slip ratio 0.0287 (not a
wheelspin pathology). The belief fires a few events per lap but `c_feel` stays calm in clean running.

Informal observation (not the contract S1 re-run): the original S1 instrument was run once while the asset still holds
the uncalibrated eta 0.5 / kw 8e-8 with the new geometry (90 C start): events per lap 0 / 1 / 2, lap-mean c_feel
1.000 / 0.995 / 0.990, min 0.983, off-track 0, perceived |beta| max 10.43 deg. Lap 3 has 2 events (> 1), so it would not pass
as the post-calibration S1 either way; the contract S1 re-run is only defined after an accepted calibration.

## A2b.7 State

- Asset `gt_slick_medium.tyre.json`: eta 0.5 / kw 8e-8 unchanged (calibration not accepted, nothing frozen);
  `DEG_PER_LAP_NOMINAL_PLACEHOLDER` unchanged; original S1 not re-run (formally).
- `cargo test --release --workspace` after the s_i change: 751 passed, 0 failed, 121 ignored (goldens unchanged, consumables-off path bitwise).
- No fixture (F1-F7, A6, race) preregistered or run. Stop-rule counter 0.
- Question for Opus: the max-wheel-wear gate (<= 0.80) versus the mean target (0.60 +/- 0.05) under a left/right-asymmetric
  circuit. Options for the decision (not acted on): gate on the wear of the axle mean / or the worst wheel against the cliff
  with a different target mean; an L/R-aware size or `k_hot` term; a different circuit-independent wear target.


---

# Amendment 2c — final calibration (docs/phase-6-tyres-fuel.md §12c): PASS, frozen

Date 2026-11-03. eta_heat 0.47 (accepted), k_wear calibrated on the most-worn wheel: max w(60 min) = 0.75 +/- 0.03.
Seed 0x6A05, solo gt_proto_a, aoyama_ring, race default, 60 min. Evidence: `docs/evidence/phase-6a/a2c-calibration-eta0.47-kw1.81e-8-60min.txt` (chosen point only).

## A2c.1 Trials (wear is ~linear in kw; secant from 2.05e-8 -> 0.869)

| kw | laps | T_hot | T_cool | wear FL FR RL RR | wear mean | wear max | off ticks | |
|---|---|---|---|---|---|---|---|---|
| 2.05e-8 (prior) | 39 | 96.64 | 85.55 | 0.384 0.594 0.562 0.869 | 0.6023 | 0.8692 | 0 | out of band |
| 1.77e-8 | 39 | 96.23 | 85.07 | 0.331 0.479 0.472 0.733 | 0.5036 | 0.7329 | 0 | in band (low edge) |
| **1.81e-8** | 39 | 96.26 | 85.16 | 0.339 0.495 0.483 0.751 | 0.5169 | **0.7506** | 0 | **chosen** |
| 1.85e-8 | 39 | 96.35 | 85.28 | 0.347 0.512 0.497 0.771 | 0.5318 | 0.7714 | 0 | in band (high edge) |

## A2c.2 Gate table at eta 0.47, k_wear 1.81e-8

| gate | requirement | result | |
|---|---|---|---|
| eta_heat sanity | [0.2, 0.8] | 0.47 | pass |
| hotter axle lap-mean (laps 3..) | 95 +/- 3 C | 96.26 C | pass |
| cooler axle lap-mean | >= 80 C | 85.16 C | pass |
| axle spread | <= 15 C | 11.09 C | pass |
| wheel lap-max | <= 125 C | 103.8 C | pass |
| lap-mean T slope laps 5.. (FL FR RL RR) | within +/- 0.5 C/lap | +0.004 / +0.041 / +0.090 / +0.072 | pass |
| max wheel wear w(60) (target 0.75 +/- 0.03) | <= 0.80 | 0.7506 (RR) | pass |
| four-wheel mean wear (report) | >= 0.40 | 0.5169 | pass |
| off-track | 0 | 0 ticks | pass |

Other: lap-time slope +0.0276 s/lap, fuel left 10.93 kg, recovered_steps delta 0, 53 slide events over 39 laps.

## A2c.3 deg_per_lap_nominal

Four-wheel mean grip loss per lap = `(1 - mean f_w(60 min)) / 39` = (1 - 0.9483) / 39 = **0.00133**
(`DEG_PER_LAP_NOMINAL_PLACEHOLDER` 0.0015 renamed `DEG_PER_LAP_NOMINAL` = 0.00133 in `crates/sim-driver/src/grip_belief.rs`).

## A2c.4 Frozen values

`TyreCompoundParams` defaults and `assets/tyres/gt_slick_medium.tyre.json`: eta_heat 0.47, k_wear_per_j 1.81e-8.
Test expectations updated for the defaults: `crates/sim-vehicle/tests/consumables.rs` (default-value asserts only).

## A2c.5 Original S1 (90 C start, calibrated asset; limits unchanged: <= 1 event/lap, lap-mean c_feel >= 0.98), run once

events/lap 0 / 0 / 0; lap-mean c_feel 1.000 / 1.000 / 1.000; min 1.0000; off-track 0; perceived |beta| p50 1.49 / p90 5.47 /
p99 9.10 / max 10.08 deg. **PASS.** (S1-neg and S1-pos, run in the same file: S1-neg 0/0/0; S1-pos 38/31/6 events, min c_feel 0.92: unchanged verdicts.)

## A2c.6 Tests

`cargo test --release --workspace`: 751 passed, 0 failed, 121 ignored; goldens unchanged (consumables-off path bitwise).
Stop-rule counter 0.
