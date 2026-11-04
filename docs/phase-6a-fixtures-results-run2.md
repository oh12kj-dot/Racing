# Phase 6A fixtures — run 2 (2026-11-03/04, preregistered fb95390 + 79f7532)

Run once, unmodified, after the preregistration commits. **FAIL → stop-rule failure 2: back to the user.**
Nothing was tuned or rerun. Evidence: `docs/evidence/phase-6a/fixtures-run2/` (solo verdicts/JSON),
`docs/evidence/phase-6a/run2/races-summary.txt`; full race log under `target/phase6a-run2-races/`.

## Solo fixtures — all PASS

| Fixture | Verdict | Detail |
|---|---|---|
| F1 tyre only | PASS | slope 0.0516 s/lap |
| F2 fuel only | PASS | 1.504 kg/lap; slope −0.0237 s/lap |
| F3/F5/F6/F-REP | PASS | slope 0.0296; axles 84.9 / 96.0 C, spread 11.2, lap-max 103.6; 0 off-track; repeatable |
| F4' cold start | PASS | 0 off-track, 0 recoveries over 600 s |
| F7 b/c/d | PASS | slopes 0.037/0.025/0.021; most-worn 0.398/0.357/0.347 |
| A6' | PASS | perception on: 0 off-track; g_plan forced 1.0: 3470 off-track ticks (discriminating valid) |

## Races (24 cars, 60 min, race_default, original seeds)

| Race | 1a | 1b episodes | 2 | 3 | 4 | 5 | Verdict |
|---|---|---|---|---|---|---|---|
| R2 | PASS | PASS: 2 (22.4 s, 8.5 s) | PASS | PASS | PASS | PASS (max 113.5 C) | **PASS** |
| mixed | PASS | **FAIL**: 3, two > 60 s, one open at the finish (car 22 off for 1354.7 s from s 2357.8) | PASS | PASS | **FAIL** (5 flags, 10 attributable contact ticks) | PASS | **FAIL** |
| R1 | PASS | **FAIL**: 23 episodes (car 15: 9, car 6: 6), five > 60 s, three open | **FAIL** (4 ticks) | PASS | **FAIL** (203 flags, 456 contact ticks) | PASS (max 143.8 C) | **FAIL** |

Information:
- Per-car lap-time slope: R2 mean 0.072, mixed 0.078, R1 mean 0.259 (max 1.83) s/lap.
- Rank changes between 10 s samples: R2 7, mixed 30, R1 68.

Observations (not diagnosed):
- R2 and solo behave as designed.
- mixed: one car ends stranded off track (open 1355 s). This matches the recorded REJOIN defect: a small
  excursion is held off track.
- R1: from ~32 min (tick 115806) a few cars (15, 6, 22) leave the track repeatedly, three end stranded, and
  tyres reach 143.8 C. The same seeds' run 1 had the same collapse pattern; Amendment 3c reduced it in the
  dev races and R2, but not on the R1 seed.

## Closure (2026-11-04, user decision)

**Phase 6A: ACCEPTED WITH NOTES.** The user chose this after stop-rule failure 2, on the recommendation relayed
in the session ("推奨でお願いします").
- Accepted: all solo fixtures and race R2.
- Conditional, recorded as they are and not re-tuned: R1 and mixed fail criterion 1b (and 2/4 as tabled above).
- Reading of the notes, not yet proven: real GT cars change tyres before they collapse, so 6B is expected to
  address R1's collapse after 32 min; the mixed stranded car matches the REJOIN defect. Both are re-judged by
  re-running R1/R2/mixed in 6B acceptance.
- Criterion 1a/1b applies to the 6A races only and was written after seeing dev data (§13d).

## Opus audit (2026-11-04)

**APPROVED WITH NOTES.** No CRITICAL or blocking findings. Invariants, off path, perception boundary, physics,
feature gating and scope were checked against the diff from 261fa17. U11 was run; the goldens and a mutation test
were not run by the audit. Low findings:
1. `world.rs:403` `driver_mut_for_tests` is public and ungated.
2. `vehicle.rs:161` design-load arithmetic runs on off-path constructors (result unread, no bits change; breaks
   §1 Note 1 literally).
3. `u11_source.rs:185-202` does not assert the `perception.rs` `grip_usage` count.
4. `vehicle.rs:628` `slip_energy_split_j` is not rolled back (telemetry).
5. `consumable.rs:186-188` `validate` allows `f_w(1) <= 0`.
6. Cleanup: `have_plan` write-only (`driver.rs:222`); stale doc (`driver.rs:931`).

Watch item: `engagement.rs:1055/1248` read the reference profile for attacks; recheck when commits are re-enabled.
