# MC20 mounted instrument module: sightline witness

This is a candidate follow-up to the R7 native rejection, not an installed
or qualified change. Factory front-facing interior source and cabin
photos are linked in [EU reference trail](road-db11-mc20-reference.md).
The source photo shows separate active LCD graphics and a low enclosing
hood below the upper wheel: on the 850 px working resize, wheel spans
x109-596, display content x243-466 (about 0.458 times wheel width),
and hood x218-501 (0.581). Different depths prevent using those pixel
values as physical 3-D widths. Published screen diagonal is 10.25 in.

The first experiment's 36.7/−37/82.6 cm centre and bulky brow projected
above the wheel outline in native. The second mounts at
43.00/−36.65/78.45 cm (axle-midpoint X, right-positive Y, Z over road),
with 22.94 × 12.30 cm face retained and tilt 4.18° from vertical.
Upper contour drops to roughly 85.45 cm at the crown; outer half-width
14.45 cm. A localized 1.75 cm maximum integrated saddle seats it into
the pressed dash and shares the lower-face landing, rather than placing
a black display in front of a continuous occluding dash. The existing
Gear and RPMBand draw on a common optically recessed face. No new
runtime component, telemetry input, mock readings or steering changes.

A CPU-only sample used physical eye points just forward of the modeled
helmet (−20/−37/101) and axial close (−9/−37/92), actual seated passenger
(−31.8/+37/102.36), the existing rim radius and maximum tube cross
section, grip pitch −14°, rolls −5/0/+5, gear stroke and 36 ruler endpoints.
The recorded point-center minimum separations (not rounded to claim
full-width physical clearance) are:

| View | All gear points to rim/spokes | All RPM points to rim/spokes | Right half RPM | Minimum dash ray in visible subset |
|---|---:|---:|---:|---:|
| Driver ahead of helmet | 2.216 cm | 0.930 cm | 0.930 cm | 1.487 cm |
| Axial nearer driver | 3.846 cm | 2.654 cm | 2.654 cm | 1.487 cm |
| Seated passenger | 0.407 cm | left side is partly blocked naturally | 2.160 cm | 1.487 cm |

Axial analytic face/steering projected widths are 0.451 and 0.568 for the
separate LCD and outer hood vs photographed 0.458 and 0.581. This is a
first-order perspective prediction. Not all steering angles or cockpit
poses were sampled. QA requires two genuine, unblocked near-driver and
seated-passenger exposures, both low and active RPM; the partial wheel
shadow seen from the passenger is acceptable, but the same-side gear
and right-hand portion must remain readable. No glare/exposure tricks,
camera clipping or faked copy of a factory photograph.

Run python tools/road_mc20_sightline.py for the dependency-free math witness.
The exact replay shows 3416.77 rpm in 1st at frame 60; loaded comparison
uses frame 1030 (17.166667s), 7091.34 rpm in 2nd at the same seed.
