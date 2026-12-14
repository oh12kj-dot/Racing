# ROAD SPORT: R8 Type 4S and GT-R R35

Badge-free original procedural models of the Audi R8 Coupé V10 performance
quattro facelift and 2024 Nissan GT-R Premium. No GT3 body or downloadable
vehicle mesh is reused. Manufacturer photos and drawings are construction
references only; neither photos nor logos are distributed with the game.

## Geometry and integration

Origin halfway between hubs. Positive X is forward, positive Y to the
passenger side and Z up from the road. The player looks from a left-hand-drive
passenger seat, not a diagnostic orbit or dashboard overlay.

| Nominal dimension, cm | Audi R8 with the 20-inch option | Nissan GT-R Premium |
|---|---:|---:|
| length / body width / height | 442.9 / 194.0 / 123.6 | 471.0 / 189.5 / 137.0 |
| wheelbase / front overhang / rear overhang | 265.0 / 99.3 / 78.6 | 278.0 / about 97 / about 96 |
| front / rear track | 164.5 / 160.5 | 159.0 / 160.0 |
| front / rear nominal tire radius | 32.75 / 34.55 | 35.60 / 35.375 |
| fitted tire sizes | 245/30ZR20 / 305/30ZR20 | 255/40ZR20 / 285/35ZR20 |
| seat eye (passenger) | -24, 36.2, 101.7 | -27, 38, 112.5 |
| driver helmet centre | -32, -36.2, 102.5 | -35, -38, 113 |

Use the existing simulated wheel/body transforms. The tire, spokes, brake
bell and disc rotate together. The caliper is installed separately and
follows carrier/steer, not roll. Driver steering, hands and column use the
model's own grip center. The grip connects to the moving forearm cuffs in
wheel-local space. The brake-lit meshes are separate from the static optics
and use the unchanged brake input.

### Audi R8

- [A192382, front three-quarter](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74441),
  [A192393, profile-biased front three-quarter](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74452),
  [factory five-view dimension drawing](https://www.audi.com/en/publications/dimensions/dimensions-r8-coupe-performance-1448/download).
  Wheel positions, overhangs and low roof trace the drawing dimensions.
  The front lamps wrap into the hood-fender line, with a gasket and light
  guides under the clear cover. The Singleframe and side mouths have
  recessed cooling geometry.
- [A192392, near-straight rear](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74451),
  [A192385, upper rear](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74444),
  [A192358, engine bay](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74417).
  Dark blades behind the doors, thin rear lamps, broad mesh, paired oval
  exhausts and shallow fixed wing. The glazed hatch covers a separate
  mid-engine bay with V10 hardware and a cross-brace.
- [A1813715, cockpit](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-70306),
  [A1812845, straight cockpit](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-69436).
  Flat-bottom wheel, digital cluster, narrow central vents, three round
  HVAC controls, selector and two separate seats.
- [Audi EU 456 kW manufacturer technical data](https://uploads.audi-mediacenter.com/system/production/car_motorizations/841/file_en/f63f9f26d582242b813de001a7b6f9d2971edbfb/eTD_Audi_R8_Coupe_V10performance_quattro_456_kW_230113.pdf).
  The EU base table's 19-inch tires and 159.9 cm rear track are not this
  fitted 20-inch option. Forked wheel and ceramic brake visuals are
  original geometry and approximations.

### Nissan GT-R

- [2024 Nissan USA press kit, Premium spec column](https://usa.nissannews.com/en-US/releases/2024-nissan-gt-r-press-kit),
  [factory 2024 brochure, pp. 1–4 and 10](https://www.nissanusa.com/content/dam/Nissan/us/vehicle-brochures/2024/2024-nissan-gt-r-brochure-en.pdf),
  [Skyline Edition studio front, low rear and cabin](https://www.nissanusa.com/vehicles/sports-cars/gt-r/skyline-edition.html).
  Skyline shares the base Premium architecture; its blue interior is not
  the modeled trim. The T-spec side photo is a profile cross-check, not a
  source for widened front wheels or its brake and trim choices.
- The taller roof, raised boot shoulders, recessed four-element headlamps,
  paired low hex light groups, separate upper/lower mesh passages and side
  fender vent distinguish the exterior from the R8. The rear uses
  different-size inner/outer halo rings, four hollow outlets and the
  low body-mounted wing. No NISMO hood or track wing, no 9-spoke T-spec rims.
- Premium cockpit: separately hooded analogue cluster, inset 8-inch centre
  display, two central vents, round passenger end vents, separate centre
  tunnel and a compact split rear seat bay. Mirrors, wheel, column and
  door finish connect to surrounding parts.

## Qualification boundaries

Standalone MSVC vertex checks run the game construction functions and
compiled FMesh methods with a minimal math type adapter. They check geometry,
not UE material reflections, dynamic suspension, camera clipping,
full-resolution GPU cost, or desktop integration. The simulation uses
original parts, not manufacturer CAD. Fine grain, surface normals, accurate
reflection and OEM trim remain visual approximations. Mirror hardware
retains ordinary shaded glass, without live scene-capture. Reference
photos differ by lens, market and options; exact photo parity is not claimed.


### Same-angle native review and follow-up

The initial packaged Windows Shipping captures (9-family catalogue, native
1920 x 1080; hero families 6 and 7 in the screenshot names) exposed top-pad
occlusion of the GT-R's end vents, a hanging-looking central panel, and a
second visible cylindrical rod at the A-pillar. The rear three-quarter
comparison showed that the Audi side blade needed tapered edges and the
Nissan bumper was too square behind the rear wheel. The follow-up closes
the firewall and dash edge, seats the vents and controls in actual cut-outs,
uses a single continuous soft pad and slim pillar seals, and tapers the
aero-blade recesses and greenhouse perimeter. It also rolls the Nissan
bumper volume inward below the plate, enlarges its rear lamp optics,
reduces the wheelwell cut-through and adds the Audi passive angular light
guides. The angle-matched OEM pictures are used locally as references only.
The revised version still needs a fresh native visual check.

### Geometry gate, 2026-12-15, follow-up

| Standalone fit check | R8 | GT-R |
|---|---:|---:|
| all installed in one CPU view (triangles)¹ | 233,694 | 254,836 |
| non-finite and indexed zero-area faces | 0 | 0 |
| body paint length / width² / roof, cm | 442.89 / 193.83 / 123.60 | 470.84 / 189.5 nominal / 137.00 |
| front tire to sampled paint, nominal / +4.5 cm jounce³ | 4.28 / 1.04 cm | 4.25 / 1.05 cm |
| rear tire to sampled paint, nominal / +4.5 cm jounce³ | 3.76 / 0.32 cm | 4.24 / 0.22 cm |
| sampled nominal helmet-to-roof gap | 5.94 cm | 8.61 cm |

¹ Including glazing, lamp covers, reflectors, lit brakes, the wheel/controls
and all four tire assemblies. Excludes shared number plate text and the
runtime helmet and replay-linked forearm triangles.
² The GT-R mirrors are in body paint but not in the nominal body width.
Its overall CPU extrema including mirrors are 470.84 x 209.40 x 137.00 cm.
The R8 overall CPU extrema including mirrors are 442.89 x 203.70 x 123.60 cm.
³ Paint triangle vertices, edge midpoints, and centroid sampled against an
analytic rounded tire envelope at +/-29 degrees front steer, with the
corresponding 20-inch tires. This is not a full swept-triangle collision
proof. The rear bounds are close at the maximum perturbation.

### Driver shoulder and elbow continuity

The fixed upper-arm mount starts inside the torso envelope and ends at the
existing replay elbow transform rather than a second fixed hand position.
The sleeve and rounded elbow meet the dynamic forearm; wheel and hand
anchors are unchanged. In the standalone geometry check we used the
runtime pitch, forearm Loft (radii 5.0, 4.5 and 3.35 cm) and sampled the
steering-wheel rim tube at neutral, +/-20 degrees and the live clamp of
+/-71 degrees. The modeled shoulder lies inside the torso ellipsoid
(normalized distance 0.926). At -20 / 0 / +20 degrees the minimum sampled
forearm-to-rim clearances were respectively 0.98 / 1.28 / 0.98 cm for R8
and 1.12 / 1.39 / 1.12 cm for GT-R, excluding the hands intended to grip
the rim. At +/-71 degrees the smallest was 0.78 cm and 0.97 cm. This
checks the static mounting attachment and the analytic forearm envelope,
not GPU visibility, cloth wrinkles or a full swept-triangle proof.

### Dual-clutch footwells

Replaced the three tubular placeholders with brake, accelerator and a
fixed left footrest, using the two left-hand-drive cockpit photos. The
stamped plates have backed returns and separate grip grooves. The widest
treads remain separated laterally by at least 4.63 cm (R8) and 4.86 cm
(GT-R) in the static check. The two fixed mounts return to the floor; the
brake's shank extends up into the pedal bulkhead. The rough passenger-eye
and focused pedal-box CPU projections show the three separate mounting
surfaces without the old visible rods. Neither model currently animates
legs or feet, so this is not a foot-to-pedal contact or foot-animation test.
