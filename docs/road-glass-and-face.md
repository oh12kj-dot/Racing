# ROAD SPORT: separating the glazing and sheet-metal tools

The car bodies used by 526a9c77, 7f062eb1 and 45261593 were identical.
This pass changes only the nine ROAD bodies; not the simulation, vehicle
data, grid, camera, material opacity, or driver rig. These are original
unbadged approximations, not manufacturer meshes or photogrammetry.

## Reproduce

Run the following on **each** package, with a different empty destination.
The root executable, not an editor preview, renders the captures.

    py tools/road_finish_ab.py PATH_TO_WINDOWS_PACKAGE FRESH_OUTPUT --body-audit

At seed 1812594824, seek to one second and pause. The existing 57 catalog
views are unchanged. The new option appends square front and rear views for
cars 1-5, for 67 in all: 45 exterior (five per car) and 22 from the in-car
camera. Check the output raster, camera logs and labels (the family
number is *not* a car number). Review side glass at native resolution, not
just in a thumbnail. Use the original --catalog for the historical 57.
ROAD is dry; the game mode explicitly clears rain for this race class.

## What was wrong

* A fender crown, a recessed hood, and a glazing flange are different
  surfaces. On seven cars the lower edge traced local highlights and
  troughs on the hood. Several upper edges curved the wrong way in plan.
  Fit a smooth, model-specific cowl and header to the deck; use those
  same boundaries for pillars, trim, glass, inside returns and wipers.
  The 4S and R35 previously had straight ends and a bulge in the middle;
  use full-width curved rows with continuous normals instead.
* From a grazing side view, the two-sided screen visibly overlapped itself
  in alternating triangles. Submitting transverse rows in painter's order
  restarted this artifact at each row. Draw consecutive strips outwards
  from the centre instead. It does not require opaque glass, a hidden
  cabin, a changed camera or more triangles on the S650 test case.
* A common rounded hood-to-nose transition and inflated radiator/lamp
  surrounds overwhelmed the cars' distinct front elevations. Recut the
  lamp seats, grille borders, corner returns and hood turn-down separately.
  Use rays through the same aperture for metal and optics, not different
  chord distributions. Measure deck tangents in distance rather than
  station index on the 4S/R35. On the FL5/ZN8 use bands clipped at the
  lip so the shape of the tyre opening does not crease the upper sheet.

## Reference checks

Follow the [axle registration and source list](road-axle-buck.md). In a side
elevation match axle centres before reading the upper silhouette. Use one
scale on true elevations (G87, 4S, ZN8); for photography normalize vertical
hub-to-roof distance separately, as perspective and camera height vary.
Confirm the front with another angle; do not match perspective by stretching
the wheelbase. No press photograph is distributed with the app.

1. [GR Supra A90](https://global.toyota/pages/news/images/2019/05/17/1300/20190517_01_03.jpg):
   [profile](https://global.toyota/pages/news/images/2019/05/17/1300/20190517_01_20.jpg).
   Raise the nose, widen its corners, separate 2 x 3 modules and side vents,
   angle the centre divider and taper the two outer intake returns.
2. [Z Performance RZ34](https://usa.nissannews.com/en-US/releases/2023-nissan-z-exterior):
   taller hood end, almond lens, shorter quarter and steeper windscreen.
3. [Mustang GT S650](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:90e46266-9516-4cef-9fe7-f7821eab0b04/as/2026_Mustang_05_orfy.webp):
   level the nose and raise the lamp band; resolve the corners of the
   grille. Later GT photos and an auxiliary profile with different aero
   are *not* exact MY24 GT trim references.
4. [M2 G87](https://newsroom.bmwgroup.com/apac/the-new-bmw-m2):
   wider twin inlets, less rounded lamp outlines across the shoulders.
5. [718 Cayman GTS 4.0](https://newsroom.porsche.com/en_US/model-range/718/718-cayman-gts-4-0.html):
   follow the low bonnet and the separate crown of each front fender.
6. [R8 performance quattro](https://www.audi.com/en/images/album/audi-r8-coupe-v10-performance-quattro-until-2024-1983):
   [dimensions](https://www.audi.com/en/publications/dimensions/dimensions-r8-coupe-performance-1448/download).
   Return the front corners behind the lamp blades; keep clearance between
   the side air curtain and the cooler.
7. [GT-R Premium R35](https://usa.nissannews.com/en-US/releases/2024-nissan-gt-r-press-kit):
   slope the upper reflector pocket, roll the bumper and support the rear
   plate corners. The [T-spec profile](https://www.nissanusa.com/content/dam/Nissan/us/vehicle-brochures/2024/2024-nissan-gt-r-brochure-en.pdf)
   and Skyline Edition photos are only guides to the shared shell.
8. [Civic Type R FL5](https://www.honda.co.jp/CIVICTYPE-R/webcatalog/design/):
   carry the straight lamp blade into the nose and separate the side inlets.
9. [GR86 ZN8](https://global.toyota/en/album/images/36247827/):
   [elevation](https://global.toyota/pages/news/images/2021/10/28/0900/20211028_01_14_en.jpg).
   Raise the nose and the inner tip of the swept lamp; taper the grille.

## Mesh checks and limits

A local double-precision probe ran the same shell, canopy, fascia, cabin
and lower return builders. For a half-row at the windscreen foot, subtract
the best-fit height a + b*y² and measure the range of residuals (cm):

| Family | Before | Now |
| --- | ---: | ---: |
| A90 | 2.755 | <0.001 |
| RZ34 | 2.863 | <0.001 |
| S650 | 3.487 | <0.001 |
| G87 | 2.260 | <0.001 |
| 982 | 2.811 | <0.001 |
| 4S | 0.006 | 0.001 |
| R35 | 0.006 | 0.002 |
| FL5 | 1.334 | 0.025 |
| ZN8 | 2.000 | 0.029 |

This tests local ripples, **not** absolute accuracy against a real car. It
does not detect a flat screen, which is why plan curvature and actual
renders matter too. The nine exterior meshes including mirrors changed in
extent by at most 0.10 cm in length, 0.43 cm in width and 0.09 cm in height.
The A90 outboard cover height range changed from 47.2-63.2 to 51.0-68.6 cm;
the S650 range from 56.6-69.7 to 62.9-74.6 cm. These are model dimensions,
not surveyed lamp locations. The original plate-free proportions, detailed
lamp internals and small edge radii still differ from photographs.

Mesh cost, one of each shell including its built-in cabin, glazing and
lens covers (excluding wheels, dynamic drivers, tags and other actors):
1,474,808 to 1,476,608 triangles (+0.12%). This is not an FPS benchmark.
Cabin vertex and triangle counts and connections are unchanged. The parts
that attach to the moving seams are refitted, not bit-identical; one tiny
triangle on each 4S/R35 inner return changes order to follow its normal.
All tested glass indices were valid, normals finite, winding consistent,
and UV counts matched the vertex counts. Camera visibility and visual
agreement must still be judged in Shipping, not from these counts alone.
