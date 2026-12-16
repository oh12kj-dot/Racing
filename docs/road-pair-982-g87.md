# ROAD 04 and 05: registered front assemblies

Measured source: `06bab669` vs `5091b92d`. Geometry work is confined to
`RoadNewCoupeArt.h`. This is a photo-constrained reconstruction of the nose,
not an assertion of scan fidelity for the whole car.

## Sources and scale

* **G87 M2, June 2024 update:** [BMW release](https://newsroom.bmwgroup.com/apac/the-new-bmw-m2),
  [factory elevations p. 3](https://newsroom.bmwgroup.com/apac/download/55652e2a-1fb1-479a-a042-722bd446cddc/20260729132507770-940.pdf),
  [front](https://content.presspage.com/uploads/3242/4328de63-3c81-4308-876c-5ff099598372/P90553553_highRes_the-new-bmw-m2-06-20.jpg?10000),
  [low oblique](https://content.presspage.com/uploads/3242/eaa042da-7e1d-4e5b-a139-4366478d521b/P90553541_highRes_the-new-bmw-m2-06-20.jpg?10000),
  [side](https://content.presspage.com/uploads/3242/75a53b20-eef5-44df-b26b-7bad317e768b/P90553552_highRes_the-new-bmw-m2-06-20.jpg?10000).
  Rasterize p. 3 with pdftoppm at 750 dpi. Crops are [x,y,w,h] in the JSON.
  Bfront uses 1,142 px per 188.7 cm (mirrors excluded), 855 px per 140.3 cm;
  Bside and Bplan use the 84.9 cm overhang at 475 px. The drawing is
  simplified, with 2–4 px strokes. Do not treat its drawn outline as CAD.
* **982 718 Cayman GTS 4.0:** [Porsche AU near front](https://newsroom.porsche.com/dam/jcr:69db054b-62de-4ff5-96c1-b55b0ff9c1c6/Porsche%20718%20GTS-0746.jpg),
  [AU front quarter](https://newsroom.porsche.com/dam/jcr:590310ec-aaf5-4f5a-8df5-9b856be759d0/Porsche%20718%20GTS-1255.jpg),
  [silver side](https://newsroom.porsche.com/dam/jcr:d9643345-15aa-4494-b073-e3e7d8cd0700/GT_Silver_Cayman_GTS_4.0_057_4E9A2825.jpg),
  [silver quarter](https://newsroom.porsche.com/dam/jcr:f79def7a-4402-43ac-87d8-1465648b829a/GT_Silver_Cayman_GTS_4.0_055_4E9A2801.jpg),
  [reserved AU quarter](https://newsroom.porsche.com/dam/jcr:5143904f-2afc-4c4f-bad3-a0792abe150d/Porsche%20718%20GTS-0707.jpg).
  Triangulation uses common shell points, a 247.5 cm wheelbase and a
  symmetry prior. The silver car has different marker and lamp internals.
  Use its shell, not its light signature, for this AU-style nose.

[Registration data](road-pair-982-g87.json) contains source hashes, measured
points, uncertainty assumptions, poses, QA mesh rail slices and actual 3D
rail coordinates. Coordinates are vehicle-local cm from the road at the
axle midpoint, X forward and Z up. Front drawings may use the opposite
side of this symmetric assembly. Projection angles are image secants
(positive rises to the right), not physical pitch angles.

## Why the old face looked wrong

**G87.** The lens ran only 21.68 cm aft; the side elevation requires about
44 cm. It was confined to a nearly frontal tile. No amount of enlarging
a flat lens could reach the correct wing position in side and plan views.
The new lens wraps 44.04 cm. The ~1.1°-off-axis in-game photo is a visual
check; the following numerical comparisons use the drawings, not that
game camera.

| Drawing measurement | Reference | Old | Rebuilt |
|---|---:|---:|---:|
| One lens width / car width | 19.70% | 17.97% | 19.89% |
| Lens height / car width | 9.54% | 7.56% | 9.51% |
| Front upper edge, picks 1→4 | +16.9° | +5.7° | +17.6° |
| Side upper edge, 2→7 | +12.7° | −2.6° | +15.1° |
| Plan sweep, 1→4 | +55.5° | +56.3° | +55.8° |
| Kidney dark throat span, cm | 38.7 × 17.4 | 42.4 × 20.7 | 38.8 × 17.3 |
| Centre mouth width, cm | ~96.5 | 79.6 | 96.2 |

The painted shoulder and the dark throat are separate rings. A triple
horizontal grille sits behind the returning cheek; the outer coolers have
vertical cores. The optical box has four internal facets behind a stepped
light guide. The cap by the side inlet is a contour-following groove in
the passenger-side cheek, not a cylinder projecting from a curved panel.

**982.** The old lens was nearly the right *width* but seated too far
forward. The leading X changed from 204.17 to 194.78 cm (triangulated
inner/lower point 195.32 ± 1.06 cm in X). Its apex was reconstructed from
a target at X154.53, |Y|74.43, Z78.73 cm; the coordinate sensitivities
are 0.61, 0.74 and 0.77 cm. The bonnet knee is at |Y|41.77, Z60.95 cm.
The side repeater spans two surface charts: its support now follows the
actual stitched triangles instead of a tangent extrapolation. This retains
the wheel opening; the marker tail is shorter than the silver reference.

| AU front, 2,600 × 1,733 | Reference | Old | Rebuilt |
|---|---:|---:|---:|
| Lens projected width / 783 px body | 16.35% | 16.52% | 16.48% |
| Lens upper edge, picks 2→8 | −39.6° | −28.7° | −39.3° |
| Running light, projected span | 119 × 22 px | 134 × 23 | 116 × 21 |
| Running light top, 2→5 | −5.6° | +0.8° | −5.3° |
| Upper side duct, projected span | 220 × 55 px | 131 × 77 | 216 × 53 |

The three separate rounded holes were replaced by a continuous aperture
and a stepped web. Its centre-side leading rail runs from |Y|29.2, Z35.0
to |Y|39.8, Z26.8 cm. The inner wall turns back to X206.4, |Y|32.1, Z37.0
then X206.0, |Y|43.7, Z27.4. This depth is essential in oblique views.
The duct span above uses the upper rail, back of the blade and inner wall,
not the bounding box of the full-width mouth.

## Checks not used to draw the initial front outlines

| Measurement, median pixel distance | Old | Rebuilt |
|---|---:|---:|
| BMW B41 low three-quarter lens | 18.15 | 3.52 |
| B41 kidney throat / side duct / lower | 10.75 / 21.51 / 21.31 | 4.48 / 2.84 / 5.88 |
| BMW B52 side lens | 16.44 | 3.88 |
| AU p982co2 lens / runner / upper duct | 9.90 / 43.42 / 63.85 | 4.69 / 4.37 / 6.52 |

B41 and B52 use full 1,388 × 1,041 resamples of the BMW press photos.
Camera poses were estimated from hubs, rim and tire points, and plate
or body anchors, without fitting to the lamp or grille marks. Anchor RMS
is 7.11 and 6.39 px respectively. p982co2 is 2,600 × 1,738; its nose
was excluded from triangulation but checked during iteration. This is not
a blind test. Its lamp envelope overlaps the marked polygon by 0.862 IoU
(previously 0.679); upper slot 0.820 (previously 0.076). The thin runner
still differs: 210 × 28 vs 218 × 18 px, 0.592 IoU. Those supplemental
area checks use projections of the optical cover triangles or the slot
boundary, not final shaded pixels. They cannot measure material quality.

**An ambiguous result retained:** B53's shadow line against the *outer*
kidney ridge worsened from 9.36 to 10.49 px. Against the first slope break
the same points improve 9.37→5.62; independently marked dark throat
14.97→7.11. The cropped plate masks part of the bevel and the assumed
52 cm plate/43.4 cm centre can bias vertical placement by ~8 px per cm.
The outer ridge is better assessed in the front elevation (2.46→0.71 px).
No claim is made that the photographed shadow follows the outer crease.

## Reproduction and native checks

Run `python tools/verify_road_pair.py --check-header` with NumPy. The script
projects the stored 3D boundary polylines, computes nearest **segment**
distances from each hand pick and prints median, p90, maximum and selected
secant angles. Width and angle are distinct tests. One-way distances do
not penalize unmarked extra geometry. The 982 upper slot is tested against
the mouth, deep step and return curves together. Optional `--mesh-dir`
and `--baseline-dir` verify the stored rails against raw QA exports. These
are little-endian files named 3body.bin, 3lamps.bin, 4body.bin, 4lamps.bin:
int32 vertex and index counts, ten doubles per vertex (XYZ, normal, RGBA),
then int32 triangle indices. Each JSON slice gives file, first vertex and
count. Stored integers are hundredths of a millimetre, a serialization
precision, not a statement of survey accuracy.

The isolated Win64 Shipping build used the exact header recorded in JSON.
18 native 1920 × 1080, 100% offscreen views passed frame count and size
checks. Seven views per car repeat the baseline camera settings; the two
additional oblique/detail cameras per car are visual inspections, not
registered OEM poses. Capture hashes are provenance, not render tests
across different machines. The second pass fixed a partly buried G87 cap
and 982 marker tip; the latter now follows the wing at 1.34–2.11 mm proud
of the skin. Cabin glass and rear light exports are byte-identical.
Length changed by <0.4 mm on the 982, width and height unchanged. The
shell triangle cost rose from 140,490 to 180,516 (G87) and 149,036 to
182,022 (982) per vehicle; this was not a full-grid frame-rate benchmark.

Trim markings, absence of the AU front registration on the 982, reflector
material, exposure and lighting differ from the photos. This change does
not adjust the renderer, simulator, cabin, wheel or release configuration.
