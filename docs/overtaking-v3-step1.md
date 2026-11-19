# Overtaking v3, step 1: BoP specs and the closing gap (Opus, 2026-11-19)

Asked by the user ("Specs + closing gap"). Step 0 is `overtaking-v3-step0.md`.

**State: the BoP specs are made, and the field was run with them. The closing-gap change was not made: the evidence shows the gap law is not what keeps cars apart.** No default race changes: every addition is opt-in.

## 1. BoP specs (data only)

`tools/make_bop_specs.py` writes three specs from `gt_proto_a`. Only the torque curve, `cd`, `cl` and mass differ, so sim-vehicle is unchanged. The torque balances each spec's planned lap against A. The probe is `phase5_variants::probe_spec_stretch_times`, which takes `SPEC_FILES`.

| spec | torque x | cd x | cl x | mass | planned lap vs A |
|---|---|---|---|---|---|
| `gt_bop_straight` | 0.9959 | 0.88 | 0.90 | 1245 kg | -0.001 s |
| `gt_bop_corner` | 0.9939 | 1.10 | 1.12 | 1245 kg | -0.000 s |
| `gt_bop_light` | 0.9598 | 1.00 | 1.00 | 1195 kg | +0.002 s |

- **Planned time, Straight against Corner:**
  - main straight (s 273-958): -0.24 s, about 16 m;
  - first corner complex (s 1-273): Corner +0.14 s back;
  - other straights: 0.08-0.14 s each;
  - each corner: 0.04-0.09 s.
- **Wiring:**
  - `variants::{bop_params, bop_field_params, BOP_COUNT}`;
  - `World::attach_field_racing_lines`;
  - the test runner's `PB2_BOP=1`, which makes a mixed field the BoP set (car `i` is A, Straight, Corner, Light by `i mod 4`).
- Without the switch nothing changes.
- **Unsourced:** real GT3 top-speed spreads; the search found no speed-trap data. The spread here comes from the step 0 estimate of what a pass on the main straight needs.

## 2. The BoP field in races 7-12 (both arms, 12 races) against the same seeds on the old field

Measured with `tools/overtaking_step1.py`. The baseline is target/pb2-accept-pq3.

| | old field (12) | BoP field (12) |
|---|---|---|
| position swaps off the pit road | 24 (2.0 per race) | 35 (2.9 per race) |
| line gap, same lap, car ahead | median 1.27-1.30 s, under 0.5 s 0.6-0.8% | median 1.27-1.28 s, under 0.5 s 0.8% |
| criteria failing | none | criterion 2 in 3 races (3 rear-end contacts), criterion 4 in 1 |

The BoP shape barely changes how close cars run.
- **On the main straight a Straight car behind a Corner car is only 0.46 m/s faster** (gap log, below).
- **Its gains are given back where it brakes.**
- **The 3 rear-ends are new incidents.** They were not diagnosed; this is an exploration, not an acceptance.

## 3. Why followers do not close (read-only diagnosis, prints in the runner, all opt-in)

The prints:
- `PB2_GAPLOG=1`: each car in Pressure every 30 ticks, with its gap, speeds and limiters. It also gives free-air control rows.
- `PB2_PAIR=a,b,t0,t1`: two cars, their free target's parts, grip and tyres.
- `PB2_NOWAKE=1`: the aero wake off.
- `PB2_ABIL=1`: prints the abilities and stops.

**3.1 The gap law hardly ever binds.**
- In Pressure (races 1 all and 7 all), `v_G < v_free` on 1% of samples.
- The planner's binding target is `v_free` on 98% of samples, and its lowest part is usually `v_pace`.
- Followers run 0.15-0.35 m/s further below their free target than free-air cars do. Free-air cars run 1.4-1.6 m/s below it themselves, because that is how the target compares with the actual speed.
- **So shortening the gap law (the planned "closing gap") would change nothing.**

**3.2 The dirty air is not the cause.** With the wake off (race 1 all), every car's median lap is within 0.1 s of the baseline. Car 17: 91.65 s against 91.72 s.

**3.3 Driver pace does not reach race pace on worn tyres.**
- The 24 drivers' abilities are random (pace 0.4-0.9), not sorted by grid slot. So faster drivers do start behind slower ones.
- **Best laps follow pace** (correlation -0.48, spread 2.0 s). They come right after a stop, on fresh tyres.
- **Median laps rise with grid slot** (90.55-92.05 s), so the field runs as trains.
- **Case:** car 17 has pace 0.77, braking 0.85 and cornering 0.85, and a best lap of 88.85 s. Car 19 has pace 0.67, braking 0.50 and cornering 0.49, best 89.72 s. After its stop, car 17 is on tyres 4 laps fresher than car 19's, yet it sits 1.0-1.2 s behind car 19 for 15 laps. Lap for lap the two are within a few tenths.
- **Pair trace (ticks 150 000-166 000, by 200 m stretch):**
  - car 17's pace target is 0.3-0.9 m/s above car 19's everywhere;
  - their actual speeds match within ±0.5 m/s;
  - both run about 4.5 m/s below the cap (8-14% in corners) and 2-3 m/s below their own pace target.
  - Car 17 is in FreeAir mode 91% of the time (Following 8%).
- **Reading:**
  - on the straights both are at full throttle in the same car;
  - in the corners and braking zones something common to both cars holds them well below the drivers' targets, so the drivers' 0.8% pace difference never appears.
  - On fresh tyres it does appear, which suggests the common limit is the worn tyres' real grip below what the plan assumes.
  - **Not yet shown which limiter it is.**

**3.4 The discriminating check (pair trace with grip, `PB2_PAIR`, ticks 150 000-166 000).**
- **The grip hypothesis is falsified.** Each driver's grip belief `g_plan` matches the tyres' real grip, or sits slightly below it: car 17 0.94 against 0.95 real, car 19 0.945 against 0.948. The plan is not optimistic.
- **Per corner (three passes each):**

| corner | car 17 apex | car 19 apex | planned apex (`v_horizon`, both) | first brake (17 / 19) |
|---|---|---|---|---|
| T 1400 | 29.92 m/s | 29.39 | 34.8 | s 1416 / 1421 |
| T 1800 | 28.99 | 28.32 | 31.3 | s 1754 / 1786 |
| hairpin | 13.76 | 13.73 | 15.2 | s 3187 / 3189 |

  - Both cars reach the apex 2-5 m/s (about 7-14%) below their own planned apex speed.
  - Car 17 brakes no later than car 19, and once 32 m earlier, although its braking skill is 0.85 against 0.50.
- **The same holds in free air.** Slowest 20 m stretch, free-air cars against the pair:
  - T 1400: 29.69 against 29.98 m/s;
  - T 1800: 27.22 against 29.89;
  - hairpin: 14.02 against 14.52.
  - So traffic costs nothing at the apex. The shortfall against the plan is general.
- **Reading:**
  - every car drives the corners well below its own plan, and the race laps (about 90 s) are about 12% slower than the planned lap (about 80 s);
  - the driver's pace and braking skill act on the plan, so this common shortfall leaves only tenths of a second between drivers;
  - the equal-pace trains follow from that, and so does the absence of closing.
  - **Not yet shown:** whether the shortfall is the controller (speed tracking and braking onset) or a deliberate margin elsewhere.

**3.5 Correction to 3.4.** 3.4 compared the apex speed with the braking horizon `v_horizon`. At the apex the binding target is the corner margin or the driver's pace, and the cars do follow that.
- The lap time split by stage (car 17 / car 19, ticks 150 000-166 000):

| stage | car 17 | car 19 |
|---|---|---|
| car's speed cap | 79.5 s | 80.5 s |
| planner's free target (margin, pace, braking) | 84.2 s | 86.6 s |
| final target | 85.3 s | 86.7 s |
| actual | 88.9 s | 89.9 s |

- The cars miss their final target by 3.1-3.6 s per lap, mostly at full throttle (2.4-2.9 s): the car accelerates more slowly than its profile assumes. That applies to every car alike, so it does not remove skill.
- **So "every car takes the corners 7-14% below its plan" was the wrong reference. It is withdrawn.** On paper car 17 is 2.4 s per lap faster than car 19, yet its laps are the same, and 3.6 below shows where that time goes.

**3.6 The cause: Pressure switches itself off, and the normal gap returns as the car catches up.**
- **One pass, per tick** (`PB2_TRACE`, ticks 152 100-153 000, cars 17 and 19):
  - car 17 reaches the hairpin about 5 m behind car 19 (centre distance 9.7 m at 13.6 m/s), in Pressure;
  - at tick 152 619 its engagement drops from Pressure to Assess. Its mode is still FreeAir, with no avoidance, yielding or pit;
  - on the next tick the normal following gap applies: mode Following, `v_G` 10.0 against `v_free` 14.6 m/s;
  - car 17 brakes on the hairpin exit (14.0 to 10.4 m/s) and re-enters Pressure 3 s later on the straight, about 1 s behind again;
  - by sector, car 17 gains 0.21 s at s 1428-1616 and gives back 0.18 s through the hairpin section (s 3258-3481).
- **Why Pressure ends:** its exit rule is a held-up fraction below 20% for 10 s. "Held up" means `v_G < v_free` under the active law, and in Pressure that law is the short Pressure gap, which by design seldom binds. So the evidence that keeps Pressure on disappears because Pressure is on.
  - P5-1g measured it against the counterfactual normal following law (`phase-5-p5-1g-results.md`). ADR-0012 replaced that counterfactual with the `v_G` fraction (`interaction-model.md` section 5, "Deleted").
- **The whole race (race 1 all, `PB2_PHASELOG`):**
  - 440 Pressure to Assess exits, about 18 per car. 112 come from suppression (avoidance); the others from the calm rule.
  - In the 3 s after an exit, the normal gap law binds while Following in 255 of 430 cases, and the car brakes under it in 220.
  - 80 of the exits are in the hairpin section, 360 elsewhere.
- **So a faster car never stays at the short gap.** Pressure ends, the normal gap (0.4-0.9 s) returns, the car backs off, and the evidence then brings Pressure back. That cycle holds it about 1 s behind.

## 4. What this means

- **Followers do not close because, once tyres are worn, race pace is set by something common to every car, not by the driver.** A faster driver behind a slower one runs at the same speed. The gap law is not the limit.
- **So the next step is not a shorter gap, and not more spec difference.** It is to keep Pressure on while the follower is still held up by the normal standard (3.6).
- **The fix candidate (not made):**
  - measure the Pressure exit's held-up evidence against the counterfactual normal following law, as P5-1g did, so that Pressure ends only when the follower would no longer be held up at the normal gap;
  - and look at whether a moment of avoidance should end Pressure (112 of the 440 exits).
  - This is a frozen-crate change (sim-driver `engagement.rs`), so it needs the Opus gate and an audit.
  - **Check:** the same races, with the time gap held at the line, position swaps, Pressure exits followed by braking, and every acceptance gate.
- The BoP specs stay available behind `PB2_BOP`. Whether they become the default field is the user's decision.

## 5. Fix contract: the Pressure exit measured against the normal law (Opus, 2026-11-19)

Asked by the user ("Yes, make the fix"). A frozen-crate change (`sim-driver`: `planner.rs`, `engagement.rs`, `driver.rs`), designed and approved by Opus as the gate. One causal variable: the evidence the Pressure exit reads.

### 5.1 Rule

- **The Planner keeps a second pair, `held_up_speeds = (v_free, v_G_normal)`.** `v_G_normal` is the gap law at the driver's normal time gap `time_gap(model)`, for the interaction lead, whenever the lead is within `FOLLOW_EXIT_FACTOR` times that law's desired gap. That is where a driver at the normal law would be Following. Otherwise it is `+inf`. The S4 floor (`gap_floor_at_lead`) applies to it as to `v_G`.
- **The engagement machine, while its belief is in Pressure,** records a tick as held up when `v_G_normal < v_free`, instead of `v_G < v_free`. In every other phase the old rule is used.
  - So Pressure ends when the follower would no longer be held up at its normal gap, and not because the short Pressure gap stopped binding.
  - This is P5-1g's counterfactual, restored for the held-up window only.
- **Unchanged:**
  - the Pressure entry rule (50% over 5 s, in Assess, from the actual law);
  - the 20%/10 s exit numbers;
  - suppression;
  - `c_corner` sampling (it keeps the actual binding);
  - the attack phases;
  - the gap laws themselves.
- **No RNG.** Controls stay ControlInput only. The new Planner value is read-only telemetry until the machine reads it.

### 5.2 Verification (preregistered before the runs)

1. **Unit tests:**
   - in Pressure, a tick on which the normal law would bind but the Pressure law does not counts as held up. This fails on the old code;
   - outside Pressure the held-up rule is the old one;
   - `v_G_normal` is `+inf` with no lead, or with a lead beyond the factor.
2. **Regression:** sim-driver tests, the workspace (`tools/test-fast.py`) and session equivalence. The digests of races with Pressure are expected to move.
3. **Races:** the 26 races of design 2. **RUN PASS** on every gate; no criterion relaxed.
4. **The mechanism, race 1 all (`PB2_PHASELOG`):**
   - Pressure exits followed within 3 s by braking under the normal law: at most half of 220 (so 110 or fewer);
   - Pressure exits: fewer than 440.
5. **Report only (no pass line, the attack commits stay off):**
   - the line gap distribution (median, under 0.5 s), over the 24 races;
   - position swaps off the pit road;
   - the same on the BoP field (races 7-12, both arms).
6. A failure follows CLAUDE.md section 4.

### 5.3 Run 1 (target/pb2-accept-ph1): RUN NOT PASSED, first failure of this contract

| check | baseline (pq3) | run 1 | verdict |
|---|---|---|---|
| unit tests (5.2 item 1) | | pass; the Pressure test fails on the old rule | PASS |
| sim-driver, fixtures (6B procedure 9/9, 6B fixtures 7/7, rejoin 3/3) | | pass | PASS |
| workspace | 914 passed | 781 passed, 1 failed: `task4_4_inactivity` scenario (b), a pinned digest of a race with Pressure | expected to move (5.2 item 2); not re-pinned yet |
| session equivalence | 0xe928535caac4a0de | 0x349e3ea7bc9117db before this fix; now 0xfa993d4402303704 on both | PASS |
| pool gates | 33 of 33 | **32 of 33: "peaks > 8 m" strategy 4, control 0** (baseline 1 and 1) | **FAIL** |
| race 1 all: Pressure exits | 440 (112 by suppression) | **528 (434 by suppression)** | **FAIL** (limit fewer than 440) |
| race 1 all: exits followed by braking under the normal law within 3 s | 220 | **164** | **FAIL** (limit 110) |
| line gap under 0.5 s (report) | 0.7% | **15.1%** (p10 0.81 to 0.34 s) | report |
| position swaps off the pit road (report) | 62 | 99 | report |
| per-race criteria failing | 2 (c4 twice) | 5 (c4 three times; race 5 all c2 and c12) | report |

**Evidence for the failures:**
- **Deep excursions, all in race 5 all** (3) and race 2 all (1). Per-tick replays (`PB2_TRACE`, `PB2_PHASELOG`):
  - car 10 closes at about 6 m/s on car 6 on the main straight (64 against 58 m/s, both FreeAir), turns Following only at s 910, touches it (0.007 m) under braking and leaves the track avoiding;
  - car 21 closes on car 20 at 65 m/s, avoids to the right and runs 41 m off at turn 1;
  - **none of these cars was in Pressure** (engagement None throughout). The rule acts only in Pressure, so these are incidents of the changed race history, of a kind the baseline has once per arm.
- **The mechanism moved to the other exit path.**
  - Calm exits fell from 328 to 94.
  - Suppression exits rose from 112 to 434. With followers close behind, a moment of Avoidance is more frequent, and suppression drops Pressure to Assess and clears its windows.
  - So the fix works on the calm path, and the churn now runs through suppression.

**Decision (Opus, CLAUDE.md section 4): the next fix is the suppression path.** Section 5.4 states it.

### 5.4 Run 2 rule (preregistered)

**Rule.** Suppression no longer moves a Pressure belief to Assess.
- While suppressed (Avoidance, yielding, pit, retire, yellow), Pressure keeps its phase, its opponent and its windows, and requests nothing (no Pressure law), as before.
- Calm counting stays reset while suppressed, as before.
- An attack phase that is suppressed still ends as before, and its belief now goes to Pressure, not Assess.
- After suppression the ordinary Pressure rules apply (5.1).
- A real driver avoiding for a moment keeps attacking.

**Checks:** the same as 5.2, with two additions.
- A unit test: suppression in Pressure keeps the phase. It fails on run 1's code.
- The same mechanism limits on race 1 all:
  - Pressure exits fewer than 440;
  - exits followed by braking 110 or fewer.

A failure here is the second failure of this contract, so it is followed by an Opus review of the whole design (CLAUDE.md section 4).

### 5.5 Run 2 (target/pb2-accept-ph2): RUN NOT PASSED, the second failure; design review and run 3 rule

**Run 2:**
- every pool gate passes;
- workspace: `task4_4` (b) again (the expected digest move);
- **6B fixture P6 (the 12-car small race) fails: 20 contact ticks** (it must be 0), where run 1 passed;
- line gap under 0.5 s 15.7%;
- per-race failures: c2 twice, c4 four times.

**P6 evidence** (a temporary trace in the fixture, reverted):
- tick 4704: car 9 is in Pressure behind car 8, 0.22 s (12.8 m) back at 57 m/s;
- car 8 starts braking for the hairpin about tick 4720;
- car 9 is 1.4 m/s faster in the tow and starts braking about 0.4 s later;
- both then brake at 0.55-0.70, their normal hard braking, so the gap closes: 11.2, 8.9, 6.7, 4.7, 2.7, 0.7 m;
- contact at tick 4881. From 4740 car 9 is in Avoiding with no free side, and its speed is 4-5 m/s above the safety bound `v_safe` for 2 s at full braking.

**Review of the whole design (Opus, CLAUDE.md section 4, after two failures):**
- **5.1 does what it should.** Pressure stays on, and gaps under 0.5 s rose from 0.7% to about 15%. It stays.
- **5.4 is not the cause of the P6 contact.** The 0.22 s gap came from the Pressure law before any suppression, and run 1's code allows it too. It stays.
- **The exposed weakness is the Pressure gap itself, ahead of a braking zone.**
  - In Pressure the effective time gap is the pair gap `pair_time_gap(risk)` (0.10-0.20 s).
  - That is shorter than a driver's braking-onset latency (reaction 0.15-0.35 s plus perception delay).
  - With the attack commits off, a car cannot pull out. So straight behind, with more speed from the tow and the same deceleration, it reaches the car ahead.
  - Before 5.1, Pressure seldom lasted to the braking zone, which hid this.
  - Real drivers into a braking zone either pull out or keep about a reaction time.

**Run 3 rule (5.5):** while a braking zone is ahead, Pressure's gap is at least `reaction_time + perception delay`.
- "A braking zone is ahead" means the speed profile 3 s ahead (`s + 3 v`) is more than 3 m/s below the current speed (`PRESSURE_BRAKE_LOOK_S`, `PRESSURE_BRAKE_DROP_MPS`).
- The 3 s gives the car time to drop back before it brakes.
- Everywhere else the gap is unchanged: the short Pressure and pair gap on straights and in corners, and the tow gap at power-limited stations.
- 5.1 and 5.4 stay.

**Checks for run 3:**
- 5.2, plus a unit test of the floor;
- 6B fixture P6 passes;
- the mechanism limits on race 1 all;
- RUN PASS.

A failure in run 3 is reported to the user with the evidence, as the third failure after a full review.

### 5.6 Run 3 (target/pb2-accept-ph3): RUN NOT PASSED, the third failure; reported to the user

| check | baseline (pq3) | run 1 | run 2 | run 3 |
|---|---|---|---|---|
| pool gates failing | 0 | 1 (peaks > 8 m) | 0 | **4**: criterion 4 in 4 strategy races (control 1); criteria 2/11/12 in 2 races; 1 race with a Beached car or an episode over 60 s |
| 6B fixture P6 | pass | pass | **fail** (20 contact ticks) | pass |
| rear-end contacts (24 races) | 0 | 2 | 1 | **5** |
| line gap under 0.5 s | 0.7% | 15.1% | 15.7% | 7.1% |
| position swaps off the pit road | 62 | 99 | 58 | 96 |
| per-race criteria failing | 2 | 5 | 6 | 9 |

**Reading:**
- **5.1 keeps cars close behind,** as intended: 15-16% of crossings under 0.5 s, against 0.7%.
- **That closeness costs incidents.** No run met every gate. Each fix of one failure moved it elsewhere:
  - run 1 had a deep excursion and the suppression churn;
  - run 2 had a braking-zone rear-end in P6;
  - run 3's braking-zone floor halves the closeness and still has more rear-ends and blue-flag failures.
- **The underlying conflict:** a car that sits 0.2-0.4 s behind for long, with the attack commits off, cannot pull out. Straight behind it meets every braking zone and every lapped car with no way past.
  - Real close racing works because the follower moves aside: it attacks or takes a different line. That is the overtaking v2 machinery, which stopped at F2.
- **So close following and passing have to come together.** Pressure persistence alone gives the incidents without the passes.

**State: the three changes stay in the code behind a switch, default off.**
- The switch is `World::set_pressure_hold_enabled` (the runner's `PB2_PHOLD=1`), and it covers 5.1, 5.4 and 5.5.
- Off is bitwise the previous behaviour.
- Their unit tests run with the switch on.
- The next direction is the user's decision.

### 5.7 Run 4 (the user's "もう一度試してください", 2026-11-19): preregistered

**Base:** run 2 (5.1 + 5.4). It passed every pool gate. Its only real failure was the P6 braking-zone rear-end.

**5.5 narrowed (5.5b).** The braking-zone floor of the Pressure gap applies only when the ego is closing on its opponent: `v - v_lead > PRESSURE_CLOSING_MPS` = 0.5 m/s, with the look-ahead cut to 2 s.
- In P6, car 9 was 1.4 m/s faster at the braking onset.
- A car at the same speed brakes at the same point on the road and does not close.
- Run 3's floor applied to every Pressure car ahead of every braking zone, which halved the closeness and cost blue flags and rear-ends.

**For this run the switch is on by default** (`pressure_hold_enabled: true` in the World), so that the races and the fixtures (P6) both run with it.

**Checks:**
- every 5.2 check, and P6 passes;
- the 26 races give RUN PASS;
- the mechanism limits on race 1 all;
- report: the line gaps and the swaps.

If the run passes, the switch stays on by default. That makes it the user's requested behaviour, and `task4_4` (b) is re-pinned with this evidence. If it fails, it is reported.

### 5.8 Run 4 (target/pb2-accept-ph4)

| check | baseline (pq3) | run 2 | run 4 | verdict |
|---|---|---|---|---|
| pool gates | 33 of 33 | 33 of 33 | **33 of 33** | PASS |
| 6B fixtures (7), procedure fixtures (9), rejoin fixtures (3); P6 contact ticks | pass, 0 | P6 fails, 20 | **pass, 0** | PASS |
| workspace | 914 passed | `task4_4` (b) | 783 passed, `task4_4` (b) only (see below) | expected move |
| line gap under 0.5 s (report) | 0.7% | 15.7% | 11.9% (p10 0.46 s) | report |
| position swaps off the pit road (report) | 62 | 58 | 62 | report |
| rear-end contacts, 24 races (report) | 0 | 1 | 1 | report |
| per-race criteria failing (report) | 2 (c4 twice) | 6 | 4 (c4 three times, c2 once) | report |

**`task4_4` scenario (b):**
- With the switch off (073ac00), (a), (b) and (c) all match their pins. So the move of (b) comes from the Pressure hold alone.
- With it on: (a) 0x747a103b4beb5334 and (c) 0x1d4da78c8fc43459 are unchanged; (b) is 0xeee97e5b4fdb7716.
- Re-pinned to 0xeee97e5b4fdb7716, and the test passes.

**The mechanism (race 1 all, `PB2_PHASELOG`):**
- Pressure entries 117, exits 105 (baseline 440 and 440). The limit was fewer than 440: PASS.
- Exits followed within 3 s by braking under the normal law: 1 (baseline 220). The limit was 110 or fewer: PASS.
- Pressure now lasts. Each car enters it about 5 times a race instead of 18.

**Session equivalence:** 0x74e13c9d63f9ac2e on both the runner and the session: PASS.

**Verdict: every preregistered check of 5.7 passes.**
- The only failing line of the run is the `task4_4` pin, which moved as expected and is re-pinned with the evidence above.
- As preregistered, the switch stays on by default (`World::pressure_hold_enabled: true`). It is the user's requested behaviour.
- Run 1 to run 3 stay on record as failures.
- The independent Opus audit follows (the frozen crate).

**Audit** (independent Opus, bounded, of 073ac00 and 9812073): **APPROVED WITH NOTES**, none blocking. Recorded, no code changed:
1. **Lapped leads count as "held" more readily.** The counterfactual uses the normal gap for every lead, while the actual law gives a lapped lead the short gap. A backmarker in between keeps Pressure on a little more readily. Minor.
2. **Windows survive a long suppression.** Suppression keeps the Pressure windows (`held_up`, `closing`, `surplus`), so after a long one (a pit stop, a long yellow) Pressure, or an attack commit, could act on evidence from before it.
   - After a pit stop the opponent is usually more than 120 m away, and the belief is then dropped.
   - The attack commits are off by default.
   - **Open:** clear the windows after a suppression longer than the 5 s window, before the attack commits are ever turned on.
3. **The floor reads the reference profile.** The braking-zone test uses the reference `speed_profile`, not the consumables family the planner plans on, as `in_braking_zone` already does. On worn tyres the 3 m/s drop can be slightly off.
4. **The workspace counts differ by suite.** 783 against 914 is a different suite, not lost tests. The acceptance script runs a workspace subset of 56 test binaries; `tools/test-fast.py` runs 68.
5. **Open risks of the hold** (report rows, no gate):
   - per-race criteria failing went from 2 to 4, with one c2 (rear-end) race;
   - rear-end contacts in 24 races went from 0 to 1.
