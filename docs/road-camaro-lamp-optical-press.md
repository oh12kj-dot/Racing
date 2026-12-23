# 2024 Camaro ZL1 1LE: physical optical housing and signature

> 2026-12-23: この部品は写真から起こした新しい外装（`tools/road_sculpt`、`RoadSculptCamaro.inl`）に置き換えた。以下は旧版の記録で、`tools/audit_camaro_optic_press.py` も削除した。

Variant: unmodified 6MT VIN 1G1FJ1R69R0118333. See the same-car axial, oblique, and opposite-side original photographs in [previous fascia study](road-camaro-formed-fascia-r8.md). Source geometry only; no claim of a delivered application or complete vehicle match.

The formed 1LE fascia still produced a smooth oval of steel with a brow climbing toward the grille, the opposite of the photographed opening. Native front at 1920×1080, measured inside the middle 60% of each top edge: both game lamps about −4.9° in outboard-to-inboard coordinates; photograph +3.6° (screen image y down). The production correction uses a 19-station trim perimeter and a separate 13-station integrated guide. The upper surface, return walls and cover share the same cut; the bright continuous ring is replaced with dark graphite. There is still one projector per housing and an inner reflector, no bumper DRL or duplicated projector.

Run python tools/audit_camaro_optic_press.py. The measurement uses the same sheet/camera and generates the exact 80 rim vertices/12 panel intervals per side. It tests every projected panel winding, every guide knot relative to its housing, and third-view gross side extent. The first square-domain ray connection produced inverted triangles near the brow; matching normalized lens rays to physical host tile fixes this. Smallest normalized margin to adjoining hood panel 0.005; all 3,840 triangles across both painted returns have positive sheet area.

| Metric | Previous | Candidate |
| --- | ---: | ---: |
| Axial brow angle (photo about +3.6°) | −4.90° | +3.51° |
| Axial contour RMS, absolute / shape-only | 10.75 / 5.98 px | 9.29 / 0.90 px |
| Oblique contour RMS, absolute / shape-only | 8.56 / 6.30 px | 7.61 / 3.09 px |
| Axial centerline of guide | 16.17 px | 6.27 px |
| Visible lower guide in low forequarter | 11.70 px | 7.77 px |

Working reference frames are 800×533 front and 1042×695 oblique. These are photographic projections, not CAD tolerances. Absolute means registered camera and no per-lamp shift; shape-only rescales the opening's bounding box. The second photo's older gross bounding box had already informed the base press; its finer contour and guide give additional cross-checks, not a fully blind vehicle test. The third grazing view only limits shape longitudinally: outer graphic extent old 29.5–48.7, new 28.6–50.0, visibly around 39–62 px; this is still imperfect and is not a third confirmation of head-on angular accuracy. The residual absolute location, corner depth/grazing visibility, projector optics, complete vehicle appearance, and native replay comparison remain open.
