# Overtaking v3 B1: where the passes are lost (measured 2026-11-24) and the contract for the next change

## 1. Evidence

Real: IMSA GT-only races (time cards, green laps, no in/out laps). Simulator: a2d (attacks off, 24 races), `target/pb2-attack-a2` (attacks on, 12 strategy races, mistakes on). Tools: `overtaking_encounters.py`, `overtaking_straight.py`.

**Pace spread is not what is missing.** Clear-air pace p10-p90: simulator 1.79 %; real 0.97-2.75 % by race. This corrects step 2 and the plan ("real speed differences: largely missing"). Limit: clear-air pace is known for few close pairs here (245 of 4 855 within 1 s).

**Passing chance per lap, by gap at the line** (nearest car ahead, VIR 2022-2026, 6 750 car-laps; passed within the next lap):

| gap | real share of laps | real passed | a2d share | attacks-on share |
|---|---|---|---|---|
| < 0.1 s | 0.3 % | 52 % | 0.0 % | 0.0 % |
| 0.1-0.2 | 1.4 % | 36 % | 0.0 % | 0.4 % |
| 0.2-0.3 | 3.0 % | 17 % | 0.7 % | 6.8 % |
| 0.3-0.4 | 5.8 % | 8.7 % | 6.2 % | 3.3 % |
| 0.4-0.5 | 6.4 % | 4.9 % | 3.1 % | 2.8 % |
| 0.5-1.0 | 19.1 % | 1.8 % | 15.4 % | 15.9 % |

Passed within a lap (lead not >3 s slow), gap < 0.5 s: real 157 of 1 863 = 8.4 %; a2d 2 of 1 866; attacks on 2 of 1 184. By clear-air advantage, gap < 1 s: real >1 % faster 10.4 %, 0.5-1 % 7.4 %, within 0.2 % 3.2 %; simulator faster by >0.5 %: a2d 1 of 166, attacks on 0 of 81.

**Two separate losses.**
1. Attacks off: followers stop at about 0.3 s (0.7 % of laps under it, real 4.7 %).
2. Attacks on: they get to 0.2-0.3 s more often than real cars (6.8 % against 3.0 %) and still pass at about 0.2 % against 17 %. The loss is the pull-out and the completion.

**Main straight** (race 3 all, s 220-1100, 19 min, follower within 0.8 s at s 250): the follower gains in the tow, up to +1.2 m/s at s 540-700, then the surplus falls to about zero or below before the braking point, at a bumper gap of 11-14 m (or 6-8 m for those closer). The lateral separation stays 0.2 m: nobody pulls out. The tow alone closes about 6-8 m on this straight, which is not enough by itself from 13-17 m.

## 2. Not yet known

- Whether the gap law or the wake model takes the surplus away after s 700 (both fit the trace).
- Whether a car released from the gap law at 6-8 m, out of the lead's line, gets alongside by the turn-in (the physics ceiling). This is the discriminating check; it decides between the gates (decision) and the physics (tow, brake, corner).

## 3. Contract

Step 1 (no behaviour change): the ceiling. Placed pairs (`overtaking_placed.rs`) on the main straight: bumper gaps 4, 6, 8, 12 m at s 540, follower 0, 0.5, 1 % faster, the follower scripted to hold its line until s_pull and then beside the lead, no gap law. Measure: the overlap at the lead's brake point and turn-in. Run at wake 0.15 (default) and 0.30.
- It reaches overlap: the gates are the loss. Then B1 (the commit reads the unregulated surplus and the real closing) and B2 (go when the ceiling says about even odds).
- It does not: the tow, the braking difference or the corner model is the loss. Fix that first, against its own sources, not the gates.

Step 2 follows from step 1 and gets its own preregistered rows (passes per 100 car-laps against real 3.12, of a car at normal pace 1.98, contacts by the stage C rows), an Opus audit (frozen crate) and the 26 races. Attacks stay off by default until the user decides.

## 4. First attempt at step 1 (2026-11-24): invalid, no result

A placed-pair test (spawn at s 540, `set_traffic_avoidance_enabled(false)`, lateral target from `set_lateral_offset_target`; copy in `target/diag-strand/ceiling_invalid.rs`) does not isolate the physics:
- that switch does not remove the gap law or `v_safe`: in every case from 4 m the follower brakes away to 63-67 m behind;
- the two spawned cars have a start transient (follower +3.7 to +4.3 m/s within 20 m, a brake touch by the lead at s 567).
The next attempt needs a test-only hook that takes the follower off the gap law and the in-path bound (frozen crate, Opus gate), and a run-in so both cars are settled before s 540 (start the pair a lap earlier, or on the previous straight).
