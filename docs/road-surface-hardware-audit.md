# Road Sport: surface, hardware and cabin revision

The baseline for this revision is 01e414d0: five original procedural coupes.
The release inspection used 30 native captures (three-quarter front, profile,
three-quarter rear, head-on, straight rear and passenger for each family).
Manufacturer photographs are the external references, not the diagnostic
triangle renders. See the [Supra, Z and Mustang reference table](road-three-photo-audit.md)
and [M2 and Cayman factory photographs](road-m2-cayman-audit.md). For the
fastback screen, compare the [Ford US dash](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:bf2688d8-c721-4f9a-9e4f-0f50cd0f99b5/as/26_FRD_MST_61008.webp).
For 718 rear glass, quarter and caliper placement the GT Silver factory
photos were used, not racing-body or Boxster shots. Reference trim, age,
steering side and lighting can differ; none of the photographs, logos,
scans or CAD assets are embedded or redistributed.

## Defects and changes

- A90: the old smoothstep longitudinal draw-in could reverse neighbouring
  sections on the short front overhang (maximum slope 1.5 times draw/run).
  Bound the new power-law derivative below 1 and bias the grille returns
  outwards. Change the six projector cups, hood line, aperture sweep,
  shoulder and heater shelf; build a separate horizontal tablet layout.
- RZ34: lower the bright centre of the thick glass bands, preserve the
  earlier continuous grille, curve the projector cassette into the wing,
  and return the upper hatch reveal to the pillars. Make the triple
  gauges readable and fit a tiled road head unit and a sewn blue fascia.
- S650: change the upper opening, split the rear into three moulded
  chevrons per side rather than pairs of glowing rods, and bridge the dark
  valance into the rear corners. Use separate framed centre vents and a
  drive-settings page on the wide display.
- G87: curve the tile shoulders around the optics, add bonding borders
  and a painted surround to the previously edge-to-edge backlight, fit
  a three-dimensional projector and bevels, trapezoidal end vents,
  upholstered door top and shaped passenger fascia.
- 982: keep the optical units laid back on the wings; place the projector
  and four reflector cells below a conformal cover. Reprofile the hatch
  header and lower side returns, raise the centre vents into shaped cowls
  and fit the stopwatch cradle, glove-box recess and seat inserts.

The five use derived profiles, not an imported car. Door mirrors use a
moulded cap, sealing step and dark reflective inset, not camera feeds.
Pedal-driven brake layers stay separate. Only the Road clear coat and
laminated glass need a recook. The broad sky/ground term compensates for
missing environmental return and is not a measured BRDF or a rendered
reflection of objects. Stock GT3 reflector and cover materials are reused
without changing GT3, Formula or daylight headlight state.

A common axle builder reads each family's visual dimensions. The rims use
hollow barrels, forged sections and inset five-bolt hardware. The brake
calipers follow hub travel and the axle direction, not the spinning wheel
rotation. Disc radius, caliper finish and casting sections are visual
approximations. No changes to solver, steering, order, tyres or brake input.

## Checks and limits

CPU triangle check at this stage: 155,784 / 147,278 / 163,582 /
180,474 / 177,562 triangles (family order above), no non-finite
coordinates, collapsed shading normals or zero-area exported triangles.
The export includes one vehicle per family, wheels, unlit lamps, interior,
steering, helmet and readout; excludes runtime arms and lit brake insert.

Use the five native passenger views and all five rear profiles after
rebuilding. In motion, verify calipers stay fixed at the carrier while
spokes rotate, and rear inserts brighten and extinguish with the pedal.
The CPU geometry export checks finite coordinates, normal magnitude and
triangle area, not the material graph, steering or image quality. Sizes
and glazing are not calibrated to automotive tolerances. Aperture radii,
panel gaps, real upholstery patterns, interior lettering, actual mirror
feeds and infotainment software are not OEM matches. Camera and headlamp
photometry, paint thickness, tyre markings and unobstructed clearance
through all suspension positions have not been measured.

## Second inspection: shape before ornament

A profile is rescaled by **the two wheel centres**, not the enclosing
rectangle. This separates wheelbase, greenhouse length and the bumper
overhangs. The comparison below uses the aft distance from the front hub
to the visible bottom of the windscreen, divided by wheelbase. The code
values are cowl stations, not a claim that a camera can measure to 1%.
The photographic picks can vary by several percentage points with camera
yaw, lens, recess of the glass, and where the pillar hides the seal.

| Family / profile | Earlier station | Revised station | Approx. reference |
| --- | ---: | ---: | ---: |
| [A90 RZ](https://global.toyota/pages/news/images/2019/05/17/1300/rendition/20190517_01_20_W610_H407.jpg) | 22% | 29% | 31% |
| [RZ34 Performance](https://wieck-nissanao-production.s3.amazonaws.com/photos/02e849000e8d069d74e0512ed690e7b6c88ade86/thumbnail-720x404.jpg) | 23% | 28% | 26% |
| [S650, auxiliary profile](https://www.guysgab.com/wp-content/uploads/2022/09/2024-Ford-Mustang_4.jpg) | 21% | 27% | 26% |
| [G87](https://content.presspage.com/uploads/3243/57a67188-ff2d-41b2-a917-059dd7c35c65/800_P90553552_highRes_the-new-bmw-m2-06-20.jpg?10000) | 29% | 28% | 28% |
| [982 GTS 4.0](https://newsroom.porsche.com/en_US/model-range/718/718-cayman-gts-4-0.html) | 18% | 18% | 16% |

The Ford profile is a secondary source with an optional rear wing, used
for *position* only. See the Ford gallery in the earlier audit for the
GT front/rear and cabin. The 982 profile is GT Silver Static 057 /
4E9A2825. No wing from a different trim was added. The significant error
was the A-pillar starting too far forward on the three original models.
The B-pillars also used to lean the wrong way as the glass tapered.
Lifting all five pillars together, or darkening glazing to hide the problem,
would not have fixed either cause. The pillar stations, feet, quarter lights,
headers and weatherstrips are now defined in each vehicle's coordinates.
The bumper, side and deck share a rounded forming die; trim normals sample
that die instead of using unrelated chord lengths across the seams.

### Rear view

The following observations concern shape and construction, not a match to
the manufacturer's brake wiring sequence or to photographic exposure:

- [Toyota rear](https://global.toyota/pages/news/images/2019/05/17/1300/rendition/20190517_01_02_W610_H407.jpg),
  [oblique](https://global.toyota/pages/news/images/2019/05/17/1300/rendition/20190517_01_23_W610_H407.jpg),
  [lamp](https://global.toyota/pages/news/images/2019/05/17/1300/rendition/20190517_01_04_W610_H407.jpg):
  the liftback rises centrally, rather than across its entire width.
  The long island points inboard and the light loop is outboard. Join the
  corner grooves to the housing, turn them outwards and place the
  lower light elements inside a dark trapezoid. Widen the forming radius
  around the registration recess to remove radial pinching.
- [Nissan rear](https://wieck-nissanao-production.s3.amazonaws.com/photos/f19efc5879b291ef82bc4963161593679a9a29f0/preview-928x522.jpg):
  the black section is a bounded band on a painted shoulder, not the
  whole hatch. Form the shelf and the twin hollow light guides, with
  subdued inner cells. This is the pre-facelift reference.
- [Ford GT rear](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:f9dc36db-faa7-4bb3-8d82-fbeeb89c1f9f/as/26_frd_mst_tld_17A2621.webp):
  wrap the boot over a recessed V. The three blades and their opening
  have a common bend, with the lower corners joining the boot cut.
- [BMW P90553564](https://content.presspage.com/uploads/3243/76ca8dc6-e94e-45fe-a9aa-9e8ea4f086e8/800_P90553564_highRes_the-new-bmw-m2-06-20.jpg?10000):
  taper the inboard end and separate the folded light guide from the
  smoked lower prism; shape the bumper cheeks around the plate.
- [Porsche GT Silver Details 077](https://newsroom.porsche.com/.imaging/mte/porsche-templating-theme/teaser_original_720/dam/US-local/Vehicles/718/GT_Silver_Cayman_GTS_4.0/Details/GT_Silver_Cayman_GTS_4.0_077_4E9A3451.jpg/jcr:content/GT_Silver_Cayman_GTS_4.0_077_4E9A3451.jpg):
  turn the lamp farther onto the quarter panel. Seat the thin guide
  above cells in the smoked lower trough instead of exposed red ticks.

### Front view and end planes

- [A90 front](https://global.toyota/pages/news/images/2019/05/17/1300/rendition/20190517_01_03_W610_H407.jpg):
  raise the central opening toward the two pointed lamp ends, carry the
  wing grooves into the housings and form open diamond cells.
- [RZ34 grille](https://wieck-nissanao-production.s3.amazonaws.com/photos/5c3cbcca5a37b74f3d2ad3851761775a5e5c8317/thumbnail-720x404.jpg)
  and [lamp](https://wieck-nissanao-production.s3.amazonaws.com/photos/21bbbe658971ee10e7027e4e3e1ff5e6b879579d/thumbnail-720x404.jpg):
  separate the silver-edged upper cells from the dark lower radiator
  path; independent upper and lower eyebrow arcs and amber outer return.
- [S650 face](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:90e46266-9516-4cef-9fe7-f7821eab0b04/as/2026_Mustang_05_orfy.webp):
  enlarge the central grille, open staggered six-sided cells and draw
  the two lower corners into the broad crease beneath the lamps.
- [G87 outboard return](https://content.presspage.com/uploads/3243/e6697597-1845-48be-a0ab-bc46edcf3f1a/800_P90553556_highRes_the-new-bmw-m2-06-20.jpg?10000):
  re-form the twin apertures around three horizontal rails and deepen
  the lower struts. A follow-up rear three-quarter inspection showed a
  kink in a reflector; the bumper now has a continuous tangent beneath it.
- [982 leading lens](https://newsroom.porsche.com/.imaging/mte/porsche-templating-theme/teaser_original_720/dam/US-local/Vehicles/718/GT_Silver_Cayman_GTS_4.0/Details/GT_Silver_Cayman_GTS_4.0_069_4E9A3485.jpg/jcr:content/GT_Silver_Cayman_GTS_4.0_069_4E9A3485.jpg):
  extend the inclined recess, seat its inner trim and rebuild the lower
  bridge and vanes. This is a different construction from a vertical
  headlight in the bumper face.

Recheck extremities after every change to end-panel draw. The solid
and glass export spans 438.09 / 438.00 / 481.09 / 458.00 / 440.50 cm.
These are measured extents of the generated meshes, not accuracy claims.
No wheel-centre, simulation, pit or collision shape was modified.

### Cabin, clearance and what the checks cover

The earlier generic readout obscured the production instruments. The
occupant, wheel grips, switch packs and the animated readout now align to
the respective displays. Gear, rev band and the 982 needle use simulation
state. Centre-stack pictures are indicative, not working infotainment.
The five family/ten gear/nineteen RPM-band CPU sweep checked geometry
and topology, not visibility from every possible passenger camera.
The road numbers use individual glyphs and a recessed support, rather
than segment figures and a plate floating forward of the bumper.

Latest CPU counts in the order above: 186,044 / 171,952 / 193,968 /
198,456 / 191,236 triangles before the separate brake layer. The
brake inserts add 496 / 320 / 1,296 / 1,536 / 336. All exported positions
and normals were finite, no zero-area triangles, and the lit portions
had symmetric lateral bounds. These numbers use the export scope above,
not all dynamically generated arms or a packaged draw-call count.

For the arch check, compare painted skin and nearby trim separately to a
tyre envelope placed at each production hub. Sample mesh vertices, edge
midpoints and face centroids. Nominal front paint margin through +/-20
degrees: 3.34 / 3.71 / 4.29 / 3.04 / 3.15 cm. A deliberately broader
front test (+/-29 degrees, +/-4.5 cm vertical) and rear test (+/-4.5 cm
vertical) including nearby trim found no negative sample, but the
smallest gaps are only a few millimetres. These are **not** full triangle
intersection tests, measured suspension kinematics or OEM tolerances.
Inspect in motion near steering lock and during compression.

No new material cook for the second inspection. Remaining differences:
trackside objects are not reflected faithfully in glazing, shaded cabin
detail can collapse into black, outer corners have less surface variation
than in the factory photos, and real lens photometry is not reproduced.
For native review use matching fixed camera/gear/brake states: a grid
photo with the pedal applied is not evidence of a lamp stuck on.

## In-car finish and isolated reflection trial

The inspection preset and the passenger view use different grading. QA
therefore compared the **player camera** too, using `tools/road_finish_ab.py`:
same executable, seed 1812594824, time 1.0 s, 24 cars, driver HUD hidden,
native 1920x1080. In the inner crop (x 17.4-90.5%, y 53.6-85.5%), the
fraction of near-black pixels (8/255 or darker) decreased from
7.48 / 3.45 / 7.43 / 8.70 / 2.66% to 2.46 / 2.85 / 4.96 / 4.42 /
1.51% in Supra / Z / Mustang / M2 / Cayman order. This is a visibility
check, not a calibration against a measured production car.

A disposable build using the same source as c4b2e028 also tried the
[Lumen front layer](https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-global-illumination-and-reflections-in-unreal-engine)
on exterior shots. **Not shipped.** The stock and probe runs were the
same offscreen Shipping binary, 24 cars with this seed, following the
same Supra over race seconds 2.5-13.5. The render view matched the
viewport at 100% screen percentage, no upsampling. GPU timings on the
RTX 4060 Ti 8 GB (median / p95 / p99 in ms) from one short pair per mode:

| Native view | Existing | Probe | Frames (existing / probe) |
| --- | --- | --- | --- |
| 1920x1080 | 14.32 / 15.32 / 15.82 | 15.23 / 15.88 / 16.21 | 744 / 708 |
| 3840x2160 (probe first) | 37.87 / 40.07 / 40.90 | 39.24 / 41.61 / 42.12 | 285 / 276 |

The paired stills (Supra / Mustang front three-quarter, Z side, M2 /
Cayman rear three-quarter) showed no clear new trackside detail in the
glass. In sample regions the p95 absolute channel change was 1-3 levels
out of 255 on glazing and 1-2 on paint/background, including temporal
variation. This result does not establish whether all translucent
surfaces were eligible or whether the trial would work in other light.
It did not justify the measured increase in frame time.

## Mirror and fascia fit

Passenger-frame inspection identified the G87's protruding dark bar at
(1800, 496) in a 1920x1080 image. Ray/triangle replay of the camera
matched the old top rod, not the windscreen edge. Compare the [BMW M2
mirror close-up](https://www.bmw-m.com/content/dam/bmw/marketBMW_M/www_bmw-m_com/topics/magazine-article-pool/2023/m2-mpp/bmw-m2-mpp-seitenspiegel-01-gallery.jpg):
the optional carbon finish is not the target; the cap flows into a thin
inboard brow with a horizontal repeater and a swept lower mount. Form
that brow in the cap surface, sweep the lower mount into its seat,
and close the reflective insert and front skin at the centre without
cylinder buttons. Use the same ring at the glass/trim junction and
outward cap normals on all five mirror sets.

For the ten assembled mirrors, a static triangle separation test verified
that each foot seats against the door, each support seats in the foot
and housing, and no support enters the reflective insert. It found no
contact between the main housing/rim and the adjoining vehicle body.
These are generated-mesh tests, not bolt tolerances or impact tests.

The dark triangle beside the A90 and Z outer register (near 1550, 889)
was the exposed flat end of a second dashboard loft at x=30 cm. S650
shared that geometry; the G87 had an unsupported sheet at x=32 cm. The
new pad uses a continuous rolled section between the kick panel and
each car's own windscreen landing. Registers have an integral return
and recessed throat rather than a second overlapping box. Compare the
trapezoidal M2 outlet and rail to BMW P90553306, and the raked, arched
718 outlets to [Porsche 081 / 4E9A3779](https://newsroom.porsche.com/dam/jcr:1fd1861c-eb54-4d25-8403-bb84bc497ac7/GT_Silver_Cayman_GTS_4.0_081_4E9A3779.jpg).
The latter previously had a dark cylinder breaking through the top
of each pod. Their recesses, vanes, trim and cowls now share a single
section; the glovebox, latch and stitching follow the rounded pad.

CPU check against the pre-change geometry: 1920x1080 passenger camera,
also turned left/down (20.02/11.6 degrees) and into the footwell
(7/20 degrees), all five families. No newly open pixels on the dash
using an axial-depth change from under 82 cm to over 135 cm. The one
change in the far-right window was attributable to the G87's old upper
rod and lower mount. This is a coarse hole test, not a test of every
camera orientation. Re-exported body/detail counts: 190020 / 175280 /
197944 / 208476 / 202768 triangles; the brake inserts were unchanged.
