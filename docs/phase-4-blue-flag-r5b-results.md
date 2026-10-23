# TASK-4-8 B2 R5B algebra observation results

2026-10-23. **ALGEBRA-ONLY OBSERVATION / NO GEOMETRY CERTIFICATE / B2 NOT FROZEN.**
Executed exactly as registered in
[the preregistration](phase-4-blue-flag-r5b-observation.md) (SHA256 `c249fec4…65331385`
verified in preflight). Inputs are the closed
[forward-settling](phase-4-blue-flag-forward-settling-results.md) `profiles.csv` and
`raw.csv`, identity-checked by SHA256, counts and 17-decimal round trip. Nothing was
regenerated. Production Driver, RNG, physics, ranking and avoidance are unchanged.

Every candidate keeps `SCALAR_UNCERTIFIED`, `BODY_UNCERTIFIED` and
`full_certificate=false`. An R5B pass is the offset-algebra prerequisite only. It is
**not a safe opportunity and not SAMPLED_SCREEN_PASS**, and nothing is interpolated
between starts.

## Outcomes

`R5b::build(0, y, d, e, Y, H, side)` on all 7,392 profiles. `SPAN_INVALID` never
appears in `proof_failure` (values are `true`/`false` only): 0 rows, 0 profiles.

| Outcome | Profiles | Candidates |
|---|---:|---:|
| R5B_PASS | 3,084 | 1,042,920 |
| R5B_POLYGON_REJECT | 4,308 | 1,460,088 |
| R5B_JUMP_REJECT | 0 | 0 |
| R5B_SPAN_INVALID | 0 | 0 |
| Total | 7,392 | 2,503,008 |

Largest exact jumps over passes: J1 = 1.739e-15, J2 = 1.590e-14 (limit 1e-10).
No profile is rejected by the jump bound.

## Relation to the closed exact ideal nonreversal

| R5B outcome | ideal_nonreversal true | ideal_nonreversal false |
|---|---:|---:|
| R5B_PASS | 1,042,920 | 0 |
| R5B_POLYGON_REJECT | 237,540 | 1,222,548 |

`REPRESENTATION_DISAGREEMENT` (R5B_PASS and not ideal_nonreversal) = **0**.
The closed ideal set (1,280,460) splits into 1,042,920 R5B passes and 237,540
polygon rejects. Those 237,540 are ideal-nonreversing candidates that the monotone
control-polygon test rejects. They are conservative rejections of a sufficient
condition (see the R5B contract), not proven reversals. All of them are in
phase 0.75. The 1,222,548 ideal-false rejects are consistent with the closed
result.

## R5B_ALGEBRA_WITH_PRIOR_IDEAL_SCREEN

Cross-tab with the closed `ideal_plus_sampled_screen`. The closed screen sampled the
old power-form polynomial, not R5B, so this is **not SAMPLED_SCREEN_PASS**.

| R5B outcome | prior screen true | prior screen false |
|---|---:|---:|
| R5B_PASS | 400,385 | 642,535 |
| R5B_POLYGON_REJECT | 72,591 | 1,387,497 |

## Per configuration and phase

Profiles are distinct profiles that occur in the group (P = pass, R = polygon reject);
candidates are per group. Each of the 18 configurations has 57,940 passing and
81,116 rejected candidates. The two sides share every R5B count; only the prior-screen
column differs by side.

| v | reaction | profiles P / R | candidates P / R | ideal true among R | prior screen true among P (side -1 / +1) |
|---:|---:|---:|---:|---:|---:|
| 20 | 0.15 | 180 / 252 | 57,940 / 81,116 | 12,614 | 21,315 / 35,613 |
| 20 | 0.20 | 193 / 271 | 57,940 / 81,116 | 12,289 | 21,354 / 35,396 |
| 20 | 0.35 | 173 / 243 | 57,940 / 81,116 | 12,433 | 20,647 / 34,454 |
| 35 | 0.15 | 160 / 224 | 57,940 / 81,116 | 13,146 | 12,856 / 27,196 |
| 35 | 0.20 | 160 / 224 | 57,940 / 81,116 | 12,801 | 13,608 / 29,599 |
| 35 | 0.35 | 160 / 224 | 57,940 / 81,116 | 12,597 | 14,498 / 31,357 |
| 50 | 0.15 | 167 / 233 | 57,940 / 81,116 | 14,219 | 8,760 / 23,607 |
| 50 | 0.20 | 202 / 278 | 57,940 / 81,116 | 14,407 | 8,901 / 24,085 |
| 50 | 0.35 | 147 / 205 | 57,940 / 81,116 | 14,264 | 9,549 / 27,590 |

| Phase | Profiles P / R | Candidates P / R | ideal true among R | prior screen true among P |
|---:|---:|---:|---:|---:|
| 0.25 | 1,162 / 1,494 | 365,022 / 469,314 | 0 | 158,897 |
| 0.50 | 900 / 1,500 | 312,876 / 521,460 | 0 | 114,170 |
| 0.75 | 1,022 / 1,314 | 365,022 / 469,314 | 237,540 | 127,318 |

The 54 per-cell tables (v, reaction, side, phase) are in `summary.json`. Profiles
in different cells overlap, so per-group profile counts do not sum to 7,392.

## Searches

156,438 searches of 16 candidates: **156,438 contain at least one R5B_PASS and 0 contain
none**, in every one of the 54 cells. A pass is the offset-algebra prerequisite for a
candidate; it says nothing about the scalar, whole-footprint, traffic or ownership
conditions, so this is not evidence of a feasible maneuver. A search without a pass
would not have been a proof of infeasibility either.

## Evaluator consistency and verification

- All 3,084 pass profiles: 7,164,132 evaluations (1,025 uniform u, 64 floats below 1
  and above 0, `eval` at S+H and 8 neighbouring floats each side): 0 violations
  (values within [y,Y], signed slope nonnegative, bitwise (Y,0,0) at s >= S+H). These
  are consistency checks, not proof.
- Independent Python `Fraction` tool (`tools/verify_blue_flag_r5b.py`): P1/P2 with
  exact binary64 rounding, polygon test and exact J1/J2 agree with Rust on all 7,392
  profiles and every field (the exact jump expansions are equal as rationals). It also
  re-derived all 2,503,008 candidate rows from the closed `raw.csv` and recounted
  `summary.json` completely: PASS.
- Unchanged regeneration: `preflight.json`, `profiles-r5b.csv`, `candidates-r5b.csv`
  and `summary.json` have identical SHA256 in the first run and the replay.
- Runtime: about 17 s for the Rust run (including hashing the 3.1 GB input), about
  50 s for the Python verifier.

## Implementation notes

- `R5b::build` requires a finite `max_span`, so the registered "no span bound" was
  realised as `f64::MAX`. Every finite positive span passes that bound, so this equals
  +infinity and changes no outcome.
- The closed CSVs print with `{:.17e}` (18 significant digits). The round-trip identity
  check and the new outputs use that same format. An initial attempt with `{:.16e}`
  aborted at the identity check before any result existed and was corrected, not tuned.
- Rust SHA256 is a local implementation validated against standard vectors and the
  manifest hashes. No dependency was added.

## Reading

R5B makes the offset algebra exactly certifiable (no epsilon, bitwise terminal) for
41.7% of profiles and 41.7% of candidates, and loses none of the closed ideal passes
except 237,540 conservative polygon rejects, all at phase 0.75. This closes the
representation question for the closed population. It does not close geometry: the
composed scalar/envelope and whole-footprint `world_to_track` interval enclosure remain
absent, reserved C2 ownership is unproven and B2 is not frozen. The next gate is the
interval enclosure design that consumes `R5b::enclose()` as its offset input.

Evidence: [manifest](evidence/blue-flag-r5b/manifest.json),
[summary](evidence/blue-flag-r5b/summary.json),
[verification](evidence/blue-flag-r5b/verification.json),
[replay](evidence/blue-flag-r5b/replay.json). Large CSV files stay in `target/blue-flag-r5b/`.
