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
