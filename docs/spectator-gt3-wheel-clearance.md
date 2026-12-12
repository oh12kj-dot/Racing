# GT3 visual wheelhouse fit

The replacement fender shells are authored at each real model's simulation
wheelbase. The spectator originally scaled neutral 2.75 m body assets to the
physical wheelbase at runtime. Using that same runtime scale on the fitted
physical body without normalizing it at import shifted the arch centres
relative to the independently positioned hubs. Flare had 111 mm per axle;
Ridge was 89 mm in the opposite direction. The import now applies 2.75 divided
by the exported wheelbase to the fitted exterior parts, before the existing
runtime conversion. It deliberately leaves the original cockpit and wheels
alone.

The fender shell accounts for simultaneous steering and suspension travel.
The outside shape is still sculpted individually; the inner return, cowl and
sill flange have room for the front wheel to turn, and the diffuser plate and
fins open up only after they clear the rear tyres. No sim setup, tyres,
suspension, hub placement or visual ride height is changed. The optional
placeholder dashboard flagged on the Ion source GLB is disabled by
`FGT3Cockpit::Bind`, which uses a separate procedural cockpit in Shipping.

Generate the physical GT3 GLBs and their summary manifests with
`tools/blender/build_vehicle.py` against the five installed GT3 vehicle specs.
With `RACE_GT3_OPENINGS_DIR` set to that output and `RACE_GT3_WHEEL_FIT=1`, run
`tools/ue_python/import_gt3_openings.py` against the current content workspace.
Re-cook both maps; retain the existing compiled viewer and sim DLL.

Run the static and dynamic mesh regression against the generation directory:

    blender -b --python tools/blender/audit_wheel_clearance.py -- --glbs OUTPUT --specs assets/vehicles --helper tools/blender --out wheel-clearance.json

The qualified release checks 20 nominal tyres and 840 poses across the five
families, including ±0.5 rad front lock and 36.9–38.4 mm max bump. The BVH
audit found no exterior intersections. Separately verify the 24-car packaged
viewer and take matched side/close-up screenshots. These are sampled geometry
checks, not continuous collision guarantees or race-physics changes.
