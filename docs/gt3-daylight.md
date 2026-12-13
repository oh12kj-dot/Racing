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
