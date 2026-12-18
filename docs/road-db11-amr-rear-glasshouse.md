# DB11 AMR rear greenhouse: form the buttress and cut the actual side glazing

Scope: 2019 Aston Martin DB11 AMR coupe, left-hand drive. Follow-up isolated
from frozen R8 captures, new instruments and the separate steering mesh.
The prior canopy preserves an approximately correct roof-height silhouette,
but looks like a full-height dark side pane with a vertical block where the
glass should bend around the flying buttress.

## Measured on the same photographed car

- [Exact side, #2](https://www.astonmartinofgreenwich.com/imagetag/6141/2/l/Used-2019-Aston-Martin-DB11-AMR.jpg):
  quiet blue quarter pane under the roof rail. Its leading edge leans from
  (859,347) at the top forward to (828,405) at the base. Its pointed aft
  edge is around (969,382), upstream and above where the old broad pane ends.
- [Rear three-quarter, #4](https://www.astonmartinofgreenwich.com/imagetag/6141/4/l/Used-2019-Aston-Martin-DB11-AMR.jpg):
  the equivalent upper, lower and pointed tail controls are about
  (624,352), (586,402), (682,391). The opaque carbon transition over the
  wheel/near backlight must extend beyond this little pane.
- [Additional rear/profile witness, #3](https://www.astonmartinofgreenwich.com/imagetag/6141/3/l/Used-2019-Aston-Martin-DB11-AMR.jpg):
  confirms the rear window and sloping quarter glass meet a continuous
  buttress, not a separate glass box. This view is not fitted/scored.

All coordinates are on the 1320x880 source canvas. The camera positions use
the previous two independent rim/tyre registrations, not window corners
as scale constraints. The wheelbase and track are physical anchors; cropped
perspective reflections and unclear painted borders remain uncertain.
The two closest rays for five hand-picked landmarks miss by about 4.4 to
7.3 cm. These measurements establish a leading rake and narrower glass/
roof rail, not exact manufacturer CAD or complete 3D equality.

## What changed

The old shell placed the fitted positions too far outboard, not merely
too far aft in the side image: even with free nearest positions on the
old surface, the five ray estimates were typically 11–22 cm inside the
old side strip. In the DB11-specific rear zone, narrow the roof rail by
up to 12.20 cm per side while retaining roof station heights and both
lower glass/deck anchors. This new rear transverse section stays narrow
beside the glass, then splays outward into a physically joined shoulder.
The MC20 front/rear curves and both vehicles' forward windscreen anchoring
stay on the old math.

The model side glass leading seam is approximately X/Z -72.91/113.20 cm
at the top and -64.63/94.07 cm at the bottom, leaning about 23.39 degrees
toward the front at the bottom (fore–aft rake only). The pillar runs on a
single bent face; its two cuts are 4.19–4.76 cm apart in the longitudinal
model parameter. A tapered 11-station quarter outline ends at X -110.57
and Z 100.48 cm. The newly cut glass spans roughly 46 cm by 19 cm, not
counting the opaque surround. The main door and quarter glass are separate
openings of one continuous shape. Each UV boundary has its own watertight
common rule; the photographed rear shoulder cannot be represented by
painting over an extra sheet of glass.

## Verification and residuals

Five equivalent projected controls in numerical analytic projection:
left side **28.68 to 8.42 px RMS**; rear three-quarter **44.04 to
9.09 px RMS**. Model tail projection error drops to approximately
7.5 px in both. The upper/lower picks still differ by up to about 11 px
along the image height. These are the same two cameras used for fitting;
they are not a held-out native or photoreal test.

Across the whole altered roof zone, the signed transverse coordinate
derivative stays >17.8 and the longitudinal/transverse Jacobian >17.5
over 10,692 samples. The cut sweep does not cross the pillar; nonzero
middle travel is over 41 cm by station. Both deck and forward cab bond
are invariant. A modeled front-seat helmet sweep over full simulated
±17 degrees yaw and the actual pitch/roll/translation motion limits kept
the minimum below-roof clearance approximately 3.79 cm (3.80 before).
These are model-space checks, not a runtime guarantee for every occupant.

Still required: same-camera profile and rear 3/4 native A/B, seated and
passenger look-back, occupied steering motion, glazing/reflection,
view of the quarter from the front, and no visible tessellation seam.
No native package, desktop shortcut or remote branch was touched.

### Secondary silhouette guard
The width-only version worsened the rear-quarter top silhouette, even
though all five pane marks improved. Add a C1 crown support only above
the pane, with an exact zero taper at U=.807, before the first glass
landmark U=.809. The 14 separate whole-roof contour picks in each
working canvas now give: side 13.37 stock / 13.30 width-only / 13.67
crowned px; rear 14.21 / 16.04 / 14.49 px. The crown correction avoids
almost all of the whole-outline regression; a 0.30/0.28 px RMS residual
relative to the old outline remains. These contour picks are distinct
from the glazing controls, still on the same original camera fits.
The photo pane points are unchanged, sampled upper helmet clearance is
3.79 cm, and the crown reinforcement cannot exceed the centre datum.
