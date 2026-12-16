# Audi R8 4S V10 Performance quattro coachwork, measured front

Reference: Audi's [engineering front, side and plan views](https://www.audi.com/en/publications/dimensions/dimensions-r8-coupe-performance-1448/download)
for the 4S facelift Performance quattro coupe, not a Spyder or RWD.
Overall 4429 × 1940 × 1236 mm, wheelbase 2650 mm; front overhang 993 mm
and rear 786 mm. The visible light ends before the inward black garnish.
Image wraps around the nose are verified separately from the printed front
projection. The exact [Audi moving frame](https://uploads.audi.com/system/production/media/74424/images/a6a90d0e8f8c178ecaefddda5745a4c04f880350/A192365_web_2880.jpg?1743593254)
was not used to shape this die. It provides the independent angled test.
The open-door front shot is useful for optical construction, not a
physical width datum or a mirror reference.

Drawing measurements are retained as numeric points; the CAD/artwork is
not bundled. Width is normalized with a single uniform image scale before
testing the frontal curves. For example, the upper shoulder of the outer
lamp is estimated at X=181.4, |Y|=81.1, Z=63.9 cm, compared with a
published end-surface point near X=201.2 at the same projected location.
Main lamp aperture spans about 42 × 15 cm in the front projection.
The actual center grille is about 97 × 31 cm measured to the inner
mesh border (99 cm measuring the outer trim), not 68% of physical
body width as an uncalibrated close photo might suggest.

Compression starts outside the wheel liner, interpolates monotonically
to the fitted front extremity and widens the lower outer return from
the actual engineering contour. It reshapes the continuous face, wing
and side junction instead of moving detached lights rearward. It holds
the original wheel centres, roof height, cockpit equipment and outer-width
constraints. New apertures, their bevels, mesh and cover sit on the same
physical coordinates. The near outer light is a squat rectangular
projector behind a transparent cover, with the adjacent vertical
reflectors and a shaded lower light guide. Mesh rods are clipped to a
small perimeter margin. The lower black tray ends behind the external
panel, not across the new curtain.

| Aperture ring | Previous orthographic IoU | Fitted orthographic IoU | Previous moving-photo IoU | Fitted moving-photo IoU |
|---|---:|---:|---:|---:|
| Main lamp | .578 | .970 | .470 | .898 |
| Singleframe center opening | .846 | .993 | Not scored | Not scored |
| Outer cooling aperture | .788 | .984 | .478 | .883 |
| Slender extreme outer duct | .000 | .952 | Not scored | Not scored |

The same engineering view supplies upper-edge rise angles between fixed
\(\lvert Y\rvert\) measurements. A positive angle rises outboard. Width
and height are the projected exterior aperture envelope, not the
inferred internal diffuser or optical cover thickness.

| Aperture / lateral interval | OEM width x height cm | Previous width x height cm | Rebuilt width x height cm | OEM / previous / rebuilt upper edge |
|---|---:|---:|---:|---:|
| Lens, 42.6–78.6 cm | 41.78 x 14.79 | 44.73 x 15.12 | 41.31 x 14.68 | 9.03° / 15.20° / 9.03° |
| Cooler, 60–78 cm | 32.19 x 23.46 | 26.38 x 22.42 | 31.36 x 23.33 | 18.89° / 28.03° / 19.14° |
| Singleframe half, 36–46 cm | 48.70 x 30.79 | 55.02 x 32.57 | 47.91 x 30.66 | -25.22° / -21.21° / -25.59° |
IoU compares projected outline areas against the engineering view and
the independent photographed contours (not app pixel color). Neither
measurement determines the hidden liner depth. The precise frame
and finishes remain a procedural approximation rather than Audi
surfaces or finished retail optical CAD. Compare real native frontal,
oblique, side, rear, and passenger views separately from this numerical
projection. This change covers the measured front tooling and lower windshield seat.

The full-size side drawing was registered on its two wheel centres
(x = 870.6 and 2944.4 px for 265 cm) and its platform line (y = 1068.5 px).
The upper silhouette at measured X stations is recorded in
[4s-side-cowl-profile.csv](4s-side-cowl-profile.csv), in centimetres from
the axle midpoint/up from ground. This is an engineering side elevation
at the specified height, not a façade-photo pixel-width estimate.

| Axle-aligned side-profile silhouette | Previous mean absolute vertical error | Rebuilt mean absolute vertical error |
|---|---:|---:|
| Bonnet, X 135 to 198 cm | 0.77 cm | 1.08 cm |
| Lower glass seat, X 115 to 135 cm | 3.61 cm | 0.54 cm |
| Rising windshield, X 68 to 118 cm | 2.21 cm | 0.31 cm |
| Roof crown | 0.46 cm | 0.46 cm |
| Fastback | 0.46 cm | 0.46 cm |

The lower windshield and its sheet-metal seat use the same longitudinal
forming field. The nearest tyre arches, front apertures and rest of the
body stay in position. The real 4S fender/bumper return is continuous:
additional tessellation at the outer duct now lands on the exact existing
outer-wing seam and interpolates its normals. Re-evaluating the curved
surface at independent spacing put the seam as much as 4 mm off the wing
chord in the first native build, giving the jagged paint transition seen
beside the light. Preserve separate narrow shut lines only in the places
where the actual source has them. The wing draw stop uses a short tangent blend rather than clamping a flat section behind the lights.

### Singleframe shoulder depth cross-check

The frontal dimensions did not by themselves constrain the Singleframe's
swept return. Independent side/plan registration put the outer and lower
marks respectively around X=221.3 and 225.8 cm, versus 217.3 and 221.9 cm
in the first build. The face now has a single local forward forming field
and a re-traced lower mouth. Its floor, hood join, cooling slots and
outer wing joins are unchanged. The mesh cover and radiator share the
formed edge, not separately shifted inserts.

On the actual assembled mesh and the same fixed cameras, grille mask
IoU is .8942 to .9651 in the frontal photo, and .8275 to .8753 in
the reserved moving quarter. The reserved P90 boundary error drops
from 40.28 to 22.68 pixels (2880 px frame). This is a perspective/
projection check, not a complete appearance or exact-match claim.
The held-out optical cover also stays stable (.872 to .875).