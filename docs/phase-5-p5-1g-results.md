# Phase 5 P5-1g results (Pressure phase)

2026-10-25. Fixture `phase5_p5_1g` (spec 2a376d4, behaviour b5039dc, Amendment 6 items 1 to 3). It ran
once for 360 s (the spec's stated duration); the digest is `0x353abdfbc8444dfd` and the repeat run gave the
same digest. Evidence: `target/phase5-p5-1g/fixture.log`. Nothing was rerun or tuned.

**Verdict: FAIL, on P3 only.** P1 (Pressure entered), **P2 (gap reaches `g_close` + 5 m within 2 laps)**,
P4 (`cd_mult` < 1 on a straight), P5 (no contact) and P6 (repeatable) passed. Amendment 6 item 5 (stop
rule) concerns the gap predicate; it passed, so the stop rule is not triggered.

Behaviour: Assess enters Pressure when the ordinary Following term bound (`v_target_following <
v_target_free`) on at least 50% of the last 5 s with the same lead (no gain prediction). In Pressure,
in every section and Decision mode, the Following term is replaced by `min(F-1 cap, v_hold)`,
`v_hold = v_lead + 0.6 (gap - g_close)` for `gap <= g_close + 5 m`, `g_close = MIN_GAP_M + T_close v`,
`T_close = 0.20 s + 0.20 s (1 - aggression)`. "Held up" inside Pressure is measured against the
counterfactual Following law computed by the Planner every tick (`Planner::held_up_speeds`). The
Assess to Setup gain gate is gone (the gain estimate stays as telemetry). Setup is a sub-state of
Pressure on a straight with room (`L_out + d_setup`); it moves onto the lead's line through gates G and
T and ends at the braking point. Pressure ends on 10 s with the held-up fraction below 20%, a gap above
120 m, the opponent not ahead, or suppression. No new RNG; Following outside Pressure is bitwise
unchanged.

## Predicates

| | result | numbers |
|---|---|---|
| P1 PressureEntered | PASS | first Pressure tick 374 (6.2 s), gap 31.25 m, `g_close` 12.07 m, held-up fraction 0.74 |
| P2 ReachesCloseGap | PASS | first at tick 3222 (47.5 s after the entry, 1996 m = 0.48 lap): gap 17.2467 m <= `g_close` 12.2547 m + 5 m = 17.2547 m (margin 0.008 m) |
| P3 CornerPaceInPressure | **FAIL** | mean corner ratio **0.9485** (n=3139 corner ticks outside the hold band) < 0.95 |
| P4 InSlipstreamOnStraight | PASS | `cd_mult` < 1 on 12024 Pressure straight ticks (mean over Pressure 0.977, min 0.873) |
| P5 NoContact | PASS | no OBB overlap, finite states |
| P6 Repeatable | PASS | identical digest |

**P3 and its definition.** The spec fixed an operational definition before the run: the corner ticks
outside the hold band (`gap > g_close + 5 m`), because inside it the attacker follows the lead by design.
That definition gives 0.9485 and fails by 0.0015. Amendment 6 itself says "corner speed ratio in
Pressure is at least 0.95" with no qualification; over **all** Pressure corner ticks (n=3854) the mean is
**0.9521**, which would pass. The literal reading was reported as evidence, not as the predicate. The
verdict follows the preregistered text (FAIL); the ruling on which reading counts is left to Opus.

## Gap trajectory

One Pressure phase from tick 374 to the end of the run (21226 ticks: 17372 straight, 3854 corner, 16096 in
the Setup sub-state). It was never left (`pressure_exits_released` 0, no suppression, no belief
dropped). Centre gap and `g_close` (m), attacker and lead speed (m/s), every 20 s:

| tick | 374 | 1574 | 2774 | 3974 | 5174 | 6374 | 7574 | 8774 | 9974 | 11174 | 12374 | 13574 | 14774 | 15974 | 17174 | 18374 | 19574 | 20774 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| gap | 31.3 | 42.7 | 29.5 | 36.3 | 9.0 | 32.8 | 42.3 | 24.7 | 32.3 | 9.4 | 27.7 | 40.1 | 22.1 | 26.4 | 28.9 | 22.6 | 36.3 | 32.8 |
| g_close | 12.1 | 16.2 | 14.2 | 15.5 | 8.8 | 15.0 | 16.0 | 13.2 | 14.9 | 9.5 | 14.2 | 15.6 | 12.0 | 13.9 | 15.8 | 13.2 | 14.9 | 15.5 |
| att v | 30.4 | 51.1 | 40.7 | 47.6 | 13.9 | 44.9 | 50.2 | 35.7 | 44.4 | 17.5 | 41.0 | 48.1 | 29.9 | 39.3 | 48.9 | 35.8 | 44.7 | 47.3 |
| lead v | 36.8 | 52.1 | 42.3 | 49.2 | 16.3 | 46.7 | 51.0 | 37.3 | 46.3 | 13.6 | 43.1 | 49.1 | 30.7 | 41.8 | 48.4 | 37.6 | 46.6 | 39.5 |

The gap closes in the slow part of each lap and reopens on every long straight. The minimum Pressure gap
is 8.43 m (`g_close` 8.83 m) at tick 17530, on the hairpin exit straight. The v_hold band was entered on
1411 straight and 715 corner ticks only; on the straights `v_used = v_free` (for example 62.9 against an
actual 51.1 m/s at tick 1574), so the Pressure target was not the limiter there.

## Free-air speed ratios

Speed divided by the car's own free-air speed at its own station (second free-air lap), Pressure ticks:

| group | section | ticks | attacker mean (min, max) | lead mean | attacker / lead |
|---|---|---|---|---|---|
| all Pressure ticks | straight | 17372 | 0.9427 (0.815, 1.010) | 0.9995 | 0.9432 |
| all Pressure ticks | corner | 3854 | 0.9521 (0.642, 1.061) | 0.9973 | 0.9543 |
| outside the hold band (P3 group) | straight | 15961 | 0.9423 (0.835, 0.986) | 0.9995 | 0.9428 |
| outside the hold band (P3 group) | corner | 3139 | 0.9485 (0.642, 1.035) | 0.9967 | 0.9512 |
| inside the hold band | straight | 1411 | 0.9476 | 0.9994 | 0.9481 |
| inside the hold band | corner | 715 | 0.9678 | 0.9996 | 0.9682 |

The corner pace is near the 0.95 line (it was 0.931 in P5-1f Setup corners), while the straight deficit
is unchanged in size: the attacker runs about 5.8% below its own free-air speed on straights with
`v_used = v_free`, as in P5-1f (0.948). The cause is still not examined. The attacker is 1 to 2 m/s
slower than the lead on the straights (for example 51.1 against 52.1 m/s at tick 1574), which is why the
gap reopens there.

## Counters (attacker, end of run)

`assess_entries` 1, `pressure_entries` 1, `setup_entries` 25 (one per straight), `setup_exits_straight_end`
25, `lateral_requests` 26, `lines_released_stale` 6, `lines_released_gate_g` 0, `gate_g_blocked` 71,
`gate_t_blocked` 0, `braking_point_waits` 1153, `tracked_without_following_ticks` 7245.

## Race-level results (TASK-4-9 R1/R2, report only)

Scratch runner copy (provenance guard removed, read-only Pressure report hook, deleted afterwards).
The hook's summed counters cover the fields it adds up (Pressure/Setup entries, ticks, exits, drops,
suppression, line releases, gate blocks); the other counters in that line are zero by construction.

| | R1 | R2 |
|---|---|---|
| Pressure entries (cars with Pressure) | 29 (20) | 32 (20) |
| Time in Pressure (car-ticks; share of 24 x 216000) | 2,869,063 (55%) | 2,830,020 (55%) |
| Pressure left on calm / belief dropped | 15 / 111 | 16 / 112 |
| Min centre gap in Pressure | 4.14 m (tick 114900, car 14 behind 13) | 3.66 m (tick 205882, car 14 behind 13) |
| Contacts by kind (ticks) | start-phase 762, rear-end 0, side 0, other 0 | start-phase 666, rear-end 0, side 0, other 0 |
| Rear-end outside excluded windows | 0 | 0 |
| Criterion 3, centre-gap definition | 0 (longest 0 ticks) | 0 (longest 0 ticks) |
| Overtakes | 0 | 0 |
| Digest | `0x24f1fce1d5fd03c0` | `0x4f8445f3f5e550ba` |

All start-phase contacts are inside the excluded windows. For history only: the retained bumper-gap
definition of criterion 3 now gives 34 violations in R1 (longest 168 ticks) and 33 in R2 (longest 116),
against 2 in each in P5-1f; close following at `g_close` puts the bumper gap near 6 m for seconds, which is
the designed behaviour and is why the centre-gap definition (0 violations) is the accepted one. Criterion 4
R1 has no flag (the known NO_EXPOSURE note; the scratch printed it as a FAIL because exposure was
required). Criterion 1 passes in both. Pressure is held by 20 of 24 cars for most of the hour, no overtake
occurs (Commit is P5-2), and a centre gap of 3.7 to 4.1 m with no contact means the cars involved were
laterally offset at that moment (not examined).

## Regression found: B2 fixture 4 (v5, v6, v7)

`cargo test --release --workspace` has three new failures: `fixture_04` of `blue_flag_b2_fixtures_v5`,
`_v6` and `_v7` (they passed before this change; fixture 4 stays an ignored, failed fixture in v2 to v4).
Evidence from throwaway traces, not committed: the stop condition is `wheel_not_converged` 1 at tick 2883,
the known `world_to_track` non-convergence in the hairpin (yielder, car 1, front-left wheel at s 3308.8,
t +3.26, `kappa` 0.032, 8 iterations). It now falls inside the monitor window (first Outward to
conclusion): the yielder is in Hold at that tick (s 3307 m), whereas with the previous behaviour it was in a
later `Deferred(NoSide)` state at s 3320 m outside the window. In the new run the passer (car 0) is in
Pressure and then Setup from tick 1920 on, aligned to the yielder's line (|Delta t| < 1 m) and 18 to 35 m
behind it at the yielder's speed through the whole Hold (ticks 1920 to 2640). The cause was not
isolated; the trace is consistent with Pressure plus Setup keeping the passer behind the yielder until
Commit exists, so the Hold lasts into the hairpin. A throwaway lane gate on the Pressure hold (hold only
when the opponent is within the lane half width) gave the identical stop at tick 2883, so the
lane-agnostic tracking of Amendment 5 is not the cause. No change was made; this needs an Opus decision
(for example suppressing Pressure for a car signalled to pass, re-registering fixture 4, or the separate
`world_to_track` fix).

## Re-freeze (old to new)

| Golden | P5-1f | P5-1g |
|---|---|---|
| task4_4 scenario (b) | `0x7077a7d744c6411d` | `0xe4545237898e5bf5` |
| B2 fixture 11, v1 | `0x2ac1702d75660de0` | `0x10c4e88dc751d065` |
| B2 fixture 11, v2 to v7 | `0x0678d5149006a867` | `0x52971ddf9f14c3e4` |
| TASK-4-9 R1 / R2 | `0xb766d3cf6716d3ca` / `0xd8d82d2e7248dc35` | `0x24f1fce1d5fd03c0` / `0x4f8445f3f5e550ba` |

(B2 fixture 11 v1 changes this time because its following car is now held up long enough to enter Pressure.)

## Other changes found while verifying

A first full run of the workspace also failed `grid_spawn` and `task4_5_grid_widen` (zero corridor
deviation): a 24-car grid car kept an Engagement line (offset from the reference trajectory) that the
lead had left, and the reference line drifted until the car was 1.0 to 1.8 cm outside the limit
(tick 6804, car 2, offset -2.98 m held while the lead's line was +1 m). The Setup line is therefore released
when the lead's line leaves the tolerance without a new checked target, and the held offset is re-checked
with gate G over the release distance (`lines_released_stale`, `lines_released_gate_g`); both tests pass.

## Interpretation (from the evidence, no change made)

Pressure works as intended on the gap: the attacker reaches the close-up gap within 0.48 lap of the entry
and keeps closing in slow sections. It does not hold the gap on the straights, where it is about 5.8%
below its own free-air speed with a free target, so the gap reopens to 30 to 44 m on every long straight.
The next rulings are the reading of P3, the fixture 4 regression, and the straight-line deficit. The stop
rule of Amendment 6 item 5 is not triggered.
