# Overtaking v3, step 4: driver skill on worn tyres (measurement, 2026-11-19)

The user's order (2026-11-19): first, the driver skill gap kept on worn tyres; then solo mistakes of realistic size; then passes that take a contact risk, with a realistic incident rate.

## Probe

`crates/sim-core/tests/overtaking_skill_probe.rs` (`#[ignore]`, report only):
- one car alone, so no traffic;
- spec A, the race's consumables, rolling start, 22 laps;
- three drivers with pace = braking = cornering = 0.4, 0.65 and 0.9, otherwise `balanced()`.

| driver | laps 3-5 | last 3 laps | fade | tyre wear at the end | lowest grip factor at the end | slip energy |
|---|---|---|---|---|---|---|
| slow 0.4 | 91.73 s | 91.98 s | +0.25 s | 0.132 | 0.949 | 53.2 MJ |
| mid 0.65 | 90.22 s | 91.18 s | +0.96 s | 0.146 | 0.936 | 56.0 MJ |
| fast 0.9 | 89.23 s | 90.72 s | +1.49 s | 0.163 | 0.917 | 59.1 MJ |

**The gap between the slow and the fast driver falls from 2.50 s per lap (laps 3-5) to 1.26 s (the last three), about half.** Mid against fast falls from 1.0 s to 0.46 s.

## Why

- **Wear** is `k_wear * P_slip * (1 + k_hot * max(0, T - T_opt))` (`sim-vehicle/src/consumable.rs`).
  - The fast driver slides its tyres 11% more (59.1 against 53.2 MJ), but wears them 23% more. The difference is the heat term.
  - The slip energy is spread alike over braking, full throttle and the rest (about 35%, 32% and 33% for every driver). No single phase stands out.
- **A slow driver runs with margin below the grip limit**, so lost grip costs it almost nothing (+0.25 s). A fast driver at the limit pays for every point of grip it loses.
- **`DriverModel::tyre_management` is unused.** Nothing in `sim-driver` reads it, only the validation. So in the model the faster driver always pays more for its speed, and no skill offsets that.

## Against the real world (not sourced)

- No published pro-against-amateur stint data was found.
- One analysis notes the method: compare each driver against its own first laps, because fuel and traffic confound pooled data.
- Real experience is that the better driver also manages tyres better: smoother inputs, less overheating. So its stint pace does not converge toward a slower driver's. The model's convergence to about half is likely too strong, but the size of the right effect is an engineering estimate.

## Candidate design (not made)

`tyre_management` acts through the controls only:
- when the driver's tyre-temperature reading (`DashReading::tyre_temp_c`) runs above the optimum, a better manager trims the slip it asks for in the high-energy phases (corner entry, exit traction);
- that cools the tyres and slows the wear, at a small pace cost;
- calibrated so that a driver's skill gap on worn tyres stays at a chosen share of the fresh gap.

It is a frozen-crate change: Opus gate and an audit.
