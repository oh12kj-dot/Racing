# Race Spectator: three GT3 physics families

## Delivery plan and boundaries

1. Keep existing car numbers, liveries, three fictional shell/voice identities,
   track/collision surfaces and controls. Match the 24 slots across Rust and UE.
2. Apply one chassis/engine spec per identity. Mount wheels at the dynamics
   hubs, move the rendered origin from simulated CG to axle midpoint, and
   scale the existing longitudinal shell, cabin and exhaust anchor coordinates
   to the chosen wheelbase. Do not claim these meshes are factory bodywork.
3. Test matched rolling acceleration and braking, a normal Windows launcher
   run, all 24 bindings and replayed shifts, audio and a full race/finish.
   Publish side by side, then update the same desktop shortcut with rollback.

| Fictional family | Vehicle used as an inspiration | Wheelbase | Base vehicle mass |
| --- | --- | ---: | ---: |
| Crest | Mercedes-AMG GT3 EVO, naturally aspirated 6.2 L V8 | 2.630 m | 1,356 kg |
| Flare | Porsche 911 GT3 R 992 EVO, rear-mounted naturally aspirated 4.2 L flat-six | 2.507 m | 1,373 kg |
| Ridge | BMW M4 GT3 EVO, 3.0 L turbo inline-six | 2.917 m | 1,334 kg |

Base weights are from the same [2026 IMSA Laguna Seca GTD bulletin](https://www.imsa.com/wp-content/uploads/sites/32/2026/04/23/TB-IWSC-26-34-Laguna-Seca-Event-BoP-04232026.pdf#page=3), excluding driver and fuel. This simulator adds its own race fuel (70 kg at the start); it does not model a separate driver-weight payload or compare Aoyama times to Laguna Seca. Wheelbases are from [AMG iRacing data](https://s100.iracing.com/wp-content/uploads/2024/07/Mercedes-AMG-GT3-2020-Manual_V9.pdf#page=4), [Porsche MY2026 data](https://newsroom.porsche.com/dam/jcr%3A3b5e8287-01fb-481f-9d5c-2add88364f30/250808e_Technical%20Data%20911%20GT3%20R26.pdf#page=1), and [BMW M Motorsport data](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html). [AMG engine data](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3) describes the naturally aspirated V8.

The new files in `assets/vehicles` are simulation models, not received or
homologated OEM corner weights, maps or gearsets. Weight distribution, CG,
torque curves, transmissions, shift targets, aero, suspension and brakes
are approximations; the common tyre model is retained. Event Nmax and declared
power percentages are not measured torque curves or mechanical redlines.
Do not convert [driveshaft-equivalent FIA power](https://www.fia.com/system/files/documents/2026_fia_gt_world_cup_-_technical_bulletin_1_-_powertrain_performance_and_telemetry.pdf)
to a brochure crankshaft figure by multiplication.

The new desktop default opts into the three-family field with setup mixed=2
(APP preset only). The legacy flags (0: supplied spec, 1: old four variants)
and ABI layout remain valid; the old shapes/telemetry are not retroactively
reinterpreted. The accepted line geometry is reused, with the planning
profile recalculated for each car. Spec-dependent baked dive bonuses from
the legacy prototypes do not carry across (1.0 until new data exists).
The packaged DLL embeds all three new JSON profiles, and local packaged
copies supply UE's wheelbase transforms and cockpit display limits.
