# GT3 active cockpit fit and trim

This is a comparison against photographs, not a dimensional scan or a
claim of equivalence to a particular team's build. Use the cockpit sources
linked in [the reference register](gt3-groundup-plan.md). Images are not
bundled with the game.

1. **Make the cabin a single physical assembly first.** The existing
   replay applies a per-car wheelbase scale to all actors. The cage and
   glass already cancel this scale in the import; the hidden seat which
   carries all working controls and the driver did not. Copy the matching
   cage/glass frame once at bind time. Move the eye, sight line, mirror
   and inspection cameras consistently. Do not scale the body a second
   time or reposition the pedals, fingers or paddles separately.
2. **Read the construction from the passenger seat.** The AMG photos
   show a separate switch strip, round nozzle and sloped control panel;
   give the panel a turned edge and support, and the front cage stubs
   sleeves and lower feet. The 992 shows a high keypad, net and deep
   seat; do not mistake the earlier cockpit for proof of MY26 wiring.
   The Mustang racing side view shows a deep shell seat and bars by
   the door; the positions of the switches on the far side are estimates.
   Fix the rear harness-bar paint indexing for Mesa and Ion.
3. **Differentiate controls.** Use the real
   [M4 GT3 wheel](https://www.fanatec.com/eu/de/p/steering-wheels/p_sw_bmw_gt3_h/podium-steering-wheel-bmw-m4-gt3)
   and [GT3 EVO2 wheel](https://www.lamborghini.com/sites/it-en/files/DAM/lamborghini/0_facelift_2025/motorsport/cars/gt3_evo2/volante_gt3_evo2_m.jpg)
   as shape references for open upper rims, separate grips, thumb keys
   and rotary selectors, not as exact EVO wiring diagrams. Correct Ion's
   display fit against its real shallow pod, not a deeper generic box.
4. **Keep the cabin shaded.** The supplied level has no baked bounce for
   the moving cockpit. Its material approximates a bounded hemispherical
   sky/ground return in the emissive channel. This is not measured GI and
   will not track dynamic occlusion. No scene lamp or global exposure
   change. Derivative-filter the woven carbon and fabric, select metal by
   finish code, and retain matte rubber and paint.

## Reproduce the fit check

Rebuild the cabin material with the project's build_gt3_cabin_surfaces.py
before cooking. The native Shipping check uses seed 1812594824, five
laps, 8 s preroll, and an isolated user directory. Capture the 24-car
grid with these flags, replacing the report path:

    -SimAppVenueWalls -RenderOffscreen -unattended -nosound -Windowed -ResX=1600 -ResY=900 -SimAppSeed=1812594824 -SimAppLaps=5 -SimAppPreroll=8 -SimAppSeconds=12 -SimAppGT3CockpitReport=<absolute-file> -SimAppScript="pause;key:Tab;seek:7;key:I;wait:.50;select:5;wait:.45;shot:pass-5;play;wait:4;pause;seek:7;wait:.55;quit"

    python tools/ue_build/check_gt3_cockpit.py <exact-glb-directory> <absolute-file>

For visual checks at seek 7, inspect cars 1–5 through the actual passenger
camera (key I), then apply relative mouse movements 38,109 and -194,0
in sequence. Also check the separate gt3dash, gt3side, gt3feet and
gt3shift inspection cameras. The head measurement is the minimum along
the car's local up axis for the sampled pose, not an arbitrary nearest
distance or a swept collision guarantee. The swept sphere fit and the
actual rendered pose are reported separately.


### Reference run (isolated Shipping, 5 families, 24 cars)

On the same interior cook, compare X scaling before/after binding to
the actual cage. Distances below in centimetres are measured at the
same replay pose (seek 7). For each family take the least headroom
among all its cars. Only the first five cars (one per family) are used
for the camera review; all 24 actors are measured.

|Family|Prior live X|Prior front stay displacement|Helmet gap before|Helmet gap after|
|---|---:|---:|---:|---:|
|Crest|0.956364|2.2996|5.7775|5.9048|
|Flare|0.911636|8.1029|6.3387|6.0351|
|Ridge|1.060727|5.5869|5.5427|5.5822|
|Mesa|0.988727|0.7440|5.6086|5.6212|
|Ion|0.952727|5.2804|5.4313|5.4062|

After correction, seat, cage, glass and active cabin all measured
1.000000 in X. All 48 attachments had <0.001 cm of frame mismatch,
and the maximum fitting residual against the actual exported ring
centres was 0.469 mm. The earlier uncorrected executable failed the
same test on car 1. Each helmet had 1,229/1,229 covered vertices.
The smallest display-to-hub height was +2.304 cm, and the maximum
hand-to-wheel error was below 0.001 cm. These are model checks only.
Remaining visual differences include generic switch legends, limited
cloth deformation, simplified wiring, and glass transmission. The
external rear and front lamp work is independent of this test.
