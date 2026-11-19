# Overtaking v3, step 3: different strategies as a source of speed difference (measurement, 2026-11-19)

Asked by the user ("Different strategies").

## The format

The race copies GT World Challenge's 60-minute race: one mandatory stop, window 25:00-35:00 (sourced, `phase-6c-strategy.md` section 2). The only sourced behaviour is one team principal's statement that teams generally pit as the window opens. The strategist (`sim-race/src/strategy.rs`) does three things:
- it draws a planned lap over the window's first 7 laps, weighted to the start (`plan_weights`);
- it moves a stop 1-2 laps for an undercut or a cover;
- it delays a stop for traffic.

## Measured

On the 24 races of `target/pb2-accept-ph4` (code 9812073), with `tools/overtaking_strategy.py`:

| arm | stop laps, p10-p90 | range per race (median) | fresh against not yet stopped, same lap, within 1.5 s at the line |
|---|---|---|---|
| strategy (all) | 17-21 | 4 laps | about 0-1 per race |
| control (none) | 17-19 | 2 laps | about 0-1 per race |

In race 1 all, consecutive crossings within 1.5 s on the same lap break down as:
- old against old: 305;
- fresh against fresh: 196;
- one car on its in-lap or out-lap: 17;
- fresh against old: 1.

## Why tyre offsets do not meet

- **Neighbours stop together.** The undercut and the cover move a car's stop to within a lap of the car next to it, and 14 of 24 cars stop on laps 17-18.
- **The stop costs about 60 s, two-thirds of a lap.** A car that stops early rejoins among cars that were about 60 s behind it. Most of those have stopped by then too.
- **The big pace difference lasts only while the other car has not stopped:** fresh against 18-lap tyres is about 1.1 s per lap. Fresh against tyres 5 laps old is only about 0.3 s per lap (61 ms per lap of age).

So within this format, offset battles between neighbours are rare by geometry, not by a defect. Real GT sprint races are also known for passes at the start and through the stops, not for tyre-offset battles.

## Options (the user's decision; each changes the race rules or the strategy model)

1. **Inside the rules:** split the field's plans deliberately, some at the window's opening and some at its end. Cheap, but the 60 s loss still keeps most offsets apart; estimated a few meetings per race.
2. **A no-tyres stop:** a team may skip the tyre change for a shorter stop. It keeps track position on old tyres, and the cars that took tyres then chase it on fresh ones. This is a classic source of passes, but the shorter stationary time needs a rule (not sourced here).
3. **More than one stop, or a longer race:** two stops allowed, or an endurance-length race with several stints. That gives many offsets, but it is a different event from the 60-minute sprint.
