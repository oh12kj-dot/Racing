# Race Spectator session integration

The active release baseline is the five-family Windows package with the fitted driver and reshaped rear bodies. Preserve its executable features, grid and simulation assets when repackaging. The previous local Codex contact investigation is already in commit 930f41b8 on this branch; its reproduction tools and the main trace/summary are retained under tools/diagnostics/gt3-contact and docs/evidence/gt3-contact. Its rejected candidate binaries are not production inputs.

Merged the separately staged Aoyama sun, cloud parameters and road material into the production maps, rather than replacing the maps with older copies. The source is in tools/ue_python/aoyama_environment.py, build_scene.py and build_aoyama_surfaces.py. The production mesh importer also tracks the same parts and CPU-readable canopy used by the latest fitted-driver package. Build output, executable packages, scratch trials and Unreal binary maps remain excluded by the existing ignore rules.

## Tire marks

The old image combined a profile based on the planned path, eight independent authored approach streaks, and two additional ribbons offset from the nominal line. The approach streaks and continuous off-line ribbons are now retired. Both wheel paths are baked from actual mixed=3 race data, with rail/pit/stop/outside samples rejected, and darkening tapered into the matching asphalt. Each 3 m quad is withheld rather than slid to an artificial line when its edge would leave the race surface. Simulation and tire grip are unchanged.

Bake source: packaged five-family product trace, seed 1812594824, five laps, 24 finishers. DLL SHA-256 60294A8C1D27882EBDD0531C0DE2558A25D2BB15EEF89293233B1B41AB8860CB. Training laps 2–4: 122,583 accepted vehicle samples; holdout lap 5: 42,816. Wheel path median absolute lateral separation on holdout was 0.074 m versus the old nominal reference's 0.130 m (p90 0.936 m versus 1.036 m). These figures measure alignment with this sampled race, not every possible overtake or tire slip. Use tools/bake_aoyama_rubber.py to regenerate from recorded data. The historic 31 MB raw trace remains local under build/gt3-grid-expansion-20261212/new-5lap.csv.

The fitted-driver release's motion smoke reached 254 km/h, capped full steering and both head-motion limits. The maximum measured glove transform comparison residual was 0.000022 cm (float precision; threshold 0.001 cm). It was not exactly zero in all frames.
