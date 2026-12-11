# GT3: Cut openings and recessed cooling parts

All five fictional bodies (Crest, Flare, Ridge, Mesa, Ion) use real cut geometry for the main grille, brake cooling inlets, bonnet extractors and fender vents. Crest/Ridge/Mesa also have rear wheel-air outlets. The near black closeout sheets are removed, and separate parts model the thin lip, recessed walls, and the downstream cooler/tunnel. Core depth is 156 mm for main grilles, 115 mm for brake ducts, 95 mm for extractors and 40 mm for fender vents, before visual wheelbase scaling. Cooler fins are geometry; between them the cooler surface is deliberately closed, not transparent into the cockpit. Side-slot cores sit behind the painted skin. Existing exhaust tips retain their previously cut apertures. Lamp lenses are still closed.

Reference distinction: AMG vertical slats, BMW twin grilles, the broad Mustang-type mesh, and the shallow/wide Porsche- and Huracán-type mouths remain distinct. Photos guide shape and function; the meshes remain fictional and are not scanned.

The exported outer body was ray-tested against the downstream core across all 23 model-and-opening groups. 31 samples per group (713 total) saw no exterior body triangle in front of the corresponding core. Core rays include all body material groups. The test detects old closeout geometry; the packaged render additionally checks assembled trim, side and rear views. Neither data nor engine dynamics are modified.

References: [AMG GT3](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3), [Porsche 911 GT3 R](https://newsroom.porsche.com/en_PME/2025/motorsports/porsche-the-new-911-gt3-r-model-year-2026-customer-race-car-40262.html), [BMW M4 GT3 EVO](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html), [Ford Mustang GT3](https://www.ford.com/performance/mustang-gt3/), [Huracán GT3 EVO2](https://www.lamborghini.com/en-en/motorsport/motorsport-models/huracan-gt3-evo2).

R2 final verification: corrected the perimeter against the real fascia
plane rather than the old radial cap. The rear ducts no longer share a
boundary with the lower valence. Before/after both rendered 5 models at
4 angles (40 screenshots); 24 cars, no invalid values or starvation.
QHD/4K borderless remained available. Sampled p95 frame time was
11.03 ms before and 11.33 ms after (one same-camera QA cycle, not a
race benchmark). The existing shortcut now points to
RaceSpectator-five-gt3-openings-20261212-r2. Only the main cooked
containers were replaced; the rendering binary, SimAssets, physics DLL
and launch arguments were inherited unchanged from the five-model release.

## Mesa front-face refinement

Mesa now uses a blended front-bumper crown, radiused grille corners,
thin horizontal lamp cavities and a secondary lower intake with its own
return and core. The straight-on and three-quarter comparison was
reviewed; all six Mesa opening groups returned 31/31 unblocked rays.
This asset-only build is now the desktop shortcut target:
RaceSpectator-mesa-fascia-20261212. The five-model physics DLL is unchanged.
