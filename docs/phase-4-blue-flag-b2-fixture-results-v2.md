# TASK-4-8 B2 scenario fixture results v2

2026-10-24. First and only run of the 11 preregistered v2 fixtures
(`crates/sim-core/tests/blue_flag_b2/spec_v2.rs`, committed alone as e089303 before any
closed-loop run with the Amendment 2 rules) on the Amendment 2 state machine (448ea2d).
No seed, station, warm-up, duration, fault window or predicate was changed after the run,
and nothing was retried. Contract: [B2 hybrid contract](phase-4-blue-flag-b2-hybrid.md)
(Amendment 2). Run 1 ([v1 results](phase-4-blue-flag-b2-fixture-results.md)) is kept as it
is and is not merged with this document.

**Result: 1 of 11 fixtures passes (#11, `ACCEPTED_BY_TEST (ADR-0008)`, which is not a
proof). 10 fail. No episode started in any fixture, so no Outward, Hold or Return was
exercised in the closed loop, and the passer-exemption telemetry has no Hold to observe.
The failures are reported, not tuned.**

Reproduce: `cargo test --release -p sim-core --test blue_flag_b2_fixtures_v2 -- --include-ignored --nocapture`.
The ten failing tests are `#[ignore]`d with their reason, so the workspace stays green.
Evidence logs (delivery state, state transitions, per-second positions and gap/closing
from delivery, final counters, monitors, digest): `target/blue-flag-b2-fixtures-v2/NN_name.log`
and `run_output.txt`.

## What was implemented (448ea2d)

- Initiation (Amendment 2, items 1 and 2), in this order after the existing checks:
  `Deferred(LowSpeed)` (ego or passer snapshot speed below 15 m/s), `Pending(PasserNotClosing)`
  (closing speed below 0.5 m/s), the same Pending when the time to contact
  `(gap - sum of projected half lengths - 10 m) / closing` exceeds `L_out / v + 2 s`
  (also counted in `ttc_waits`; the amendment names no reason for this wait), then the side,
  then `Deferred(Geometry)` unless the constant-offset gate G holds over
  `L_out + d_hold + L_ret + 5 m` with `d_hold = v_cap (gap + sum of half lengths + 10 m + 20 m) / (v_passer - v_cap)`,
  `v_cap = 0.90 v`, then gate T.
- Return deadline (item 3): the hold gate G over `L_ret + 5 m` failing is exactly `s >= s_dead`.
  From there the Return starts when the return path passes G and gate T **without** the passer
  exemption (`deadline_returns`); otherwise the Hold continues (cap 0.80, `HoldGeometryLimited`)
  only while the passer overlaps longitudinally within the sum of the half lengths plus 10 m;
  with no overlap the Return is forced (`forced_returns`) and gate T no longer hands it back
  to a settling hold.
- Telemetry (item 4): Hold ticks with and without the passer exemption and their toggles
  (`hold_exempt_ticks`, `hold_not_exempt_ticks`, `hold_exempt_toggles`). No hysteresis.
- No-signal behaviour is bitwise unchanged (goldens, and the flag-free digest of fixture 11
  equals the value recorded at 03b6504 for this configuration).

## Per-fixture verdicts

Reason order of the counters: PerceptionDelay, Stale, AvoidanceActive, Coverage, Blocked,
Geometry, NoSide, PathBusy, PasserNotBehind, ReturnBlocked, HoldGeometryLimited,
SettlingUnavailable, PasserNotClosing, LowSpeed (ticks). All delivery preconditions held
(gap 52 to 59 m, speeds above 15 m/s). In every run `episodes_started` and
`episodes_completed` are 0, and `deadline_returns`, `forced_returns`, `hold_*_ticks`,
`hold_exempt_toggles` are 0 (no Hold was ever reached); contact ticks, reference-projection
non-convergence, non-finite states, recoveries and teleports are 0. "wheel nc" is the monitor
"a wheel-contact projection did not converge (`|g| > 1e-9`, 8 iterations)", which is a stop
condition.

| # | Fixture | Verdict | Delivery state (gap, closing) | Key events | Counters (ticks) | Stop / monitors |
|---|---|---|---|---|---|---|
| 1 | ordinary two-car lapping | FAIL (stop) | 56.4 m, +1.05 m/s | Pending(PasserNotClosing) from 25.85 s (closing 1.0 to 1.8 m/s, gap 55 to 44 m); NoSide 287 ticks over the run; Geometry at 34.72 s (corner entry, closing 5.2 m/s, time to contact passed, window too short); hairpin from 41 s | 15,0,0,0,0,6,287,0,0,0,0,0,871,0; ttc_waits 548 | wheel nc 1 at tick 2678 (yielder at the hairpin, s = 3299 m) |
| 2 | occupied yield lane | FAIL (stop; outcome Blocked observed) | 58.8 m, +0.92 | Blocked 44 ticks at 35.48 s (corner entry, passer 29 m behind), Geometry 73 | 15,0,0,0,44,73,285,0,0,0,0,0,810,0; ttc_waits 482 | wheel nc 1 at tick 2726 |
| 3 | speed-only Avoidance during outward | FAIL (outcome) | 56.1 m, +1.05 | Deferred(AvoidanceActive) from 33.02 s; the yielder stops behind the hazard (s = 3173, v = 0) from 49.9 s; 6 episodes missed as the flag is released and re-issued | 84,0,1343,0,0,0,37,0,0,0,0,0,429,0; ttc_waits 429 | no stop; ran 90 s |
| 4 | lateral hazard during hold | FAIL (stop) | 57.8 m, +1.03 | as fixture 1; no Hold reached | 15,0,0,0,0,9,292,0,0,0,0,0,862,0; ttc_waits 550 | wheel nc 1 at tick 2677 |
| 5 | blocked return (late release 480 ticks) | FAIL (stop) | 56.0 m, +0.99 | as fixture 1; the late release is never reached | 15,0,0,0,0,0,290,0,0,0,0,0,873,0; ttc_waits 547 | wheel nc 1 at tick 2677 |
| 6 | unsuitable geometry | FAIL (stop; outcome Geometry observed) | 56.0 m, +24.25 | Geometry 1 tick at 25.68 s (hairpin braking zone, time to contact 1.6 s, window too short), then NoSide | 15,0,0,0,0,1,76,0,0,0,0,0,0,0; ttc_waits 0 | wheel nc 1 at tick 1591 (hairpin, s = 3307 m) |
| 7 | two candidate passers | FAIL (stop) | 55.7 m, +1.06 | latched nothing; as fixture 1 | 15,0,0,0,0,0,293,0,0,0,0,0,872,0; ttc_waits 571 | wheel nc 1 at tick 2679 |
| 8 | start/finish wrap | FAIL (outcome) | 52.3 m, **-2.03** | closing negative at delivery (the passer slower), Pending(PasserNotClosing) / NoSide / Geometry for 90 s across the seam and the first corners; no Outward | 15,0,0,0,0,97,989,0,0,0,0,0,2799,0; ttc_waits 668 | no stop; ran 90 s |
| 9 | stale or replaced signal | FAIL (stop; outcome observed) | 58.4 m, +0.92 | Pending, Deferred(Stale) 30 ticks, Idle; episode missed 1; the identity is never resumed | 5,30,0,0,0,0,0,0,0,0,0,0,0,0; missed 1 | wheel nc 1 at tick 2679 |
| 10 | repeated run, bitwise | FAIL (stop; repeat equal) | as #1 | the two runs of #1 have equal digest `0xeb510ca9423a824b`, tick count and status | as #1 | wheel nc 1 at tick 2678 |
| 11 | flag-free baseline, bitwise | PASS `ACCEPTED_BY_TEST (ADR-0008)` | n/a | digest `0x2c948728897a46db` equals the value recorded at 03b6504, from the minimal flag-free runner and from the full runner with the authority computed and nothing delivered | no yielding state | none |

Fixtures 2, 6 and 9 observed their registered outcome (Blocked, Geometry, Stale and a missed
episode) but are failures because the preregistered rule "all predicates also require no
stop condition" applies; they are not passes.

## Passer-exemption toggles (Amendment 2, item 4)

Not measurable: the exemption is observed only on Hold ticks, and no fixture reached a Hold
(`hold_exempt_ticks = hold_not_exempt_ticks = hold_exempt_toggles = 0` everywhere). The
run 1 explanation (exemption flicker in Hold) therefore remains unmeasured. The unit
harness shows a steady exemption (0 toggles) for an ordinary episode with a passer in a
fixed lane.

## What the runs show

1. **Amendment 2 keeps the car out of trouble and also out of the maneuver.** In every
   fixture the machine waited: 429 to 2,799 ticks of `Pending(PasserNotClosing)`, of which
   429 to 668 ticks were pure time-to-contact waits (the closing speed was already above
   0.5 m/s). The two AIs follow each other: on the 2,430 m to 3,200 m straight the passer
   closes at 1.0 to 1.8 m/s and then follows at 44 to 54 m (the time to contact is about
   20 s against a limit of about 4 s), the closing speed turns negative when the yielder
   accelerates out of corners. The first realistic closing (5 to 13 m/s) happens at corner
   entries (2,850 m to 2,950 m and the hairpin), where the time-to-contact condition passes
   and the next gate rejects (`Geometry` 1 to 97 ticks, `Blocked` 44 ticks in fixture 2).
2. **The time-to-contact condition and gate T exclude each other for slow closing speeds.**
   Exploratory sweep in the yielding unit harness (not committed; ego 45 m/s on the straight,
   passer at constant speed, gap swept in 5 m steps from 10 to 140 m, first of Outward or a
   deferral within 90 ticks): at closing 1, 2, 3 and 5 m/s no gap initiates (small gaps
   are Blocked or Geometry deferrals, larger ones are time-to-contact waits; the boundary
   is gap 25 m at 1 m/s, 30 m at 2, 35 m at 3, 45 m at 5); at 8 m/s no gap initiates
   either; Outward starts only at 12 m/s (gaps 65 to 80 m), 15 m/s (70 to 100 m) and
   20 m/s (80 to 130 m). With the contract's uncertainty `U_s(t) = 1/2 * 9.81 * t^2`, gate T
   finds the approaching passer inside the longitudinal box while the ego is still inside
   the pass corridor unless `gap > about 30 m + 1.5 s * closing`, whereas the time-to-contact
   condition needs `gap <= 14.8 m + closing * (L_out / v + 2 s)`. For closing speeds of
   2 to 6 m/s (the lapping regime the amendment targets) the two intervals do not
   intersect. This is an analytic observation backed by the sweep, not a tuning proposal.
3. **Hairpin monitor stop independent of yielding.** Seven fixtures stop at tick 2677 to
   2726 (fixture 6 at 1591) because a wheel-contact projection of the yielder does not
   converge within 8 iterations (the inner front-left wheel at the hairpin, s about 3,300 m,
   v about 17 m/s). A flag-free diagnostic run of fixture 1 (no signal delivered; scratch
   test, not committed) shows the same: 211 non-converged wheel samples, first at tick 2678,
   car 1, FrontLeft, s = 3,307.9 m, 8 iterations. The monitor window (from delivery to the
   conclusion of an episode) never closes when no episode starts, so every run that reaches
   the hairpin stops. Run 1 never reached the hairpin.
4. **`NoSide` is frequent** (37 to 989 ticks): on the stretches where the reference line is
   moving across the track the passer corridor cannot be cleared on either side inside the
   limits (a deferral reason that run 1 never reported). It is unchanged code; it is only
   reached now because the closing condition passes.
5. **Fixture 8** delivers a flag to a passer that is slower than the yielder (closing
   -2.03 m/s at delivery) and never gets a closing passer within the 90 s; the S/F wrap was
   not exercised.
6. **The deadline and forced-return paths were exercised only in unit tests**
   (`deadline_returns`, `forced_returns`, overlap hold, no handback of a forced return).
   A forced return is started where the end of the window is within `L_ret + 5 m`, and
   it can start where the return path itself fails G (exploration in the unit harness, ego 35 m/s: a
   deadline return at 960 m, a forced return at 990 m).

## Interpretations and additions (not tuned from outcomes)

- `Sigma lengths` is the sum of the projected half lengths. The 20 m release clearance is a
  constant in the Driver (the authority value of the contract table).
- The time-to-contact wait has no reason in the amendment; it is `Pending(PasserNotClosing)`
  plus the `ttc_waits` counter.
- The check order is LowSpeed, closing, side, time to contact, window, gate T. The window
  check replaces the old "outward path plus 5 m" G check (it contains it).
- A forced return (no overlap, gate T without the exemption fails) is not handed back to a
  settling hold by gate T; the amendment does not say what happens in this case.
- v1 fixtures 2 and 4 passed at 245d9cb but start from rest, outside the Amendment 2 regime;
  they are now `#[ignore]`d as superseded. `blue_flag_transport.rs`
  `refreshed_signals_reach_the_state_machine_deterministically` now expects a deferring
  machine to leave the no-signal trace unchanged (the cars start from rest) and checks that
  the signal reached the machine through its counters.

## Open questions for the Opus disposition

- The time-to-contact condition against gate T's quadratic uncertainty (finding 2): does
  the amendment intend a closing regime of 10 m/s or more, or should one of the two bounds
  change? Without a change the lapping fixtures cannot start an episode.
- The monitor window when no episode starts, and the hairpin projection non-convergence
  (finding 3): whether the monitor tolerates `iterations == 8` or the fixtures must avoid
  the hairpin. This is a fixtures v3 / monitor question, not a state-machine one.
- What the machine should do at the deadline when the return path is also infeasible, and
  whether a forced return that gate T would refuse is acceptable.
- Whether `NoSide` on moving-line stretches needs a rule (a candidate that clears the corridor
  with a smaller body clearance, or a deferral that waits for a better section).
