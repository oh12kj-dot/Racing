# TASK-4-8 B2 R5B algebra observation preregistration

2026-10-23. **OPUS PREREGISTRATION / TEST-ONLY / B2 NOT FROZEN / NOT IMPLEMENTED.**
Registered before execution. No R5B result on asset data has been observed.
It applies the [R5B contract](phase-4-blue-flag-offset-representation.md) to
the closed [forward-settling population](phase-4-blue-flag-forward-settling.md).
The only changed variable is the offset representation and its evaluator.
The closed observation, its counts and its failures stay as recorded.

## Question

For the registered 2,503,008 candidates, which ones obtain the R5B exact
certificate? That certificate covers the initial value, the terminal (Y,0,0),
signed nonreversal and range including boundary contact, plus the initial
derivative jump. How does that set relate to the earlier exact ideal
nonreversal result? This is an **algebra-only** question. It is not geometry,
body, traffic, ownership or B2 acceptance.

## Fixed inputs (identity-checked, never regenerated)

The inputs are the closed observation's outputs under
`target/blue-flag-forward-settling`. Before use, each must match the SHA256 in
[its manifest](evidence/blue-flag-forward-settling/manifest.json):

- `profiles.csv` `1eca90a4…a6c6a26f`: 7,392 binary64 profiles
  (y,d,e,end=Y,span=H,side). Values are printed with 17 significant digits,
  and each must re-print bitwise identically after parsing.
- `raw.csv` `7e574394…060ba169`: 2,503,008 rows. Each row's `profile_id`
  links a candidate to its profile.

A hash mismatch, a profile count other than 7,392, a row count other than
2,503,008, or a non-round-tripping value is an identity failure. It aborts the
run, with no partial counts. No asset is reloaded and no geometry is recomputed.

## Procedure

1. For each profile, call `R5b::build(0, y, d, e, Y, H, side, +∞)` from
   `blue_flag_r5b`. The span/half-lap validity is inherited from the closed row
   (`proof_failure` containing `SPAN_INVALID`) and is not recomputed. The
   outcome is one of `R5B_PASS`, `R5B_POLYGON_REJECT`, `R5B_JUMP_REJECT` or
   `R5B_SPAN_INVALID`. Record P0..P5 (17 significant digits), J1 and J2
   (exact, plus a once-rounded value), and the three polygon comparison results.
2. Evaluator consistency, on every `R5B_PASS` profile only: 1025 uniform u,
   the 64 binary64 values just below 1 and just above 0, and `eval(s)` at
   s=S+H and at its neighbouring floats. Assert every value is in [y,Y],
   σq_s≥0, and bitwise (Y,0,0) at s≥S+H. Any violation is an implementation
   error that invalidates the run. These checks are consistency, not proof.
3. Independent exact check: a Python standard-library `Fraction` tool
   recomputes P1/P2 from the profile with exact rounding semantics, the
   polygon test and J1/J2 for all 7,392 profiles. It must agree with Rust on
   every field.
4. Stream `raw.csv` once and map every candidate to its profile outcome.

## Reported counts (all overlapping categories kept separate)

- Profiles and candidates in each R5B outcome. Also give them per
  configuration (v, reaction, side) and per phase.
- Cross-tab of candidates by R5B outcome × the closed `ideal_nonreversal`.
  `R5B_PASS ∧ ¬ideal_nonreversal` is reported as `REPRESENTATION_DISAGREEMENT`.
  It can arise legitimately, because rounding P1/P2 may change the polygon, so
  it is diagnostic. It is not an error.
- Cross-tab of R5B outcome × the closed `ideal_plus_sampled_screen`. It is
  named `R5B_ALGEBRA_WITH_PRIOR_IDEAL_SCREEN`. This is **not**
  `SAMPLED_SCREEN_PASS`, because the closed screen sampled the old power-form
  polynomial, not R5B.
- Per-search counts: searches with at least one `R5B_PASS`, and searches with
  none. A search with no pass is not a proof of infeasibility.
- The maximum J1/J2 over passes, and the count rejected by the jump bound.

Every candidate keeps `SCALAR_UNCERTIFIED`, `BODY_UNCERTIFIED` and
`full_certificate=false`. The closed run had no sound composed-scalar or
whole-footprint enclosure, and this run adds none. An R5B pass is therefore
the offset-algebra prerequisite only. It is not a safe opportunity, and it is
not interpolated between starts.

## Evidence and replay

- Outputs go to `target/blue-flag-r5b/`: `profiles-r5b.csv` (one row per
  profile), `candidates-r5b.csv` (one row per candidate: id, profile_id,
  outcome, carried closed flags), `summary.json`, and the Python verification
  output.
- Before the run, record HEAD, the dirty-diff identity, this document's
  SHA256, the source SHA256 values and both input hashes in `preflight.json`.
- After the run, regenerate every output once, unchanged, and compare all
  SHA256 values. Any drift invalidates the run.
- Commit compact evidence (manifest, summary, verification) under
  `docs/evidence/blue-flag-r5b/`. Large CSV files stay under `target/`.
- No constant, threshold (including 1e−10), grid, phase, asset or budget is
  tuned in response to results. A changed design needs a new dated
  preregistration, and this run's results are retained.

## Verification before the run

Run the targeted release `blue_flag_r5b` tests, the module's identity-failure
tests (wrong hash, wrong count, non-round-trip value), fmt, clippy with
warnings denied, and diff check. The run itself is an `#[ignore]` observation
test under `feature="observation"`.

## Next gate after this observation

Whatever the count, the next prerequisite is unchanged: a sound interval
enclosure of the composed scalar/envelope and the production whole-footprint
`world_to_track` projection. R5B's `enclose()` supplies its offset input. A
zero R5B pass count would instead return the question to representation
design (for example degree elevation) under a new preregistration.
