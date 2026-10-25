# Phase 5 P5-1f results (Setup owns its opponent)

2026-10-25. Fixture `phase5_p5_1f` (spec 0e3e813, behaviour ba61214, Amendment 5 items 1 to 4). It ran
once; the digest is `0x72e00a60d553aa31` and the repeat run gave the same digest. Evidence:
`target/phase5-p5-1f/fixture.log`. Nothing was rerun or tuned.

**Verdict: FAIL (P2 and P3).** P1, P4 (`cd_mult` < 1 in Setup), P5 (no contact), P6 (repeatable)
and P7 (the Setup phase contains corner ticks) passed.

Behaviour: Setup latches its opponent and tracks it by id in the full delayed snapshot while it is
ahead with a centre gap of at most 120 m, whatever the Decision mode, perceived gap or lane. It
ends only on a gap above 120 m, an opponent no longer ahead (or gone), suppression and the
Amendment 3 straight rules. The Setup longitudinal rule (Amendment 4) applies in every section and
mode, with `v_lead` and the gap of the latched opponent. Assess keeps its opponent through a
Following-mode loss for 600 ticks (10 s, from the first lost tick, restarted when Setup is left)
under the same gap condition. No new RNG; outside Setup Following is unchanged.

## Fixture

- **Setup phases:** 1 phase, 819 Setup ticks (802 straight, 17 corner), ticks 5720 to 6538. P5-1e had
  5 phases and 1409 ticks. Latched straight starts reached inside Setup: 0.
- **How it ended:** by the Amendment 3 straight rule (`setup_exits_straight_end` 1) at tick 6539, at
  the end of the 520 m target straight (no Commit exists yet). The belief stayed in Assess (mode
  FreeAir, true gap 36.06 m). No Setup phase ended by lost Following or by the 120 m limit.
- **Why only one phase:** Assess now persists, but the gain stayed non-positive on every earlier
  straight (for example -18.5 at tick 135, -42.2 at tick 2032, -41.3 at tick 4502; gaps 30 to
  53 m). The first positive gain (+17.0, gap 19.2 m, closing 3.5 m/s) came at tick 5690 after a
  hairpin; Setup began at tick 5720.
- **Minimum Setup gap:** 20.17 m at the entry tick 5720 (`v` 22.0 m/s), normal target 19.22 m,
  `g_setup` 12.61 m (P2 needs ≤ 17.61 m). Minimum in a corner 35.63 m (tick 6522). The `v_hold`
  band (`g_setup + 5 m`) was never entered.
- **Gap trajectory of the phase** (centre gap; attacker v / lead v in m/s):

  | tick | 5720 | 5760 | 5880 | 6000 | 6120 | 6240 | 6360 | 6480 | 6539 (end) |
  |---|---|---|---|---|---|---|---|---|---|
  | gap (m) | 20.17 | 21.43 | 23.77 | 24.75 | 26.64 | 29.26 | 32.47 | 35.05 | 36.06 |
  | attacker v | 22.7 | 25.5 | 32.9 | 37.0 | 40.1 | 42.9 | 45.0 | 46.8 | 47.2 |
  | lead v | 25.6 | 27.4 | 33.5 | 37.7 | 41.3 | 44.3 | 46.4 | 48.0 | 47.8 |

  The gap grew throughout, as in P5-1b to P5-1e. The lead was faster than the attacker at every
  sampled tick (2.9 m/s at entry, 0.6 to 1.7 m/s later). `v_used = v_free` throughout (30 to 57 m/s,
  7 to 10 m/s above the attacker's speed): the Setup target again never limited the attacker.
  The attacker's lateral position moved to the lead's line (`t` +0.9 at tick 5760, +5.7 to +6.1 until
  tick 6120, -2.0 at tick 6360, -3.7 at tick 6480).
- **Wake:** `cd_mult` in Setup mean 0.970, minimum 0.932 (659 ticks < 1.0).
- **Counters:** `assess_entries` 4, `setup_entries` 1, `beliefs_dropped` 3 (Assess beliefs dropped
  at ticks 1854, 4373, 5538 with the mode FreeAir, by the 10 s window), `setup_exits_straight_end`
  1, `lateral_requests` 2, `closeup_ticks` 819, `tracked_without_following_ticks` 3581 (Assess and
  Setup).

## Free-air speed ratios (item 4)

Speed divided by the car's own free-air speed at its own station (free-air second lap, one car,
as in `diag_p5_reachability`), averaged over the Setup ticks; section from the attacker's station.

| section | ticks | attacker mean (min, max) | lead mean (min, max) | attacker / lead |
|---|---|---|---|---|
| straight | 802 | 0.948 (0.861, 0.989) | 0.999 (0.997, 1.001) | 0.9485 |
| corner | 17 | 0.931 (0.930, 0.933) | 1.000 (1.000, 1.000) | 0.931 |

(One phase, so the per-phase and the total rows coincide.) The lead runs at its own free-air pace.
The attacker runs 5.2% below its own free-air speed on the straight (minimum 0.861 at the entry,
where it leaves a hairpin at 22.7 m/s while the lead is at 25.6 m/s) and 6.9% below in the corner. A
residual straight-line deficit therefore remains in Setup although the longitudinal target is not
limiting. This run does not show its cause (candidates not examined: the lateral move to the
lead's off-line position, the throttle law, the powertrain, the slow exit from the preceding
hairpin).

## Race-level results (TASK-4-9 R1/R2, report only)

Scratch runner copy (provenance guard removed, Setup report hook added, deleted afterwards).

| | R1 | R2 |
|---|---|---|
| Setup entries (cars) | 104 (16) | 115 (15) |
| Setup ticks (in corners, profile decreasing) | 30768 (3824) | 28123 (4541) |
| Min centre gap in Setup | 21.66 m (tick 146741, car 23) | 20.77 m (tick 215069, car 7) |
| Contacts by kind (ticks) | start-phase 762, rear-end 0, side 0, other 0 | start-phase 666, rear-end 0, side 0, other 0 |
| Rear-end outside excluded windows | 0 | 0 |
| Criterion 3, centre-gap definition | 0 (longest 0 ticks) | 0 (longest 0 ticks) |
| Overtakes | 0 | 0 |
| Digest | `0xb766d3cf6716d3ca` | `0xd8d82d2e7248dc35` |

All start-phase contacts are inside the excluded windows. For history only: the retained
bumper-gap definition of criterion 3 gave 2 violations in each run (car 22 behind 21 near
s 3331, longest 120 ticks in R1 and 80 in R2); criterion 4 R1 had no flag (the known NO_EXPOSURE
note, scratch printed it as a FAIL because exposure was required). Setup ticks are about three
times those of P5-1e (R1 9652, R2 9434) because Setup now persists through Following loss, but the
minimum Setup centre gap is unchanged in size (about 21 m against `g_setup` of 12 to 20 m) and no
overtake occurs.

## Re-freeze (old → new)

| Golden | P5-1e | P5-1f |
|---|---|---|
| task4_4 scenario (b) | `0xee04ed74250d4ee4` | `0x7077a7d744c6411d` |
| B2 fixture 11, v1 | `0x2ac1702d75660de0` | unchanged |
| B2 fixture 11, v2–v7 | `0xdd13ba2acb424b8a` | `0x0678d5149006a867` |
| TASK-4-9 R1 / R2 | `0x42b72a65b861746d` / `0x9cc5dc73fa92850f` | `0xb766d3cf6716d3ca` / `0xd8d82d2e7248dc35` |

## Interpretation (from the evidence, no change made)

Keeping the opponent removed the early Setup ends (no phase ended by lost Following), and the
Setup phase now spans a whole target straight, but the gap still opens from 20 m to 36 m because
the attacker is slower than the lead on that straight while running 5% below its own free-air speed.
Amendment 5 item 5 applies: the free-air ratios above are the evidence for the next ruling. The
next step is an Opus ruling; no further amendment is made here.
