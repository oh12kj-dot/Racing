# Overtaking: the design (Opus, 2026-11-25)

Request: "追い抜きをきちんと設計してください". This replaces the plan of `overtaking-v3-step8.md` §4.
Steps 1-7 stay as evidence. No behaviour is changed by this document; every experiment in it is reverted.

## 1. What real racing does (sources)

**The rule (read 2026-11-25 from the published texts).**
- FIA F1 Driving Standards Guidelines v4.1 (2025-02-20): an overtaking car on the **inside** is to be
  given room if its front axle is at least alongside the other car's mirror *prior to and at the apex*,
  it is driven in a controlled manner ("not dived in"), and it makes the corner within track limits. On
  the **outside**: front axle ahead of the other's front axle at the apex. The other driver must then
  avoid a collision and not force it off.
- Code of Driving Conduct guidelines adapted from the FIA's (MotorSport NZ 2025.2, all circuit
  categories): the same inside rule at the apex; outside: front axle at least alongside the front axle;
  the inside car leaves "a fair and acceptable width" at the exit.
- FIA ISC App. L ch. IV art. 2 (quoted there; GT World Challenge 2026 art. 26.4 has the same text): one
  change of direction to defend; moving back to the line leaves a car width at the edge; no crowding off
  the track. FIA guideline H: no change of direction after the braking has begun, except to follow the
  racing line. NZ D.3: no late move in reaction to the attack.
- **So the corner belongs to the car whose front axle is at the mirror from where the lines cross to the apex, not at
  the turn-in alone.** Today's code asks for the mirror at the turn-in (attacker: abort TI; defender: room only with
  the nose already at the mirror).

**The numbers** (IMSA GT time cards, `overtaking-v3-step7.md`): 3.12 passes per 100 car-laps (2.10-5.15
by race); 8.4 % of laps with a gap under 0.5 s become a pass; the gap at the start of the sector of the
pass is 0.24 s (median); the passed car loses 0.78 s in that sector (0.55-1.29), the passing car 0.08 s.
Incidents: stage C (`overtaking-v3-step5.md`).

## 2. What stops it here, by measurement

| | defect | evidence |
|---|---|---|
| P1 | the tyre loses its lateral force under power (`overtaking-v3-step8.md` D1) | every car weaves; pulling out costs 2-4 m |
| P2 | **the car does not follow its own line:** alone and without mistakes it is outside the line by up to 6.4 m (first corner), 4.0 m (T3), 3.3 m (T2), 2.7 m (hairpin), at every pace; with the corrected tyre 3.5 / 3.0 / 2.1 / 1.3 m | `line_deviation` |
| P3 | **the reference line is slow:** the minimum-curvature line. A line found by coordinate descent on the profile time is 2.5 s faster in the profile, and 2.3 s faster when the car drives it (86.82 to 84.55 s, corrected tyre) | `docs/evidence/overtaking-v3/line-time-experiment.diff` |
| D2 | the attack asks for closing speed on the straight, a guaranteed retreat, and the mirror at the turn-in | 84 attacks, 191 ticks alongside |
| D3 | the passed car never gives the corner up and never defends | it turns in on the attacker |

P2 and P3 decide whether an off-line car wins or loses: with them, 3 m inside is *faster* than the line
(0.12 s at the hairpin) and nobody can be held beside anybody (the side clearance is 0.6 m).

**P2, cause not established.** A 9 % lower planned corner speed (corrected tyre) does not lower
the deviation in the first corner (3.5 to 3.9 m) and lowers it partly in T3 (2.9 to 2.1 m); the corrected tyre alone
lowers it from 6.3 to 3.5 m and from 4.0 to 2.9 m (both measured with the flat-out switch on). So speed and tyre contribute and neither is all of it. Known: the profile's cornering capacity is 7 %
(3.4 % in speed) above what the car holds at 15.6 m/s (T-LINE-29: 0.934; one speed, one test); grip usage is
90-99 % on the way in, braking and turning together; the tracker has no integral part by design; below 45 m/s
the older law acts on the state delayed by the reaction time. Next check: S0.

**What the foundation gives (two cars, both blind to each other, corrected tyre + the faster line).** Hairpin,
follower 0.10-0.29 s behind at the zone, 3 m inside, braking as normal: its front axle is between 0.9 m behind and
4.6 m ahead of the mirror at the apex; when the lead gives the corner up (scripted, 2.5 m outside), the lead
loses 0.67-0.90 s and the follower -0.17 s. T2 from 0.17 s: 10 % later braking is needed (+0.3 to +0.8 m).
On the line alone, 5 % later braking now *costs* 0.18 s (T2) and 0.08 s (hairpin); on the present line it gains.
- The lead's loss is of the real order (0.78 s); the follower's is too small (real +0.08 s), and alone, 3 m
  inside is still 0.22 s faster at the hairpin: P2 and the coarse experiment line (40 m knots) are possible causes.
- Limits: one driver model, scripted moves, no safety layer, and contacts where the lead holds its line. The late
  braking here is the test hook (`skill = f`, uncapped); production caps it at the deliverable. It is **not** evidence
  for the production factor `1 + 0.05 risk`, which must be measured by itself (P-row below).

**The foundation alone does not bring passes** (4 races of 26 min, corrected tyre, faster line, flat out on
straights; logs not kept): 0 passes with attacks off; 25 with the present attack logic, all 25 on a car more than
3 s slow (incidents), 22 of them in two of the four races. Both halves are needed: S (section 3) and G (section 4).

## 3. Part S: the car and the line (frozen crates, Opus gates)

Each step has its own switch and its own cheap rows (minutes), so an effect can be attributed; the 26-race run
is done once, at S6.

- **S0 diagnosis of P2, after S1 is in the tree** (no behaviour change). At the first corner and T3:
  (a) steady circle: the car's real limit against the envelope's, 15-60 m/s; (b) the lap with the profile
  generated at the measured limit; (c) the tracker's steady lateral error at 80 % of the limit; (d) the same with
  the state delay of the older law removed (test hook). Each names a cause or drops it. The fix contract follows.
- **S1 tyre:** the similarity combined slip (`tyre-combined-slip-experiment.diff`).
- **S2 tracking:** the fix S0 names. Row: alone, every pace, |deviation| at most 0.3 m over a lap. Derived: two
  cars side by side share the 0.6 m side clearance. Whether it is reachable is not known before S0; if not, the review
  decides and the clearance changes with it.
- **S3 line:** a baked time-optimal line per track **and per spec**, with the hash of track, spec and tyre in the
  file. The data is passed explicitly (native, WASM, FFI the same); a hash mismatch is an error, not a fallback.
  Tool: offline coordinate descent on the profile time (30 s), then a polish on the driven lap. The grid straight keeps
  its present line (grid slots are placed on it; a moved line left slot 3 without width).
  Row (the definition of a racing line): no constant offset of 2, 3 or 4 m held through any heavy zone, at
  the same driving, is faster than the line by more than one tick (1/60 s), 300 m after the apex.
- **S4 flat out on straights and the pit-exit return** (F1 and F1b, `overtaking-v3-step7.md` §6, §13).
- **S5 recalibration to the sources already used:** tyre wear and temperature bands (6A), the size of the
  corner mistakes (real 8 m excursions, slow-lap bands), pace spread 1.01-2.75 %, consistency 0.20 s. Then the line is
  baked again and the S2 and S3 rows run again.
- **S6** the 26 races, all existing rows; then one Opus audit of S1-S5; then defaults on.

## 4. Part G: the fight (second version, after the independent review)

One idea: **both drivers predict who is where at the place where the two lines cross and at the apex, by the same
rule, from what each sees.** The attacker goes if it will own the corner; the defender gives it up if the attacker will. A wrong
prediction (perception noise, reaction time, a lead that brakes differently) is the cause of a lunge or a contact. No
new randomness.

**4.1 The rule.** `M` = how far the attacker's front axle is past the other's mirror. `s_x` = where the lead's normal
line and the attacker's inside line come closer than the bodies and clearance (existing `conflict_station`, between the turn-in and
the apex); `s_a` = apex. The inside car **owns the corner if `M >= 0` at `s_x` and at `s_a`** ("prior to and at the
apex"). Outside passes are not attempted; a car that is outside keeps its room to the exit if its front axle is level at `s_a`.
The inside car leaves a car width at the exit while any overlap remains.

**4.2 The prediction (both drivers use the one function).** `M_hat(plan)` at `s_x` and `s_a`: 0.1 s steps until the first car
reaches the apex, at most 10 s; not reached: no prediction, no decision (`predictive.rs` has 6 s; this is a longer, separate scan).
- Ego: its own path (offset, its lateral cap), its pace scale and corner margin, its own braking plan. `plan = Normal` (skill
  factor only) or `Dive` (production late-braking, capped).
- The other: from its perceived state; before its braking it is expected at `k_c` of the planned decel (0.8-1.0 is the range the
  planner allows; starts at the middle, 0.9, and is learned from the zones this driver has watched; not the observer's own risk,
  because that biases the attacker's dive: 0.8 against 1.0 is about 6 m); after the onset, its measured decel.
- Not predicted: an anomalous opponent (hard braking, below 0.85 of its pace, spin, off track). Large mistakes stay with the
  safety layer; **G2 does not replace a detector of them** and B2's conversion is not promised.
- **P-row, before any behaviour:** `M_hat(Normal)` against the realised `M` in two-car runs and 4 races (telemetry only); `M_hat(Dive)`
  against a scripted dive with the *production* late-braking factor (no behaviour without it realises a dive). Bias at most 0.3 m
  (the smallest margin in `v_x_margin_m`) at the Position, the braking point and the turn-in; `sigma` recorded separately for
  Normal and Dive. If the bias fails, the prediction is fixed first.

**4.3 The attacker (G2).** Kept gates: Pressure, dwell, patience, aggression, tow gap, gate G, gate T, two-wide, an inside side,
heavy zone (`HEAVY_DROP_MPS` = 25 m/s, today's set-up value: T2, T3 and the hairpin on this
track). Removed for the dive: `A_MIN`, R2, felt-wake, TI (the abort at the turn-in) and the lines-met
abort at `s_x` (ownership replaces both).
- **Position:** in the window of today's set-up, 2.5-3.5 s before its own braking point, so the move ends before it (a 3 m move takes 2-2.5 s
  and cannot be called back while it moves). Needs `M_hat(Dive) >= 0`, and that braking *from now with all it has* still puts it
  behind at `s_x` (the point-of-no-return predicate, checked every tick from here). Not the same with normal braking: that
  would refuse exactly the cars that can pass (a dive gains 0.2-0.8 m by the turn-in and 2-6 m by the apex).
- **Go:** at its normal braking point, `M_hat(Dive) >= z(risk) sigma`, `z` = 1 at risk 0 (about 84 % sure) to 0 at risk 1 (about
  even; the plan of stage B, "about half the time"): the braking plan becomes Dive. When `M_hat(Normal)` already meets the threshold
  it goes with Normal braking (no late braking needed). Else it does not go: `v_X` is armed and it brakes as early as that needs, then returns by
  the existing checked return. `M_hat(Dive)` is used throughout, so the decision does not change the quantity it is judged by.
- **Point of no return:** the last tick at which the predicate holds. From Go to there, `M_hat(Dive) < 0` ends the dive safely.
- **After it:** it stays in the corridor of its side. `M_hat(Dive) < 0` there: full braking, hold the side,
  cap at the lead's speed minus `ABORT_DROP_TURN_IN_MPS` while overlapped, then the checked return; never steers out into the lead.
  This is the residual that can become a contact. How often is measured in G2's rows.
- **Safety layers, one by one** (opponent = the latched pair only; every other car is unchanged):

| layer | in the dive |
|---|---|
| in-path, *present* body overlap | kept, always (the code also counts a 0.3 m reach when imminent: the contract fixes which) |
| in-path, *predicted* overlap | waived while `M_hat >= 0`, up to `s_a` (today up to the turn-in); re-armed at give-up |
| `v_P` with `g_req = min(d, gap)` | waived with the predicted in-path only; else it stops a car from closing an existing overlap |
| `v_X` | disarmed while `M_hat >= 0` (as set-up does today); armed when it does not Go and at a give-up before the point of no return |
| anomaly of the opponent | kept: aborts, worst-case bound |
| gate T, side clearance, room, stop bounds against all others | kept |
| pair clearance | kept |

**4.4 The defender (G1).** Replaces the trigger and the bound of the room obligation, behind the mirror-rule switch.
- It decides once, at `s_x` minus the length of its own move (`offset_transition_length`): later it could not be clear. **Only for an
  attacker it perceives clear of its own body on the inside at that tick**; a follower still in its path gets nothing, and one that comes
  later is for the ordinary side clearance only. If `M_hat` (ego's view, attacker expected at `Dive`) is at or above `-z_d sigma`
  (`z_d` = 1 for risk 0, 0 for risk 1: a careful driver gives a nearly-owned corner, a hard one only an owned one) it gives the
  corner: its path moves to clear the attacker's *path* to `s_e`, taken from the attacker's clamped line ahead, not its present
  offset (the present bound is too weak: the lead may stay on its line at 3 m inside). Else it takes its line and only the ordinary side clearance acts.
- A concession is released once the attacker falls behind (it did not Go, or gave up).
- The car on the outside keeps its room to the exit if its front axle is level with the inside car's at `s_a` (4.1); the same bound, for the
  other side. The inside car owes the exit width while any overlap remains.
- The attacker's and the defender's thresholds cannot be in conflict by rule: the attacker stays only with `M_hat >= 0`, the
  defender gives up from `-z_d sigma` up to 0 and above. Contact needs a difference in what they see.
- A decision is kept to the exit, or until the attacker is fully behind. Evidence that was conceded with a scripted 2.5 m is not the row: the
  row uses the rule.

**4.5 The defence (G3).** One move per straight, to the inside, before the attacker's own window opens (so it is not a reaction),
decided on the straight, when the car behind would dive with success: `M_hat(Dive) >= z_s sigma`, `z_s` = lerp(2, 0, defending_skill): **estimate**,
a driver of low skill underrates the threat. The move must be complete before its braking point and not begin after the other has moved. No
other car beside. The return leaves a car width while anything is beside. It costs the slower inside entry (S3 makes that so).

**4.6 The grid.** Random start order (user decision 2026-11-25: no qualifying for now). Today order and pace are
unrelated, but the 24 abilities and their slots come from one fixed seed (`ABILITY_SEED` 0xB2), so **every race has the same order**. Small
change (G4): the session and the acceptance harness shuffle the abilities over the slots by a stream derived from the race seed. It changes
every race digest, so it goes in with the re-baseline at S6. Consequence for the judgement:
fast cars start behind slow ones more often than in a real (qualified) race, so the passes per 100 car-laps are biased upwards against the real
2.10-5.15; the conversion by gap is the cleaner comparison and is reported beside it.

**Not in this design:** outside lines, switchbacks, exit passes, team orders, multi-class, damage.

## 5. How each step is judged

Two-car rows run over 20 seeds per case (seeds fixed beforehand); skills sampled in the demo's range (0.3-0.8).

| step | row | wall |
|---|---|---|
| P | bias at most 0.3 m at the three points, Normal and Dive; `sigma` recorded | 5 min |
| G1 | attacker scripted (including one that moves out too late, one that never moves out, one that does not Go), defender real: room given in every case with realised `M >= +2 sigma` at `s_x` and `s_a`, in none with `M < -(z_d + 2) sigma`, in none of the never-moved-out cases; the band between reported; no contact where room is given; the lead's time lost to 300 m after the apex reported, median compared with the real 0.78 s (a whole sector: not the same span) | 2 min |
| G2 | both real, equal pace: pass share falls with the gap at the zone (0.10-0.50 s in 0.1 s), as the real per-lap shares do (36 / 17 / 8.7 / 4.9 %); contact share at most the real ratio: at-fault contacts 2.19 a race against about 24 passes a race, 0.09 per pass; the attacker's median loss compared with 0.08 s, reported | 5 min |
| G3 | the same against defenders of skill 0.3, 0.5, 0.8: share of passes does not rise with the skill; one change of direction at most; none after the braking onset; no contact caused by the move | 5 min |
| G1-G3 | 4 races of 26 min: contacts, excursions, passes | 7 min |
| all | **26 races:** stage C rows; passes per 100 car-laps in the real per-race range 2.10-5.15; passes on a car more than 3 s slow at most the real share (131 of 358, 37 %); conversion under 0.5 s reported against 8.4 % | 45 min |

The 2.10-5.15 comes from races with another lap length and class mix (`overtaking-v3-plan.md`): a comparison, not proof.
Stop rule of `CLAUDE.md` §4. G-switches stay off by default until the user decides. Failures are reported as failures.

## 6. Order and cost

S1 -> S0 -> S2, S3 -> S4, S5 -> S6, P-row (telemetry, can run beside S4), G1, G2, G3, the final 26 races. Two 26-race runs in all if
nothing fails. This document is the design; each step gets its own contract with frozen rows before code.

**Feasibility first (proposed 2026-11-25).** Before the long Part S: a throwaway two-car prototype on the two experiment diffs (tyre, line): the
prediction `M_hat`, its `sigma`, a plain G1 and G2, judged by the G2 row (pass share against the gap, contacts per pass). If it fails, the design
goes back before Part S is paid for. P2 is not fixed in it, so it can show that the idea fails, or that it is plausible; not that it is done.

**Prototype done (2026-11-25, `overtaking-v3-prototype.md`): not a Go by its rows** (the pass rate is about a third of the real one); the prediction and the contact row
pass. It changes sections 4.2-4.4: the Dive goes up to the car's limit in the zone (T2, T3 1.15 of the deliverable, hairpin 1.03; `1 + 0.05 r` gains nothing);
`s_x` is replaced by the first moment the predicted *paths* meet; the concession is decided until then. New in Part S: **P4**, the normal braking plan leaves
5-15 % of the car unused. **The 0.3 s diagnosis is done (`overtaking-v3-gap.md`): the gaps in races are near the real ones; what decides the pass rate is how far the lead's normal braking is
from the attacker's limit.** The dive is to the limit for every driver (risk decides whether), and the normal braking margin is calibrated in S5 against the passer's net loss (real +0.08 s).

**Mechanism from real data (2026-11-26, `overtaking-v3-mechanism.md`):** passes come after the lead has lost time and the follower has closed to under 0.2 s; the tow is not the mechanism.
The simulator has the approach and lacks the execution and the close end. The normal braking margin is fitted on the real chance by gap.

## 7. Risks and what is not known

- **Arithmetic ceiling (not causal):** the gaps the simulator already produces (step 7 table) times the real pass share by gap give 1.1 (attacks
  off) to 2.0 (attacks on) passes per 100 car-laps; the passes on slow cars, 0.4-0.7 today, come on top: 1.5-2.7 against 2.10-5.15. So the
  lower end is in reach only if the conversion becomes real *and* the cars follow as closely as with attacks on. On the old tyre.

- S0 may find that the frozen vehicle cannot hold the line at the envelope: then the envelope and profile come down.
- The measured 0.3 m tracking row may be unreachable; then the side clearance and the two-wide width change with it.
- The prediction may be too uncertain to decide on (`sigma` large against a 5 m car): then attacks are rare or careless, and the design
  goes back to review.
- More contacts and more retirements are the price of real fights. Stage C is the limit. The user's open question
  (whether side contact and forcing-off count as at-fault) changes the judgement: asked before the 26 races (recommended: yes).

## 8. Review record

Independent Opus review of the first version of sections 2-5 (2026-11-25): **REJECTED**, six blocking findings (the safety layers veto a dive between
turn-in and apex; removing the bail-out is unsafe; the prediction was undefined and biased; the defender's rule contradicted itself; its bound was too weak;
the timing was infeasible) and six important ones. Section 4 is rewritten to answer each; sections 2, 3 and 5 carry the important ones. The recheck of the second version resolved findings 1, 2, 3,
5 and 6 in principle and found two new blocking points (the Position's two conditions nearly excluded each other; the defender conceded to cars that
never moved out) and two row corrections; the reviewer stated that with these inserted as written it is APPROVED WITH NOTES without another review. They are inserted above.
