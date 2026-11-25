# Overtaking v3: how passes really come about, and what the simulator lacks (Opus, 2026-11-26)

User: ひろげる (three ways of passing: a run on the straight, a dive, punishing a mistake). Before designing A (the straight), the real mechanism was read
from the data. Measurement only; no code changed.

**Real:** IMSA GT, VIR 2022-2026 race time cards (read in the browser, nothing saved), 3 349 sector-laps with a follower under 0.5 s at the sector start and
the lead less than 3 s slow; 163 passes inside a sector. **Simulator:** present code, attacks on, mistakes on, 8 races of 26 min, 24 cars,
`tools/overtaking_passes_sector.py` (same rule, sectors at the real time shares): 1 330 sector-laps, **4 passes**.

## 1. The tow is not how they pass

- Top speed of the passer in the lap of the pass against its own median: 0 (p25 -0.5, p75 +1.0 km/h), not higher than in close laps without a pass (+1.5).
  The passed car's is lower in a quarter of cases (p25 -5.2, p10 -21 km/h).
- Straight measured with the corrected tyre and line (two blind cars, equal): 0.25 s behind at the start of the main straight the front axle is 9.1 m behind the mirror at
  the brake point with today's tow (0.15 to 40 m), and 0.7 m ahead with 0.30 to 100 m. But matched to the real top-speed gain (+2.7 km/h at 0.35-0.45 s, +0.9 at 1.1-1.6 s;
  measured here by the gap, control subtracted: +2.2 at 0.40 and 0 at 1.35) the tow must be **weaker close and longer** (about 0.065 to 150 m), which makes the run worse. So A is
  not the real mechanism and gets no new model. (A longer, weaker wake is a calibration item, S5.)

## 2. What passes look like

| | passes | close sectors without |
|---|---|---|
| gap at the sector start (median) | **0.19 s** (p25 0.13) | 0.38 s |
| closing in the sector before | **0.20 s** | 0.05 s |
| the lead's loss in the sector before | **0.32 s** (p75 0.73) | 0.10 s |
| pace advantage per lap | 0.27 s | 0.03 s |

- **Two steps:** the lead loses time in a sector (a slip, a slow exit), the follower closes to under 0.2 s, and the pass comes at the next braking zones. 53 % of passes follow a
  lead loss of 0.3 s or more (87 of 163; these are 29 % of the sector-laps), 20 % more follow a closing of 0.15 s or more without it.
- **The chance turns on at 0.2 s:**

| gap at the sector start | real: share of sector-laps | real: passed | simulator: share | simulator: passed |
|---|---|---|---|---|
| < 0.1 s | 1.7 % | **45 %** (26 of 58) | 0 % | - |
| 0.1-0.2 | 7.2 % | **26 %** (62 of 240) | 4 % | 0 of 56 |
| 0.2-0.3 | 18.2 % | 5.6 % (34 of 610) | 41 % | 4 of 541 (0.7 %) |
| 0.3-0.4 | 34 % | 2.6 % (30 of 1 141) | 28 % | 0 of 378 |
| 0.4-0.5 | 39 % | 0.8 % (11 of 1 300) | 27 % | 0 of 355 |

## 3. What the simulator already does, and what it does not

- **It does: the approach.** After a lead loss of 0.3-0.6 / 0.6-1 s the follower closes (median) +0.10 / +0.01 s; real +0.08 / +0.12. After 1 s or more +0.22; real +0.22. The follower itself loses
  about as much as the lead, in both. The pace differences are the same (0.2 s/lap or more: 29 % of sector-laps in both).
- **It does not: the execution.** Where the conditions are the same the pass does not come: gap 0.1-0.2 s 0 of 56 against 26 %, lead loss 0.3 s or more 0 of 169 against 9 %, closing of
  0.3 s or more 0 of 105 against 16 %.
- **It does not: the close end.** 4 % of sector-laps under 0.2 s against 8.9 %, and 41 % at 0.2-0.3 s against 18 %: cars pile up at about 0.25 s (the floor of `overtaking-v3-gap.md`).
- **Big losses are rarer:** 1 s or more in 1 % of the sectors before, real 8 % (below 1 s they match: 8 and 4 % against 13 and 7.5 %).

## 4. Consequence for the design

- **One move, many openings.** The execution is the dive to the limit (design 4.3). Its openings (a slip, a closing follower, pace) exist and need no new behaviour. A is dropped, C needs no
  separate trigger: what it needs is the execution and the close end.
- **The normal braking margin (P4) gets a real target:** the pass chance by gap in the table above (45 / 26 / 5.6 / 2.6 / 0.8 % per sector), with the passer's net loss (+0.08 s) and the passed car's
  (0.78 s). One number is free (the margin of the lead's normal braking against the limit); five shares and two losses check it. Nothing is chosen.
- The close end: what holds the cars at 0.25 s is the braking-zone growth (reaction lag in the safety bound, 2 m plus `h`) and, before Pressure, the 0.4-0.9 s law. In Part S / G.
- S5 also gets: losses of 1 s or more at the real rate, the wake's range.

Order unchanged: Part S first (S1, S0, S2, S3, ...), then the prototype is repeated on the repaired car with the free margin fitted on this table, then the
production version.
