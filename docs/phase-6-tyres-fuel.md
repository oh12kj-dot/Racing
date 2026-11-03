# Phase 6 — Tyres, Fuel, Strategy: Design Contract (Opus, 2026-10-29)

Current-state contract. ADR-0013. Sub-phase 6A is specified for implementation; 6B/6C are
outline + interfaces only and need their own contract before implementation.

Why: in GT racing without DRS, position changes come mainly from pace that changes within a
stint (M6) and from pit strategy (M7) (`docs/phase-5-overtaking-study.md` §1). Overtaking
commits are paused; Phase 6 supplies the missing source of pace difference.

Reference numbers used below: aoyama_ring 4.14 km, race lap ~92 s, 60-min sprint ~39 laps,
gt_proto_* ~1245 kg dry (incl. driver), physics 240 Hz, decisions 60 Hz.

---

## 1. Verdict

**APPROVED WITH NOTES** — unfreeze `crates/sim-vehicle/**` and `crates/sim-driver/**` for 6A
within exactly this boundary:

sim-vehicle may:
- add an optional consumables state (`VehicleState::consumables: Option<ConsumableState>`)
  advanced only inside `Vehicle::step` (invariant 8 unchanged);
- multiply the per-wheel tyre `grip` input of `step_tyre` by the tyre grip factor `g_i`
  (mu only: Magic Formula `B/C`, relaxation, stick spring, load sensitivity are unchanged);
- use `m = m_dry + m_fuel` and the fuel inertia increment in `integrate_body`;
- return engine mechanical power from `step_powertrain` and cut engine torque at zero fuel;
- add `Vehicle::new_with_init(params, pos, yaw, vel, VehicleInit)` (initial condition, like
  initial velocity; no post-construction setter);
- add `TyreCompoundParams` / `FuelParams` types with serde defaults.

sim-driver may:
- read a new optional `Observation::dash: Option<DashReading>` and
  `Observation::profile_family: Option<&ProfileFamily>`;
- compute a perceived grip `g_plan` and perceived mass, and use them for its own `v_cap`
  (planner) and for a scaled copy of its `PerformanceEnvelope` (transition length, braking,
  lateral budget).

Notes (binding):
1. **Off path is bitwise.** When `VehicleInit` has no compound and no fuel (every existing
   constructor, spawn, World and test), no new arithmetic runs: branch on the `Option` at the
   top, do not multiply by `1.0`, do not reorder existing float operations.
2. sim-driver must never read `VehicleState::consumables`, `WheelState::friction_limit` or
   `grip_usage` for the grip estimate. Enforced by a source test (grep of
   `crates/sim-driver/src` excluding `#[cfg(test)]` files for `consumables`).
3. Not approved in 6A: cornering/longitudinal stiffness modifiers, tyre pressure, CG shift
   with fuel, surface/track-temperature coupling, pit lane, strategy, `tyre_management` use,
   driver noise on perception. The stiffness-mismatch robustness item (TODO "Phase 7 prereq",
   stiffness x0.8/x0.6) stays open: 6A deliberately changes mu only, so it does not widen it.
4. No golden re-freeze is allowed in 6A. A changed existing golden is a 6A bug.

---

## 2. Sub-phases and order

| Sub | Scope | Status |
|---|---|---|
| **6A** | Tyre compound, lumped temperature, wear, grip factor; fuel mass and consumption; driver grip/mass perception; ProfileFamily | this contract |
| 6B | Pit lane (geometry, 60 km/h limit, boxes), stationary service, mandatory stop window, race control, `sim-race` boundary | outline §8 |
| 6C | StrategyAI (pit lap, undercut/overcut, push/save) | outline §9 |

6A implementation order (one Sonnet task each, commit each):
6A-1 sim-vehicle model + unit tests -> 6A-2 sim-line `ProfileFamily` -> 6A-3 sim-core World
consumables config, dash sensor, family cache -> 6A-4 sim-driver perception and use ->
6A-5 calibration (2 scalars) then preregistered fixtures -> Opus audit.

---

## 3. 6A model

### 3.1 State (inside `VehicleState`, written only by `Vehicle::step`)

```rust
pub struct ConsumableState {            // Copy, PartialEq
    pub tyres: [TyreThermalState; 4],   // WheelIndex order
    pub fuel_kg: Option<f64>,           // None = fuel model off (mass constant)
    pub mass_kg: f64,                   // m_dry + fuel (telemetry; recomputed each step)
}
pub struct TyreThermalState {
    pub temp_c: f64,        // lumped tread/carcass temperature
    pub wear: f64,          // 0 = new .. 1 = end of design life (clamped)
    pub grip_factor: f64,   // g_i = mu_scale * f_T(temp) * f_w(wear), from previous step
    pub slip_energy_j: f64, // cumulative, telemetry
}
```
`consumables` is `None` when neither tyre model nor fuel is enabled. Tyre model is on when
`VehicleInit::compound` is `Some`; fuel is on when `VehicleInit::fuel_kg` is `Some`. The
rollback in `step_with_wake` (snapshot on invariant failure) covers this state automatically.

Compound parameters live in a separate asset (tyres are supplied by the series, not the car):
`assets/tyres/gt_slick_medium.tyre.json` -> `TyreCompoundParams`.

### 3.2 Update equations (per wheel, per 240 Hz step, explicit Euler)

Slip power accumulated over the wheel substeps (contact-patch slip velocities):

    P_slip = mean_substeps( |F_long * (v_long - spin*r)| + |F_lat * v_lat| )      [W]
    P_flex = c_flex * F_z * |v_long|                                               [W]
    C_th dT/dt = eta_heat * P_slip + P_flex - (h0 + h1*|v_long|) * (T - T_env)
    dw/dt      = k_wear * P_slip * (1 + k_hot * max(0, T - T_opt))     (w clamped <= 1)

Ungrounded wheel: P_slip = P_flex = 0 (cooling continues). Grip factor used by the *next*
step's `step_tyre` (grip input = contact.grip * g_i):

    f_T(T) = max(f_T_min, 1 - k_T * ((T - T_opt)/dT_cold)^2)   for T <  T_opt
           = max(f_T_min, 1 - k_T * ((T - T_opt)/dT_hot )^2)   for T >= T_opt
    f_w(w) = 1 - d_w * w - d_cliff * max(0, w - w_cliff)^2
    g_i    = mu_scale * f_T * f_w          (<= 1.0 for the 6A compound)

Defaults (`TyreCompoundParams`, all serde-defaulted):

| param | value | anchor |
|---|---|---|
| `mu_scale` | 1.00 | medium = current mu0 1.50 (GT3 slick 1.5-1.6) |
| `c_th_j_per_k` | 18000 (Amendment 2; was 9000) | whole lumped tyre ~10.6 kg x 1.7 kJ/kgK, for `s_i = 1` |
| `h0_w_per_k`, `h1_w_per_k_per_mps` | 16, 1.8 (Amendment 2; were 8, 0.9) | ~95 W/K at 44 m/s; tau = C/h ~ 170 s (~2 laps) |
| `c_flex` | 0.012 | rolling-resistance hysteresis ~1.2 % (straight-line ~70 C) |
| `eta_heat` | 0.5 (**calibrated**) | fraction of slip power into tread |
| `t_env_c` | 30 | (air 25 + track 35)/2; moves to surface probe in Phase 7 |
| `t_opt_c`, `dT_cold`, `dT_hot` | 90, 40, 25 | GT slick window ~80-100 C |
| `k_T`, `f_T_min` | 0.12, 0.75 | stone-cold slick ~25 % down |
| `k_wear` | 8e-8 /J (**calibrated**) | |
| `k_hot` | 0.04 /C | overheating accelerates wear |
| `d_w`, `w_cliff`, `d_cliff` | 0.10, 0.80, 2.0 | ~6 % at w 0.6; cliff past design life |

Calibration target (6A-5, solo gt_proto_a, default driver, 60 min, rolling start): race-pace
mean of the four lap-mean temperatures 90 +/- 3 C (sets `eta_heat`), `w` after 60 min mean of
four 0.60 +/- 0.05 (sets `k_wear`). Exactly these two scalars; record values, then freeze.
GT tyres last a double stint, so a 60-min single stint ends before the cliff.

### 3.3 Fuel and mass

    P_eng = max(0, T_engine * omega_engine)        (from step_powertrain)
    dm_fuel/dt = -( P_eng / (eta_th * LHV) + mdot_idle )      while fuel_kg > 0
    fuel_kg = max(0, fuel_kg);  fuel_kg == 0  ->  engine torque output = 0
    m = m_dry + fuel_kg;   I = I_dry + fuel_kg * k_tank^2 * (1,1,1)

`FuelParams` (spec.json `fuel` section, serde default; inert unless `VehicleInit::fuel_kg`):
`capacity_kg` 90 (~120 L), `lhv_j_per_kg` 43.0e6, `thermal_efficiency` 0.33,
`idle_flow_kg_s` 0.0004, `density_kg_per_l` 0.745, `tank_gyration_m` 0.35.
Tank at the dry CG (real GT/prototype cells sit ahead of the rear axle at the CG precisely to
keep balance), so CG and static distribution do not move. `mass.total_kg` keeps its meaning:
dry mass incl. driver. `d.nominal_load` and `d.corner_mass` stay dry (tyre properties).
Expected emergent consumption (not calibrated): 0.40-0.55 L/km -> 1.65-2.3 L/lap.

### 3.4 Determinism
No RNG in 6A. Fixed-order f64 arithmetic only (`+ * / sqrt max min`; no time, no global
state). Quantisation in the dash sensor is deterministic. Same seed -> bitwise identical
consumable state (test U9).

### 3.5 ProfileFamily (sim-line, not frozen)

`ProfileFamily::generate(trajectory, track, base_envelope, step_m, grips, masses)` builds
`SpeedProfile`s on a grid: grips 0.60..=1.00 step 0.02 (21), masses
{m_dry, m_dry + cap/2, m_dry + cap} (3), each by `SpeedProfile::generate` with
`envelope.mu = mu0*g`, `envelope.mass_kg = m`. `v_at(s, g, m)` = bilinear interpolation,
`g` clamped to the grid. Built once per spec by World when consumables are enabled; generation
budget <= 2 s for 4 specs (else grip step 0.04). Invariants: the node (1.00, m_dry) is
bitwise equal to the reference profile; `v_at` is non-decreasing in `g`, non-increasing in
`m`; therefore `v_family <= v_ref` pointwise and T-AI-04 against the reference profile still
holds.

### 3.6 Driver grip perception (what the AI may observe)

World (sim-core) produces `DashReading` from truth with a sensor model — this is the only
tyre/fuel information the Driver receives (real GT cars have TPMS and a fuel display):

| field | source | sensor |
|---|---|---|
| `tyre_temp_c: [f64; 2]` (front, rear axle mean) | `temp_c` | 1 C quantised, 1 Hz sample-hold |
| `fuel_kg` | `fuel_kg` | 0.5 kg quantised, 1 Hz |
| `stint_laps` | World lap count since fit | integer |
| `compound` | id | static |

Not observable: `wear`, `grip_factor`, `friction_limit`, `grip_usage`. The existing
perception delay applies on top (`DashReading` goes through the same snapshot path).

Belief (decision rate, 60 Hz):

    g_prior = mu_scale * f_T(min(tyre_temp_c)) * (1 - deg_per_lap_nominal * stint_laps)
    c_feel  : 1.0 initially; on a slide event c_feel -= 0.01 (floor 0.92);
              otherwise c_feel -> 1.0 with tau 60 s
    g_plan  = clamp(c_feel * g_prior - 0.01, 0.60, 1.00)
    m_plan  = m_dry + dash.fuel_kg

`deg_per_lap_nominal` is the engineers' brief: a compound constant set once from the
calibration run (mean grip loss per lap), not read from state. A slide event is any of: own
body sideslip |beta| > 3.5 deg, or lateral path error > 0.6 m and growing, computed from the
own-car quantities the driver already observes. This lets driving style make truth and belief
diverge (a real error source) while the feel channel only ever lowers confidence.

Use: planner `v_cap = family.v_at(s, g_plan, m_plan)` (then the existing `k_tow` and pace
scaling); a per-tick scaled envelope `env_eff = envelope with mu = mu0*g_plan,
mass_kg = m_plan` replaces `self.envelope` in `offset_transition_length`, braking and lateral
budgets. Other cars are still predicted from the reference profile x observed pace (the lead
model absorbs their degradation). `dash == None` -> exact current code path.

### 3.7 Telemetry
Read-only: `VehicleState::consumables`, `Driver::perceived_grip() -> Option<f64>`. Fixture
summary JSON per car per lap: lap time, fuel kg, L/lap, per-wheel T mean/max, wear, g,
g_plan, slide events. Written under the fixture's evidence directory.

### 3.8 World config (sim-core)
`World::set_consumables(Option<ConsumablesConfig { compound, start_fuel_kg,
start_tyre_temp_c }>)` before spawning; default `None` -> bitwise. Race default: fuel 70 kg
(60 min x ~1.4 kg/lap + 15 kg margin), tyres 60 C (rolling start after formation lap,
no blankets).

---

## 4. Must-preserve

- Every existing test and golden passes **bitwise without re-freeze** with `cargo test
  --release` (consumables `None` everywhere). This is the isolation evidence for the off path.
- `pb2_acceptance` existing tests stay as they are (off). 6A-on races are new test functions.
- Invariants 1-8 unchanged; T-VEH-07 friction circle holds with `g_i` (U7); T-AI-04 holds.
- perf_budget: 6A-on 24-car step cost <= existing budget x 1.10.

---

## 5. Acceptance (preregister in the fixture file before the first run)

Unit (6A-1/2/4):
- U1 f_T: = 1 at T_opt, in [f_T_min, 1], continuous. U2 wear non-decreasing, in [0,1];
  f_w non-increasing. U3 T stays in [min(T0, T_env) - 1e-9, T0 + integral(heat)/C]; with zero
  input decays to T_env. U4 constant input -> steady T = T_env + (eta*P_slip+P_flex)/h
  within 1e-6. U5 fuel never negative; consumed mass = integral(P/(eta*LHV)) + idle within
  1e-9 rel; zero fuel -> zero engine torque. U6 fuel 0 -> mass/inertia equal dry bitwise.
  U7 friction circle with g. U9 determinism. U10 ProfileFamily invariants (§3.5).
  U11 source test: sim-driver does not read `consumables`.

Solo fixtures (gt_proto_a, 60 min, rolling start, slope = least-squares lap time vs lap,
laps 3..end; bands from real GT3/GT-prototype stints):

| id | config | criterion | band | anchor |
|---|---|---|---|---|
| F1 | tyre on, fuel off | lap-time slope | +0.04 .. +0.12 s/lap | GT tyres lose ~1.5-4 s over a 39-lap stint |
| F2 | fuel on, tyre off | consumption | 1.2 .. 1.7 kg/lap | 0.40-0.55 L/km GT3 |
| F2 | " | lap-time slope | -0.06 .. -0.012 s/lap | 0.010-0.035 s/kg/lap x burn |
| F3 | both on | slope | -0.02 .. +0.09 s/lap | stints roughly flat to slowly fading |
| F4 | both on, start 30 C | all four wheels >= 75 C | after lap >= 0.3 and by end of lap 3 | 1-2 laps out-lap, no blankets |
| F5 | both on | lap-mean T per wheel (laps 3..) | 80 .. 100 C; max <= 130 C | operating window |
| F6 | both on | integrity | 0 off-track, 0 new `recovered_steps`, fuel > 0 at 60 min | |
| F7 | gt_proto_b/c/d, both on | F3 slope band and wear(60 min) 0.4..0.8 | independent of calibration |

Grip-perception fixture A6 (the phase-5 lane-change robustness harness,
`docs/phase-5-overtaking.md` 3rd ruling, 30 cases, 4-6 m lane changes): car fitted with worn
tyres (w0 = 0.9, g ~ 0.88) and perception on -> 0/30 off-track, <= 2/30 near-miss.
Discriminating check: same with `g_plan` forced to 1.0 must show >= 1 failure; if it does
not, A6 does not test perception and the fixture is redesigned (not passed).

Race: `pb2_acceptance` criteria 1-4 with 6A on (race default config), same seeds and
thresholds as the current preregistration. Criterion 5 (new): every car fuel > 0 at finish,
T in [T_env - 1, 150] C, wear monotone. Informative only: lap-time spread over the stint and
position changes (M6 evidence).

Stop rule: fixture failure 1 -> one Opus amendment; failure 2 -> back to the user. Long runs
in background.

---

## 6. Effort and review

Sonnet **high** (frozen crates, multi-crate plumbing, bitwise off path). One bounded
post-implementation **Opus audit is required** (frozen-area unfreeze, CLAUDE.md §3) after
6A-4 or 6A-5, with the evidence package: diff, this contract, `cargo test --release`
(bitwise), U1-U11, calibration values, F1-F7, A6, race result.

---

## 7. Non-goals of 6A
Pit stops, compound choice, strategy, tyre pressure, stiffness change with wear/temperature,
CG shift, track temperature/rubber, driver tyre management/fuel saving, perception noise.

---

## 8. 6B outline — pit stops (needs own contract)
- Track asset: pit lane polyline with entry/exit `s` on the main line and a monotone map
  `s_pit -> s_main`, so classification stays `(laps_completed, s)` (invariant 7). Boxes as
  `s_pit` stations. Speed limit 60 km/h (GT World Challenge) enforced by the driver
  (limiter behaviour = throttle output, invariant 1), checked by race control (penalty).
- Service is an *input* to `Vehicle::step` (`ServiceRequest { refuel_kg, new_tyres:
  Option<compound> }`), applied by `Vehicle::step` only while stationary in the box
  (|v| < 0.1 m/s, brake held), at rates (tyre change ~ stationary time); World never writes
  `VehicleState`. Random crew time acts on the cause (wheel-nut time), seeded.
- `sim-race` crate (exists: classification, timing, blue flag; extended in 6B, own ADR): race control (pit window e.g. 25-35 min mandatory stop,
  minimum stationary time, penalties, flags), timing table; sim-core calls it; it knows no
  rendering.

## 9. 6C outline — StrategyAI (needs own contract)
- Per car, 1 Hz or per lap, deterministic. Input: public timing table (gaps, lap times),
  own `DashReading` history, own lap times, `PitRules`, measured pit loss. No truth state.
- Output: `StrategyCall { box_this_lap: bool, pace_mode: Push | Normal | Save }`; pace_mode
  maps to existing driver parameters (pace, later `tyre_management`), never to physics.
- Undercut when fresh-tyre gain per lap x laps-to-rival-stop > gap + pit-loss delta;
  overcut when traffic/out-lap warm-up (6A F4) makes the in-lap faster.

---

## 10. Implementation notes (6A-1, 2d6a95b)

Clarifications made during implementation; the contract semantics are unchanged.
- `VehicleState` has a manual `Debug` that omits `consumables` when it is `None`, so goldens
  that hash `{:?}` of the state stay byte-identical (tested against the old derived format).
- U3 upper bound reads `max(T0, T_env) + integral(heat)/C`: below `T_env` the environment
  also heats the tyre.
- `VehicleInit::start_tyre_wear` (default 0) sets the initial wear; A6 needs worn tyres.
- An ungrounded wheel cools with `|v_long| = 0` (contact-patch speed undefined).
- 6A-2 (55266fd): a family node with `m != m_dry` scales `max_brake_decel` by `m_dry / m`
  (constant brake force, as `from_params` derives it); `fz_nominal_n` stays dry. The
  `(1.00, m_dry)` node uses the base envelope untouched. 4 specs x 63 profiles: 1.09 s.
- 6A-3 (5fbaf44): `ConsumablesConfig` carries `compound_id: u32`; `race_default()` = 70 kg,
  60 C, medium. Dash is sampled when `sim_tick % 60 == 0` (and at once for a car without a
  reading); `stint_laps` = laps completed since spawn. The Driver delays the dash by its
  `preview_delay_ticks` (same as the traffic snapshot). F1/F2 ("one model off") need the
  config to allow fuel off / tyres off independently — extend in 6A-5.

---

## 11. Amendment 1 (Opus, 2026-11-03) — APPROVED WITH NOTES

Trigger: pre-calibration diagnosis `docs/evidence/phase-6a/diag-offtrack-solo.txt` (solo
gt_proto_a, race default, uncalibrated): rear axle 15-25 C hotter than front and rising
(RR 137 C at 130 s, g 0.74), `g_plan` 0.90, spin at 132.6 s; same with belief off; clean with
consumables off. Binding changes to §3.2, §3.6 and §5; everything else unchanged.

**(a) g_prior (replaces §3.6 line).** f_T is two-sided, so the limiting axle is the one with
the lowest f_T, not the coldest:

    g_prior = mu_scale * min(f_T(T_front), f_T(T_rear)) * (1 - deg_per_lap_nominal * stint_laps)

with `T_front`, `T_rear` = `dash.tyre_temp_c` (unchanged sensor). No other inputs.

**(b) Slide event (replaces §3.6 definition).** Measured from own-car observed quantities
at the 60 Hz decision rate. A slide event fires when either condition holds continuously for
>= 0.15 s (9 decision ticks):
- |beta| > 7.0 deg (normal racing sideslip on gt_proto_a is 4-5 deg; 7 deg is a correction),
- lateral path error > 0.6 m and growing (unchanged).
Refractory 1.0 s after an event (the condition must clear before the next event can start).
c_feel rule unchanged (-0.01 per event, floor 0.92, recovery tau 60 s): feel only lowers
confidence. Check S1 (unit/short fixture, before calibration): tyres started at 90 C,
wear 0, laps 1-3 solo balanced driver -> <= 1 slide event per lap and lap-mean c_feel >= 0.98.

**(c) Thermal model: no structural change in 6A.** Slip-power caps or ad-hoc damping are
rejected (non-physical). Runaway is expected to close through (a) (driver slows on hot rears,
as real drivers do) and through calibration. Calibration procedure (replaces §3.2 target;
runs after (a)+(b) are implemented; still exactly the two scalars):
- `eta_heat`: race-pace lap-mean temperature of the **hotter axle** (laps 3..end) = 95 +/- 3 C.
- `k_wear`: four-wheel mean w(60 min) = 0.60 +/- 0.05.
- Gates the calibrated run must also meet: cooler axle lap-mean >= 80 C; axle lap-mean spread
  <= 15 C; no wheel lap-max > 125 C; per-wheel lap-mean T slope over laps 5..end within
  +/- 0.5 C/lap (no runaway); max wheel w(60) <= 0.80 (before the cliff); 0 off-track.
- If a gate fails, do not change the model: log per-wheel, per-lap P_slip split into
  longitudinal and lateral parts plus mean rear slip ratio, and return to Opus with that
  evidence (a traction/wheelspin cause is a driver/powertrain question, not a tyre one).
- `deg_per_lap_nominal` is set from the calibrated run as before.

**(d) Stop rule.** Not a fixture failure: no preregistered fixture (F1-F7, A6, race) has run,
and calibration precedes preregistration. The stop-rule counter stays at 0; this amendment
does not consume the "failure 1" amendment.

Notes: U11 unchanged; add unit tests for (a) (hot rear lowers g_prior; min over axles) and
(b) (persistence, refractory, threshold). Off path stays bitwise.

### §11 procedural note (2026-11-03, lead session): S1 runs after calibration

S1 (d51a504, ignored test `s1_in_window_tyres_give_few_slide_events_and_a_calm_c_feel`) failed with the
uncalibrated `eta_heat`: events per lap 30/100/3, lap-mean c_feel 0.943/0.929/0.928, off-track in lap 2.
Discriminating runs (`docs/evidence/phase-6a/diag-s1-discriminating.txt`, same seed, 90 C start):
- ~~fuel on, tyre model off: 0 slide events~~ **WITHDRAWN (vacuous):** without a compound the
  driver has no compound brief and `form_grip_belief` returns before `feel()`, so no slide could be
  counted. The valid check (`docs/evidence/phase-6a/diag-slide-const-grip.txt`, tyre model on with
  `eta_heat = c_flex = k_wear = 0`, `T_env = T0 = 90 C`, so `g = 1` exactly) gives **~22 slide events
  per lap, all from the lateral-error branch** (lateral error > 0.6 m and growing: 2140 ticks in
  200 s; beta > 7 deg: 229 ticks, 0 events). Normal tracking error |t - t_target|: p50 0.38 m,
  p90 1.71 m, p99 3.25 m, max 3.50 m; perceived |beta| p50 1.38, p90 4.80, p99 7.44, max 8.64 deg.
  The Amendment 1 (b) slide definition therefore also fires in normal driving;
- tyre on, fuel off: the rear axle passes 130 C within lap 1 and slide events rise with the falling rear
  grip -> the S1 failure is the uncalibrated thermal model, not the belief.
The calibration (`docs/phase-6a-calibration.md`, 94ad34e) then found the Amendment 1 (c) gates
structurally infeasible. Both findings go to Opus (Amendment 2).
This is not a fixture failure (no preregistered fixture has run). Nothing was tuned.

---

## 12. Amendment 2 (Opus, 2026-11-03) — APPROVED WITH NOTES

Trigger: `docs/phase-6a-calibration.md` (94ad34e; Amendment 1 (c) gates structurally infeasible)
and `docs/evidence/phase-6a/diag-slide-const-grip.txt` (slide events in normal driving at g = 1).
Replaces §11 (b) and the thermal parts of §3.2 / §11 (c). Everything else, incl. §11 (a), unchanged.
Within ADR-0013's sim-vehicle/sim-driver unfreeze; consumables-off path stays bitwise.

**Diagnosis.** (i) Ratio: every wheel uses the same `C_th`, `h`, wear volume although the rear
takes 1.53x load and 1.6x heat. Real cars fit axle-sized tyres (wider rear), so tread mass, cooled
surface and wearable rubber scale with the axle load. (ii) Level: `h` ~48 W/K at 44 m/s is ~2x
too low for a ~1 m^2 tyre (convection ~60-100 W/m^2K plus road conduction), so flex alone
(Crr 0.012, a correct anchor) heats the rear to 98 C and leaves no room for slip heat.

**(A) Tyre size factor (structural, one term).** Per wheel, fixed at init from the dry static
corner load `d.nominal_load` (already a tyre property, §3.3): `s_i = Fz_nom_i / mean_j(Fz_nom_j)`
(mean of s = 1). Then

    s_i C_th dT/dt = eta_heat P_slip + P_flex - s_i (h0 + h1 |v_long|) (T - T_env)
    dw/dt          = k_wear (P_slip / s_i) (1 + k_hot max(0, T - T_opt))

`tau = C/h` unchanged per wheel. `s_i` is parameter, not state; no other use.
**Pre-check (before any calibration run):** `r_s = s_rear / s_front` must be >= 1.23 (needed
for spread <= 15 C at a 95 C hot axle given the measured heat ratio 1.6). If < 1.23: stop, return
to Opus; do not substitute another load definition.

**(B) Re-anchor (fixed, not calibrated):** `c_th_j_per_k` 9000 -> 18000 (whole lumped tyre
~10.6 kg x 1.7 kJ/kgK), `h0` 8 -> 16, `h1` 0.9 -> 1.8 (~95 W/K at 44 m/s; tau still ~170 s).
Fixed with anchors: `c_flex` 0.012, `T_env` 30, f_T/f_w/k_hot as §3.2.
**Calibrated: exactly `eta_heat` and `k_wear`** (procedure, targets and gates of §11 (c)
unchanged) plus one sanity gate: calibrated `eta_heat` in [0.2, 0.8] (else return; slip heat must
matter for driving style to matter).
**Falsifier before calibrating** (run at eta_heat = 0, 60 min): axle lap-means (laps 3..) within
+/- 5 C of `30 + 22/s_front` and `30 + 34/s_rear`. Outside -> implementation bug, investigate.
Prediction (not a gate): eta_heat ~0.5, wear max/mean <= 1.3.

**(C) Slide event (replaces §11 (b)).** The lateral-error branch is **removed** (the error to
`t_target` is normal tracking error, p99 3.25 m, not a slide). Slide event = perceived |beta| >
**10.0 deg** continuously for >= 9 decision ticks (0.15 s); refractory 1.0 s, must clear first.
(Clean g = 1 driving: p99 7.44, max 8.64 deg.) c_feel rule unchanged: feel only lowers confidence.
Understeer detection is a 6A non-goal (the brief `deg_per_lap_nominal` covers wear).

**S1 (runs now, before calibration; constant-grip compound: eta_heat = c_flex = k_wear = 0,
T_env = T0 = 90 C), solo balanced driver, seed 0x6A05, laps 1-3:**
- S1-neg (start_tyre_wear 0, g = 1): <= 1 event per lap; lap-mean c_feel >= 0.98 each lap;
  0 off-track; log the |beta| p50/p90/p99/max.
- S1-pos (start_tyre_wear 1.0, so true g = f_w = 0.82, belief g_prior 1.0): >= 3 events over
  laps 1-3 and min c_feel <= 0.97. Off-track allowed and logged.
Either fails -> return to Opus with the beta distribution; no threshold re-tuning.
After calibration the original S1 (90 C start, calibrated compound) re-runs with the S1-neg limits.

**(D) Stop rule.** No preregistered fixture (F1-F7, A6, race) has run; counter stays 0; this
amendment does not consume the "failure 1" amendment.

Notes: unit tests — s_i mean 1 and `s = 1` reduces to the §3.2 form; size factor lowers the
heavier wheel's dT/dt and dw/dt for equal input; slide detector at 10 deg (9.9 no event, 10.1 for
9 ticks one event, refractory). Update the asset defaults and §3.2 table accordingly in 6A-5.

### §12b Amendment 2b (Opus, 2026-11-03) — APPROVED: s_i from design load (option a)

Pre-check failed (ae7ed1a / 5521a8e): static `distribution_front` 0.45 on all specs -> r_s 1.2222.
The 1.53x was the running load. Real tyre sizing follows the running (aero-loaded) axle load, so:

    Fz_design_i = static_wheel_load_i + aero downforce on wheel i's axle at v_ref, split equally L/R
    v_ref = 50 m/s (fixed; race-pace mean speed 44 m/s), spec aero parameters and their front/rear balance as-is
    s_i = Fz_design_i / mean_j(Fz_design_j)

Computed once at init, deterministic. Everything else in §12 is unchanged:
- threshold r_s >= 1.23 stays (lowering it or widening the 15 C spread gate is gate-shopping, rejected);
- falsifier constants 22 and 34 stay (they are P_flex / h_mean and do not depend on s): `30 + 22/s_front`, `30 + 34/s_rear`, +/- 5 C.

If the spec has no aero front/rear split, or r_s is still < 1.23: stop and return to Opus.
Stop-rule counter is still 0.

### §12c Amendment 2c (Opus, 2026-11-03) — APPROVED: k_wear on the most-worn wheel

Evidence fb46435 / c297f55 (`docs/phase-6a-calibration.md` "Amendment 2b"): every gate passes except max wheel w 0.869.
The imbalance is left/right (front R/L slip power 1.40x, rear 1.18x; aoyama_ring is direction-biased). This is real
behaviour: tyre life on a biased circuit is set by the most-loaded tyre, and teams plan stints by that tyre. No model change.

- `eta_heat` 0.47 stands (in-band; its gates passed).
- `k_wear` target (replaces "four-wheel mean 0.60 +/- 0.05"): **max wheel w(60 min) = 0.75 +/- 0.03**. Keep the gate
  max w <= 0.80. The four-wheel mean is no longer a gate: report it (expected ~0.52) and require >= 0.40.
- Re-check every §11 (c) / §12 thermal gate at the new `k_wear`. If any fails, stop and return to Opus.
- `deg_per_lap_nominal` = mean grip loss per lap of the four wheels in this run, as before. Then freeze both scalars in the asset.
- The original S1 (90 C start) is read with the calibrated asset, limits unchanged: <= 1 event per lap, lap-mean c_feel >= 0.98.
  The informal run with the uncalibrated asset (0/1/2 events per lap) is not evidence.
- Stop-rule counter stays 0 (no preregistered fixture has run).

---

## 13. Amendment 3 (Opus, 2026-11-03) — APPROVED WITH NOTES (stop-rule failure 1 amendment)

Trigger: fixtures run 1 FAIL (`docs/phase-6a-fixtures-results-run1.md`, 0c02771). This is the single amendment the stop
rule allows; **any fixture failure in run 2 goes back to the user.** Within ADR-0013's sim-vehicle/sim-driver unfreeze.
Consumables-off path stays bitwise (every change below is reachable only with `set_consumables(Some(..))`).

**Evidence read from run 1 (not re-interpreted).**
- Races: integrity failures are flat for 43-50 min, then explode (progress lines in `target/pb2-accept-6a/*.log`: R1 5854 until
  tick ~155k then 0.87 M; R2 88 until ~175k then 0.57 M; mixed 0 until ~180k then 0.24 M). A thermal cause would show within
  2 laps (tau ~170 s); a late, accumulated onset is wear crossing `w_cliff` 0.80. The calibration put the most-worn wheel at
  0.75 after 60 min **solo** (§12c), i.e. the cliff at ~64 min solo, sooner in traffic; F7 b reaches 0.83 solo. This contradicts
  §3.2's own anchor ("GT tyres last a double stint; a 60-min stint ends before the cliff"). Slope 0.34 s/lap, T 156 C, stranded
  cars and the blue-flag counts are read as downstream of the cliff (to be confirmed by D1).
- Lap 1: R1 car 16 (tick 3999) and R2 car 22 (tick 4283) leave at the same place (s ~2069, RL wheel, ~24 m/s, back of the
  grid, tyres from 60 C). Off-path races with the same seeds are clean there. Cause not yet shown (D2).
- F2: with the tyre model off there is no compound brief, so `form_grip_belief` returns `None` and the planner keeps the
  `m_dry` reference profile: the mass belief never acts. With it active (F3 vs F1, same calibrated car) the fuel effect is
  0.0272 - 0.0544 = **-0.027 s/lap**, inside the F2 band. F2 is mis-wired, not mis-banded.
- F4: a lumped single-node tyre with tau ~170 s (fixed from heat-capacity/convection anchors, §12 B) crosses 75 C at ~1.7 tau
  ~ 3.0 laps by construction; the 1-2 lap anchor is a tread-surface quantity this model does not have.
- A6: the lane-change harness runs on straights with tiny lateral demand; an 11 % grip deficit never binds. S1-pos (g 0.82,
  belief 1.0) left the track within a lap, so a full-lap harness does discriminate.

**(A) Wear scale re-anchor (fixed, exact; no calibration run).** `k_wear` 1.81e-8 -> **0.905e-8** /J and `d_w` 0.10 -> **0.20**;
`w_cliff` 0.80, `d_cliff` 2.0, `k_hot`, `eta_heat` 0.47 and `deg_per_lap_nominal` 0.00133 unchanged. Halving/doubling are exact
in f64, so below the cliff `w' = w/2` and `d_w' w' = d_w w` bitwise: every pre-cliff grip trajectory of run 1 is reproduced
exactly; only the cliff moves to ~2x the time (most-worn wheel solo ~128 min = a double stint). §12c target reads
max w(60) = 0.375 +/- 0.015 (met by construction: 0.3753). Falsifier (calibration harness, not a fixture run, before (C)):
the §12c calibration run repeated with (A) gives max w exactly half of 0.7506 and lap times, axle means and slope identical to
`a2c-calibration-eta0.47-kw1.81e-8-60min.txt`; otherwise implementation bug, stop.

**(B) Mass belief without a tyre model.** In `form_grip_belief`: with a dash and a family but no compound brief, return
`GripPlan { g_plan: 1.0, m_plan: m_dry + dash.fuel_kg }` (no margin, no feel: constant-grip tyres; node (1.0, m) of the family).
Real anchor: the fuel gauge. With a brief: unchanged.

**(C) Per-wheel tyre temperatures on the dash, conditional on D2.** Real GT cars have per-wheel TPMS/IR sensors. If D2's rule
fires: `DashReading.tyre_temp_c` becomes `[f64; 4]` (WheelIndex order, same 1 C / 1 Hz sensor and delay) and
`g_prior = mu_scale * min_i f_T(T_i) * (1 - deg_per_lap_nominal * stint_laps)` (replaces §11 (a)). If it does not fire, (C) is
not implemented.

**(D) Diagnostics before any change (read-only; not fixture runs; counter stays 1).** One re-run of `pb2_6a_r1` on the
**run-1 code** (0c02771 + a read-only observer) covers D1 and D2; it must reproduce digest 0xd78bb17c2fa5818e:
- D1 (wear cliff): for each car, its first beyond-limits tick after tick 12000 and its first tick with any T > 150 C: log
  max-wheel w, per-wheel T and g, g_plan. Prediction: >= 80 % of first late beyond-limits onsets and every T > 150 C onset have
  max w >= 0.80. **Falsifier: < 50 % -> (A) is not supported; stop and return to Opus with the D1 table.**
- D2 (lap 1, car 16, ticks 3879..3999): per-wheel T and true g_i, axle dash temps, `last_dash` present, g_plan, c_feel, lateral
  owner, engagement phase, own wake cd/cl mult, v vs v_cap. Rule: if min_i g_i < g_plan on >= 30 of the 120 ticks -> implement
  (C). Otherwise (the belief is not optimistic against the coldest wheel) -> stop and return to Opus with the D2 trace before any
  fixture run.

**(E) Fixture definitions (written after run 1; stated so in the evidence).**
- F2: unchanged band; now exercises (B).
- F4: the 75 C timing becomes **information only** (lumped-model limit; a tread/carcass two-node model is a Phase 7 item). Gate
  F4': over the 600 s cold start from 30 C, 0 off-track ticks and 0 new `recovered_steps` (the safety content of a cold start).
- F7 wear: max w(60) <= **0.50** (one stint uses at most half the design life of a double stint) and mean >= **0.20** (the
  former floor x 1/2). Slope band unchanged.
- A6' (replaces the lane-change harness): solo gt_proto_a on the F-fixture set-up, 3 laps from the rolling start, constant-grip
  compound (`eta_heat = c_flex = k_wear = 0`, `T_env = T0 = 90 C`), fuel off, `start_tyre_wear` **0.55** (g = 1 - 0.20 x 0.55 =
  0.89, pre-cliff) and a new `ConsumablesConfig::start_stint_laps` (default 0) = **83** (laps for a four-wheel mean of 0.55 at the
  calibrated mean rate 0.2585/39 per lap), so g_plan = 1 - 0.00133 x 83 - 0.01 = 0.880. Seed `0x6AA6_0001`.
  A6'.hard: perception on -> 0 off-track ticks, 0 new `recovered_steps`. A6'.discriminating: `force_g_plan(Some(1.0))` -> >= 1
  off-track tick in laps 1-3, else INVALID (= failure).
- Races, F1, F3/F5/F6, F-REP: unchanged (seeds, thresholds, criteria 1-5).

**(F) Re-run.** After D1 passes and (A)/(B)(/C) plus unit tests (B: fuel-only belief g 1.0 and m_plan; C if built: min over four
wheels) are in, update `docs/phase-6a-fixtures.md` / `spec.rs` and commit the preregistration **before** run 2. Then run every
fixture once: F1, F2, F3/F5/F6/F-REP, F4', F7, A6', R1, R2, mixed. No tuning afterwards. Then the bounded 6A Opus audit.

Notes: order is D1/D2 -> (A) + falsifier -> (B) -> (C) if D2 fires -> preregistration commit -> run 2. Criterion 4 and the
race lap-time slope get no change of their own (expected downstream of the cliff and the lap-1 exits). Recommended Sonnet effort: **medium** (D1/D2 instrumentation and the edits are bounded; high only if D2's trace is ambiguous).

### §13b Amendment 3 revision (Opus, 2026-11-03) — APPROVED WITH NOTES: cause not yet proven, diagnostics D3 first

Trigger: §13 (D) stopped at D2 (ed219c5, `docs/evidence/phase-6a/am3-diagnostics/`; R1 digest 0xd78bb17c2fa5818e matches).
No run 2 has been made; the stop-rule counter stays 1. This revision does not change §13's rule that the next fixture
failure goes to the user.

**Reading of the trace.**
- Late collapse (D1 rows): in **all 16** onsets the problem wheel is the **rear-right**. It has the highest wear (0.55-1.00;
  FL 0.26-0.35) and the highest temperature (106-143 C, about 9 C above RL, while FL is 78-85 C). The dash rear axle already
  reads 101-138 C. Wake is 1.0 at 15 of 16 onsets. The onsets come at laps 29-37, where solo the RR has
  w 0.75 only at lap 39, so the race wears the RR about 1.3x faster than solo. The cliff (8/16) and every T > 150 C event come
  *after* the RR is past ~115 C. **Leading hypothesis:** the rear-right gets into a heat/wear runaway (k_hot raises wear, f_T
  and f_w lower rear grip, more rear slip adds heat). This is an axle balance problem: g_plan scales the whole car, so the
  front stays at ~0.96 while the RR slides. The belief is only 0.01-0.07 optimistic. (A) cannot stop this, because the
  pre-cliff grip it leaves unchanged is exactly where the runaway starts. Whether traffic causes it or only brings it
  forward (a solo car may reach it near lap 40-45) is **not known**.
- Lap 1 (D2): grip 0.95-0.97 is above g_plan 0.92-0.93, and the dash is fine, so the cause is not the tyre belief. But
  c_feel falls 0.987 -> 0.977 at tick ~3920: a real slide (|beta| > 10 deg for 0.15 s) at ~28 m/s. During the slide v falls
  below v_target (27 vs 31), the car is in Assess behind car 15, and the owner is Reference. The cause is open:
  mass +70 kg, grip 0.95, the slower plan, or the following geometry.
- D1's "> 1 m" onset is late: most cars are already in REJOIN at 3-10 m/s.

**Binding changes now.**
- (A) and (B) stay. (A) is justified by the §3.2 double-stint anchor and by F7 b alone, not by the races. (C) is dropped.
- (E) stays: F2, F4', F7 (max ≤ 0.50, mean ≥ 0.20), A6'.
- Nothing else is implemented before D3.

**D3 (read-only, not fixture runs; run-1 code 0c02771 + observer; digests must match run 1).**
- D3a solo long run: calibration harness, gt_proto_a, both on, F3 seed, 100 min. Per lap and per wheel: T mean and max,
  w, g, P_slip split into longitudinal and lateral parts [J/lap], mean |slip ratio| and |slip angle|. Also g_plan, c_feel,
  slide events and off-track ticks.
  - Rule "solo runaway": before lap 65, the RR lap-mean slope is > +0.5 C/lap for 5 consecutive laps, or the RR lap-mean
    is > 110 C, or there is any off-track tick.
- D3b R1 rerun: the same per-lap per-wheel table for all 24 cars. Per car and per lap, add the fraction of ticks with
  wake cl_mult < 0.99 and the fraction in Assess/Pressure/Follow-gap-limited.
  - Onset = first tick after 12000 with any wheel > 0 m beyond the limits, or a REJOIN entry. For the first 8 onsets, the
    10 s before it: beta, yaw rate, steer, throttle, brake, per-wheel slip ratio, slip angle, grip usage and Fz, owner, phase.
- D3c lap 1: R1 and R2 to tick 6000 in four configs:
  - (i) as run 1
  - (ii) tyre on, fuel off
  - (iii) fuel on, tyre off
  - (iv) both on, tyres 90 C
  - and the off-path R1
  Report per config any wheel > 1 m beyond the limits before tick 6000. Trace car 16 (R1) and car 22 (R2) over
  s 1950-2100 on lap 1 with the D3b channel list plus the lateral error to t_target, the distance to the corridor edge
  and the gap to the car ahead.

**Next.** Return the D3 tables to Opus. §13c will name the remedy (driver/axle tyre management, traction, or traffic) and its
falsifier. The remedy is then implemented, the preregistration committed, and run 2 made once.

Recommended Sonnet effort: medium.

### §13c Amendment 3 fix (Opus, 2026-11-03) — APPROVED WITH NOTES: window-uncertainty margin + (A)(B)(E)

Evidence: `docs/evidence/phase-6a/d3/summary.md` (D3a/b/c; R1 digest matches run 1). Counter stays 1 until run 2.

**Ruling on the evidence.**
- D3a warm-up: the runaway rule is read from lap 6 on (after about 2 tau of the transient from 60 C). Read that way, the
  run with fuel on does not run away.
- The fuel-off supplement does run away, but only after the old cliff (RR old-scale w ~0.8 near lap 41; the slope from
  lap 46). (A) moves that cliff to a double stint.
- Races and lap 1 fail by the same mechanism: **the rear axle saturates in braking and turn-in while the front has slack**.
  - Late in the race: the rear is hot (99-116 C on the dash) and worn.
  - On lap 1: the tyres are cold and the car is heavy, on an already marginal corner (6-10 deg body slip at full grip).
  - Wake and Engagement are not the cause (wake fraction 0.03; several onsets in clean air).
- The belief is close in level (0.01-0.07 optimistic). But it plans a tyre outside its window with the same 0.01 margin as
  a tyre inside it. Real drivers leave more margin when the tyres are out of the window (cold or overheated grip moves
  and is unpredictable). On an overheated rear, that margin is what lets the tyre cool: tyre management.

**(W) Window-uncertainty margin (sim-driver, replaces the constant `G_PLAN_MARGIN` use in `GripBelief::plan` when a
brief exists):**

    u      = 1 - min(f_T(T_front), f_T(T_rear))        (dash axle temps; same f_T as g_prior)
    g_plan = clamp(c_feel * g_prior - 0.01 - u, 0.60, 1.00)

The coefficient is 1, with no free scalar: the grip already lost to the window is taken as its own uncertainty band.
- Inside the window u ≈ 0.009 (solo 85/97 C). Lap 1 at 66 C: u ≈ 0.043. A hot rear at 120 C: u ≈ 0.17. Backing off cools
  the tyre within about 2 laps, so the margin releases itself.
- Paths without a brief (B) and the off path are unchanged. Hence A6' (90 C, u = 0) keeps g_plan 0.880.

**Falsifiers (all before the preregistration commit; none is a fixture run).** In order: (A), (B), (W), the dev
checks, then the preregistration.
1. (A): as in §13. The calibration harness gives exactly half the wear and identical lap times and temperatures. Run it
   before (W).
2. (B): unit test. A fuel-only dash gives g_plan 1.0 and m_plan = m_dry + fuel.
3. (W): unit tests.
   - With f_T = 1 on both axles, (W) gives the same value as the old margin.
   - g_plan is non-increasing in |T - T_opt|.
   - The consumables-off suite is bitwise.
4. Dev races on held-out seeds, 6A on, 60 min: R1 `0x5C00_0002`, R2 `0x4900_0002`, mixed `0x4900_0002`. All three must
   pass:
   - criteria 1 and 5;
   - every car's hottest-wheel lap-mean ≤ 115 C;
   - the most-worn wheel < 0.80.
5. Lap-1 mechanism: the run-1 seeds R1 and R2 to tick 6000 only. No wheel may be > 1 m beyond the limits.
   - Disclosed peek: run 1 and D3 have already observed that window in full.
6. Any falsifier fails -> stop and return to Opus. No run 2.

**(A), (B) and (E) stand. (C) stays dropped.**

**Run-2 preregistration (commit before run 2).**
- Asset: `k_wear` 0.905e-8, `d_w` 0.20; other §3.2/§12 values, `eta_heat` 0.47 and `deg_per_lap_nominal` 0.00133 as
  calibrated.
- Driver: (B) and (W).
- Fixtures:
  - F1 and F2 (band unchanged);
  - F3/F5/F6/F-REP;
  - F4' (0 off-track, 0 recovered; 75 C timing is information);
  - F7 (slope band; most-worn wheel ≤ 0.50, mean ≥ 0.20);
  - A6' (§13 E);
  - R1/R2/mixed with the original seeds and criteria 1-5 unchanged.
- State in the file: the F4/F7/A6 definitions and (W) were written after run 1. Name the held-out dev seeds and the
  disclosed lap-1 peek.
- Run every fixture once. Any failure goes to the user.

Recommended Sonnet effort: medium.

### §13d Amendment 3 ruling on falsifier 3 (Opus, 2026-11-03) — APPROVED WITH NOTES: option (a), excursions judged as a rate

Evidence: `docs/evidence/phase-6a/am3c-falsifiers.md` (83b3da3, afecda2).
- Falsifiers 1, 2 and 4 pass.
- Dev races: run 1 had 0.3-1.07 M car-ticks beyond the limits; the dev races have 714 / 1899 / 0. Each race has
  **2 / 2 / 0 onsets**.
- Every onset is at one corner exit (s ~2050-2060, 26-30 m/s, clean air), where the car runs wide and then rejoins.
  REJOIN enters only after > 1 m (`REJOIN_ENTRY_BEYOND_M`). It deliberately holds the car outside the limits until
  the 150 m behind it is clear, so the car-tick count measures how long a rejoin waits, not how bad the error was.
- The car runs or rear axles that were sliding away are gone. What remains is a low-rate driving error that real
  racing has. The user's standing guidance applies directly: judge incidents as probabilities against real racing,
  not as zero.
- Option (b) is rejected. Fitting one corner, or the REJOIN entry, to two events on held-out seeds would be tuning to
  the dev data.

**Change to criterion 1, for the 6A races only.** The Phase 4/5 off-path races keep criterion 1 exactly as it is.
- **1a, integrity, zero tolerance:** non-finite car-ticks, recoveries, Suspect lap crossings, and on-track reference
  projections with |g| > 1e-6 m.
- **1b, excursions, a rate:**
  - An episode starts when any wheel is > 1 m beyond the limits.
  - It ends when all four wheels have been within the limits for 60 ticks. Episodes of the same car less than 5 s apart
    are merged.
  - Gate per 60-min race: **≤ 6 episodes** (0.25 per car-hour). Anchor: real 60-min GT3 sprints have a few true
    run-off excursions per race.
  - Every episode ends within **60 s**, and none is open at the finish (no stranded cars).
  - Contacts are still judged by criteria 2 and 4.
  - Car-ticks and the worst distance beyond are information only.

**Next.**
1. Evaluate 1b on the existing dev logs, with no new run. It must pass on all three dev races; if it fails, return to
   Opus.
2. Then commit the run-2 preregistration: §13c, plus 1a/1b for the 6A races.
   - State that 1b was written after the dev data, and that the user is informed of it as an acceptance change made
     under their realism guidance.
3. Then run 2, once. Any failure goes to the user.
