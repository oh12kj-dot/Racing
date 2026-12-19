# Garage vehicle fidelity: current evidence

This is a working record, not an acceptance certificate. No vehicle in this
record has yet passed the requested full exterior, cabin, motion, LOD and
performance comparison. The existing models and the installed application
have not been changed by this audit.

## Scope and current captures

ROAD SPORT has 13 families: GR Supra, Nissan Z, Mustang GT, BMW M2, 718
Cayman, Audi R8, Nissan GT-R, Civic Type R, GR86, Corvette ZR1, Camaro ZL1
1LE, DB11 AMR and MC20. The reference specifications and known limitations
are in [road-class.md](road-class.md). The other garage classes are 24 GT3
entries using five fictional designs and 24 Formula AX-26 entries; the GT3
design inspirations are identified in [gt3-groundup-plan.md](gt3-groundup-plan.md).
An actual manufacturer model year must not be attributed to a fictional car.

An isolated Unreal 5.8 Development build at `cf5bc837` captured the 13 road
families in `target/garage-baseline-roster/m3_road00.png` through
`m3_road12.png`, as well as the Supra driver and passenger views. Its log is
in the same directory. The camera rotates and the images are not calibrated
to photographs. The separate `target/garage-baseline-supra-v2` has six
orbit screenshots. No out-of-video-memory message was observed in these
capture logs, but another Racing process was active during the capture;
there is no valid isolated performance measurement.

## Supra: reference evidence and unresolved measurements

The intended baseline is the US-market 3.0 automatic described in
[road-class.md](road-class.md). The [Toyota US 2025 brochure](https://www.toyota.com/content/dam/toyota/brochures/pdf/2025/grsupra_ebrochure.pdf)
provides body dimensions, front 255/35 ZR19 and rear 275/35 ZR19 tires,
six-lens headlamps, and exterior and cabin imagery. The depicted cabin is
mostly 3.0 Premium; its leather finish is not evidence for the base 3.0.
The original PDF and locally rendered pages are under `target/` and are not
distributed in the game.

The manufacturer's Japanese launch [front](https://global.toyota/pages/news/images/2019/05/17/1300/20190517_01_03.jpg),
[side](https://global.toyota/pages/news/images/2019/05/17/1300/20190517_01_20.jpg),
[rear](https://global.toyota/pages/news/images/2019/05/17/1300/20190517_01_02.jpg)
and [oblique](https://global.toyota/pages/news/images/2019/05/17/1300/20190517_01_22.jpg)
views are common-shape references only; they are 2019 Japanese RZ images,
not proof of 2025 US trim or interior equipment. Full same-variant top,
interior and detail coverage remains incomplete.

The [Toyota Australia July 2025 specification](https://www.toyota.com.au/-/media/toyota/main-site/vehicle-hubs/supra/files/20250725_gr_supra_spec_table_gtp009045.pdf)
lists approximate 958 mm front and 951 mm rear overhangs, whereas the local
Supra specification has 840 and 1071 mm. This is a cross-market discrepancy,
not yet a measurement of the actual rendered geometry. `Carspec` section
planes are explicitly not the mesh extrema, and later mesh transforms also
apply. Do not change simulation or geometry based on the JSON values alone.

The existing [calibrated photo data](road-metrology/calibrated-views/README.md)
describes estimated camera and reference points, not the current mesh.
`python check_numbers.py` passes its 26-camera reprojection consistency
check; it does not validate game-to-photo fit. Capture the actual garage
model at comparable poses and register against wheel centers before
concluding which surface to change. The known dark-and-machined five-pair
wheel pattern and Toyota hub mark remain secondary observations; unmatched
view and illumination preclude precise spoke and color measurements.

### Local Supra corrections (candidate, not release)

The original side scallop included a raised dark strip 0.36–3.18 cm wide.
Complete removal lost a boundary visible in the reference. A 0.20 cm trial
was subpixel and visibly discontinuous in the 1280-pixel garage view. The
0.45 cm trial retains a fine, mostly continuous line in the checked view;
the width is a visual approximation, not a factory measurement. Independent
visual review accepted this limited result. The reference is the 2019
Japanese car; the selected 2025 US configuration remains a separate claim.

The rear originally had a narrow central height peak: its transverse
`HatchRise` fell to zero beyond 57.4% of the half width. The candidate keeps
its original peak height and longitudinal placement while broadening the
falloff to 91% of the half width. With the same studio camera,
`target/supra-rear-audit-v1/m3_rear.png` and
`target/supra-rear-candidate-v1/m3_rear.png` show the sharp central hill
changed to a broader arc. The candidate's side and rear-quarter witnesses
are in `target/supra-side-rear-candidate-v1/` and
`target/supra-rear-quarter-candidate-v1/`. Independent review found no
obvious new gaps in those views and confirmed the side lip remains, but did
not certify hidden surfaces or a precise match to US MY2025.

In an isolated UE Development run, `target/supra-rear-race-candidate-v2/`
records the actual Supra (car 9) at replay time 12.0 s and during playback
at 16.0 s; the log records both frames. These are two stills, not a continuous
flicker test, Shipping validation or performance measurement. The earlier
`supra-rear-race-candidate-v1` selected car 8 and must not be used as Supra
evidence. Remaining visible rear panel and material differences, other
angles, all other cars, LOD and performance remain open.

A subsequent plate-recess candidate changed depth from 13.8 to 11.4 cm and
fillet from 7.3 to 9.4 cm. The independent reviewer considered the dark
overhang visually thinner in the two available views, with no visible new
gaps. The acceptance decision nevertheless rejected the candidate: in the
same rear camera's x=505–775, y=355–380 region, the proportion of pixels
with sRGB-weighted brightness below 20 changed from 91.2% to 99.8%, so the
evidence did not establish an improvement in the central dark region.
This is a screen-space diagnostic, not a physical luminance measurement or
proof that every part of the surface became darker. The code and editor
build were restored to the committed values; screenshots remain under
`target/supra-plate-*-candidate-v1/` as rejected experiment evidence.

For the committed geometry, the same rear view was captured using Unlit in
`target/supra-rear-unlit-diagnostic-v1/` and WorldNormal in
`target/supra-rear-worldnormal-v2/`; logs confirm both modes. At screen
coordinate (640,370), normal rendering is RGB (8,1,2) and Unlit is
(126,56,61); an adjacent panel sample at (480,370) is (127,57,62) in Unlit.
The normal visualization varies sharply above the plate, consistent with a
downward-facing return. These observations implicate view-dependent lighting
or material response in the dark appearance, but do not isolate direct
light, shadow, occlusion and reflection, nor prove part identity. The first
WorldNormal attempt used an invalid mode name and is not evidence. `Clay`
mode disables lighting in this UE version and is not a diffuse-lighting
isolation test. No further geometry change is justified by these samples alone.

## Nissan Z: specification cross-check

The project's reference is RZ34 Performance 6MT, with no explicit model year
in the roster. The [Nissan USA 2025 specification](https://usa.nissannews.com/en-US/releases/2025-nissan-z-specifications)
is a useful reference for this configuration, but the existing model has not
been proven to reproduce that exact model year. The Performance measurements
are 172.4 × 72.6 × 51.8 inches with a 100.4-inch wheelbase, approximately
4379 × 1844 × 1316 mm and 2550 mm after rounding. The local specification's
4380 × 1845 × 1316 mm and 2550 mm are consistent with this rounded table.
The official Performance wheel sizes are 19 × 9.5 and 19 × 10 inches, with
255/40R19 front and 275/35R19 rear tires. Do not substitute NISMO trim.
Direction-by-direction photographs, a matching 6MT interior, and comparison
against the actual rendered mesh are still outstanding.


### Supra wheel hub candidate

The original Supra wheels lacked the centre mark visible in the Toyota
2025 brochure. A small black cap and an approximate three-oval metallic
mark were added to the rolling mesh for the Supra only. The cap adds 33
vertices and 32 triangles and the three outlines add 384 vertices and 192
triangles per wheel. This is a geometric approximation, not a verified
replica of the factory mark.

The Development Editor build passed. Garage captures in
`target/supra-wheel-left-candidate-v1/` and
`target/supra-wheel-right-candidate-v1/` show the mark on all four wheels.
The actual saved resolutions were 1280 x 720 and 1920 x 1080 respectively,
so the exact emblem shape, mirrored orientation and depth contact cannot be
certified from these images. Independent review found no obvious floating
or penetration in the available views. Still frames during actual Supra
playback are in `target/supra-wheel-race-candidate-v1/` and
`target/supra-wheel-motion-samples-v1/`; they are sparse and do not establish
continuous absence of flicker. Shipping behavior, precise OEM matching,
LOD, and the incremental GPU and memory cost remain unmeasured.


### Supra A-pillar color candidate

The Toyota 2019 Japanese side photo and Toyota 2025 US brochure show dark
front pillars, while the prior candidate had body-colored broad panels at
the front of the side glass and either side of the windshield. For Supra
only those panel surfaces now use the existing black trim color; roof,
rear pillar and other car color branches remain unchanged.

The Editor build passed. The matched side camera before and after is
`target/supra-side-rear-candidate-v1/m3_side.png` and
`target/supra-pillar-side-candidate-v1/m3_side.png`; the front-quarter
candidate is `target/supra-pillar-quarter-candidate-v1/m3_quarter.png`.
Independent review found dark A-pillar faces, no obvious new gaps or dark
color spilling onto roof or rear pillar in those views, and no code change
to other cars. Exact width and reflective response are not established by
these differently lit references; opposite-side, rear and moving views have
not been checked for this change. This does not establish a complete or
photorealistic match.


### Supra bonnet trim width candidate

The model's dark trim behind the front wheel appeared substantially broader
than in the 2019 Japanese Toyota side and front-quarter images. In the
Supra-only surface patch its transverse parameter is scaled to 0.55 while
the center and length remain fixed. This is a visual trial, not a measured
factory width; the scaling also changes the patch's small U-squared height.

The UE Editor build passed. Before-and-after captures use identical garage
cameras: `target/supra-pillar-side-candidate-v1/m3_side.png` versus
`target/supra-hood-side-candidate-v1/m3_side.png`, and
`target/supra-pillar-quarter-candidate-v1/m3_quarter.png` versus
`target/supra-hood-quarter-candidate-v1/m3_quarter.png`. Independent review
found a thinner continuous trim and no obvious new floating, intersection,
or gaps in these views; apparent width is closer to the differently lit
2019 images. Exact 2025 US width and depth, the hidden contact surface,
opposite side and flicker during movement have not been verified.


### Supra front wheel-arch clearance investigation

On the candidate side image the dark region between the apparent tyre top
and painted arch is roughly 25--33 pixels for a 162--168 pixel apparent
tyre diameter; in the 2019 Japanese reference the corresponding estimates
are 29--55 pixels for a 450--480 pixel tyre. Boundaries in the dark tyre
and wheel house are uncertain, and these are screen-space estimates, not
measurements of physical clearance. Different lighting and camera geometry
also affect the comparison. The body construction uses an arch radius of
tyre radius + 3.65 cm and adds 1.14 cm at the crown. This yields 4.79 cm
of design clearance only when the centres coincide and ignores tyre width,
steer, camera projection and suspension movement.

For investigation only, `target/supra_pose_probe.py` instruments a copy
of `tools/ue_build/app_race_check.py` without changing the app and writes
`target/supra-pose-probe.jsonl`. A regenerated Road Sport run with seed
1812594824 collected 2,099 ticks at 60 Hz for Supra slots 8 and 9. The
probe ends at the time limit, so its original race-finish checker reports
`ok: false`, with no error and zero non-finite pose values; this is not a
finished race test. Inverse-rotating the front hub position relative to the
physical body gives local vertical ranges, in cm, of -18.392 to -13.852
and -17.095 to -13.637 for slot 8, and -17.862 to -13.858 and -17.327 to
-13.637 for slot 9. The visual body uses a 49 cm CG-height correction, plus
separate axle-midpoint and small kerb-roll adjustments; these reported
values are relative to the physical CG, not final rendered tyre clearances.
Steer, tyre width, liner geometry, interpolated frames and extreme conditions
remain to be incorporated. A single 35-second run cannot establish the
minimum safe opening, so the arch was not altered.


### Supra centre vent and hazard switch candidate

Toyota's 2025 brochure interior shows horizontal centre-vent slats around
a framed hazard switch. The previous A90 cabin had two separate rounded
registers and an isolated triangle. The Supra-only candidate replaces them
with a shared dark face, horizontal slats and an estimated trapezoidal
switch frame with a red triangle. Dimensions and material values are visual
approximations, not factory measurements.

The first candidate built, but independent review rejected it because the
slats could not be reliably read against the dark face in the passenger view
(`target/supra-interior-vent-candidate-v1/m3_passenger.png`). The slats
were made slightly wider and lighter and moved forward by 0.05 cm; the
Editor rebuilt successfully. In `target/supra-interior-vent-candidate-v2/`
the passenger view shows three slats on each side and the framed triangle.
The independent re-review found the original visibility issue resolved
without obvious excessive emission, floating or occlusion in that view.
The old passenger view is `target/garage-baseline-roster/m3_supra-passenger.png`.
The driver image cuts the vent out of frame, so its visibility from there
was not assessed. Other lighting, contact depth and moving flicker remain
unverified; the reference photo may show Premium interior options.
