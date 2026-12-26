# R35 Premium measured reconstruction: first vehicle milestone

Inputs are the exact red 2024 Canadian Premium shown in the [public
studio gallery](https://bringatrailer.com/listing/2024-nissan-gt-r-25/),
with the same-generation [US Nissan specification](https://usa.nissannews.com/en-US/releases/2024-nissan-gt-r-press-kit)
used for axle and body dimensions. A different market plate and cosmetic
trim is not a dimension. The photographed car and separate test frames
are recorded in `catalog.json`; a photo is not redistributed here.

The aperture near the outer hood is not on a vertical bumper tile. Its
estimated apex is around X=149.9, |Y|=83.2, Z=82.8 cm and the lower inboard
point is around X=211, |Y|=59.9, Z=58.9 cm. X runs forward from the axle
midpoint. Coordinates are joint multi-angle estimates, not millimetre
CAD or measured local inner depths. The `calibrated-views/R35_held_tri.csv` fit (formerly also stored as `r35-points-cm.csv`) does not
include front-detail marks from the high three-quarter test photo.
Fit origin is the axle midpoint, with the camera looking at z=70 cm;
`calibrated-views/R35_held_pose.csv` (formerly also `r35-cameras.csv`) stores effective scale at that point; observations are in `calibrated-views/R35_held_obs.csv`. Observations
share the same points across views. The test camera was solved only
from the withheld frame's stable chassis anchors.

The new strip traverses the bumper face, a continuous rounded return,
and deck; the wheel side and base maintain their fitted junctions. One
smooth correction field fits the broad shell, with a mirrored material
die, tangent limiting at the opening, and no local dent picked from
reflected light. The actual left frontal lamp tracing supplies the
opening shape; both sides use the same shape, not two perspective
variants. The same strip carries the two grilles, running light pockets,
main lamp openings, hood shut, and actual recessed hood extractors.
The optic carriers and screen polygons use the same opening coordinates
with clearance; the honeycomb is clipped to the measured grille seam.
Clear covers and metal returns are mesh geometry, not a decal.

| Left main-lamp contour, model projection | Published 5091b92d | Rebuild | Measurement |
|---|---:|---:|---|
| Frontal width / body width | 13.98% | 13.24% | 13.29% |
| Frontal height / body width | 12.87% | 17.29% | 17.39% |
| Frontal silhouette IoU | 0.186 | 0.982 | Fit angle |
| High front quarter silhouette IoU | 0.177 | 0.723 | Held-out angle |

IoU is intersection area divided by union area, computed from the
combined empty aperture polygons against the hand-traced lens boundary,
without a separate per-part translate, stretch or camera refit.
This is a geometry projection metric, independent of daylight exposure
and not a statement of game image photorealism. GPU captures at the
same before/after frontal and three-quarter camera and the physical
side/rear/cabin check serve as a separate appearance gate.

Published parts remain untouched outside this R35 model; wheel fit,
windscreen, in-car geometry, tire contact, brakes and Rust simulation
use the existing definitions. Validate all remaining documented
differences and eight models separately; this is not a nine-car
completion report.

### Reserved depth check

The second 3D fit uses the alternate studio quarter and side images.
The high quarter (r35co2) remains excluded. Its projected optical
cover IoU improves from .714 to .806; the strictly frontal cover
stays .923 to .924. The other side comparison improves from .530 to
.760. These are separate cover-mask checks, not the empty-aperture
figures in the preceding table.

A test of the full depth adaptation folded a single discrete
recess triangle despite a positive underlying field Jacobian. A
conservative uniform gain is used instead and preserves geometric
winding and triangle area across the fitted fascia, cover and optics.
The field shifts all the front mesh pieces along the same calibrated
frontal rays and fades outside the fascia and near the tyre. No
wheel, interior, other body family, or simulation is changed.
