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
