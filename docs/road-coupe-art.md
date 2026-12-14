# Road coupe visual package

The first road grid uses three original, badge-free interpretations rather than manufacturer CAD, licensed replicas or meshes from another game. No reference photograph is built into the package. Dimensions are in cm in the visual layer; the recorded hub transforms determine track width, suspension displacement, rotation and steering. The simulator owns the grid-slot to family mapping for the five-model sprint. The original three are shown below; see road-new-coupes.md for the two additional models.

| Family ID | Reference | Wheelbase | Tyre radius front/rear | Visual cues |
| --- | --- | ---: | ---: | --- |
| 0 | GR Supra A90 3.0 | 247 | 33.055 / 33.755 | Double-bubble roof, kicked tail, three low openings, swept multi-projector strips, perched screen |
| 1 | Nissan Z RZ34 | 255 | 34.330 / 33.755 | Contrast roof and bright surround, pair of curved headlamp guides, dark tail panel, high triple gauges |
| 2 | Mustang GT S650 | 271.9 | 34.330 / 35.130 | Longer and higher fastback, upper and lower grille, hood louvres, triple rear blades, wide instrument panel |

Official photographic references inspected during modelling:

* Toyota GB [exterior](https://media.toyota.co.uk/vehicles/gr-supra/) and [cabin](https://media.toyota.co.uk/images/gr-supra-3-0l-manual-interior-2022-current/). The GB cockpit reference is right-hand drive; these cars have left-hand drive.
* Nissan USA [exterior](https://www.nissanusa.com/vehicles/sports-cars/nissan-z/gallery.html) and [interior](https://www.nissanusa.com/vehicles/sports-cars/nissan-z/features.html). The gallery at inspection showed the later facelift; this model uses a single earlier-style opening.
* Ford USA [gallery](https://www.ford.com/cars/mustang/gallery/), [GT front](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:90e46266-9516-4cef-9fe7-f7821eab0b04/as/2026_Mustang_05_orfy.webp) and [dashboard](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:bf2688d8-c721-4f9a-9e4f-0f50cd0f99b5/as/26_FRD_MST_61008.webp).

The shared tessellator is extracted from FormulaGrid without changing its geometry. At runtime, five base shells are tessellated; individual registrations and paint are applied before installing each car's mesh. The stop light overlay is linked to the recorded brake pedal. Gear and tachometer are live, the centre screen and mirrors are decorative. Steering moves the visible forearms and gloves; no gearshift or facial animation. Road body panels use a separate physically shaded paint section. Interior and lamp parts retain the two-sided opaque finish, and the windows use the transparent polycarbonate graph. This is not manufacturer paint or optic calibration. Rear trim, shoulder surfaces, optics, rain equipment, cabin and instrument details remain approximations.

For native verification, capture slots 0, 1 and 2 in the same recording: low front, full side, rear under braking and passenger camera. Check all four hub positions in a turn; compare stop lamps with pedal off and on. Check windshield visibility and driver clearance before changing either a pose offset or the roof lines. Use the uncropped production window for the final judgement; a CPU geometry preview does not validate UE glazing, lighting or motion.

## Five-car release art checks

The original three models were reshaped after matching oblique front, side, rear
and passenger views, and comparing the native view with the factory photos.
The earlier-design Z nose and rear are checked against the
[Nissan front](https://global.nissannews.com/en/releases/release-7649279cca9d786cbd5af90672202d0e/photos/10)
and [rear](https://global.nissannews.com/en/releases/release-7649279cca9d786cbd5af90672202d0e/photos/16).
The Ford four-outlet lower apron is checked against the
[Ford rear gallery photograph](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:f9dc36db-faa7-4bb3-8d82-fbeeb89c1f9f/as/26_frd_mst_tld_17A2621.webp).
The US-fitment Supra automatic cabin adapts the shared trim layout rather than
copying the UK reference shift lever. Manufacturer photos are not shipped.

The original trio mesh length / roof elevation is approximately 438.1 / 129.3,
438.0 / 131.6 and 481.1 / 139.7 cm. The wheelbase and the solver hub positions
remain unchanged. These external extents do not guarantee every local
clearance across steering travel. Window reflection, some shoulder transitions
and fine controls still differ from the actual cars.