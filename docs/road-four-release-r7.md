# R7 native verification: Corvette, Camaro, DB11 (staged)

This branch stages the three passed art changes on `307764ad`. It is not
an installed build. The separate MC20 brow experiment did not pass and
is deliberately not present. The original resource links and landmark
criteria are in [GM pre-fit measurements](road-metrology/gm-reference-fit.md),
[Camaro passenger fascia notes](road-camaro-passenger-fascia.md), and the
[EU reference notes](road-db11-mc20-reference.md).

Native exact QA `b257800b` compiled and linked in UE 5.8; its
`-SimAppSolRoadR6` switch restored the prior source geometry on the same
binary. 12+12 1920-by-1080 renders used the same seed (`1812594824`), car
slot, custom pose, target, focal length, raster and pause timestamp on
both sides. One camera inside the MC20 helmet was retained in logs but
rejected as evidence. There is no performance or release claim here.
Measurements below are hand read from frozen images, with pixel/grid
rounding rather than laser data. An unknown true surface distortion is
not resolved merely because the corresponding chord passed.

| Part | Comparison / result |
|---|---|
| ZR1 ZTK side scoop | Same-trim source front/rear hubs x204/632, opening tips x429/583. Normalized center-to-center points .526/.886. Native near-side hubs about x448/1480 and tips x993/1356 give .528/.880, both within 0.04 of WB. The falling throat stays visible both forward and rear three-quarter. The 98 cm outer chord was inferred from the 2723 mm wheelbase; actual unobserved duct thickness is not OEM-known. The photographed carbon inner finish is darker than our sunlit wall. |
| Camaro passenger side | VIN-matched manual dashboard reference. The physical recessed air aperture and new shaped passenger panel stay connected to dashboard at seated view. This does not validate the entire dash, stitching, or seat geometry. |
| Camaro 6MT gaiter | Actual first 1-to-2 shift frame 858 and peak animation frame 871 (14.516667 s). New opening reads as an installed oval alloy bezel with separate leather folds; there is no bright opening or detached ring either at rest or during the observed grasp/stroke. The existing selector pivot and hand motion are untouched. Approximate 13.26 x 17.28 cm modeled opening surround at X -2.05/Y +1/Z near 59 cm with the 13.66 degree fitting plane (authored, not a measured factory slope). Conservative sampled shaft clearance >0.1693 cm. |
| DB11 AMR frontal grille | Same-VIN frontal photo opening/body .697 and opening height/width .212 (working comparison). Render same-axis contour by hand approx .745 -> .720 and .178 -> .222; both candidate values are in the registered .669-.725 and .185-.239 bands respectively. Six pressed bars visible at axial and 3Q. The lower cooling opening remains separate, and upper lamps and passenger dashboard control retained. Exact factory depth/lamp optics not inferred. |

The distinct provisional MC20 shape had safe modeled physical steering
rim clearance, but the upper hood crossed the wheel outline and the
factory gauge hierarchy was not recovered. The pass must be rechecked
with real seated and forward-of-helmet views, not declared similar
based on the more polished outline alone.
