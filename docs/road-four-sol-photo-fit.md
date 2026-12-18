
# Four ROAD road cars: part geometry fit and acceptance

This pass matches the exact target trims, not the closest namespace or the
ordinary base car. Numeric values from photos below are **2-D projections**,
not CAD dimensions. Fit the mounting surfaces, then independently validate
both the slit/opening and the extrusion or lens depth from an oblique view.
Do not estimate an unseen duct depth or cross-section from a frontal photo.

| Car | Target | Body hard points, cm (length / width without mirrors / wheelbase) |
|---|---|---|
| ZR1 | 2025 C8 coupé, ZTK carbon aero package | 472.2 / 202.5 / 272.3 |
| 1LE | 2024 ZL1 coupé, 1LE Extreme Track, 6-speed manual | 483.1 / 190.5 / 281.2 (2024 Chevrolet dealer-order nominal ZL1 envelope, before optional aero projection; 190.2 in = 483.1 cm; the guide labels wheelbase 111 in while its metric entry is 2812 mm) |
| DB11 | 2019 V12 AMR coupé (not base V8 or Volante) | 475.0 / 195.0 / 280.5 (length includes plate plinth) |
| MC20 | 2022 Nettuno coupé (not Cielo or GT2) | 466.9 / 196.5 / 270.0 |

## Primary sources by view

- **C8 ZR1:** [Chevrolet specifications and ZTK/thermal layout](https://news.chevrolet.com/newsroom.detail.html/Pages/news/us/en/2024/jul/0725-zr1.html);
  exact ZTK [near-frontal 800 × 555](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_IMG_3411-07144.jpeg),
  [profile 800 × 532](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_334_v202508201245084-17076.jpg),
  [rear 3/4](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_334_v2025082012450842-17054.jpg)
  and [interior](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_334_v2025082012450851-17108.jpg).
  The front pose has a small roll/yaw. Width uses bare body, omitting the dive
  planes. The photograph cannot resolve actual extractor depth.
- **ZL1 1LE:** [2024 factory 1LE 6MT car, VIN suffix 118333](https://carsandbids.com/auctions/3RD5OjOR/2024-chevrolet-camaro-zl1-coupe).
  Front/rear/profile/cockpit photos in the first exterior and interior gallery
  slots, front image token AfH1wDC, rear G_n6_qB, profile TkNqRQd, cockpit
  l8hIHHV, manual-selector detail FVxybye. Unlike the included transmission
  option on a different exact-year photograph, this is the 6MT selected
  for the model. [Chevrolet's model-year announcement](https://news.chevrolet.com/newsroom.detail.html/Pages/news/us/en/2023/jun/0605-camaro.html)
  and [2024 GM dealer-order exterior drawing](https://www.autoevolution.com/pdf/news_attachements/2024-chevrolet-camaro-order-guide-reveals-four-new-exterior-colors-216742.pdf#page=129)
  give a second source for trim and the core body envelope. Wing, splitter
  and surround dimensions must still be checked against the exact 1LE photos.
- **DB11 AMR:** [Aston Martin specification](https://media.astonmartin.com/db11-amr-new-performance-flagship-of-the-db11-range/?lang=eng),
  exact-year dealer [front](https://www.astonmartinofgreenwich.com/imagetag/6141/11/l/Used-2019-Aston-Martin-DB11-AMR.jpg),
  [rear](https://www.astonmartinofgreenwich.com/imagetag/6141/5/l/Used-2019-Aston-Martin-DB11-AMR.jpg),
  [profile](https://www.astonmartinofgreenwich.com/imagetag/6141/2/l/Used-2019-Aston-Martin-DB11-AMR.jpg)
  and [centre stack](https://www.astonmartinofgreenwich.com/imagetag/6141/24/l/Used-2019-Aston-Martin-DB11-AMR.jpg).
  Independent [Aston AMR press gallery](https://media.astonmartin.com/db11-amr-uk/?lang=eng)
  has an opposing on-road front/rear holdout. Licence plate masks some of the
  grille in that holdout; use the unplated dealer front to trace the mouth.
- **MC20:** [Maserati's Italian factory catalogue](https://www.maserati.com/content/dam/maserati/international/catalogues/it/Maserati_MC20_Digital_Flyer_IT.pdf)
  p. 1 nose, p. 3 open-door profile, p. 5 cockpit.
  [Maserati model gallery and technical data](https://www.maserati.com/jp/ja/models/mc20)
  supplies closed side, straight rear, lamp macro, instrument panel, seat and
  separate pedal/selector views. Rear orange studio gallery is centred but
  higher than the front shot. Max width excludes mirrors, not wheel-arch shadow.

No OEM/dealer reference images, branding texture, or licensed meshes are stored
in the source tree. Model shape is procedural. The pictured AMR dark lens
housing, 1LE brushed wheels and real reference upholstery represent specific
factory or fitted options, not mandatory colors for every in-game entrant.

## High-risk measurements and what they drive

Coordinates below are taken on the uniform study canvases: ZR1 800 × 555
(front) or 800 × 532 (side); Camaro 1150 × 767 (directly scaled from
1500 × 1000); MC20 front 1000 × 563 (PDF raster), MC20 rear 1150 × 647
(uniformly scaled from OEM 1500 × 844); DB11 front/rear on full dealer 1320 ×
880 / 1405 × 937 canvases. Original JPEG or trimmed borders are not stretched
to match. Hand marking tolerance is roughly 3–5 px for front edges and
larger on dark/indistinct points. Angles computed from named chords, not
true normal vectors. No EXIF intrinsics were available in these public exports.

| Photo and anchors (x,y from upper left) | 2-D measurement | Consequence in the revised mesh |
|---|---|---|
| ZR1 front body span ~53–749; center mouth widest ~217–590, central lip 345–434 | mouth width ~54% of front body, center height ~13%; single grille flanked by two higher lateral outlets | U half-span .527→.539 after forming, V top .571→.786 from common skin; smooth projected V contour rather than three low blind ovals |
| ZR1 lamp outer to inner left (89,191)→(215,280), right (687,176)→(570,272) | ~35° and ~39° descending toward the nose centre; combined projected spread shows perspective/roll discrepancy | maintain symmetry in vehicle coordinates and extend deck-lens lateral half-span .176→.190; keep hardware seated inside the fender, not a pasted light |
| ZR1 profile front/rear hubs (199,324)/(624,323); A-pillar bottom to upper tangent (258,242)→(350,200) | profile 272.3 cm across 425 px; A-pillar chord ~25° | compare with independent profile/cockpit corrections; angle is a target, not depth computed from this image alone |
| Camaro front no-canard width x78–1078, lower grille top x302–856, widest x274–889, lower x324–830 | lower mouth 55%, 62%, 51% of body width at three distinct levels; visible single circular projector per fender | widen and taper aperture (half-span .554→.619 after forming); single outboard projector, inboard reflector, bent light guide, no two-projector generic insert |
| Camaro front headlamp upper chord left (130,350)→(308,368); right roughly (1026,352)→(849,374) | ~6–7° apparent fall toward centre, tapered inner throat | measured chord informs signed profile; slit and corner lenses have separate real returns |
| Camaro rear width x135–1010, four outlet centers x284,341,814,869; outer lamp span ~171–286 and ~863–975 | separate pairs, with center offsets approximately .53/.66 of half-width; lamps ~13% of body width each, neutral/smoked lens at rest | align cutouts and pipes to wider genuine openings now at U .626 rather than .715; correct inboard/outboard lamp sizes and use a neutral polycarbonate separate from the brake-light guide |
| Camaro profile hubs (298,477),(996,470); windshield side chord (651,259)→(782,330); cockpit actual wheel/gauge and shifter | ~29° chord after approximate hub-line roll normalization; wheel sits under the pair of binnacle dials; console visibly has short, upright 6MT lever | compare silhouette independently of frontal 1LE aero; do not inherit an automatic selector from MY24 reference A |
| DB11 front body x348–966, grille x451–878, near center y552–638; lamp left x377–481 | grille ~69% of body width; physical lens projects ~17%; lower chin spans centre and rises at outer tips | widen horseshoe outline, expose one continuous lower chin, fit lens trailing/leading station bands to diagonal sweep |
| DB11 rear body x393–1048, outer light right ~1018, off-axis OEM rear also confirms lamps draw thin ends toward central deck | lights curve inward rather than forming a full-width LED strip, dark exhaust in broad triangular black trim | extend inward contour taper, narrow real segmented emitter to .40 cm model radius instead of broad red insert and regress-check rear tube clearance |
| MC20 front x290–712, center mouth x379–623 y381–443, outer intakes lift to y382 near x324/x682 and descending inboard toward y429 | central aperture width ~58% of body; vertically comparable outer intakes, not sliver slots; left lens diagonal x311→354, y293→355 | lower-center vertical lip y, grow side apertures toward the fender and give them smooth returns; larger lens outline with outboard taper, physically separated bonnet gills |
| MC20 rear x299–853, lamp inner x477/674, outer ~313/839, exhaust centres ~488/659 at y480 and diameter ~27 px | upper tail guide sweeps ~6–9° down toward the centre, secondary crescent distinct; exhaust centres ~31% of half-width from center and low in diffuser | correct circumferential lens spans and separate dual guides, inward/downward exhaust seat (U .49→.365, V .397→.245); circular-looking paired bores in the lower cut |

## Sanity checks and limitations

- GM draft and new contour functions sampled at **4,096 angles per aperture**.
  The old compound UV surround crosses a neighbouring tile for each ZR1 rear
  vent (−0.120 in local normalized U), 1LE exhaust (−0.023), and 1LE front
  corner lens (−0.00139), plus two touching inner rear lamps. Because a
  quadrilateral strip extends past its owning slot, it can fold back over the
  skin. Separating the row boundaries and fitting shaped lips removes all
  eight invalid/touching cases. New minimum signed tile margin: +0.0090. These
  are fractions, not centimetres.
- Check the independent upper bounds and lower bounds for European ducts and
  lenses at **8,193 shared stations**. Each pair leaves a positive nested
  gap. Smallest DB11 cooler/mouth clearance is +0.0500; MC20 +0.0701 in
  bumper-height fractions. Tail/diffuser and lamp/bonnet-vent checks also
  pass. Test does not qualify all projection angles, front-wheel swept
  space, or threaded pivots.
- Original camera pose/intrinsics, variable ride height, under-skin
  components, optic scattering, colour and finish across different lighting,
  and full truly three-dimensional tolerances are not determined by the
  public references above. Do not label a stand-in image as a measured
  production screenshot. Before describing the result as desktop-verified,
  capture the exact version's front/rear/side/cabin (including headlamp
  off and soft brake-light state) and check geometric seam/glass/crew
  occlusion, independent oblique views and the installed shortcut build.

## First native build witness and the following corrective

A Windows DX12 native view from the development candidate, not the desktop
shortcut, was captured at 1920×1080 in a ROAD event. Its side/rear/axial
front/cabin views falsified a "photo-real" claim even after the aperture-fit
pass. At the axial views, ZL1's lower mouth was approximately 62% of the
projected body width (reference ~62%) and the C8 central mouth ~54% (reference
~54%). But those ratios did not cure the long straight shadow boundary along
the whole bonnet/face join. In the closest pair, MC20's grille was still
approximately 62% against the catalogue's ~58%; camera perspective was not
fully solved so this is an apparent residual, not a machining offset.

- The native images reveal an approximately hard tangent break at the common
  bonnet/bumper/side boundary. All four now evaluate one pressed corner
  mapping, with variant-specific front/behind longitudinal nominal radii
  (ZR1 20.8/19.2 cm; 1LE 15.7/18.6 cm; AMR 25.5/20.2 cm; MC20 24.8/21.9
  cm). Those are mesh parameters selected against the curves, not OEM claims.
  As a synthetic sanity test, aligned derivatives on a simple surface with
  the same operator cut an 82° joining angle to <0.05° (101 stations in the
  central 80% of width per car). This does not substitute for inspecting
  mesh illumination in the after-capture.
- ZR1's [near-axial Chevrolet-supplied studio photo](https://hips.hearstapps.com/hmg-prod/images/2025-chevrolet-corvette-zr1-104-66a1570f6f1e3.jpg?resize=1250:*)
  and [Chevrolet's high centred rear view](https://news.chevrolet.com/content/dam/Media/images/US/Vehicles/Chevrolet/Cars/Corvette_ZR1/2025/Product/chevrolet-corvette-zr1-coupe-005.jpg)
  show two continuous rear cassettes with two guides each. In the 1250×833
  studio canvas the painted body spans x208–989, the left housing x234–427
  and the four pipe centers x520, 573, 625, 681 at y~570. That is ~25% of
  body width per housing, not two boxes per side, and pipe centers 7% and
  21% of rear half-width from the centre. Match the lip/chrome shape, not the
  lit appearance. This revision uses two seated common cassettes with split
  internals, a real taller textured valance, a recessed licence well, and
  Ø10.24 cm grouped pipes in a larger shared opening. The forming work also
  removes the near-vertical 1LE rear shoulder and undertray corners witnessed
  in the first native side images.
- DB11 and MC20 front light carriers appeared to be exposed chrome plates
  on the first render. Keep the separate cover and fit the dark housing,
  tiny separate radii of the reflectors, and a recessed unlit guide. The
  daylight render should not resemble a powered light. Red brake channels
  remain independent.
- Do not conflate the native test executable with the user's installed
  version. A later native pair must explicitly witness exterior continuity,
  steering and windshield/cowl clearance, plus the exact eventual shortcut
  image. Until then the second set is a candidate, not final acceptance.
