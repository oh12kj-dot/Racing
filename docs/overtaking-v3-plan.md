# Overtaking v3: the policy for making passes happen (Opus, 2026-11-19)

Asked by the user ("改めて追い抜きを発生させる方針を検討して報告してください"). It brings together steps 0-4 (`overtaking-v3-step0.md` to `step4.md`) and the user's points of 2026-11-19:
- drivers make mistakes even alone;
- they take a contact risk to pass, and sometimes, within a realistic range, there is an incident;
- skill shows more as the tyres wear;
- no unrealistic BoP spread.

## 1. Principle

**A pass needs five links. If any one is missing, there are none.**
1. A real speed difference between two cars.
2. The faster car can close up.
3. It decides to go for the pass.
4. It can run alongside and get ahead.
5. The defender acts, and sometimes errs.

Real passes come mostly from link 1, a car that is genuinely faster behind a slower one: driver skill, tyre state, mistakes, starts. Comparatively few come from equal cars.

The project's rules stay:
- no random results (CRITICAL 2, 3): randomness acts only on causes, such as when a driver errs;
- AI outputs controls only (CRITICAL 1);
- no unrealistic car spread.

## 2. Where each link stands (evidence)

| link | state | evidence |
|---|---|---|
| 1 speed difference | **largely missing** | step 0, 3 and 4 (detail below) |
| 2 closing | **fixed** | step 1: Pressure hold, on by default; crossings under 0.5 s 0.7% to 11.9% |
| 3 decision | **wrong measure** | step 2: the commit's drive `A_str` is the target offset (1.4-1.6 m/s in free air too), so about 250 attacks per race start with no real advantage and abort |
| 4 alongside | **unreachable with today's differences, and risk-averse by design** | step 2: about 15 m needed, about 8 m available; the acceptance allows practically no contact |
| 5 defender, mistakes | **mistakes too small** | solo mistakes are 1% steering and 5% brake wobbles (`MISTAKE_*_SIGMA`); pressure mistakes exist but are behind a switch |

**Link 1, the detail:**
- **Driver skill fades on worn tyres.** Solo, the slow-fast gap falls from 2.50 to 1.26 s per lap over 22 laps. `tyre_management` is unused, and the "slow" driver is modelled as cautious and exact, so worn tyres do not hurt it (step 4).
- **Tyre offsets do not meet.** Neighbours stop together, and the 60 s stop loss puts an early stopper among cars that have stopped too: about 0-1 meetings per race (step 3).
- **The start is processional.** In all 25 races, no car changes place between the grid and the end of lap 1 (measured here). Real starts are one of the largest sources of position changes, above all in GT sprints.
- **Mistakes cost almost nothing.** See link 5.

## 3. The plan, in order

The causes come first (link 1), then the conversion (links 3 and 4), then the rules that judge it.

### Stage A: real causes of a speed difference

**A1. Skill on worn tyres** (agreed with the user, 2026-11-19).
- `tyre_management` acts through the controls: a better manager slides the tyres less in the high-energy phases when they run hot. That is a trade: a little pace now for tyres later.
- A less skilled driver gets rougher on low grip: it overdrives some corners, which costs time and tyre.
- Fixed criteria:
  - solo, the end-of-stint gap is 110-130% of the early gap;
  - every driver still fades;
  - fresh tyres stay about 1 s per lap faster than old ones;
  - in races, passes and time within 1 s do not fall;
  - every acceptance gate holds.

**A2. Mistakes of realistic size, alone and under pressure.**
- Rare but real errors: a lock-up, running wide, a missed apex, a poor exit. Each costs about 0.3-2 s.
- The frequency follows `error_rate` and `consistency`, and rises under pressure (the existing pressure-mistake model, resized).
- Randomness decides only when an error happens; the physics decides its cost.
- Sizes and rates come from real data where it can be found. Otherwise they are labelled estimates.

**A3. Starts.**
- What differs between drivers at a start: reaction time (already in the model), launch quality (wheelspin, clutch), and how hard each fights for room into turn 1.
- Target: lap 1 changes places as real starts do. A rate is to be sourced.
- The start phase's existing contact exclusion (first 30 s) is kept, and its incidents are judged as a rate.

### Stage B: converting a real difference into a pass

**B1. The commit reads a true advantage.**
- Replace `A_str` with the advantage the attacker really has over the opponent: the measured closing, the tow surplus, the exit advantage after a lead's error.
- This removes the hundreds of hopeless attacks, and keeps the ones that can reach Q.

**B2. The attacks on by default, with a realistic risk.**
- The attack machinery (overtaking v2) is switched on.
- The attacker goes for a gap it can reach about half the time, not only when it is certain, and the defender leaves room once overlapped.
- Contact becomes possible, as in real racing.

**B3. The defender's one move,** from v2 section 7.

### Stage C: the rules that judge it (the user's decision)

The acceptance today allows practically no contact. Real racing has a small, steady rate of incidents.
- Before stage B is judged, the incident criteria become rate bands from real data: contacts per race, incidents that end a race, penalties.
- Changing them is a relaxation of the criteria, so the user approves the numbers.

## 4. What is measured at every stage

- Passes per race, off the pit road. The band is 4-40 per race, the user's earlier target, to be checked against real GT sprint counts.
- Where passes happen: braking zones, straights, lap 1, after stops.
- Time within 1 s and 0.5 s of the car ahead.
- Lap-1 place changes.
- Incidents (contacts, excursions, retirements) against the stage C bands.
- Every existing acceptance gate.

## 5. Not doing

- **A wider BoP spread:** not real (the user's point).
- **Random lap times or positions:** CRITICAL 2.
- **More pit stops or a longer race:** a different event. If wanted later, the user decides. A no-tyres stop is the same.
- **A stronger slipstream:** a 0.30 drag reduction changed nothing (step 2). It stays a setting, default 0.15.

## 6. Risks

- **More incidents,** by design. Stage C sets the bound.
- **Processional again after sorting.** Once lap 1 and the early laps sort the field by pace, passes could fall later. Tyre fade (A1) and mistakes (A2) keep bringing cars together, which is the reason for the order.
- **Unsourced sizes.** Every estimate is labelled, and real data is looked for first.

## Real passing rate, counted the same way in the simulator (2026-11-24)

Rule (`tools/overtaking_linepasses.py`): A behind B at the line on lap k-1 and ahead on lap k, same lap number, neither on an in or out lap on k-1 or k; in the real data also both crossings under green. It misses passes undone within the lap, in both.
Real: IMSA GT-only races, official time cards (Al Kamel): VIR 2022-2026, Lime Rock 2022-2023 (15-23 cars, rolling starts). Simulator: run a2d (mistakes on) and a1d (off), 24 races each, 24 cars, 60 min (782 counted car-laps a race).

| per 100 car-laps | real, 7 races | a2d | a1d |
|---|---|---|---|
| car-laps | 11 487 | 18 778 | 18 945 |
| passes | 358 = 3.12 (races 2.10-5.15) | 58 = 0.31 | 21 = 0.11 |
| of them, passed car over 3 s slower than its median that lap | 131 | 56 | 20 |
| passes of a car at normal pace | 227 = 1.98 | 2 = 0.011 | 1 = 0.005 |
| both cars 5 laps clear of a stop (real: and of a caution) | 262 of 9 888 = 2.65 | 37 of 15 906 = 0.23 | 9 of 16 065 = 0.06 |

On the simulator's 782 car-laps a race the real rate is about 24 passes (15 of a car at normal pace); a2d has 2.4 (0.08). Not corrected for: lap length (53 s and 108 s real, 91 s here), class mix (225 of the 358 are within a class), restarts beyond the 5-lap filter.

Correction (2026-11-24): section 2 calls the speed difference "largely missing". Clear-air pace is spread about as in real GT3 races (`docs/overtaking-v3-step7.md`).
