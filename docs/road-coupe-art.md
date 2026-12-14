# Road coupe visual package

The first road grid uses three original, badge-free interpretations rather than manufacturer CAD, licensed replicas or meshes from another game. No reference photograph is built into the package. Dimensions are in cm in the visual layer; the recorded hub transforms determine track width, suspension displacement, rotation and steering. Slots are currently assigned modulo three in simulation order. Switching to a user-selected field will require passing the simulation's model ID to the visual layer too.

| Slot | Reference | Wheelbase | Tyre radius front/rear | Visual cues |
| --- | --- | ---: | ---: | --- |
| 0 | GR Supra A90 3.0 | 247 | 33.055 / 33.755 | Double-bubble roof, kicked tail, three low openings, swept multi-projector strips, perched screen |
| 1 | Nissan Z RZ34 | 255 | 34.330 / 33.755 | Contrast roof and bright surround, pair of curved headlamp guides, dark tail panel, high triple gauges |
| 2 | Mustang GT S650 | 271.9 | 34.330 / 35.130 | Longer and higher fastback, upper and lower grille, hood louvres, triple rear blades, wide instrument panel |

Official photographic references inspected during modelling:

* Toyota GB [exterior](https://media.toyota.co.uk/vehicles/gr-supra/) and [cabin](https://media.toyota.co.uk/images/gr-supra-3-0l-manual-interior-2022-current/). The GB cockpit reference is right-hand drive; these cars have left-hand drive.
* Nissan USA [exterior](https://www.nissanusa.com/vehicles/sports-cars/nissan-z/gallery.html) and [interior](https://www.nissanusa.com/vehicles/sports-cars/nissan-z/features.html). The gallery at inspection showed the later facelift; this model uses a single earlier-style opening.
* Ford USA [gallery](https://www.ford.com/cars/mustang/gallery/), [GT front](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:90e46266-9516-4cef-9fe7-f7821eab0b04/as/2026_Mustang_05_orfy.webp) and [dashboard](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:bf2688d8-c721-4f9a-9e4f-0f50cd0f99b5/as/26_FRD_MST_61008.webp).

The shared tessellator is extracted from FormulaGrid without changing its geometry. At runtime, exactly three base shells are tessellated; individual registrations and paint are applied before installing each car's mesh. The stop light overlay is linked to the recorded brake pedal. Gear and tachometer are live, the centre screen and mirrors are decorative. Steering moves the visible forearms and gloves; no gearshift or facial animation. The finish uses the existing two-sided opaque cabin shader and transparent polycarbonate, not production clear-coat paint. Rear trim, shoulder surfaces, optics, rain equipment, cabin and instrument details remain approximations.

For native verification, capture slots 0, 1 and 2 in the same recording: low front, full side, rear under braking and passenger camera. Check all four hub positions in a turn; compare stop lamps with pedal off and on. Check windshield visibility and driver clearance before changing either a pose offset or the roof lines. Use the uncropped production window for the final judgement; a CPU geometry preview does not validate UE glazing, lighting or motion.
