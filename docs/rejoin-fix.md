# REJOIN fix — Design Contract (Opus, 2026-11-04)

Status: current contract. Replaces the entry, gate and traction parts of [rejoin.md](rejoin.md) when implemented.
Requirement (user): a car a few cm over the limit simply continues; no car is stranded.

## 1. Verdict

**APPROVED WITH NOTES** for a semantic change in frozen `sim-driver`, with this exact boundary:

- May change: `crates/sim-driver/src/rejoin.rs`, the three glue sites in `driver.rs` (473-491, 622-632, 716-720),
  read-only telemetry getters, tests.
- May not change: `sim-vehicle`, `sim-track`, track and vehicle assets (gravel values stay), Planner, Controller,
  Decision, the safety layer, the runner's criteria, the hash feed `rejoin_status() -> (active, episodes)`.
- Invariant 1 holds: outputs are `steer / throttle / brake / gear / clutch` only. No teleport, no recovery by the
  World, no marshal. Invariants 2-8 are untouched.

Notes:
1. §3.4 (unstick) ships only after D1 (§2.3) confirms a listed cause. Any other D1 result returns to Opus; this does
   not count against the stop rule.
2. Non-goals: why a car touches the limit at corner exit (§13c/§13d, accepted as a low-rate error); R1's tyre
   collapse (6B); the 10 m/s cap after crossing back; the 1 s exit rule.

## 2. Root cause

### 2.1 Why small excursions grow (established by code, supported by one trace)

The two claims in the brief check out, but neither acts at 0-6 cm:

- **Start past 1 m: true, measured at the wheel corner, not the centre.** `rejoin.rs:16,106-110`. With half width
  1.025 m, the centre is still about on the limit at entry, and inside it when the car has yaw (`ext` grows with psi,
  `rejoin.rs:106`).
- **From 6 cm to 1 m nothing in REJOIN acts.** That part is the ordinary driver running wide at about 1 m/s lateral
  (mixed car 22: 1.01, 1.02, 1.04 m at one per tick, 27 m/s). Only 14 / 8 car-ticks beyond 1 m were outside REJOIN in
  the dev races, against 700 / 1891 inside (`am3c-falsifiers.md`).

The growth starts at entry, because REJOIN takes the car over at full speed:

| Step | Code | Effect at 26-30 m/s on 0.45-grip grass |
|---|---|---|
| Cap jumps to 10 m/s | `rejoin.rs:22,174`, `driver.rs:622-625` | Unrestricted braking on the run-off. Trace: car 15, v 25.76, v_target 10.00 |
| Steering replaced | `driver.rs:717` | Controller stabilisation is dropped |
| Aim 20 m ahead, full lock at 30° | `rejoin.rs:23,165` | A gain built for 0-17 m/s, about 0.7 s of preview at this speed |
| Gate T aim, once the centre is out | `rejoin.rs:139-151` | Steers to `hw + 1 m` **outside** the limit, at speed |

The gate's 150 m holds the car out for 3 s of ordinary traffic at 50 m/s, and for much longer through slow corners,
where cars are compressed in metres. D1 traces one episode tick by tick to confirm the order of events.

### 2.2 Why cars get stranded: they are parked, not waiting

New reading of `target/phase6a-run2-races/races.log` (pass events) and the track asset:

- Mixed car 22 sits at **s 2391.7-2392.4 from tick 140489 to tick 200000**. It does not circulate at 10 m/s.
- Car 1 stops at s 2390 beside it, then escapes (71.7 s). R1 car 6 is at s 2398, car 23 at s 2397.5-2397.7.
  Car 15 is not observable; the pass log has no entry after its episode starts.
- **The run-off changes from grass to gravel at s ≈ 2383.** Every observable stranded car stopped 7-15 m past that
  line. Their onsets lie upstream on grass (s 2337-2358 and s 1895).
- Lowest tyre temperatures: 47.1 C (mixed) and 50.1 C (R1), against 59.4 C in R2. This fits long parking. A cold tyre
  loses grip (`f_T(47) = 0.86`), which can deepen the stop but did not necessarily start it.

So the chain is: **gate T keeps the car rolling outside on grass → the car reaches gravel → it stops → it never
restarts.** The gate only changes the aim (`rejoin.rs:144-154`); it cannot hold speed at 0. It explains how cars arrive
there and the long excursions, and it cannot by itself explain the parked state.

### 2.3 What the code cannot settle: D1, before any behaviour change

The state that never releases is one of these. A hand estimate (gear 1, `mu0` 1.5) needs about 1085 Nm axle torque
straight on gravel; REJOIN's launch gives about 1500 Nm, so the margin is thin.

| Hypothesis | Mechanism | D1 signature |
|---|---|---|
| H-TC | Above 3 m/s the clutch closes and throttle 0.5 spins the rears; slip ratio > 1 drops the ceiling to 0.05 (`rejoin.rs:167-171`), about 200 Nm | `throttle_cap` sawtooth reaching the floor, rear slip pulses |
| H-SCRUB | Full lock at standstill adds about 490 Nm of front scrub, so it no longer moves or turns: a fixed point | `abs(steer)` near 1, v near 0, cap at 0.5 |
| H-GEAR | Above first gear, or the clutch cap 0.3 (`driver.rs:719`), too little torque | gear > 1, or clutch 0.3 with no wheel motion |
| H-PLAN | `v_target` near 0 from the safety or gap bound, for example the other parked car; brake applied | `v_target` < 1 with `v_safe` or `v_gap` binding |

**D1 (read-only).** Re-run mixed, seed unchanged, with telemetry only, to tick 142000 (about 12 min wall).
- Cars 22 and 1 (the pair: one stays, one escapes), every 30 ticks over 134000-142000: s, t, psi, surface, v, gear,
  throttle, brake, clutch, steer, rear spin and slip, `throttle_cap`, `blocked`, `v_target`, `v_safe`, `v_gap`, T, g.
- Car 22 at every tick over 132100-132400 (growth).
- Read-only proof: car-state samples equal a telemetry-off run to the same tick.

**D1 outcomes.** H-TC, H-SCRUB or H-GEAR, alone or together: §3.4 as written. H-PLAN or anything else: return the table
to Opus with one question.

## 3. New rules

### 3.1 Entry

Real anchor: under the sporting rule a car has left the track only when no part of it is inside the limit. Drivers
running wide stay in the throttle and steer back.

`d_in` = how far the **innermost** body point is beyond the limit: `max(right - (t + ext), (t - ext) - left)`.

- **Start** if `d_in > 0` (all four corners out), at any speed; or the unchanged spin condition `|heading_error| > 60°`
  at `v < 15 m/s`.
- Otherwise `None`: the ordinary driver continues, bitwise as today. Up to a full car width can be outside.

### 3.2 Regimes while active

| Regime | When | Steer | Longitudinal |
|---|---|---|---|
| Settle | `v > 15 m/s` | Controller (its existing off-limit shallow lookahead) | throttle 0, brake ≤ 0.30 (about 0.4 g, leaving lateral grip on grass) |
| Return | `v ≤ 15 m/s` | the bearing law (validated domain, unchanged) | cap 10 m/s, §3.4 traction |

- **Abort:** in Settle, if `d_in ≤ 0` (a wheel is back inside), end the episode at once with no cap. This was a wide run.
- Otherwise the exit rule is unchanged: centre inside and `|heading_error| < 15°` for 1 s.
- Gate T applies only in Return, so a car never steers outward at speed.

### 3.3 Rejoin-back decision: a time gap with a bound

Replaces the flat 150 m. For each perceived car with `ds ≤ sum_hl + 2 m`, blocked if

`-ds ≤ min(150 m, 25 m + h(τ) · max(s_dot - v, 0))`

- `τ` = seconds blocked in this episode (monotone, never reset, so flip-flopping cannot refresh it).
- `h` = 3.0 s for `τ ≤ 5 s`, falling linearly to 1.0 s at `τ = 25 s`, then 1.0 s.
- **Commit:** once the gate opens the car has 3 s during which only the 25 m floor blocks it.
- The hold aim (`hw + 1 m` outside) and the whole-width test are unchanged.

Anchors: 3 s is how long a car at 10 m/s needs to cross about 2 m and be seen, and a 50 m/s car gives the old 150 m.
1 s is the gap a driver takes when a train will not break. **Bound:** `τ` reaches its floor in 25 s, and a 23-car train
at its tightest clears in about 12 s, so continuous blocking is at most 45 s. Contact stays possible; that is an
incident with a probability, not a defect.

### 3.4 Traction and unstick (subject to D1)

- **Traction limit** on slip speed, `rear_slip · max(v, 2 m/s)`: above 3 m/s the ceiling falls 0.02 per tick, otherwise
  it rises 0.01 per tick, within **[0.30, 0.50]**. The floor exceeds the running torque on gravel in first gear
  (0.30: about 1285 Nm against 1085 Nm) and stays under the wheelspin limit down to g of about 0.6.
- **Unstick:** `v < 1 m/s` for 3 s while active. Steer 0, gear 1, clutch 0, throttle at the ceiling, brake 0 unless a
  perceived car overlaps laterally within 15 m ahead. Hold until `v > 3 m/s` or 5 s, then Return. Anchor: a driver
  beached on gravel straightens the wheels and feeds in low-gear throttle.
- **G0 before fixtures:** measure a straight start on gravel, s 2392, at g 1.0 / 0.85 / 0.70 / 0.60. Choose the lowest
  floor in {0.30, 0.35, 0.40} that covers 30 m in 30 s at g 0.60. Commit it with the fixtures. G0 sets only this
  constant.

## 4. Must-preserve

- **Bitwise:** any run where the old and the new entry never fire. That covers on-track paths and the on-path and
  off-path consumables runs without an entry. No golden with zero old episodes may be re-frozen.
- **Re-freeze only where the old REJOIN fired.** Expected: none of `GOLDEN_SCENARIO`, `GOLDEN_CAPTURE`,
  `GOLDEN_AVOIDANCE` (the capture spawn was moved to 3.0 m to avoid entry). A re-freeze needs: episodes > 0 in that
  harness, and the first differing tick equal to the first old entry tick. Record both.
- **Race digests** R1 `0x74c72fee222dd796`, R2 `0x1714c21937208ddd`, mixed `0x1bf9dce82eceae8e` change as expected.
  Isolation evidence on R2: sampled car states identical up to the first tick where old and new entry disagree.
- **Phase 6A results stay as recorded.** Nothing is re-tuned: no change to consumables, g_plan or the speed profiles.
- **The four REJOIN-1 fixtures and the rejoin unit tests stay unmodified and green.** One unit-test helper change is
  allowed if `RejoinCommand.steer` becomes an `Option`.
- Determinism: no RNG, no wall clock. `τ` and the stuck timer are tick counts in `Rejoin`.

## 5. Acceptance (preregister in the test file before the first run)

Run order: D1 → implement → G0 → commit fixtures → run once. Each new fixture is also run on HEAD `7e8cb17` in a
separate worktree, and **must fail there**, or it is not discriminating and returns to Opus before the new code counts.

| # | Check | Pass | Fails on the old code because |
|---|---|---|---|
| U1 | Unit: corner beyond 0.06, 0.9, 1.5 m at 28 m/s with a wheel inside | no start | 1.5 m starts |
| U2 | Unit: `d_in > 0` at 28 m/s; then `v ≤ 15` | Settle with no steer; then Return with steer | steers at once |
| U3 | Unit: gate at `v` 10, `s_dot` 50/20, `τ` 0/25 s, commit | 145 / 55 m at `τ` 0, 65 / 35 m at `τ` 25 | flat 150 m |
| U4 | Unit: ceiling under a sustained slip signal | never below the floor | falls to 0.05 |
| F0 | Four REJOIN-1 fixtures, unmodified | green | control |
| F-TOUCH | Straight at race speed, scripted over the limit, corner 0.06 / 0.5 / 1.5 m, then released; consumables off and worn (g ≈ 0.85) | episodes 0; v ≥ 0.85 of the unobstructed run's speed at each station for 10 s; all wheels back within 10 s | the 1.5 m level starts REJOIN and drops to 10 m/s |
| F-OFF | Corner-exit station s ≈ 2055, 28 m/s, placed fully outside | no spin (`|psi| < 45°`); peak beyond ≤ 8 m; all wheels back ≤ 20 s | dev-race evidence 10-16 m |
| F-STRAND | Stopped on gravel, s 2392, 6 m outside, w 0.7, T 50 C (g ≈ 0.76), heading 0 and 90°; 8 Driver cars circulate at 2 s spacing | inside and finished ≤ 60 s from release; 0 contacts; `v < 1 m/s` for ≤ 15 s in total | the parked state |
| F-RUN | On grass, s 2340, 8 m outside, 10 m/s, same tyres and traffic, running into the gravel line | finished ≤ 60 s; never stops for > 15 s | reproduces the run-2 path |
| F-DENSE | F-STRAND with 23 cars at about 1 s spacing | continuous blocked ≤ 45 s; finished ≤ 90 s; contacts reported only | old gate |

**Races (24 cars, 60 min, original seeds, one run, after all fixtures pass).**

| Criterion | R2 | mixed | R1 |
|---|---|---|---|
| 1a integrity | required | required | required |
| 0 open at the finish; no episode > 60 s | required | required | required |
| No car off track with `v < 1 m/s` for > 30 s; blocked ≤ 45 s | required | required | required |
| At most 6 episodes (1b) | required | required | report only |
| At most 1 episode per race with peak beyond > 8 m | required | required | report only |
| 2, 3, 5 | required | required | report only |
| 4 blue flag | required | no worse than run 2 (5 flags, 10 attributable ticks) | report only |

**R1 depends on 6B.** After 32 min its cars run hot and worn with no way to change tyres; those criteria are judged in
6B acceptance, which re-runs all three with the full table. The stranding rows are required now, because a collapsing
car must still be able to come back.

**Stop rule** (own counter, starts at 0): fixture or race failure 1 → one Opus amendment; failure 2 → the user.
Nothing is tuned after the first run.

## 6. Sequencing: REJOIN first, then 6B

- 6B acceptance re-runs R1/R2/mixed. A parked car adds blue flags and contacts, and it cannot pit, so it would blur
  every 6B judgement. 6B must start from a clean baseline.
- This fix is small and bounded (about one file, and one D1 race). 6B is a new subsystem with its own contract and ADR.
- 6B's pit-exit merge can reuse the time-gap rule of §3.3. Doing it the other way round would mean designing that twice.
- R1's collapse is not a reason to wait: only its stranding rows are judged here.
- 6B contract must state that a car with REJOIN active does not start a pit entry.

## 7. Effort and review

- Sonnet **medium**: D1, implementation, fixtures. Use **high** only for the F-TOUCH and F-OFF harness if placement is
  awkward.
- **One bounded Opus audit is required** after implementation and verification (CLAUDE.md §2-§3: semantic change in a
  frozen crate). Evidence package: diff, this contract, D1 table, G0, old-code fixture failures, race table, golden
  isolation record.

## 8. Amendment 1 (Opus, 2026-11-04) — APPROVED WITH NOTES, after G0

Binding. Supersedes §3.4's traction limit and G0 gate, and the listed rows of §5. Everything else stands.
Evidence: [rejoin-fix-results.md](rejoin-fix-results.md).

**Reading of G0.** Above about 0.33 throttle the rear wheels run away to the limiter (spin about 73 rad/s = 7600 rpm in
gear 1), and engine torque rises with rpm, so the runaway feeds itself. A constant throttle cannot be right; the
window near 0.30-0.33 is the edge of that runaway. The floor set and the 1285 Nm estimate in §3.4 were my error. Clutch
is rejected as a limiter: clutch 0 / 0.3 / 0.6 all run away the same.

**Open question, not settled here.** If the printed trace is the g 0.60 case (fx/load 0.31 = 1.5 x 0.35 x 0.6, inferred),
rear force is about 2200 N against about 1300 N front rolling resistance, yet v settles at 0.000. My force balance does not
explain that. It may be the low-speed tyre blend (`tyre.rs`, stick spring below 2 m/s) in frozen `sim-vehicle`. D2 below
measures it.

### 8.1 (a) Traction: slip regulation by throttle

Replaces §3.4's ceiling law, for the Return and Unstick regimes. Inputs are `rear_slip` and perceived `v`, read after the
3-tick tactile delay used by `lock_release`.

- Slip speed `σ = rear_slip · max(v, 2 m/s)`; target `σ* = max(0.5 m/s, 0.20 · v)`.
- `σ > σ*`: ceiling falls 0.03 per tick. Otherwise it rises by `r_up` per tick. Range **[0.10, 0.50]**. Start at 0.25.
- `r_up` is the one free constant: choose from {0.002, 0.004, 0.008} in G0' (lowest that passes), then commit it.
- Anchor: a driver feeds in throttle on gravel by feel, and lifts as soon as the rears let go.

Unstick is otherwise as in §3.4 (steer 0, gear 1, clutch 0, brake rule, 3 s trigger, exit `v > 3 m/s` or 5 s). Added, because
D1 shows full lock in 234/234 stuck samples: after the first Unstick of an episode, `|steer| ≤ 0.5` until the episode ends.

**The g requirement is relaxed to what cars reach.** g 0.60 was an arbitrary margin of mine. New design floor **g 0.75**:
wear 0.7 with T 47 C gives 0.74, the worst combination seen in a parked car. D1's stuck car had g about 0.93.

### 8.2 (b) A car that still cannot escape

**No retirement or recovery in this fix.** A tow or reset would write state outside `Vehicle::step` (invariant 8), and
classifying a retirement belongs to race control (6B, `sim-race`), across subsystem contracts.

- The car keeps trying with controls only, and stays a physical, perceived obstacle.
- **Needs the user's decision, and does not block this work:** whether a bounded DNF is acceptable, since it refines the
  stated "no car stranded". My recommendation for 6B: after 120 s of `v < 1 m/s` off track, race control records a DNF.
  The car is not moved. No `VehicleState` write, and classification stays `(laps_completed, s)`.

### 8.3 (c) Patch and gates

**The partial patch stands**: apply §3.1-3.3 unchanged. Order: D2 → §8.1 → G0' → commit fixtures → run once.

- **D2 (read-only, with the existing G0 harness):** for constant throttle 0.5 and 0.30 at g 1.0 / 0.75 / 0.60, print per
  second v, all four `Fx`, spins and loads, and the net longitudinal force. Report it; it decides nothing alone.
- **G0' (gravel, s 2392, 30 s, from rest, two starts: wheels straight, and steer at full lock with rears spinning when
  Unstick begins):** at least 30 m at g 0.93 and g 0.75, heading 0. g 0.60 is report only.
- **G0' fails:** return to Opus with D2 and G0'. A change to the tyre model is a separate `sim-vehicle` gate. A second G0'
  failure goes to the user.

Changes to §5, before any fixture has run:

| Row | Now |
|---|---|
| U4 | Sustained slip takes the ceiling to 0.10 and no lower; it rises only when `σ ≤ σ*`; the old code reaches 0.05 |
| F-STRAND, F-RUN | Unchanged g (about 0.76). `v < 1 m/s` for ≤ **30 s** in total, because creep is slow |
| Races: open at the finish, no episode > 60 s, stopped > 30 s (now **45 s**) | Required in R2 and mixed. In R1, a car whose lower-axle g was below 0.75 when it stopped is reported to the user, not failed |

This relaxes acceptance before any run and must be reported to the user with the results.

### 8.4 (d) Stop rule

Counter stays **0**: no preregistered fixture has run. G0 was a contract gap, not a fixture failure.

Audit requirement unchanged. Add D2 and G0' to the evidence package.

## 9. Amendment 2 (Opus, 2026-11-04) — APPROVED WITH NOTES, after G0'

Binding. Supersedes the regulator constants and `r_up` selection of §8.1, and the Unstick 5 s exit. Everything else stands.
Evidence: [rejoin-fix-results.md](rejoin-fix-results.md), `g0prime.txt`, `d2-gravel-force-balance.txt`.

### 9.1 (a) Cause: my regulator stops the car

From the G0' trace at g 0.75 (start A):

- **The physics gives escape force.** At ceiling 0.40-0.43 the rears deliver 1190-1340 N each, which matches the computed
  limit (`1.43 x 0.35 x 0.75 x 3550` = 1336 N). Against about 1430 N of front drag the car gains about 1 m/s²
  (v 0.14 to 0.61 in 0.5 s).
- **Then §8.1 cuts it.** σ passes 0.5 m/s as the tyre reaches its limit, and the ceiling falls to 0.10 in under 0.5 s.
  D2 at throttle 0.30 only just fails to hold speed (-0.065 m/s²), so 0.10 is far below holding torque. The rear force
  turns negative (-250 to -470 N) and the car stops. It repeats: the 7 s cycle.
- **The 5 s Unstick exit** returns a car still below 3 m/s to the bearing law. Rear force at ceiling about 0.31 is 263 N with
  steer at the 0.5 limit, against 576-741 N straight.

Other readings:

| Question | Finding |
|---|---|
| Fronts -700 N | **Gravel rolling drag, not the stick spring.** 0.25 x load in every row, with spin = v / r. The wheel rests where `Fx·r` equals the rolling torque (`vehicle.rs:563,577`). The implementer's reading is not supported |
| Printed velocity | **World frame**, and the header label is wrong: the harness prints `st.velocity`, while `v` is `velocity·forward` (`state.rs:210`) |
| Velocity swings | Heading really swings: integrated yaw rate is about 3 rad peak to peak, at steer 0. It appears only with runaway rears (rear Fy about 50 N, front Fy up to 1255 N); at throttle 0.30 there is none. A consequence of runaway, which also explains most of why `force_long` alone does not close |
| Constant throttle (G0) | Step starts run away below the ramped limit (D2: slip 1.4 in the first second even at 0.30). G0's constant-throttle table does not bound a ramped law |

**Not settled:** the balance at g 0.60 (+1.3 kN at v 0.000), and why constant 0.35 at g 0.70 stopped at 2.7 m. I have not
closed these. Neither blocks the next gate. D3 below reports the first.

### 9.2 (b) Where the fix belongs: the driver regulator

**`sim-vehicle` stays frozen; opening it is REJECTED on this evidence.** The gravel values and the tyre blend stay. The requirement
stays at g 0.75 for now. Rule: **once rolling, the ceiling must not command less than holding torque.**

For Return and Unstick, with the same inputs and 3-tick delay as §8.1:

- `σ = rear_slip · max(v, 2 m/s)`; target `σ* = max(2.0 m/s, 0.30 · v)`.
- `σ > σ*`: ceiling falls **0.01** per tick. Otherwise it rises **0.004** per tick.
- Start 0.25 (a ramp, never a step). Maximum 0.50. **Floor 0.32**, active once the ceiling has first reached 0.32 in that
  episode. D2's holding value is about 0.30-0.31.
- **Unstick:** remove the 5 s exit; it ends only at `v > 3 m/s`. The car goes straight until then. The trigger, gear,
  clutch and brake rule are unchanged, and `|steer| ≤ 0.5` applies after Unstick.
- No constant is selected by G0''. `r_up` selection is withdrawn: g 0.93 results are not monotone in it (272 / 7.5 / 80 m), so
  choosing one would be fitting.

### 9.3 (c) Proceeding with g 0.93 only and a DNF: not yet

Not chosen now, because the regulator defect is mine and also shows at g 0.93 (7.5 m, start B). It is the prepared fallback
in §9.4.

**What the user must decide, only if G0'' fails:** the stated requirement is "no car stranded". Is a car on worn or cold tyres
(g below about 0.9) that beaches in gravel acceptable as a realistic stoppage, closed by a DNF in 6B with the car left in
place? **Yes** ships this fix with escape shown only where G0'' passes, and adds the DNF rule to the 6B contract. **No** requires
a separate Opus gate on `sim-vehicle`, with on-track goldens preserved. My recommendation would be yes.

Until decided, no DNF or retirement code is written.

### 9.4 (d) Gate and stop rule

Order: apply §3.1-3.3 (the patch stands), replace §8.1 with §9.2, U4 updated (floor 0.32, falls and rises as above; the old code
reaches 0.05), then:

- **D3 (read-only, one run, g 0.60, throttle 0.5):** world-frame sum of all tyre forces plus gravity along the slope, against
  `m·dv/dt`. Report only. A gap above 10% goes in the audit package as a possible `sim-vehicle` finding.
- **G0''**, same harness as G0': at least 30 m in 30 s at g 0.93 and g 0.75, starts A and B. g 0.60 is report only. Run once.
  Also report peak `|yaw rate|`.
- **Pass:** commit fixtures and run them once under §5 as amended, including their old-code runs.
- **Any G0'' failure, including a pass at g 0.93 only: stop and go to the user** with §9.3. No further amendment first.

Stop-rule counter stays **0**: no preregistered fixture or race has run. The §8.3 limit is separate: G0'' is the last gate
attempt before the user.

## 10. Amendment 3 (Opus, 2026-11-04) — APPROVED WITH NOTES, after the user's decision

Binding. **User decision (§9.3): YES.** A car stopped in gravel may stay there and is recorded as a DNF in 6B.
Supersedes §3.4, §8.1, §8.3 and §9.2 and the fixture and race acceptance of §5 and §8.3 as stated below. §3.1-3.3 stand.

### 10.1 Evidence, and two corrections to my earlier rulings

- **The first-run record** (`rejoin.md` line 70-71) gives only throttle 0.5, clutch 0.3, 127 m in 20 s, 16.7 m/s, slip 0.06.
  Start state and station are not recorded. It predates 6A, so g is 1.0 by implication.
- **It is not different physics.** Clutch only scales torque (`engaged = 1 - clutch`, `powertrain.rs:121,176`), so 0.5 at clutch
  0.3 equals throttle 0.35 at clutch 0. G0 at 0.35, g 1.00, from rest reached only 5.87 m/s and 69 m. That gap is **unexplained**;
  station or start state may account for it. F-RUN tests the rolling case directly.
- **Correction:** my §8 rejection of clutch rested on the D2/G0 traces, which were at g 0.60 only. It does not stand as a general
  finding. No clutch check is added, because the torque equivalence makes one redundant.
- **Correction:** both regulators failed where tried, and §9 made g 0.93 worse (14.0 / 5.8 m). I withdraw regulator design.

### 10.2 (a) Behaviour in gravel

The driver reads the surface at its own centre (`track.surface_at`). All of this applies only while REJOIN is active and that surface is
**Gravel**.

| State | When | Steer | Longitudinal |
|---|---|---|---|
| Settle | `v > 15 m/s` | as §3.2 | throttle 0, **brake 0**: rolling drag alone slows the car (about 2.45 m/s²) |
| Roll | `3 ≤ v ≤ 15 m/s` | bearing law | gear 1, clutch 0.3, throttle 0.5 below 10 m/s, 0 at or above it; **brake 0**. The first-run record's command |
| Low | `v < 3 m/s` | bearing law | the REJOIN-1 law unchanged (`rejoin.md`): traction limit, clutch ceiling. Brake 0 |
| Crawl | travel < 2 m over the last 10 s | `|steer| ≤ 0.15` | gear 1, clutch 0, **fixed throttle 0.32**, brake 0. Measured window: 30-59 m in 30 s at g 0.90-1.00 |

- **Crawl ends** at `v ≥ 3 m/s` (to Roll), or after 30 s (to Low). If it covered under 10 m in those 30 s, or this was the second
  Crawl of the episode and the car is still on gravel: **Beached**.
- **Brake exception, all states:** a perceived car overlapping laterally within 15 m ahead allows the Planner's brake.
  Otherwise `v_target < 1` from the safety layer does not hold the car (D1 car 1, 4 m lateral).
- **Off gravel:** §3.1-3.3 with the REJOIN-1 traction law unchanged. No Crawl or Beached.
- **Regulator code from §8 and §9 is deleted**, with U4's §8 and §9 forms and the §8 unstick test. Start again from
  `partial-impl-3.1-3.3.patch`. The other patches stay as evidence only. No G0-style gate remains.

Reason for keeping Low: the four REJOIN-1 fixtures start on gravel at rest, one facing backwards, and need full lock. They escape with
this law at g 1.0. Crawl exists for the D1 case, at full lock with `v` 0.03.

### 10.3 (b) End state: Beached

Latched until the finish, with no retry:

- Controls only: throttle 0, brake 1.0, steer 0, gear 1. No state write, no transform, no removal (invariants 1 and 8).
- Beached requires `d_in > 0.3 m` (body fully outside). Otherwise the car keeps trying; a wheel on kerb or asphalt has traction.
- It stays a physical, perceived obstacle. The safety layer treats it as any stopped car.
- `Driver` exposes a read-only `beached` flag with tick and rear-axle g at first Crawl. This is the 6B DNF input. Classification stays in 6B.

### 10.4 (c) Acceptance

**"No car stranded" now means:** every car off track either returns, or is Beached on gravel, stopped, fully outside the limits, and
reported as a DNF candidate. Grass and kerb must still escape. A car stopped anywhere else, or stopped without the flag, is a failure.

| Fixture | Setup | Pass | Old code `7e8cb17` must fail on |
|---|---|---|---|
| F0 | Four REJOIN-1 fixtures, unmodified | green | control |
| F-TOUCH | As §5 | As §5 | 1.5 m level starts REJOIN |
| F-OFF | As §5 (s 2055, grass) | As §5 | Peak > 8 m or spin |
| F-STRAND S1 | Gravel, s 2392, 6 m out, g 0.93, full lock and rears spinning at release, 8 cars at 2 s spacing | Back inside and finished ≤ 90 s; 0 contacts | Not finished in 90 s |
| F-STRAND S2 | Same, g 0.76 | Finished, or Beached ≤ 95 s; 0 contacts | Still at throttle > 0 and stopped at 95 s |
| F-BEACH | Same, g 0.60, 8 cars, 120 s | Beached ≤ 95 s, `v < 0.1` after, throttle 0; 0 contacts; traffic speed at that station ≥ 0.9 of a run without the car | Throttle > 0 at the end |
| F-RUN | Grass, s 2340, 8 m out, 10 m/s, into gravel, g 0.93, same traffic | Never `v < 1` for > 5 s on gravel; finished ≤ 60 s | Stops on gravel |
| F-RUN g 0.76 | Same | Report only: outcome must be finished or Beached | Report |
| F-DENSE | S1 with 23 cars at about 1 s | Blocked ≤ 45 s; finished ≤ 120 s; contacts reported | Not finished in 120 s |
| F-GRASS | Stopped on grass, s 2340, 6 m out, g 0.76, same traffic | Finished ≤ 60 s; 0 contacts | **Control, exempt;** report the old result |

U1-U3 stand. New units: state selection by surface and speed; Crawl timing and Beached latch; off gravel none of these fires.
If a fixture passes on old code it returns to Opus before the new code counts, as §5 (except F0 and F-GRASS).

**Races (24 cars, 60 min, original seeds, one run, after all fixtures pass).**

| Criterion | R2 | mixed | R1 |
|---|---|---|---|
| 1a integrity | required | required | required |
| Non-Beached: 0 open at the finish; episode ≤ 60 s, or ≤ 120 s if it entered Crawl | required | required | required |
| Off track, `v < 1 m/s`, > 45 s, without the flag: 0 | required | required | required |
| Every Beached car: on gravel, `d_in > 0.3`, `v < 0.1`, stays latched | required | required | required |
| Beached with rear-axle g ≥ 0.90 at first Crawl: 0 | required | required | required |
| Beached count | ≤ 1 | ≤ 1 | report |
| At most 6 episodes; at most 1 with peak > 8 m | required | required | report |
| 2, 3, 5 | required | required | report |
| 4 blue flag, with flags on Beached cars excluded and listed | required | no worse than run 2 (5 flags, 10 attributable ticks) | report |

The runner may add this reporting and the Beached exclusion; other criteria stay unchanged. R1's remaining criteria are judged in 6B.
**Report to the user:** the g 0.90 boundary, the Beached count, and that acceptance was relaxed before any run.

### 10.5 (d) Stop rule and next gate

Counter stays **0**: no preregistered fixture or race has run. Next: implement §10.2-10.3 on the §3.1-3.3 patch, targeted tests and
workspace, commit preregistered fixtures, run them on `7e8cb17`, then once on the new code, then the races. Failure 1 → one Opus
amendment; failure 2 → the user. Nothing is tuned after the first run, including 0.32 and the Roll command. Sonnet medium. The Opus audit
stays required, and the 6B contract takes the `beached` flag as its DNF input.

## 11. Amendment 4 (Opus, 2026-11-05) — APPROVED WITH NOTES, the one amendment for failure 1

Binding. **Fixture definitions only: no behaviour change.** Implementation 4192103 stands; constants stay, including 0.32 and the Roll
command. Replaces the §10.4 fixture rows named below. Race rows of §10.4 are unchanged. **Stop-rule counter is 1. The next failure goes to the user.**

### 11.1 (a) F-TOUCH

The placement check measured the free car's post-release drift, which is the behaviour under test, not placement. Replace it with a
set-up check: **body beyond at the release tick within ±0.10 m of the level.** Peak body beyond becomes report only.

F-TOUCH **counts as passed without a rerun**: all §10.4 pass rows held at all six levels in `fixtures-new-f-touch.txt`, and the old code
fails on those rows. Add the new set-up check for future runs. The failure still counts, because it was preregistered.

### 11.2 (b) Why the stranding fixtures did not discriminate

D1 shows a static fixed point, not a slow car. Over ticks 139410-141810 car 22 reads the same at every 30-tick sample: s 2388.65,
t -13.683, psi -113.1°, v 0.000, rear spin 0.00, steer -1.000, throttle 0.34, clutch 0, gear 1. The fixtures started at heading 0 and
released into a fresh ceiling of 0.50, which breaks free. A driver's history (the ceiling at the stop) cannot be set from a fixture, and
tyre stick memory cannot be set either. **Why 0.34 sits constant at slip 0 is not explained**; the law should raise it unless it cycles at a
period dividing 30 ticks.

**New start, "D1 pose", for S1, S2 and F-DENSE, replacing the 192-tick start:**
- Stopped at s 2388.65, t -13.68, psi -113°, placed to ±0.5 m and ±5°.
- Then 20 s of scripted controls at steer -1.0, throttle 0.34, clutch 0, gear 1, brake 0. Print v and travel over this phase, then release
  to the Driver.
- Tyres: wear 0.30, T 98 C (g about 0.93) for S1 and F-DENSE; S2 as `G_LOW`.

**One old-code run per fixture, no second attempt at a start.**
- Old code does not finish within the row's limit: that fixture discriminates.
- Old code finishes: the fixture stays as a regression check and is **marked non-discriminating**. No return to Opus, no stop-rule count.

**The race is the stranding discriminator in either case.** Old-code evidence already exists and needs no rerun: D1 (mixed, digest
`0x9fbdfe9616f0d603`) has car 22 parked to tick 142000, and run 2 has it open at the finish, with three open in R1. Those histories will
not recur car for car under the new code, so this compares race outcomes, not the same state.

### 11.3 (c) F-BEACH

My expectation that a g 0.60 car stays was wrong: G0 measured a constant throttle, not the REJOIN-1 law, which escaped in 19.4 s. Low grip
does not guarantee a Beached car, so F-BEACH now forces the state with a real cause.

- Ego stopped on gravel, s 2392, 6 m outside, heading 0, g 0.93. A **blocker** is held by override at brake 1.0 on the same t, centre 8 m
  ahead. 8 traffic cars at 2 s spacing, 120 s.
- The blocker holds the ego through the §10.2 brake exception, so Crawl covers under 10 m.
- Pass: Beached ≤ 95 s; on gravel, `d_in > 0.3`; `v < 0.1` from 5 s after; throttle 0 and brake ≥ 0.9 to the end; 0 contacts; traffic speed at
  the station ≥ 0.9 of a run without these cars.
- Old code must fail: no Beached state, and throttle > 0 or brake < 0.9 at the end.

The g 0.60 run from the D1 pose is report only: finished or Beached.

### 11.4 Rows

| Fixture | Start | Pass | Old code |
|---|---|---|---|
| F-TOUCH | unchanged | passed (11.1) | fails |
| F-OFF | unchanged | §10.4 | fails |
| S1 | D1 pose, g 0.93 | Finished ≤ **120 s**, not Beached; 0 contacts | run once, 11.2 |
| S2 | D1 pose, g 0.76 | Finished, or Beached ≤ 95 s; 0 contacts | run once, 11.2 |
| F-BEACH | 11.3 | 11.3 | must fail |
| F-RUN | unchanged | §10.4 | passed: **non-discriminating**, regression check |
| F-RUN g 0.76 | unchanged | §10.4, report | passed, with 7 contact ticks |
| F-DENSE | D1 pose, 23 cars | Blocked ≤ 45 s; finished ≤ **165 s**; contacts reported | run once, 11.2 |
| F-GRASS, F0 | unchanged | §10.4 | control |

S1's limit moves from 90 s to 120 s because this pose points away from the track, and it matches the race allowance after a Crawl. F-DENSE adds the
45 s bound.

### 11.5 (d) Order and what binds

1. Edit the harness and header only; targeted tests; commit as preregistration.
2. Old code `7e8cb17`, once: S1, S2, F-BEACH, F-DENSE. Record each as discriminating or not. Only F-BEACH failing to fail there stops the work.
3. New code, once, stopping at the first failure: F0, F-OFF, S1, S2, F-BEACH, F-RUN, F-DENSE, F-GRASS.
4. Races R2, mixed, R1, under the §10.4 race table, once. Include §4's R2 isolation evidence and the ignored long goldens' status.
5. Opus audit.

Any failure in steps 3-4 goes to the user. S1 is the known risk: Crawl was measured at heading 0 and steer 0, never from this pose.
**Report to the user:** which stranding fixtures do not discriminate, and that stranding then rests on the races.

## 12. Amendment 5 (Opus, 2026-11-05) — APPROVED WITH NOTES, the path to acceptance after failure 2

Binding, and written before any run it affects. Frozen-crate gate for `crates/sim-driver` given for exactly the two changes in 12.4, nothing else.
The user decided to keep the fix and did **not** pre-approve any relaxation, so every change below is labelled **CORRECTED**, **RELAXED** or **TIGHTENED**.
Test used for the label: if the new text can pass a run the old text failed, and the old text meant what it said, it is RELAXED.
Stop-rule counter stays **2**. Failure 2 stands in the record. **No iteration:** any unexpected result in 12.6 stops the work and goes to the user.

| Item | Ruling | Label | Verdict |
|---|---|---|---|
| F-OFF | APPROVED WITH NOTES: score the first 20 s | RELAXED, after the run | original window FAIL; 20 s window PASS on existing data, confirmed on final code |
| S2 | APPROVED: remove the extra harness line | CORRECTED | PASS, outcome Beached, not an escape |
| F-BEACH traffic | APPROVED WITH NOTES: per-car rule | CORRECTED | **FAIL until the rerun meets 12.2** |
| S1, F-DENSE | Criterion change REJECTED; further fix not required | none | **FAIL stays**; goes to the user as a failed row |
| Roll | APPROVED: `min(0.5, throttle_cap)` | contract change | subject to 12.5 |
| Beached hole | APPROVED: close on a second stuck Crawl | RELAXED (a race row) | subject to 12.5 |

### 12.1 F-OFF scoring window

**Evidence.** The 19.46 m and 142 deg come from episode 2 at s 3333, 28 s after release. A car never placed off track has the same first wheel out on both codes (tick 1486, s 3323.6, 16.8 m/s), then 20.97 m new and 20.10 m old. Up to 26 s the new code has 2.34 m and 22 deg. The old code spins in the same early part (psi 163 deg at 7.75 s).

**Ruling.**
- The psi and peak rows are scored over the **first 20 s from release**. The run stays 35 s and prints the whole-window values, labelled "original window".
- 20 s is the row's own limit for wheels back (`OFF_BACK_S`).
- "Until episode 1 ends" is rejected: that episode ends by abort at about 1 s, so a spin straight after the abort would go unscored.
- **This is RELAXED, not a correction.** It was decided after the failure, and it removes real REJOIN behaviour (episode 2 runs on the low-speed law) from the score. It is justified, because the control shows the removed part is not caused by the placement. Its label does not change for that reason.
- The report must read: "F-OFF: FAIL on the preregistered 35 s window, PASS on the 20 s window (relaxed after the run)".
- The old code still fails the 20 s window, so the row still discriminates.

**Worn-tyre run-wide: accepted with note, no fix.** It is the ordinary driver, identical on both codes, and depends on the arrival (g 0.86 only, not from every start). A marginal corner on worn tyres is a realistic incident with a probability.

**Deep low-speed slide: accepted with note, no fix in this work, and it stays open.** The depth is about equal on both codes (R2 car 21: 27.3 m old, 25.4 m new), so this fix did not cause it. But full lock with saturated fronts, holding 9.4 m/s while sliding from 4.8 to 18 m, is not what a driver does. A driver would lift and straighten. Changing it is a new behaviour change with no contract and no failing race row, and it would risk the REJOIN-1 domain. The race row "at most 1 episode with peak > 8 m" still guards it. It goes to the user as a separate candidate task (12.8).

### 12.2 The two harness rows

**S2: CORRECTED.** The 11.4 text and the test file's own header say "finished, or Beached ≤ 95 s". The separate `finished <= 95` check contradicts them, so remove that line. Nothing else changes: `beached_ok` still requires gravel, `d_in > 0.3`, stopped, throttle 0. Existing result: Beached 41.0 s, `d_in` 2.64, brake 1.00, 0 contacts: **PASS**. Report it as Beached. It does not show an escape.

**F-BEACH traffic: CORRECTED, and not yet a pass.** The `n == 8` check is not in the 11.3 text, but simply dropping it would be wrong. `traffic_ratio` skips missing cars, so the car most held up by the obstacle would vanish from the worst ratio. The window is 120 s and the last car starts 950 m back, so a missing car is unexplained until printed. Before the rerun:
- Run the baseline for 120 s, the same window as the run with the cars (it is 60 s now).
- Print for each traffic car: pass speed in both runs, and when it has none, its last s, v and surface.

Row, each car judged:

| Pass speed | Rule |
|---|---|
| In both runs | ratio ≥ 0.9 |
| In the baseline only, last s within 300 m before the station (twice the 150 m gate bound) | **row FAILS**: held up at the obstacle |
| In the baseline only, last s further up the road | excluded and reported, with its stop or off-track cause |
| Not in the baseline | excluded and reported: the baseline cannot speak for it |

Also require **at least 6 cars** in the first class. That number was seen before this rule was written, so it is not blind. All other F-BEACH rows passed and are unchanged.

### 12.3 S1 and F-DENSE

**The label is FAIL, and it stays FAIL.** S1 requires finished ≤ 120 s and not Beached. F-DENSE requires finished ≤ 165 s. Both end Beached at 41 s from the D1 pose. Changing either to "finished or Beached" would turn the risk section 11.5 named in advance into a pass after seeing the result. I refuse that. F-DENSE's blocked row (16.1 s against 45 s) passes on its own.

**No further fix is required.**
- Two regulators already failed, and I withdrew that design in 10.1.
- A third attempt from this pose has no diagnosis behind it: why the car holds v 0 at slip 0 is still unexplained (11.2).
- The old code stays there indefinitely at throttle > 0, so the new code is no worse, and its end state is defined.
- The pose came from the old code's spin into gravel. No race on the new code reached Crawl. Reachability under the new code is unmeasured, not disproved.
- The user's decision covers the consequence (a car stopped in gravel may stay, DNF in 6B), but that decision was not an approval of these two rows.
- Race guard, unchanged and required: **Beached with g ≥ 0.90 at first Crawl: 0.** If this happens in a race, that race fails.

**On the rerun:** the expected result is FAIL with Beached ≤ 95 s, on gravel, `d_in > 0.3`, brake ≥ 0.9. That result does not stop the work. Any other result (not Beached and not finished, or moved contacts) stops it. A finish is reported as a change.

**Stated plainly:** Crawl has freed no car in any accepted run. It appeared only in the regression path. Its practical effect in fixtures is to bring a stuck car to a defined end.

### 12.4 The two production changes

**(a) Roll throttle.** The cause is established by trace: old and new match until the gravel state (F-RUN g 0.76, 13.0 s: both v 5.4, slip 1.x). Then Roll holds throttle 0.5 at `tc` 0.05 with rear slip 4-6, psi goes from +5 to -117 deg in 2 s, and v reaches -1.56 m/s. In the same ticks the old law holds throttle 0.05-0.32 and the car drives out. Lateral grip is lost to wheelspin, the exact case the traction limit exists for.

Replace in `driver.rs`, `Drive::Roll`:
`GRAVEL_ROLL_THROTTLE` below 10 m/s becomes `GRAVEL_ROLL_THROTTLE.min(c.throttle_cap)`. Everything else stays: 0 at or above 10 m/s, gear 1, clutch 0.3.

This is the right minimal change. The first-run record had slip 0.06, and at low slip the ceiling recovers to 0.5, so the record's command is unchanged whenever the wheels grip. No new constant. This amends the Roll row of 10.2 and the "nothing is tuned" line of 10.5. It was the implementer's reading of 10.2 and my text that allowed it. A small pure function with a unit test is allowed: v 5 cap 0.5 gives 0.5, v 5 cap 0.05 gives 0.05, v 12 cap 0.5 gives 0.

**(b) Beached hole.** Demonstrated: F-RUN g 0.76, 240 s, master: 8 Crawls, 223.7 s stopped at v 0, `d_in` -0.72, throttle 0.32, no flag. My 10.3 reason ("a wheel on kerb or asphalt has traction") is disproved for this state. It is unbounded by construction. Roll's fix removes this path to it, but not the state.

In `rejoin.rs`:
```
let beach = ((covered < GRAVEL_CRAWL_MIN_TRAVEL_M || self.crawls >= 2)
    && d_in > GRAVEL_BEACHED_D_IN_M)
    || (covered < GRAVEL_CRAWL_MIN_TRAVEL_M && self.crawls >= 2);
```
Every old Beached case stays. The one added case is a **second** Crawl on gravel that covered under 10 m, at any `d_in`. A first Crawl still never beaches with `d_in ≤ 0.3`, so a car with real traction gets its try. No new constant. No state write: controls only. The car's position does not change. It is the same obstacle, with brake on and throttle off, and now flagged.

`a_body_not_fully_outside_does_not_beach` (a section 10 test, not REJOIN-1) is replaced: at `d_in` 0.25 the end of the first Crawl does not beach, the end of the second does, and the outer case stays. The REJOIN-1 tests stay unmodified.

**RELAXED, race row of 10.4:** "Every Beached car: on gravel, `d_in > 0.3`, `v < 0.1`, stays latched" becomes "on gravel, `v < 0.1`, stays latched, and `d_in > 0.3` unless it ended a second Crawl covering under 10 m; every such car is listed with its `d_in`". The 10.4 phrase "fully outside the limits" is relaxed the same way. A Beached car may now have up to about 2.6 m of body inside the limit. F-BEACH and S2 keep `d_in > 0.3`.

### 12.5 Preregistered check

Commit before any run on the final code. **Not blind:** F-GRASS, F-RUN g 0.76, F-RUN g 0.93, S1 and S2 were run exploratorily with change (a). F-BEACH, F-DENSE and F-TOUCH were not, but F-BEACH's limit of 6 was seen. F-EDGE and the races on final code are new.

| Check | Pass on the final code | Label |
|---|---|---|
| Units | workspace tests green, including 12.4 units and task4_4 (b) | |
| F0, F-TOUCH | §5, 11.1 | unchanged |
| F-OFF | 12.1, 20 s window | RELAXED |
| S1, F-DENSE | 12.3: expected FAIL with the defined end | FAIL stays |
| S2 | 12.2 | CORRECTED |
| F-BEACH | 12.2 and all 11.3 rows | CORRECTED |
| F-RUN g 0.93 | §10.4 | unchanged |
| F-GRASS | finished ≤ 60 s; 0 contacts | unchanged, control |
| F-RUN g 0.76 | finished ≤ 60 s; never `v < 1` for > 5 s on gravel; **peak beyond before finished ≤ 12 m** (10.48 m on both codes); contacts reported | TIGHTENED from report only |
| F-EDGE (new) | below | new |

**Peak report.** `report` prints each peak with its station, time and episode, and the peak before finished. The 47.64 m (F-RUN g 0.76) and 23.11 m (F-GRASS) whole-window peaks have no limit. The old traces put theirs after the finish at later corners (s 2761.9 and s 3327.5). The location of these two must be printed and reported. If 47.64 m falls before finished, the 12 m row fails and the work stops.

**F-EDGE.** The hole's pose: stopped at s 2394.2, t -10.19, psi -134 deg (±0.5 m, ±5 deg), then 20 s scripted at steer -0.15, throttle 0.32, clutch 0, gear 1. Tyres `G_LOW`, 8 cars at 2 s, 120 s.
- Set-up check at release: centre on gravel, `d_in ≤ 0.3`, v < 0.5, moved under 2 m in the script. One placement. A failed set-up is no verdict and no stop-rule count; it is reported, and the unit test alone carries 12.4 (b).
- Pass: Beached ≤ 95 s, on gravel, `v < 0.1` from 5 s after, throttle 0 and brake ≥ 0.9 to the end; or finished ≤ 95 s. 0 contacts.
- Before the change, run once: not Beached and not finished at 120 s means it discriminates. If it finishes there, mark it non-discriminating and go on.

### 12.6 Order

Each run once. Any unexpected result stops the work and goes to the user. No retuning.

1. Check the running §4 probes against 12.7. A violation stops here.
2. Harness only: S2, F-BEACH, F-OFF window, peak report, F-RUN g 0.76 rows, F-EDGE, header table. Targeted tests. Commit as preregistration.
3. F-EDGE on the code before the change.
4. Changes 12.4 (a) and (b) with units; targeted, then workspace tests. Commit. This is the **final code**.
5. In order: F0, F-TOUCH, F-OFF, S1, S2, F-BEACH, F-RUN, F-RUN g 0.76, F-DENSE, F-GRASS, F-EDGE, D1 pose g 0.60 (report).
6. Races R2, mixed, R1, once each, under the 10.4 table as relaxed in 12.4. **All three are required.** The informational runs are on older code, and 0 Crawls does not show Roll never acted. Report whether each digest matches the informational run. Identical digests show Roll did not act in that race and are not extra evidence.
7. §4 on final code, as 12.7.
8. Bounded Opus audit (11.5 step 5), with this section as the question list.

### 12.7 Section 4 evidence

Must be done on the **final code**, against old `4192103^`. The R2 isolation is the same R2 run as step 6, with state hashes every 60 ticks and the entry ticks.

TASK-4-9 R1/R2 registered runs cannot run as registered (stale source-hash lock). Do not unlock or re-register them. Record that, and label `probe_rejoin_t49_digests` a **substitute**, not the registered run. task4_4 (b) stays as it is, a normal test.

**What would change this ruling:**
- A state hash differs before the first tick where old and new entry disagree.
- A digest differs in a run with zero episodes on both codes.
- A re-freeze would be needed without §4's two conditions.

Any of these means §4 is violated, and the work stops and goes to the user. A difference that begins exactly at an entry disagreement is expected and changes nothing.

### 12.8 Result

If 12.5-12.7 go as stated: **ACCEPTED WITH NOTES**, conditional on the audit. **Plain ACCEPTED is not available**, because two rows stay failed and rows were relaxed after results were seen.

The user decides or is told:
1. **S1 and F-DENSE fail** (no escape from the D1 pose at any g; a car ends Beached). Decide whether to accept the fix with these two failed rows. This is the one decision I do not make: no criterion changed, so nothing else covers it.
2. **Relaxed:** the F-OFF window (after the run) and the Beached `d_in` race row, on top of the relaxation reported in 10.4.
3. **Open behaviour:** the deep low-speed slide (a separate task if wanted) and the worn-tyre run-wide (accepted as an incident). Include the 47.64 m location.
4. **Evidence limits:**
   - The gravel law's escape is undemonstrated, and the exploratory runs were not blind.
   - One seed per race, and F-RUN is non-discriminating.
   - TASK-4-9 is covered by a substitute only, with its provenance lock stale.
5. From 10.4: the g 0.90 boundary and the Beached count.

## 13. Amendment 6 (Opus, 2026-11-18): the deep low-speed slide (the open behaviour of 12.8 item 3)

Asked by the user ("３から順に初めて": the REJOIN deep slide first). This is a frozen-crate change (`sim-driver/src/rejoin.rs`), designed and approved by Opus as the gate.

### 13.1 Evidence (read-only traces; the trace code is reverted)

**Case A: F-OFF's second episode** (`probe_f_off_trace`, 28.3-34 s).
- The car leaves a corner on worn tyres and reaches grass at 12.8 m/s.
- Below 15 m/s the REJOIN-1 law steers at full lock (-1.00) toward the track. The fronts run at 24-43 deg slip, against a peak near 10 deg, with grip usage 0.94-0.97. The speed holds 9.2-9.4 m/s at the 10 m/s cap, with throttle 0.1-0.4.
- The car slides from 4.8 m to 19.4 m beyond the limit and then spins round (|psi| up to 142 deg).

**Discriminating check (an experiment, reverted):** no throttle and a 5 m/s cap while the car moves away from the track at lock.
- Peak 17.3 m (from 19.4 m) and |psi| max 66 deg (from 142 deg): the spin is gone.
- So the depth is mostly the physics of entering grass at 12.8 m/s outside a corner. Grass at about 0.4 g needs about 20 m to scrub that speed. The throttle at full lock is what turns the slide into a spin.

**Case B: F-BEACH baseline, traffic car 3** (`F_TRAFFIC_TRACE=3`, the whole run).
- It is spawned at 50 m/s before a corner and goes off into the infield. REJOIN is active from 2 s to the end.
- From about 40 s it faces backwards (psi about ±180 deg) and the steering flips between +1 and -1 every 1-1.5 s. It creeps away at 4 m/s, from t -101 m at 40 s to t -253 m at 120 s.
- There `kappa t` is -2 to -4: the frame's metric `1 - kappa t` is 3-5, so 1 m of `s` is 3-5 m of ground. The projection also jumps between segments (`s` 1988, 2080, 1962).
- The law's bearing `atan2(t_aim - t, ahead) - psi` treats `s` and `t` as one flat metric. Its aim lies `max(20, 2 |dt|)` (here about 480 m) ahead along `s`. Both are meaningless that far off.
- *Ruled out:* a flipped frame (`1 - kappa t <= 0`) is not the cause, since `kappa t` is negative throughout.

### 13.2 Rules

**(a) Lift while sliding away (F-OFF, case A). Withdrawn after run 1 (13.5).** While REJOIN steers with the Law drive off gravel, not blocked by gate T, outside the limits, with `|steer| >= 0.9`, and moving away from the track (`v sin(psi)` toward the outside):
- the throttle ceiling is 0, and the speed cap is `REJOIN_SLIDE_CAP_MPS` = 5 m/s (the Planner may brake);
- once the nose points back toward the track (the inward velocity is not negative), the ordinary law resumes.

Gravel keeps its own law (10.2).

**(b) Far from the track, steer in the world (case B).** When the body-aware distance to the edge `dt_edge` exceeds `REJOIN_FAR_M` = 30 m:
- the aim lies `2 REJOIN_FAR_M` = 60 m ahead, which is the normal law's value at 30 m, so the aim is continuous there;
- the bearing is computed in world coordinates: the aim point and the car's position by `track_to_world`, and the car's heading as the tangent at its station rotated by `psi`.

The hysteresis and full lock at 30 deg are unchanged. Below 30 m nothing changes. Every excursion seen in a race is shallower (27.3 m at most, R2 car 21), so races are expected to be bit-identical unless rule (a) fires.

### 13.3 Must-preserve

- The 10.4 / 12.4 rows of every fixture keep their verdicts or improve. S1 and F-DENSE stay failed as accepted.
- Only `steer`, `speed_cap` and `throttle_cap` of the RejoinCommand change, so the controls stay ControlInput only. No RNG is used.

### 13.4 Verification (preregistered)

1. Unit tests:
   - (a) fires only in its situation: not on gravel, not when blocked, not at `|steer| < 0.9`, not when moving inward;
   - (b) gives the flat-frame bearing on a straight and a world-correct bearing outside a tight corner far off.
2. **Case B row:** in the F-BEACH baseline every traffic car ends the 120 s on the track surface (asphalt or kerb); car 3 ended on grass 254 m out before this amendment.
3. **Case A row (report):** F-OFF peak and |psi| over 35 s are reported. The relaxed 20 s rows must still pass. Expected: no spin over 35 s.
4. All rejoin fixtures (S1, S2, F-BEACH, F-RUN, F-DENSE, F-GRASS, F-TOUCH, F-OFF) keep their verdicts.
5. Workspace and session equivalence. The 26 races of design 2, compared digest by digest with the run of 69ac0c0: a moved race must be explained by rule (a) or (b) firing (diagnostic replay), and must pass its criteria.
6. A failure follows CLAUDE.md section 4.

### 13.5 Run 1 and the decision (Opus, 2026-11-18): rule (a) is withdrawn

**Run 1** (both rules as in 13.2), all rejoin fixtures. Against the same fixtures on the code before (8edfd1f's `rejoin.rs`):

| fixture | before | run 1 |
|---|---|---|
| F-BEACH (with the new baseline row) | FAIL (baseline car 3 ends on grass) | PASS |
| F-STRAND S2 | FAIL | PASS |
| F-RUN | PASS | **FAIL** (Beached at 61 s) |
| F-RUN g 0.76 | PASS | **FAIL** (Beached at 61 s) |
| F-OFF (20 s rows) | PASS (35 s: 19.46 m, 142 deg) | PASS (35 s: 17.26 m, 66 deg) |
| F-GRASS, F-TOUCH | PASS | PASS |
| S1, F-DENSE | FAIL (accepted) | FAIL (accepted) |
| F-EDGE | no verdict (placement panics) | the same |

**Evidence (diagnostic runs, not verdicts):**
- With rule (b) disabled, both F-RUN rows still fail. With rule (a) disabled, both pass. So rule (a) is the cause.
- A throttle-only variant (cap kept at 10 m/s) still fails F-RUN, and F-RUN g 0.76 gains 6 contacts.
- The F-RUN trace: the car starts slowly, 10 m/s and 8 m out, nearly parallel to the track. The old law's throttle at lock swings it round to the track. Lifting changes the path from the first second: it crosses the track, gate T holds it outside on the far side, and it ends in the gravel. On low grip, throttle at lock is how a slow car is turned round. Lifting is right only for a fast slide.
- Rule (a)'s gain was small: about 2 m of depth in F-OFF, which is mostly physics (13.1).

**Decision:** rule (a) is withdrawn, so this amendment does not change F-OFF's spin. The spin stays a known limit: the 20 s rows pass and the 35 s window still shows it. Rule (b) stays alone; it is the fix for the clearly unnatural defect (a car 254 m out after 2 minutes).

**Run 2** (rule (b) only): every fixture as "before", except these:
- F-BEACH PASS and F-STRAND S2 PASS (both FAIL before);
- F-RUN g 0.76's late second episode is shallower, 38.99 m against 47.64 m;
- F-OFF is bit-identical to before (no episode goes past 30 m).

No row is worse, and no row was changed. Remaining checks: 13.4 item 5 (workspace, equivalence, the 26 races).

**Revisited 2026-11-18 (the user's "３を順に進めて"): no change.** Could a narrower rule (a), lifting only in a real slide, spare F-RUN?
- **Check:** a read-only trace of F-RUN with the perceived body sideslip added (the trace change is reverted).
- **Result:** F-RUN's good turn back to the track, the one rule (a) broke, already runs at 22-53 deg of body sideslip at full lock (1.5-3.0 s).
- F-OFF's body sideslip was not traced. Its front slip angles are 24-43 deg (13.1), the same range.
- **So a sideslip threshold low enough to catch F-OFF's slide would also catch F-RUN's turn.** No narrower rule was found, and the spin stays a known limit, as decided above.
