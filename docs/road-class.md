# Dry production-car sprint

The first production-car race uses 24 slots, three distinct road-car profiles,
five laps, and no pit calls, stops or visits to the pit lane. Profile IDs follow
the stable grid-slot mapping `VehicleId % 3`, eight cars of each type. Future
roster selection should replace only that assignment and carry an explicit
family ID to the renderer; no UI selection is implied by the first release.

| Slot | Reference | Wheelbase | Hubs F/R track | Tyre sizes F/R |
|---|---|---:|---:|---|
| 0 | Toyota GR Supra A90 3.0 8AT | 2.470m | 1.595/1.590m | 255/35ZR19, 275/35ZR19 |
| 1 | Nissan Z RZ34 Performance 6MT | 2.550m | 1.555/1.565m | 255/40R19, 275/35R19 |
| 2 | Ford Mustang S650 GT Fastback 6MT with available staggered performance tyres | 2.719m | 1.588/1.643m | 255/40R19, 275/40R19 |

Public references: [Toyota factory brochure](https://www.toyota.com/content/dam/toyota/brochures/pdf/2025/grsupra_ebrochure.pdf#page=14),
[Nissan factory specs](https://usa.nissannews.com/en-US/releases/2025-nissan-z-specifications),
[Ford factory specs](https://www.fromtheroad.ford.com/content/dam/fordmediasite/us/en/library/2025/specs/2025_Mustang_Technical_Specs.pdf#page=2).
Mass, envelopes and peak engine outputs are road-model reference values, not a
manufacturer-certified build. Full torque curves, CG, suspension, brakes, aero
and the tyre thermal/wear coefficients are simulator estimates. The road class
has treaded performance-tire behavior and its own speed profiles; it does not
reuse GT3 slicks, race-suspension settings or BoP. The early road-only AI calibration uses a reserve on the planned tyre envelope, not on the physical tyre forces. No claim is made about OEM
telemetry, precise lap times or proprietary vehicle models.

Native ABI: `SIM_PRESET_APP`, `SimRaceSetup.mixed = SIM_APP_FIELD_ROAD` (4),
`total_laps = 5`, dry weather (0). Existing creators and the 32-byte setup
are unchanged. The Rust field uses its bundled three profiles as the source of
truth. The spec string remains a readable NUL-terminated input for ABI
consistency but is not parsed for this production class.

Run `cargo test --release -p sim-session --lib road_desktop_two -- --ignored --nocapture`
for two complete fixed-seed races or set `ROAD_SEED` for a single reproduction.
