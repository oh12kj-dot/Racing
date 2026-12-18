# Camaro ZL1 1LE formed front fascia: R8 follow-on

This candidate is isolated from the exact grouped R8 native comparison.
It changes the 2024 Camaro ZL1 **1LE 6MT** front surfaces only. It does
not bring in earlier unapproved R7 artwork. No physics, vehicle producer,
track content, cabin, overall width/height datum, axle centers, ZR1 or
other models are changed. It has not been rendered or compiled in UE.

## Actual sources/scale

- [Exact 2024 1LE manual gallery, VIN 1G1FJ1R69R0118333](https://carsandbids.com/auctions/3RD5OjOR/2024-chevrolet-camaro-zl1-coupe).
  The [straight front picture](https://media.carsandbids.com/cdn-cgi/image/width=2080,quality=70/d9b636c2ec84ddc3bc7f2eb32861b39bdd5f9683/photos/exterior/rMpOn85o-AfH1wDC/edit/a-ua-.jpg?t=177672268042)
  provides vertical grilles and mouth order; use the
  [driver-side front quarter](https://media.carsandbids.com/cdn-cgi/image/width=2080,quality=70/d9b636c2ec84ddc3bc7f2eb32861b39bdd5f9683/photos/exterior/rMpOn85o-yrgIN6m/edit/JFhPE.jpg?t=177672102648)
  for fore/aft retreat. The [passenger side](https://media.carsandbids.com/cdn-cgi/image/width=2080,quality=70/d9b636c2ec84ddc3bc7f2eb32861b39bdd5f9683/photos/exterior/rMpOn85o-TkNqRQd/edit/SaxwQ.jpg?t=177672270829)
  was **not** used to tune the contours; it is an independent, foreshortened
  holdout (mirrored solely for near-side projection).
- [Chevrolet's 2024 ZL1 media sheet](https://media.gm.com/content/dam/Media/images/US/Vehicles/Chevrolet/Cars/Camaro_ZL1/2024/2024-Chevrolet-Camaro-ZL1-110123.pdf)
  identifies the factory 1LE configuration, manual, and 390 mm front
  rotors. The repository's matching 2811 mm axle-center datum, wheel
  track and 19-inch rims anchor the existing near-rim photo solution:
  3.04 px front quarter / 1.60 px opposite side reprojection RMS. The
  axial image (800×533 working frame) uses a width-anchored approximate
  pinhole, **not** wheel-camera calibration. Neither source proves
  hidden fascia depth or a scan-accurate 3-D part. Projected bounding
  errors are nominal to the pictured camera and not Unreal pixels.

## What the old shape obscured

The reference's upper edge reads as one lower arched brow with a narrow
painted bonnet rail and two lenses tapering behind it. In the front
quarter the visible x bounds of the near lamp were **121–217 px** and
the corner inlet **114–206 px**; the round stock end sheet put them at
**70–124 px** and **81–123 px** (directional rim-camera projection).
Increasing decals, texture contrast or cutting a wider planar hole
does not move those footprints back around the wheel.

The revised front is a C1 ramped section draw, with the flare and all
opening boundaries evaluated through the **same** press surface. The
36.4/26.5 cm coefficients are maximum upper and lower forming terms,
not a uniform translation and not OEM panel dimensions. The front
face keeps its full central length, and the draw is exactly zero
through the 177.35 cm leading wheel-arch station. A physically
pressed bridge near V=.734 separates the lower mouth from the upper
mail slot. The eye is no longer a compact rounded rectangle; the
outside lower corner folds toward the centre. Paint, aperture rim,
returns, lenses, and projectors use the same analytic coordinates.

| Revised near-side part | Authored local XYZ bounding box, cm | Projection limitation |
|---|---|---|
| Headlamp opening | X 189.0–222.9; Y −89.0…−52.0; Z 64.7–78.3 | Ref frontal eyebrow is flatter; coating/internal optical facets still differ. |
| Upper mail slot | X 224.4–239.9; Y −49.2…49.2; Z 69.1–79.7 | Metric ranges are generated from the authoring surface, not direct depths from the photo. |
| Main cooling mouth | X 221.2–240.7; Y −57.5…57.5; Z 24.3–61.7 | Frontal opening remains about 20 px too narrow in total, despite a closer vertical placement. |
| Outer cooler aperture | X 197.1–218.5; Y −86.8…−60.7; Z 27.8–51.9 | Most of the near-side retreat is visible in 3Q, not in the axial image. |
| Carbon dive-plane root | X 188.7–195.0; Z 26.2–29.3 along the formed flank | A shaped continuation along the actual attachment surface replaces old fixed coordinates. |

The bonnet's front satin/paint transition terminates at the shared
219.8 cm parametric row, 19.4 cm before the nominal front station (not
19.4 cm from the surface edge). The cap and dark hood retain exactly
matching columns along that seam. Both dive-plane roots are fitted to
the on-model side at their two chord stations; the body behind them is
not a detached cover. The visible stylized paint/reflection and
factory upper grille texture are not fully solved by this change.

## Reproduction and held-out gate

Run `python tools/audit_camaro_zl1_fascia.py`. It samples 1,440 points
per periodic rim, mirrors the physical symmetric construction and
reports four-edge RMS in the fixed analytic camera, compared to
hand-picked target envelopes. For the same axial/front-quarter
marking convention (left/right bounds, top/bottom bounds):

| Feature | Axial working RMS old → new | Front-quarter working RMS old → new |
|---|---:|---:|
| Headlamp | 11.65 → 9.95 px | 53.94 → 9.88 px |
| Upper grille | 7.10 → 6.58 px | center only, too foreshortened to use |
| Main mouth | 6.82 → 7.00 px | outer corner/control only |
| Corner inlet | 17.50 → 15.24 px | 45.00 → 10.00 px |

The independent opposite-side photo's foreshortened eye is about
x39–62 px; fixed rim-camera projection moves from x−8.4…11.4 to
x29.5…48.7. It improves direction, still undershoots both endpoints,
and is not a same-angle native result. Keep all three views for actual
captures. Discard the candidate if lens/fender highlights expose a new
fold or bracket float through the rolling shutter rather than relying
on these small box ratios.

Static tests: min tile margin .01498 normalized; front Jacobian stays
positive (min 1357.45 for the sampled interior); longitudinal derivative
min .0752 outside extremal roll; existing arch witness points reproduce
exactly; the lens bowl's foremost arch-relative X reserve is 8.43 cm
after its 3.2 cm recess. Actual rotating/steered tire clearance, glass
materials, cone curvature at source camera distances, and the hood
split in native drawing remain unverified. No third-party mesh or image
asset is in this candidate.

