# ADR-0012 PB-1 acceptance results

2026-10-28. Contract: [predictive-safety.md](predictive-safety.md) (sections 1 to 6 = PB-1, "Acceptance
(preregistered)" items 1 to 4). Code: `4937420`; the anomaly fixture was preregistered in `b54535e` before it was
run. Every run below was made **once**; nothing was tuned, retried or changed after seeing a result.

## Verdict

**All preregistered gates pass** (items 1 to 4; R1 criterion 4 keeps its inherited `NO_EXPOSURE`). **The stated
expectation of item 2 is not met in R1 and R2**: the smallest bumper gap of a Pressure follower is 10.9 m (it was
9.4 to 12.1 m), at the same place as before (hairpin exit, s about 3352). Cause, from a read-only diagnostic: the
anomaly detector fires on normal driving, so the worst-case bound `v_S` stays in force exactly where the gaps were
small (section 5). The next step is an Opus ruling on that finding before PB-2 (TODO NEXT).

## Implementation (sections 1 to 6 of the contract)

- `crates/sim-driver/src/predictive.rs` (new): `LeadModel` (per car id: pace estimate `p_c`, EMA 3.0 s, clamp
  [0.80, 1.05], initial 1.0, forgotten when the car leaves the view; anomaly latch), `lead_trajectory` (0.1 s steps,
  6 s), `min_predicted_gap`, `expected_bound` (`v_P`, 24 bisection steps over `[0, v_cap]`, `v_cap` = the ego's profile
  speed, `d_pred` 1.0 m, ego constant for `tau` then the lower of braking at `a_b` and its own profile).
- Anomaly (any of, latched until clear for 2.0 s): deceleration beyond what the profile implies by more than
  3.0 m/s^2 for 6 ticks (0.1 s); speed below `0.85 p_c v_ref`; the 4-1 / 4-2 entry predicates (`decision::stop_or_spin`);
  outside the track limits. Telemetry: `Driver::predictive_status()` (onsets, last onset, currently latched).
- `interaction::assess_with`: a normal in-path or overlapping car contributes `v_P`, an anomalous one `v_S`;
  `Interaction::worst_case` lists the anomalous ids (up to 4, overflow = all). `assess` without a prediction treats
  every car as worst case (the old design).
- Pressure `h = 0.20 + 0.20 (1 - aggression)`, the `tau + 0.1` floor removed. The corner extra gap
  (`exit_extra`, `T_OPEN`, the 2 m/s release, `GapLaw::extra`, `EngagementStatus::g_exit_extra`,
  `EXTRA_GAP_RELEASE_MPS`) is deleted; `c_corner` stays as a measurement.
- `sim-line`: `PerformanceEnvelope::drive_accel` (public wrapper of the forward-pass acceleration, no change of the
  profile). No RNG, no `sim-vehicle` change.

Interpretations of points the contract leaves open (reported, not tuned):

1. **Avoidance emergency trigger.** The worst-case closing test (`required_decel > 0.9 a_b`) is evaluated for
   anomalous cars only (as the contract says "evaluated as now" under the anomaly); against a normal car it would
   fire whenever the ego is marginally faster at a Pressure gap. The 4-1 / 4-2 clauses are unchanged.
2. **Gap floor of `v_P`.** The predicted gap must stay at or above `min(d_pred, gap now)`, so the bound never asks
   for room that is not there (stopping is always feasible).
3. **Lead acceleration.** `v_acc` integrates the envelope's longitudinal acceleration at the lead's own speed and
   curvature, never negative; `v_exp = min(p_c v_ref(s), v_acc)`.
4. **Expected deceleration** in the anomaly test is `max(0, -p_c v_c dv_ref/ds)` (an expected acceleration excuses
   nothing).
5. **Detection latency** in the fixture is measured from the brake onset plus the follower's perception delay (15
   ticks); see section 2.

Tests changed because the behaviour they described is deleted by the contract (assertions otherwise unchanged):
`pressure_time_gap` (floor removed), the `GapLaw::extra` assertion, the engagement corner-extra test (replaced by a
`c_corner` measurement test), the `ia()` helper of the emergency tests (`worst_case: ALL`, the worst-case design they
describe), and the mechanical `GapLaw { h, extra: 0.0 }` literals. New: 22 unit tests in `predictive/tests.rs`, one in
`decision.rs`.

## 1. Workspace and the solo invariant

`cargo test --release --workspace --no-fail-fast`: green after the re-freeze below. fmt, clippy `-D warnings` and
`git diff --check` are clean. The single-car digests are bitwise unchanged (task4_4 (a) `0x2bbc031c4c3b08aa` and
(c) `0xeabdf31e7fc46e82`, the driver golden, `no_signal_golden`). The debug-profile driver golden
`t_drv_lateral_command_is_bitwise_head_at_or_below_45` also fails at the parent commit, so it is a pre-existing
debug-only mismatch (release is the project gate).

Re-frozen multi-car hashes (the only two tests that failed):

| Hash | Old | New |
|---|---|---|
| B2 fixtures v11, #11 flag-free baseline (`spec_v11.rs`) | `0xe0f8897df0eff156` | `0xcf0d59c88c4fbbca` |
| task4_4 inactivity (b), 24-car grid (`task4_4_inactivity.rs`) | `0x3c46d9c498c4547e` | `0xdf72906a87474b67` |

## 2. Anomaly fixture (acceptance 3, `predictive_safety_fixture.rs`, seed `0xAD000012`)

Run once (the runner runs it twice for the digest); evidence `target/predictive-safety/anomaly_fixture.log`.

| Predicate | Result |
|---|---|
| F-P0 Triggered, lead not already anomalous | PASS (T0 = tick 731; centre gap 33.7 m, `sep` 28.9 m, lead 49.5 m/s, follower 49.5 m/s) |
| F-P1 NoContact | PASS (smallest `sep` after T0 0.943 m) |
| F-P2 detected within 0.2 s of the perceivable onset | PASS (detected at T0 + 21 ticks = delay 15 + 6; limit 15 + 12) |
| F-P3 Repeatable | PASS (`0x5ff61f26cd489783` twice) |

The 6-tick minimum is the 0.1 s hold of the deceleration criterion, so with the 0.25 s perception delay the
detection is 0.35 s after the physical brake onset (the delay is the follower's, not the detector's). The follower
was not close: Pressure dwell was met with `sep` 28.9 m (the slow lead was still accelerating), and the follower
avoided laterally during the stop (`Avoiding`), so the fixture shows the fallback and the emergency trigger work, not
a tight Pressure follow. One anomaly onset occurred before T0 (a false positive on another tick of the start).

## 3. TASK-4-9 R1, R2 and the mixed field (60 min each)

Method as in the ADR-0011 S3 run: a scratch copy of the TASK-4-9 runner (untracked, deleted before the commit),
criteria and metric code unchanged, plus the `mixed` option (`attach_variant_racing_lines` +
`variants::mixed_field_params(i)`), the deadlock monitor, Pressure counters, the Pressure-follower gap and the
anomaly counters. 216,000 ticks, 24 cars, blue flags wired. Seeds: R1 `0x5C00_0001`, R2 and mixed `0x4900_0001`.
Evidence: `target/pb1-accept/{r1,r2,mixed}.full_run_stdout.txt`.

| | R1 | R2 | Mixed |
|---|---|---|---|
| digest | `0x5a1b0c4ada683a7a` | `0x45b7e488b801b528` | `0x4302e02bee6aa1f4` |
| 1 integrity | PASS | PASS | PASS |
| 2 rear-end outside excluded windows | PASS (0) | PASS (0) | PASS (0) |
| 3 bunching, centre gap < 6 m for > 1 s | PASS (0) | PASS (0) | PASS (0) |
| 4 blue flag | `NO_EXPOSURE`: flags 32, started 0 (inherited) | PASS (flags 33, started 0, reported) | PASS (flags 25, started 0) |
| deadlock | 0; slowest on-track car 10.71 m/s | 0; 11.88 m/s | 0; 9.86 m/s |
| contacts (start phase / rear-end / side / other) | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 |
| overtakes | 0 | 0 | 0 |
| laps per car / retirements | 40 to 41 / 0 | 40 to 41 / 0 | 40 to 41 / 0 |
| anomaly latches set (all observers) | 199,802 (8,264 to 8,392 per observer) | 199,922 | 198,892 |
| observer-ticks with a latched anomaly | 5,180,324 of 5,184,000 | 5,180,324 | 5,180,308 |
| Pressure entries / samples (opponent ahead) | 181 / 40,326 | 153 / 37,736 | 281 / 66,945 |
| **min bumper gap of a Pressure follower**, any offset | **10.88 m** (tick 65652, car 21 behind 20, s 3352.1, \|dt\| 3.68 m) | **10.85 m** (tick 167949, car 21 behind 20, s 3352.2, \|dt\| 3.64 m) | **2.78 m** (tick 156375, car 17 behind 16, s 3301.7, \|dt\| 4.94 m) |
| same lane (\|dt\| < 2.5 m) | 11.84 m | 12.56 m | 4.70 m |
| ticks below 2.0 m / below `d_pred` 1.0 m | 0 / 0 | 0 / 0 | 0 / 0 |

Against the ADR-0011 audit runs (R1 9.38 m, R2 9.55 m, mixed 12.09 m) the R1 and R2 minima did not fall; the mixed
field's fell from 12.09 m to 2.78 m. The start-phase contacts of the earlier runs (344 / 273 / 278 ticks) are 0 here.
Criterion 4 in R1 is the same `NO_EXPOSURE` as in ADR-0011 S3 (flags are issued, none reaches Outward).

## 4. Long gates (acceptance 4)

| Gate | Result |
|---|---|
| `grid_spawn` B2 ten-lap, varied abilities (avoidance off) | PASS: 24/24 cars, 10 laps, 0 contacts, 0 clean / incident episodes (166 s) |
| `grid_spawn` B2 ten-lap, avoidance enabled | PASS: 24/24, 0 contacts (170 s) |
| S-08 matrix (338 s) | PASS: avoidance on, T_ONSET 4.0 s: 108 episodes, valid 72, secondary 2 (**2.8%**, gate < 10%, the previous result was 2.8%), blocked 0; by type spin 0/24, stopped 0/32, slow 2/16. Non-vacuity (avoidance off): realised collisions 12/16. Report-only T_ONSET 2.0 s: valid 104, secondary 14 (13.5%; previously 13, 12.5%) |
| B2 fixtures v11 | PASS: 10/11 (#8 fails as before: `wrap_crossed false`, first Outward tick 902, s 3606.5); 24 helper and fixture tests pass |

## 5. Finding: the anomaly detector fires on normal driving

The anomaly latch is set about 200,000 times per run and some car is latched in the view of every driver on 99.9% of
ticks. A read-only diagnostic (temporary counters in `LeadModel`, run on the first 300 s of R1 on the same code,
reverted afterwards; not part of any result above) attributes it as follows over all 24 x 23 observer-car pairs
(9.9 M observer-car-ticks):

| Condition | Observer-car-ticks | Of which |
|---|---|---|
| deceleration excess > 3 m/s^2 for 0.1 s | 848,793 (8.6%) | 496,962 where the profile implies no braking at the car's station (it brakes before the profile's braking point); 351,831 where it does |
| speed < 0.85 `p_c v_ref` | 1,048,703 | 414,190 in a decreasing stretch of the profile; 685,771 in the first 60 s (the start) |
| stop or spin predicate (4-1 / 4-2) | 40,689 | |
| outside the track limits | 0 | |

First causes of the 15,026 onsets in those 300 s: deceleration 14,261, slow 649, stop or spin 116. The 497k ticks
with no profile braking at the station show that ordinary braking for a corner is flagged. Plausible reasons (not
separated by a further experiment): drivers start braking earlier than the profile's braking point because they brake
at a fraction of the profile's deceleration, and the 3.0 s pace mean lags a braking lead. Both are the "lead brakes
for a corner" case that the prediction (section 1 of the contract) is meant to cover and the fallback is not. The
hairpin-exit pair (car 21 behind car 20, s about 3352) keeps its 10.9 m gap, consistent with `v_S` being in force
there (not checked per pair). This follows from
the anomaly criteria of section 3 of the contract as written, measured on the committed code; nothing was tuned.

## Deviations and notes

- The fixture runner `predictive_safety_fixture.rs` was changed after its preregistration commit by one
  semantics-preserving edit for clippy (`!(a < b)` to `a >= b` in the straight test); the spec file is unchanged.
- The preregistration commit `b54535e` does not compile on its own (the runner reads `Driver::predictive_status`,
  which the next commit adds); the two commits are consecutive.
- Detection latency is judged after the follower's perception delay (section 2); measured from the physical brake
  onset it is 21 ticks (0.35 s).
- The scratch acceptance runner is deleted; its code is not committed.
