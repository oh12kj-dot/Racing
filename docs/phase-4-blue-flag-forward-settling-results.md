# TASK-4-8 B2 forward-settling observation

2026-10-02. **LIMITED OBSERVATION / NO GEOMETRY CERTIFICATE / B2 NOT FROZEN.**
Preregistered on 2026-10-01 in [the fixed contract](phase-4-blue-flag-forward-settling.md).
Both complete runs pass exhaustive accounting and input-identity checks. All six
unchanged regenerated output SHA256 values match. This is not B2 or Stage C
acceptance. Production Driver, RNG, physics,
ranking, confirmed laps, wake and avoidance behavior are unchanged.

## Population and interpretation

All 2,897 original starts, 18 speed/reaction/side configurations, three phases
and 16 endpoint/span pairs were retained: **2,503,008 candidates**, grouped into
**156,438 exhaustive searches**. No survivor filtering, extra optimization,
threshold/margin tuning, asset changes or seeds were used. The terminal probe
is 5m, not a passing or indefinite-hold policy.

The 7,392 distinct binary64 initial-condition/coefficient profiles are certified
with exact Fraction arithmetic, square-free Sturm root isolation and rational
interval polynomial evaluation. Coefficient rounding and a separate conservative
binary64 evaluation-error enclosure are recorded. Root brackets, extrema and
six endpoint residuals accompany the observations. No negative-slope epsilon
pass is permitted. All endpoint residuals are below the registered 1e-10
consistency threshold; that threshold is not a physical clearance tolerance.

| Outcome | Candidates |
|---|---:|
| Ideal polynomial has nonreversing offset slope | 1,280,460 |
| Ideal nonreversal plus sampled scalar/yaw-box screens | 472,976 |
| Rounded polynomial passes sign and endpoint-range enclosures | 0 |
| ALGEBRA_PASS including evaluation enclosure | 0 |
| SAMPLED_SCREEN_PASS including ALGEBRA_PASS | 0 |
| Full geometry certificate | 0 |

The second row is a diagnostic category, **not SAMPLED_SCREEN_PASS or a safe
opportunity**. It combines ideal-polynomial algebra with numerical screens on
the rounded-coefficient representation. It proves neither that the rounded
implementation settles safely nor that any real maneuver can start.
Offset C2 is distinguished from the reference/world path: the reference
is C1, and Planner's cached curvature composition is not differential curvature
of the world curve.

Rounded coefficients have exactly negative terminal derivatives in 1,738,760
candidates; another 710,420 have unresolved nonreversal enclosures. The remaining
53,828 have rounded-slope PASS only, not full polynomial certification.
Zero rounded-polynomial passes
also include unresolved/disagreeing endpoint-range bounds. Evaluation enclosures
at structural zero derivatives do not receive a numerical tolerance pass. The
uniform positive evaluation-error bound also expands the offset range at its
touching endpoints: that enclosure alone cannot certify exact boundary contact.
Zero ALGEBRA_PASS therefore includes a limitation of the enclosure and does not
prove actual floating-point reversal in every candidate. These
results reject this representation/certificate combination; they do not prove
that every forward-settling representation is mathematically impossible.

## Necessary sampled failures

| Gate | Candidates failing a sampled screen |
|---|---:|
| Center headroom with half-width + 1m | 1,233,055 |
| Yaw-projected curvilinear box with 1m | 1,244,399 |
| Unfloored denominator >= .5 | 0 |
| Heading addition <= .15rad | 138,919 |
| Actual-bank lateral envelope | 669,183 |
| Planner bank0/sign1 lateral envelope | 669,442 |

Categories overlap and are not summed. Both envelopes are retained separately.
Prefix, continuation, endpoint probe, worst sampled coordinates and metrics
are recorded for each candidate. Sample points include the original <=5m grid,
actual interpolation knots, shifted heading knots, frame/section/seam knots,
polynomial critical-point enclosures and 1001 continuation samples. Original
prefix derivative extrema are also included.

Every candidate receives `SCALAR_UNCERTIFIED` and `BODY_UNCERTIFIED`.
Conservative interval extensions for the composed scalar/envelope functions and
the production whole-footprint `world_to_track` projection are unsupported and
rejected; no point/corner or curvilinear-box result overrides that rejection.
The registered subdivision budgets do not convert unsupported gates into
certificates. No claim of between-sample containment, traffic reservation,
reachable uncertainty, finite hold/return or closed-loop acceptance follows.

All searches exhausted exactly 16 pairs. 73,688 report `ALL_PROVEN_FAIL` from
exact algebraic failures for all registered pairs; 82,750 report
`NO_CERTIFICATE`. These labels apply only to the finite registered search.
Point-screen failures remain numerical diagnostics rather than exact proofs.

## Implementation, verification and retained failures

The Rust diagnostic is compiled only under `cfg(test, feature="observation")`.
The opt-in Track accessor returns read-only cached geometry knots. There are
no new numerical/runtime dependencies; exact certificates use Python's standard
library. Reproduce in sequence:

1. `cargo test --release -p sim-driver --features observation blue_flag_settling_export -- --ignored --nocapture`
2. Run `tools/blue_flag_settling_exact.py --directory target/blue-flag-forward-settling` with the bundled Python runtime.
3. `cargo test --release -p sim-driver --features observation blue_flag_settling_census -- --ignored --nocapture`
4. Run `tools/verify_blue_flag_settling.py` with the same runtime.

Record input/source/design hashes before the census, retain the first complete
outputs, then repeat all output generation unchanged and compare all six SHA256
values. The verifier checks every row, every 16-pair search, all summary counters,
profile identities, endpoint residuals, unsupported gate statuses and input
hashes. Output root/profile/coefficient tables remain reproducible local evidence.

- driver observation release: 23 PASS / 3 diagnostics ignored; export and the
  first complete census were additionally run explicitly and pass.
- track observation release: 31 PASS.
- ordinary workspace release: 312 PASS / 95 ignored.
- relevant release clippy with warnings denied, fmt, diff check and driver
  no-default-features release check pass. Long acceptance gates are unexecuted.
- Completed censuses: 824.00 / 824.79 seconds; each raw CSV 3,123,853,672 bytes.

Evidence: [summary](evidence/blue-flag-forward-settling/summary.csv),
[exhaustive verification](evidence/blue-flag-forward-settling/verification.json),
[unchanged replay](evidence/blue-flag-forward-settling/replay.json), and
[input/source/output manifest](evidence/blue-flag-forward-settling/manifest.json).
Large raw/profile/certificate/root tables remain under
`target/blue-flag-forward-settling`; the first complete outputs are retained in
its `first-complete` subdirectory. Their six hashes are recorded in the manifest.

An initial attempt consumed an incomplete certificate table and failed its
identity assertion before writing raw evidence. Independent review then
reproduced duplicate roots after global dyadic-root deflation: a previously
isolated interior bracket was added twice. Retaining only stripped endpoint
roots when restarting fixes that P2 finding; the mixed dyadic/non-dyadic
regression passes. Its incomplete run is retained as NOT ACCEPTED under
`target/blue-flag-forward-settling-root-duplication-aborted`.

A later code reconciliation found the station multiplication order differed
from production, and the prefix omitted explicit original derivative extrema.
Actual knots and prefix extrema were added without changing search constants;
the station regression passes. That incomplete run is retained as NOT ACCEPTED
under `target/blue-flag-forward-settling-partition-aborted`. Rejected source
versions were saved and match their original preregistered SHA256 values.
Failed/partial outputs are not combined with the complete run's counts.

Review requested `gpt-6.1-sol / Medium`; runtime model/effort metadata was
unavailable. This is not recorded as runtime-confirmed Sol acceptance. No
additional blocking finding was reported within that bounded review scope.

## Next gate

The [bounded engineering judgment](phase-4-blue-flag-forward-settling-judgment.md)
closes the finite observation, leaving the reserved-C2-ownership proof open.
The next prerequisite is an endpoint-preserving representation and actual
evaluation contract that can certify nonreversal/range at boundary contact.
Sound composed-scalar/whole-footprint interval enclosures remain independently
necessary after that prerequisite. Do not tune the completed search or promote
partial survivors. Subsequent traffic/finite-hold/authority and B2 closed-loop
contracts remain unfrozen; production yielding and Stage C remain unimplemented
or unexecuted.
