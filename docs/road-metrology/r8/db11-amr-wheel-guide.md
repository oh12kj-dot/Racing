# 2019 Aston Martin DB11 AMR: steering assembly, R8 follow-up

Separate, unreleased cockpit proposal. The grouped R8 exterior native question
should be tested independently at 37cb471e; the wheel is not in that A/B.

## Evidence and datum

[Exact-trim, same-car near-axial photograph 22](https://www.astonmartinofgreenwich.com/imagetag/6141/22/l/Used-2019-Aston-Martin-DB11-AMR.jpg)
is the main measurement (1320 x 880 source pixels).
[Opposite three-quarter photograph 13](https://www.astonmartinofgreenwich.com/imagetag/6141/13/l/Used-2019-Aston-Martin-DB11-AMR.jpg)
is held out for silhouette/material/placement; [side photograph 15](https://www.astonmartinofgreenwich.com/imagetag/6141/15/l/Used-2019-Aston-Martin-DB11-AMR.jpg)
shows the wheel depth and position relative to the console and driver seat.
These exact-VIN sales photographs disagree with the old DB11 mesh's segmented
rim, two round lower braces, and ball-like horn pad. On the installed geometry
captured as m3_db_source_19, the front 52 discrete rim segments leave repeated
visually apparent gaps and edges under the same broad daylight highlighting.
The adjacent controls look like round rods instead of one tapered module per side.
The held-out photograph shows one nearly continuous carbon yoke below the
pad, and shows the top carbon portion aligns with the overmold, not atop it.

Rim span in photo 22: x231..1148 (about 917 px). Major edge picks uncertainty
roughly 4–12 px; this is a near-plane relative guide, not a camera-calibrated
factory hand-wheel diameter or thickness. Both photos are the same physical
car photographed from different open doors; no image or texture goes in source.
Scope deliberately fixes the authored centre, palm radius 16.25 cm, spline roll,
arm target, pivot, column location, instrument cluster clearance anchor and
driver reach. No source proves an absolute sub-centimeter cockpit dimension.

| Landmark (photo 22) | Source picks | Approx ratio to visible rim width | Old model | Candidate |
|---|---|---:|---:|---:|
| Horn pad outer width | x480..920 | 0.480 | 0.418 | 0.489 |
| Horn pad outer height | y280..692 | 0.449 | 0.402 | 0.456 |
| Horn pad centre below rim half height | y486 vs y439; rim extremity cropped 0–8 px | +0.051 | −0.016 | +0.031 |
| Outer thumb interface vs centre | x326,left; x1058,right vs x697 | 0.395 mean | no shaped thumb face | 0.394 face + roller/well |
| Top carbon/grip break | x397 and ~1002 around y91 | ~0.660 total | absent | ~0.617 (gradual 8-degree band) |
| Lower spoke neck | x611..766 around y699 | 0.169 | two legs, no common neck | ~0.157 one trunk |
| Lower spoke face before curved rim | x520..864 around y798 | 0.375 | two legs, no common face | ~0.363 |
| Inboard centre grooved rim crossover | x225–318 and x1068–1150 in grip neighbourhood | 0.095 ±0.018 radial | ~0.081 | ~0.096 |

Rendered projection of the held-out side depth is still unmeasured. The model's
near-axis physical ratios are useful directional checks; small improvements
versus photo pick noise do not qualify it visually. The pad, rim and spoke
bounds are in the same local X/Y/Z frame. X is fore-aft (negative is toward the driver), Y is lateral,
Z=height, all local centimeters; the existing separate component is still
rotated with the runtime grip and arm contact point. The continuous 96 x 18
surface has periodic indices; carbon and suede are along the same vertices.
A rolled pad has adjacent machined and molded returns instead of a spherical
overlay. Broad thumb modules and a lowered single yoke are geometries.
MC20 keeps exactly its original ring, hub, rods, and materials.

The analytical section/index check found 1,728 vertices, 3,456 rim
triangles, and exactly two adjacent faces at each of 5,184 rim edges.
Both existing palm targets are 0.434 of the swept section radius (1.0
is the skin); nine yoke end points are 0.329–0.819, joining inside the
rim rather than outside. This checks local geometry, not skin and hand
placement in a lit, moving native cockpit.

Native pending: true occupied seated-driver 0 and high steering, passenger
cross-view and photo-13 opposite view; no new hand floating, silhouette clipping,
different sunlight transitions, no opposing-face loss; plus MC20 untouched
control. Gauge readout/screen mapping, dash/passenger fit and upholstery are
not changed by this specific patch. DB11 as a whole is not satisfied.
