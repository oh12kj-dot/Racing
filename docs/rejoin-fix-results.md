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
