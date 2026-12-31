# 296 GTB / Camaro actual low-seat contact, 2026-12-30

Recovered native frames car20 Ferrari 296 GTB (frame362) and car22 Camaro (frame269) in `runtime-road-bounded-reach-actual`: report hard/wheel/cushion0, seat4 26/75 triangle-pair intersections. Do not classify pair count or symmetric local plane span as penetration depth.

Source `RoadCarGrid.cpp::MeasuredLowSeat` creates a closed, 2.2cm back panel shown upholstered Fabric on front, Hide rear, from `Road296LowSeat.inl` and `RoadCamaroLowSeat.inl`. Reconstructed each exact 2388-triangle panel; actual raw skin reproduces native 26/75 pairs, every crossing on front Fabric, rear/cap/cushion0. There is no separate mount in this actual seat4 mesh; other hard cabin components remain native zero.

Reuse M2 exact signed surface projection: all positive front overlap polygons, including enclosed parts, over each disjoint seat-front triangle YZ projection. Solve seat/body affine X-plane difference; greatest positive X difference over convex overlap is conservative upper bound for penetration along facet normal. Compute perpendicular plane depth and exact polygon union area, scaled to each front facet. Entire front panel checked, not just the intersection points. Actual posterior support proximity surface area uses complete body triangles with all three vertices within .3cm of front upholstery in central posterior 26cm width, not force/pressure simulation.

| Actual frame | Front pairs | Max signed X depth cm | Max perpendicular cm | Positive front surface overlap cm² | Actual near support cm² |
|---|---:|---:|---:|---:|---:|
| Ferrari 296 car20 frame362 | 26 | .011451 | .011257 | .232713 | 338.387 |
| Camaro car22 frame269 | 75 | .064336 | .062099 | 3.584800 | 986.303 |

Both depths within original DRIVER-PROMPT 0.3cm allowable specified body/seat overlap, no through to rear panel or hard geometry. Classify as shallow allowed fabric/clothing overlap with substantial measured support, preserve existing shape. Do not claim all-frame zero crossing or physical material compression. No UE/native builds or source modifications.

Diagnostic `tools/diagnostics/road_296_camaro_actual_lowseat_depth_area.py`; project-local proof `target/driver-redesign-20261229/road-296-camaro-actual-lowseat-depth-area-proof.json`, all_pass=true.
