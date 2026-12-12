# Air-jack presentation and verification

The sequence follows [BMW Motorsport's GT3 pit procedure](https://www.press.bmwgroup.com/global/article/detail/T0283907EN/four-series-%E2%80%93-four-pit-stops%3A-pace-and-perfection-in-all-aspects): brake fully into the box; lift pneumatically once; work the front, run to the rear, then give all-clear and release. [SRO's tyre-change procedure](https://asiaregs.sporting.gt-world-challenge.com/38.Tyre%20Changes/) describes removing the air hose to put the vehicle back down. The timing and clearance below are authored for Aoyama Ring, not measured from a specific broadcast or the real car's pneumatic cylinder dimensions.

| From stopped | Playback event |
|---|---|
| ~0.2–2.0 s | Crew approaches from the garage apron with tools; the pneumatic operator makes one connection. |
| ~2.0–2.45 s | Chassis rises 9 cm, wheel hubs and brakes rise 5 cm (4 cm relative suspension droop). Three ground-referenced pads represent the car’s integrated air jacks. |
| ~2.45–8.70 s | Chassis is held at one plateau; crew handles the front tyre, moves briskly to the rear, handles the rear tyre and signals clear. The operator waits rather than pumping. |
| ~8.70–9.12 s | Disconnect and drop once. Wheel and body transforms return to the unmodified playback poses. |
| ~9.12–12.12 s | Crew and equipment return to the apron. A narrow bay does not place workers in the live lane. |

The figure shows the spectator presentation only: existing race simulation, tyre logic, stop duration, and live-lane clearance are separate. No component collides with the track or changes the recorded race. Both interpolated frames must be stopped in the same bay, so body offset cannot follow the car out on track. All phases use recorded-frame age; no action depends on rendering frame count or wall-clock time. The air-jack/air inlet positions are a representative GT3 layout, not individual manufacturer CAD.

Shipping verification: from a clean clone, compile the RaceSpectator Win64 Shipping target with the same ABI/import library as the current executable, clone the live-package files into an isolated candidate (excluding Saved), swap in the compiled Shipping EXE, and run the usual root RaceSpectator.exe bootstrap. For pinned in-race comparisons, use `pitseek` at -0.35 s, 4.05 s, 7.58 s, 9.23 s, 12.30 s, then seek back to 4.05 s and probe a second bay. `pitcrewstate` writes selected car lift/hub offset/worker counts and whole-view pose hash. Expect exactly 0/0 cm before, grounded and clear, and 9/5 cm for the front and rear change on both bays. The pre/clear shots have zero workers around the selected car (other bays can still be working).
