# Flush-seated GT3 tail lamps

The old rear lamp parts were standoff overlays. Some emitter meshes were not replaced with the matching housing by the appearance importer because the name `rear_lamps` did not match the `rear_lamp_` prefix. On the installed Windows build, Crest and Mesa showed detached LED blocks; Ion had raised outer lamp tips and Flare had a conspicuous gap.

The tail lamp projection now queries the final body mesh at every sampled point rather than relying on a nominal bumper plane. The perimeter flange intersects the body, the roughly 5–6 mm proud lens follows its curvature, and LEDs are clipped to an inset of the lens outline. Vehicle-specific light shapes remain separate assemblies. The production importer replaces bezel, housing, lens and controlled emitter together; for these small flush parts the exported geometry is used without automatic Nanite reduction. The `rear_lamps` part and `M_GridTaillight` material slot used by brake telemetry are unchanged.

Verification: build/export all five GLBs, run `tools/blender/check_gt3_taillights.py <current GLB dir> [previous GLB dir]`, compare both vehicle rear views in the packaged build, and confirm all 24 cars remain present. Visible real-car reference cues: AMG's tapered lights, Porsche's continuous strip, BMW's nested signature, the Mustang's three bars, and the Huracan's angled outer lamp.
