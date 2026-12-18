# MC20 lower sill and quarter-air openings: R4 follow-up

Target: 2022 Maserati MC20 coupe, not the Cielo / GT2 / MCPURA. This isolated
branch follows the accepted 3c291788 R4 models. The first R4 build
did not include these changes.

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
| Visible sill span, excluding long road shadow | (458,287)→(913,292) | ~179 cm projected; first native 189 cm apparent, final 183 cm authoring span including zero-width tips |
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

### Native fixture and clearance limits

- QA paired the released reconstruction and first updated cockpit/rocker
  at the same deterministic scene in the same Development executable.
  All 13 views on each side were native 1920 x 1080, exact replay frame;
  front 3/4, calibrated closed side, mirrored side and wheel close-ups.
  The long view at the grid originally hit the pit wall and was not
  counted. The subsequent axial scene is at frame 1323 and the mirrored
  reference control at 1440; the body stays stationary during each exposure.
- The source front 3/4 camera was fit to two rim centres and orthogonal rim
  extents, about 47.2 degrees azimuth and near 2.7 pixels anchor error at
  1500 px width. The native renderer does not reproduce slight source roll
  (~5.5 degrees), finish/lighting or a cropped principal point. This is
  independently registered perspective, not full factory photometry.
- Measured first native side paint line: front up-slope ~42 degrees versus
  source ~46, back fall ~23 versus 20, long shallow lip ~0.74 versus 0.9,
  first projected visible span ~189 cm versus 179. The final revision
  shortens the end profile from 192 to 183 cm authored, reduces main curved
  inward relief from 4.26 to 3.68 cm, and uses a lower-gloss flank swatch
  without changing the existing material graph or adding a component.
- A 90 s sample, seed 1812594824, Road car #18, published sim FFI, steps
  every three ticks at 60 Hz (1,801 poses), reconstructed the exact
  axle-centred render transform from body/tyre poses. Retained wheel
  cylinder envelopes reached +100.321 cm at the front and -100.450 cm
  at the rear, leaving 13.321/4.450 cm horizontal separation to the final
  rocker endpoints. Actual steering extrema were -3.609 and +2.718
  degrees at 63.85 and 83.5 seconds. Physical sim points, not a static
  illustration; this is evidence on the tested track and seed, not a
  guarantee of all conceivable wheel states.
- Sampled 16,385 positions per cut using the exact harmonic-slope Hermite
  interpolation in RoadSectionLines.h. Minimum exit-to-paint +0.013309,
  exit-to-floor +0.037000, high cut-to-sill +0.798000; normalized section
  fractions, not cm. Upper air path also remains above the swept rear
  tyre when they project to the same station.
- Hidden inner duct cheek, throat depth, exact carbon weave and component
  normals cannot be measured from the edge. Internals are plausible
  original geometry, not factory CAD. Rim-through wheel well colour is
  unchanged by this revision and was visible both before and after.
- The cue is the sculpted silhouette and integrated sill, not a claim
  that material and lower body now match every photograph.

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
