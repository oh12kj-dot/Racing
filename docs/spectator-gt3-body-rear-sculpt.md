# GT3 body surfaces and rear fascia

Goal: replace the board-like shared rear bumper and the patchwork paint/reflections with photo-led, model-specific volumes; preserve the simulation, controls, circuit and display modes.

The body loft now interpolates station widths and heights with shape-preserving, tangent-continuous curves instead of linearly joining stations and adding a hard fender ridge. Rear shoulder roll, lower tuck and bumper crown vary by family, and matching normals are averaged across coincident painted fragments without smoothing the dark aperture walls. Paint uses a single visible surface material with a subtle continuous stripe or side line, not projected halftone, block lettering, chevrons, mismatched roughness and an artificial dark bumper strip. Car numbers remain visible.

| Family | Image-led geometry |
|---|---|
| Crest / [Mercedes-AMG GT3](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3) | Rounded tail corners, slanted end vents, low diffuser with seven close-set vanes. |
| Flare / [Porsche 911 GT3 R MY26](https://newsroom.porsche.com/en_PME/2025/motorsports/porsche-the-new-911-gt3-r-model-year-2026-customer-race-car-40262.html) | Wider round haunches, narrower lower recess, thin black bar behind continuous rear lamp, twin centered outlets. |
| Ridge / [BMW M4 GT3 EVO](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) | More upright shoulder, deeper wide diffuser, dark sculpted transition below the L-shaped rear lamps. |
| Mesa / [Ford Mustang GT3](https://www.ford.com/performance/mustang-gt3/) and [launch rear photo](https://motor-fan.jp/article/77689/) | Broad relatively flat trunk panel, black full-width lamp panel with triple segmented bars, wider high diffuser cutout. |
| Ion / [Huracan GT3 launch images, Lamborghini via evo](https://www.evo.co.uk/lamborghini/huracan/204780/lamborghini-squadra-corse-huracan-gt3-evo2-racer-revealed-pictures) | Larger upturned trapezoidal rear opening, independent rim, support deck and visible twin exhaust tubes recessed within it. |

Rear mouths are boolean cuts in the painted shell, with lips, internal return walls, recessed support panels and molded channel floors. The body trim photos are not scans; full manufacturer CAD templates and dimensions are not implied. The wheelbase and on-track physics DLL are retained from the desktop app. Verify in the same packaged Windows app from front, rear, full side and dash angles before changing the shortcut.


## Driver and seat fit
The old common 103.7 cm head-origin cap did not account for the local roof height or the swept head including steering/braking movements. The new 13.15 cm enclosing radius is used only for clearance, not for scaling, and covers the visor and chin bar. A roof-height query over the full bounded movement locates a safe driver pose for each family. Bucket seat, hip and torso are moved together; steering and pedal actions are still driven by replay data. An offline roof sampling pass reproduces interference with four of the five swept poses. No claim is made that the simplified driver, helmet or seat match a manufacturer scan.
