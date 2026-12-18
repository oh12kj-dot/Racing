# R7 four-family physical-fit matrix

Read [the compact tracker](road-metrology/four-family-r7-matrix.csv) (with
[raw projected chords](road-metrology/four-family-r7-points.csv))
by the `basis` and `status` columns. Base is published source
`afbbe702`. The retained Camaro fascia is a candidate, not a deployment.
The four new high-priority studies are deliberately paired exterior and
interior: ZR1 side scoop, Camaro factory manual gaiter, DB11 AMR axial
grille, MC20 driver instrument assembly.

Positive X is forward of within-body axle midpoint, Y right in UE body
coordinates, Z above stationary road. OEM body and tyre sizes anchor
scale; exact photos use trim/VIN or model year where available. A flat
image never directly determines inboard depth. Convert a manual pixel
span to millimetres only where a homologous axis and explicit anchor are
reported. Wheelbase and outside width are not interchangeable scales.
Treat projected angles, wheelbase-aligned side angles, and original 3-D
surface slopes as distinct. Do not claim an exact position match through
picture registration alone.

## Real sources and repeatability

- Corvette same-trim exterior/driver set in [GM reference fit](road-metrology/gm-reference-fit.md);
  Chevrolet [ZTK intake close-up](https://news.chevrolet.com/content/dam/Media/images/US/Vehicles/Chevrolet/Cars/Corvette_ZR1/2025/Product/chevrolet-corvette-zr1-coupe-006.jpg).
  Side picture front/rear hubs ~x204/x632, true WB2723mm. Intake tips
  at x429–583 and shadow bottom near x483/y323; direct fit ≈98 cm long
  in the physical part now authored. Lower/upper aperture share truly
  matching stations and the concavity enters the body, not another overlay.
- Camaro [VIN-confirmed 2024 1LE manual](https://carsandbids.com/auctions/3RD5OjOR/2024-chevrolet-camaro-zl1-coupe)
  and [source photo metadata](road-camaro-passenger-fascia.md). The
  850×567 working resize of exact selector source has knob silhouette
  x328–471; outer visible boot width about x257–583 in a different
  vertical slice, so only relative span and folds are extracted.
- Aston Martin and Maserati primary links and exact images in
  [the EU reference notes](road-db11-mc20-reference.md). DB11 AMR near
  axial original mouth x450…881 with shell x348…966, height near 91 px.
  Native known baseline aperture x665…1257 vs body x554…1361
  (approximately 592/807); height 97 px. MC20 OEM frontal interior
  working 850 px canvas wheel x109…596, active panel x243…466 (0.458
  of projected wheel), and the enclosing hood x218…501 (0.581). The
  black hood panel has its own contoured surround. A 2-D fraction changes
  with screen and wheel distances; keep the published diagonal in 3-D.

## Native acceptance

For each new part keep stock/candidate lighting, view, scene seed,
vehicle number, pause frame, and true raster fixed. Required views:
ZR1 complete side wheelbase anchors and lower oblique macro; Camaro
actual passenger look and focused selector close during a real shaft
stroke; Aston near-axis and shallow front three-quarter; MC passenger
look and driver instrument detail with wheel and the windshield
boundary. Compare unrelated parts too, not only changed image crops.
Match source-pose uncertainty explicitly; do not stretch an app change
to force a metric. Mesh apertures must not overlap, hood/collar cannot
hit wheel/hand/tyre envelopes and no whole-cabin light leaks should be
hidden by crop. New geometry is not publishable until native gates clear.

Treat these as comparison bands, not numbers adjustable to pass a build:
- ZR1 side: after hub rescale, check the fork's two extent stations and
  throat apex; flag if either tip differs from the reference by more
  than 0.04 of wheelbase or the lower intake collapses into a slot.
- DB11 near-axis: compare main grille/shell against 0.697 (working
  allowable band 0.669–0.725) and aperture height/width against 0.212
  (0.185–0.239). Retain a completely separate lower cooling slot.
- Camaro: require a fully seated opening and no light line through the
  shifter boot at the recorded positive or negative shift-stroke apex.
  Only compare trim sizes/angles in a genuinely matched camera; the
  two reference photos do not define OEM drawing coordinates.
- MC20: with the same near-driver wheel-plane parallax, score the
  active display and surrounding hood separately, not as one dark
  rectangle. Both must clear the spokes/rim and remain below the
  glass boundary. Do not treat a passenger/cropped frame as direct
  evidence that the entire driver's display was visible.


Run `python tools/road_r7_geometry_audit.py` for the independent math
gate. Median or isolated photos cannot replace the native checks. This
gate reports a positive 0.09363 normalized conservative ZR arch margin,
0.03843 AMR aperture interval separation, 0.1693 cm conservative static
gaiter/animated shaft margin, and >5.20 cm near-wheel MC brow design
margin. It does not claim all combined cockpit/hand or collision states.


### Next independent MC20 wheelhouse witness (not included)

In the short wheel-reference crop, bright body color shows through upper
spokes in both shipped and test images. Euro `FSkin::Arch` moves the
painted shell but the assembly does not build a dark inboard arch liner
across that void. That source-level omission is a plausible cause;
validate with liner-only silhouette and placement before promotion,
not by muting body paint globally.

Existing Exact 3c291788 published-road tyre FFI sweep, 1,801 samples at
three ticks per sample over the first 90 s, seed 1812594824, car #18:
front inner transverse extent |Y| ≥69.686 cm and rear ≥67.200 cm;
front X is 100.321–169.679 cm mirrored by ±Y; rear is
−169.550…−100.450 cm; maxima Z 69.94/70.82 cm. A prototype liner at
inside Y≤66 cm front/64 cm rear and existing outer arch flight over
Z~72 cm avoids this sampled envelope; this alone is not proof without
a real full steered/contact case and upper rim/quarter capture. Keep
brake assemblies, tyres and newly fitted carbon sill unchanged.

### Authored installation angle versus photographed chord

The Camaro selector bezel plane rises 0.243 cm per forward centimetre,
so the fitted surround is pitched 13.66 degrees above the local X/Y
floor plane. The MC20 boresight plane displaces 0.073 cm forward per
centimetre up, so the authored face leans 4.18 degrees from vertical.
These are measured **model** angles, not factory drawing dimensions.
The off-axis cabin photographs and noncoplanar reference features
do not justify calling these factory 3-D mounting angles.
