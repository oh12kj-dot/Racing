# Overtaking v3 B1: where the passes are lost (measured 2026-11-24) and the contract for the next change

## 1. Evidence

Real: IMSA GT-only races (time cards, green laps, no in/out laps). Simulator: a2d (attacks off, 24 races), `target/pb2-attack-a2` (attacks on, 12 strategy races, mistakes on). Tools: `overtaking_encounters.py`, `overtaking_straight.py`.

**Pace spread is not what is missing.** Clear-air pace p10-p90: simulator 1.79 %; real 1.01-2.75 % by race (corrected 2026-11-25; first written 0.97). This corrects step 2 and the plan ("real speed differences: largely missing"). Limit: clear-air pace is known for few close pairs here (245 of 4 855 within 1 s).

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

## 5. Step 1 done (2026-11-25): where the straight-line pass is lost

**Method.** `ceiling_on_the_straight` (`overtaking_placed.rs`): two cars placed at s 300, each at its own settled solo speed; both Drivers see no other car (`World::set_blind_for_tests`, test feature, no frozen crate): no gap law, no `v_safe`. Wake and contact stay. The follower pulls out 3 m (to the inside of the track; the other side is off the road there) at a 3 m bumper gap or at s 850.

**Result (wake 0.15, equal pace 0.65, 8 m):** in the tow the follower gains up to +2.2 m/s and reaches the pull-out at 3 m. Then, in 80 m, the surplus goes to -0.1 m/s and it never gets alongside (nose 1.1 m short of the tail at the lead's brake onset).
- It is not the drag alone: losing the tow costs about 0.3 m/s^2 (estimate), about 0.4-0.6 m/s here. The trace shows the follower's **throttle going 1.00 to 0.17**: out of the tow its target falls from 70.3 to 67.5 m/s (`v_pace`, the clear-air profile times the driver's pace scale, 0.90-0.98) and it lifts.
- The same scale makes slower drivers lift on an empty straight: pace 0.4 drives it at 0.88 mean throttle and never flat out; 0.65 at 0.95; only 0.9 is flat out. Speed at s 950: 64.7 against 67.2 m/s in the same car. The field's pace is drawn from 0.4-0.9.
- With a follower 1 % faster from 4-6 m it gets +1.6 to +1.8 m of overlap at the brake onset; with wake 0.30 up to +5.6 m. So neither the gap law nor the wake model alone is the loss.

This is a defect against real driving: nobody lifts on a straight, and nobody lifts because he has a run. Overtaking v2 W2 (6.25) tried it for attacking cars only and was judged together with W3 on another row; the lift on an empty straight and at the pull-out were not traced then.

## 6. Contract F1 (Opus, 2026-11-25; frozen `sim-driver`): flat out where the car is power-limited

**Change.** At a power-limited station (`attack::power_limited`: the reference line straight, the profile not decreasing) the driver's pace scale and corner margin do not lower the speed target (`v_pace = v_cap_eff`). Everywhere else (corners, corner exits, braking zones) they act as before. `v_horizon`, `v_safe`, the gap law, the blue flag cap, hazards, the pit and mistakes are unchanged, and the T-AI-04 clamp holds.
- The pace difference between drivers then comes from braking, corners and exits only.
- Switch `Driver/World::set_flat_out_straights_enabled`; default off until the rows below pass; off is bitwise.
- Not changed: the engagement predictions that use `pace_scale` (the lead trajectory). Judged in the next step if the races show it.

**Rows (before any run).**
1. Off: the workspace passes with no re-frozen hash.
2. Ceiling test, on: after the pull-out the follower's throttle stays at 1.00 until its own braking; at equal pace, wake 0.15, 8 m, the surplus at the lead's brake onset is at least half of that at the pull-out. Otherwise this is not (only) the cause.
3. Solo: every pace 0.4-0.9 is flat out on 95 % of s 350-960.
4. Races (12 strategy seeds, attacks off and on): clear-air pace spread p10-p90 within the real 1.01-2.75 %; every stage C row. Reported, not gated: passes per 100 car-laps by `overtaking_linepasses.py` against real 3.12.
5. Then the 26-race acceptance and one bounded Opus audit before the default changes.

## 7. F1 results so far (2026-11-25, switch on)

- **Row 3 pass:** solo, every pace 0.4-0.9 flat out on 100 % of s 350-960 (before: 0 to 100 %). The lap spread between pace 0.4 and 0.9 goes from 1.93 s to 1.28 s (88.40 to 87.12).
- **Row 2, partly:** the surplus kept at the lead's brake onset is +1.16 of +1.49 m/s (78 %, row: half); before it was -0.06 of +2.10. The literal "throttle stays at 1.00" fails for about 0.2 s at the pull-out: the traction cap during the fast 3 m move cuts it to 0.44 (it costs about 0.45 m/s; the move is a 1.3 s swerve). Not the pace lift; not changed.
- **Races** (`target/pb2-f1a` attacks off, `pb2-f1b` attacks on, 12 strategy seeds, whole races): clear-air pace p10-p90 2.13 % and 2.10 % (row: 1.01-2.75, pass). Passes per 100 car-laps 0.43 off (a2d: 0.31 over 24 races) and 0.77 on (attacks before F1: 0.59); of a car at normal pace 0 off, 9 on. Gap under 0.5 s: passed within a lap 0 of 825 off, 6 of 1 097 on (0.55 %); real 8.4 %.
- So F1 removes a real defect, but it is not the missing conversion.

## 8. What is, and is not, missing (measured the same way on both sides)

| | real | simulator | verdict |
|---|---|---|---|
| clear-air pace spread p10-p90 | 1.01-2.75 % | 2.1 % (F1 on) | same |
| tow: top speed against own clear-air median, car ahead 0.35-0.45 s at a timing line (median) | GT3, 6 IMSA 2026 races: +2.7 km/h (0.45 s), +0.9 at 1.1-1.6 s; one-make (Carrera Cup, Super Trofeo): about 0 | +1.4 to +2.0, +0.4 | same order; `DRAG_REDUCTION_MAX` 0.15 stays |
| lap-to-lap consistency, clear air: robust sigma of consecutive laps / sqrt 2 | 0.20 s (VIR 2022-2026, n 2 891) | 0.21 s (n 3 432) | same |
| a car with a follower within 0.5 s loses at least 0.5 s in a sector | 14.0 % of sector-laps (5.3 % with nobody behind) | 6.5-6.8 % (6.2-7.7 %) | opportunity rate in clear air the same; more loss in company in the real data (part of it is being passed) |
| **passed in that sector, when it lost 0.5-0.8 / 0.8-1.2 / 1.2-3 s** | **24 / 30 / 37 %** | **2 / 7 / 0 % attacks on; 0 / 0 / 0 off** | **the missing part** |

Real passes (VIR, 203 with the lead less than 3 s slow): gap at the sector start median 0.24 s; the passed car loses 0.78 s in the sector (0.55-1.29), the passing car 0.08 s. Tools: `overtaking_consistency.py`, `overtaking_opportunity.py`; the real numbers were read in the browser from the IMSA time cards (nothing saved).
- The VIR 2026 race alone gave +3.4 km/h for the tow; the six-race figure above replaces it.
- Limit: the real loss mixes cause (a mistake) and effect (being passed costs time).
- Limit: the simulator sector table is 7 races of about 23 min (seeds 1, 2, 3, 5, 6, 8, 10), 0.5 s or more: 54 (off), 74 (on) events.

**What the simulator follower does there** (`target/ev.txt`, 32 events in 4 races with attacks on, `PB2_BIND_ALL`): in 24 of the 32 it stays in Pressure around the largest closing and brakes behind the slow car (closing up to 9.7 m/s, smallest gap 0.2-18 m); in 8 an attack or its abort shows up. Race 1, cars 17/18: closing +9.6 m/s at a 4.8 m gap, then `Avoiding` and the safety bound, down to a 0.3 m gap, then following it out of the corner. By code reading, the attack machine does not evaluate a commit in mid-corner or at the exit: `try_attack` returns unless the car is in a dive window (1 s before to 30 % into a braking zone) or on a power-limited straight in a felt wake.
- Where it does evaluate, the live-switch gate R2 (the measured closing must reach overlap before the next braking point) refuses nearly everything: at the hairpin (s 3000-3250) one commit in four races.

Row 1 pass: the workspace with the switch off, 788 passed, 0 failed, no hash re-frozen.

## 9. Contract B2 (Opus, 2026-11-25; frozen `sim-driver`): the opportunity commit, exploration first

**Change** (behind its own switch on top of the attack switch; off is bitwise): `try_attack` gets a third commit interval next to the dive window and the straight interval.
- **Opportunity:** the opponent is slower than the ego would be there. `u = v_prof(s_opp) r - v_opp`, with `r = v / v_prof(s)` the ego's own present share of the reference speed at its own station, so that the geometric closing of a braking zone or an acceleration phase cancels. The interval is open when the mean of `u` over 0.25 s (15 ticks of delayed perception) is at least `U_MIN` = 2.0 m/s and the mean closing over the same ticks is positive.
  - `U_MIN` is an estimate, not a sourced number: 0.5 s lost in a 5 s corner at 30 m/s is about 3 m/s. It is judged by the conversion table, not tuned to pass counts.
- The drive is `u` (the gates `A_MIN` and R2 are replaced by: the bumper gap plus `RUN_OVERLAP_M` is closed at `u` within 3 s). The tow gap condition (1), the side order, gates G (as in the dive window: the start point only, the speed adapts along the path) and T, the conflict station, the fit (`l_trans + DIVE_FIT_M <= d_x`), two wide, and the bail-out (7) are unchanged.
- After the commit nothing is new: Attack, Alongside, `v_X`, Q, M, Abort and Return as they are.
- The avoidance is not changed: a car that cannot find a side still brakes behind.

**Exploration rows** (7 races of 26 min, F1 on, attacks on; the sector table of section 8; the decision is by the direction, and the acceptance rows come after):
1. Conversion at a loss of 0.5 s or more: above the 2 of 74 without it, reported against the real 24 / 30 / 37 %.
2. Contacts of the attack phases, excursions and stage C rows: reported. If the at-fault contacts per race exceed the stage C mean (2.19 a race, real), B2 as designed fails.
3. If the conversion does not rise, the events are traced by the refusing gate before any further change (no second guess).

## 10. B2 exploration run 1 (2026-11-25): row 1 up, row 2 fails

Attacks, F1 and the opportunity on, 7 races of 26 min (seeds 1, 2, 3, 5, 6, 8, 10), against the same without the opportunity:
- Conversion at a loss of 0.5 s or more: 6 of 85 (4 / 12 / 20 % by loss bin) against 2 of 74 (2 / 7 / 0 %). Real 24 / 30 / 37 %. Completions 11 against 2, alongside 59 against 13.
- **Fails:** contact runs in the attack phases 157 (rear-end 55, side 69, other 33) against 24; race 2 ends with all 24 cars retired: 16 and 18 stop at s 3607 and the field jams behind them (race control's stall rule).
- **Evidence for the first cause:** the detection is wrong, not only the passing. 957 of 1 355 attacks are opportunities; they come in heaps at s 1000, 1600, 2000 (491) with a median smallest centre distance of 9-11 m and a closing of -1 to +3 m/s at the commit, so nobody was slow there. `u` compares with the reference profile times the ego's present share of it, and the share is not constant (braking, exits). 42 of 68 episodes with a contact are at s 2800-3000 (217 attacks).

### B2.1 (preregistered, one causal change): the reference is the ego's own last lap

`u = v_own(s_opp) - v_opp`, with `v_own` the ego's own speed at that station on its latest lap (5 m bins, written by the ego as it drives; no bin, or older than a lap: no opportunity). Nothing else changes. Rows as in section 9, plus: the share of opportunity attacks whose smallest centre distance stays over 9 m goes down from its present value.

## 11. B2.1 run (2026-11-25): the contacts fall, the conversion does not rise. Failure 2 of B2; code reverted

Same 7 races. Contact runs 44 (B2 157, none 24), nobody retired; opportunity attacks with the smallest centre distance over 9 m 52 % (B2 55 %, so this row does not move); non-dive attacks 514 (957). Conversion at 0.5 s or more: 3 of 94 (2 / 5 / 9 %), B2 6 of 85, without 2 of 74: no rise that the numbers can show. One race fails criterion 2.
- B2 and B2.1 are not adopted; the code is reverted (`docs/evidence/overtaking-v3/b2-b21-not-adopted.diff`). The measuring tools stay.

### Design review (Opus, CLAUDE.md section 4, after failure 2)

The premise of B2 (the follower does not use the lead's mistakes) reads the conversion table the wrong way round:
- Real leads with nobody behind lose 0.5 s or more in 5.3 % of sector-laps, with a follower within 0.5 s in 14.0 %. The passes are 3.9 % of those sector-laps (131 of 3 359). If they all came out of the 5.3 % ordinary mistakes, three of four mistakes would be punished with a pass: not plausible. So most of the lost 0.8 s is the **effect** of the pass, not its cause: the passing car takes the inside under braking and the passed car yields the corner.
- The right measure is therefore the passes per close sector-lap (a follower within 0.5 s at a sector start, lead under 3 s slow): real 170 of 3 491 = 4.9 % (6.8 / 3.0 / 4.8 % by sector); simulator to be counted by the same rule.
- In the simulator the attacker would have to be alongside before the lead turns in, from 11-13 m (bumper) at the brake onset, and the lead never gives up a corner (it holds its line unless the attacker is at its mirror, rule M). Real passes start from the same distance (0.24 s).

**Next question (one measurement, before any code):** how many metres can an attacker gain on the same braking zone if it brakes at the tyre limit while the lead brakes as its driver does (blind follower, inside line, late-braking factor up to the deliverable; the hairpin s 3188 and the zone at s 2800), and with which gain at the turn-in does a real driver count as "alongside, the corner is mine"? The first is a placed-pair test as in section 5 (`set_blind_for_tests`); the second is a sporting rule (FIA/SRO overlap guidelines) to be sourced, against rule M (the front axle at the mirror).

## 12. F1 audit (independent Opus, 2026-11-25): APPROVED WITH NOTES, nothing blocking

1. **Pit:** with a pit call the pit line's constant 16.0 m/s zone counts as power-limited, so the target there rises from about 14-15.7 to 16.0 m/s. The caps and the limiter hold (limit 16.67). This goes past section 6's "the pit is unchanged"; stated here, to be judged by the Speeding rows (0 required).
2. The opponent pace estimate (`predictive.rs`, `v / v_profile` on non-decreasing stretches) sees slow drivers up to about 4 % faster on straights while they brake and corner at the old scale: the expected-behaviour bound is mildly optimistic at the braking onset. Judged by the contact and rear-end rows.
3. `v_free` is higher, so `A_str`, held-up and `opp_bound` trigger more readily: attack selection only, no bound.
4. Save / Push (pace bias) now acts off the straights only; fuel burn on straights rises: check the fuel and stint rows.
5. Leaving a power-limited station the target steps down by 7-13 %: a lift (brake 0.11-0.33 at the kinks s 2370-2400 and 3975-4020), no oscillation in the traces. Re-check on another track.

## 13. F1 acceptance run 1 (2026-11-25, `target/pb2-accept-f1`, `PB2_FLATOUT=1`): FAIL (F1 failure 1; default stays off)

- Pool 36 rows: 34 pass. **Fail: criterion 4 (blue flag) 5 of 12 strategy races (limit 3.75; a2d 2) and its row of `races failing 4` (strategy 5, control 0; a2d 2 and 2).** Over all 24 races the count is 5 against 4 in a2d: not clearly worse, but the preregistered row fails.
- **Fail: fixture F-U** (undercut gain 5.72 s, band 1.5-5.0). **Not F1:** it gives the same 5.72 s without F1, and 4.20 s with the corner mistakes off (one-line check, reverted). It broke when the mistakes went on by default (07bc789); it was not run since. The band was set for a world without mistakes.
- Everything else passes: workspace 788/0, 6B fixtures 7, procedure 9, C8, REG; incident rows 8 at-fault contacts in 24 races, 2 stopped cars, 0 retirements.
- Clear-air pace p10-p90 2.13 % (strategy) and 1.92 % (control). Passes per 100 car-laps 0.43 and 0.16 (a2d 0.37 and 0.25).

**Evidence for criterion 4** (races 10 and 12 re-run with a trace): an out-lap car at the pit exit give-way (offset about -2.5 m, lifting to 53-58 m/s) lets a faster car past, and moves back toward the line from s 850 while that car is alongside (bumper overlap -0.6 to -2.8 m, lateral distance 3.9 to 1.9 m in 1 s). Contact at s 879-892. 4 of the 5 failing races' contacts that can be placed there: races 10 (891), 11 (884, 889), 12 (879, 887); race 11 has also a side contact at 939-981. Race 3 (s 3262) and race 8 (s 2404, 2662) are elsewhere.
- Known weakness, not new: `docs/phase-6b-pit-procedure.md` (T4: the call ends at s 820, the offset ends; the give-way had already let go). a2d has contacts at s 856, 861, 935, 951 too. F1 raises the speed difference on this straight (closing +7 to +9 m/s here).

**Next (F1b, before F1 is judged again):** the return to the line after the pit exit must wait while a car is alongside or closing within the return (the checked return that engagement and the blue flag already use: gate T), instead of following the end of the call. Design contract first (6B pit, frozen `sim-driver`); then the 26 races again.
