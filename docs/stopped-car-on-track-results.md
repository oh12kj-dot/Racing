# A car stopped on the track: results

Contract: [stopped-car-on-track.md](stopped-car-on-track.md) (Opus APPROVED). Harness: `crates/sim-session/examples/stopped_car.rs` (read-only observation of a `RaceSession`; `scan`, `run <T> [trace]`, `control <T>`).
Race: Aoyama Ring, `gt_proto_a`, seed 0x6C0A0051, arm all, 24 cars, retiring car 5.

## 1. Preregistration (written before any follower result was read)

The scan of contract 5.1 was run on the implementation of contract 4.1-4.4 (the code of the commit that carries this file). It reads, for each `T = 7200 + 60 k`, where car 5 stops after `schedule_retire(5, T)`, the reference line `t_line(s_H)`, the track curvature `kappa(s_H)` and how many running cars are within 400 m behind the stop. It reads nothing about how a follower behaves.

Classes (contract 5.1): FA `|t_H - t_line| <= 1.5` and `|kappa| <= 0.002`; FB `|kappa| >= 0.004`, `t_H sign(kappa) > 0`, `|t_H - t_line| <= 1.5`; FC `|t_H - t_line| >= 3.5`. First T of each class with at least 3 running cars within 400 m behind (`behind400`).

```
k T v0 s0 stop_tick s_H t_H t_line kappa behind400 class
0 7200 63.51 751.8 8179 1256.0 -7.18 -6.02 +0.0003 12 FA
1 7260 64.43 815.8 8255 1334.6 -7.20 -6.02 -0.0002 12 FA
2 7320 65.29 880.7 8325 1413.4 -7.20 -6.00 -0.0001 12 FA
3 7380 65.82 946.2 9377 1490.0 -9.41 2.13 +0.0136 0 FC
4 7440 57.84 1009.9 8335 1428.0 7.15 -5.77 +0.0001 6 FC
5 7500 50.01 1063.4 8277 1376.1 7.16 -6.02 +0.0002 6 FC
6 7560 51.13 1114.1 8366 1440.8 -7.23 -5.23 -0.0001 11 -
7 7620 53.18 1166.2 8085 1452.7 -12.13 -4.31 +0.0001 7 FC
8 7680 55.00 1220.3 8539 1598.3 -7.17 -4.98 -0.0001 12 -
9 7740 56.76 1276.2 8636 1678.8 -7.18 -6.02 -0.0002 12 FA
10 7800 58.29 1333.7 8754 1758.3 -7.19 -6.02 +0.0002 13 FA
11 7860 59.16 1392.6 8865 1830.0 -7.19 -3.91 +0.0001 12 -
12 7920 41.56 1442.9 8592 1658.7 -7.18 -6.02 +0.0001 12 FA
13 7980 34.80 1479.0 8520 1630.3 -7.18 -6.00 +0.0001 11 FA
14 8040 31.76 1513.6 8532 1639.7 6.27 -6.02 -0.0001 10 FC
15 8100 32.27 1546.9 8604 1677.1 6.64 -6.02 -0.0002 9 FC
16 8160 36.25 1581.1 8729 1745.2 -7.19 -6.02 +0.0002 13 FA
17 8220 40.49 1619.4 8845 1824.3 -7.20 -4.52 -0.0001 12 -
18 8280 44.22 1661.7 8994 1906.0 -7.06 5.47 +0.0174 11 FC
19 8340 47.77 1707.7 9092 1992.8 -7.18 -1.23 +0.0037 11 FC
20 8400 50.40 1756.7 10162 2074.2 -30.81 4.84 -0.0000 2 FC
21 8460 43.93 1806.3 9154 2047.5 -6.97 1.20 +0.0020 10 FC
22 8520 30.98 1843.1 9002 1962.9 -7.16 0.07 -0.0000 10 FC
23 8580 32.80 1874.1 9093 2008.5 7.12 -2.81 -0.0226 10 FC
24 8640 26.66 1905.9 9057 1994.8 6.64 -1.44 -0.0014 11 FC
25 8700 29.09 1935.1 9174 2040.8 7.14 -0.25 -0.0176 11 FC
26 8760 32.04 1965.1 9264 2093.3 7.19 5.83 +0.0000 13 FA
27 8820 36.36 1999.9 9384 2165.0 -7.17 4.62 -0.0001 10 FC
28 8880 27.17 2032.6 9294 2124.7 7.19 5.91 +0.0001 13 FA
29 8940 30.41 2060.0 9413 2175.6 7.21 4.12 -0.0001 12 -
30 9000 36.17 2093.4 9565 2256.9 7.19 -0.40 -0.0002 10 FC
31 9060 40.09 2131.3 9672 2332.1 7.16 -2.13 -0.0002 10 FC
32 9120 44.28 2173.5 9787 2418.4 7.34 1.70 +0.0054 9 FC
33 9180 48.07 2219.6 9889 2511.4 -2.94 -4.95 +0.0000 10 -
34 9240 50.87 2269.0 10015 2592.4 -7.19 -6.02 +0.0000 12 FA
35 9300 53.64 2321.2 10120 2680.8 -7.19 -6.02 -0.0001 11 FA
36 9360 56.25 2376.2 10231 2771.7 -7.17 -5.60 +0.0001 11 -
37 9420 58.10 2433.8 10305 2855.7 7.16 -0.41 +0.0053 5 FC
38 9480 59.86 2492.7 10407 2940.5 -7.20 -4.78 +0.0001 10 -
39 9540 61.05 2553.0 10473 3018.7 -7.21 -6.02 -0.0001 11 FA
40 9600 62.42 2614.8 10562 3101.8 -7.19 -6.02 -0.0000 11 FA
41 9660 63.49 2677.8 10656 3181.7 -7.20 -6.02 +0.0000 12 FA
42 9720 64.41 2741.8 10729 3260.4 -7.18 -5.96 -0.0000 11 FA
43 9780 65.09 2806.5 10892 3336.2 -5.64 4.39 +0.0526 11 FC
44 9840 54.71 2868.4 10679 3242.3 7.19 -6.02 +0.0000 6 FC
45 9900 48.21 2917.4 10656 3208.0 -7.20 -6.02 +0.0000 11 FA
46 9960 50.48 2966.8 10742 3285.3 -7.20 -4.13 -0.0000 8 -
47 10020 52.66 3018.4 10866 3365.0 -5.43 -1.71 -0.0001 11 FC
48 10080 54.75 3072.1 11113 3446.7 -5.60 -0.66 -0.0001 12 FC
49 10140 56.72 3127.9 11441 3345.0 -87.93 3.57 +0.0523 7 FC
50 10200 58.03 3185.5 10440 3313.9 -10.02 3.27 +0.0531 7 FC
51 10260 41.32 3235.2 11106 3448.5 -5.58 -0.46 -0.0001 13 FC
52 10320 26.27 3268.6 10759 3355.0 -5.32 1.26 +0.0055 10 FC
53 10380 15.18 3289.0 10586 3318.0 3.93 3.86 +0.0524 9 FB
54 10440 18.34 3303.5 10662 3345.6 3.81 3.48 +0.0534 10 FB
55 10500 14.17 3320.3 10660 3345.5 3.78 3.50 +0.0531 10 FB
56 10560 13.01 3337.9 10740 3359.0 0.32 -0.06 -0.0014 10 FA
57 10620 15.76 3354.6 10857 3385.5 -4.10 -4.35 +0.0001 11 FA
58 10680 17.90 3369.8 10953 3410.0 -4.67 -4.07 +0.0001 13 FA
59 10740 23.40 3390.5 11092 3459.0 -5.09 0.77 +0.0001 13 FC
FA: first T = 7200 (k 0)
FB: first T = 10380 (k 53)
FC: first T = 7440 (k 4)
```

Chosen fixtures:

| fixture | T (tick) | k | stop (s, t) | note |
|---|---|---|---|---|
| F0 | 7200 | 0 | (1256.0, -7.18) | the observed case (`?retire=5@120`). It is in class FA (line -6.02, kappa +0.0003, 12 cars behind), so **FA = F0**. |
| FA | 7200 | 0 | = F0 | |
| FB | 10380 | 53 | (3318.0, +3.93) | hairpin, inside of the corner, v0 15.2 m/s, 9 cars behind |
| FC | 7440 | 4 | (1428.0, +7.15) | off line (line -5.77), 6 cars behind; k = 3 (T 7380) is FC-like but has 0 cars behind |

Not used, noted: some stops are far off the limits (k = 20 t -30.8, k = 49 t -87.9, k = 7 t -12.1, k = 3 t -9.4, k = 50 t -10.0). They are not chosen by the contract's rule; they show the retiring car itself can leave the track in a few phases (see the results below).

Definitions of the rows as the harness computes them (fixed here, before the runs):

- Window W: tick `T` to 1800 ticks after the car is withdrawn.
- R1: per approach, "within 200 m behind" is the first tick with `0 < ds <= 200` while the hazard is flagged (`ds` = station of the hazard minus the car's, wrapped); "entirely past" is `ds < -(hl_car + hl_hazard)`; the deadline is 1800 ticks after the later of the hazard's stop (speed below 0.5 m/s) and the first tick within 200 m. A car that is not past by its deadline fails.
- R2: new runs of SAT overlap of the two footprints (any pair of cars not withdrawn, centre distance below 8 m), the 6B/6C contact event, with no exclusions.
- R3: any wheel contact point outside `Track::is_within_limits` (the 6C/pb2 "outside" monitor), any car, the hazard included; the depth beyond the limit is reported too.
- R4: a car other than 5 not running (retired or withdrawn) at any tick of W.
- R5a: when a running car crosses the hazard's current station (`ds` from positive to non-positive) its speed is at most `0.85 v_profile(s_H) + 1.0` with `v_profile` the reference speed profile. R5b: a change of the order of two running cars (rank by `(laps, s)`, `World::standings`) at a tick when either is in `ds in [-50, +200]` of the flagged hazard.
- R6: stopping distance from the tick-`T` state is at most `v0^2 / 8 + 20` m; mean deceleration `v0 / time to stop` in 3-5 m/s^2; the stop is on the park side (the side of the track middle that holds the limit nearer to its `t` at the retirement point); withdrawn 7200-7202 ticks after the stop tick.

## 2. Rows (implementation commit 54ba24c, one run per fixture, nothing re-run or tuned)

`stopped_car run <T>`; the raw output is `target/stopped-car/run_<T>.txt` (not committed; the numbers below are copied from it).

| row | F0 = FA (T 7200) | FB (T 10380) | FC (T 7440) |
|---|---|---|---|
| R1 pass | **FAIL**: 53 approaches, 0 passed (cars 6-23 stand behind the hazard until the stall rule retires them) | **FAIL**: 57 approaches, 0 passed | PASS: 41 approaches, every car past in 3.6-9.3 s, min lateral clearance 10.7-12.3 m |
| R2 contact | **FAIL**: 23 events, depth 0.000-0.006 m, all between cars standing in the queue (first at tick 10322) | PASS: 0 | PASS: 0 |
| R3 limits | PASS: 0 cars | PASS: 0 cars | **FAIL**: the hazard car, 262 ticks, 0.756 m beyond, first at tick 7694 |
| R4 other retired | **FAIL**: 18 cars retired by the stall rule (ticks 11762-16657) | **FAIL**: 22 cars (ticks 14191-19462) | PASS |
| R5a yellow speed | PASS (0 crossings: nobody passes) | PASS (0 crossings) | PASS: 41 crossings, none above the limit |
| R5b order | PASS: 0 | **FAIL**: 21 order changes (cars 18 and 20 go round the queue, ticks 11213-11444) | PASS: 0 |
| R6 retiring car | PASS: stops at tick 8179, s 1256.0, t -7.18; 504.2 m (budget 524.3); mean 3.89 m/s^2; park side right (limits -8.50..8.50); withdrawn 7201 ticks after the stop | **FAIL (side)**: stops at s 3318.0, t +3.93 (the inside of the hairpin, on the line) with the park side right (t0 -5.62); distance 29.0 m (budget 48.8) PASS, 4.42 m/s^2 PASS, withdrawn +7201 PASS | PASS: 418.0 m (budget 438.1); 3.88 m/s^2; park side left (t +7.15); withdrawn +7201 |

Verdict: **F0/FA FAIL, FB FAIL, FC FAIL.** No criterion was changed.

## 3. Evidence and diagnosis (read-only, nothing was patched)

Per-car driver internals (`stopped_car diag`, `target/stopped-car/diag_*.txt`) and a temporary stderr probe in `evaluate_lateral_target` (removed, not committed).

### 3.1 R1 (F0 and FB): the followers stop inside the stand-off distance and cannot start the pass

F0: the hazard brakes from 63.5 m/s and stops at s 1256 at tick 8179 (R6 passes). Car 6 was 66 m behind it (centre) at the retirement, cars 7 and 8 were 147 m and 225 m behind. All three are in Avoiding with `lateral_target: None` until the end of the run and stand at centre distances 55.6 m (car 6), 74.3 m (car 7), 81.0 m (car 8) behind the stopped car (bumper gaps 50.8, 69.5, 76 m), speed 0, `v_target` 0. The stand-off distance of contract 4.4 for the left side (move 1.9 m, `offset_transition_length(d_geo, 0, ...) + 5`) is about 70 m (65-80 m with the drivers' reaction times; contract 4.4 says about 75 m for a 3 m move), so all three stand inside it or at its edge (bumper gaps 50.8, 69.5, 76 m).

Why there is no target at standstill (probe at ticks 8250-8262, car 6, left side `t -4.12`, `lt +1.91`): `decision/hazard.rs::evaluate_lateral_target` rejects it at check (ii) (`other 7 ds -18.7 t -5.65`: car 7 stands 18.7 m behind car 6 and is laterally within `ego_hw + w_obj + 0.3` of the left target; the rule looks 20 m behind, `OTHER_CARS_REAR_M` in `decision.rs`). The right side (`t -10.23`) fails check (i) (outside the limit). If (ii) did not reject it, check (iii) would: the bumper gap 50.8 m is less than the transition length from standstill (about 65-70 m). During the approach (v = 17 m/s) the same probe shows `gap 54.2 < l_trans 90.8` for the left side. Cars 7 and 8 are latched to the nearer stopped car 6 (not flagged: the ordinary emergency Avoidance, no room) and wait for it.

Cause: the stand-off cap `v <= max(0, v_c) + sqrt(2 A_STAND max(0, gap - S_STAND))` (`hazard.rs::stand_off_cap`) is zero inside `S_STAND`. A car that is already inside it when the hazard slows (car 6 starts 61 m behind at the same speed; the hazard decelerates at 3.9 m/s^2 and the follower's lag closes the gap from 61 to 50.8 m) can neither pass (the Planner's transition needs about 65-70 m from standstill) nor creep forward. Every following car queues behind it; after 3600 ticks the stall rule retires them (R4), and each of them becomes a hazard in turn.

FB is the same at a hairpin: the hazard stops on the line (t +3.93, s 3318, tick 10586); car 6 stands 16 m behind it (centre) at t -0.33 with `v_target` 0 from the stand-off cap (its planned path rejoins the line at the car); cars 7 and 8 queue behind it.

### 3.2 C1 (contract 4.5) does not apply as written

C1 is preapproved for "a follower stands inside S_STAND of a stopped flagged car", which is the F0/FB case. Its trigger is "below 1 m/s for 60 ticks behind it within 25 m". The followers stand 50-80 m behind (inside `S_STAND` or at its edge; for the ones inside it the stand-off cap holds them there), so the trigger never fires: C1 built as written would be dead code in F0. Making it fire needs a changed trigger distance or a creep rule, which changes the contract. **Not built; question for Opus in section 5.**

### 3.3 R3 (FC, the hazard car)

The retiring car's scenario offset is `t_park(s_stop) - t_ref(s_stop)`, held from the first tick (contract 4.2). FC retires at s 1010 inside a left-hander where the line is at +2.6..+5.5; the stop point is 418 m on, where the line is at -5.8, so the offset is +12.9 m and the target `t_ref(s) + 12.9` is outside the corridor for the whole braking zone. The only guard is the planner's final clamp, `clamp_target(corridor, None, ...)` = `corridor.clamp_limits` (`planner.rs`), which allows the car's centre up to the track limit, so the wheels are 0.756 m beyond it (tick 7694 on, 262 ticks). Suspected cause: the park offset is checked only at `s_stop`, not along the way.

### 3.4 R6 (FB, side)

Stop distance `v0^2 / (2 A_RETIRE)` = 29 m; the offset to the park side is -10.1 m (`t_park` -6.2 against the line at +3.9 at the stop point), whose transition length is at least `1.875 * 10.1 / tan(0.15)` = 125 m (`planner.rs::compute_l_trans_n`). The car cannot reach the park side in the distance it brakes in and follows the line through the hairpin to the inside. Suspected cause: the park side is chosen at the retirement point without checking that the transition fits the stop distance.

### 3.5 Other notes

- F0 is not the stop of the observation any more: the old hook brake-tested the car to a stop at s 899 (t -6.3); now it stops at s 1256 (t -7.18, 1.2 m from the line), still in the path of cars on the line (contract 3).
- The scan shows stops far off the limits in some phases (k = 3 t -9.4, k = 7 t -12.1, k = 20 t -30.8, k = 49 t -87.9, k = 50 t -10.0): the retiring car itself can leave the track (the family of 3.3). They are not chosen fixtures.

## 4. Regression

- G1 `cargo test --release --workspace`: **896 passed, 0 failed**, 214 ignored (the long runs). No frozen digest moved: fixture 11 flag-free 0x7c6e1ec346ba7172 (`blue_flag_b2`), `blue_flag_transport` 0xe5deb2a0ba5efafd, `task4_4_inactivity` (b) 0x6e780c1041b740cd, the three Driver goldens of `no_signal_golden` (scenario, capture, avoidance), `no_schedule_is_bit_identical`. New test `an_unflagged_hazard_slice_changes_nothing_and_a_flag_does`: the avoidance golden with `track_hazards` `&[false, false]` and `&[false]` equals the golden; with the stopped car flagged the digest differs.
- G1 ignored: `pb2_session_equivalence` (SIM_THREADS 14): runner and session digest both 0xe928535caac4a0de over 114120 ticks. The same test on a clean checkout of cd824ee (before this work) gives the same 0xe928535caac4a0de for both, so the digest did not move. (The 0xe464f34bb119e614 of HANDOFF/contract is an older value: it is not what cd824ee produces.)
- G2: clippy shows no new warning in the files of this work (`cargo clippy --release -p sim-driver -p sim-core -p sim-session --all-targets`); the warnings left are in files this work did not touch.
- G3: `scheduled_retire_shows_as_dnf_other_and_moves_to_the_back` passes unchanged (DNF "other" at the retirement tick, last place, speed below 0.5 m/s 1200 ticks later).
- New unit tests (`crates/sim-driver/src/decision/hazard/tests.rs`, 6): (a) a flagged entry latches at `v_self = 0`, the unflagged one does not; (b) the path-shaped check accepts geometries the old check rejects (s_c 930-980, 1010-1110, 1140-1180 with the reference trajectory, the left-hander after the F0 stop) and never a target outside the limits; (c) a car ahead on the target is ignored, a car alongside rejects that side, 15 m behind is checked and 25 m behind is not, no target while `|t_dot| > 0.3`; (d) `S_STAND` (formula; 8 m with no side) and the stand-off cap (formula, zero inside, none once the committed path clears the car, none unflagged); the yellow zone (-50..+200 m, 0.85 of the profile); the retire plan (stop point, nearer limit, park offset).

## 5. Open question for Opus (stop rule)

The contract as approved cannot pass R1 where it matters (a follower within about 80 m of the hazard when it retires at speed, the normal case in a pack) and has two further defects (R3, R6). The code follows the contract (4.1-4.4 as written); the failures are in the design, not in a deviation. Decisions needed, in the order they matter:

1. A car inside `S_STAND` behind a stopped flagged car: what lets it pass? The contract points at C1 with a trigger distance of at least `S_STAND` (not 25 m), or a creep rule (the stand-off cap does not go to zero inside `S_STAND` but allows a low speed so the car closes to where a pass is possible), or a pass that does not need the Planner's transition from standstill.
2. Check (ii) with a standing queue: a car 18.7 m behind that is laterally 1.5 m from the target blocks the head of the queue (`OTHER_CARS_REAR_M`, `hazard.rs::evaluate_lateral_target`). Should standing cars behind (speed below a threshold) be exempt?
3. The retiring car's park offset has to hold along the whole braking zone (R3, FC): limit it per station to `limit - (half_width + 0.3)`; and the park side has to be reachable in the stopping distance (R6, FB): the choice of the side or the size of the offset has to use the transition length.
4. R1 asks every running car within 200 m behind to be past in 30 s: a queue of 18 cars then needs a throughput of about one car per 1.5 s.

No further fix was attempted (CLAUDE.md section 4 and the task's fail rule).

## 6. Run 2 (Amendment 1, implementation f9c0e48; one run per fixture, nothing re-run or tuned)

Contract: [stopped-car-on-track.md](stopped-car-on-track.md) Amendment 1 (A1.1-A1.5, Opus APPROVED 2026-11-18). Fixtures F0 = FA (T 7200), FB (T 10380), FC (T 7440) and rows R1-R6 are the preregistered ones of section 1 (the same harness, `stopped_car run <T>`; the only later change to the harness is the extra fields of the `diag` mode used in section 6.3). The raw outputs are `target/stopped-car/run2_<T>.txt` (not committed; failure 1 is kept in section 2).

### 6.1 Regression (blocking), before the rows

- G1 `cargo test --release --workspace`: **901 passed, 0 failed**, 214 ignored (896 of failure 1 plus 5 net new unit tests). No frozen digest moved (fixture 11, `blue_flag_transport`, `task4_4_inactivity` (b), the `no_signal_golden` goldens, `no_schedule_is_bit_identical`, `an_unflagged_hazard_slice_changes_nothing_and_a_flag_does` all pass unchanged). `pb2_session_equivalence` (SIM_THREADS 14): runner and session both **0xe928535caac4a0de** over 114120 ticks.
- G2: `cargo clippy --release -p sim-driver -p sim-core -p sim-session --all-targets` shows no warning in any file of this work (53 warnings, all in files not touched); `-D clippy::disallowed_methods` (DetMath) clean for sim-driver.
- Unit tests (`crates/sim-driver/src/decision/hazard/tests.rs`, 11 in the module): A1.1 (18.7 m behind at 0 m/s does not reject, 0.9 m/s closing does not, 2 m/s closing does, alongside does, 25 m behind not checked); A1.2 formula, continuity at `D_EYE` (10 m/s), zero at `D_WAIT`, hazard speed added, absent when the committed path clears the car, for the car passed by eye and for an unflagged car; A1.3 trigger (speed, range, flagged), fixed side for two followers, the min/max rule, the beside guard, release and the way back, the rear check inside the side choice; tracker (feed-forward, clamp, steady state on a 0.053 1/m arc within 0.2 m at 10 m/s); A1.4 window offset on the FC geometry (every window, every 5 m station, only park-ward), reachability extension (6 m move at 12 m/s: extended, cap never above the speed; short move: none), aim never closes on a car alongside; A1.5 (target `None` in a yellow zone, chosen without a flag).

### 6.2 Rows

| row | F0 = FA (T 7200) | FB (T 10380) | FC (T 7440) |
|---|---|---|---|
| R1 pass | PASS: 34 approaches, all past in 3.8-24.6 s (first wave cars 6-14: 21.3, 22.7, 20.0, 18.4, 17.1, 18.0, 18.1, 17.7, 24.6 s; deadline 30 s), min lateral clearance 0.15 m (car 15) to 1.39 m on the first wave | PASS: 39 approaches, 3.8-11.8 s; min clearance 0.64 m (cars 8, 9) and 0.69 m (car 6, second wave) = eye passes, all others 5.95-6.62 m (on the line side) | PASS: 41 approaches, 3.6-9.3 s, min clearance 10.25-11.53 m |
| R2 contact | **FAIL**: 2 events: tick 8391 cars 13-14 depth 0.053 m; tick 8432 cars 12-13 depth 0.047 m | PASS: 0 | PASS: 0 |
| R3 limits | **FAIL**: car 14, 1982 car-ticks, max 6.453 m beyond, first at tick 8524 | **FAIL**: car 6, 33 ticks, max 0.105 m (first tick 16535); car 14, 25 ticks, max 0.053 m (first tick 16702) | PASS: 0 cars (the hazard car included) |
| R4 other retired | PASS | PASS | PASS |
| R5a yellow speed | PASS: 34 crossings, none above the limit | **FAIL**: 26 of 39 crossings above 0.85 v_profile + 1.0 = 14.93 m/s, at 15.18-17.58 m/s (first wave 12 cars 15.18-17.32, second wave 14 cars 15.50-17.58) | PASS: 41 crossings |
| R5b order | **FAIL**: 4 changes (14-15 t8812, 14-16 t8909, 14-17 t9009, 14-18 t9225) | **FAIL**: 2 changes (9-10 t11089, 6-7 t16384) | PASS: 0 |
| R6 retiring car | PASS: stops at tick 8179, s 1256.0, t -7.18; 504.2 m (budget 524.3); mean 3.89 m/s^2; park side right; withdrawn +7201 ticks | PASS: stops at tick 10656, s 3317.8, t -5.99 (on the right, out of the line's path at the hairpin inside, which is at about +3.5); 28.7 m (budget 48.8); 3.30 m/s^2; withdrawn +7201 | PASS: 418.0 m (budget 438.1); 3.89 m/s^2; left, t +7.18; withdrawn +7201 |

Verdict: **F0/FA FAIL (R2, R3, R5b), FB FAIL (R3, R5a, R5b), FC ALL PASS.** No criterion was changed. Against failure 1: R1 now passes in all three fixtures (F0 0 of 53 and FB 0 of 57 before), R4 passes everywhere (18/22 stall retirements before), R6 passes everywhere (FB side, which failed), FC passes entirely (R3 was the hazard car 0.756 m out).

Stated before the run (A1.7 item 4): the F0 train passed in single file on the left by eye, the FB hazard stopped at the right (outside) edge near t -6.2 (observed -5.99, out of the line's path), FC as before. The named risk (R1 for the tail of the F0 train) did not materialise (last pass 24.6 s).

### 6.3 Evidence and diagnosis (read-only, nothing was patched; `stopped_car diag`, `target/stopped-car/diag2_*.txt`)

**F0 R2, R3, R5b are one chain: a rear-end contact at the tail of the queue.**
- The F0 queue: cars 12 and 13 stand or crawl 42-60 m behind the hazard (v 0-7 m/s) while the pass by eye serves the cars ahead of them one per about 1.4 s (cars 6-11 pass the hazard at ticks 8477, 8562, 8644, 8731, 8807, 8937). The followers keep arriving at speed: at tick 8325 car 14 is at 29.1 m/s, 21.7 m (centre) behind car 13, which is at 16.7 m/s and braking for the standing car 12 (car 13: 20.1 -> 3.5 m/s in 90 ticks, about 11 m/s^2).
- Contact at tick 8391 (car 14 at 18.4 m/s at tick 8385 on car 13 at 4.2 m/s, depth 0.053 m). Car 13's speed then jumps 3.5 -> 10.5 m/s; both cars command steering lock from tick 8395 (`last_input.steer` -0.14, -0.46, -0.82, then -1.00 by about 8410; psi 0.0 -> -0.2 ... -1.4 rad: a spin). Car 14 enters REJOIN ("Recovering", tick about 8455) at t -5.0 and slides out at 0-3 m/s to t -9.7, 6.45 m beyond the limit, and stays there 1982 car-ticks (R3). The second contact (8432, cars 12-13) is the rotated car 13 against the standing car 12 (R2). The 4 order changes of R5b are cars 15-18 passing the stranded car 14 inside the zone (8812-9225), a consequence of R3.
- Where the code lets this happen: the only bounds on a car arriving at the standing tail are the ordinary lead law (`interaction.rs:413 safe_speed`, `assess_with` at `interaction.rs:611`) and the yellow cap `0.85 v_profile` (`hazard.rs:444`, applied through `driver.rs:927`), which is far above a safe speed for a standing tail. The new approach cap (`hazard.rs:374 approach_cap`) acts only on the flagged car, 40-60 m beyond the tail, and equals 38.7 m/s at 200 m. Nothing in Amendment 1 slows the field for the standing queue ahead of the hazard. This is a gap in the design (a queue-end rule), not a deviation of the implementation.

**FB R5a: the yellow cap is a station cap, the hairpin profile falls steeply.**
- Limit 14.93 = 0.85 x 16.4 (`v_profile(s_H)`) + 1.0. Cars arrive at the apex region at 17-19 m/s, still braking: car 14 (first wave) at tick 11328: 19.4 m/s at ds 9.6 m behind the hazard, `v_tgt` 17.5, brake 0.0-0.2; it crosses at 17.3 m/s. The cap applies as `0.85 v_profile(s_ego)` at the ego's own station (`hazard.rs:444-446`); the Planner's braking plan before the apex follows the profile's look-ahead, not the factor of 0.85, so the car crosses the hazard station at about the normal hairpin speed (profile 16.4) plus the braking lag. 26 of 39 crossings exceed the limit by 0.2-2.6 m/s. (Failure 1 passed this row only because nobody passed.)

**FB R3: the way back to the line crosses the hairpin exit at a large heading angle.**
- Car 6, second approach: it passes the hazard by eye on the track side (clearance 0.69 m), then the "back" phase (`eye.rs:278-296`, cap 10 m/s) steers to the line, which at the hairpin exit is 9 m away laterally. t goes from -3.1 to +6.3 in 150 ticks with psi up to 0.78 rad (tick 16476: t 2.87, psi 0.748, mode Following). The aim is clamped on the body centre only (`eye.rs:114 body_bounds`: limit minus half width minus 0.3 m); the yawed footprint is not considered, so the wheel contact points end 0.105 m (car 6) and 0.053 m (car 14) outside the left limit.

**FB R5b: a car passing by eye is overtaken by a car on the line.**
- 9-10 (t11089): car 9 passes by eye (clearance 0.64 m, pass at 11014), car 10 passes on the line (6.58 m, pass at 11044), and overtakes car 9 while car 9 is still in the back phase at 10 m/s (`eye.rs` cap `V_EYE`, line 285-290). 6-7 (t16384): the same pattern (car 6 by eye 0.69 m at 16346, car 7 on the line 6.62 m at 16363). The contract allows no order change in the zone (R5b); a by-eye pass at 10 m/s beside cars that only meet the yellow cap makes some inevitable in FB.

### 6.4 Status

- Second failure of this contract. A1.7 item 5 and CLAUDE.md section 4: no patch before Opus reviews the whole design. No row was changed or relaxed; nothing was re-run.
- Not run because a row failed: the Engineering View screenshot (`?retire=5@120`), the WASM rebuild, the independent Opus audit.
- Findings for the review: (1) a queue-end rule is missing (F0 R2/R3/R5b); (2) the yellow cap does not anticipate a falling profile (FB R5a); (3) the back phase and the aim ignore the yawed footprint and cross a hairpin exit at 10 m/s (FB R3); (4) a by-eye car and a line car sharing a yellow zone change places (FB R5b).

## 7. Run 3 (Amendment 2, implementation f85258c; one run per fixture, nothing re-run or tuned)

Contract: [stopped-car-on-track.md](stopped-car-on-track.md) Amendment 2 (A2.2 yellow limit over the zone stations, A2.3 no passing in a yellow zone, A2.4 way back bounded in heading and yawed aim clamps; Opus APPROVED 2026-11-18). Fixtures F0 = FA (T 7200), FB (T 10380), FC (T 7440) and rows R1-R6 are the preregistered ones (section 1, the same harness, `stopped_car run <T>`, unchanged). Raw outputs `target/stopped-car/run3_<T>.txt`, diagnostics `diag3_*.txt` (not committed).

### 7.1 Regression (blocking), before the rows

- G1 `cargo test --release --workspace`: **903 passed, 0 failed**, 214 ignored (901 of run 2, one yellow test replaced, two new tests). No frozen digest moved (fixture 11, `blue_flag_transport`, `task4_4_inactivity` (b), the `no_signal_golden` goldens, `no_schedule_is_bit_identical` and `an_unflagged_hazard_slice_changes_nothing_and_a_flag_does` all pass unchanged). `pb2_session_equivalence` (SIM_THREADS 14): runner and session both **0xe928535caac4a0de** over 114120 ticks.
- G2: clippy shows no warning in any file of this work (53 warnings, the same count as before, none in `decision/hazard*`, `driver.rs` or `decision.rs`).
- Unit tests (`crates/sim-driver/src/decision/hazard/tests.rs`, 13 in the module): A2.2 (`the_yellow_limit_is_braking_aware_over_the_zone_stations`: never above the old station cap inside the zone, never above the hazard-station term, anchored upstream, `None` past `s_H + 50` and beyond `look_ahead + 200`, `None` without a flag, the FB geometry at s 3150-3318); A2.3 (`queue_cap_follows_every_running_car_ahead_in_the_zone`: the F0 tick-8310 car 13 at 20.1 m/s, 1.9-5.4 m to the side, binds at `safe_speed(20.1, g, v, 4, tau)`; no binding at equal speed beyond `D0 + v tau`; skips a flagged car, a car off the track, a car alongside, a car beyond the look-ahead and a fast car 250 m upstream of the hazard; takes a slow one; applies when only `c` is in the zone; `None` without a flag); A2.4 (`the_way_back_is_bounded_in_heading_and_the_aim_uses_the_yawed_footprint`: kinematic back phase at 10 m/s for a 9 m move keeps `|psi| <= 0.2`; the aim clamp shrinks by the projected half width). The earlier A1 tests pass unchanged.

### 7.2 Rows

| row | F0 = FA (T 7200) | FB (T 10380) | FC (T 7440) |
|---|---|---|---|
| R1 pass | PASS: 34 approaches, all past in 3.9-23.8 s (first wave cars 6-14: 22.4, 23.8, 19.4, 17.5, 15.8, 15.9, 16.0, 15.9, 16.4 s; second wave 3.9-4.0 s; deadline 30 s), min lateral clearance 0.23 m (car 14) | PASS: 33 approaches, 3.8-28.0 s (car 23 28.0 s, 2 s inside its deadline; the rest 3.8-12.8 s), min clearance 0.11 m (car 16, second wave) and 0.60-0.65 m (cars 6, 8), others 5.9-6.9 m | PASS: 41 approaches, 4.4-11.1 s, min clearance 9.49-11.37 m |
| R2 contact | PASS: 0 | **FAIL**: 41 events, depth 0.000-0.038 m: cars 15-16 (ticks 11919-11977, 4 events), 15-17 (12188-12216, 12937-12943), then the queue behind them (17-18, 18-19, 19-20, 21-22, 22-23, 15-19; first 11919, last 13535) | PASS: 0 |
| R3 limits | PASS: 0 cars | **FAIL**: car 15, 398 car-ticks, max 4.723 m beyond, first at tick 13069 | PASS: 0 cars (the hazard car included) |
| R4 other retired | PASS | PASS | PASS |
| R5a yellow speed | PASS: 34 crossings, none above the limit | **FAIL**: 1 of 33 crossings above the limit: tick 10588 car 6 at 15.36 m/s against 15.22 (the hazard was still moving at 3.9 m/s). 26 of 39 in run 2 | PASS: 41 crossings |
| R5b order | PASS: 0 | **FAIL**: 1 change (15-16, tick 12078) | PASS: 0 |
| R6 retiring car | PASS: stops tick 8179, s 1256.0, t -7.18; 504.2 m (budget 524.3); 3.89 m/s^2; park side right; withdrawn +7201 | PASS: stops tick 10656, s 3317.8, t -5.99; 28.7 m (budget 48.8); 3.30 m/s^2; right; withdrawn +7201 | PASS: 418.0 m (budget 438.1); 3.89 m/s^2; left, t +7.18; withdrawn +7201 |

Verdict: **F0/FA ALL PASS, FC ALL PASS, FB FAIL (R2, R3, R5a, R5b).** No criterion was changed. Against run 2: F0 R2 (2 contacts), R3 (car 14 6.45 m out) and R5b (4 changes) now pass, with the same R1 (last pass 23.8 s); FB R5a fell from 26 violations to 1 (0.14 m/s over); FB R3 car 6 (0.105 m) and car 14 are no longer out, but car 15 left the track 4.7 m after a spin; FB R5b fell from 2 changes to 1; FC unchanged (all pass). The expectations stated before the run (A2.6 item 4) held for F0 (car 14 joins the queue, no contact, no excursion, no order change) and FC; for FB they held for the way back of the cars that come back alone, not for a by-eye car that comes back beside a line car.

### 7.3 Evidence and diagnosis (read-only, nothing was patched; `stopped_car diag`, `target/stopped-car/diag3_fb*.txt`)

All four FB failing rows are one chain at the second approach pair, plus a 0.14 m/s overshoot.

**FB R2, R3, R5b: car 15 returns to the line beside car 16 and spins (cars 15-16, ticks 11819-11985).**
- Car 15 passes the hazard by eye on the right (clearance 0.62 m, tick 11725) at 10 m/s; car 16 passes on the line side (t +3 to +4.6, 6.7 m clearance) at 8-13 m/s. They are 5.3 m apart in station (centre) and 4.9 m in `t` at tick 11865 (car 15 t -0.41, car 16 t +4.48), so the bumper gap of car 15 to car 16 is `ds - hl - hl` about 0.5 m or less: **alongside (g <= 0)**.
- Car 15 completes the hand-back at tick 11865 (Planner offset path from tick 11865, mode FreeAir) at psi 0.23 rad against the track tangent (the line itself is turning, so the heading against the line is small) and 4.9 m from the line; its aim, then the Planner's, move it to the left, toward the lane of car 16: t -0.41, 0.03, 0.47, 0.91, 1.12 at ticks 11865-11925 with psi 0.23 -> 0.37, while car 16 slows from 13.8 to 7.7 m/s (mode Avoiding/Following, `v_safe_car` 15 = car 15, at t 3.3-4.5). Closing laterally 2.2 m at 4 m behind.
- A2.3 does not apply to this pair: `queue_cap` counts a car only with a positive bumper gap (`hazard.rs`, `queue_cap`: `if g <= 0.0 { continue; }`), and the contract leaves a car alongside to the existing laws (A2.3, named residual risk "two cars arriving alongside"). The existing laws did not keep them apart: contacts 15-16 at ticks 11919 (0.021 m), 11951, 11956 (0.000 m), 11977 (0.038 m); psi of car 15 0.37 -> 0.56 (11955) -> 0.79 (11970) -> 1.2 (11985); REJOIN from 11985 (`Recovering`, psi -1.9 at 12960, speed 2-9 m/s).
- Car 15 stays in REJOIN for about 1000 ticks in the exit of the hairpin and slides out to t -9.9 at tick 13069 on (R3: 4.723 m beyond, 398 car-ticks); the other 37 of the 41 contacts (R2, depth <= 0.038 m): cars 15-17 (10 events, ticks 12188-12216 and 12937-12943), one 15-19, and 26 between cars 17-23 queued behind the stranded car 15. Car 16 passes the stranded car 15 inside the zone (R5b, tick 12078).
- Where the code lets this happen: `hazard/eye.rs` back phase (`back_aim`, the Planner hand-back test `HANDBACK_*`) hands a car at psi 0.23 rad and 4.9 m from the line back to the Planner beside a line car; no law considers the car overlapping in station (`queue_cap` skips g <= 0, `interaction.rs` in-path/side clearance see 2-3 m lateral gap as clear). This is the residual risk A2.3 named, not a deviation of the implementation.

**FB R5a: one crossing 0.14 m/s above the limit at the moving hazard (car 6, tick 10588).**
- Car 6 is the car behind the retiring car at the retirement (centre 5.5 m at tick 10564, 4.9 m/s hazard speed). It crosses the hazard's current station at 15.36 m/s with `v_free` (the planned speed) 13.7 m/s and brake 0.0-0.07 (diag every 4 ticks, 10564-10608: v 14.1-15.6 while `v_free` 13.7-14.4): the car runs 1.7 m/s above its own planned cap through the apex, because the pedal is lagging, not because the cap is missing. The limit is `0.85 v_profile(s_H) + 1.0` at the hazard's station at the crossing (15.22 m/s): a 0.14 m/s overshoot, the only violation (26 in run 2).

### 7.4 Status

- Third run: F0 and FC pass all rows (R1-R6); FB fails R2/R3/R5a/R5b. This is the third failure of this contract (the contract's first run failed in all three fixtures, run 2 in F0 and FB, run 3 in FB). CLAUDE.md section 4: no patch before an Opus decision; the contract's rule that a second failure of the same contract goes to a whole-design review applies again (the review of A2.0 left the alongside case open by name). No row was changed or relaxed; nothing was re-run.
- Not run because a row failed: the Engineering View screenshot (`?retire=5@120`), the WASM rebuild, the independent Opus audit.
- Findings for the next decision: (1) alongside (g <= 0) is exactly the case that ends FB: the by-eye car coming back and the line car are overlapping in station within a 2-3 m lateral gap; the back phase gives the car back to the Planner at psi 0.23 rad (the line's own heading in the hairpin) and a 4.9 m lateral offset; (2) the 0.14 m/s R5a overshoot at the moving hazard is a speed-loop lag, not a cap; (3) F0 is clean (R1 worst 23.8 s of 30 s).

## 8. Run 4 (Amendment 3)

Contract: [stopped-car-on-track.md](stopped-car-on-track.md) Amendment 3 (A3.2-A3.6, Opus APPROVED 2026-11-18). Fixtures F0 = FA (T 7200), FB (T 10380), FC (T 7440) and rows R1-R6 are the preregistered ones (section 1, the same harness, `stopped_car run <T>`, unchanged).

### 8.1 Cause check before the patch (A3.8 item 1; code of f85258c plus a read-only telemetry accessor)

The harness `diag` line now prints the eye phase (`eye`: 0 idle, 1 latched, 2 way back) and whether the track-frame tracker wrote the steering this tick (`trk`), read through the new read-only `Driver::eye_status()` (a telemetry field of the Driver; nothing in the control path reads it). `stopped_car diag 10380 11640 12100 5 15 16`, raw `target/stopped-car/diag4_fb.txt` (not committed). Car 15, state changes of `(eye, trk, rejoin)`:

| tick | eye | trk | rejoin | note |
|---|---|---|---|---|
| 11645-11755 | 1 (latched) | true | false | passes the hazard by eye (t -3.3) |
| 11760 | 2 (way back) | true | false | ds -10.1, t -3.19, v 10.2 |
| 11760-11980 | 2 | true | false | never 0: no hand-back to the Planner (t -2.4 at 11800, 0.03 at 11880, 1.33 at 11960; the car-16 line is at about +4.5) |
| 11985-12100 | 2 | **true** | **true** | REJOIN active (psi 1.67 at 12000, -3.0 at 12040, speed -1.7 to 0.1) and the tracker still writes the steering |

Sampled every 5 ticks (92 samples: eye 1 for 23, eye 2 for 69, tracker true in all 92, rejoin true in 24, all with eye 2). Cause 1 (car 15 in the back phase from about 11725-11760 and never handed back) and cause 3 (the tracker writes the steering while REJOIN is active) of A3.1 are both **confirmed**. Proceeding with the patch.

Nothing in the harness changed between run 3 and run 4 except the diagnostic fields of `diag` (8.1). Raw outputs `target/stopped-car/run4_<T>.txt` (not committed; the numbers below are copied from them). Implementation: b123ec1 (A3.2-A3.6; the cause-check commit is a66dcf2).

### 8.2 Regression (blocking), before the rows

- G1 `cargo test --release --workspace`: **908 passed, 0 failed**, 214 ignored (903 of run 3 plus 5 new tests: A3.2, A3.3, A3.4, A3.6 unit tests and the A3.5 integration test `hazard_rejoin`). No frozen digest moved (fixture 11, `blue_flag_transport`, `task4_4_inactivity` (b), the `no_signal_golden` goldens, `no_schedule_is_bit_identical` and `an_unflagged_hazard_slice_changes_nothing_and_a_flag_does` all pass unchanged). `pb2_session_equivalence` (SIM_THREADS 14): runner and session both **0xe928535caac4a0de** over 114120 ticks.
- G2: clippy (`cargo clippy --release -p sim-driver -p sim-core -p sim-session --all-targets`): 39 warnings before and 39 after, none in a file of this work.
- The A3.5 test fails without the rule (235 ticks with the pass active or the tracker writing while REJOIN is active) and passes with it.

### 8.3 Rows

| row | F0 = FA (T 7200) | FB (T 10380) | FC (T 7440) |
|---|---|---|---|
| R1 pass | PASS: 35 approaches, all past in 3.9-23.3 s (first wave cars 6-23: 13.1-23.3 s, second wave 3.9-4.1 s; deadline 30 s), min lateral clearance 0.39 m (car 11) | PASS: 34 approaches, 3.9-13.2 s; min clearance 0.64 m (car 4, by eye), the others 6.1-6.8 m (line side) | PASS: 41 approaches, 4.4-11.2 s, min clearance 9.45-11.37 m |
| R2 contact | PASS: 0 | PASS: 0 (41 events in run 3) | PASS: 0 |
| R3 limits | PASS: 0 cars | PASS: 0 cars (car 15 was 4.723 m out in run 3) | PASS: 0 cars |
| R4 other retired | PASS | PASS | PASS |
| R5a yellow speed | PASS: 35 crossings, none above the limit | PASS: 34 crossings, none above the limit (car 6 at 15.36 against 15.22 in run 3) | PASS: 41 crossings |
| R5b order | PASS: 0 | PASS: 0 (1 change in run 3) | PASS: 0 |
| R6 retiring car | PASS: stops tick 8179, s 1256.0, t -7.18; 504.2 m (budget 524.3); 3.89 m/s^2; park side right; withdrawn +7201 | PASS: stops tick 10656, s 3317.8, t -5.99; 28.7 m (budget 48.8); 3.30 m/s^2; right; withdrawn +7201 | PASS: stops tick 8333, s 1427.9, t +7.18; 418.0 m (budget 438.1); 3.89 m/s^2; left; withdrawn +7201 |

Verdict: **F0 = FA ALL PASS, FB ALL PASS, FC ALL PASS.** No criterion was changed or loosened; nothing was re-run or tuned. R5a was run as written (the contract question about a moving hazard stays open and unused: the row passed).

### 8.4 Expected before the run (A3.8 item 5) against what happened

FB: car 16 does not overlap car 15 any more (R2 0, R3 0, R5b 0); every crossing is at or below the limit (R5a). The named risks did not materialise: the FB tail is 13.2 s (28.0 s in run 3) and F0's worst is 23.3 s of 30 s (23.8 s in run 3). F0 and FC match run 3 (all pass), the numbers moving slightly.

### 8.5 Status

- Run 4: all rows of all three fixtures pass. The contract's acceptance rows are met.
- Not done: the Engineering View check `?retire=5@120` (contract 6.4) and the independent Opus audit (contract 6.6, frozen crate `sim-driver`; diff range `f85258c..HEAD`, files `crates/sim-driver/src/decision/hazard.rs`, `hazard/eye.rs`, `hazard/tests.rs`, `decision.rs`, `driver.rs`, `tests/hazard_rejoin.rs`).
- Named in the code, not run here: the A3.6 pedal cut for the REJOIN, pit and retiring-car exclusions is a condition in `driver.rs` (the formula `pedal_cut` has the unit test); the A3.5 integration test covers the steering and the pass state.

## 9. Engineering View check and independent Opus audit (2026-11-18)

**Engineering View** (`?retire=5@120`, WASM from fec3ac1): car 6 retires at 120 s, brakes gently to the right edge and is stopped at s 1256, t -7.2 by 140 s; cars 7-9 pass it at 1-4 m/s around 140 s and are back at racing speed by 160 s; car 6 is withdrawn by 260 s. The tower keeps #7-#24 in order; only car 6 is retired (failure 1 of the same case: 4 retired).

**Independent Opus audit** of `cd824ee..fec3ac1`: **APPROVED WITH NOTES**, nothing blocking (diff read, no tests run). Invariants OK (only ControlInput written, sim-core passes `track_hazards` through, no RNG, DetMath trig, `wrap_s`/`signed_delta_s`). Flag-free bit identity holds by construction (all-false slice every tick; the REJOIN step moved ahead of code that neither reads nor writes it). `Driver::eye_status` stays (read-only, like `rejoin_status`).

Notes (1 and 2 fixed by Amendment 4, section 10):
1. A hazard flag can stay set for the rest of the race (`sim-session/src/lib.rs:771-779`): recovery starts only once the retiring car first drops below 0.5 m/s; a retiring car in REJOIN Roll (`driver.rs:1072`, `roll_throttle` ignores the retire cap) may never stop, so it is never held or withdrawn and its yellow zone lasts. The contract (line 51) has the same gap. Suggested: withdraw N s after retirement regardless.
2. The back phase has no timeout (`eye.rs:359-384`): with line-side traffic the A3.4 give-way can keep a car at `V_EYE` off-line until hand-back, possibly over 120 s. Suggested: a timeout or a release once the line beside it is clear (contract question).
3. `RetireStop` reads the car's true state (as the pit code does for its own car): acceptable.
4. The hazard unit tests compile only with `feature = "serde"` (on by default).

## 10. Run 5 (Amendment 4: audit notes 1 and 2)

Contract: [stopped-car-on-track.md](stopped-car-on-track.md) Amendment 4 (Opus APPROVED 2026-11-18).
- A4.1: a latched hazard car that has not stopped 2700 ticks (45 s) after its retirement is withdrawn at once (`sim-session::recovery_due`, `STOP_TIMEOUT_TICKS`).
- A4.2: after 600 ticks (10 s) on the way back the eye pass sets no speed cap of its own (`EyeCmd::cap: Option<f64>`, `BACK_CRAWL_TICKS`). The aim, the give-way and the hand-back are unchanged, and the yellow, approach and queue caps still apply.

Regression:
- `cargo test --release --workspace`: **909 passed, 0 failed**, 214 ignored. That is 908 plus the new `a_hazard_car_that_never_stops_is_recovered_after_the_stop_timeout`; the eye-pass test gained the A4.2 checks.
- `pb2_session_equivalence` (SIM_THREADS 14): runner and session both **0xe928535caac4a0de**.
- clippy: 39 warnings before and after, none in a file of this work.

Rows: `stopped_car run <T>` for F0 = FA (7200), FB (10380) and FC (7440). Each output is **byte-identical to run 4** apart from a compiler warning line, so every row R1-R6 passes with the numbers of section 8.3. As A4.3 expected, neither rule changes these fixtures: the retiring car stops 276-979 ticks after its retirement (limit 2700), and the identical outputs show that no back phase lasting over 10 s depended on the eye cap.

Independent Opus audit (bounded, diff of the crates plus A4): **APPROVED**. Both rules are implemented as written, with no correctness or invariant issue. Two non-blocking notes:
- a car withdrawn by the timeout keeps `hold_start` None, which no code reads afterwards;
- the reset of the back count was only tested on a fresh pass. The test now also checks a second back phase on the same pass.

WASM rebuilt (single and multi-thread).
