# Light rain in spectator race setup

The start menu now uses a class picker, distance picker, common weather
setting and a distinct Start button. Clear/light rain are available for
GT3, Formula AX-26 and Road Sport. Existing direct keys (5/8, F/G, T)
still launch the listed formats with the selected weather; R toggles it,
D toggles GT3-only optional damage, and Enter starts the selected race.
Selecting Road Sport after an 8-lap class resets the distance to 5 laps.
The menu summary and pre-race card show the actual conditions and tyre
family.

| Class | Formats | Dry | Light rain |
|---|---|---|---|
| GT3 | 5 laps/no stop or 8 laps/one stop in laps 3–5 | Slicks | Existing race-rain compound |
| Formula AX-26 | 5 laps/no stop or 8 laps/one stop in laps 3–5 | Slicks | The simulator's existing race-rain compound, not a new real-world F1 tyre model |
| Road Sport | 5 laps/no stops | Treaded road compound | Same treaded road compound, lower wet-surface grip |

Weather is constant for a session. The additive existing native weather
API retains its ABI; only the three supported spectator fields accept
rain. The session uses the wet track / braking and corner-speed profile,
not merely particles. The regular conservative road envelope is used in
the rain instead of the dry-specific desktop launch/envelope tuning.
Existing dry paths and technical presets are unchanged. Formula open
cockpit rain draws in the world, without drops on an imaginary windshield;
Road Sport's procedural glass falls back to the world rain until its real
glass can be used for attached effects. Covered GT3 with its registered
glass keeps its existing drops/wiper path.

## Verification before distribution

1. Run the two sim-ffi tests whose names start with 'weather_api_'.
   They verify native opening frames, dry API compatibility, compounds,
   no invalid weather/unsupported field, and dry/wet trajectory divergence.
2. Run 'tools/ue_build/test_start_menu_layout.ps1' on the isolated packaged
   executable; retain mouse/keyboard reports for all formats, wet Formula
   5/8 and Road 5, and compare captures at 960x540 and 1280x720.
3. Check actual pit entry/service/exit on wet Formula 8, ROAD 5's fixed
   13-model field with no stops, plus Formula open cockpit, Road exterior
   and cockpit, and GT3 windshield visual control. Compare with a matched
   dry seed without assuming the early deterministic trajectories imply
   finish quality or pit-rule compliance.
4. Only after exact packaged validation, verify the existing desktop
   shortcut with the new build. No other checked-out work should be replaced.

This isolated source change was not built or launched on Windows yet.
