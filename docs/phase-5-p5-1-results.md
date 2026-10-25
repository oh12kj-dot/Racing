# Phase 5, slice P5-1 results (engagement belief, attacker Assess and Setup)

2026-10-25. Contract: `docs/phase-5-engagement.md` (P5-1), ADR-0009. Implementation commit
`cc8ef36`; fixture preregistered in `7460ee0` (`crates/sim-core/tests/phase5_p5_1/spec.rs`),
run once on `cc8ef36` (`crates/sim-core/tests/phase5_p5_1_fixture.rs`, evidence
`target/phase5-p5-1/fixture.log`). **This is a test result, not a proof.**

## Verdict

- The P5-1 slice is implemented as contracted. The preregistered two-car fixture
  **PASSED** (P1 to P5). Setup was entered once, the line distance to the lead fell from
  1.68 m to 0.70 m (<= 1.0 m from 2.0 s after entry), no contact, repeat run bitwise equal.
- **Finding (needs an Opus decision): without a scripted event Setup is unreachable.** In
  every unscripted two-car configuration scanned, and in both registered 60-minute
  24-car races, the Assess gain never became positive, so no car entered Setup (0 entries).
  The fixture only reaches Setup because it scripts a slowdown of the lead. See
  "Reachability".
- No digest changed (re-freeze table below is empty): no existing golden needed re-freezing.

## What was built

| Item | Where |
|---|---|
| `EngagementBelief { role, opponent, phase, side, corner, phase_entered_at }`, phases `Assess/Setup/Commit/Alongside/Resolve/Aborted` (only Assess/Setup reachable), `EngagementStatus` telemetry, `EngagementCounters`, `GainEstimate` | `crates/sim-driver/src/engagement.rs` |
| Per-driver machine `EngagementMachine`, held in `Driver`; read-only `Driver::engagement()` and `Driver::engagement_status()` | `engagement.rs`, `driver.rs` |
| Priority Avoidance > BlueFlag > Engagement > Scenario (`arbitrate_lateral`, `PathOwner::Engagement`) | `driver.rs`, `lateral.rs` |
| World-level `EngagementLog` (derived on call from the drivers' read-only beliefs, nothing stored, nothing fed back) | `crates/sim-core/src/engagement.rs`, `World::engagement_log()` |
| Mirror of the wake model for the estimate, bit-equal to `wake.rs` (test) | `engagement.rs`, `wake.rs` test `t_wake_phase5_driver_estimate_mirrors_the_model` |
| 21 unit tests (formulas, dwell, gain monotonicity, Setup entry, gates G and T, suppression, lead loss and change, inert machine), 2 priority tests | `engagement/tests.rs`, `driver.rs` |

No new RNG stream and no RNG draw. The machine reads the delayed full-traffic snapshot
(the B2-2 snapshot, delay = the existing perception delay), the perceived self state and
the perceived lead gap; it writes nothing except an optional lateral offset target.

## Design choices (fixed in code before any run; none chosen from outcomes)

- **Lead and its identity.** `PerceivedGap` has no id, so the lead is found in the delayed
  snapshot by the rule of `Perception::update` (nearest car ahead within 120 m and a 2.5 m
  lane width, ties to the lower id). "Following the same lead for >= 1.0 s" means
  `DriverMode::Following` with that lead for 60 ticks; a different lead restarts the clock.
  Losing Following or the lead drops the belief at once.
- **Next straight.** From the perceived station, along the reference speed profile, the run
  on which the profile does not decrease (scan step 5 m, tolerance 1e-6 m/s). The first
  decrease is the next braking point (`corner`). If the profile is decreasing right there,
  the straight has length 0. The straight time is the sum of `h / v_profile` over the run
  (reference speed profile, not a constant).
- **Slipstream estimate.** The wake factor `w` of `wake.rs` (same expression, same constants,
  bit-equal) at the perceived gap and lateral separation, then the drag-dominated
  constant-power speed benefit `v (cd_mult^(-1/3) - 1)` with `cd_mult = 1 - 0.15 w`. It is
  taken at the current gap (a floor, because the wake grows as the gap closes) and is not
  capped by the profile headroom. The lateral separation used is the one Setup would
  realise: the present `|Delta t|` while the lines are within 1.0 m (Setup does not move),
  and zero beyond that (Setup moves onto the lead's line). Without this a 2 m offset hides
  the benefit that Setup exists to obtain.
- **Gain.** `(closing + benefit) * straight_time - needed`, `closing = -relative_speed`,
  `needed = gap + hl_ego + hl_lead + margin_commit`, `margin_commit = 5 m + 10 m (1 -
  aggression)`. Contract "bumper gap + sum of lengths" equals the centre gap plus the sum
  of half lengths (the perceived gap is centre to centre); the code uses the latter.
- **Setup entry.** `gain > 0`, next braking point at least `L_out(v) + d_setup` ahead
  (`d_setup = 60 - 30 overtaking_skill`; `L_out` is the offset transition length of
  `hw_ego + hw_lead + 1 m`, the pass-corridor half width of gate T), and, when the lead's
  line is more than 1.0 m from the ego's, an Engagement `OffsetPath` that passes gate G and
  gate T. Otherwise it stays in Assess.
- **Setup behaviour.** The lateral target is the lead's offset from the reference
  trajectory (so the ego follows the lead's line). A target is issued only when the
  Planner's path is finished (the check uses exactly the path the Planner starts), it is
  re-issued when the lead's line moves by more than 0.5 m from the issued target (half the
  tolerance), and every issued target passes G and T first. The return after Setup is the
  Planner's own smooth transition to the Scenario target (the checked return belongs to
  P5-2).
- **Gate T excludes the lead.** The lead is the car being followed; Setup stays behind it
  and the Following layer owns that separation. Gate T is evaluated against all other cars.
  (The contract's "lead not exempt" is stated for Commit.)
- **Dwell (fixed, stated).** Assess before Setup: 30 ticks (0.5 s). Setup before it may be
  left on `gain <= 0`: 60 ticks (1.0 s). Following with the same lead before Assess: 60
  ticks (1.0 s, contract). Suppression by Avoidance or a blue-flag state overrides dwell.
- **Suppression.** While Avoidance is active or the blue-flag machine is not Idle, Setup
  falls back to Assess and no target is issued (priority Avoidance > BlueFlag >
  Engagement).

## Fixture result (preregistered, run once)

Scenario: lead (pace 0.0, 2.0 m left of the line, 8 m ahead at the start) and attacker
(pace 1.0, aggression 1.0, overtaking skill 1.0), standing start on the start/finish
straight, 60 s. When the lead reaches s in [400, 500) m its Driver is replaced for 300
ticks by its own last output with throttle 0 and brake 0.7 (scripted slowdown, tick 887).

Phase timeline of the attacker:

| Tick (s) | Event |
|---|---|
| 140 (2.33) | Assess (opponent 0). gap 9.29 m, closing -2.86 m/s, gain -20.3 m. |
| 249 (4.15) | belief dropped (mode FreeAir, gap lost) |
| 719 (11.98) | Assess (opponent 0). gap 29.6 m, closing -2.77, gain -65.6 |
| 887 (14.78) | lead slowdown begins (lead s 400.2 v 44.3, attacker s 358.6 v 40.6) |
| **936 (15.60)** | **Setup.** gap 40.82 m, closing +5.87 m/s, wake factor 0.0 (gap > 40 m), benefit 0.0, straight 580 m / 8.64 s, needed 50.54 m, **gain +0.19 m**. Requested offset +1.729 m. |
| 936 to 1082 | Setup, 146 ticks (2.43 s). Planner path owner Engagement, start s = 381.9, target +1.729, length 116.5 m (supplementary read of the same deterministic scenario). |
| 1083 (18.05) | belief dropped: Decision mode left Following (lead at 5 m/s, gap 21.8 m) |
| 1200 (20.0) | attacker in Avoiding (lead stopped), engagement suppressed (462 ticks) |
| 2800 (46.67) | Assess again (opponent 0), gain -50.9; dropped at 3231 |

`|Delta t|` (true track coordinates):

| | Value |
|---|---|
| At Setup entry (tick 936) | 1.677 m |
| One second later (tick 996) | 1.668 m (the Engagement path starts with a long, smooth ease) |
| Minimum in the phase | 0.696 m |
| First tick with `<= 1.0 m` | tick 1056 (2.0 s after entry) |

`cd_mult` of the attacker: mean over the 326 Assess-phase Following ticks before Setup
0.9766; mean over the 27 Setup ticks with `|Delta t| <= 1.0 m` 0.9695. The Setup value is
lower (more drag reduction), but the two periods also differ in gap (about 30 to 40 m
before, 20 to 25 m during), so this is evidence of the direction only.

Counters at the end: `assess_ticks 758, setup_ticks 146, assess_entries 3, setup_entries 1,
setup_exits_gain 0, beliefs_dropped 3, suppressed_ticks 462, lateral_requests 1,
gate_g_blocked 0, gate_t_blocked 0, gate_incomplete 0, path_busy 0, braking_point_waits 0`.
Trace digest `0x014fd54764c4d889`, identical on the second run (P5).

Note on the margin: the gain at entry is +0.19 m, driven entirely by the closing speed
(`5.87 m/s * 8.64 s = 50.7 m` against 50.54 m needed); the slipstream benefit was zero
because the gap was beyond the wake's far edge. Setup was therefore reached through the
scripted closing speed alone.

## Reachability (pre-registration facts, kept here for the record)

- Natural two-car runs (standing start, lead 6.5 m to 150 m ahead, lead pace 0.0 to 1.0,
  lead offset 0 or 2 m, attacker aggression 1.0, overtaking skill 1.0, 120 s each, 10
  configurations): the per-run maximum Assess gain was -18.7 m to -29.1 m (typically -50 to
  -90 m on the straight). The attacker follows at the lead's speed or slower
  (closing 0 to -6 m/s).
- Bound: the slipstream benefit is at most about 2.8 m/s (15 % drag reduction at 50 m/s)
  over a straight time of about 8 s, i.e. about 22 m, against `gap + 4.72 m + margin_commit`
  (at least 9.7 m). Positive gain needs a gap below about 12 m with zero closing, or a
  sustained closing speed. The Following layer keeps `v_target >= v_lead` and a kinematic
  cap, so the closing speed is shed within about a second of entering Following.
- Both registered 60-minute 24-car races (TASK-4-9 R1, R2): zero Setup entries over about
  148,700 and 144,400 car-ticks in Assess (1,553 and 1,529 belief creations).

## Re-freeze table

No digest changed. Old = new for every golden and registered digest:

| Digest | Value | Check |
|---|---|---|
| `no_signal_golden` scenario / capture / avoidance | `0xe107d2e6e30902cc` / `0x2e8bb6ad0c8364ce` / `0x49623099616040ea` | tests pass (3) |
| `blue_flag_transport` pre-B1 trace, straight launch | `0x9ac0a1b58ed05100`, `0xfca7601119a1e674` | tests pass |
| B2 fixture 11 flag-free head digests (v1, v7) | `0x2ac1702d75660de0`, `0xe02740c412a5ad08` | `fixture_11` of every runner passes |
| TASK-4-9 R1 (24 cars, 60 min) | `0xdab04941c998818a` | identical (see below) |
| TASK-4-9 R2 (24 cars, 60 min) | `0x0e88d7da74a3e848` | identical (see below) |

The provenance-guarded `task4_9_r1_c3_reeval` and `task4_9_r2_c3_reeval` refuse to run
because the sources changed legitimately, so the same runner code (an untracked copy of
`tests/task4_9/` with a counter print, not committed) was run on the new sources: the
digests equal the registered ones. TASK-4-9 metrics were not required and were not
recomputed.

## Verification

`cargo test --release --workspace`: 547 passed, 0 failed, 156 ignored (baseline before the
slice: 523 passed, 155 ignored; the added 24 are the engagement, priority and wake-mirror
tests, the added ignored one is this fixture). `cargo test --release -p sim-driver
--features observation`: 215 passed, 6 ignored. `cargo fmt --all --check`, `cargo clippy
--workspace --all-targets -- -D warnings`, the same with `-p sim-driver --features
observation`, and `git diff --check` pass.

## Deviations and questions for Opus

1. **Reachability.** As contracted, Setup is not reachable in unscripted racing (above). Is
   that intended for P5-1 (Setup only becomes reachable once P5-2 adds longitudinal
   closing, or once the gain uses the pace advantage rather than the Following-limited
   relative speed), or should the entry rule change? Nothing was tuned.
2. **Fixture.** The registered fixture needs a scripted lead slowdown to reach Setup. It
   passes, but with a margin of +0.19 m of gain.
3. **Gate T excludes the lead in Setup** (stay-behind rationale). The contract's "lead not
   exempt" is for Commit; confirm for P5-2.
4. **Benefit uses the realised lateral separation** (0 beyond 1.0 m). Confirm.
5. **Assess dwell 0.5 s and Setup dwell 1.0 s** are my fixed choices (contract leaves
   them open). The Assess dwell removes the chance to enter Setup in the first 0.5 s of
   a transient closing speed; it was fixed before the fixture and not changed.
6. **Sum of lengths** is read as the centre gap plus the sum of half lengths (same
   distance as bumper gap plus full lengths).
7. `EngagementLog` is derived on demand (`World::engagement_log()`), not stored per tick.
8. The fixture runner leaves the test `#[ignore]`d (a once-run preregistered fixture, like
   the B2 fixtures); it passes with `--ignored`.
