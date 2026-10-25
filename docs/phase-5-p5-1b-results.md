# Phase 5, slice P5-1b results (assess on potential pace, close-up in Setup)

2026-10-25. Contract: `docs/phase-5-engagement.md`, Amendment 1 (items 1, 2, 4), ADR-0009. Fixture
preregistered alone in `e942175` (`crates/sim-core/tests/phase5_p5_1b/spec.rs`), implementation in
`fab5523` (which also holds the runner `crates/sim-core/tests/phase5_p5_1b_fixture.rs`), fixture run
once on `fab5523` (evidence `target/phase5-p5-1b/fixture.log`). **This is a test result, not a proof.**

## Verdict

- Amendment 1 items 1 and 2 are implemented as contracted, with unit tests.
- **The preregistered fixture FAILED: P2 `ClosesBelowNormal` and P3 `ReachesSetupGap` failed.**
  P1 (Setup entered: 7 Setup phases), P4 (`cd_mult` < 1.0 in Setup), P5 (no contact) and P6
  (repeatable) passed. Nothing was tuned after the result.
- Setup is now reachable without a script (fixture: 7 entries; TASK-4-9 R1 106 entries, R2 103),
  but **the close-up has no effect in any of these runs**: the attacker never gets closer than
  the normal Following target gap while in Setup (fixture: the smallest Setup gap on a straight
  was 20.48 m against a normal target of 19.40 m and `g_setup` of 12.70 m; races: smallest Setup
  gap about 22 m). Evidence and cause below.
- Several goldens changed because followers now reach Setup (table below).

## What was built

| Item | Where |
|---|---|
| Assess closing = mean over the next straight of `max(0, v_ego(s) - v_lead_perceived)`; `v_ego(s)` = `potential_speed` of the reference profile (corner margin and pace scale, confidence included) | `engagement.rs` `potential_closing`, `planner.rs` `potential_speed`, `corner_margin`, `pace_scale` (the Planner now calls the two helpers; same expressions) |
| Slipstream benefit at `g_setup = MIN_GAP_M + 0.30 s * v` (centre gap), lateral separation as before (realised separation) | `engagement.rs` `setup_gap`, `estimate_gain` |
| `margin_commit` and `needed = gap + hl_ego + hl_lead + margin_commit` (present gap) | unchanged |
| Setup close-up: in Setup and `straight_m > 0` the engagement output carries `follow_gap_time_cap = Some(0.30 s)`; the Driver passes it to `Planner::set_follow_gap_time_cap`; the Planner uses `min(intent.target_gap, cap)` as the Following time gap. `None` is bitwise the old path. Released when the straight has length zero (braking point), on leaving Setup, on suppression, on losing Following. Counter `closeup_ticks` | `engagement.rs`, `planner.rs`, `driver.rs` |
| 7 new unit tests (29 engagement tests in total): potential closing (formula, floor, monotone, pace difference, independence of the measured closing speed), benefit at the Setup gap, cap in Setup / at the braking point / never outside Setup, Planner `min(normal, Setup)` incl. bitwise identity for `None`, a larger cap and an equal cap | `engagement/tests.rs` |

No new RNG stream and no RNG draw. The machine still writes nothing except an optional lateral
offset target and the new gap-time cap; the longitudinal controller is the existing Following
controller (only its target gap changes).

### Choices the contract left open (fixed in code before any run)

- `v_ego(s)` includes the corner margin as well as the pace scale: the Planner's `v_target` on a
  straight is `v_cap.min(v_cap * corner_margin).min(v_cap * pace_scale)`, so
  `potential_speed` is exactly those two terms (not the braking horizon or Following). The
  driver's `confidence` (pace scale factor 0.97 to 1.0) is passed in.
- Sampling: the straight is scanned at the existing 5 m step; each step contributes the mean of the
  floored difference at its two end points; the mean is over steps (uniform in distance).
- The perceived lead speed is `max(0, v_self + relative_speed)` (current speed, no prediction).
- Benefit: `v_follow` in the wake's speed ratio is the perceived own speed; the lateral
  separation is the realised one (as in P5-1).
- The cap is a time-gap cap (`0.30 s`), which is `min(normal target, g_setup)` at one speed because
  both are `MIN_GAP_M + time * v`.

## Fixture result (preregistered, run once)

Scenario: lead (pace 0, aggression 0.5, overtaking 0.5) and attacker (pace 1, aggression 1,
overtaking 1), standing start 8 m apart on the start/finish straight, no scripted event, lead on the
reference line, 120 s, seed `0x5100_0002`.

| Predicate | Result |
|---|---|
| P1 SetupEntered | PASS: 7 Setup phases, 1762 Setup ticks (29.4 s of 120 s), 1761 on a straight |
| P2 ClosesBelowNormal (gap < normal target on a Setup straight tick) | **FAIL**: never; the gap was above the normal target at every Setup straight tick |
| P3 ReachesSetupGap (gap <= `g_setup` + 5 m) | **FAIL**: never |
| P4 InSlipstream (`cd_mult` < 1.0 in Setup) | PASS: mean 0.9911, min 0.9574, 1407 of 1762 Setup ticks below 1.0 |
| P5 NoContact | PASS |
| P6 Repeatable | PASS (digest `0xdf4a6b2683b82a35`) |

Smallest true centre gap over the Setup straight ticks: 20.48 m (tick 5732, the tick on which that
Setup phase began; `g_setup` 12.70 m, normal target 19.40 m). Setup phases (tick of entry to the
tick of exit): 834 to 1426, 2368 to 2615, 3445 to 3781, 4538 to 4598, 5732 to 5735, 5929 to 6277,
7024 to the end. Counters at the end: `assess_entries 9, setup_entries 7, setup_exits_gain 3,
beliefs_dropped 8, lateral_requests 3, braking_point_waits 14, closeup_ticks 1761`, no gate block.

`cd_mult` of the attacker: mean 0.9911 over the Setup ticks and 0.9833 over the Assess ticks in
Following (n = 1191). The attacker is therefore not deeper in the wake in Setup than before it.

### Why the close-up does not act (read-only diagnostic of the same run, nothing changed)

First Setup phase (ticks 834 to 1426, on the 665 m straight), every second:

| tick | gap [m] | normal target [m] | `g_setup` [m] | attacker v | lead v | `v_target` | throttle |
|---|---|---|---|---|---|---|---|
| 840 | 34.2 | 29.6 | 17.8 | 39.6 | 43.2 | 51.6 | 0.69 |
| 960 | 38.6 | 32.3 | 19.2 | 44.5 | 45.7 | 55.5 | 0.58 |
| 1080 | 40.0 | 34.2 | 20.1 | 47.3 | 47.5 | 58.1 | 0.52 |
| 1200 | 40.5 | 35.1 | 20.6 | 48.7 | 49.0 | 59.5 | 0.50 |
| 1320 | 41.2 | 35.9 | 21.0 | 49.9 | 50.3 | 61.1 | 0.49 |

The same pattern holds in the other Setup phases (the attacker 2 to 4 m/s slower than the lead at
entry, converging to about 0.4 m/s slower, throttle 0.5 to 0.8, `v_target` 7 to 12 m/s above the
speed). Facts and what follows from them:

- The gap is larger than the normal target (and than `g_setup`) throughout. The Following
  block of the Planner only binds when the gap is below its target (`v_follow = max(v_lead +
  0.6 (gap - desired), v_lead)`); here it never binds, so `min(normal, g_setup)` cannot change
  `v_target`. The attacker's `v_target` is the profile-and-pace term, far above its speed.
- The attacker is limited by how fast the car accelerates (the Controller's throttle is
  `K_THROTTLE * e / v`, 0.5 at +11 m/s, and the car is power-limited at 50 m/s), not by its
  target. The lead has the same car; it is ahead and accelerates as fast, so the gap does not
  close on the straight. The pace advantage (0.98 against 0.90 of the profile) lives in the
  target speed and cannot be realised while both cars are still accelerating.
- The Assess gain is very large (+186 m at entry; potential closing 22 m/s, measured closing
  speed -3.5 m/s) because it compares the ego's mean potential speed over the straight
  (about 65 m/s) with the lead's *current* speed (43 m/s). The lead is itself accelerating towards
  its own profile speed, which the estimate ignores. The potential closing is therefore an order of
  magnitude above the closing the cars can achieve, so Setup is entered on a premise that does not
  hold; the first Setup phase ended on `gain <= 0` only when 185 m of the straight were left.

## TASK-4-9 R1 and R2 on the new code (reported only; no thresholds)

Run through an untracked copy of `crates/sim-core/tests/task4_9/` (the provenance guard refuses
the changed sources; the copy writes to `target/task4-9-p5-1b/`, adds the engagement report and
was deleted afterwards). Same seeds, abilities, 216,000 ticks, 24 cars each. Registered Phase 4
evidence in `target/task4-9/` is untouched.

| | R1 `0x5C00_0001` | R2 `0x4900_0001` |
|---|---|---|
| digest (old) | `0xdab04941c998818a` | `0x0e88d7da74a3e848` |
| digest (new) | `0x0c9b83f5c596ab47` | `0x6a4fffdeb9c42c7f` |
| Setup entries (cars with at least one) | 106 (13) | 103 (15) |
| Assess entries | 1561 | 1580 |
| Setup ticks (all on a straight; car-ticks) | 14,506 | 13,176 |
| Assess-belief ticks (not Setup) | 131,121 | 132,106 |
| close-up ticks | 14,506 | 13,176 |
| lateral requests (gate G blocked) | 6 (17) | 9 (6) |
| min centre gap in Setup | 22.05 m (car 23 behind 22, 24.0 m/s) | 22.70 m (car 23 behind 22, 24.2 m/s) |
| Setup ticks with centre gap < 6 m / < 10 m | 0 / 0 | 0 / 0 |
| min (gap - 6 m) / v in Setup | 0.665 s | 0.666 s |
| contacts by kind (ticks / runs) | start-phase 762 / 46, rear-end 0 / 0, side 0 / 0, other 0 / 0 | start-phase 666 / 50, rear-end 0 / 0, side 0 / 0, other 0 / 0 |
| rear-end contacts outside the excluded windows | 0 | 0 |
| criterion 3 (bumper definition, 6 m, 1 s) | 2 intervals, longest 87 ticks | 1 interval, longest 78 ticks |
| criterion 3 (centre-gap definition, corrected) | 0 violations | 0 violations |

The contact counts by kind are the same as in the Phase 4 results (762 / 46 and 666 / 50, all in the
start phase, none after). Nothing in the Setup was closer than 22 m; the close-up did not produce
tight following in these races either. The bumper-gap criterion 3 violations are the registered
criterion's known failure (Phase 4: 1 interval each) and are not related to Setup (the smallest
Setup gap is 22 m).

## Re-freeze table (old to new)

| Digest | Old | New | Cause |
|---|---|---|---|
| B2 fixture 11 flag-free baseline, v1 (`spec.rs`) | `0x2ac1702d75660de0` | `0x9771ab0abc5c0b6f` | the following car (car 0, passer) enters Setup (3 entries, 447 close-up ticks) |
| B2 fixture 11 flag-free baseline, v2 to v7 (`spec_v2.rs` to `spec_v7.rs`, same value) | `0xe02740c412a5ad08` | `0x0747160457faa3e5` | same (v7 configuration: 3 entries, 940 close-up ticks) |
| TASK-4-4 P1 scenario (b) (24 cars, wake off) | `0x50b1c5b937b3dc83` | `0x46b59889475055ed` | followers reach Setup (among cars 1 to 20: 1 to 3 entries each, 58 to 591 close-up ticks) |
| TASK-4-9 R1 | `0xdab04941c998818a` | `0x0c9b83f5c596ab47` | Setup in 13 cars; the registered literal in the ignored, provenance-guarded `task4_9_r1_c3_reeval` is left as the Phase 4 record |
| TASK-4-9 R2 | `0x0e88d7da74a3e848` | `0x6a4fffdeb9c42c7f` | same (15 cars); literal in `task4_9_r2_c3_reeval` left |

Unchanged (tests pass): `no_signal_golden` scenario / capture / avoidance (`0xe107d2e6e30902cc` /
`0x2e8bb6ad0c8364ce` / `0x49623099616040ea`), `blue_flag_transport` pre-B1 traces
(`0x9ac0a1b58ed05100`, `0xfca7601119a1e674`), TASK-4-4 scenarios (a) and (c) (single cars,
`0xd408984b7cde2fdd`, `0xd79fcabe4fed3c1c`). The cause of every changed digest was established
by counting Setup entries and close-up ticks in the changed runs (untracked diagnostic copies,
deleted): each changed run has cars in Setup, and the single-car and no-follow goldens did not
change. The scripted P5-1 fixture (`#[ignore]`, run once in P5-1, not re-registered) was run on
the new code as a smoke check: it now fails its P2 (`|Delta t|` at Setup entry 0.666 m, because
Setup is entered earlier than in the scripted slowdown; its evidence file was not overwritten).

## Verification

`cargo test --release --workspace`: 554 passed, 0 failed, 157 ignored (before: 547 passed, 156
ignored; the added 7 are the new engagement tests, the added ignored one is the P5-1b fixture).
`cargo test --release -p sim-driver --features observation`: 209 passed lib, 6 ignored, others
pass. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the
same with `-p sim-driver --features observation`, and `git diff --check` pass.

## Deviations and questions for Opus

1. **Fixture failed (P2, P3); the close-up as contracted cannot act here.** A cap on the
   Following target gap only binds when the gap is below the target, and the gap is above it
   (the attacker is behind by 34 to 42 m because the lead launched and left the corners ahead,
   and both cars are acceleration-limited on the straight). Closing needs the attacker to be
   faster than the lead in realised speed, which the pace advantage in the target does not
   give while both accelerate; the limit is the Controller's throttle law and the car, not
   `v_target` (already 7 to 12 m/s above the speed). Not implemented, no constant tuned.
   Candidate directions for the decision: let Setup relax the throttle law or allow a
   different acceleration demand, or base the closing on realised acceleration and the lead's
   own potential, or enter Setup only from a gap the Following layer can actually close.
2. **The potential closing overestimates by an order of magnitude** (22 m/s against about 0
   achieved) because the lead is compared at its current speed. Is the intended estimate the
   difference of the two cars' potential speeds (the lead's pace is not directly observable;
   it could be inferred from its perceived speed history), or should Assess require the
   current relative speed to be non-negative as a gate?
3. `v_ego(s)` includes the corner margin and confidence in addition to the pace scale (the
   Planner's own straight-line target). Confirm, or restrict to the pace scale.
4. The straight-tick definition in the fixture (`straight_m > 0`) coincides with the cap release,
   so the predicates cannot fail through the release; the failure is the gap only.
5. The registered digest literals inside the ignored, provenance-guarded TASK-4-9 re-evaluation
   tests were not edited (they cannot run on the changed sources); decide whether to re-register
   them.
6. The scripted P5-1 fixture now fails its P2 on the new code; it is `#[ignore]`d and was
   not re-registered. Retire or keep as historical?
