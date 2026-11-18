# REJOIN fix — D1 and G0 results (interim; stopped at G0, 2026-11-04)

Contract: [rejoin-fix.md](rejoin-fix.md) (ADR-0014, Opus). Evidence: `docs/evidence/rejoin-fix/`.
Status: **stopped before the fixtures.** G0 gives an outcome the contract does not cover (below). Nothing was
tuned. No production behaviour is changed on HEAD; the only production edit is a read-only telemetry getter
(`Driver::rejoin_telemetry`, `Rejoin::telemetry`; no control path reads it).

## D1 (read-only, mixed race, seed 0x4900_0002, to tick 142000)

Read-only proof: observer-on and observer-off runs both end at tick 142000 with digest `0x9fbdfe9616f0d603`
(`d1-readonly-proof.txt`). Telemetry: `d1-telemetry.txt` (car 22 every tick over 132100-132400; cars 22 and 1
every 30 ticks over 134000-142000). The observer is test-side and env-gated (`PB2_REJOIN_D1`, `runner.rs`).
Cars 6 and 23 are R1 cars and are not in this race; R1 was not re-run (their onsets and stop stations are in the
contract section 2.2).

**Growth of the excursion (car 22, tick 132105-132390).** Car 22 reaches the limit at s about 2069-2076, t 8.45,
at 26-27 m/s on kerb/grass. REJOIN starts at tick 132165 (v 26.3, psi -13.7 deg) and at once
brakes at 0.37-0.53, steers -0.47 .. -1.0 at v 24 -> 8 m/s: psi goes -14 -> -87 -> -161 -> 177 deg, v 26 -> -8.4 m/s
(reversing), so the car spins through about 360 deg and ends nose-in at s 2120. This matches contract 2.1:
REJOIN takes the car over at speed (cap 10 m/s, steering replaced, aim 20 m ahead) and spins it.

**Why a car stays (car 22, 234 samples with v < 1 m/s and REJOIN active, ticks 135000-141990, all on gravel at
s 2388.6, t -12.8 .. -13.7):**

| Signature | Count |
|---|---|
| \|steer\| > 0.9 (full lock at standstill) | 234 / 234 (H-SCRUB) |
| throttle ceiling below 0.45; minimum 0.05; slip > 1 in 22 samples | 193 / 234 (H-TC) |
| gear > 1 | 0 |
| clutch > 0.1 | 1 |
| v_target < 1 or safe-decel binding or v_gap < 1 | 0 (v_target 10.0, v_free 10.0) |
| gate T blocked | 111 / 234 (and it is not the cause: v is about 0.03 whether blocked or not) |
| brake > 0.05 | 0 |

Throttle 0.37-0.50 with rear spin 5-15 rad/s, rear slip 0.18-1.4, v 0.03 m/s, steering -1.0 all the time.
Mean tyre g about 0.93 (T about 98 C). So car 22 is H-SCRUB together with H-TC (contract 2.3: "alone or together").
Car 22 does not leave through tick 142000 (in the run-2 race it stays to tick 200000).

**Car 1 (stopped 70 samples at s 2386.6, ticks 134760-137460, then escapes).** v_target < 1 in 66 / 70 samples with
v_free 10 and v_gap inf, safe-decel set in 21 (the safety bound, the parked car 22 at 2 m ahead / 4 m lateral): this
is H-PLAN, secondary and self-clearing. clutch 0.19-0.3 (the REJOIN cap), |steer| > 0.9 in only 3 samples. Gate T
blocked in 67 / 70.

D1 outcome: **H-SCRUB + H-TC for the car that never leaves (22); H-PLAN for the transient car (1).** This is the
"alone or together" case, so section 3.4 applies as written. Because of G0 it was not implemented.

## G0 (contract 3.4): the traction floor — NOT COVERED

Setup: car 0 stopped on gravel at s 2392, 6 m outside, heading along the track, the unstick command exactly as
written (steer 0, gear 1, clutch 0, constant throttle), 30 s, straight-line distance covered
(`g0-traction-floor.txt`, `g0-gravel-start-trace.txt`). Tyre states: g 1.00 (wear 0, 90 C), 0.86 (wear 0.7, 90 C),
0.70 (wear 0.7, 40 C), 0.60 (wear 0.9, 30 C).

| Throttle | g 1.00 | g 0.86 | g 0.70 | g 0.60 |
|---|---|---|---|---|
| 0.05-0.25 | 0.1-0.3 m | 0.1-0.3 m | 0.1-0.3 m | 0.1-0.3 m |
| 0.30 | 37.8 m | 22.5 m | 1.4 m | 2.3 m |
| 0.35 | 69.1 m | 10.8 m | 2.7 m | 2.1 m |
| 0.40 | 12.7 m | 9.8 m | 3.6 m | 2.1 m |
| 0.50 | 12.1 m | 9.8 m | 3.6 m | 2.1 m |

Fine scan, throttle 0.26-0.38 (`g0-traction-floor.txt`): at g 0.60 the best is 2.7 m (0.29); at g 0.90 the window
0.30-0.33 gives 30.3 / 48.2 / 58.7 / 43.0 m and 0.34 and above drop to 12-14 m.

**Result: no floor in {0.30, 0.35, 0.40} covers 30 m in 30 s at g 0.60 (best 2.3 m); the requirement of the
contract cannot be met by a constant ceiling.** Mechanism (trace): at throttle >= 0.30 in gear 1 the rear wheels spin
to slip ratio 12-13 (spin 70 rad/s) at v about 0; the rear force settles at about 1100 N per wheel, the car does
not move; at <= 0.25 the torque is below the gravel resistance and the car does not move either. The usable
throttle window is only about 0.30-0.33 and only at g >= 0.9; the contract's hand estimate (0.30 gives 1285 Nm) does
not hold in the simulator. The ceiling law of 3.4 (falls 0.02 per tick above 3 m/s slip speed) cannot help: it is
floored at 0.30 and slip speed here is 25-30 m/s. Clutch 0, 0.3, 0.6 and gear 2 behave the same or worse.

This is not one of the listed D1 outcomes and the contract states no fallback, so the work stops here (brief:
"an outcome the contract does not cover: stop, commit the evidence, report"). The Opus question: a constant floor
cannot unstick a car at low g; does the unstick instead need a slip-regulating throttle (hold rear slip near the
tyre peak, about 0.1-0.2, and not a ceiling), or the clutch as torque limiter, or relaxing the g 0.60 requirement
to the g of real cases (about 0.93 in D1)?

## What was done besides

- Sections 3.1-3.3 (entry on d_in > 0, Settle/Return regimes, abort, time-gap gate with commit) were implemented and
  unit-tested (U1-U3, 4 old unit tests unmodified and green, the four REJOIN-1 fixtures green, workspace
  `cargo test --release --workspace`: 764 passed, 0 failed, non-ignored goldens unchanged). They are **not**
  committed to the sources: saved as `docs/evidence/rejoin-fix/partial-impl-3.1-3.3.patch` (applies to 3d937bd),
  because a partial semantic change in the frozen crate without the traction part, the fixtures and the races
  is not a coherent state.
- Not done: U4, section 3.4, the fixtures F-TOUCH / F-OFF / F-STRAND / F-RUN / F-DENSE and their old-code runs, and the
  three races. The harness helpers for them are in `crates/sim-core/tests/rejoin_fix_fixtures.rs` (unused set-up code,
  not preregistered).

---

# Update 2026-11-04 (after Amendment 1, section 8): D2, section 8.1, G0' — STOPPED AT G0'

Stop counter: still 0 (no preregistered fixture has run). Work stopped at G0' as section 8.3 requires.

## D2 (read-only force balance, `d2-gravel-force-balance.txt`)

Tyre state of the G0 trace in this file (`probe_gravel_start`, `g0_fine_scan` "g0.60"): wear 0.9, T 30 C, g 0.600.
D2 covers throttle 0.5 and 0.30 at g 1.00, 0.75 (wear 0.7, T 49 C: 0.7516) and 0.60, 15 s each.

- The sum of the four `force_long` does not predict the motion. At g 0.60 and throttle 0.5 the net is +1.3 kN at
  v = 0.000 for the last 5 s; at g 1.00 throttle 0.3 the net is -66 N while v rises at +0.08 m/s^2. So the reported
  tyre forces do not close the balance, at least not in `force_long` alone; pitch is up to +0.10 rad and the car
  yaws at 0.2-0.7 rad/s while `forward_speed` is about 0, with lateral speed up to 1.2 m/s (rear steps out).
- The front tyres carry about -700 N each (about 0.25 x load) in every case at v < 1 m/s, also when they roll
  freely (g 1.00, throttle 0.3: spin 1.6 rad/s = v / r, so the slip velocity is about 0). The rears carry +690 N each
  at throttle 0.3 (no wheelspin) and +1100..1700 N each when they spin (slip ratio 8-13).
- Reading (inferred from `tyre.rs`, not proven): below 2 m/s the force is the stick spring (`LOW_SPEED_BLEND`); its
  displacement integrates the slip velocity and is only clamped to the friction circle, so it keeps a saturated
  force on a tyre with zero slip velocity. That fixes the front drag at about `mu x load` and ties the standstill
  to the spring state, not to the instantaneous wheel speed. This is the "low-speed tyre blend in `sim-vehicle`"
  Amendment 1 named as the open question.

## Section 8.1 implementation (not committed to the sources, see below)

Slip-regulated unstick as specified: `sigma = rear_slip max(v, 2)`, `sigma* = max(0.5, 0.2 v)`, 3-tick tactile delay,
ceiling -0.03 per tick above target and +`r_up` per tick otherwise, range [0.10, 0.50], start 0.25; Unstick after 3 s
at `v < 1` (steer 0, gear 1, clutch 0, throttle = ceiling, brake 1 and no throttle if a perceived car overlaps within
15 m ahead), ends at `v > 3` or 5 s; `|steer| <= 0.5` for the rest of the episode after the first Unstick.
Controls only. Unit tests U4 and an unstick test added; 11 rejoin unit tests pass (4 old ones unmodified).

## G0' (`g0prime.txt`; real Driver, gravel s 2392, 6 m outside, 30 s from release)

| g | start | r_up 0.002 | r_up 0.004 | r_up 0.008 |
|---|---|---|---|---|
| 0.93 | A straight | 59.4 m | 388.2 m | 511.3 m |
| 0.93 | B full lock, rears spinning | 272.6 m | 7.5 m | 80.5 m |
| 0.75 | A straight | **4.7 m** | **9.9 m** | **7.9 m** |
| 0.75 | B full lock, rears spinning | **2.7 m** | **2.8 m** | **3.1 m** |
| 0.60 (report only) | A / B | 2.2 / 1.3 m | 2.4 / 1.4 m | 2.5 / 1.6 m |

(Start B heading at release -13 deg, not 0: the spin-up with full lock yaws the car a little.)

**G0' fails at g 0.75 for every r_up in {0.002, 0.004, 0.008}** (needs >= 30 m). Section 8.3: stop, return to Opus
with D2 and G0'. No other constant was changed. Observation from the g 0.75 start A trace (`g0prime.txt`, last block):
the ceiling climbs from 0.10 to 0.4-0.5 over about 3 s; the rear force reaches +1.3 kN and the car creeps to 0.6-0.9 m/s;
then the regulator sees `sigma > sigma*` (the rears speed up to 8-12 rad/s against v 0.5-0.9 m/s), the ceiling drops to 0.10
within 0.5 s and the rear force turns negative (-250..-470 N, wheels slowed below v / r) while v falls back to 0: a
relaxation cycle of about 7 s with at most 1 m/s reached. Which of the regulator's targets or the spring regime
causes this was not tested further; no tuning beyond `r_up` is allowed.
A decision is also open on the r_up selection: g 0.93 outcomes are not monotone in `r_up` (start B 272 / 7.5 / 80 m).

## State of the sources

The patch of sections 3.1-3.3 plus 8.1 is saved as `docs/evidence/rejoin-fix/partial-impl-3.1-3.3-8.1.patch` (applies to
the commit after this one with `git apply --ignore-whitespace`). The sources of `sim-driver` are at HEAD behaviour
(telemetry getter only). `r_up` in the patch is 0.002 (nothing passed, so none was selected). Not done: fixture
preregistration, F-TOUCH / F-OFF / F-STRAND / F-RUN / F-DENSE, their old-code runs, the races, the workspace run
with the new behaviour.

---

# Update 2026-11-04 (after Amendment 2, section 9): D3, G0'' — STOPPED AT G0'' (goes to the user)

Stop counter: still 0 (no preregistered fixture or race has run). Section 9.4: any G0'' failure goes to the user with 9.3, no further amendment first.

Implementation: sections 3.1-3.3 (patch stands) plus the section 9.2 law exactly: `sigma* = max(2.0, 0.30 v)`, ceiling -0.01 / +0.004 per tick, start 0.25, maximum 0.50, floor 0.32 armed once the ceiling has first reached it in the episode, Unstick ends only at `v > 3 m/s` (no 5 s exit), no `r_up` selection, `|steer| <= 0.5` after Unstick. Controls only. One gap in the text filled by the implementer: before the floor is first reached the lower bound is the old 0.10. Unit tests: 11 rejoin tests pass (4 old unmodified; U4 updated; unstick test updated). Saved as `docs/evidence/rejoin-fix/partial-impl-3.1-3.3-9.2.patch` (diff against HEAD f84b6a2); the sources are restored to HEAD behaviour.

## D3 (`d3-world-force-balance.txt`, report only)

g 0.60, throttle 0.5, gear 1, gravel s 2392, 15 s. Per tick: world-frame sum of the four tyre forces (normal x load + forward x Fx + right x Fy, wheel axes from the body axes and steer angle; contact normal approximated by body up, since the contact frame is not exposed) plus gravity, against `m dv/dt`. Steer is 0 throughout.
At the per-second samples the horizontal gap is 10-39 N against a sum of |tyre forces| of 3.5-4.5 kN (under 1%); `m a` is 18-1041 N, so the balance closes in the world frame, including at v = 0 (no +1.3 kN residual). The worst single-tick gap is 1.4 x the sum of |forces| (single-tick noise from post-step axes and contact-normal approximation), so tick-level closure is not shown. No gap above 10% at the samples. The earlier "+1.3 kN at v = 0" was therefore not a missing force: the sum of `force_long` alone is not the world-frame force balance.

## G0'' (`g0double-prime.txt`, run once)

| g | start | distance in 30 s | final v | peak abs yaw rate |
|---|---|---|---|---|
| 0.93 | A straight | **14.0 m** | 0.32 | 1.79 rad/s |
| 0.93 | B full lock, rears spinning | **5.8 m** | 0.15 | 0.78 |
| 0.75 | A straight | **12.9 m** | 0.01 | 1.40 |
| 0.75 | B full lock, rears spinning | **2.6 m** | 0.05 | 0.65 |
| 0.60 (report only) | A / B | 11.1 / 2.5 m | 0.00 / 0.00 | 1.03 / 0.56 |

**G0'' fails** (need >= 30 m for all four required cells; worst 2.6 m; g 0.93 start A, which reached 388 m in G0' with r_up 0.004, now gives 14.0 m). Per 9.4, stopped: nothing tuned. The question for the user is 9.3: is a car on worn or cold tyres that beaches in gravel an acceptable realistic stoppage closed by a 6B DNF with the car left in place (yes: ship this fix with escape shown only where it passes, which is nowhere in G0'' here; no: a separate Opus gate on `sim-vehicle`)? Note for that decision: with the 9.2 law no required cell passes, so "ship with escape shown only where G0'' passes" currently ships no demonstrated escape.

Not done: fixture preregistration, the five fixtures and their old-code runs, the races, the workspace run with the new behaviour.


---

# Update 2026-11-05 (after Amendment 3, section 10): implementation, preregistration, old-code runs, F-TOUCH — STOPPED (failure 1)

Stop-rule counter: **1** (F-TOUCH, new code, see below). Nothing was tuned. The races were not run (they follow the fixtures).

## Implemented (4192103)

Sections 3.1-3.3 from `partial-impl-3.1-3.3.patch` (`git apply --3way`; no §8/§9 regulator code) plus §10.2/10.3, controls only
(invariant 1), the flag is read-only telemetry (invariant 8, no `VehicleState` write, no DNF classification):

- Gravel is read at the driver's own centre (`track.surface_at`, perceived `s, t`), only while REJOIN is active. Settle (v > 15): throttle 0, brake 0.
  Roll (3 <= v <= 15): gear 1, clutch 0.3, throttle 0.5 below 10 m/s and 0 above, brake 0, bearing-law steer. Low (v < 3): the REJOIN-1 law unchanged, brake 0.
  Crawl (travel < 2 m over the last 10 s, sampled once a second, so the window is 10-11 s): `|steer| <= 0.15`, gear 1, clutch 0, throttle 0.32, brake 0.
  Crawl ends at v >= 3 (Roll) or after 1800 ticks; then Beached if it covered < 10 m or this was the second (or later) Crawl, still on gravel and `d_in > 0.3`.
  Otherwise Low again. Brake exception in every gravel state: a perceived car with `ds > 0`, front gap <= 15 m and lateral overlap lets the Controller's brake through
  (the throttle is zeroed while it brakes). Off gravel: nothing of this fires.
- Beached: latched until the finish (never reset, not by the exit rule): throttle 0, brake 1.0, steer 0, gear 1; `Driver::beached()` returns tick, first-Crawl tick and the
  driver's perceived `g_plan` at the first Crawl (`BeachedInfo`); `Driver::rejoin_crawls()` is also read-only telemetry. The hash feed `rejoin_status()` is unchanged
  (a Beached car keeps `active = true`).
- Choices the text left open: the Crawl trigger needs v < 3 on gravel; the Beached decision is taken at the 30 s expiry only; Roll ignores the traction ceiling; the
  position sample for "travel" is track-plane distance `hypot(signed_delta_s, dt)`. Controller `input.gear` is overridden to 1 in Roll/Crawl/Beached.

Verification: 4 new unit tests (state by surface and speed, Crawl timing + Beached latch, Crawl with progress then a second Crawl, the `d_in` band), 13 rejoin unit tests
(old 4 unmodified, U1-U3 from the patch), `cargo test --release --workspace`: **768 passed, 0 failed**, 137 ignored (previous 764). No golden re-frozen: every
non-ignored golden is bitwise unchanged, so no episode fires in them. The four REJOIN-1 fixtures (`rejoin_fixtures.rs`) are unmodified and green (rerun after the
harness commit: 4 passed). U4 (§8/§9 forms) does not exist any more. Not run: the ignored long goldens (TASK-4-9 R1/R2, task4_4 (b)): they are expected to move only if they
reach an old or new entry; no isolation evidence has been produced.

## Preregistration (76122f0)

Committed before any run: the criteria of §10.4 are in the header and assertions of `crates/sim-core/tests/rejoin_fix_fixtures.rs`; the 6A race runner has the new
criterion 12 (Beached rows, off-track stops > 45 s without the flag, episodes with a wheel > 8 m beyond, Crawl count, flags issued to Beached cars, listed) and the
1b exclusion of Beached cars with the 120 s allowance after a Crawl (R1 reports the <= 6 count). Open choices fixed there: F-TOUCH on the s 330 straight at 50 m/s with the
car placed (not steered) at the stated level, the unobstructed run being the same car on the racing line, S1/S2/BEACH/DENSE released after 192 ticks of full lock and throttle
(the G0' start B), traffic spawning 250 m behind the station. One extra preregistered check beyond the §10.4 pass column: the placed level is held, `|peak body beyond - level| <= 0.10 m`
(a set-up validity check).

## Old code 7e8cb17 (`fixtures-old-7e8cb17.txt`)

Run in a temporary `git worktree` with its own target dir (removed afterwards). The only edits there: the existing read-only `rejoin_telemetry` getter (commit 668acfc) and
two shims, `beached()` always `None` and `rejoin_crawls()` always 0, so that the same harness file compiles. No behaviour switch.

| Fixture | Old-code result | Must fail there? |
|---|---|---|
| F-TOUCH | FAIL: the 1.5 m level starts REJOIN (episodes 1), peak 8.85 m / 6.44 m, speed ratio negative (the car ends up moving backwards) | yes: discriminates |
| F-OFF | FAIL: |psi| 180 deg (spin); peak 4.15 m, wheels back 7.5 s | yes: discriminates |
| F-STRAND S1 (g 0.93) | **PASS**: finished 21.2 s, 0 contacts, stopped 3.9 s | yes: **not discriminating** |
| F-STRAND S2 (g 0.76) | **PASS**: finished 13.8 s, 0 contacts | yes: **not discriminating** |
| F-BEACH (g 0.60) | FAIL, but for a harness reason: finished 19.4 s, never Beached (the criteria demand Beached); old code escapes | yes (by the Beached rows only) |
| F-RUN (g 0.93) | **PASS**: finished 41.5 s, gravel stop 0 s | yes: **not discriminating** |
| F-RUN g 0.76 | PASS (finished 17.8 s, 7 contact ticks) | report |
| F-DENSE | **PASS**: finished 39.9 s, blocked 9.7 s, 2 contact ticks | yes: **not discriminating** |
| F-GRASS | PASS: finished 21.9 s, 0 contacts | control, exempt |

**S1, S2, F-RUN and F-DENSE pass on the old code, and F-BEACH is "failed" there only because the old code escapes where the fixture expects a Beached car.** Under §5/§10.4 these
return to Opus before the new code counts. Reading: the harness start (rest, then 192 ticks of full lock and throttle, then the Driver) does not reproduce the D1/race strand;
the old REJOIN-1 law frees a car from that start even at g 0.60. The race strands came from cars arriving on gravel after a long run on grass (D1: T 98 C, g 0.93, steer
-1.0 at v 0.03 for 234 samples), a state this release does not create.

## New code 4192103 (`fixtures-new-f-touch.txt`): F-TOUCH, failure 1

All the behaviour rows of §10.4 hold at all six levels (episodes 0; speed ratio >= 0.936; all wheels back within 2.3 s). The one FAIL is the preregistered placement check at the
worn 1.5 m level: the car drifted 0.135 m further out after release (peak body 1.635 m against the 1.5 m level, tolerance 0.10 m). Per the stop rule this is failure 1:
the run stopped, the other eight fixtures and the races were **not run** on the new code, nothing was changed. The question for the Opus amendment: whether the
placement check belongs to the pass column (it is not in §10.4's table), and what start reproduces the strand so that S1, S2, F-RUN and F-DENSE discriminate.


---

# Update 2026-11-05 (after Amendment 4, section 11): revised fixtures, old-code runs, new code — STOPPED AT F-OFF (failure 2, goes to the user)

Stop-rule counter: **2** (F-OFF on the new code). Per section 11: "the next failure goes to the user". Nothing was tuned or rerun. Not run on the new code: S1, S2, F-BEACH, F-RUN,
F-DENSE, F-GRASS, the D1 g 0.60 report run, and the three races (R2, mixed, R1). Evidence: `docs/evidence/rejoin-fix/fixtures-old-7e8cb17-s11.txt`, `fixtures-new-s11.txt`.

## Preregistration and one set-up correction

Section 11 fixture definitions were committed in 4bc6dbd before any run: F-TOUCH set-up check at the release tick (+-0.10 m; peak body report only), the D1 pose
(s 2388.65, t -13.68, psi -113 deg, then 20 s of scripted steer -1.0 / throttle 0.34 / clutch 0 / gear 1) for S1 / S2 / F-DENSE, F-BEACH with the braked blocker, the
D1 g 0.60 report-only run. The first old-code attempt (S1, S2, F-DENSE, g 0.60) never placed the pose: the s correction in the placement loop had the wrong sign
(the s error grew each trial, 2.7 m to 1000 m, then panic). No fixture verdict was produced, so the four were run again after fixing that sign (a harness set-up
line, no criterion changed); this is the single verdict run of each. F-BEACH had run validly in the first attempt and was not rerun.
The pose reproduces D1: after 20 s of scripted controls v is 0.000 and travel 0.02-0.05 m (the static fixed point).

## Old code 7e8cb17 (shared harness file, getter and shims as before, no behaviour switch)

| Fixture | Old-code result | Discriminates? |
|---|---|---|
| F-TOUCH (earlier run) | FAIL: the 1.5 m level starts REJOIN, peak 8.85 / 6.44 m | yes; counts as passed on the new code (11.1) |
| F-OFF (earlier run) | FAIL: spin 180 deg, peak 4.15 m | yes |
| S1, D1 pose, g 0.93 | FAIL: never finished (130 s stopped on gravel, 1 episode, peak beyond 10.6 m) | **yes** |
| S2, D1 pose, g 0.76 | FAIL: never finished, not Beached (stopped 105 s, blocked 66 s) | **yes** |
| F-BEACH (blocker, g 0.93) | FAIL as required: never Beached, throttle 0.00, brake 0.40 at the end, 119.6 s stopped; traffic-ratio row also failed (only 7 of 8 traffic cars had a pass speed in both runs) | yes |
| F-DENSE, D1 pose | FAIL: never finished (175 s stopped, blocked 36.3 s, 0 contacts) | **yes** |
| F-RUN (earlier run) | PASS (41.5 s, no gravel stop) | **no: non-discriminating**, regression check |
| F-RUN g 0.76 (earlier run) | PASS (7 contact ticks) | report |
| D1 pose g 0.60 | report: never finished, stopped 120 s | report |
| F-GRASS (earlier run) | PASS | control |

S1, S2, F-DENSE and F-BEACH discriminate (the old code stays on the D1 pose); only F-RUN does not.

## New code 4192103 (one run each, order of 11.5)

| Step | Result |
|---|---|
| F0 (4 REJOIN-1 fixtures) | 4 passed |
| F-TOUCH | counts as passed (11.1), not rerun |
| F-OFF | **FAIL**: |psi| max 142 deg (limit 45), peak beyond 19.46 m (limit 8), 2 episodes, all wheels back at 1.5 s, 0 contacts. The old code gave spin 180 deg, peak 4.15 m: the new code is worse on peak |
| S1, S2, F-BEACH, F-RUN, F-DENSE, F-GRASS | **not run** (stop at the first failure) |
| Races R2, mixed, R1 | **not run** |

The stranding fixtures therefore have no new-code result, and the Beached count and the races are unmeasured.
No cause was established and no telemetry was gathered: the stop rule forbids a further run before the user's decision. The question for the user is how to treat F-OFF, whose behaviour rows the new code fails (the same F-OFF row that the old code also fails, with a smaller peak).

## State

Workspace tests: `cargo test --release --workspace` 768 passed, 0 failed, 140 ignored (goldens unchanged). No production source changed since 4192103. Remaining for the next gate: the user's decision, then
the rest of the order of 11.5.


---

# Update 2026-11-05 (the user's option 1 after failure 2): F-OFF cause and the rest of the runs, INFORMATIONAL

These runs were asked for by the user ("1で進めて") **for information only**. They do not reopen the stopped verdict: the stop-rule counter stays at 2, the fix is still unaccepted, no criterion or constant was changed, no production source changed (still 4192103).
Evidence: `docs/evidence/rejoin-fix/informational/`. The only code added is two report-only probes in `rejoin_fix_fixtures.rs` (`probe_f_off_trace`, `probe_f_off_control`).
Old-code comparisons used a temporary worktree at `4192103^` with two inert shims (`beached()` = None, `rejoin_crawls()` = 0), removed afterwards.

## F-OFF: cause

**The failure is a second, separate excursion about 1270 m after the placement. It is a worn-tyre run-wide at the corner near s 3323, which also happens to a car never placed off track, on both old and new code. The placement recovery itself is within every F-OFF limit on the new code.**

| F-OFF run, worn tyres (g 0.86) | New code | Old code |
|---|---|---|
| Placement episode: peak beyond | **2.34 m** | 4.15 m |
| Placement episode: \|psi\| max | **22 deg** | 180 deg (spin, stops near s 2164, faces backwards) |
| Placement episode: all wheels back | **about 1.5 s** | 7.5 s |
| Position at 31 s | past s 3300 (episode 2) | s 2732, so it does not reach s 3323 by then |
| Whole-window score | 19.46 m, 142 deg: fails | 4.15 m, 180 deg: fails |

Evidence (`f-off-trace-worn.txt`, `f-off-trace-worn-old.txt`, `f-off-control-new.txt`, `f-off-control-old.txt`):

- Trace, new code: episode 1 ends by the abort at about 1 s, and before 26 s the maxima are 2.34 m and 22 deg. Then the ordinary driver (no REJOIN) brakes from s about 3182 at 58.5 m/s; front usage is 0.96-1.00, front slip grows to 24-31 deg at steer -0.8 to -0.95, and the car runs wide over the kerb at 15 m/s and reaches grass at 12.8 m/s. Episode 2 starts at 28.27 s (s 3333.6). The 19.46 m and 142 deg come from this episode.
- Control, racing line from s 2110, 27 m/s, same worn tyres, never placed off: first wheel out at tick 1486, s 3323.6, 16.8 m/s, on **both** codes (same tick and values). Peak 20.97 m and 126 deg on the new code, 20.10 m and 132 deg on the old.
- Fresh tyres (F-OFF trace on the new code; racing line on both codes): no second excursion. Racing line from s 2900 at 50 m/s with worn tyres: stays on, on both codes. So this corner is marginal at g 0.86 and depends on the arrival, not on REJOIN.
- Episode 2's depth: below 15 m/s REJOIN uses the REJOIN-1 low-speed law. Steer is full lock towards the track with the fronts saturated, and speed holds about 9.4 m/s at the 10 m/s cap while the car slides outwards from 4.8 m to about 18 m. The control reaches about the same depth on both codes (20.10 vs 20.97 m). This law is why the excursion gets deep; it is not new in this fix.

Reading: F-OFF scores the whole 35 s window, so it charges the new code for reaching a corner that the old code's spin did not reach in time. This is a reading of the fixture, not a changed verdict. The worn-tyre run-wide and the deep low-speed slide are real behaviour and are still open.

## Remaining fixtures on the new code (`fixtures-new-remaining.txt`)

| Fixture | Old | New | Note |
|---|---|---|---|
| S1, D1 pose, g 0.93 | FAIL: stays 130 s, never finished | **FAIL**: Beached at 41 s, 0 contacts | No escape; the pose points away from the track. Stops at brake 1.0 |
| S2, D1 pose, g 0.76 | FAIL: stays 105 s | Beached at 41 s, 0 contacts. **Prints FAIL** | Meets the contract (11.4, "finished, or Beached"). The harness also checks "finished" on its own line, a harness error against the text. Left as is |
| F-BEACH | FAIL as required | Every Beached row passes, 0 contacts; **prints FAIL** on the traffic row | Ratio 0.998, but only 6 of 8 cars have a pass speed in both runs (the check needs 8) |
| F-RUN g 0.93 | PASS, 41.5 s | **PASS**, 41.5 s | Blocked longest 7.4 s against 17.0 s |
| F-RUN g 0.76 (report) | PASS, 17.8 s, 7 contact ticks, peak 33.62 m | **FAIL (slower)**: stopped on gravel 63.6 s, 2 Crawls, neither finished nor Beached by the end of the window; 0 contacts, peak 10.52 m | Regression in time |
| F-DENSE, D1 pose | FAIL: stays 175 s | **FAIL**: Beached at 41 s; blocked 16.1 s (<= 45 s), 0 contacts | No escape |
| F-GRASS (control, g 0.76) | PASS, 21.9 s, peak 32.47 m | **FAIL (slower)**: 74.0 s against the 60 s limit, 2 Crawls, gravel stop 13.4 s; 0 contacts, peak 15.49 m | Regression in time |
| D1 pose g 0.60 (report) | stays 120 s | Beached at 41 s | |

Cause of the F-GRASS and F-RUN g 0.76 regressions: **not investigated.** Both go through Crawl, which is new gravel-law code.

## Races on the new code (once each, `race-pb2_6a_*.txt`, dir `target/pb2-accept-rejoin-new`)

Old = 6A run 2 (`docs/evidence/phase-6a/run2/races-summary.txt`).

| | R2 old | R2 new | mixed old | mixed new | R1 old | R1 new |
|---|---|---|---|---|---|---|
| Digest | 0x1714c21937208ddd | 0xe271ab2fdbc6b833 | 0x1bf9dce82eceae8e | 0x8b0c3db5910ed855 | 0x74c72fee222dd796 | 0x478ff3e96120dc34 |
| **Cars left off track at the finish (open)** | 0 | **0** | 1 | **0** | 3 | **0** |
| Beached cars / Crawls | - | 0 / 0 | - | 0 / 0 | - | 0 / 0 |
| Excursion episodes (> 60 s) | 2 (0) | 2 (0) | 3 (2) | 1 (0) | 23 (5) | 0 (0) |
| Car-ticks > 1 m beyond | 1821 | 1421 | 86437 | 15 | 191957 | 0 |
| Worst lap | 113.0 s | 108.9 s | 167.5 s | 96.0 s | 294.4 s | 95.2 s |
| Blue flags | 0 | 0 | 5 | 0 | 203 | 0 |
| Rear-end contact ticks | 0 | 0 | 0 | 0 | 4 | 0 |
| Peak tyre T | 113.5 C | 113.5 C | 113.1 C | 113.1 C | 143.8 C | 113.3 C |
| All race criteria (1a, 1b, 12, 2-5) | pass | **pass** | 1b, 4 fail | **pass** | 1b, 2, 4 fail | **pass** |

(Criterion 12 did not exist in run 2.)

**Stranded cars: 4 on the old code (3 in R1, 1 in mixed), 0 on the new code.** Mixed shows the mechanism: car 22 has the same onset as the old code (tick 132153, s 2070.8), but the excursion lasts 0.7 s with a worst 1.06 m, where the old code took 27.3 s and then stranded the car for the remaining 1355 s. No car ever reached Crawl or Beached, so stranding fell because cars no longer get thrown into the gravel. **The gravel law was not exercised in any race, so its escape remains undemonstrated.**

Limits of this evidence:
- One seed per race. R1's 0 episodes against 23 is large, but the first divergence in R1 was not traced, and the R1 thermal runaway seen in run 2 (143.8 C) is absent here. That is consistent with REJOIN spins being its source, but this was not proven.
- The old baseline is 6A run 2. Between it and 4192103, production also changed in a85c417 (audit findings) and 668acfc (read-only getter). Section 4's R2 isolation evidence was not produced. R2's and mixed's first onsets match, so a large effect from a85c417 is unlikely, but it is not excluded.
- R2's car 21 excursion at s 3263 is deep on both codes (27.3 m old, 25.4 m new, about 22 s): the same corner region as F-OFF's second excursion.
- Not run: the ignored long goldens (TASK-4-9 R1/R2, task4_4 (b)). Opus audit not done.

## Keep or revert: what the evidence favours

**It favours keeping the fix, at least its entry and Settle parts (sections 3.1-3.3).** Races: 4 stranded to 0, with no criterion worse. F-OFF, the failure that stopped the work, is not caused by the fix, and the placement recovery is much better than on the old code. F-TOUCH: the old code turned a 1.5 m touch into 8.85 m.

**The gravel law (section 10) is not supported by the same evidence.** It never fired in a race. In fixtures its benefit is a defined end (Beached at 41 s, stopped at brake 1.0) instead of a car stuck indefinitely, but it shows no escape from the D1 pose and is slower than the old code in F-GRASS and F-RUN g 0.76. Beached is what the 6B DNF needs, by the user's decision. Those two regressions need a look before acceptance.

Formal status: stopped, unaccepted, no audit. Any acceptance needs a decision on F-OFF's scoring window, the two harness rows (S2, F-BEACH) and the regressions, by Opus or the user.


---

# Update 2026-11-05 (Amendment 5, section 12): acceptance after the user's "keep the fix"

**Result: ACCEPTED WITH NOTES, conditional on the user's decision on S1 and F-DENSE (section 12.8). Plain ACCEPTED is not available:** two rows stay failed and rows were relaxed after results were seen. Audit: APPROVED WITH NOTES, no code blockers.
The user's decision to keep the fix did not pre-approve any relaxation; every changed row is labelled below. Stop-rule counter stays at 2; nothing in this update hit it.
Final code: 80ca278. Preregistration: 78199ef. Evidence: `docs/evidence/rejoin-fix/acceptance/`, and the traces in `informational/`.

## Cause of the two time regressions

**Roll ignored the traction ceiling** (implementer's reading of 10.2). Old and new traces match until the first Roll tick. Then Roll held throttle 0.5 with the ceiling at 0.05 and rear slip 1.5-6, the car lost lateral grip and spun (F-GRASS psi 161 deg, v -5.3 m/s; F-RUN g 0.76 psi -153 deg), stopped, and went into Crawl.
One-variable experiment in a temporary worktree: `min(0.5, throttle_cap)` gave F-GRASS 18.2 s and F-RUN g 0.76 17.7 s.
The same probe found a contract hole: F-RUN g 0.76 over 240 s had 8 Crawls and 223.7 s stopped at `d_in` -0.72, with no Beached flag, because Beached needed `d_in > 0.3`.

## Production changes (Opus gate, section 12.4, exactly these two)

- `roll_throttle`: 0.5 limited by the ceiling below 10 m/s, 0 above.
- Beached: a second Crawl that covered under 10 m beaches at any `d_in`. Every earlier Beached case stays.

Workspace on 80ca278: 769 passed, 0 failed, 145 ignored. No golden re-frozen.

## Fixtures on the final code (`fixtures-final.txt`)

Not blind: F-GRASS, F-RUN g 0.76, F-RUN g 0.93, S1 and S2 ran exploratorily with the Roll change first.

| Fixture | Result | Label |
|---|---|---|
| F0 (4 REJOIN-1) | PASS | unchanged |
| F-TOUCH | PASS, six levels, episodes 0, speed ratio >= 0.936 | unchanged |
| F-OFF | **FAIL on the preregistered 35 s window (19.46 m at s 3350.7, 142 deg), PASS on the 20 s window (2.34 m, 22 deg)** | **RELAXED after the run** |
| S1 | **FAIL**: no escape, Beached at 41 s, 0 contacts | FAIL stays |
| F-DENSE | **FAIL**: Beached at 41 s; blocked 16.1 s and 0 contacts hold | FAIL stays |
| S2 | PASS, outcome Beached at 41 s, not an escape | CORRECTED (harness line contradicted 11.4) |
| F-BEACH | PASS, 7 cars judged, worst ratio 0.907 (car 3 excluded, below) | CORRECTED |
| F-RUN g 0.93 | PASS, 41.5 s | unchanged, non-discriminating |
| F-RUN g 0.76 | PASS, 17.7 s, peak before finished 10.52 m (limit 12), 0 contacts | TIGHTENED |
| F-GRASS | PASS, 18.2 s, 0 contacts | unchanged |
| F-EDGE | **no verdict**: the pose did not place in 10 trials, before or after the change | new; 12.4 (b) rests on its unit test only |
| D1 pose g 0.60 | report: Beached at 41 s | report |

Whole-run peaks without a limit, both after the finish: F-RUN g 0.76 47.64 m at s 3331.9 (51.2 s, episode 2, the same corner as F-OFF's second excursion), F-GRASS 23.11 m at s 2474.6 (24.9 s, episode 2).

## Races on the final code (one each)

| | R2 old → final | mixed old → final | R1 old → final |
|---|---|---|---|
| Digest (final) | 0xe271ab2fdbc6b833 | 0x8b0c3db5910ed855 | 0x478ff3e96120dc34 |
| Cars left off track at the finish | 0 → 0 | 1 → 0 | 3 → 0 |
| Excursion episodes (> 60 s) | 2 (0) → 2 (0) | 3 (2) → 1 (0) | 23 (5) → 0 (0) |
| Car-ticks > 1 m beyond | 1821 → 1421 | 86437 → 15 | 191957 → 0 |
| Worst lap | 113.0 → 108.9 s | 167.5 → 96.0 s | 294.4 → 95.2 s |
| Blue flags | 0 → 0 | 5 → 0 | 203 → 0 |
| Beached / Crawls | 0 / 0 | 0 / 0 | 0 / 0 |
| Criteria 1a, 1b, 12, 2-5 (final) | all pass | all pass | all pass |

- Digests equal the pre-change informational runs, so **Roll and the Beached change did not act in any race**: these runs say nothing about them.
- Old is now measured at `4192103^`, not only taken from run 2: it reproduces all three run-2 digests exactly, so a85c417 did not move the races. That earlier caveat is closed.
- On the old code R2 fails row 12 with 2 episodes over 8 m; the final code has 1, which is at the limit.
- R1's first old entry is car 22 at tick 115450, and the old run has 21 entries. The final R1 has 0 episodes. That R1's collapse in run 2 came from REJOIN is supported by this but was not traced tick by tick. One seed per race.

## Section 4 evidence (`section4-isolation-final.txt`, `t49-*.txt`)

- **R2 isolation, final against old:** car state hashes (position, velocity, orientation) identical at every 60-tick sample through tick 133380. First entry disagreement: car 21, tick 133428 old, 133435 new. First differing sample: tick 133440, only car 21. Limits: ticks 133381-133427 are not sampled, R2 only.
- **task4_4 (b):** a normal test, not ignored, passes unchanged (`0xde6bff3a5d18662b`). The earlier note calling it ignored and stale was wrong.
- **TASK-4-9 R1/R2:** the registered runs cannot run (stale source-hash lock, since before this work); not unlocked or re-registered. **Substitute only:** `probe_rejoin_t49_digests` gives the same digests on old and final (r1 `0x78c8279932d1ed9c`, r2 `0x3a3cf58ca5119ea8`). No re-freeze needed. Both differ from the registered values, as already known.

## Opus audit: APPROVED WITH NOTES

Both changes match 12.4. Controls only, no RNG, no state write. A stuck car on gravel is bounded at about 71 s. The Beached latch survives abort and exit.

| Severity | Finding | Disposition |
|---|---|---|
| Medium | F-BEACH's pass excludes car 3, which passed the station at 35.80 m/s, and the harness printed only the with-cars state | **Fixed and checked** (test-side print, one rerun, `f-beach-audit-rerun.txt`, verdict unchanged). Car 3 spawns at s about 1842 at 50 m/s and leaves the track at 1.5 s **in both runs**, so 480 m before the obstacle. In the run with cars it rejoins and passes at 35.8 m/s at full throttle, accelerating out of its own rejoin (18.5 to 35.3 m/s over 3 s); in the baseline it is still on grass at 120 s. The obstacle did not cause it |
| Low | Abort has no hysteresis: a car at `d_in` about 0 above 15 m/s can alternate lift and full throttle, each a new episode. Matches 3.2; races show none | Note |
| Low | 12.4 (b) has unit evidence only; F-EDGE panics in placement, never reaching its set-up message, so rc 101 means no verdict | Note |

## Open

For the user:
1. **S1 and F-DENSE fail**: no escape from the D1 pose at any g, the car ends Beached. Accept with these two failed rows, or not.
2. **Relaxed:** F-OFF's window (after the run) and the Beached `d_in` race row, on top of section 10.4's relaxation.
3. Limits: the gravel law's escape is undemonstrated (Crawl has freed no car in any accepted run), exploratory runs were not blind, one seed per race, F-RUN is non-discriminating, TASK-4-9 by substitute.

Open behaviour, not fixed here:
- **Deep low-speed slide:** full lock with saturated fronts holding about 9.4 m/s, sliding outwards; R2 car 21 reaches 25.4 m. About equal on both codes. Candidate task.
- **Worn-tyre run-wide at s about 3323:** ordinary driver, the same on both codes; accepted as an incident.
- **New observation:** F-BEACH's baseline car 3 is still on grass at t -254 m after 120 s. It starts from a fixture spawn at 50 m/s before a corner, and no race shows it. Not investigated on the old code. It belongs with the deep slide task.

## Closure (2026-11-05, user decision)

**REJOIN fix: ACCEPTED WITH NOTES.** The user's words, relayed by the lead session: "確定して6Bへ". This closes the condition in section 12.8.

The user was told before deciding that S1 and F-DENSE stay failed, that F-OFF's window and the Beached `d_in` race row were relaxed after results, that the gravel escape is undemonstrated, that Roll and the Beached change did not act in any race, that TASK-4-9 is by substitute only, and that fixing the escape first would need a new Opus design.

The decision covers exactly those S1 and F-DENSE failed rows. **They stay failed, and the relaxed rows stay relaxed; the table above is not rewritten.** The deep low-speed slide stays open in TODO.


## Amendment 6 (2026-11-18): the deep low-speed slide

See `rejoin-fix.md` sections 13.1-13.5. Rule (b) was kept: far off (more than 30 m), the bearing is taken in the world. Rule (a) was withdrawn after run 1, where it failed F-RUN and F-RUN g 0.76.

Run 2, against the same fixtures on the code before:
- F-BEACH: PASS, with the new baseline row (traffic car 3 used to end 254 m out on grass);
- F-STRAND S2: PASS (FAIL before);
- F-RUN g 0.76: its late episode is shallower, 38.99 m against 47.64 m;
- F-OFF: bit-identical (35 s window: 19.46 m, 142 deg; the spin stays a known limit);
- everything else unchanged (S1 and F-DENSE stay failed as accepted; F-EDGE still gives no verdict).

Checks:
- Workspace 912 passed, 0 failed.
- The 25 races of acceptance design 2 are bit-identical to the run before, and the run gives RUN PASS. Session equivalence 0xe928535caac4a0de.
- Independent Opus audit: APPROVED WITH NOTES. The notes: the bearing steps a little at the 30 m switch, the frame is that of the projected station, and one formatting nit, which is fixed.
