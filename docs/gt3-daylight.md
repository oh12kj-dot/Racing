# GT3 daylight, finish and working cockpit

Use the fifteen [manufacturer and track references](gt3-surface.md) and
the [race cockpit references](gt3-cockpit-fit.md) alongside
[BMW's M4 GT3 keypad](https://www.bmwusa.com/content/dam/bmw/marketUS/common/motorsport/2022/m4-gt3/desktop/BMW-Motorsports-M4GT3-DP-Interior-Details-02-Desktop.jpg).
These are observational comparisons, not assets in the product. The BMW
and 992 cockpit pictures predate the latest race revisions. The EVO2
wheel is not proof of the exact console or its labels.

## What the comparison changed

* In shade the whole side, rim and grille were almost featureless. Keep
  lit shading and clear coat, but bound the daylight fill in each surface's
  material. Plastic, optical lens, tyre rubber, metal, ink, woven laminate
  and diffuser returns must not reflect identically. Keep the opaque wheels
  on their original mesh path. Only the mixed canopy needs a non-Nanite
  component to transmit the road correctly. Use its original CPU-readable
  surface for rain and cockpit fitting. The lamps remain off in daylight;
  brake input still controls only the tail emitters.
* The competition cars have continuous flank graphics and markings that
  follow their surfaces. Use an original, distance-filtered rocker sweep,
  registration graphic and moulded sidewall with inspection marks. Centre
  them on the individual tyre's bounds, not the vehicle origin. No new
  wheel node, duplicate decal shell, light or shadow layer.
* The AMG low switch strip, tall 992 keypad, M4 four-column matrix, Mustang
  split stack and EVO2 round controls are physically different, but used to
  repeat the same three symbols. Fit the film on each actual cap and give
  coloured legends a dedicated material response. The labels and screen
  colours are interpretations, not functional replicas of a team's wiring.
  The screen still only shows measured pedal input, speed, gear and rpm.
  Evaluate the sleeve normal across the actual folds, keep each seam on
  its mesh, and leave elbow, grip, paddle and seat anchors unchanged.

## Reproduction

Use the previous five wheel-fit GLBs without modification. After building
the native module run `python tools/ue_build/run_ue_steps.py --glb-dir <GLBs>`
**without** skipping import to regenerate the aero and optical materials too.
Check the logged GT3_DAYLIGHT counts per map: one glazing slot and four of
each wheel finish per car, plus intake vanes and returns, all 24 cars.
With seed 1812594824, five laps and eight seconds preroll compare
`venueview:qaref_front_1`, left, right and rear at zero for cars 1 through 5.
Inspect passenger, panel, wheel, pedals and shift poses at seven seconds.
Use `python tools/ue_build/check_gt3_cockpit.py <GLBs> <cockpit-report>`.

The two-lobe daylight approximation is not a dynamic reflection capture
of individual trees, stands or other cars. The models remain fictional:
body curvature, lamp internals, floor hardware and uniforms are visibly
simpler than the references. This is not a scan or a claim of parity.

## Ion and Mesa rear quarter

Look at the rear three-quarter views of the [Mustang GT3](https://www.fromtheroad.ford.com/us/en/articles/2025/an-evolutionary-step-for-the-mustang-gt3)
and [Huracán GT3 EVO2](https://www.lamborghini.com/en-en/motorsport/motorsport-models/huracan-gt3-evo2)
and the [side and rear photos](gt3-surface.md). The wide shoulders turn
into comparatively upright panels behind the tyres, then into shaped
outlets above the diffuser. The previous models instead carried the door
scallop through the bumper, then turned out again. In addition, the end
sweep advanced faster than the longitudinal grid; the resulting fold
was visible even with the material unchanged.

Keep the upper shelf and the independent geometries of the two ends.
Fair the outboard flank only behind the wheel, limit the peak sweep rate
with a smooth-ended ramp and soften the Mesa return outside its duct.
Run `python tools/blender/check_gt3_coachwork.py` to check the routed
skin at 26 heights and 101 longitudinal positions per quarter. Relative
to the previous daylight meshes, the minimum longitudinal step divided
by the nominal spacing changed from -0.314 to 0.066 (Ion) and -0.154 to
0.130 (Mesa). At row 16, cumulative backtracking fell from 26.49 and
4.60 mm respectively to zero. These numbers describe our meshes, not
measurements extracted from the photos.

At the same paused grid position, compare `venueview:qaref_aftleft_4`
and `venueview:qaref_aftright_4`, then repeat for car 5. These are
two views, not a reflected screenshot. Inspect the side of the bumper,
the shut line and the relationship to the wheel. Check the inboard
corner separately: close-ups still show a concentrated reflection by
the diffuser and a less detailed lamp and outlet than on the race cars.
Check mounts, end openings, seals, exhaust, emitter covers and tyre
clearance after re-exporting. The other three meshes are unchanged.
