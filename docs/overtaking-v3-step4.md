# Overtaking v3, step 4: driver skill on worn tyres (measurement, 2026-11-19)

The user's order (2026-11-19): first, the driver skill gap kept on worn tyres; then solo mistakes of realistic size; then passes that take a contact risk, with a realistic incident rate.

## Probe

`crates/sim-core/tests/overtaking_skill_probe.rs` (`#[ignore]`, report only):
- one car alone, so no traffic;
- spec A, the race's consumables, rolling start, 22 laps;
- three drivers with pace = braking = cornering = 0.4, 0.65 and 0.9, otherwise `balanced()`.

| driver | laps 3-5 | last 3 laps | fade | tyre wear at the end | lowest grip factor at the end | slip energy |
|---|---|---|---|---|---|---|
| slow 0.4 | 91.73 s | 91.98 s | +0.25 s | 0.132 | 0.949 | 53.2 MJ |
| mid 0.65 | 90.22 s | 91.18 s | +0.96 s | 0.146 | 0.936 | 56.0 MJ |
| fast 0.9 | 89.23 s | 90.72 s | +1.49 s | 0.163 | 0.917 | 59.1 MJ |

**The gap between the slow and the fast driver falls from 2.50 s per lap (laps 3-5) to 1.26 s (the last three), about half.** Mid against fast falls from 1.0 s to 0.46 s.

## Why

- **Wear** is `k_wear * P_slip * (1 + k_hot * max(0, T - T_opt))` (`sim-vehicle/src/consumable.rs`).
  - The fast driver slides its tyres 11% more (59.1 against 53.2 MJ), but wears them 23% more. The difference is the heat term.
  - The slip energy is spread alike over braking, full throttle and the rest (about 35%, 32% and 33% for every driver). No single phase stands out.
- **A slow driver runs with margin below the grip limit**, so lost grip costs it almost nothing (+0.25 s). A fast driver at the limit pays for every point of grip it loses.
- **`DriverModel::tyre_management` is unused.** Nothing in `sim-driver` reads it, only the validation. So in the model the faster driver always pays more for its speed, and no skill offsets that.

## Against the real world (not sourced)

- No published pro-against-amateur stint data was found.
- One analysis notes the method: compare each driver against its own first laps, because fuel and traffic confound pooled data.
- Real experience is that the better driver also manages tyres better: smoother inputs, less overheating. So its stint pace does not converge toward a slower driver's. The model's convergence to about half is likely too strong, but the size of the right effect is an engineering estimate.

## Candidate design (not made)

`tyre_management` acts through the controls only:
- when the driver's tyre-temperature reading (`DashReading::tyre_temp_c`) runs above the optimum, a better manager trims the slip it asks for in the high-energy phases (corner entry, exit traction);
- that cools the tyres and slows the wear, at a small pace cost;
- calibrated so that a driver's skill gap on worn tyres stays at a chosen share of the fresh gap.

It is a frozen-crate change: Opus gate and an audit.

## A1 contract (Opus, 2026-11-19; the user's "Yes, start A1")

A frozen-crate change (`sim-driver/src/grip_belief.rs`, `driver.rs`), designed and approved by Opus as the gate.

### Added evidence (probe, the tyre temperatures)

- The optimum is `t_opt` 90 C, with a hot-side band of 25 C.
- At lap 20 the tyres run 78-99 C for the slow driver and 80-104 C for the fast one; the rear right is the hottest.
- The fast driver loses grip both to wear and to the temperature factor above 90 C: lowest grip factor 0.917, against 0.949 for the slow one.
- The grip belief assumes the nominal wear of 0.00133 per lap (2.7% over 20 laps) for every driver. That is near the slow driver's real loss (about 3%) and well below the fast one's (6.8%).

### Rule (both act only on the driver's grip belief `g_plan`, so the controls stay ControlInput only, with no RNG)

1. **Tyre management.**
   - With the hotter dash axle temperature `T` (`DashReading::tyre_temp_c`) above `t_opt + MGMT_DT0_C`, the driver lowers its plan:
     `g_plan -= MGMT_GAIN * tyre_management * min(1, (T - t_opt - MGMT_DT0_C) / d_t_hot)`.
   - It takes the corners a touch slower while the tyres are hot. That cools them, keeps their grip and slows the wear.
   - A better manager reacts more, so it trades a little pace for better tyres later.
2. **Reading the wear.**
   - The wear a driver assumes is the nominal one scaled by its skill: `deg_assumed = deg_nominal * (READ_LO + (READ_HI - READ_LO) * skill)`, where `skill = (braking_skill + cornering_skill) / 2`.
   - A less skilled driver assumes less wear than there is. Late in a stint it overdrives, and the physics decides the cost (slides, time, tyre).
   - The existing feel (`c_feel`, lowered by slides) still corrects it in part.
3. **The switch.** `Driver::set_tyre_skill_enabled`, through `World::set_tyre_skill_enabled`, applies to drivers spawned before and after the call. The default is on in the World once the checks pass. Off is bitwise the previous behaviour.

The constants are calibrated once on the solo probe, against criterion 1 below, before the races run. They are not tuned on race results.

### Preregistered checks

1. **Solo probe:** the slow-against-fast gap in the last 3 laps over the gap in laps 3-5 is 1.10-1.30. The same for mid against fast: 1.00-1.40.
2. **Every driver still fades:** last 3 laps slower than laps 3-5.
3. **Fresh tyres keep their worth:** in the races, the pace step at a stop (laps 2-4 after it against 3 before) has a median of at least 0.8 s (now 1.14 s).
4. **Races:** the 26 races of design 2 give RUN PASS.
   - Position swaps off the pit road do not fall: at least the baseline's 62 over 25 races, in run 4 of step 1.
   - Time within 1 s at the line does not fall: at least 29.3% of crossings.
5. **Regression:** sim-driver unit tests, the workspace, session equivalence.
6. A failure follows CLAUDE.md section 4.

## A1 calibration (solo probe): the criterion is not reached; reported to the user

| setting | slow fade | mid fade | fast fade | slow-fast late/early | mid-fast late/early |
|---|---|---|---|---|---|
| off (baseline) | 0.25 | 0.96 | 1.49 | 0.50 | 0.46 |
| reading with less wear assumed (first form, READ 0.4-1.0), management 0.03 | 0.22 | 0.91 | 1.53 | 0.47 | - |
| caution 2.0, management 0.03 (from 3 C) | 0.68 | 1.31 | 1.62 | 0.63 | - |
| caution 3.0, management 0.10 (from 0 C) | 1.14 | 1.29 | 1.49 | 0.86 | - |
| **caution 3.0, management 0 (kept)** | 1.03 | 1.32 | 1.53 | **0.82** | **0.81** |

Fades in seconds. The criterion asks for late/early 1.10-1.30 (slow-fast) and 1.00-1.40 (mid-fast).

**Findings:**
- **The first form of "reading the wear" pointed the wrong way.** A less skilled driver assuming less wear than there is just has more margin; its pace is a margin below the limit, so it hides the misjudgement. The realistic form is the reverse: on worn tyres a less skilled driver loses confidence and backs off more than needed. With that the slow driver fades 1.03 s instead of 0.25 s.
- **A uniform management margin does not pay.**
  - Fast driver, gain 0.25: the hottest tyre goes from 104 C to 100 C, and the real grip at the end from 0.921 to 0.943. But the planned grip falls to 0.896, so the laps get slower (fade 1.67 s).
  - Taking every corner a touch slower costs more than the cooler tyres return.
  - Real management is targeted: lifting before braking zones, gentle throttle out of corners. Here those are the high-energy phases (braking 35%, full throttle 33% of the slip energy).
  - So `MGMT_GAIN` is 0 until management acts on those phases only.
- **The fast driver's fade is physics:** its real grip falls 6-7% over the stint (wear and heat at the limit), against 3% for the slow one.

**State:**
- The code stays behind `World::set_tyre_skill_enabled`, default **off** (bitwise; workspace passes). The kept form is caution 3.0 with management 0.
- The criterion is not met, and the next step is the user's decision. Either:
  - (a) the targeted management (lift-and-coast and traction finesse), which is more modelling, with an uncertain reach; or
  - (b) a revised target, such as the skill gap kept at 80-100%.

## A1 (a): targeted management (the user's "aで進めて")

**Rule:**
- The tyre-saving level is `tyre_management * hot * SAVE_SCALE` (clamped 0..1), where `hot` is the dash's hotter axle over `t_opt + 3 C`, in units of `d_t_hot`, and `SAVE_SCALE` is 4.
- **Traction finesse:** the throttle's traction cap uses `1 - TRACTION_SAVE * level` of the rear grip (`controller.rs`), so less wheelspin.
- **Earlier, gentler braking:** the planner's braking skill factor is multiplied by `1 - BRAKE_SAVE * level` (`planner.rs`). That is lift-and-coast in effect, consistent with the speed target.
- Level 0 is bitwise the previous driver. The whole rule is behind `set_tyre_skill_enabled`, default off.

**Solo probe (with caution 3.0):**

| TRACTION_SAVE, BRAKE_SAVE | fast slip energy | slow / mid / fast fade | slow-fast late/early | mid-fast late/early |
|---|---|---|---|---|
| none (caution only) | 59.1 MJ | 1.03 / 1.32 / 1.53 s | 0.82 | 0.81 |
| **0.12, 0.10 (kept)** | 56.5 MJ | 1.05 / 1.33 / 1.38 s | **0.88** | **0.96** |
| 0.25, 0.20 | 55.5 MJ | 1.07 / 1.32 / 1.53 s | 0.82 | - |
| 0.40, 0.10 | 55.1 MJ | 1.03 / 1.27 / 1.64 s | 0.78 | - |
| 0.15, 0.30 | 55.3 MJ | 1.04 / 1.37 / 1.48 s | 0.83 | - |

**Why it stops near 0.9:**
- About 60% of the slip energy is lateral: braking-lat 17%, throttle-lat 15%, the rest 31%.
- The tyre model gives a cornering force only for a slip angle. So the same cornering speed cannot be had with less slip, and saving lateral energy means cornering slower, which costs more than it saves.
- Throttle and braking savings can trim only the longitudinal third. Beyond 0.12 and 0.10 they cost more pace than they save in fade.

**State:**
- Kept: caution 3.0, management through the controls at 0.12 and 0.10. Default off; workspace passes; sim-driver 371.
- Reached 0.88 (slow-fast) and 0.96 (mid-fast), against the criterion of 1.10-1.30 and 1.00-1.40. **Not met.**
- The remaining levers are the user's decision:
  - more caution for less skilled drivers on worn tyres (a stronger confidence loss; real size unknown);
  - accept a target of about 90-100% (the gap kept, not grown).

## A1 target revised (the user's decision, 2026-11-20)

The user asked which method fits reality.

**The answer (reasoning, not sourced):**
- Between drivers of similar skill, the gap stays about the same as the tyres wear.
- Between very different drivers it widens. That comes mainly from the less skilled driver's slides and small errors on low grip, not from extra caution.

**Decision ("よいです"):**
- **A1 targets a gap kept at 90-100%** (criterion 1 now: slow-fast and mid-fast late/early in 0.90-1.00), with no more caution than needed.
- **The widening comes in A2**, as mistakes and slides that rise with tyre wear and fall with skill.

This replaces criterion 1's 1.10-1.30 and 1.00-1.40, a relaxation the user decided. Criteria 2-6 are unchanged.

### Final calibration (solo probe, before the races)

**`CAUTION` 3.5.** The probe now takes a seed (`SKILL_SEED`). Three-lap means are noisy: mid against fast ranges 0.79-1.01 over the seeds. So the ratio is the mean over seeds, a change of the estimator only.

| CAUTION | slow-fast (3 seeds) | mid-fast (3 seeds) |
|---|---|---|
| 3.0 | 0.867 | 0.901 |
| 3.25 | 0.916 | 0.886 |
| 3.5 | 0.934 | 0.894 |

At 3.5, over six seeds (7-12):
- **slow-fast 0.938** (se 0.009): in 0.90-1.00. PASS.
- **mid-fast 0.894** (se 0.035): 0.006 under the band, within one standard error. **Recorded as a borderline fail, reported.**
- Criterion 2: every driver fades. Mean fade slow 1.24 s, mid 1.29 s, fast 1.40 s; the smallest is 1.17 s. PASS.

## A1 race run (target/pb2-accept-a1, A1 on, caution 3.5): RUN NOT PASSED, first failure

| check | baseline (ph4) | A1 | verdict |
|---|---|---|---|
| pool gates | 33 of 33 | 33 of 33 | PASS |
| workspace | pass | 784 passed, 0 failed | PASS |
| 6B fixtures | 7 of 7 | **6 of 7: P6, 6 contact ticks** | **FAIL** |
| 3. pace step at a stop, median | 1.14 s | 1.45 s | PASS (at least 0.8 s) |
| 4. position swaps off the pit road | 62 | 63 | PASS |
| 4. crossings within 1 s | 29.3% | **27.4%** | **FAIL** (at least 29.3%) |
| crossings within 0.5 s (report) | 11.9% | 11.6% | report |
| rear-end contacts, 24 races (report) | 1 | 0 | report |
| per-race criteria failing (report) | 4 | 2 (c4) | report |

**P6 evidence:**
- Isolation: caution 0 gives 0 contact ticks; the braking saving or the throttle saving at 0 still give 6. So caution is the variable.
- The per-tick trace (temporary, reverted) shows it does not act locally:
  - it is stint lap 1, so both cars plan with about the same grip (0.900-0.914);
  - car 9, in Pressure, is 8 m behind car 8 in the hairpin braking zone, 4.6 m/s faster, because car 8 started braking earlier;
  - both brake at about 0.6, the gap closes from 8.0 to 0.3 m, and car 9 is in Avoiding with no side.
- This is step 1 run 2's braking-zone case. Caution's small change only moves the race onto it.
- The 5.5b floor misses it: the speeds were equal before the zone, and the closing arises inside it, from the lead braking earlier.

**Crossings within 1 s:** with the skill gap kept instead of halving, the field spreads more over a stint, which lowers time within 1 s. This is a direct consequence of A1's aim.

**State:** A1 is back to default **off**. The two rows are reported to the user. Both touch decisions already planned:
- P6 is a zero-contact fixture, which stage C would turn into a rate;
- the 1 s row conflicts with keeping the skill gap.

## The user's decision on the 1 s row (2026-11-20)

The user accepted the lower time within 1 s ("Accept it") as a consequence of keeping the skill gap. From here, crossings within 1 s are **reported, not judged**, for A1.

## P6: the cause and the fix (Opus, preregistered 2026-11-20)

**Evidence** (temporary per-tick trace of cars 8 and 9 with A1 on, reverted):
- Car 9 follows car 8 at a 12 m bumper gap at 57 m/s (about 0.28 s centre to centre) into the hairpin.
- At s 3124, just before the braking zone, car 9 enters **Avoiding** on car 8, with no lateral target, and stays there to the contact. Engagement is suppressed, so the Pressure law (and the 5.5b floor) is not in force.
- In Avoiding the planner applies only the safety bound `v_S` (audit N5): `v_G` is Following-only. With the room `g - d0 - v tau` at 0, `v_S` equals the lead's perceived speed. The ego matches the lead's speed but never restores the gap.
- Both cars drive the same speed at the same place through the braking zone. So the time gap stays about 0.28 s while the speed falls from 58 to 17 m/s, and the bumper gap shrinks from 12 m to 0: contact at the apex.
- Car 8 brakes earlier than the track's point because its own bound is set by the car ahead of it.
- A first candidate (the 5.5b floor also for a lead in a train) was tried and never fired, because Pressure was suppressed; reverted.

**Fix (5.6, Opus gate, sim-driver):** in an avoidance with **no lateral target** (braking only: the ego cannot go round), the gap law `v_G` also applies. An avoidance with a side to go to keeps N5 (`v_S` alone). Switch: `World::set_gap_law_braking_avoidance_enabled`; off is bitwise the previous driver. Unit test `the_gap_law_holds_in_a_braking_only_avoidance_with_the_switch_on`.

**Discriminating check, done:** P6 with A1 on: 6 contact ticks without the fix, **0** with it (fixture passes).

**Race run (target/pb2-accept-a1b), A1 and 5.6 both on by default:**
- pool gates 33 of 33;
- workspace passes, apart from digest pins that move with the default change (each re-pinned only with the evidence that it moves for this reason alone);
- 6B fixtures 7 of 7, P6 0 contact ticks;
- the pace step at a stop, median, at least 0.8 s;
- position swaps off the pit road at least 62;
- report: crossings within 1 s and 0.5 s, rear-end contacts, per-race criteria.

If it passes, both switches stay on by default and an independent Opus audit follows (frozen crate). If it fails, the stop rule applies.

### Run target/pb2-accept-a1b (A1 + 5.6): RUN NOT PASSED

| check | A1 run | A1 + 5.6 | verdict |
|---|---|---|---|
| pool gates | 33 of 33 | **30 of 33**: criteria 2/11/12 on the pairs (strategy 3, control 1), all strategy arms (3 of 12), peaks > 8 m (strategy 8, control 1) | **FAIL** |
| P6 | 6 contact ticks | 0 | PASS |
| workspace | pass | `blue_flag_transport` pins (3) move | expected move, not yet checked |

New incidents in races 4, 8, 9, 11 (all). Traces (runner `PB2_TRACE`, read-only):
- **Race 11, car 12:** in a braking-only avoidance behind a much slower car 7, 5.6's `v_G` is 18 m/s at 56 m/s (the full gap law at a small gap asks for an emergency stop; `v_S` was 36.7). It brakes hard in the corner and runs off. **5.6 acting directly.**
- **Race 4, car 10:** already sliding in an avoidance, steering at full lock; the same pattern.
- **Race 9, car 6:** a different case, without 5.6 acting locally. Car 21 (in Pressure on car 20) moves onto its corner line while car 6, about 6 m/s faster, is beside and just behind it. Car 6 runs off. Recorded as a known weakness for stage B (a defender's awareness of a car alongside).

**Two failures of the A1 race contract: design review (Opus).** A1 itself (the solo criteria, swaps, the stop step) holds in both runs. Both failures come from close-following mechanics that the changed race histories reach. 5.6's cause analysis stands: a braking-only avoidance has no way to reopen the gap. Its size was wrong. The full gap law is a regulator for Following, not a target for an emergency.

**5.7 (replaces 5.6):** in a braking-only avoidance, the target is `max(v_G, v_lead - 3 m/s)` (`AVOID_GAP_OPEN_MPS`), still under `v_S`. The gap reopens at up to 3 m/s, about the closing P6 builds, and never by an emergency stop. P6 with 5.7: 0 contact ticks (passes). Run target/pb2-accept-a1c with the checks of 5.6.

### Run target/pb2-accept-a1c (A1 + 5.7): pool 33 of 33, 6B fixtures 7 of 7 (P6 passes), procedure 9 of 9, rejoin 3 of 3, C8 pass

Open (not yet done): the three `blue_flag_transport` digest pins fail (to be checked that they move only with the two switches, then re-pinned); swaps, the stop step and the crossings to be read from the races; the independent Opus audit (frozen crate). Both switches are on by default in this commit.

**a1c, the A1 rows (read with `tools/overtaking_step1.py`):**

| check | ph4 | A1 | A1 + 5.6 | A1 + 5.7 | verdict |
|---|---|---|---|---|---|
| position swaps off the pit road | 62 | 63 | 104 (incident-driven: races with 16 and 24) | **46** | **FAIL** (at least 62) |
| median swaps per race | 1 | 2 | 3 | 2 | report |
| crossings under 1.0 s | 29.3% | 27.4% | 25.0% | 25.4% | report (the user's decision) |
| crossings under 0.5 s | 11.9% | 11.6% | 9.8% | 10.5% | report |
| rear-end contacts outside the windows | 1 | 0 | 5 | 0 (one race fails criterion 2 by its own rule; the pool passes) | report |

**Swaps, A1 against A1 + 5.7 on the same seeds:** mean difference -0.68 per race, standard error 0.47 (t about -1.4). The total is carried by a few races (A1 had two races with 9). The fall is within the race-to-race noise, but the row fails as registered.

**`blue_flag_transport`:** with both switches off all 5 tests pass; with only A1 off they still fail, so 5.7 moves them too. With both on the pins would be 0xad5d9b0fd94088d9 (pre-B1 trace, twice) and 0x65848cc7f4d39f97 (straight launch). Not re-pinned, since the switches go back off.

**State:** A1 and 5.7 are back to default **off**; the swaps row goes to the user (accept it as noise, or keep the row). The independent Opus audit waits for that decision.

## How often the braking-only avoidance gap acts (the user's question, 2026-11-21)

The user asked whether a car going for a pass usually has no side to go to, so that 5.7 would act at the passes. Measured with `PB2_AVOIDLOG=1` (read-only; A1 on, 5.7 off, the 12 "all" races; digests equal run a1's) and `tools/overtaking_avoidgap.py`:
- episodes where 5.7's target would bind: **about 2 000 per race**, median 0.23 s long; 65% with no engagement, 31% in Pressure (about 600 per race), 4% in Assess;
- of 42 passes off the pit road, **2** came within 20 s after an episode of the passing car on the passed car.

So 5.7 seldom acts at the pass itself, but it acts all the time while cars run close, including about 600 times a race in Pressure, each time asking for up to 3 m/s below the lead. That is the likely cause of the swap fall: it takes away the closeness that passes need. The earlier description of it as an emergency-only measure was wrong.

## 5.8 (replaces 5.7's condition; preregistered)

The bounded gap speed of 5.7 acts only when the gap would close at the corner ahead: with the present time gap kept down to the lowest planned speed within 3 s ahead (`AVOID_CORNER_LOOK_S`), the bumper gap would fall below `d0` (`gap_closes_into_corner`: `ds v_min / v - lengths < d0`). That is P6's mechanism; on straights and in light braking it does not act. Unit test `the_gap_law_holds_in_a_braking_only_avoidance_with_the_switch_on` covers both sides. P6 with A1 + 5.8: 0 contact ticks.

**Run target/pb2-accept-a1d (A1 + 5.8 on by default):** the checks of 5.6, with swaps off the pit road at least 62 judged. If `blue_flag_transport` moves, it is checked against both switches off.

### Run target/pb2-accept-a1d (A1 + 5.8)

| check | ph4 | A1 | A1 + 5.7 | A1 + 5.8 | verdict |
|---|---|---|---|---|---|
| pool gates | 33/33 | 33/33 | 33/33 | **33/33** | PASS |
| 6B fixtures, P6 | 7/7 | 6/7 (P6) | 7/7 | **7/7, P6 0** | PASS |
| procedure 9, rejoin 3, C8 | pass | pass | pass | **pass** | PASS |
| workspace | pass | pass | 3 pins | **785 passed, 0 failed** (5.8 does not act in `blue_flag_transport`) | PASS |
| pace step at a stop, median | 1.14 s | 1.45 s | - | **1.43 s** | PASS (at least 0.8 s) |
| swaps off the pit road | 62 | 63 | 46 | **59** | **FAIL** (at least 62) |
| median swaps per race | 1 | 2 | 2 | 2 | report |
| crossings under 1.0 s / 0.5 s | 29.3 / 11.9% | 27.4 / 11.6% | 25.4 / 10.5% | 27.2 / 11.9% | report |
| rear-end contacts outside the windows | 1 | 0 | 0 | 1 (criterion 2 in one race; the pool allows it) | report |

Swaps on the same seeds: against A1, -0.16 per race (standard error 0.36); against ph4, -0.12 (0.48). No measurable change. The row misses 62 by 3, which goes to the user. A1 and 5.8 are default **off** until then.

**The user's decision (2026-11-21): "Accept, turn on".** The swaps row (59) is accepted as noise. A1 and 5.8 are on by default (`World`); off is bitwise the earlier behaviour. The run a1d evidence is that of this default. The independent Opus audit follows.

**Audit** (independent Opus, bounded, of 6f4e53b..ba8925c in sim-driver and `world.rs`): **APPROVED WITH NOTES**, none blocking; no CRITICAL invariant touched; off is bitwise. Notes:
1. With 5.8 on, the planner's gap speed is finite in a braking-only avoidance, so `opp_bound` can read true one tick after an avoidance against the engagement opponent ends. Run a1d contains it; recorded as behaviour.
2. The telemetry recomputes `gap_closes_into_corner` (the loop runs twice a tick in such an avoidance). Cost only; not changed.
3. The check uses the ego's own speed profile for the lead's future speed; a lead that brakes earlier is under-predicted, `v_safe` still bounds it.
4. A misplaced doc comment on `Driver::safe_bound`: fixed.
5. `Driver` defaults both switches off, `World` on (as documented).
