# ROAD SPORT: two additional coupe coachworks

The G87 and 982 references are observed from manufacturer photographs, not
CAD or scans. Meshes are generated in cm about the midpoint of the axles,
using the same wheel, steering, arm, helmet, brake and readout binding as
the rest of the field. No photo, logo or third-party model is embedded.

## Reference checks

* [BMW US, new 2025 M2 gallery](https://www.press.bmwgroup.com/usa/photo/compilation/T0443102EN_US/new-2025-bmw-m2?language=en_US):
  P90553540 front, P90553552 side, P90553550 rear, P90553306 cabin.
  Short squared nose, dark transverse fins in two small apertures, three
  lower channels, four separate outer tailpipes arranged in two pairs,
  raised deck lip, bolstered seats, wrapped instrument display.
  [Factory outline and dimensions, p. 3](https://www.press.bmwgroup.com/asia/article/attachment/T0443241EN/618424).
* [Porsche North America, 718 Cayman GTS 4.0](https://newsroom.porsche.com/en_US/model-range/718/718-cayman-gts-4-0.html):
  GT Silver static 055 / 4E9A2801, 057 / 4E9A2825, 049 / 4E9A0191
  and interior 081 / 4E9A3779. Sloped headlamp wells with one projector
  and four small light points on the wings, short rounded canopy, inclined
  intake behind the door, low tail-light bridge and two spaced exhausts,
  separate dashboard pods and a high centre clock.

## Review and bounds

Front three-quarter, side, rear three-quarter and passenger views of both
bodies were checked in a local CPU geometry preview. The first pass exposed
a door card projecting through the Cayman body. The card was pulled in and
lowered. Also adjusted the rear lighting band, closed a dash gap, refined
air-path and diffuser rims and adjusted the bumper overhangs. The preview
reports overall static lengths of 458.25 / 440.61 cm and roof heights of
140.3 / 127.56 cm; wheelbases 274.7 / 247.5 cm. These are mesh extents,
not guarantees of exact dynamic clearances. Preview includes one instance of
each wheel at nominal ride height and an unlit brake overlay; it is not a
measurement of native frame cost, live gloss or animation quality.

Still approximate: indicator construction, surface continuity, paint finish,
mirrors, controls, instrument artwork and upholstery. The centre readout
is live but decorative ancillary dials do not reproduce OEM data.

A second pass checked both bodies against front/rear elevation, side,
front/rear three-quarter and passenger frames of the native first build.
The Cayman needed a smaller rear pane with painted rails, flatter tail
optics tied into the centre strip, and a low dark valance joining the
three apertures with visible horizontal fins. Both cars now use
dashboard-specific decorative maps and have small splays where the arch
meets the vertical returns. The revised static CPU preview emitted
128,532 / 134,952 triangles including wheels, no nonfinite components,
no coincident triangles after float conversion and no zero normals.

Nominal tyre clearance check: for every opaque body triangle, sample each
vertex, edge midpoint and centroid against the tyre cylinder (published
width and nominal radius, no rounded shoulder) at each axle centre. Rotate
the front wheels 0, +/-8, +/-15 and +/-20 degrees. This found an internal
Cayman door liner and floor encroachment of up to 3.46 cm. With those
panels shortened, no sampled point lies inside any tyre cylinder on either
side. This is a static sampling test, not a full suspension sweep.
