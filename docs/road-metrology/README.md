# ROAD SPORT exterior metrology

This is a correction workflow, not a certification of a licensed/CAD model.
The comparison baseline is **5091b92d** Windows Shipping. Old proposed fixes
are not used as the geometry baseline. Do not make a new silhouette by
fitting to a reference whose trim, pose, ground, or focal length is unknown.

## Conventions and source gates

- Use the cited official millimetre specifications for overall length, body
  width **without mirrors**, height (note antennas, trim and ride setting)
  and axle spacing. They constrain the buck, not each lamp's depth.
- CSV points are on the original, **unwarped** frame, in pixels from top left.
  The image-left points of an axial view are the vehicle's left as seen in
  the photograph, not its steering side. The first component, before a
  period, is a feature family; homologous ordered vertices are compared
  only when there is an observable correspondence. `sigma_px` describes
  marking precision, not camera or manufacturing uncertainty.
- Front: level from a visible left/right homologous pair if possible;
  normalize both axes by apparent body width and use visible ground.
  Occluded tire contact triggers a named body-line datum (not ground).
  Align neither individual grille edge nor lamp to calibrate their own
  position. Side: use the projected line between wheel hubs and their
  separation; use a visible ground mark. Preserve a single uniform
  scale and roll rotation. Side photos remain approximate; official
  profiles, where available, provide independent projected outlines.
- Oblique: reserve the selected view/clip frame as an independent holdout.
  Sim native capture must have comparable orientation and the same visible
  homologous parts; otherwise report the view as a manual holdout and do
  not turn residuals into millimetres.
- A physical depth requires independently calibrated views that see the
  same point with useful angle separation or an OEM drawing that defines
  it. An occluded reducer, local duct throat, opaque underside or true
  surface normal cannot be measured from one exterior photo. Leave it
  unknown, preserve existing acceptable geometry, and identify the
  evidence required for further changes. Apparent slopes are 2D angles.

## Procedure

1. Preserve source URL, model/trim, frame time, image size, angle limitations
   and raw pixel annotations, without distributing the source image.
   Build the same landmark inventory for the published app. Report any
   unpaired or occluded landmarks rather than substituting another part.
2. Register by the stable body/axle anchors, export before/after residuals and
   compare contour angle at meaningful edges. When a printed angle is an
   apparent projection, retain that label. For perspective fitting, use
   physical camera eye/focal length, or report that the order of magnitudes
   could not be verified. Do not stretch the screenshot.
3. Reconstruct from a sampled boundary and a monotone swept surface, with
   true apertures and shared seals/return curves. Use bilateral geometry
   where the actual road-going car is symmetric, not perspective asymmetry.
   Validate mesh winding, gaps, build bounds and continuity at wheel
   clearance and bonded glass. Preserve wheel/suspension/driver/interior
   transforms and Rust race behavior.
4. Measure the result from the same virtual camera and examine a separate
   side/oblique view. Qualify the exact Windows Shipping executable and
   record whether residuals still exceed confidence in the observations.

`tools/road_metrology.py` consumes `catalog.json` and raw landmark CSVs.

    py tools/road_metrology.py docs/road-metrology/catalog.json docs/road-metrology/real.csv docs/road-metrology/baseline.csv --out before.json

The report stores component-wise residuals in **percent of the registered
image scale** with scan count and source ID, never silently converting
perspective error to a physical tolerance. Practical depth constraints from
cross-sectional reconstruction are recorded separately from these metrics.
