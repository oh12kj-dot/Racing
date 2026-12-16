# FL5 / ZN8: front press, bonnet and side exit

Applies only to the original, badge-free ROAD meshes for Civic Type R and
GR86. This is a **photo/drawing fit**, not a factory surface scan. The base
is 5091b92d. No dimensions in the simulator, chassis/wheel anchors, glass,
interior, physics or paint/shader assets were retuned.

## Cause and correction

The old nose put a complete headlight pocket, upper grille, outer duct and
lower radiator on a near-transverse panel. Varying the roundness of its holes
could change a front projection but not where a lamp ends on the wing. The
side view exposed the missing sweep. The old 86 wing exit was a strip stuck
over the side; the FL5 extractor began close to the windscreen.

The replacement uses a different section table and a different cut network
for each car. A grid of curved patches shares a single set of corners, boundary
curves and station breaks. Apertures omit the outer skin and have returns,
bezel, lens or grille, and a back wall. Lamp spans are measured on the
lens mesh, not inferred from the dark surround. The bonnet, brow and arch
now meet on the same rails. New crease lines, a two-slot inset in the FL5,
and a recessed outlet behind the 86's front wheel are formed in that skin.

### Drawing datums

Centimetres, X forward from axle midpoint, Y out from the centreline and
Z up. Dimensions from drawings are approximate (line thickness and the
trim/interpretation of a lens edge give about 0.5–1.5 cm uncertainty).
The angle below is atan(fore-aft span / transverse span), a measure of
**plan envelope sweep**, not lens normal or front-view tilt.

| optic | drawing X/Y/Z span (cm) | old X/Y/Z | new X/Y/Z | sweep: drawing / old / new |
|---|---|---|---|---|
| FL5 | 46.7 / 46.7 / 15.0 | 24.53 / 42.55 / 15.70 | 46.54 / 47.37 / 15.00 | 45.0° / 30.0° / 44.5° |
| ZN8 | 41.7 / 32.4 / 18.9 | 31.13 / 31.58 / 16.24 | 42.20 / 32.10 / 19.26 | 52.2° / 44.6° / 52.7° |

- [Honda FL5, p.45](https://www.honda.co.jp/factbook/auto/CIVIC_TYPE_R/202209/P45.pdf#page=1):
  front span about 935 px / 189 cm at 1200 dpi. In a crop beginning
  (6900,6680), centre x=589, ground y=1021, the right optic runs x≈783–1014
  and y≈651–725. Its profile from the matching elevation spans 231 px.
  Upper intake half-width at the brow 46.5 cm, at the chin 31.3 cm;
  lower opening upper corner Y≈44 cm/Z≈48 cm. The plan view places
  the broad ~67 cm extractor 37–49 cm behind the nose. Stock was ~91–121 cm
  back. The new slot centreline runs 34.8–47.0 cm back from the physical lip.
- [Toyota GR86 technical views, p.1](https://global.toyota/pages/global_toyota/your-vehicle/GR868_1.pdf#page=1):
  at a 5400 px long edge, normalised by the 177.5 cm width, about 5.09 px/cm.
  In the side crop starting (780,2820), axle x=486 and ground y=674.
  The optic runs x≈135–347 and y≈277–373, plan view width 165 px.
  Elevation of the nose, air blade and fold in each cheek taken separately;
  the hooked slot is **not** a vertical rectangle.
  [Toyota side view](https://global.toyota/pages/news/images/2021/10/28/0900/20211028_01_14_en.jpg):
  the wheel-centre separation is about 420 px for 257.5 cm. The wing exit
  pivots from roughly (295,194) to (329,263), ~26° from vertical.
  New throat ends (X,Z)=(88.7,63.5) and (68.2,21.4) cm.

## Front photo fit and independent oblique checks

[Honda front](https://wieck-honda-production.s3.amazonaws.com/photos/c894e379ed83554cf608d4fbe87fa2ea538f7951/preview-928x522.jpg),
[Toyota front](https://global.toyota/pages/news/images/2021/10/28/0900/004.jpg).
See [raw pixel picks](road-fl5-zn8-fit.csv). Use the same **photo**
fixture in tools/road_finish_ab.py, ROAD 8 / 9, 1920×1080, 100% for both
builds. Rotate the vector from body_left to body_right onto the horizontal,
normalise this outer body span (not mirrors) to 100, and use the range
of the matched points for width and height; average left/right. For the
grille compare top and bottom chord and difference of their mean heights,
plus the chord at the wide points. Missing corners of the old FL5 side
opening are excluded from **all** three side-opening measurements. Lamp
tilt is the angle between the midpoints of inner and outer pairs, positive
outboard-up. Width and height errors are percentage points of body width,
not percent of part size. Manual uncertainty ±5 px (Toyota front ±3 px).
The rolling Honda is slightly cambered, has lit DRLs, and is not a
calibrated orthographic source. For geometry, the technical view takes
precedence over forcing a match to a single perspective.


| front projection | photo | 5091b92d | revised |
|---|---:|---:|---:|
| FL5 lamp span × height | 25.26 × 9.45 | 22.60 × 7.16 | 22.11 × 8.14 |
| FL5 lamp tilt | 8.31° | 5.80° | 6.94° |
| FL5 upper intake top / bottom / height | 48.52 / 32.59 / 10.06 | 43.95 / 40.06 / 4.87 | 52.02 / 33.94 / 10.29 |
| FL5 main top / bottom / height | 53.74 / 54.23 / 13.80 | 54.80 / 64.53 / 17.11 | 52.57 / 51.18 / 15.99 |
| FL5 side opening span × height | 12.20 × 14.94 | 11.13 × 17.80 | 12.38 × 15.58 |
| ZN8 lamp span × height | 17.01 × 10.90 | 17.63 × 8.63 | 16.84 × 11.48 |
| ZN8 lamp tilt | 18.63° | 18.55° | 18.77° |
| ZN8 main top / bottom / height | 50.87 / 54.36 / 15.26 | 51.93 / 50.89 / 15.10 | 51.42 / 55.89 / 15.95 |
| ZN8 side opening span × height | 15.84 × 18.60 | 9.52 × 18.82 | 13.71 × 17.44 |

Mean absolute front size discrepancy (table above plus the lower intake
chord at the wide pick, excluding angles) is 3.79 → 1.70 points for FL5,
2.09 → 0.99 for ZN8. For FL5 the wide chord is measured at the medial
bend of the central opening at 42% depth, not where the continuous opening
turns out into the side slots. Not all projected features improve. Most
notably, the projected FL5 lamp reads ~3 points narrower than the moving
reference even though the physical envelope matches the drawing within
7 mm. Measured sweep, not stretching the housing to compensate for a
projected error from a different lens, is the aim.

The independent obliques are [Honda](https://wieck-honda-production.s3.amazonaws.com/photos/579c39ec79844568a8e17265ac3681844f76cc1d/preview-928x522.jpg)
and [Toyota](https://global.toyota/pages/news/images/2021/10/28/0900/003.jpg).
Estimate camera yaw, pitch, roll, distance, scale and translation from
both visible wheel centres, tyre/ground contacts, and body silhouette
extrema, **not** lamp points; hold that camera fixed for both meshes.
At yaw 21.46° (FL5) / 45.02° (ZN8), project the near lens vertices onto
the unscaled source frame. Mean absolute discrepancy of the four bounds
against the annotated lamp box, in pixels:

| model | photo L/T/R/B | stock error | revised error |
|---|---|---:|---:|
| FL5 | 341 / 316 / 426 / 337 | 4.28 | 2.32 |
| ZN8 | 230 / 136 / 347 / 179 | 17.14 | 5.26 |

This is a box check, **not** contour IoU. Wheel-centre pick and camera-fit
error are a few px. The Toyota inboard end is still about 11.5 px too far
forward in that projection. Brightness, reflections, moulded optics, badge
and plate treatment differ; hidden depths and local fillet radii are estimates.

## Validation

Initial matched Shipping views revealed an abrupt bonnet-to-lamp highlight
and a reversal of ~8 mm at the coupe wing crest. The tool now sweeps
relative to crown height. Two closer angles then exposed a short vertical
line farther back: the old nose draw was still active over the last part
of the arch, despite the new skin. Adjacent normals in the upper side
could diverge by 130° even though their coordinates coincided. Removed
the redundant front draw and shared the forming tangent across that joint.

Checked the generated mesh against the unmodified baseline: all 32/32
sampled arch stations per car coincide, as do the internal die edges and
bonnet seam (<10^-7 cm). No inverted parameter cell in a 39×39 subdivision
of each of 96 cells across both models. Finite vertex/normal buffers, valid
indices, glass triangle counts 9,384 each, cabin positions and topology
unchanged (25,367 / 28,347 vertices). Nine-car static geometry tally with
these two replacements: 1,490,550 → 1,493,046 triangles (+0.17%).
Matched native Windows Shipping inspection: 1920×1080, no upscaling,
front, square, oblique, profile, rear, rear-square, passenger, low telephoto
and close oblique for each car. No OEM bitmap is distributed.
