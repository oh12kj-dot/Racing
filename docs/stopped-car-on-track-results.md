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
