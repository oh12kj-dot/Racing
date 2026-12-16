# ROAD coupes: front section, opening and cover measurements

Model change: `5091b92d` to `171ff005`, in `RoadCarGrid.cpp` only. This is a
front bodywork study, **not** a scan or an assertion of complete visual
identity. Ratios in this note describe physical cut lines. The pixel checks
project the generated geometry into a photograph; they are not scores of
a whole screenshot, or of the image after reflection and occlusion.

## Calibration

* **A90 Supra**, 2019 3.0. [Toyota Japan front](https://global.toyota/pages/news/images/2019/05/17/1300/20190517_01_03.jpg),
  [profile](https://global.toyota/pages/news/images/2019/05/17/1300/20190517_01_20.jpg),
  [three-quarter](https://global.toyota/pages/news/images/2019/05/17/1300/20190517_01_22.jpg),
  [UK front](https://media.toyota.co.uk/wp-content/uploads/sites/5/2019/05/JL3_2437-1-scaled.jpg),
  [UK side](https://media.toyota.co.uk/wp-content/uploads/sites/5/2019/05/JL3_2284-1-scaled.jpg).
  [UK03](https://media.toyota.co.uk/wp-content/uploads/sites/5/2019/05/JL3_3152-1-scaled.jpg)
  checks the nose from above and across, without fitting that nose.
  The UK and Japan number-plate mounts differ. The centre grille is
  partially hidden; its unseen top edge is not a measurement.
* **RZ34 Z Performance**, US production, not NISMO. [Nissan exterior
  gallery](https://usa.nissannews.com/en-US/releases/2023-nissan-z-exterior)
  and [Nissan Performance B-roll](https://global.nissannews.com/en/videos/video-f34959dc65fa6147308490ca5713a972).
  Z10, Z39, Z108 are seconds into the latter. Z16, Z17 and Z19 are studio
  side, close-up and parked views. [Z12](https://wieck-nissanao-production.s3.amazonaws.com/photos/3c28a185b870e521e219678bd64720433a06f397/preview-928x522.jpg)
  uses wheels, glazing and non-fascia points for camera registration, not
  lamp or bumper points. See [view register](road-coupe-measurements/rz34-views.csv).
* **S650 Mustang**, 2024 GT 6MT Fastback. [Car and Driver GT Premium
  walkaround](https://s3.us-east-1.amazonaws.com/prod-pipeline-mediaos-hearst-io/videos_collection/1b5c5aca-4ebb-4d22-9238-83d1a9bc16a1/Videos/15279154-d7cf-48ee-84bc-e7736d240c79_003.mp4):
  M1, M11 and M43 are the 1, 11 and 43 second frames. [Owner's 2024 GT
  stills](https://bringatrailer.com/listing/2024-ford-mustang-50/) provide
  the longer-lens profile and oblique. Reserve the M06 fascia: distinguish
  the inboard black garnish from the optical cover.

In the vehicle frame X is forward of the axle midpoint, W is absolute Y
from the centre, Z is up from the road, all in centimetres. A symmetric
pinhole bundle combines wheelbase and hub/tyre priors, non-fascia anchors
and paired left/right landmarks. Uncertain silhouettes and partly
occluded marks receive larger pixel uncertainties. The lens and press
lines are faired through stations, not extruded from a trace. Depth from
these views can still be uncertain by several centimetres. Reported
decimals make the computations checkable, not a claim of that accuracy.

## What changed in space

The old front face remapped rectangular tiles, so a recognisable lamp
in one view could stop short of the wheel by 20 cm in another. The new
sheet is sampled in W and Z. Depth varies by height and side station. The
opening perimeter drives the painted shell, turned lip, recess, baffle and
cover. A separate longitudinal section closes the sheet to the existing
hood and wheel return. The corresponding change in rear overhang is
distributed behind the rear wheel; it moves the rear lamps and number
plate together without changing axle positions.

For the table below, take two corresponding marks on the **same side**:
A90 tip to upper outer corner, Z tip to tail, GT inboard top to apex.
Elevation is atan2(ΔZ,ΔW), sweep is atan2(−ΔX,ΔW); these are two different
angles, not the apparent slope in a camera image. For mesh angles use the
closest rim vertex to each calibrated 3-D mark. Values are prior → new
with the photo estimate in parentheses.

| Family | Lamp setback, cm | Elevation | Sweep |
|---|---:|---:|---:|
| A90 | 29.9 → 51.8 (51.7) | 9.4° → 11.6° (12.1°) | 28.3° → 41.1° (41.0°) |
| RZ34 | 22.2 → 47.3 (47.2) | 6.0° → 19.3° (19.2°) | 47.1° → 57.2° (57.2°) |
| S650 | 20.3 → 43.3 (43.4) | −4.0° → 3.9° (4.4°) | 37.8° → 51.0° (50.6°) |

Opening extents (ΔW × ΔZ, cm), not bounding boxes including painted trim
or the sum of both sides:

| Family / part | Prior | New | New span / nominal body width |
|---|---:|---:|---:|
| A90 lamp | 55.7 × 17.4 | 60.0 × 17.6 | 32.2% |
| A90 central grille | 47.7 × 34.7 | 48.0 × 30.9 | 25.7% |
| A90 outboard duct | 43.9 × 29.2 | 51.0 × 26.9 | 27.3% |
| A90 corner slit | 8.1 × 19.1 | 7.5 × 17.5 | 4.0% |
| Z lamp | 21.5 × 13.6 | 30.4 × 16.9 | 16.5% |
| Z grille | 103.2 × 32.1 | 100.5 × 29.4 | 54.5% |
| GT lamp | 26.8 × 11.6 | 35.8 × 10.8 | 18.7% |
| GT upper grille | 121.7 × 33.9 | 120.0 × 28.7 | 62.6% |
| GT lower grille | 99.1 × 15.1 | 108.0 × 12.6 | 56.4% |
| GT cheek opening | 33.0 × 18.8 | 29.3 × 21.6 | 15.3% |
| GT extractor | 66.2 × 4.6 | 61.5 × 5.2 | 32.1% |

The extractor's **vertical drop** is 5.2 cm; its length along X is 17.7
cm. The A90 lower duct return is body-coloured, distinct from the
recessed mesh. Straight-on fitting alone left its outer wall as much as
7.5 cm behind the oblique photo estimate. The final oblique revision used
the Japanese corner, side and UK shallow view. The extra duct check
compares the corresponding part of that descending wall only: in UK03
its p90 fell from 28.45 px in a development build to 1.74 px. This is
not the residual of the entire air opening.

## Geometry validation

The [paired audit](road-coupe-measurements/coupe-audit.csv) gives source
dimensions, projected extents, box centre error, intersection over union
(IoU), median and 90th-percentile boundary error. No alignment of an
individual part after projection. For a lens, rasterise the union of the
triangles of that side's actual clear cover. For a grille or duct, use
the closed common ring where the paint meets the throat. Partial A90
front contours use only distances from visible marks to that ring;
there is no complete target box or IoU for those. The values in this
table are raw optical cover IoU, not the housing or the paint cut.

| Family | Front, prior → new | Reserved nose angle, prior → new | Reserved edge p90, px |
|---|---:|---:|---:|
| A90 | JP03 .528 → .968 | UK03 .448 → .923 | 28.92 → 4.38 |
| RZ34 | Z39 .206 → .901 | Z12 .229 → .739 | 25.62 → 4.40 |
| S650 | M1 .575 → .862 | M06 .305 → .797 | 67.65 → 5.93 |

At the reserved angles the Z grille goes from .593 to .874 IoU; the GT
upper grille from .627 to .859, lower from .429 to .823, side aperture
from .040 to .819 and extractor from .308 to .603. The latter still has
a projected centre offset of +11.3, −6.0 px. The measured GT front
lamp extends 96 × 48 px; its projected cover is 98.9 × 56.3 px.
The narrow A90 corner slit remains particularly sensitive to occlusion:
.870 IoU from the front but only .402 on UK03. The Z12 lamp still has a
+4.3 px horizontal centre error. Body occlusion, coating, glass and
internal reflections can change how all these edges read on screen.

The side profile table uses a separate set of bonnet silhouette samples.
At each image x, intersect the projected painted triangles with the
vertical line and take the highest point. Divide the vertical error by
the fitted scale at the origin (not surface depth): the mean absolute
residual over the listed samples is about 0.45, 0.79, 1.27 cm for A90,
Z and GT respectively. These samples stop at the cowl and exclude plates.

### Data and regression checks

[Data directory](road-coupe-measurements):

* `rz34-obs` contains point picks (native, top left, pixels), Y-side sign,
  signed residuals, uncertainty and markers that were withheld from the
  solve. `rz34-pose` reports angles in degrees, distance and scale with
  origin (0, 0, 70), principal point (w/2, h/2). `rz34-tri` records solved
  stations; formal standard errors do not include lens distortion,
  spec or pose-model uncertainty. `rz34-outline` is independently traced.
* `a90-returns` and `a90-returns-audit` separate the visible diagonal
  curtain and outer descending wall from the plate and lower bevel.
  Development-09 is an intermediate unshipped fit, not the baseline.
* The standalone extraction ran the shipping mesh constructors, cabin,
  and final departure operation. At X > 140 cm the 66,272 painted front
  triangles had minimum dot product 0.735 between oriented geometric and
  averaged emitted unit normals. No collapsed normals. All 65,344 cabin
  vertex records, all three glass sections and the other six families'
  body/glass/lamp/tail buffers compared byte-for-byte with the prior
  extraction. This is a geometry check, not a pixel or frame-time test.
