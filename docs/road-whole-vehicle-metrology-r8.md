# R8 starting from the whole vehicle, not the previous trim candidate

Baseline code is the installed `307764ad`. The previous experimental
R7 source (`c96b36c1`) is a frozen negative visual control, not a merger
parent. All listed body names and year/trim remain fixed. Working files
in [road-metrology/r8](road-metrology/r8) contain hand-picked projected
landmarks, current-geometry screenshot readings, and fit residuals.
Nothing in this worksheet or candidate is a released modification.

## Camera/shape separation

1. Pick the near front/rear hub, four extrema at each visible rim, and
   tyre-ground witness independently in each working photo. Anchor to
   factory wheelbase, track/tyre/rim sizes. Fit a pinhole camera with
   constrained principal point, roll, loaded radius and slight front
   steer. A near-profile camera cannot fully separate focal length from
   distance, and ten 2-D rim points do not make hidden body depth known.
2. Solve another distinct front/rear quarter in each trim/edition as a
   check. Axial front images also follow an independent outline analysis
   aligned by painted shell width and tyre-ground level. No headlamp,
   glass or intake point sets camera scale; these are targets, not
   reference anchors. We did not pretend the older game shots are the
   solved source pose. New QA must put the synthetic camera at that pose.
3. Raw side 2-D signed differences use a two-hub rigid similarity (one
   rotation and uniform scale; no shape warp), expressed in working pixel
   coordinates plus percentages of source painted-body width and
   roof-to-ground. Screen x grows toward the rear for the side views.
   It is not a claim to move each model part by the photographed pixel
   difference in centimetres. Right/left parts are not conflated.
4. FFI replay on the same recorded seed 1812594824 at frames 0, 60 and
   1030 reproduces the renderer's published shell-to-physics shift from
   mass distribution, wheelbase and CG height. All four true wheel X
   stations coincide with their configured axle midpoint ± half the
   wheelbase. A chassis global translation is not a fix for the warped
   appearance. Vertical tyre travel/orientation is not zero and is
   recorded separately, not judged relative to pixel shadows.

| Exact trim | Primary / held-out photo | Rim reprojection RMS (px) | Signed side snapshot, notable remaining shape difference |
|---|---|---:|---|
| 2025 Corvette C8 ZR1 ZTK Coupe | [same car near-side](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_334_v202508201245084-17076.jpg) / [same-car rear 3Q](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_334_v2025082012450842-17054.jpg) | 1.39 / 3.65 | Rear lamp tip +58 px aft, front splitter +42 px aft; side door/roof coordinate differences are not cured by an induction-hole edit. |
| 2024 Camaro ZL1 1LE 6MT | [same manual VIN front, side and cabin](https://carsandbids.com/auctions/3RD5OjOR/2024-chevrolet-camaro-zl1-coupe) / same-car outward 3Q | 1.60 / 3.04 | Outer lamp edge -80 px forward and nose sheet -72 px forward; roof plateau ends -69 px forward. The extremely thick band above the headlamps moulds the face poorly before changing lenses. |
| 2019 Aston Martin DB11 AMR | [same car #2 side](https://www.astonmartinofgreenwich.com/imagetag/6141/2/l/Used-2019-Aston-Martin-DB11-AMR.jpg) / [same car #4 rear 3Q](https://www.astonmartinofgreenwich.com/imagetag/6141/4/l/Used-2019-Aston-Martin-DB11-AMR.jpg) | 4.07 / 4.54 | Side glass lower tail +73 px aft and +31 px down; a broad dark slab instead of a distinct structural pillar/quarter panel. Bumper and lamps lower shape differ too. |
| 2022 Maserati MC20 Coupe | [closed side of the current coupe, right car only](https://www.maserati.com/content/dam/maserati/international/Models/mc20/exterior/01-desktop.jpg) / [OEM launch front 3Q](https://maserati.scene7.com/is/image/maserati/maserati/international/Models/my23/mc20/hero/mc20_hero_desktop.jpg?wid=1500&fit=constrain) | 1.17 / 3.13 | High, flat roof shoulder extends +65 px aft, lamp rear tip +30 px aft / +19 px down. Source B-pillar, rear cap and fender follow different surfaces. The open-door brochure cannot corroborate closed glass shape. |

Rims remain the projection constraints, not consumer-visible likeness
scores. The ground landmark check has up to 16.3 px remaining error,
partly shadows and ambiguous surface; all camera solutions are marked
directional only. Vehicle ride, lens distortion, product-photo crop,
and occlusion influence any inferred absolute measurement. The datasets
label local source and native landmarks, not a physically known 3-D
CAD part model. Source images are linked, not included or copied into
paint/textures. Raw papers' and photographs' redistribution terms have
not been established.

## Cabin controls: comparison quality gate

The first-round showroom photographs are generally from outside a door;
the older native images for ZR1, Camaro and DB11 often clip the wheel or
passenger seat. This is insufficient to claim a cockpit geometry match.
[The cabin visibility matrix](road-metrology/r8/interior_landmarks_visibility.csv)
records actual screen/wheel/seat/console boundaries by eye and explicitly
marks cropped game features as unregistered. The measured published
10.25-inch MC20 LCD anchors an actual physical size, not the placement
of every surrounding knob seen in its projection. No fabricated
rear-seat depth, hardware angle, spoke thickness or screen pitch is
inferred solely from a nonmatching image. The follow-up requires seated
and independent oblique native witness and a matched capture that shows
both cabin depth and source controls before closing the broader issue.

## First physical rerack: MC20 whole canopy and rear quarter

R8 does not touch lamps, calipers, scoop trims or the R7 gauge while
verifying the whole MC20 greenhouse. All transverse and longitudinal roof
sections now narrow into the actual rear deck instead of exposing a broad,
high plateau. The 122.4 cm peak remains; its station moves 30 cm forward
(from X −53 to X −23 cm). The height of the rear shoulder at X −102
changes from 117.9 to 105.5 cm; the shared half-rail widths there reduce
from 57.3 to 53.2 cm. Their physical controls are authored from more than
one silhouette projection rather than claiming hidden factory section
coordinates. Both factory-height envelope and front/rear deck-to-glass
anchor coordinates are unchanged. There is no extra mesh overlay.

A Python emulation of the `FSkin` upper branch projected dense profile
samples through the fixed, independently solved cameras; it is an
analytical directional gate, not an Unreal native pixel capture. Primary
closed-side roof silhouette RMS 17.50→14.59 px; last five points
24.23→20.20 px. Independent alternate OEM 3Q roof silhouette RMS
15.70→13.64 px and aft five 23.11→19.14 px. Neither result supports a
claim of full likeness. Some more aggressive longitudinal shifts reduced
one view but worsened the alternate view; they were rejected. The
source near-profile campaign may include practical crop/shape-lens
ambiguity (one image cannot fix depth); the native gate must re-check.
A sampled sweep of the actual `ShellHelmet` ring dimensions including
motion limits, ±17° yaw, and extra shell/trim margin leaves 2.70 cm
at the revised modeled roof (old 3.19 cm). This is not a runtime head
mesh guarantee; uncut cabin and active-motion native frames are pending.

## Second physical rerack: 2024 Camaro ZL1 1LE glasshouse

Keep the ZR1 branch of the shared GM shell exact. Reshape the Camaro
upper buck as one assembly: rear-glass deck bond moves from −157.0 to
−169.7 cm local X, roof rail terminates 3.0 cm farther aft, plateau peak
datum lowers 1.49 cm, and its half-width reduces 1.50 cm. The crown in
the center of the curved sheet lifts to roughly 132.13 cm with the
existing 0.78 cm local crown; the brochure configuration is 131.8 cm.
Pillar, glued glass and side glass share these changed controls.

Side-profile analytical RMS **6.20→4.45 px** on the **same 12** outline
points that were covered by both surfaces; the revision also covers an
aft point the old mesh did not reach. The independent same-VIN front-3Q
outline moves **11.22→9.71 px RMS**, but two far aft picks worsen (e.g.
−5.73→−8.29 px vertical), so the rear-quarter holdout is a known residual
rather than a perfect match. A candidate with the smallest profile-only
error widened the holdout discrepancy and was not taken. Roof clearance
from the full posed helmet with extra shell tolerance is about 5.01 cm
in the analytic check. Native silhouette, bond seam and cabin images
remain required; the fascia profile and interior layers are not fixed
by this patch.

## Third structural rerack: ZR1 upper nose/fender split

Two distinct same-VIN ZTK fore-quarter views added to the initial camera
set: [higher fore 3Q](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_334_v2025082012450811-17022.jpg)
and [lower 3Q / removable roof off](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_IMG_3317-35429.jpeg).
Use the latter for nose hardware only, not canopy. Near-rim reprojection
RMS 3.00 / 1.83 px. The final untilted camera test is independent using
[the same car straight ahead](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_IMG_3411-07144.jpeg).

Do not translate the entire vehicle or shorten its wheelbase. The old
fender lamp piece lived outside a rectangular fixed boundary (abs U
roughly .565); the hero car's sharp inner tip physically crosses that
line and drops toward the bumper. Replace the outer split with a formed
stationed contour and traced unbroken pressed deck, sharing each new
edge between paint, seal, bowl and optically recessed pane. The outer
elbow stays high toward the wheel; a separate broad deeper saddle sits
in front of its swept envelope. Retain the separate factory central
extractor with its original physical opening topology and simplify away
the old unreachable rectangular lamp branch.

Two-ray measured approximations and nearest ring errors before→after:

| Lamp landmark | Photo estimate X / Y / Z cm | Rays' closest miss | Modeled ring-to-estimate error |
|---|---|---:|---:|
| Pointed front / inboard tip | +201.44 / −28.29 / 56.69 | 3.70 cm | 29.50→0.66 cm |
| Outer / rear elbow | +149.38 / −87.34 / 78.05 | 7.27 cm | 27.11→3.04 cm |
| Low-side rim control | +179.83 / −76.90 / 63.61 | 7.36 cm | 14.08→4.52 cm |

Errors smaller than the ray misses are not claims of sub-centimeter
factory accuracy. The figures show evidence for the direction and size
of the old geometric error. Other marks, notably the cowl, did not agree
well enough and do not control this surface. Static harmonic ordering
preserves a minimum normalized lateral separation 0.0607 between the
fixed centre extractor reservation and headlamp, and leaves the wheel
arch outer boundary untouched; still inspect front/3Q actual lighting,
full same-phase lens/hood junction and spinning/steered wheels in native
before any promotion. No native or installed release validation yet.

DB11 follow-up: direct same-VIN camera projection of its actual rear
quarter pane tip (X −120, U .965) is about x779/y313 vs reference x775/y303.
The much larger stock screenshot side-pick difference +73 px is not an
appropriate physical relocation. The paired front/rear photo canopy
projections disagree in which direction the aft height should move;
do not force a cosmetic q-window move instead of calibrating real
surround/quarter panel and matching native views.
