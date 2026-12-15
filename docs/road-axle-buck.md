# ROAD SPORT: axle-registered body rebuild

This is a geometry change relative to `cb7b2c72`, not a claim of scan accuracy.
These are original, badge-free meshes. No manufacturer's picture, geometry or
texture is in the package. The existing mounting points, axles, tyres, vehicle
specs, simulation, driver rig, paint shader and cameras are retained.

## Method and findings

For each car, locate the visible hubs in the side view, de-roll the axis
through them, put the origin midway between them and make +X point towards
the nose. The two tyre radii need not be equal. Scale X by the specified
wheelbase and normalize the vertical span between that moving hub line and
the main roof (without the antenna). Read the hood, screen feet, headers,
peak and fall, boot break and overhang; use the other photographs to resolve
the plan-view taper, section crowns, door folds, quarter windows, wing and
bumper returns. A lit edge of a fender is NOT necessarily the hood centre.
Prefer factory elevations over an oblique, short-lens side photograph. Do not
move the axles to imitate perspective or copy optional trim from a comparison.

- The upper envelope of the initial cars was responding to a few height
  controls and wheel openings, pulling the surrounding sheet and glass into
  similar inflated forms. Seven bodies now use separate non-uniform Hermite
  curves for deck centre, wing rise and half-span. The 4S and R35 have their
  own side/deck and paired roof/foot rails. Side glass and posts are tied to
  measured body stations. Screen feet are shared between paint, glazing,
  masks and the surrounding frame, not simply laid over the old bonnet.
- Continuing each arch column from its nearly vertical ends up to the belt
  introduced long, skinny triangles across creases. On the first five cars
  the sheet now clips horizontal bands at the lip. The lip and liner keep
  their original shared boundary. Intake bores on A90, RZ34 and S650 now
  follow rays through the same superellipse, removing long centre chords
  (one on the Z was about 34 cm) without filling the air passage.
- The rocker and the lower rear return are different structures. Form the
  latter across paint, trim and undertray together, with its own rise on
  each car and inverse-transpose normal transport. Motion is bounded below
  the plate and lamp zones. The deformation has a strictly positive vertical
  derivative checked at compile time. No runtime per-frame mesh work.

### Reference register and actual corrections

1. **A90 GR Supra 3.0**: [production side](https://global.toyota/pages/news/images/2019/05/17/1300/rendition/20190517_01_20_W610_H407.jpg),
   [front](https://global.toyota/pages/news/images/2019/05/17/1300/rendition/20190517_01_03_W610_H407.jpg),
   [rear](https://global.toyota/pages/news/images/2019/05/17/1300/rendition/20190517_01_02_W610_H407.jpg),
   [US 3.0 archive](https://pressroom.toyota.com/album/2022-toyota-gr-supra/).
   More rearward canopy, distinct shoulder peaks, narrower quarterlight
   and a centre kick above the outer rear lamps. The launch RZ and US car
   establish common surfaces, not a single market's optional equipment.
2. **RZ34 Nissan Z**: [2023 release](https://usa.nissannews.com/en-US/releases/2023-nissan-z-press-kit),
   [profile](https://wieck-nissanao-production.s3.amazonaws.com/photos/02e849000e8d069d74e0512ed690e7b6c88ade86/thumbnail-720x404.jpg),
   [front](https://global.nissannews.com/en/releases/release-7649279cca9d786cbd5af90672202d0e/photos/10)
   and [rear](https://global.nissannews.com/en/releases/release-7649279cca9d786cbd5af90672202d0e/photos/16).
   Barrel bonnet, separated door shoulder, straighter roof fall, narrow
   black surround and rising black valance. Single opening, not the later
   split-front facelift.
3. **S650 Mustang GT fastback**: [MY24 dimensions, p.2](https://media.ford.com/content/dam/fordmedia/North%20America/US/2022/09/14/2024-mustang-technical-specifications.pdf),
   [GT front](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:90e46266-9516-4cef-9fe7-f7821eab0b04/as/2026_Mustang_05_orfy.webp),
   [rear](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:f9dc36db-faa7-4bb3-8d82-fbeeb89c1f9f/as/26_frd_mst_tld_17A2621.webp),
   [auxiliary S650 profile](https://www.guysgab.com/wp-content/uploads/2022/09/2024-Ford-Mustang_4.jpg).
   Use the GT dimensions, not Dark Horse. The Ford detail photos are later
   S650 images; the profile has different aero. Only the common roof, door
   and body proportions inform the side fit. Low blunt leading edge,
   swollen rear quarter, fastback and flatter upper wing line.
4. **BMW M2 G87**: [June 2024 press set](https://newsroom.bmwgroup.com/apac/the-new-bmw-m2)
   (front P90553540, profile P90553552, rear P90553550),
   [technical drawings, p.3](https://newsroom.bmwgroup.com/apac/download/55652e2a-1fb1-479a-a042-722bd446cddc/20260729132507770-940.pdf).
   Printed title: BMW Media information, 06/2024, “Exterior and interior
   dimensions. BMW M2.” No explicit MY on the drawing. Page 1 lists
   4580 × 1887 × 1403 mm unladen, 2747 mm wheelbase and 1617 / 1605 mm
   tracks. The 1705 kg DIN alternative corresponds to the six-speed manual
   (p.2). Following the low oblique photo alone made the rear glass land too
   early. The elevation supersedes that attempt: extended rear header,
   raised notchback, new quarter, squared blister and more upright nose.
5. **982 718 Cayman GTS 4.0**: [GT Silver Static 055 / 057 / 049](https://newsroom.porsche.com/en_US/model-range/718/718-cayman-gts-4-0.html).
   The low bonnet runs between high optic crowns. A short side window and
   rearward-curving intake sit below a long engine cover, not a saloon boot.
6. **4S R8 V10 performance quattro**: [factory elevations](https://www.audi.com/en/publications/dimensions/dimensions-r8-coupe-performance-1448/download),
   [front A192382](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74441),
   [flank A192393](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74452),
   [rear A192392](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74451).
   Move the screen foot from +94 to +124 cm, bring down the shoulder,
   re-sweep the side glass, blade and rear upper rail.
7. **R35 GT-R**: [MY24 kit](https://usa.nissannews.com/en-US/releases/2024-nissan-gt-r-press-kit),
   [brochure](https://www.nissanusa.com/content/dam/Nissan/us/vehicle-brochures/2024/2024-nissan-gt-r-brochure-en.pdf),
   [Skyline Edition](https://www.nissanusa.com/vehicles/sports-cars/gt-r/skyline-edition.html).
   Use the Premium-family body; T-spec side and Skyline Edition front/rear
   are comparisons, not a request for special-edition hardware. Move the
   screen foot +98 to +70 cm. Re-seat mirrors on the shortened screen's
   door return, sweep the outer lamp corner, raise the wing, lower the nose
   and keep the circular rear light lands.
8. **FL5 Civic Type R**: [Honda design photos](https://www.honda.co.jp/CIVICTYPE-R/webcatalog/design/),
   [factory profile](https://www.honda.co.jp/factbook/auto/CIVIC_TYPE_R/202209/P12.pdf).
   The old hood/cabin proportions and nearly vertical hatch did not match
   the five-door car. Move the front screen foot +63 to +94 cm, header
   −7 to +29 cm, hatch foot −208 to −180 cm. Shape the sill beneath the
   rear door, re-cut the fixed quarter window and seat wing uprights on
   the newly curved deck, not the glass.
9. **ZN8 GR86**: [Toyota launch photos and drawings](https://global.toyota/en/album/images/36247827/),
   [three-quarter](https://global.toyota/pages/news/images/2021/10/28/0900/003.jpg),
   [rear](https://global.toyota/pages/news/images/2021/10/28/0900/005.jpg).
   Use the standard shell, not the accessory GR aero kit. +59 to +77 cm
   screen foot, more compact greenhouse, higher front arch crowns and
   sculpted short ducktail.

## Shape and mesh checks

Side-fit diagnostic in cm-equivalent, before → after. At 10 cm longitudinal
intervals inside the registered span, compare interpolated upper landmarks
with the highest intersections of projected shell/glass triangles, excluding
separate wing/antenna where applicable. No side view proves the hidden half
of the car, or its physical accuracy to the precision of these numbers.

|Model|Stations|Mean absolute vertical residual|Total triangles, one QA assembly|
|:--|--:|--:|--:|
|A90|40|3.00 → 0.90|190352|
|RZ34|40|2.05 → 0.62|174892|
|S650|43|2.97 → 0.67|198864|
|G87|45|4.64 → 0.76|206982|
|982|41|3.00 → 0.70|198650|
|4S|42|4.86 → 0.76|235196|
|R35|40|4.50 → 0.72|270000|
|FL5|42|6.21 → 0.59|238490|
|ZN8|40|5.62 → 0.74|218906|

- Equal-car mean, 373 stations: 4.095 → 0.718 cm-equivalent. These are
  **fit** results, not independent 3D accuracy or a dimensional tolerance.
  Other views show why: two low-angle G87 shots give 4.61 → 3.26 and
  3.18 → 2.51, another 982 shot 4.75 → 2.30, and a second ZN8 elevation
  5.44 → 1.14. The forward R35 shoulder still differs by up to 5.8 in
  the fitted image. Source trim, ride attitude, projection and focal length
  differ. The lenses, wheel details, panel reflections and seams remain
  approximations, not a photogrammetric reconstruction.
- CPU check with production builders and an isolated math harness: 1,932,332
  triangles over nine sample assemblies. No nonfinite positions, zero-area
  triangles or invalid normals. Area of painted triangles whose absolute
  geometric-normal dot average shading-normal was < 0.55 fell on G87
  (68.66 → 1.40 cm²), S650 (53.12 → 9.62) and Z (27.47 → 0.04).
  This is a diagnostic for slivers and bad joins, not a global watertightness
  test. Some intentional trim breaks and small normal differences remain.
- Front aperture check on the 4S and R35: 1,508 matched interface edges,
  16 bores, no unmatched internal boundary on the tested faces. 604 sampled
  rear numeral rays clear of the body. Minimum sampled neutral helmet
  envelope to roof margin 4.79 cm on the 4S; not an animated-body guarantee.
- Clip the paint triangles to each generated wheel's axial slab, then test
  the radial distance on the clipped polygon, including edges and interior.
  36 locations, front steer −29..+29° in 1° steps, rear straight,
  ±2.8 cm heave in 0.4 cm steps, 16,200 poses. Inflate the wheel cylinder
  to cover half-steps in steering and heave. No paint intrusion measured.
  This does not test all trim, brakes, crash damage or body roll.

For native rechecks, use the Shipping bootstrap and the same frame, car,
venue camera, resolution and seed for each version. Use the catalog views
in `tools/road_finish_ab.py`; also check the remaining square front/rear
angles and alternate side slots where a wall obscures the near sill.
Only compare game images to game images as a same-camera pair. Actual
photographs and elevations are the separate reference set above.
