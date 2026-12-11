# Aoyama scenery pass: terrain and vegetation

Visual references: [Sportsland SUGO official course photography](https://www.sportsland-sugo.co.jp/course/c-racing/) and the [SUPER GT circuit guide](https://supergt.net/circuit/sugo). The reference shows banks with overlapping tree crowns, stepped forested hills rather than uniformly visible isolated trunks, and a visual separation between cut verge and rougher growth. This is a visual language for fictional Aoyama, not a transfer of SUGO geometry or a claim that it is the same circuit. No source photograph is packaged.

- Replaced single cones and spherical trees with asymmetric smooth canopy lobes and bent stems. Distant models use 6 sides, 3 latitudes and shared vertices; foreground models use 10 sides and individually stepped branches. Closed visible foliage is one-sided rather than doubling its triangle indices. Tree choices and spatial placement are deterministic.
- Replaced four flat material buckets with a UV-based turf material and smooth vertex gradient. Light/dark vegetation and subtle buff exposed ground derive from independent deterministic coverage and slope; the grass material filters metre/decimetre-scale variation before it aliases in a long-lens or moving shot.
- Add restrained height variation only beyond 155 m from the nearest route points. This touches only the existing visual terrain representation, not the authored track, walls, collisions, cameras, car simulation, or replay telemetry. Closed woodland still avoids primary camera locations and marshal hut pads by design.
- The stock-track preflight projects roughly 2,009 background trees with 229,442 foliage triangles in that pass and a nearest background-center distance of 76.15 m. This is a procedural prediction; report actual final-package counts and measurements separately.

Cooking: run `tools/ue_python/build_aoyama_ground.py` in the staged Unreal editor before cooking its existing always-cook Materials directory. The previous material remains a fallback, but plain fallback grass must not be mistaken for a successful new material cook. Use `-SimAppLandscapeReport=` and check `vertex_gradient_turf=1`; the report's CSV captures audited foreground belt placement. Capture unchanged camera viewpoints `woodfast`, `woodinside`, `woodridge` and `woodstands` for look comparison.


## Summer canopy refinement

The first cooked render showed larger but still uniformly shaded crowns and isolated
trees on the pale hill behind the workshops. The canopy material is opaque:
two filtered world-scale leaf clump patterns perturb color and normals without
alpha overdraw. Mid/far views return to the coarse shape. Cook
`tools/ue_python/build_aoyama_canopy.py` in the same editor before the final build.
The dedicated mixed-woodland belt follows the land beyond the workshops with a
darkened woodland floor. The nearest clearing is deliberately left open rather
than filling the paddock with trees. Offline placement predicts approximately
190 separate stems and about 119 within the horizontal field of view of the
former `on` screenshot; it is not a rendering or speed claim.
