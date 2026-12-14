# Dry production-car sprint

The production-car race uses 24 slots, five distinct road-car profiles,
five laps, and no pit calls, stops or visits to the pit lane. Profile IDs follow
the solver-owned starting grid below. `sim_road_family_for_slot` maps a zero-based
slot to a zero-based family ID, with `UINT32_MAX` for an invalid slot. Future
roster selection should replace only that assignment and carry an explicit
family ID to the renderer; no UI selection is implied by the first release.

| Family | Reference | Wheelbase | Hubs F/R track | Tyre sizes F/R |
|---|---|---:|---:|---|
| 0 | Toyota GR Supra A90 3.0 8AT | 2.470m | 1.595/1.590m | 255/35ZR19, 275/35ZR19 |
| 1 | Nissan Z RZ34 Performance 6MT | 2.550m | 1.555/1.565m | 255/40R19, 275/35R19 |
| 2 | Ford Mustang S650 GT Fastback 6MT with available staggered performance tyres | 2.719m | 1.588/1.643m | 255/40R19, 275/40R19 |
| 3 | BMW M2 G87 RWD 6MT | 2.747m | 1.617/1.605m | 275/35ZR19, 285/30ZR20 |
| 4 | Porsche 718 Cayman GTS 4.0 6MT | 2.475m | 1.527/1.535m | 235/35ZR20, 265/35ZR20 |

### Slowest first, ROAD SPORT only

Run `cargo run --release -p sim-session --example road_clean_pace` to measure
all five cars individually, not a fictional horsepower ranking. The same
balanced driver with stochastic errors disabled, seed 3, dry Aoyama Ring with
venue walls, summer tyres starting at 32 °C and 20 kg of fuel is used for each.
Discard the opening lap, then average the following three flying laps. The
example fails if the measured order and the solver roster drift apart.

| Grid positions (one-based) | Car | Solo mean (s) |
|---|---|---:|
| 1–5 | Mustang | 119.639 |
| 6–10 | Z | 119.400 |
| 11–15 | Supra | 118.861 |
| 16–20 | M2 | 118.233 |
| 21–24 | 718 | 117.222 |

These are simulated clear-air reference times, not real-world measurements
or prescribed race pace. The assignment is fixed before the start and does
not change power, grip, driver ability or results to enforce a finishing
order. Each road race shuffles the same seeded driver field independently
with a dedicated seat draw: the best qualifiers no longer automatically
start in the slower front cars. GT3 and AX-26 keep their qualifying order
and do not consume this map.

### Specifications

Public references: [Toyota factory brochure](https://www.toyota.com/content/dam/toyota/brochures/pdf/2025/grsupra_ebrochure.pdf#page=14),
[Nissan factory specs](https://usa.nissannews.com/en-US/releases/2025-nissan-z-specifications),
[Ford factory specs](https://www.fromtheroad.ford.com/content/dam/fordmediasite/us/en/library/2025/specs/2025_Mustang_Technical_Specs.pdf#page=2).

The 2025 M2 uses the [BMW G87 technical sheet](https://www.press.bmwgroup.com/asia/article/attachment/T0443241EN/618424)
with the manual values in parentheses: 1,705 kg DIN, 550 Nm, 353 kW, and 3.462 final drive.
The [US model-year release](https://www.press.bmwgroup.com/usa/article/attachment/T0443102EN_US/617980)
confirms the 7,200 rpm limiter. No xDrive or eight-speed values are used.
For the 718 GTS 4.0 we use the [Cayman manual technical sheet](https://newsroom.porsche.com/dam/jcr%3A5d1b4e09-a439-4c4f-880c-a0faae55c450/718%20Boxster%20GTS%204.0%20and%20718%20Cayman%20GTS%204.0%20US%20technical%20specifications_.pdf)
(3,166 lb unladen converted to 1,436 kg, 394 hp, 309 lb-ft, 3.89 final drive) and
[factory wheel sizes](https://newsroom.porsche.com/en_US/products/2020-porsche-718-gts-4-0-boxster-cayman-19748.html).
These are generation-level specifications, not a claim that every option or
market-specific 2024 weight is matched. The simulator treats the quoted mass
as its reference before adding a shared starting fuel load.

Mass, envelopes and peak engine outputs are road-model reference values, not a
manufacturer-certified build. Full torque curves, CG, suspension, brakes, aero
and the tyre thermal/wear coefficients are simulator estimates. The road class
has treaded performance-tire behavior and its own speed profiles; it does not
reuse GT3 slicks, race-suspension settings or BoP. The early road-only AI calibration uses a reserve on the planned tyre envelope, not on the physical tyre forces. No claim is made about OEM
telemetry, precise lap times or proprietary vehicle models.

Native ABI: `SIM_PRESET_APP`, `SimRaceSetup.mixed = SIM_APP_FIELD_ROAD` (4),
`total_laps = 5`, dry weather (0). Existing creators and the 32-byte setup
are unchanged. The Rust field uses its bundled five profiles as the source of
truth. The spec string remains a readable NUL-terminated input for ABI
consistency but is not parsed for this production class.

Run `cargo test --release -p sim-session --lib road_desktop_two -- --ignored --nocapture`
for two complete fixed-seed races or set `ROAD_SEED` for a single reproduction.
