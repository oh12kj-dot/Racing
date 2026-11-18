# Phase 6C results — ACCEPTED WITH NOTES by the user, before the independent audit (2026-11-13)

Contract: [phase-6c-strategy.md](phase-6c-strategy.md), ADR-0016. Frozen at c69cda1, before any acceptance seed ran. Evidence: `docs/evidence/phase-6c/`. Nothing here is pushed.

**Status (2026-11-13): ACCEPTED WITH NOTES by the user, on the seventh acceptance, before the independent audit.**
- The failing row stays failed. The user accepted it as failing. That row is races failing criterion 4 on the pairs: strategy 3 against control 0, with a limit of control + 2.
- Opus's reading: the all-field strategy races had 417 blue flags against 132 in the controls. The failure rate per flag is the same within the noise. No defect is identified.
- No earlier verdict is changed: acceptances 1-6 stay failed under their own numbers.
- **Independent Opus audit (2026-11-13, one bounded read-only pass): APPROVED WITH NOTES, no blocking finding.**
  - Package: `docs/evidence/phase-6c/audit/`. It covered the Hold fixes (e389ae2, 6492f3b, 5245d06, f587e3d), sections 17 and 17.1 (c05d101, bcc4606), section 18 (e415407) and the runner (37bc9ce, e415407).
  - Invariants and determinism hold.
  - The interim stop can never stop a run that the full pool would pass.
  - The P1 rows parse correctly.
  - The seventh's evidence is sound: all 49 races ran, and P1 did not decide the outcome, because every P1 row reads 0.
  - The notes are Open items 8-14 below. None of them is fixed.

*Earlier status, kept as written:* **Status: not accepted. Goes to the user under the stop rule, with no amendment.** One preregistered row failed. One half-field race collapsed: all 24 cars retired. The independent audit: **REJECTED as acceptance, the strategist's boundaries sound.** Its recommendation, adopted: an amendment to the strategist would be tuning after the freeze that hides a defect elsewhere, and the fix is outside the scope granted.

## Seventh acceptance (2026-11-13): one row failed, criterion 4 on the pairs

Code e415407: section 18 (a lead seen braking is expected to keep braking for 1 s) fixed 6B's 6A R2 hairpin chain, and 6B's set passed 18 of 18. Numbers: section 19, which is section 13 with the user's P1. Seeds `0x6C0A_0061..6C`. Evidence `docs/evidence/phase-6c/run7/`.
- **Failed:** races failing criterion 4, strategy 3 against control 0 (limit control + 2). The failures are grazes of 0.012-0.137 m in lapping encounters, and one multi-car incident in 12 all, with no retirement.
- **Passed, every other row:**
  - the hard criteria;
  - the P1 rows (0 Beached, 0 over 60 s, 0 open);
  - criteria 2, 11 and 12 (0 of 36);
  - 288 stops with no rated event;
  - peaks 2 against 0;
  - contact incidents 16 against 10;
  - rerun digest;
  - perf 0.982 on CPU time;
  - **does it pay, +0.347 (se 0.145)**.
- **Reading (Opus):** strategy all-field races had 417 blue flags against 132 in the controls. Per flag the failure rate is the same within the noise. Across acceptances 2-7 the row stands at 17 against 3. No defect is identified. Whether to accept with this row failing, or to change the row, goes to the user.

**Does it pay across acceptances: +0.38, +0.257, +0.181, +0.201, +0.028, +0.347.**

## After the sixth (2026-11-11, later): the predictor redesigned, one check failed, no seventh run yet

Strategy section 17: one whole-predictor model, M1 + M2 + M3 (the other car follows the racing line, and its deviation extrapolates from its own rate). Checks 1-4 passed: fixtures 5 and 7, the workspace (three digest pins re-frozen, labelled), and the three replays (contact incidents 16 to 1, all first incidents gone). **Check 5 failed:** 6B's T10 fails criterion 4 on one 0.017 m graze. Its cause is the current-overlap term of the Avoidance entry, which section 17 did not touch. It is the next Opus decision. Evidence: `docs/evidence/phase-6c/predictor-m3/`. **Acceptance runs so far: six, all failed.**

## After section 17.1 (2026-11-13): a user decision on the 6B gate

Section 17.1 limits the current-overlap term to cars reached within 0.5 s. Checks 1-4 pass, and T10 passes. 6B's 6A R2 now fails criteria 11, 12 and 4, from a longitudinal chain-braking incident at the hairpin that predates section 17. The whole-design review finds no further patch inside 6C's scope. Whether to accept that row or fix the chain first is the user's decision (strategy section 17, end). No seventh acceptance yet.

## Status after six acceptances (2026-11-11): not accepted

**Six acceptance runs, each frozen before its own unseen seeds, each failed under its own numbers.** Nothing pushed.

**Acceptance 6** (code f587e3d, frozen at 0e477ae, seeds `0x6C0A_0051..5C`; evidence `docs/evidence/phase-6c/run6/`):
- Failed:
  - the zero row: one episode over 60 s (8 all, car 15, 64.7 s);
  - criteria 2, 11, 12 on the pairs: 2 against 0;
  - criterion 4's comparison: 4 against 1;
  - peaks > 8 m: 8 against 1;
  - contact incidents: 22 against 9;
  - does it pay: +0.028 (se 0.222).
- Passed: every other row, including the 288 stops (0 off mark, unserved, unsafe release, pit contact or forced), the backstop, the hard criteria, the rerun digest, perf 0.954, the workspace (856) and all fixtures.
- The fifth's incident type (two held cars side by side past the window) did not recur.

**Cause (design review, Opus, `phase-6c-strategy.md` section 16).** 14 of the 22 strategy incidents are in three races: 4 all, 6 all and 8 all. Their first contacts were replayed (`run6/replay/`). All three are a follower on the racing line that judges a slower car next to the line as clear until 5-15 m before contact. The in-path predictor (`PathCtx::relation`) compares the two at the car's current station, and predicts that car at its current `t`. Where the line moves 3-7 m before the follower reaches the car, the judgement comes too late. The predictor acts in every arm; the strategy arms create more slow cars next to the line.

**The fix tried was refuted and reverted** (section 16): M1 (compare where the ego meets the car) plus M2 (an ego on its line is predicted on it).
- With both, preregistered blue-flag fixture 5 fails: the passer follows a yielder it should pass.
- With M2 alone, fixture 7 fails: a wheel goes beyond the limits.

The open question is the other car's lateral prediction, which must go with M1. No seventh acceptance is frozen.

**Does it pay across acceptances: +0.38, +0.257, +0.181, +0.201, +0.028.**

## Status after five acceptances (2026-11-08): not accepted

**Five acceptance runs in total, each frozen before its own unseen seeds, each failed under its own numbers.** Nothing pushed.

| Acceptance | Seeds | Failed |
|---|---|---|
| 4 (65a9005) | `0x6C0A_0031..3C` | Only does it pay: +0.181 (se 0.143) against +0.2. Every other row passed, the user's rate rows included |
| 5 (5245d06) | `0x6C0A_0041..4C` | Zero row (1 Beached), backstop 1, ended stops 287, criterion 4's comparison 4 vs 1, peaks > 8 m 6 vs 0, contact incidents 14 vs 7. **Does it pay passed: +0.201 (se 0.158)** |

Between 4 and 5, the audit's two defects were fixed: the forward draw now reaches 2 laps, and a cap restarting after its release starts at the car's speed.

**The fifth's failures come from one multi-car incident:** seed `0x6C0A_0043`, all-field (and its even arm), s 2545-2681, tick about 108000-112900. Replayed with the yield state (`run5/replay/`, digest equal):
- **Car 16** is in Hold, `HoldBeyondWindow`, cap about 20 m/s, held at t -7.5 to -8.9, past the limits. Its narrowing is skipped, because car 18 is alongside on the return side, as section 8 of the Hold contract allows. It spins at s 2558.
- **Car 18** is also in Hold with its cap released (`None`), at 43-49 m/s, Avoidance active. It arrives at s 2550 and stops against car 16.
- Cars 22 and 19 follow. Car 19 never gets back: Beached at tick 112867.
- **So the cap-restart fix is not in it. It is two held cars yielding side by side through the corner at s 2550, where the offset doesn't fit.** The narrowing's exception (keep the offset when a car is alongside) leaves the outer car past the limits.
- The forward draw now reaching 2 laps may cluster more stops. Not shown.

**"Does it pay" across acceptances: +0.38, +0.257, +0.181, +0.201.** At the user's rule it passed in 3 and 5 and failed in 2 and 4. The read (Opus, this session): the true edge is small and near +0.2, inside the test's noise (se about 0.15). The strategist is not shown to be faster, and is not shown to be slower.

## Status after three acceptances

**Not accepted.** Each acceptance was frozen before its own unseen seeds, and each failed under its own numbers. Code at the third: 40aa46e, numbers cd92b35. Nothing is pushed.

| Acceptance | Seeds | What failed | Fixed since |
|---|---|---|---|
| 1 (c69cda1) | `0x6C0A_0001..0C` | Contact runs; race 7 odd collapsed, all 24 retired | Hold cap bound (e389ae2), `first_window_lap` (c733a22) |
| 2 (8361807) | `0x6C0A_0011..1C` | Criterion 2 once; criterion 4's comparison 3 vs 0; does it pay +0.382, se 0.256 | No push below 75 C (69e707b), the Hold's offset narrows past its window (6492f3b), last-chance plan (40aa46e) |
| 3 (cd92b35) | `0x6C0A_0021..2C` | Criterion 11 in race 10 all; criterion 12 in 6 even; criterion 2 in 12 odd; pit-merge contact races 5 of 36 (limit 3); contact runs 33 vs 9 (limit 18.5) | Nothing yet |

**Third acceptance, what passed.** Workspace 852 passed, 0 failed. F-P, F-U, F-H, 6B's fixtures. T1 digest unchanged; R2 hashes equal to 6B's run 5. Rerun digest equal. Perf 1.053. 288 stops with no rated row. No car at the backstop. No collapse in any of 49 races.

**Rows decided by the user, both labelled as relaxations:**
- Criterion 4 as a rate: 3 of 36 strategy-arm races; 0 vs 0 on the pairs.
- Does it pay, "small edge, not shown": +0.257 places, se 0.156. **This does not show the strategist is faster.**

**Behaviour.** Stops on the first two stop laps 58 %; undercuts worked 25.5 % of 106; Push 22.8 %; mean rank change 1.24 (control 1.46). 1b episodes 35 vs 55.

**What the third failures look like (evidence, not yet a design decision).**
- **Contact runs:** 24 of the 33 lines are one multi-car incident in race 10 all at s 1476-1531, tick 117731-118230: cars 16, 20, 21, 23, two of them in `Recovering` side by side. That race also fails criterion 11 (9 episodes). Without it, 9 vs 9.
- **Pit-merge contacts are no longer specific to strategy:** 5 of 36 strategy-arm races, and 2 of 12 controls (05 none, 06 none).
- **The rest:** 1 race each over criterion 12 (2 peaks > 8 m) and criterion 2 (6 rear-end ticks).
- **Reading, to be checked by the design review:** after the three fixes the failures are incidents at rates near the control's, judged by per-race zero gates over 36 races. That would not be one defect.

**Design review after the third failure (Opus, read-only).** No strategist defect left.
- **Contacts:** every per-race failure since the fixes involves a car within 50 s of its release, at s 330-1530. A control car is the out-lap car, or the other party, in 2 of the 4.
- **Failing races (2, 11 or 12), acceptances 2 and 3:** strategy arms 4 of 72 (5.6 %), control 0 of 24. All 4 landing on strategy by chance has p about 0.31.
- **Criterion 11:** 7 of race 10 all's 9 episodes are pit-entry wide runs, 6B's known residual. 4 controls sit at exactly 6.
- **Power:** at a true rate of 3-5 %, a 36-race set passes every per-race zero gate only 16-33 % of the time.
- **Contact runs:** the row counts the detector's lines, not incidents: 24 of 33 are one incident.

**Discriminating replay (`run3/replay/perception.txt`, digests equal to the runs).** Races 10 all (cars 16, 21), 6 even (18, 21), 12 odd (5, 12).
- **Each car has the other in its perceived traffic at every sampled tick before the contact** (23 cars in view).
- **So it is not a wiring defect:** these are racing incidents at a rate, after the out-lap car rejoins.
- Acceptance 2's race 4 could not be replayed: the code changed since.

**Goes to the user: a change of criteria, a relaxation chosen after seeing results** (the review's proposal):
1. Criteria 2, 11, 12 as a rate: strategy all-field races failing <= control + 1 on 12 pairs, and <= 4 of 36 strategy-arm races. Every verdict still reported. Retirements, Beached, any episode over 60 s or open at the finish, and criterion 1 stay zero.
2. Pit-entry episodes (s 3660-3830 during a stop, each <= 6 s, no peak > 8 m) get their own row, and criterion 11's <= 6 counts the rest.
3. Contact runs counted as incidents, lines within 10 s and 100 m merged: strategy <= control x 1.5 + 3.
4. Pit-merge contact races: strategy share <= control share + 10 points.
5. The out-lap rejoin goes into 6B's Open.

Under these, acceptances 2 and 3 would pass. **They stay failed under their own numbers.** A fourth acceptance on unseen seeds `0x6C0A_0031..3C` would be frozen before running.

## First acceptance (as recorded then)

### Failures

| What | Result | Limit |
|---|---|---|
| **Contact runs after tick 1000 (10.4)** | Strategy 14, control 5 as run. **12 and 4 with duplicate log lines removed** | 12.5 as run, 11 corrected: **fails either way** |
| **Race 7 odd, hard criteria 7 and 5** (and 4, 11, 12) | All 24 cars retired by the stall rule | 10.3 says per race. **The pool as run only read the all-strategy arm: the row was added after the run** |

**The contact row.** Five of the 12 are one pair, cars 18 and 21 in seed 7, at s 3253-3279, depth at most 0.078 m, no incident. Without them it is 7. That explains the row. It doesn't excuse it.

**Race 7 odd.** Car 15 (strategy) starts a blue-flag move with no flag window at tick 106770, and from about tick 110000 runs at 13-16 m/s, in `FreeAir`, with nothing ahead of it, for at least 25000 ticks (traced). Cars behind it can't pass and form a convoy (mode `Avoiding`, cars 1 and 18 traced), flags spread, and at about tick 134000 the field gridlocks near s 1000 and stalls out.

- **Cause: inferred, not proven.** The audit reads the speeds as `yielding.rs`'s Hold cap (lines 1428, 1451, 1458): no time bound, and any follower sustains it. The trace shows a car slow in `FreeAir`, consistent with that. The yield state itself has no reader, so it wasn't seen.
- **Whose defect.** The mechanism is in blue-flag yielding, which 6C did not touch. **But "not a strategy defect" overstates it.** The strategist raises the exposure: on the same seeds 329 flags with strategy against 183 in control; window-less Outward starts below 35 m/s in 10 of 29 strategy-arm races against 1 of 29 in races taken as control. No control race has collapsed. It is reachable there by code reading, and wasn't observed.

## What passed

| Check | Result |
|---|---|
| Workspace | 846 passed, 0 failed |
| 6B's fixtures; F-P; F-U | All pass. Push -0.35 s/lap and wear +3.9 %; Save +0.35 s/lap and wear -5.0 %. Open-road undercut gains 2.80 s over 3 laps |
| Off path | T1 digest `0x98adbba4c873d670`, equal to e631065. R2 hashes byte-identical to 6B's run 5; first differ from pits-off after the first call |
| Rerun digest; perf | Equal; ratio 1.042 |
| 12 strategy races, hard criteria 1, 2, 3, 5, 6, 7, 13, 14 | All pass |
| 288 strategy stops | ServedOffMark, Unserved, UnsafeRelease, pit contact, forced: all 0 |
| Largest time from call to zone | 21.3 s (limit 120): the 180 s margin is large |
| Races failing 4, 11 or 12 | Strategy 2, control 1 |
| 1b episodes | Strategy 42, control 48. **Vacuous as run, a parser bug (0 and 0), corrected afterwards** |
| Peaks > 8 m | Strategy 2, control 1 |

**Behaviour, bands estimated from exploration, not from real rates.**

| Row | Result | Band |
|---|---|---|
| First two stop laps | 69.9 % | 40-90 % |
| Largest share on one lap | 66.7 % | <= 70 %. **Thin, see Open 2** |
| Undercuts tried, worked | 93, 16.1 % | >= 30, 5-60 % |
| Mean |rank change| | 1.26 (control 1.33) | 0.5-4.0 |
| Push, Normal, Save | 33.2, 63.2, 3.6 % | <= 45, >= 40, >= 1 |
| **Does it pay** | **+0.292 places, n 144, sd 2.89; +0.417 without seed 7. Per seed: +1.25, +0.17, -0.25, -0.33, 0, +0.92** | +0.2 to +3.0 |

**"Does it pay" passes its band but is unproven.** The standard error is at least 0.24, and cars in a race aren't independent. The strategist isn't shown to beat random stop laps.

## Relaxed or changed, labelled

1. **Criteria 4, 11, 12 are a comparison with the control, not per-race gates**, decided before the runs (section 10.2). Its basis was 3 of 8 controls failing; on the acceptance seeds it was 1 of 12, so the relaxation was broader than the runs needed. Each race's verdict stays in `races.txt`.
2. **Changed after the runs, all stricter or neutral, none flips a verdict:** the episodes parser, duplicate contact lines, the half-field row.
3. **The first strategist failed in exploration** and was retuned there (section 10.1): nothing tuned after the freeze.
4. **The evidence about the 6B acceptance:** 3 of 8 exploration controls and 1 of 12 acceptance controls fail criteria 4, 11 or 12 on 6B's code, against 0 of 17 in 6B's run 5. **6B's clean result is better than the rate.** Pooled here: 4 of 20.

## Limits of the result

- **Only stops change the order:** mean |rank change| from 2220 s to the finish is 0.00-0.08. Overtaking v2 is out of scope, so a car on warm tyres can't pass one on cold tyres on the out-lap, and the undercut is sharper than in real racing: below its threshold the attacker stays about 1 s behind, above it about 4 s ahead.
- **No sourced rate** for stop-lap distribution or undercut success. Only the window (25-35 min) and one team principal's statement. The bands test resemblance to exploration, not realism.
- **The app was not run:** pits and strategy live in test wiring.

## Audit (independent Opus, read-only; no races run by it)

**Sound, by its reading:** nothing but public timing and own readings reaches `strategy.rs`; the off path is untouched; `model.pace` has one reader; no threshold changed in the diff; the relaxation is honest and labelled, but broad.

## Open, labelled

1. **Blocking for 6C: the unbounded Hold cap in `yielding.rs`** (frozen), above. Its fix changes blue-flag behaviour everywhere, may move T1 and 6B's baselines, and needs its own contract and the user's scope.
2. **`first_window_lap` is off by one** (`strategy.rs`): the grid crossing counts as a lap, so plans for laps 16 and 17 merge (0.42, not 0.22). This is why one lap's share is thin. Not fixed: it would be tuning after the freeze.
3. **The false-truth test is only a repeatability test** (contract 7.3). The types enforce the boundary.
4. **A car straying onto the lane surface can fire a false Cover.** Not observed.
5. **A strategy car can reach the backstop:** car 1 in race 7 odd got no box decision and was called at about 2084 s. It stayed out, and so became the car behind car 15.
6. **The retirement tick of the collapse isn't logged.**
7. **Criterion 4 against the control, per blue flag (a proposal, not applied).** In future acceptances, this row would compare races failing criterion 4, or attributable contacts, per blue flag (per passing encounter) against the control, instead of raw counts. The reason: the strategist's field has about 3x the flags (417 against 132 in the seventh). This is a change of criteria, so it goes to the user before any use.
8. **Audit N1: the current-overlap window.** Since section 17.1 (`interaction.rs:369-371`, also the Avoidance hold in `decision.rs:310-312`), a car in path 0.5-2 s ahead that is moving out laterally is judged on the prediction alone. If it reverses, about 0.5 s minus τ is left. This was the contract's choice. Run7 contact depths are at most 0.137 m.
9. **Audit N2: M3's line slope** is local at the car's station (`interaction.rs:212-215`). A bend of the line before the meeting station is not covered. It is no worse than before.
10. **Audit N3: section 18 uses the total observed deceleration**, not the deceleration net of the profile's (`predictive.rs:305, 501`), and floors at 0. Behind any lead braking for a corner, the expected bound is therefore lower, which costs following distance and passing under braking. 6B's 18 runs and criterion 3 pass.
11. **Audit N4: the Hold cap is not strictly bounded in time** (`yielding.rs:1127-1139`). The 30 s release needs `geometry_ok`, or else `Limited` continues. `hold_since` resets only at episode start, so a second Hold in one episode is released at once. The release also overrides the `Overlap` cap past 30 s. *Update 2026-11-18:* each Hold now has its own bound; the other two parts are kept by decision (`phase-6b-pit-procedure.md` section 17.4).
12. **Audit N5: a narrowing smaller than 0.25 m is skipped** (`yielding.rs:1112`, step 0.25 m against clearance 0.2 m), so a wheel can be up to 0.05 m past the limit. With a car alongside on the return side, the offset is kept past the limits by design (section 8).
13. **Audit N6: race 12 all of the seventh**, one of the 3 criterion-4 failures. It has 2514 wheel-out-of-limits monitor events in the blue-flag window, and contacts of cars 19, 21, 22 and 10 at s 22-198 (deepest 0.137 m, car 19 up to 1.3 m beyond the limits, no retirement). Its cause is not attributed; N4 or N5 may be involved. The "exposure" reading covers the count, not this race's mechanism.
*Update 2026-11-13:* N5 fixed (ff9e4cb), N7 and N8 fixed (743f25a), Open 6 (stall retirement tick) logged. **Eighth acceptance (plan B + B1/B2/B4): ACCEPTED WITH NOTES by the user**, with 6B R2 and T12 criterion 4 failing and accepted (N1/N2 family; strategy section 20). N1/N2 are to be fixed with overtaking v2.
14. **Audit N7, N8 (tooling):** `tools/accept-6c.sh:48` `REPLAY_FROM` still copies into `target/pb2-accept-6c6` (launcher test only). `lead_trajectory` is dead outside tests (a warning).
