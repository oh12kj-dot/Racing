# Phase 5 P5-1e results (Setup pace bounded by the kinematic cap)

2026-10-25. Fixture `phase5_p5_1e` (spec 0b46f80, behaviour f9d3f1f, Amendment 4 item 1). It ran
once; the digest is `0x27302c2c7a3dbcc7` and the repeat run gave the same digest. Evidence:
`target/phase5-p5-1e/fixture.log`. Nothing was rerun or tuned.

**Verdict: FAIL (P2 and P3).** P1, P4 (`cd_mult` < 1 in Setup), P5 (no contact), P6
(repeatable) and P7 (a Setup phase contains corner ticks) passed.

Behaviour: in Setup only, `v_target = min(v_free, f1_kinematic_v_cap, v_hold)` with
`v_hold = v_lead + 0.6·(gap − g_setup)` when `gap ≤ g_setup + 5 m` (else no bound). The
Amendment 2 time-gap cap is gone (`Planner::set_follow_gap_time_cap` became
`set_setup_hold`, carrying the Setup time gap 0.30 s). `None` keeps Following bitwise.

## Fixture

- **Setup phases:** 5 phases, 1409 Setup ticks (1400 straight, 9 corner). Same ticks as
  P5-1d (834, 3051, 3437, 5721, 7030 entries). Latched straight starts reached: 0.
  Four phases ended by lost Following / belief drop, the last by the end of the run.
- **Minimum Setup gap:** 20.06 m (tick 5721, `v` 21.7 m/s), normal target 19.05 m,
  `g_setup` 12.52 m (P2 needs ≤ 17.52 m). Minimum in a corner 26.69 m (tick 3159).
  The attacker did **not** reach `g_setup`, nor the `g_setup + 5 m` band in which `v_hold`
  acts: the hold never bound in any logged Setup sample.
- **Gap trajectory per Setup phase** (centre gap; attacker speed / lead speed m/s):

  | phase | ticks | gap path (m) | attacker v | lead v |
  |---|---|---|---|---|
  | 0 | 834–1593 | 33.8 → 38.5 (954) → 40.0 (1074) → 41.2 (1314) → 43.2 | 39.3 → 51.6 | 43.1 → 52.2 |
  | 1 | 3051–3167 | 23.4 → 24.5 (3081) → 25.4 (3111) → 26.2 (3141) → 26.8 | 24.5 → 28.8 | 27.1 → 31.0 |
  | 2 | 3437–3782 | 29.4 → 32.0 (3497) → 34.5 (3617) → 35.6 (3737) → 36.0 | 33.0 → 45.2 | 37.0 → 46.0 |
  | 3 | 5721–5736 | 20.06 → 20.65 | 21.7 → 22.6 | 25.7 |
  | 4 | 7030–7199 | 32.8 → 34.5 (7060) → 35.9 (7090) → 38.4 (7150) → 39.4 | 39.9 → 44.0 | 43.3 → 46.4 |

  The gap grew in every phase, as in P5-1b to P5-1d.
- **Target vs speed:** in every logged Setup sample `v_used = v_free`, 8 to 12 m/s above
  the attacker's speed (for example 51.4 vs 39.3 m/s at tick 834). The longitudinal target
  never limited the attacker. At each of the five Setup entries the lead was already
  faster than the attacker (by 2.6 to 4.0 m/s), and it stayed faster for the whole phase
  (the speed deficit shrank, for example 3.8 to 0.6 m/s in phase 0, but did not change
  sign), so the gap could not close.
- **Wake:** `cd_mult` in Setup mean 0.995, minimum 0.934 (873 ticks < 1.0).
- **Counters:** `assess_entries` 9, `setup_entries` 5, `beliefs_dropped` 8,
  `braking_point_waits` 0, `lateral_requests` 2, `closeup_ticks` 1409.
- Not examined (no diagnostic made): why the attacker is slower than the lead at Setup
  entry, and whether its acceleration is limited by the throttle law, the lateral move to
  the lead's line (`t` −6.4 m at tick 840) or the powertrain.

## Race-level results (TASK-4-9 R1/R2, report only)

Scratch runner copy (provenance guard removed, Setup report hook added, deleted afterwards).

| | R1 | R2 |
|---|---|---|
| Setup entries (cars) | 122 (16) | 107 (15) |
| Setup ticks (in corners, profile decreasing) | 9652 (1899) | 9434 (1763) |
| Min centre gap in Setup | 21.55 m (tick 146734, car 23) | 20.53 m (tick 215067, car 7) |
| Contacts by kind (ticks) | start-phase 762, rear-end 0, side 0, other 0 | start-phase 666, rear-end 0, side 0, other 0 |
| Rear-end outside excluded windows | 0 | 0 |
| Criterion 3, centre-gap definition | 0 (longest 0 ticks) | 0 (longest 0 ticks) |
| Overtakes | 0 | 0 |
| Digest | `0x42b72a65b861746d` | `0x9cc5dc73fa92850f` |

All start-phase contacts are inside the excluded windows. For history only: the retained
bumper-gap definition of criterion 3 gave 0 (R1) and 3 (R2, longest 83 ticks); criterion 1
and 2 passed in both; criterion 4 R1 had no flag (the known NO_EXPOSURE note). The Setup
counts and minimum gaps are almost the same as P5-1d (R1 identical, R2 9434 vs 9436 ticks):
the changed rule rarely differs from the old Following target when the gap is far above
the target.

## Re-freeze (old → new)

| Golden | P5-1d | P5-1e |
|---|---|---|
| task4_4 scenario (b) | `0x535ee14f69deef7b` | `0xee04ed74250d4ee4` |
| B2 fixture 11, v1 / v2–v7 | `0x2ac1702d75660de0` / `0xdd13ba2acb424b8a` | unchanged |
| TASK-4-9 R1 / R2 | `0x7edefd6b1c96ae50` / `0x47b282b651fc617c` | `0x42b72a65b861746d` / `0x9cc5dc73fa92850f` |

## Interpretation (from the evidence, no change made)

Amendment 4's premise was that the Following law limited the attacker's straight
acceleration. Here the new target is far above the attacker's speed, so the target is not
the limiter, and the Setup entries happen with the lead already faster than the attacker.
Amendment 4 item 3 applies: no further amendment without new evidence; the next step is an
Opus ruling.
