# DB11 AMR waterfall console: trim-specific fidelity pass

Scope: left-hand-drive 2019 Aston Martin DB11 AMR, passenger and dash
close-up. Same reference car as the DB11 profile. The 2024 Camaro ZL1 1LE
6MT gauges/vent shape were also examined but are unchanged. Its cabin and
the Maserati MC20 are native A/B controls, not targets of this patch.

## Compared evidence and the largest mismatch

Aperture-forward and passenger inspection in 8c2f5688 showed a small
tablet appearing separate from the dashboard with shallow vents, above a
smooth trapezoidal ramp covering most of the control stack. The large
plain slope was geometry: a continuous original loft occupied space under
the old separate spine. The overlapping shapes left no visually coherent
seated centre structure. Additional labels would not resolve the outline.

Multiple exact LHD AMR sources:

- [Same-car face-on centre stack, #24](https://www.astonmartinofgreenwich.com/imagetag/6141/24/l/Used-2019-Aston-Martin-DB11-AMR.jpg), 1320 x 880.
- [Same-car passenger-seat view, #19](https://www.astonmartinofgreenwich.com/imagetag/6141/19/l/Used-2019-Aston-Martin-DB11-AMR.jpg) shows the inward knee-wall return, twin vent mouths and actual curved, narrow pad.
- [Same-car driver-side detail, #15](https://www.astonmartinofgreenwich.com/imagetag/6141/15/l/Used-2019-Aston-Martin-DB11-AMR.jpg) shows the console separates from straight dash beam but ties continuously to the armrest and tunnel.
- [MY24 ZL1 1LE 6MT comparator](https://carsandbids.com/auctions/3RD5OjOR/2024-chevrolet-camaro-zl1-coupe): exact documented 6MT, VIN ending 118333; left seat view plus console and gauge close-ups (see gm-reference-fit.md for direct links).

On #24 the outer shoulder spans roughly x473..1004 at y240. Upper
screen/bezel x564..882, y25..208, yields projected width/height ~1.74.
The vents' combined outer width x555..928 is ~70% of local shoulder
span. The lower insert is rounded/narrowed, from ~x547..926 below the
button edge to x642..827 near y656. The outer padded panel at y720
still spans roughly 400 px (~76% of the broadest point). Button centres
along the curved upper row y365..390 are below both vent openings; the
five-key array does not extend onto the exterior legs or steering. These
are visible landmark and width ratios, not physical teardown dimensions.
The actual centre height above carpet and internal vent throat behind the
separate panel cannot be established from the photo.

## Original surface

Replace the broad, overlapping fore tunnel with a continuous waterfall
and separate lower rear tunnel stump that joins it aft of the damper.
One harmonic station surface defines the main width, bent arches,
shoulders and rails. Its two recessed vent cavities, screen opening and
tapered central touch panel cut the underlying mesh rather than appearing
as cards over a flat panel. Narrow trim reuses the same area without an
intersecting strip. The new padded return reaches toward the tunnel and
stays out of the outer dash, scuttle and windshield. The lower inset and
rounded housing, rather than added switch lettering, supply the change.

The 33.08 cm widest sculpted housing narrows to 24.2 cm at the tunnel end.
The machined screen opening is 19.27 x 11.00 cm (max width and station-Z
span), width/height 1.75, and is about 0.583 of total housing width.
Each real vent cavity is roughly 10.73 x 5.46 cm by the same definitions.
A 16,385-step exact harmonic-station sweep finds at least 2.64 cm solid
web between them. Screen, vents and lower touch panel have ordered,
nonoverlapping parameter intervals. Existing drive controls, underbody,
glass, camera settings and model-specific assembly remain unmodified.
No photos, badges or texture assets have been embedded.

This is an isolated intermediate improvement and is not real scanned
geometry. Exact driver eye position for the press frames, hue/brightness,
leather grain and controls material beyond the trim relief are not solved.
