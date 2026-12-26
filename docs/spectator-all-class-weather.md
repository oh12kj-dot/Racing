# Light rain in spectator race setup

The start menu now uses a class picker, distance picker, common weather
setting and a distinct Start button. Clear/light rain are available for
GT3, Formula AX-26 and Road Sport. Existing direct keys (5/8, F/G, T/Y)
still launch the listed formats with the selected weather; R toggles it,
D toggles optional damage for all three classes, and Enter starts the selected race.
Switching class preserves the selected distance. T starts Road 5; Y starts Road 8.
The menu summary and pre-race card show the actual conditions and tyre
family.

Damage defaults OFF and keeps its selection when changing class on this menu.
OFF still simulates physical car-to-car contact; ON additionally allows
a sufficiently strong closing impact to reduce power. This does not add
deformation, mandatory retirement, or a change to pit rules. Explicit
headless launches can use the existing -SimAppContactDamage option with
the same three spectator fields.

| Class | Formats | Dry | Light rain |
|---|---|---|---|
| GT3 | 5 laps/no stop or 8 laps/one stop in laps 3–5 | Slicks | Existing race-rain compound |
| Formula AX-26 | 5 laps/no stop or 8 laps/one stop in laps 3–5 | Slicks | The simulator's existing race-rain compound, not a new real-world F1 tyre model |
| Road Sport | 5 laps/no stop or 8 laps/one stop in laps 3–5 | Treaded road compound | Same treaded road compound, lower wet-surface grip |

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
   5/8 and Road 5/8, including damage off/on through the button and D key, and compare captures at 960x540 and 1280x720.
3. Check actual pit entry/service/exit on wet Formula 8 and Road 8, the Road 5 field with no stops, plus Formula open cockpit, Road exterior
   and cockpit, and GT3 windshield visual control. Compare with a matched
   dry seed without assuming the early deterministic trajectories imply
   finish quality or pit-rule compliance.
4. Only after exact packaged validation, verify the existing desktop
   shortcut with the new build. No other checked-out work should be replaced.

This isolated source change was not built or launched on Windows yet.

### Exact isolated release checks (PowerShell)

From the integrated release worktree (not the shared editor checkout),
with the package/build lane confirmed idle:

```powershell
cargo test -p sim-ffi weather_api_
cargo test -p sim-ffi all_class_contact_damage
cargo test -p sim-core --lib all_class_contact_damage
powershell -ExecutionPolicy Bypass -File tools/ue_build/build_dist.ps1 -NoMirror
$archive = Get-ChildItem target/app1 -Directory -Filter 'package_Shipping_*' |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
$package = Join-Path $archive.FullName 'Windows'
$qa = Join-Path (Get-Location) ("build/race-weather-" + (Get-Date -Format yyyyMMdd-HHmmss))
$dll = Join-Path (Get-Location) 'target/release/sim_ffi.dll'
powershell -ExecutionPolicy Bypass -File tools/ue_build/test_start_menu_layout.ps1 -Package $package -Out "$qa/menu"
py -I tools/ue_build/app_race_check.py --dll $dll --seed 42 --formula --laps 8 --rain
py -I tools/ue_build/app_race_check.py --dll $dll --seed 42 --formula --laps 8
py -I tools/ue_build/app_race_check.py --dll $dll --seed 42 --formula --laps 5 --rain
py -I tools/ue_build/app_race_check.py --dll $dll --seed 42 --road --laps 8 --rain
py -I tools/ue_build/app_race_check.py --dll $dll --seed 42 --road --laps 8
py -I tools/ue_build/app_race_check.py --dll $dll --seed 42 --road --laps 5 --rain
py -I tools/ue_build/app_race_check.py --dll $dll --seed 42 --road --laps 5
```

The whole-race Formula 8 fixture requires one stationary service per car,
pit-lane entry laps 3 through 5, and race rain compound both at the grid and
on every tick including after service. The Road 8 fixture checks one legal tyre-only
service per car with the road compound. Road 5 keeps the same 24-car field without
any pit phase or stop; the packaged menu fixture
separately validates all 13 Road families and the starting position of the
sole ZR1 for both menu inputs, wet and dry.
