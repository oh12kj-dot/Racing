# Standing-launch audit (lab only, not for merge or deployment)

Base is the final five-car ROAD SPORT roster and neutral seat order (ab399c7f).
All times below use 60 Hz simulation time; grid timing begins on green,
not at first motion. OEM acceleration is a separate clear, straight-line
test, not a target to enforce in the race.

## Diagnosis

- With seed 1812594824, grid P1 (Mustang) has no same-strip lead, an
  infinite gap-speed cap, and zero applied brake at 1–4 s. It nevertheless
  reaches only 3.65 km/h at 4 s. At 1 s its engine is still at 750 rpm,
  throttle 0.408, clutch 0.585 (1 is disengaged), first gear. Limiter
  attribution is TractionLimit, not front-car braking.
- Controller's old throttle cap assumes peak crank torque at all rpm,
  independent of real clutch state. At ~idle the Mustang curve produces
  ~123 Nm rather than the 567 Nm assumed by the cap. A 0.408 pedal and
  41.5% engagement leave ~21 Nm at the transmission input in this simplified
  model (before gearing). The legacy powertrain ties engine RPM toward
  wheel RPM at each tick while any clutch is engaged; the motor is clamped at
  idle instead of properly revving against a slipping clutch.
- Mid/back-grid cars do see traffic/path restrictions. Near 0→100 reaches
  through the first bend, so 0→20 and 0→50 better isolate take-off and
  0→100 is useful as a complete in-race result, not a published acceleration
  matchup. The almost-straight solo bench is independent of surrounding cars.

## Trials

- **rpm**: At launch on ROAD SPORT only, first-gear traction feedforward uses
  the torque curve at measured/estimated RPM plus margin and blends back to
  peak torque. No change to engine curves, brake, collision, or traffic rules.
- **slip**: As above, with experimental finite slipping-clutch torque applied
  in opposite directions at the engine and transmission, and release
  coordinated to measured RPM and road speed. Not production-ready; crude
  state transitions and synthetic capacities, with no detailed clutch thermal
  model or per-vehicle transmission control.
- Test grid windows end 40.0s after green. Contacts are ticks where
  any vehicle has a reported car-car contact (not unique accidents);
  edge is the maximum car *center* outside the white line in that window,
  not wall collisions or four-wheels-off fact. Both candidates increase
  contacts in these two matched cases. Neither is a shipping fix.

| Class/grid P1 and seed | Baseline 20/50/100 km/h (s) | RPM | RPM + slip | Contact ticks base / RPM / both |
|---|---:|---:|---:|---:|
| ROAD Mustang, 1812594824 | 9.63 / 12.52 / 24.85 | 3.88 / 6.55 / 19.30 | 2.73 / 5.23 / 12.13 | 0 / 8 / 7 |
| ROAD Mustang, 3 | 10.23 / 13.10 / 25.02 | 4.05 / 6.73 / 13.77 | 2.42 / 4.95 / 12.22 | 0 / 23 / 29 |
| GT3, 1812594824 | 2.05 / 3.27 / 5.75 | — | — | 0 |
| AX-26, 1812594824 | 2.52 / 4.27 / 6.07 | — | — | 0 |

For a separate undisturbed run all cars start at Aoyama s=384 m, on the
least-curved 260 m window (maximum absolute trajectory curvature 0.000009/m).
No measured centre departures in these runs.

| Straight solo | Baseline 20/50/100 km/h (s) | RPM | RPM + slip |
|---|---:|---:|---:|
| Mustang | 9.27 / 12.12 / 16.73 | 3.62 / 6.23 / 10.85 | 1.98 / 4.42 / 9.05 |
| M2 | 6.28 / 8.70 / 12.98 | 2.82 / 5.27 / 9.58 | 2.03 / 4.48 / 8.77 |
| 718 | 6.12 / 8.45 / 12.25 | 3.02 / 5.25 / 9.05 | 1.77 / 3.88 / 7.68 |

## Proposed implementation stages

1. ROAD: introduce an explicit grid-launch state owned by race control (no
   time-counter/name-string heuristic). With brake and clutch open, manual
   cars prepare revs, then apply measured torque × clutch capacity in closed
   loop, use actual driven-tyre slip to modulate torque, and blend smoothly
   into the ordinary planner. An automatic like Supra A90 needs a separate
   torque-converter/automatic launch policy, not the same manual ramp.
2. Road standing starts first: compare each car on the long straight with
   direct model-specific references and allow legitimate differences. Then
   requalify 24-car two-file launch through the whole first sector, multiple
   seeds and all rows. Threshold on sustained contacts, overlap/minimum
   closing gaps, spins, centre/tyres leaving the track and DNF; do not waive
   regressions solely because 0→100 improves. Keep normal lane/traffic/brake
   gates active and soften clutch torque if a closing-gap stop is imminent.
3. GT3: a separate rolling format, inspired by the official
   [2026 SRO Paul Ricard event](https://gt-world-challenge-europe.com/get_noticedocument?noticedocument_id=10359#page=4).
   Pace and two-file spacing under race control before green; start timing
   and allow advancement after the signal, avoiding instant speed injection.
   Re-test dry/wet, reload/replay, broadcast shot and grid positions.
4. AX-26: keep the standing grid, reflecting
   [FIA 2026 B5.7.2](https://www.fia.com/system/files/documents/fia_2026_f1_regulations_-_section_b_sporting_-_iss_06_-_2026-04-28.pdf#page=38).
   Different clutch-paddle and torque management, limited race-start
   reaction, no borrowing the ROAD gearbox controller. The fictional
   power unit has no validated F1 benchmark, so report that limitation.
5. Verify no effect from ROAD launch on GT3/AX with byte-level telemetry
   parity on saved checkpoints, and no effect outside race-start phase or
   on pit release and recovery. Only then package/publish.

OEM straight-line contextual references:
[BMW 2025 M2 six-speed manual, 4.2s](https://www.press.bmwgroup.com/asia/article/detail/T0443241EN/the-new-bmw-m2?language=en)
and [Porsche 718 GTS 4.0 six-speed manual, 4.5s](https://newsroom.porsche.com/en/2020/products/porsche-dual-clutch-transmission-718-22146.html).

Reproduce using the compiled lab example: cargo run --release -p sim-session
--example launch_lab -- grid road 1812594824; ROAD_LAUNCH_LAB=base/rpm/slip
before starting the command. Modes "solo road_m2" reproduce the Aoyama grid
area without traffic; "straight road_m2" uses the least-curved 260m section.
