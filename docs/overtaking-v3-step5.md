# Overtaking v3, A2: mistakes of realistic size (Opus, 2026-11-21)

Asked by the user ("Start it", after the plan `overtaking-v3-plan.md` §3 A2). A1 is `overtaking-v3-step4.md`.

## 1. Real data (sourced)

IMSA WeatherTech, VIR 2026, the race time cards (GTD and GTD Pro only, 21 GT3 cars, 84 laps), read with pypdf.
- Method: green laps only. Excluded: lap 1, the last lap, pit laps and out-laps, yellow laps (the field's median is 4 s or more above the race's), laps 20 s or more slow.
- Each lap is compared with the median of the 7 laps around it in its stint.
- Script: `tools/lap_outliers.py`.

| | clean spread (IQR) | 0.3-0.5 s slow | 0.5-1.0 s | 1.0-2.0 s | 2.0-5.0 s | 5-20 s |
|---|---|---|---|---|---|---|
| GTD Pro (8 cars, 565 laps) | 0.19 s | 4.6% | 3.9% | 0.9% | 0.2% | 0.4% |
| GTD (13 cars, 882 laps, Pro-Am line-ups) | 0.31 s | 5.9% | 6.5% | 3.2% | 0.8% | 0.2% |
| the simulator now (run a1d, 26 races, 20 884 laps) | 0.15 s | 3.2% | 3.6% | 0.6% | 3.0% | 0.0% |

- The real laps include traffic (lapping, fights), so the mistake-only rates are at most these.
- The simulator's 2-5 s laps are traffic: blue-flag yielding and queues.
- The simulator's mistakes now are 1% steering and 5% brake wobbles. Solo they lose almost nothing.
- So the gap is **driver errors that cost 0.5-2 s**: about 4-5% of laps for professionals, about 10% with amateurs in the line-up.

## 2. Rule

- A **corner mistake** can happen at each braking-zone entry.
- Randomness decides only whether it happens, which kind, and how badly (a cause). The physics decides the time lost.
- Four kinds, equally likely; each acts only through the controls the driver already outputs:
  1. **Lock-up:** the brake pedal over-applied by U(0.15, 0.40) above the tyre-limit cap for U(0.25, 0.5) s from the entry.
  2. **Late braking:** the planned braking for this zone is U(5, 20)% above the deliverable, until the zone ends. The car arrives too fast and runs wide.
  3. **Missed apex:** at the end of the zone, a steering bias of U(0.004, 0.012) rad toward the outside of the corner for 0.6 s.
  4. **Poor exit:** at the end of the zone, the throttle uses U(10, 30)% more rear grip than the traction limit for 1.0 s (wheelspin).
- Probability per braking-zone entry:
  `p = P0 · lerp(0.3, 1.7, error_rate) · lerp(1.5, 0.5, consistency) · (1 + K_WEAR · min(1, stint_laps / 20)) · (1 + K_PRESS · pressure)`
  - `P0` is calibrated (below).
  - `K_WEAR` = 0.5 and `K_PRESS` = 1.0 are **estimates, not sourced**.
  - `pressure` is the existing pressure level: a car within 0.6 s behind, rising over 10 s.
- Its own RNG stream (`derive("corner_mistake")`), so the other streams are unchanged.
- The switch is `World::set_corner_mistakes_enabled`, default off until accepted. Off is bitwise the previous driver.

## 3. Calibration (solo probe, before the races)

`overtaking_skill_probe` (A1 on), three drivers. Each has `error_rate = 1 - skill` and `consistency = skill`, at skill 0.4, 0.65 and 0.9. The laps are banded as in section 1, over several seeds.

Targets (upper bounds from section 1):
- skill 0.9 like GTD Pro: 0.5-2 s slow on 3-6% of laps;
- skill 0.4 like GTD: 0.5-2 s slow on 7-12%;
- laps more than 5 s slow: at most 1%;
- no car leaves the track for more than 5 s more than once per 22 laps.

## 4. Race checks (preregistered)

The run of A1 (`target/pb2-accept-a1d`) is the baseline.
- Pool gates: 33 of 33. 6B fixtures, procedure, rejoin and C8 pass. Workspace passes; digest pins move only with the switch.
- Report:
  - swaps off the pit road (the aim is more);
  - the slow-lap bands of section 1 against the real ones;
  - incidents (contacts, excursions) against the baseline.

Incidents above the gates are not judged here. They belong to stage C, whose rates the user approves.

## 5. Calibration result (solo probe, 6 seeds x 40 laps per driver, A1 on)

**Kinds tried, cost per mistake** (each kind forced at every braking-zone entry, 8 laps, about 20 zones a lap):
- Lock-up (bias 0.15-0.40, 0.25-0.5 s): +0.6 to 1.2 s each. Kept.
- Late braking at 5-20% above the driver's own planned braking: **no cost**, even slightly faster, because the planned braking keeps a margin.
  - Changed to a multiple of the full deliverable.
  - At 1.15-1.40 the cost is about 0.5-1 s each, with spins. Kept, sized down.
- Missed apex as a steering bias (0.004-0.05 rad): **no cost**; the path tracker corrects it. **Dropped.** A real missed apex is a shifted target line, which this model has no way to set. It now arises only from late braking (running wide).
- Poor exit as a traction factor (1.1-2.0): **no cost**; the throttle seldom sits at the traction limit. **Dropped.**

**Final rule:**
- `p = 0.025 · lerp(0.6, 1.4, error_rate) · lerp(1.3, 0.7, consistency) · (1 + 0.5 · min(1, stint_laps/20)) · (1 + pressure)`;
- half lock-ups, half late braking;
- size `lerp(1.3, 1.0, braking_skill)` times the base: lock-up U(0.10, 0.30) for U(0.2, 0.4) s, late braking `1 + U(0.10, 0.20) · size`.

| driver | laps 0.5-2 s slow | laps 2-5 s | laps over 5 s | all laps over 0.5 s | target |
|---|---|---|---|---|---|
| skill 0.4 | 4.7% | 0% | 0.4% | 5.1% | 0.5-2 s: 7-12% |
| skill 0.65 | 6.8% | 0.4% | 1.3% | 8.5% | - |
| skill 0.9 | 2.6% | 0% | 1.7% | 4.3% | 0.5-2 s: 3-6% |

(Earlier iterations moved these by a few laps either way. At 234 laps per driver the standard error of a 5% share is about 1.4 points.)

**Against the targets: not met as registered.**
- Skill 0.4 is under its 0.5-2 s band.
- Over 5 s exceeds 1% for skill 0.65 and 0.9.
- Skill 0.4 errs most often but loses least per error: it brakes with more margin.

**Reading:**
- The laps over 0.5 s (4-9%) are about the real ones (GTD Pro 5.4%, GTD 10.7%, both including traffic).
- The shape differs. The sim has almost no 2-5 s laps, but some laps over 5 s.
  - A late-braking error either costs under 2 s or takes the car off. The recovery off track is slow (REJOIN, a known limit).
  - The real 2-5 s errors (a trip through a run-off, back on quickly) need a faster recovery, outside A2.
- Calibration stops here (Opus): further tuning is within the noise and cannot change the shape. The deviations are reported.

The race run follows with A2 on (`target/pb2-accept-a2`).

## 6. Race run target/pb2-accept-a2 (lock-ups and late braking): RUN NOT PASSED, first failure

- The pool fails on the excursion rows: peaks > 8 m, strategy 77 and control 70 (baseline 1 and 1).
  - Every race fails criteria 11/12. One episode is open at the finish. Distinct stop laps: 0.
- Swaps 779, mostly the excursions.
- 6B fixtures and procedure pass. Workspace: `task4_4` moves (the switch on).

**Cause (solo probe, each kind alone, 6 seeds x 40 laps):**
- Lock-ups make every lap over 5 s: up to 7.7% of laps per driver; the slow driver has one in most seeds.
- Late braking makes none.
- The lock-up pushes the pedal over the tyre-limit cap, so the wheels lock and the car spins or leaves the track.
- A GT3 car has ABS, so real over-braking costs speed, not a lock.

**Fix (Opus):** the lock-up is replaced by an **over-slowed corner**.
- From the zone entry to 1.5 s after its end, the target is at most `1 - U(0.08, 0.20) · size` times the planned speed (`CM_OVERSLOW_AFTER_S`; `Planner::set_mistake_speed_scale`, which only lowers the target).
- Late braking is now `1 + U(0.12, 0.25) · size`.

**Probe (6 seeds x 40 laps per driver):**

| driver | laps 0.5-2 s | over 5 s | IQR | target |
|---|---|---|---|---|
| skill 0.4 | 9.8% | 0% | about 0.3 s | 7-12%: PASS |
| skill 0.65 | 7.3% | 0% | about 0.2 s | - |
| skill 0.9 | 3.4% | 0% | about 0.09 s | 3-6%: PASS |

At most 1% over 5 s: PASS. The spreads are near the real ones (GTD 0.31 s, GTD Pro 0.19 s). Second race run: `target/pb2-accept-a2b`.

## 7. Race run target/pb2-accept-a2b (over-slowed corners and late braking): RUN NOT PASSED, second failure

| check | A1 (a1d) | A2b | verdict |
|---|---|---|---|
| pool gates | 33/33 | **29/33**: controls failing an incident criterion 5 (at most 2); one episode open at the finish; criteria 2/11/12 on the pairs (strategy 8, control 5) and on all strategy arms (8 of 12) | **FAIL** |
| peaks > 8 m (pool row) | pass | pass | PASS |
| 6B fixtures, procedure, C8 | pass | pass | PASS |
| workspace | pass | `task4_4` moves (the switch on) | expected |
| swaps off the pit road | 59 | **146** | report |
| pace step at a stop, median | 1.43 s | 1.50 s | report |
| crossings under 1.0 / 0.5 s | 27.2 / 11.9% | 28.1 / 10.5% | report |
| rear-end contacts outside the windows | 1 | 4 | report |

**Cause:**
- The criterion 12 failures (episodes with a peak > 8 m) are almost all at one place, s 3329-3341: the hairpin after the longest straight.
- A late-braking error there scales the planned decel over the longest braking zone of the lap, so the overshoot is largest there and takes the car into the run-off.

**Two failures of the A2 contract: design review (Opus).**
- The rule is right in kind: errors at braking-zone entries, causes only, with skill, wear and pressure.
- Its late-braking size is wrong: a decel multiple scales the overshoot with the zone length.
- **Fix:** the late-braking excess is multiplied by `80 m / zone length` in zones longer than 80 m (`CM_LATE_REF_ZONE_M`), so the overshoot is about the same everywhere.
- The rear-end contacts (a car behind an over-slowed corner) are a realistic incident type; they are reported, and their rate belongs to stage C.

Probe after the fix (6 seeds x 40 laps): skill 0.4 9.4%, skill 0.65 6.4%, skill 0.9 3.8% laps 0.5-2 s slow; none over 5 s. Third run: `target/pb2-accept-a2c`.

## 8. Race run target/pb2-accept-a2c (late braking sized by zone length): RUN NOT PASSED, third failure

| check | A1 (a1d) | A2b | A2c | verdict |
|---|---|---|---|---|
| pool gates | 33/33 | 29/33 | **28/33** (see below) | **FAIL** |
| peaks > 8 m (pool row) | pass | pass | pass | PASS |
| 6B fixtures 7, procedure 9, C8 | pass | pass | pass | PASS |
| workspace | pass | `task4_4` | `task4_4` (the switch on; passes with it off) | expected |
| swaps off the pit road | 59 | 146 | **64** | report |
| pace step at a stop | 1.43 s | 1.50 s | 1.45 s | report |
| crossings under 1.0 / 0.5 s | 27.2 / 11.9% | 28.1 / 10.5% | 27.4 / 10.7% | report |
| rear-end contacts outside the windows | 1 | 4 | 2 | report |

**Failing pool rows, by incident:**
- Race 6 (none): cars 20 and 21 go off together at s 155-169 early in the race (tick about 24 400). Both stay off track to the finish: two open episodes, two retirements without a Beached record (criteria 7, 11 and 12). The REJOIN cannot bring two cars that are close together back on (a known limit: F-DENSE).
- Race 4 (all): an uncalled car on the pit lane for more than 2 s at tick 58 132 (criterion 6), after running wide at the pit entry.
- Two races with a rear-end contact (criterion 2): one car behind another that has over-slowed.
- One race with two peaks over 8 m (criterion 12).
- So: controls failing an incident criterion 3 (at most 2); criteria 2/11/12 on the pairs 3 against 1; all strategy arms 3 of 12.

**Reading (Opus):**
- With mistakes of realistic size, each race has a few realistic incidents: running wide, a car behind running into a car that over-slowed, a trip into the run-off.
- The acceptance allows practically none. That is the conflict the plan (§3, stage C) foresaw.
- Further fixes inside A2 can only shrink the mistakes below the real data; the criteria are what decides now. Changing them is the user's decision.
- One failure is a defect, not a rate: two cars stranded together off track for the rest of the race. That is the REJOIN limit, to fix whatever the criteria.
- Mistakes alone do not raise the passes much (59 to 64). A2b's 146 came from the excursions.

**State:**
- A2 stays in the code behind `World::set_corner_mistakes_enabled`, default **off**; off is bitwise the previous behaviour (`task4_4` passes).
- The next decision is the user's: stage C (incident criteria as real-world rates) before A2 is judged, or another way.

## Stage C: incident criteria from real races (user's decision 2026-11-21)

The user: realistic mistakes should pass; too many incidents should not; the criteria must come
from real racing, not estimates ("Use real rates").

Data: the official stewards' decisions and final classifications of the ten 60-minute races of
the 2026 GT World Challenge Europe Sprint Cup (Brands Hatch, Misano, Magny-Cours, Zandvoort,
Barcelona; gt-world-challenge-europe.com noticeboards), 41.7 starters a race.

| Real, 10 races | total | a race | x 22/41.7 |
|---|---|---|---|
| at-fault contacts (collisions, forcing off; penalised) | 38 | 3.8 (1-8) | 2.0 (worst 4.2) |
| safety car + full-course yellow (9 races) | 18 | 2.0 (0-3) | 1.06 (worst 1.6) |
| retirements | 38 of 417 | 3.8 (2-6) | 2.0 (worst 3.2) |
| red flags | 2 races | | |

Penalised contacts are a lower bound of all contacts (racing incidents leave no document).

Mapping (option 2 pool, every strategy and control race), replacing "controls failing an
incident criterion, at most 2 of 12" and the two criteria 2, 11, 12 rate rows:
- at-fault contacts = rear-end runs (criterion 2) + 1 for a race with attributable blue-flag
  contact (criterion 4): every race <= 4, mean <= 2.0;
- stopped or crashed cars = excursion episodes with a peak beyond 8 m (criterion 12): every race
  <= 2 (worst 1.6 rounded), mean <= 1.06;
- wide runs outside the pit entry <= 6 a race (unchanged; real track-limit breaches are far more);
- unchanged hard rows: retirements at most 3 and each with a Beached record (criterion 7), no
  stop off track, no open episode, the pit-lane and procedure rows.
- information, not gates: retirements a race (real 2.0) and contact incidents of any size.

Run a2c re-judged: every stage C row passes (at-fault contacts worst 1, 6 in 24 races; deep worst
2, 6 in 24; wide worst 3). It still fails on two hard rows: race 6 none (cars 20 and 21 off track
together and stranded to the finish, criterion 7) and race 4 all (an uncalled car on the pit lane
over 2 s, criterion 6). Information: retirements 0.08 a race (real 2.0); contact incidents of any
size 2.92 a race.

### Stage C: the stranded pair (race 6 none), cause and fix

- Replayed with the corner mistakes on (`PB2_CMISTAKE=1`, new runner switch), traced with
  `PB2_REJOIN_D1_SPEC=t0,t1,every,cars` (new) and a temporary print in the rejoin (reverted).
- Cars 20 and 21 leave the track together after side contact (s 86-148) and end nose to nose in
  the gravel at s 165-171: car 20 at -155 deg pushes with throttle, car 21 brakes (the gravel
  brake exception: a car overlapping ahead within 15 m). Neither moves.
- The gravel law would beach both at the end of their second 30 s Crawl (d_in < 0.3 m, so the
  first Crawl does not beach): about 71 s after the stop. The runner's race-control stall
  fallback (`retire_stall_ticks` 3600, 60 s) retired them first, at about 59 s. A retired car
  is held, its Driver no longer runs, so the Beached latch never fired: criterion 7 "retired
  without a Beached record", criterion 11 "open at the finish", criterion 12 "stopped off track".
- Fix (runner only): `retire_stall_ticks` 7200 (120 s), longer than the gravel law's worst case.
  Replay: car 21 Beached at tick 28702, car 20 at 28764, both recorded DNFs; criteria 7 and 11 pass.
- The per-race REJOIN-fix rows of criterion 12 (rear-axle g >= 0.90 at the Crawl, more than one
  Beached car, a stop over 45 s before the flag) still list the pair: they assumed a Beached car
  is trapped by worn tyres, not by another car. They are not pool gates under stage C.
- Under stage C a Beached car is a retirement: the pool rows "races with a Beached car or an
  episode over 60 s" and "Beached or over 60 s on the pairs" keep only the episodes over 60 s
  (option 2), and a new row bounds retirements at the real mean (2.0 a race); criterion 7
  (at most 3 a race, each Beached) stays hard.

### Stage C: the uncalled car on the pit lane (race 4 all), open

Car 20 spins near the pit exit at s 190-205 (heading to 180 deg, rolling backwards), and while its
rejoin is active it crosses the pit surface (t 9-16, s 199-250) for about 5 s before it rejoins.
Criterion 6 (a hard row: "lane only for called cars") counts it as an uncalled car on the lane.
Excluding a car whose rejoin is active would relax a hard row: the user's decision.
The user (2026-11-22): "事故として進めて". A rejoining car across the pit surface for over 2 s is
listed under criterion 6 as an incident and no longer fails it; an uncalled car on the lane
without an active rejoin still fails. Replay of race 4 all: `[(58132, 20)]` listed, criterion 6's
misuse list empty.

## 9. Race run target/pb2-accept-a2d (stage C criteria, mistakes on with PB2_CMISTAKE=1): RUN PASS

- Pool 36/36 (stage C rows included; first written 38 by mistake); hard rows pass in every race; 6B fixtures 7, procedure 9,
  phase 6C fixtures 3, C8, workspace 786 passed 0 failed.
- Stage C: at-fault contacts worst 1, 6 in 24 races (real 2.0 a race); peaks > 8 m worst 2, 6 in
  24 (real 1.06); retirements 2 in 24 races (cars 20 and 21 of race 6 none, both Beached and
  recorded; real 2.0 a race); wide runs worst 3. Race 4 all: car 20's spin across the pit surface
  listed as an incident.
- Swaps off the pit road 64 (A1 59); line gap median 1.38 s; rear-end contacts 2 (A1 1).
- Information: retirements 0.08 a race and contact incidents of any size 2.92 a race; real races
  retire far more cars (2.0 a race).
- The user (2026-11-22): "Turn them on". `corner_mistakes_enabled` default true; task4_4's
  three hashes re-frozen (with the switch off the previous values return).

## 10. Independent Opus audit: APPROVED WITH NOTES (no blocking finding)

- No invariant violation; switch off is bitwise the old driver; the new stream is a pure derive;
  no env reads, HashMaps or clocks in sim-driver; the T-AI-04 clamp stays last; all scales finite.
- 1 (fixed): switched off mid-race, an active mistake kept the planner scales for the rest of
  the race. `Driver::set_corner_mistakes_enabled(false)` now clears them; unit test
  `switching_corner_mistakes_off_clears_an_active_mistake`.
- 2 (open): an over-slowed corner whose 1.5 s tail reaches the next zone covers that zone too, and
  no new draw happens there; a one-station gap in the profile's slowing ends a late brake early.
- 3 (open): mistakes are drawn under a pit call, a retire stop, a rejoin and a blue flag too; a
  late brake at the pit entry adds a little risk of running wide there.
- 4 (open, wording): late braking replaces the braking skill (drops its lerp and the tyre-save
  factor); an over-slowed corner caps at the profile limit times f, not at the driver's own
  planned speed, so for a low-skill driver it is a little weaker than "planned speed" says. The
  calibration (section 5) was measured with this code.

## 11. Correction (2026-11-22): the field is 24 cars, not 22

The stage C scaling used 22 cars by mistake; the races run 24 (`id::CARS`). Factor 24 / 41.7:
at-fault contacts mean 2.19 (worst 4.6, the row stays at most 4 a race), stopped or crashed cars
mean 1.15 (worst 1.7, the row stays at most 2), retirements mean 2.19. Every bound is the same or
looser than the 22-car one, so run a2d (which passed the stricter bounds) also passes these.

## 12. Corrections (2026-11-24)

- "Swaps 64" counts race 1 twice (`race-1,again`): 62 in 24 races. 59 of the 62 fall at 26-33 min, in the pit-stop period; 3 elsewhere. They are not evidence of racing passes.
- The stage C contact gate is weaker than the real figure it is bounded by: it counts rear-ends plus blue-flag contact (6 in 24 races), while the real 38 also include side contact and forcing off. Contact incidents of any size were 70 in 24 races (2.9 a race), against penalised contacts only in the real data. Neither is a like-for-like comparison. Open: the user's decision.
- Criterion 12's other parts (stopped off track over 45 s without the flag, Beached off gravel, a lost latch, rear g) no longer gate the option 2 pool. Open.
- The 120 s stall fallback is in the test runner only: `sim-session` (the demo) still has 60 s. (Since 2026-12-23 `sim-session` uses the same 120 s, `PRODUCT_RETIRE_STALL_TICKS`.)
- The demo (rebuilt from 2f61def) reproduces race 6 all's off at 6.7 min. In race 8 all, three order changes were found up to 43 min, all past a car leaving the pits; the record's later ones (31.1-31.3 min) were not found in the demo. Cause not checked.
