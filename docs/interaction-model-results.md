# ADR-0011 S3 acceptance results

2026-10-27. HEAD `cdea869` (code identical to the S2 merge `f11f5aa`; later commits are docs).
Criteria: [interaction-model.md](interaction-model.md), "Acceptance (preregistered)". Every run below was
made **once**, with nothing tuned, retried or changed after seeing a result.

## Verdict

**NOT ACCEPTED_BY_TEST.** Items 3 and 4 each fail on one point, and both points are the same fact: **no blue-flag
episode reaches Outward in the 24-car field** (`NO_EXPOSURE`). Everything else passes. The disposition is an
Opus ruling (TODO NEXT).

| # | Item | Result |
|---|---|---|
| 1 | Workspace green, integration tests unchanged | PASS at S2 (not rerun; code unchanged since). See [S2 result](interaction-model.md) |
| 2 | Solo invariant bitwise | PASS at S2 (not rerun; code unchanged since) |
| 3 | TASK-4-9 R1, R2, mixed (60 min each) | **FAIL**: R1 criterion 4 is `NO_EXPOSURE`. Everything else passes in all three runs |
| 4 | Long gates | **FAIL**: the Stage C configuration is `NO_EXPOSURE`. grid_spawn, S-02, S-08 and B2 v10 pass |
| 5 | Size | reported |

## Method

- **Runner.** The registered TASK-4-9 runner (`crates/sim-core/tests/task4_9/`) refuses to start because its
  provenance hashes are the pre-ADR-0011 sources. A scratch copy (untracked, deleted before the commit) was
  used with the criteria and metric code unchanged. Added to the copy: (a) a `mixed` option (`attach_variant_racing_lines`
  plus `variants::mixed_field_params(i)`, car `i` is spec `i mod 4`, as in the ADR-0010 mixed run), (b) the contract
  extras: deadlock monitor, Pressure counters, Pressure-follower gap. The runner only observes.
- **Extras definitions.** Deadlock: a car inside the track limits, not held by race control, below 2 m/s for more
  than 300 consecutive ticks, outside the first 30 s after green. Pressure-follower gap: on every tick on which a
  driver's engagement phase is Pressure, the arc gap to its latched opponent (when ahead) minus the two half
  lengths. Reported over all lateral offsets (strict) and for same-lane pairs (`|dt| < 2.5 m`).
- **Criterion 3** is evaluated on the centre gap. The bumper-gap count is kept as history.
- Seeds: R1 `0x5C00_0001`, R2 and mixed `0x4900_0001`; 216,000 ticks (3600 s), 24 cars, default wake and avoidance,
  blue flags wired. Evidence: `target/s3-accept/{r1,r2,mixed}.{summary.txt,log,intervals.csv,digest}`.

## 1. TASK-4-9 R1, R2 and the mixed field

| | R1 (`0x5C00_0001`) | R2 (`0x4900_0001`) | Mixed (`0x4900_0001`, variants) |
|---|---|---|---|
| digest | `0xbf5a100970500aba` | `0xb66949050ce4ffe8` | `0x68e6bed59fbdfbe0` |
| 1 integrity | PASS | PASS | PASS |
| 2 rear-end outside excluded windows | PASS (0 ticks) | PASS (0 ticks) | PASS (0 ticks) |
| 3 bunching, **centre gap** | PASS (0 violations) | PASS (0) | PASS (0) |
| 3 bunching, bumper gap (history) | 0 | 0 | 0 |
| 4 blue flag | **FAIL: `NO_EXPOSURE`** | PASS (0 episodes started, reported) | PASS (0 episodes started, reported) |
| no deadlock | PASS (0; slowest on-track car 10.26 m/s at s 3341.6) | PASS (0; 10.23 m/s at s 3341.1) | PASS (0; 11.28 m/s at s 3338.4) |
| Pressure entries > 0 | PASS (216; cars 2: 63, 21: 142, 17: 6, 5 others 1) | PASS (204; cars 2: 65, 21: 130, 17: 6, 3 others 1) | PASS (226; cars 21: 172, 17: 52, 2 others 1) |
| min bumper gap of a Pressure follower >= 2.0 m, strict | PASS (10.21 m; 0 ticks below 2.0) | PASS (10.09 m; 0 ticks) | PASS (13.01 m; 0 ticks) |
| same-lane only | 11.95 m | 11.84 m | 13.43 m |
| overtakes (history) | 0 | 0 | 0 |
| laps per car | 40 to 41 | 40 to 41 | 40 to 41 |
| retirements | 0 | 0 | 0 |

Pressure-follower gap minimum, location: R1 and R2 at tick 16958 and 16959, car 21 behind car 20, s about 3352.5
(hairpin exit), lateral offset 3.4 m; mixed at tick 33207, car 21 behind car 20, s 3351.7, lateral offset 4.3 m.
Pressure samples (opponent ahead): 49,216 (R1), 47,576 (R2), 59,949 (mixed); the Pressure time is concentrated in cars
2, 17 and 21.

### Contacts by kind, with locations

| Kind | R1 | R2 | Mixed |
|---|---|---|---|
| start phase | 99 ticks, 4 runs | 38 ticks, 2 runs | 39 ticks, 2 runs |
| rear-end (any) | 0 | 0 | 0 |
| side | 0 | 0 | 0 |
| other | 0 | 0 | 0 |

All contacts are in the start phase, both cars `Avoiding`, on the start straight, side axis, depth at most 0.025 m,
inside the excluded start window: R1 cars 2-3 at s 4126.7 (tick 255) and cars 4-5 at s 4117.5 to 4124.4 (ticks 266,
382, 447); R2 cars 2-3 at s 4126.8 (tick 257) and 4-5 at s 4117.6 (tick 269); mixed cars 2-3 at s 4126.8 (tick 256)
and 4-5 at s 4117.6 (tick 267). No attributable
contact and no monitor event in any window.

### Blue flag in the 24-car field (the failing point)

| | R1 | R2 | Mixed |
|---|---|---|---|
| flags issued | 31 | 29 | 25 |
| episodes started (Outward) | 0 | 0 | 0 |
| episodes missed before Outward | 27 | 25 | 23 |
| attributable contact ticks | 0 | 0 | 0 |
| in-window monitor events | 0 | 0 | 0 |

R1 reason ticks (sum over cars): `PasserNotClosing` 50,151, `AvoidanceActive` 7,836, `PathBusy` 1,177, `LowSpeed` 3,150,
`PerceptionDelay` 497; `Blocked`, `Geometry`, `NoSide`, `ReturnBlocked` all 0. All flags are issued in the last
third of the race (first at tick 179,129), by passer car 0 to cars 19 to 23. R1 requires at least 1 flag and at
least 1 completed ordinary or deadline Return (Stage C criterion 1). 31 flags and 0 episodes is `NO_EXPOSURE`, which
is not a pass. R2 and the mixed field have no such requirement (zero episodes is reported).

Observation, not a criterion: laps per car are 40 to 41 here against 36 to 37 in the earlier TASK-4-9 records.

## 2. Long gates

| Gate | Result | Evidence |
|---|---|---|
| `grid_spawn` B2 ten-lap, varied abilities (default) | PASS: 24/24 cars, 10 laps, clean episodes 0, incident episodes 0, grid-start episodes 4 (worst 0.029 m), D5 total contacts 0 (150 s) | `t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report` |
| `grid_spawn` B2 ten-lap, avoidance enabled | PASS (152 s) | `t_core_grid_b2_ten_laps_avoidance_enabled` |
| S-02 circle, wake-off baseline | PASS | `t_diag_task4_6_s02_circle_wake_off_baseline` |
| S-02 circle, wake-on (the recorded circle-limited PASS) | PASS | `t_core_task4_6_s02_circle_wake_on_is_safe_and_observed` |
| S-02 legacy dirty-air (two balanced cars, 6 laps) | FAIL at S-02(b) non-vacuity, 0.0% of ticks in the close/aligned band (need 20%). **The same FAIL, same 0.0%, at `e1b69f8`** (checked in a scratch worktree), so ADR-0011 did not change it. The scenario is the one `phase-4-aero-wake-s02.md` replaced because it is vacuous (1.3% on `0bcadb4`) | `t_core_task4_6_s02_dirty_air_does_not_fully_close_gap` |
| S-08 matrix (399 s) | PASS: avoidance on, T_ONSET 4.0 s: 108 episodes, valid 72, secondary 2 (**2.8%**, gate < 10%), blocked 0 (0.0%, gate <= 10%); by type: spin 0/24, stopped 0/32, slow 2/16. Non-vacuity (avoidance off): N-2 realised collisions 12/16 (75.0%, stopped 8/8, slow 4/8, spin n=0 not applicable), N-3 straight pool 16/16, N-0 speed realisation 1.000 at all three locations. Report-only T_ONSET 2.0 s: valid 104, secondary 13 (12.5%) | `t_core_task4_7_s08_matrix` |
| Stage C configuration (24 cars, seed `0x5C00_0001`, stop rule), run plus bitwise replay | **FAIL: `NO_EXPOSURE`**. Criteria: (1) flags 31, completed episodes 0, **not met**; (2) attributable contacts 0, met; (3) in-window monitor events 0 (0 checked car-ticks in window), met; (4) replay identical (`0xbf5a100970500aba`, 216,000 ticks, summary identical), met; (5) flag-free digest is the regular suite (S2: green). The run digest equals R1's | scratch run of the unchanged Stage C runner, `target/s3-stage-c/` |
| B2 fixtures v10 | PASS: 10/11 (fixtures 1 to 7 and 9 to 11 pass; **#8 fails, the known fixture limit**, `wrap_crossed false`, first Outward tick 902 at s 3606.5, one episode started and completed before the seam). The 14 helper tests of the file also pass (24 passed, 1 failed) | `target/blue-flag-b2-fixtures-v10-s3/` |

Previous record for S-08: the docs hold no numeric record of the avoidance-on matrix on this line (older TODO
history shows 19.0% before TASK-4-7c and the later green gate), only the abandoned lateral-redesign branch, which
stopped at N-2 (50.0%, n = 16). The gate result now is a pass with margin, so it is not worse than any
recorded state.

## 3. Size (`git diff e1b69f8 HEAD -- crates/`)

| | files | added | removed |
|---|---|---|---|
| `crates/` total | 103 | 2,293 | 48,020 |
| of which outside `tests/` (production and unit tests) | 40 | 2,015 | 18,249 |
| of which integration tests (`crates/*/tests/`) | 63 | 278 | 29,771 |

Net: 45,727 lines removed. The S2 delta alone (against `bda2ba8`) is in [interaction-model.md](interaction-model.md).

## 4. For the Opus ruling

1. **The only failing point is blue-flag exposure in the 24-car field.** Flags are now issued (31, 29, 25, all late
   in the race, passer car 0 against the back of the field), but every episode ends `Missed` before Outward with
   `PasserNotClosing` the dominant reason (50,151 ticks in R1) and `AvoidanceActive` second. Attributable contacts and
   in-window monitor events are 0, so nothing unsafe was observed; the exposure condition is what is missing.
2. The same `NO_EXPOSURE` was the earlier TASK-4-9 R1 finding (0 flags then), which Opus accepted with a note
   (Phase 4 ACCEPTED WITH NOTE). The S3 criteria do not carry that note, so the strict reading is FAIL and the
   disposition is left to Opus. The B2 behaviour itself is exercised by the B2 v10 fixtures (10/11 as before).
3. S-02 legacy dirty-air is a pre-existing FAIL of a superseded scenario; the circle gate passes.

## Opus ruling on S3 (2026-10-27)

- **Items 1–3 (safety and interaction): PASS** in R1, R2 and the mixed field.
  - Integrity, rear-end and centre-gap bunching all pass.
  - There are no deadlocks.
  - Pressure entered 204–226 times, with a minimum follower bumper gap of
    10.1–13.0 m against the 2 m required.
  - Contacts occurred in the start phase only.
- **Long gates:** grid_spawn B2, S-02 (circle), S-08 (2.8% against the 10%
  gate) and B2 v10 (10/11, #8 the known limit) all PASS. The legacy S-02
  dirty-air test fails identically at e1b69f8; it is superseded and vacuous.
- **Criterion 4 / Stage C in R1: NO_EXPOSURE, not a safety failure.** The
  diagnostic (scratchpad `s3/diag_b2.md`) shows two causes:
  - **Range.** The passer never comes within D_init of a yielder: its
    sustained closing is 0.2–0.5 m/s, and flags are issued at hairpin
    geometry. That holds on 100% of the PasserNotClosing ticks.
  - **Timing.** The first flag comes 22 minutes later than at e1b69f8, leaving
    10 minutes, against completed windows of 333–1,148 s at e1b69f8.

  This is not caused by v_G: the passer is FreeAir on 98% of flagged ticks.
  There are 0 attributable contacts and 0 in-window monitor events. As for
  Phase 4, this is **accepted with a note**: natural-race exposure to the
  blue-flag manoeuvre is too low to observe in 60 minutes at the current pace
  spread. The behaviour itself is covered by B2 v10. A time-based trigger
  (`yielding.rs:1130`) is recorded as a future design option. It is not
  applied here, because the authority values are preregistered.
- **Verdict:** ADR-0011 is `ACCEPTED_BY_TEST (ADR-0008)` with the exposure note.
  A bounded independent Opus audit follows.


# ADR-0011 audit fixes: verification (2026-10-27)

Code: `7d1d8e8` (N1 to N5 and N7 of "Audit result and fixes" in [interaction-model.md](interaction-model.md)).
Each run below was made once, nothing tuned or retried. N6 and N8 are not part of this change.

## Verdict

The fixes keep the solo invariant bitwise and every behavioural test passes (workspace `--no-fail-fast`: no failure;
fmt, clippy `-D warnings` and diff-check clean). The one behavioural casualty, B2 v10 #5, is re-placed in fixtures v11
(10/11, #8 the known fixture limit). R1, R2 and the mixed field pass criteria 1 to 3, the deadlock and the Pressure
extras; R1 criterion 4 is still `NO_EXPOSURE` (the accepted note of the S3 ruling).

## Re-frozen digests (old to new)

| Test | Old | New |
|---|---|---|
| `sim-driver` avoidance golden (stopped car 90 m, 2 cars) | `0xd76a18cae952d79d` | `0xe8ff07a852fc2b2a` |
| `task4_4_inactivity` (b) | `0xaa8fa0aba7ffca0b` | `0x8f2aaf4bbd4456f4` |
| `blue_flag_transport` frozen pre-B1 trace (2 tests) | `0xd9d313fca69f0754` | `0x5689a371b498a76f` |
| `blue_flag_transport` straight launch (refreshed signals) | `0x6529d026b9523d2d` | `0xc5c00dc915602d3e` |
| B2 fixture 11 flag-free baseline | `0x3da150341f7beb3e` | `0xe0f8897df0eff156` |

Unchanged: `task4_4` (a) and (c), the `sim-driver` no-signal scenario and capture goldens (solo, bitwise).
The registered TASK-4-9 digests are not re-registered (see Method).

## B2 fixtures

v10 #5 (`blocked_return`, passer 90 m behind) no longer has a closing passer after N5 (-1.6 m/s, no trigger in 90 s,
no contact, no monitor event; ruling in interaction-model.md). Re-placed in v11 from the existing closing-passer layout
of fixtures 1, 3, 4, 7 (flag-free only, predicate unchanged): **10 of 11 PASS**, #8 fails as in v10, 0 contacts or
monitor events. [Results v11](phase-4-blue-flag-b2-fixture-results-v11.md). The v10 runner and spec are removed.

## TASK-4-9 R1, R2 and the mixed field

Method as in S3 above: a scratch copy of the harness (untracked, deleted before the commit), criteria and metric code
unchanged, plus the `mixed` option and the extras (deadlock, Pressure counters, Pressure-follower gap), run on `7d1d8e8`
with seeds R1 `0x5C00_0001`, R2 and mixed `0x4900_0001`; 216,000 ticks, 24 cars, blue flags wired (about 8.5 min each,
three in parallel). Evidence: `target/s3-audit/{r1,r2,mixed}.{summary.txt,log,digest}`. The digests below are the
current-code digests; the registered R1/R2 digests are not re-registered.

| | R1 | R2 | Mixed |
|---|---|---|---|
| digest | `0x8493cd3977fb43a5` | `0x25f792b2d57e602e` | `0xec3b83d43705acf8` |
| 1 integrity | PASS | PASS | PASS |
| 2 rear-end outside excluded windows | PASS (0 ticks) | PASS (0) | PASS (0) |
| 3 bunching, **centre gap** < 6 m for > 1 s | PASS (0 violations, longest 0 ticks) | PASS (0) | PASS (0) |
| 3 bunching, bumper gap (history) | 0 | 0 | 0 |
| 4 blue flag | **`NO_EXPOSURE`**: flags 31, started 0, completed 0 (missed 27) | PASS (flags 34, started 0, missed 30; zero episodes reported) | PASS (flags 27, started 0, missed 24) |
| deadlock (on-track, not held, < 2 m/s for > 5 s) | 0; slowest on-track car 10.22 m/s at s 3342.7 | 0; 10.04 m/s at s 3333.9 | 0; 10.09 m/s at s 3341.9 |
| Pressure entries | 202 (car 21: 113, car 2: 51) | 216 (car 21: 128, car 2: 59) | 189 (car 21: 136, car 17: 30) |
| Pressure samples (opponent ahead) | 47,543 | 54,354 | 64,499 |
| min bumper gap of a Pressure follower, any lateral offset (>= 2.0 m required) | 9.38 m (tick 11550, car 21 behind 20, s 3352.5, \|dt\| 3.3 m) | 9.55 m (tick 5838, car 19 behind 18, s 3312.3, \|dt\| 1.8 m) | 12.09 m (tick 16772, car 21 behind 20, s 3297.3, \|dt\| 4.9 m) |
| same lane (\|dt\| < 2.5 m) | 11.00 m | 9.55 m | 12.13 m |
| ticks below 2.0 m | 0 | 0 | 0 |
| overtakes | 0 | 0 | 0 |
| laps per car / retirements | 40 to 41 / 0 | 40 to 41 / 0 | 40 to 41 / 0 |

Contacts by kind (all start phase, on the start straight at s 4077 to 4132, side axis, depth at most 0.026 m, inside
the excluded start window, no attributable contact, no monitor event in any window):

| Kind | R1 | R2 | Mixed |
|---|---|---|---|
| start phase | 344 ticks, 8 runs | 273 ticks, 8 runs | 278 ticks, 6 runs |
| rear-end / side / other | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 |

Against the S3 runs (99 / 38 / 39 start-phase contact ticks in 4 / 2 / 2 runs) the start-phase contact count is higher
(more pairs: cars 6-7 and 13-14 now touch as well, always at depth below 0.03 m, ticks 247 to 351 after the green flag at
120). Reported, not investigated here; they are outside the criteria's windows.

Observations. Blue flags: 31 / 34 / 27 issued, none reaches Outward (the S3 pattern, `PasserNotClosing`
dominant); the exposure note of the S3 ruling stands. Overtakes stay 0 (no overtaking behaviour exists yet, the next
slice). Laps per car are unchanged at 40 to 41.
