# Overtaking v3 A3: standing starts (design contract)

The user (2026-11-22): standing start ("スタンディングで進めてください"). Plan: `docs/overtaking-v3-plan.md` §3 A3.

## 1. Real data (sourced)

No DTM lap-by-lap data is public (dtm.com shows final classifications only), so the standing-start reference is F1.
- Source: the 48 races of 2024-2025, grid and lap-1 positions from the Ergast-compatible jolpica API (`api.jolpi.ca/ergast/f1/<season>/<round>/results`, `/laps/1`). Script: `f1_lap1.py` (scratch), 19.4 starters a race.
- It is a stand-in: an F1 car is not a GT3 car. The measures used are shares of the field, which carry over better than times do.

| after lap 1 (cars that started from the grid and finished lap 1) | p25 | median | p75 | mean |
|---|---|---|---|---|
| share of cars whose position changed | 0.53 | 0.65 | 0.74 | 0.61 |
| mean \|position change\| | 0.71 | 1.10 | 1.40 | 1.16 |
| order swaps between pairs, per car | | | | 0.69 |
| pole sitter still leads | | | | 38 of 48 (79 %) |
| cars out on lap 1 | 0 | 0 | 1 | 0.58 |

Grid: FIA circuit grading puts grid positions at least 6 m apart (8 m for F1), staggered. The simulator uses one car length (4.6 m) between staggered positions (`ROW_SPACING_FACTOR` 2.0).

## 2. What the simulator does now (measured, 12 control races, `START grid` / `LAP1 order` log lines)

- In every race, no car changes position on lap 1 (share 0.00).
- Cause, traced (`PB2_FIELD_TRACE`, race 3): every car is released within its reaction time (drawn per driver, 0.15-0.35 s), but a car behind does not launch.
  - Its gap law uses the car ahead's present speed (0 on the grid), `v_G = v_c + k (g - g_des)`. It creeps until the car ahead has pulled away, so each row starts about 1 s after the one in front.
  - The 6th car moves about 7 s after the green, and the last about 24 s after. At turn 1 the cars are 40-90 m apart.

## 3. Rule

**S1. Grid.** Staggered positions 6 m apart (FIA minimum): same-column pitch 12 m (`sim-race`, not frozen). The 24-car grid must still fit the S/F straight.

**S2. Launch anticipation** (frozen `sim-driver`; Opus gate, this contract):
- Every driver launches flat out, trusting the car ahead to launch as well.
- During the driver's race launch, the lead speed in the gap law (v_G) is `max(perceived lead speed, own speed)`.
- The race launch starts at the first movement from standstill after the green. It ends at the first of 30 m/s, 10 s, or the end of lap 1, and happens once per race: not after a pit stop or a spin.
- The safety bound v_S (the stopping bound on the car ahead's perceived speed) is unchanged. A car whose leader launches badly or stalls still brakes for it, and the contact that can follow is a realistic incident.
- Off, it is bitwise the previous driver: `World::set_launch_anticipation_enabled`, test switch first.

**S3. Launch quality** (only if S1+S2 measure below the real band):
- A per-driver, per-start draw from a dedicated stream `rng.derive("launch")`: the reaction-time spread and the clutch bite error. Randomness acts on the cause only.
- Sizes are to be sourced. Without a source they are labelled as estimates.

## 4. Checks (preregistered)

Measured over the 24 races of the acceptance (12 strategy + 12 control), cars that start from the grid and finish lap 1:
- share of cars whose position changed after lap 1: pool mean in [0.53, 0.74] (real p25-p75);
- mean |position change|: pool mean in [0.71, 1.40];
- pole sitter still leads after lap 1: in 60-95 % of races (real 79 %);
- lap-1 incidents: the start-phase contact exclusion (the first 30 s) stays; its contacts are counted and reported, and every other row is the stage C row as it is;
- every other acceptance row as in run a2d (option 2 pool, 6B, procedure, fixtures, C8, workspace).

The order: S1+S2, then measure the first minutes of the 24 races; S3 only if below the band; then the full 26-race acceptance; then one bounded Opus audit (frozen crate).

## 5. State (2026-11-24): unfinished, uncommitted code, not working

- S1 (`build_grid_spaced`), S2 (`launch_anticipation`, column hold) are in the working tree behind `PB2_A3=1` / `World::set_launch_anticipation_enabled` (default off; bitwise-off not yet checked).
- The cars still steer toward the line at the launch, and car 5 left the track in race 1. The lap-1 change 0.88 measured on the way came from that car falling to last: not a result.
- Diagnosis open: the trajectories did not change when the Planner's offset path was set at the launch. The bounded Opus diagnosis ended on a usage limit without a report.
- `DIAG_A3` prints are not in the tree. `target/pb2-accept-ov9` was overwritten by short runs, so run a2d cannot be re-judged from it.
