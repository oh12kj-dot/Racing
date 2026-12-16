# ROAD front geometry • 5 cars / 26 cameras

These are independently digitized visual constraints, not OEM CAD, a laser scan, a game-quality percentage or a release report. The nominal body dimensions in dimensions.csv are scale references, not constraints forcing the skin to match. No reference photos or game binaries are included. Photographers' lens, crop, suspension attitude, steering, registration, fitted plate and market trim differ. Body-panel glare does **not** determine a physical recess.

## Use

Run "python check_numbers.py" from this folder (Python 3.10+, standard library) to reproject all 1,039 sparse image-point observations against 202 geometric targets. The checker independently implements the native camera mapping, including principal offsets and reflection, then checks against the exported calibration records. Numerical agreement to <0.002 px tests export consistency only, not photogrammetric accuracy. There are 3,155 manually digitized rows including the registered observations, outline samples, engineering-drawing marks and prior build screenshot notes, not 3,155 independent 3D points.

- dimensions.csv: manufacturer sources, dimensions in millimetres, nominal normalization reference Y.
- sources_share.csv + s650r_sources_share.csv: attributable image/video URLs, basename, dimensions, local SHA-256 of the asset used, market/variant, limitations. Video entries are decoded PNG frames; hash is the PNG, not the MP4. Official drawings are cropped at the scale indicated, not photographs. Local 5091b92d screenshot landmarks are historical checks only, not imported into the survey.
- landmarks.csv + s650r_landmarks.csv: unaltered native frame coordinates in px. Suffixes are in image space; "registered." rows are cross-view observations. The registered tables discriminate between the outer contour, lit guide, and black garnish, which must not be conflated. Apparent paired body width excludes mirrors; tire contact in shadow is weak evidence. Do not convert image pixels to centimetres by dividing by body width: overhangs and setback are large.
- cameras.csv + s650r_cameras.csv: one row per camera, in native/unswapped pixel coordinates. Probe a single point via "check_numbers.project((X,Y,Z),camera_row)". X is forward from the axle midpoint, Y lateral, Z height above road in cm. Positive Y appears on image right in a zero-yaw frontal camera. Reference origin (0,0,70). f=D*S. Angles in degrees. Missing optical principal on R35 indicates the simpler translated-frustum formulation. Camera poses are effective fits, not EXIF measurements.
- TAG_held_tri.csv, TAG_held_obs.csv, TAG_held_pose.csv: solver coordinate precision for finite differences and reproducibility. Where solve_mirror=1, these raw solver tables use a horizontally reflected image: u_native=W-1-u_solver and Y_native=-Y_solver. Use cameras.csv and registered landmarks to avoid manual reflection. Stations and angles tables round the displayed 3D digits.
- stations.csv: 3D constraints from the solution excluding each reserved view's nose labels. Symmetric span is twice a named station's absolute Y, NOT necessarily the maximal part width. The offsets and inclinations refer to endpoints, not surface normals. Sparse constraints do not determine hidden curvature.
- angles.csv: chord (from→to) directions in three planes. angle_YZ = atan2(dZ,abs(dY)), plan_retreat = atan2(-dX,abs(dY)), pitch_XZ = atan2(dZ,abs(dX)), degrees. Example: a positive front tilt and a positive plan retreat mean the second endpoint projects higher in true front and is further back into the fender. Box fields show sensitivity to endpoint uncertainty; blanks mean the uncertainty box makes direction insufficiently constrained.
- 4s_ortho.csv: additional R8 shape anchors based on the 2018 facelift OEM dimension drawing. Orthographic panels independently normalized. Profile shape ambiguity (especially leading lip) exceeds the precision of printed digits.
- TAG_validated.csv: all-view sensitivity analysis only. Main target coordinates intentionally come from the held-nose solution. Uncertainty is a heuristic: the maximum of 1.8× local least-squares standard error, range of ten seeded perturbations about the full fit, omitted-view drift and a 1.8cm floor. The values are not statistical confidence intervals. Do not use the all-view geometry to claim a blind holdout.
- checks.csv: image-space reprojection on **reserved fascia stations**. Same photo's non-fascia points (wheels, roof, handles, other identifying body points) do set the test camera. Not a fully unseen photograph or a game-vs-photo score. Each entry is the maximum Euclidean residual per named point if it occurs twice, then percentiles across names. No part-wise recentering or post-scale.

## Reference coverage and limitations

|Key|Vehicle|Reserved view|Held labels|Median / p90 image error|
|---|---|---|---:|---:|
|R35|Canadian MY24 Nissan GT-R Premium|r35co2, 2048 px|24|3.46 / 9.76 px|
|a90|Toyota GR Supra 3.0 RZ (JP), UK 3.0 Pro check|a90co2, 2560 px|19|7.55 / 12.82 px|
|p982|Porsche 718 Cayman GTS 4.0|p982co2, 2600 px|21|8.90 / 18.79 px|
|4s|Audi R8 V10 performance quattro Coupé|4sco2, 2880 px|24|7.76 / 17.05 px|
|s650r|2024 Mustang GT Premium 6MT|M06, 1920 px|33|6.59 / 15.96 px|

- R35: Canadian road-car listing (https://bringatrailer.com/listing/2024-nissan-gt-r-25/); US Premium MY24 inch specifications converted, Japanese MY24 external dimensions corroborate metric reference. Do not import T-spec styling, wheels or track width.
- A90: central grille obstructed by plates. UK cited width is 11 mm below Japanese nominal; the held UK camera constrains common fascia, not local plate carrier or lip specification.
- 982: side-marker finish differs in Australian and silver press cars. Upper duct's visible dark boundary is recessed behind the stepped front lip; preserve these two surfaces. Side lower slot is occluded.
- 4S: head-on Vegas Yellow image taken close, with doors open. Doors, mirrors and their shadows are not width references. Official orthographic drawing and three closed-body OEM images constrain scale. Upper black insert ≠ optic cover.
- S650: listing https://bringatrailer.com/listing/2024-ford-mustang-50/ . Ford DE GT Fastback dimensions, US GT Fastback roof height (1397 mm). Some older Ford media links may redirect; both indexed official technical specification URLs are preserved in dimensions.csv. The 6 s camera is an independent timestamp from the same walkaround, not a different car. Video distortion and rolling-shutter correction are not modelled.

Coordinate data are approximate. For implementation, use each model's own shoulder sweep, enclosure dimensions and crease geometry. Audit the actual mesh again at the registered views; separate raw edge overlap from rendered optical material, lighting and visibility.
