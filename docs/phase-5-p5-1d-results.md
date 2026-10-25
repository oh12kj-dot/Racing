# Phase 5 P5-1d results (target straight latched through the corner)

2026-10-25. Fixture `phase5_p5_1d` (spec c3d21aa, behaviour 1cef86a). It ran once; the
digest is `0x2c6b3448c0602a6f`, and the repeat run gave the same digest. Evidence:
`target/phase5-p5-1d/fixture.log`. Nothing was rerun or tuned.

**Verdict: FAIL (P2 and P3).** P1 (Setup entered), P4 (`cd_mult` < 1 in Setup), P5 (no
contact), P6 (repeatable) and the new P7 (a Setup phase contains corner ticks) passed.

- **Setup phases:** 5 phases, 1413 Setup ticks (1404 on a straight, 9 in a corner). Only
  phase 1 contained corner ticks (9 of its 117 ticks, P7).
- **Latched straight reached:** never. `setup_exits_gain` 0, `setup_exits_straight_end` 0,
  latched straight starts 0. Four phases ended by a lost Following / belief drop (the lead
  pulled away or left the lane) and one by the end of the run.
- **Gap during Setup (centre gap, normal target in brackets):**

  | phase | ticks | gap entry → exit | normal target | note |
  |---|---|---|---|---|
  | 0 | 834–1593 | 33.8 → 43.2 m | 29.6 → 37.0 m | 760 straight ticks, lost Following |
  | 1 | 3051–3167 | 23.4 → 26.8 m | 20.7 → 24.3 m | 108 straight + 9 corner ticks, lost Following |
  | 2 | 3433–3782 | 29.5 → 35.9 m | 25.7 → 33.3 m | belief dropped |
  | 3 | 5721–5736 | 20.05 → 20.6 m | 19.1 → 19.6 m | lost Following |
  | 4 | 7030–7199 | 32.8 → 39.4 m | 29.9 → 32.4 m | ran to the end of the run |

  The gap grew in every phase (as in P5-1c).
- **Minimum:** the minimum Setup gap was 20.05 m (tick 5721, `v` 21.8 m/s), against a
  normal target of 19.06 m and `g_setup` 12.53 m (P2 needs ≤ 17.53 m). The minimum in a
  corner was 26.69 m (tick 3159). P3 had no latched straight start to evaluate.
- **Closing / lead speed:** the held-up estimate at entry was 3.4–7.7 m/s while the lead
  was faster than the attacker at the observed entries (phase 1: 27.1 vs 24.6 m/s; phase
  4: 43.3 vs 39.9 m/s).
- **Wake:** `cd_mult` in Setup had a mean of 0.995 and a minimum of 0.934 (877 ticks < 1.0).
- **Counters:** `assess_entries` 9, `setup_entries` 5, `beliefs_dropped` 8,
  `braking_point_waits` 0, `lateral_requests` 2, `closeup_ticks` 1413.

## Race-level results (TASK-4-9 R1/R2, report only)

Scratch runner copy (provenance guard removed, report hook added, deleted afterwards).

| | R1 | R2 |
|---|---|---|
| Setup entries (cars) | 122 (16) | 107 (15) |
| Setup ticks (in corners, profile decreasing) | 9652 (1899) | 9436 (1764) |
| Min centre gap in Setup | 21.55 m (tick 146734, car 23) | 20.52 m (tick 215067, car 7) |
| Contacts by kind (ticks) | start-phase 762, rear-end 0, side 0, other 0 | start-phase 666, rear-end 0, side 0, other 0 |
| Rear-end outside excluded windows | 0 | 0 |
| Criterion 3, centre-gap definition | 0 | 0 |
| Digest | `0x7edefd6b1c96ae50` | `0x47b282b651fc617c` |

All start-phase contacts are inside the excluded windows. For history only, the retained
bumper-gap definition of criterion 3 gave 0 (R1) and 3 (R2, longest 83 ticks, the
car 22 behind 21 hairpin exit); criterion 1 passed in both; criterion 4 R1 had no flag (the
known NO_EXPOSURE note).

## Re-freeze (old → new)

| Golden | P5-1c | P5-1d |
|---|---|---|
| B2 fixture 11, v1 | `0x75ec373f12de3e49` | `0x2ac1702d75660de0` (equals the pre-Phase-5 value) |
| B2 fixture 11, v2–v7 | `0x64b582ff43e002d9` | `0xdd13ba2acb424b8a` |
| task4_4 scenario (b) | `0x68af0b5a1dd01ccf` | `0x535ee14f69deef7b` |
| TASK-4-9 R1 / R2 | `0x246bad47daf47732` / `0x716e135e6f65bd79` | `0x7edefd6b1c96ae50` / `0x47b282b651fc617c` |

## Interpretation (from the evidence, no change made)

Setup now persists into the braking zone and corner, and the close-up is requested
throughout (`closeup_ticks` = Setup ticks). Setup nevertheless ended before any latched
straight start because Following was lost: the lead is not held, it is faster than the
attacker at the Setup entries and the gap grows. The cap lowers the Following target, but
the attacker is acceleration-limited behind this lead, so a lower target cannot act
(already seen in P5-1b/P5-1c). Amendment 3 item 6 applies: the next step is the bounded
physical-reachability diagnostic, before any further behaviour amendment.

Observation for the diagnostic: the profile has short plateaus between multi-stage
braking (for example a 5 m "straight" near 3310 m and 1900 m). Stations whose next
braking point is followed by such a plateau have a target straight of 5 to 15 m, so the
gain is negative and Setup is not entered there. This follows from the literal
definition of Amendment 3 item 1; no minimum length was introduced.
