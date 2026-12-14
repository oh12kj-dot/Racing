# ROAD SPORT: production-coupe model audit

Scope: the three existing original meshes. The baseline was the native
Windows five-model build, ae15bafc. This pass does not change race physics,
wheel placement, audio, weather, or the shared scene/material configuration.
The manufacturer photographs are observation-only.

## Reference set and method

- Toyota GR Supra A90 3.0 with automatic transmission. Toyota's
  [exterior gallery](https://media.toyota.co.uk/vehicles/gr-supra/) and
  [US 3.0 archive](https://pressroom.toyota.com/album/2022-toyota-gr-supra/);
  US-market left-hand drive 8AT cabin as photographed in
  [this example](https://www.platinumautohaus.com/imagetag/14896/20/l/Used-2022-Toyota-GR-Supra-30-Premium.jpg).
  Do not transfer UK RHD/manual handbrake/gear selector or A91-CF add-ons
  to this car.
- Nissan Z RZ34 Performance, earlier single-opening grille, 6MT.
  [Nissan 2023 press kit](https://usa.nissannews.com/en-US/releases/2023-nissan-z-press-kit);
  Nissan [front](https://global.nissannews.com/en/releases/release-7649279cca9d786cbd5af90672202d0e/photos/10)
  and [rear](https://global.nissannews.com/en/releases/release-7649279cca9d786cbd5af90672202d0e/photos/16)
  plus [Performance dash photograph](https://www.hdcarwallpapers.com/download/2023_nissan_z_performance_interior_5k-2560x1440.jpg).
  Exterior photos include the yellow limited edition; its bronze wheels and
  the later 2027 tan cabin are not appropriate to regular 2023 Performance.
- Ford Mustang GT S650, 2024, fastback, 6MT. Ford
  [MY2024 design rationale and GT features](https://media.ford.com/content/dam/fordmedia/fmea/South-Africa/2024/10/04NOV24FordMustangGTRedefinesDrivingFreedom.pdf)
  is paired with 6MT [road-test photography](https://www.motortrend.com/uploads/2023/08/003-2024-Mustang-GT-6MT-front-three-quarters-in-action.jpg)
  and [GT Premium interior and rear](https://www.caranddriver.com/photos/g44892165/2024-ford-mustang-gt-test-gallery/).
  The photos with the raised Performance Pack wing are used for the fascia,
  not taken as proof that the same wing is fitted to the base GT.

Matched front and rear oblique orientation, near-profile camera and
driver-centred cabin views against native inspection shots. The exterior
shots are not calibrated photogrammetry: light direction, finish, trim
options, tire load, focal length and photographer height differ. The
dashboard comparisons use only features common across view/orientation.
A scripted CPU rasterizer was used for the correction passes; it draws the
triangles, but not Unreal materials or suspension motion.

## Differences found and correction order

| Area | Baseline difference identified | Change / remains |
|---|---|---|
| Supra body | Front overhang too long, tail too short, straight slab at fenders, upper shoulder recess stopped short of actual sweep, quarter window too small | Set body overhangs against the spec, smoothed waist and strengthened rear quarter sweep, widened quarter window. The low grille bevels, deck/bumper transitions, tail signature and panel seam paths remain visibly simplified. |
| Supra cabin | Screen too square; no full-width control shelf, bulbous seats and cupholders side by side; console resembles generic manual in side views | Widescreen, long fascia, front-to-back wells and 8AT selector retained, revised seat forms. Fine upholstery, switch symbols, powered mirror motion and device UI remain approximate. |
| Z body | Deck high compared with front fenders, rear reads as one extruded vertical face, large round side highlights, wrong stock wheel tint and spoke count | Lower rear shoulder, layered rolled corner and shallow hatch lip; gray nine-spoke forged-wheel interpretation. Exact lamp lens sections and styling creases remain approximations. |
| Z cabin | Later-generation tan cabin, generic raised gage strip/air vents, spherical restraints | Period blue trim, distinct bolsters, revised tall triple pod / wide twin vents / centre stack layout. Meter bezel remains generic; actual Normal/Enhanced/Sport graphs, all seat power controls and real stitching are not modeled. |
| Mustang body | Convex broad rear instead of recessed concave panel, small oval grille and blank strips masquerading as hood vent; side skirt/fender does not have 2024 crisp sections | Shallow concave tail panel, corrected low broad fascia and tapered corners, actual hood opening with recessed louvers. Lower bumper brake ducts, extension surfaces, fine panel gaps, logo and optional wing remain simplified/not represented. |
| Mustang cabin | Tablet too short, vents too low and cramped, no rear bench, circular headrests and generic front seats | Broadened display surround and vents, added 2+2 rear seat geometry, redesigned front seat covers. Sync software and final textures are not reproduced. |
| Shared wheels, tires and occupants | Shoulder-to-arch at full compression unverified; identical displaced tire curves and buck-like driver shapes | Wheel openings reserve extra travel locally while retaining the original fore/aft endpoints. Three rim families use different spoke geometry. Steering follows recording; driver body/seatbelt visual fit, gear-shift gestures, cover glass and light transmission still need further calibrated work. |

## Reproducibility / limitations

Overhang and maximum roof measurements use the standstill generated mesh.
Tire sweep samples projected *body vertices* against a full-radius cylinder
using nominal profiles from the local car specification, at front steering
0/±10/±20 degrees and nominal/backoff/bump travel. This is conservative
about tyre shoulder bevel but is not a continuous intersection proof
against the triangles or native suspension animation. Under high loads the
app still needs a replay check at the actual wheel transforms.
No manufacturer CAD, measured section curves, scan or factory material
maps were available. This is a comparison-guided correction, not a
validated photoreal replica.
