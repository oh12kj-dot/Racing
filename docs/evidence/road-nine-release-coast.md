# Installed ROAD SPORT: short release-yield witness

Read-only diagnosis against desktop and master `c8706f04`, exact Shipping DLL
`1924A2A2BB3EBE89D6D6BAD0689BD560C110D1AFE42D824F97E4897A606CC39B`.
Aoyama, 24 cars, five dry laps/no pit, venue walls, seed 1812594824. No
held-strip or experimental launch changes. The instrumentation emits the
exact controls/reasons in a source build and replays exact samples in the
installed DLL without changing settings or creating a race in the desktop UI.

## Result

- Car #21, lap 5, ticks 34766–34799: 34 ticks (0.567 s), approximately 57.4
  to 59.8 km/h, with no active car in the next 30 m. This is not a five-second
  unexplained stall. #21 is gently accelerating with no brake application.
- Installed replay matched the source trace at checked ticks 34766, 34780,
  and 34795, with at most 0.000000476 absolute error from decimal formatting
  in the sampled s/t/speed columns.
- `EngagementAbort / release_yield / path_in_motion` keeps the longitudinal
  yield while an Engagement lateral transition is in progress. Road is clear
  ahead, but delayed perception sees #17 about 5–6 m behind on the return side
  and closing. Its speed minus 1 m/s matches the target of #21. The measured
  safety cap is infinite, so braking or emergency obstruction is not the cause.
- A rear vehicle which may soon be alongside must not be ignored globally.
  This case is a negative control. Before tuning, distinguish return permission
  from allowable straight-line pace only with a swept-path clearance check,
  and reproduce a genuine non-closing or stale-path positive case. No change
  was made for this witness.

## Reproduction

From the repository root (PowerShell), using the unchanged desktop package:

```powershell
cargo run --locked --release -p sim-session --example road_release_coast_probe -- 1812594824 | Out-File source-coast.log -Encoding utf8
$installed = (Resolve-Path 'dist/RaceSpectator-road-nine-c8706f04/RaceSpectator').Path
python tools/diagnostics/road_nine_release_coast.py $installed 1812594824 source-coast.log 21
```
