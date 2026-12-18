# MC20 lower sill and quarter-air openings: R4 follow-up

Target: 2022 Maserati MC20 coupe, not the Cielo / GT2 / MCPURA. This isolated
branch follows the accepted R4 models; it is not included in the frozen
Shipping build.

## Physical meaning from the manufacturer

[Maserati technical release](https://www.media.stellantis.com/uk-en/maserati/press/maserati-mc20)
describes a continuous aerodynamics channel behind the front wheel and
distinct aft air ducts in the sills, not a single oval sticking into the
door. The paint above this technical lower region remains a smooth continuous
sheet. The quarter opening also has a slim division and visible fine/coarse
screens in Maserati's [quarter detail](https://maserati.scene7.com/is/image/maserati/maserati/international/Models/mc20/introduction/04-desktop.jpg?wid=1500&fit=constrain).

The fit uses the factory [closed axial side rendering](https://maserati.scene7.com/is/image/maserati/maserati/international/Models/mc20/exterior/01-desktop.jpg?wid=1500&fit=constrain)
and two independent views: [hero front three-quarter](https://maserati.scene7.com/is/image/maserati/maserati/international/Models/my23/mc20/hero/mc20_hero_desktop.jpg?wid=1500&fit=constrain)
and [brochure](https://www.maserati.com/content/dam/maserati/international/catalogues/it/Maserati_MC20_Digital_Flyer_IT.pdf)
p. 3 physical side opening with butterfly door open. Do not register the
oblique or open-door frames as if they were true 2-D ordinates.

## Measured projected points

Reference canvas: OEM closed axial image 1500 × 844, cropped at
(x=770..1450, y=327..520) and uniformly doubled. Formula to return a landmark
to the source image: x=770+u/2, y=327+v/2. Nose is image-left. Front hub
(332,239), rear hub (1019,237), wheelbase 270.0 cm. Level against the two
hubs. Projected wheelbase 687 px. Approximate mark uncertainty ±4–8 px.
A length below refers to a registered projected length, not a manufacturing
dimension. The black upper contour includes paint/finish transitions and
is not all an exposed aperture.

| Visible feature | Points (u,v) on study canvas | Projected check and source control |
|---|---|---|
| Front upper carbon ramp | (468,285)→(506,245) | ~46° rising; follow the concave side extractor from behind the front tyre to the upper lip |
| Long carbon lip | (506,245)→(762,241) | ~0.9° apparent rise; ~101 cm projected in the wheelbase-scaled frame |
| Rear droop before rear wheel | (783,243)→(894,283) | ~20° fall; dark silhouette eases into the lower rear arch |
| Visible sill span, excluding long road shadow | (458,287)→(913,292) | ~179 cm projected; model 192 cm including zero-width tapers, ~181 cm between small but visible edge anchors |
| Rear open throat within the carbon | forward peak near (782,246), rear runout near (891,282) | ~18° downward ramp and pointed closed end; preserve lip above/below rather than punching through the finished paint |
| Quarter intake from the separate front 3/4 image | (~1034,413)→(~1095,393), full hero canvas | ~18° projected only; don't use this angle as true 3-D. Closeup corroborates two-tier inlet with divider and different cell scales |

Compared with R4, which displayed an isolated black oval, the revision
constructs a continuous outer sill line, a shaped radius/recess, a tapering
real rear throat with return and an opaque inner baffle, and a separate
geometric dark quarter inlet. Surface patches share the same section and
do not duplicate the surrounding body. The vent geometry is in the existing
trim/shell meshes, without a new render component or an extra opaque smoke
layer. Move the door seam onto the same wall so it cannot float over the new
cut.

### Offline qualification and remaining limits

- Sampled 16,385 stations on each aperture using monotone interpolation of
  the traced normalized vertical intervals. Lower throat remains inside
  the sill, with minimum positive top clearance +0.00991 and bottom
  clearance +0.03900; the upper quarter opening is at least +0.79300 above
  the sill section. These are section-height fractions, not centimetres.
- Hidden inner duct cheek, throat depth, exact carbon weave and component
  normal cannot be measured from the cutout edge. Backing depth is a
  plausible original geometric closure, not factory data.
- Native side and front three-quarter renders of this branch and wheel turn/
  travel checks are required before promotion. Compare with R4 at the
  same road side and close oblique view. The exact Shipping build should
  remain unchanged until this independent check is accepted.

## Feasible path where procedural detail remains visibly non-photo-real

Use an original, measured mesh as the next step, rather than copying a
model ripped from another game. Obtain permission to photograph one exact
model/trim, including the cockpit, and collect level long-lens front, rear,
profiles and a focal-length-labelled turntable or multi-height ring. Include
calibration targets and scale bars where permitted; photograph glossy
and transparent parts with controlled reflection and separate backgrounds.
Maserati's brief and the OEM wheelbase constrain the stand, but opaque
undersides remain unknown without permission/access. Use published
manufacturer CAD only after separately confirming redistribution rights.

In Blender, solve the cameras against axle/ground/homologous silhouette
points. Trace a shared subdivided outer skin, distinctly retopologized
rocker/arch lip, lamp envelope and lenses, and dash/glass; fit an independent
holdout before UV and original baked PBR skin/roughness maps. Build full and
simplified LODs while preserving axle coordinates, actual seats, eye,
steering, visor and mirror clearances. Export original glTF/FBX with
license/provenance notes. Check body/trim at matched native camera, wheel
compression/steering extremes and multi-car DX12 frame-time variance before
replacing the current procedural core. No OEM images or off-the-shelf
branded models without redistribution approval are embedded by this pass.
