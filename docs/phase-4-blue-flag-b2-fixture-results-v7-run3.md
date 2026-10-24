# TASK-4-8 B2 scenario fixtures v7, run 3 results

2026-10-25. The 11 preregistered v7 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v7.rs`, unchanged since
777660d; runner unchanged) were re-run once on the Amendment 10 behaviour (7314c25: beyond `s_r` with no overlap and
return gate G failing, the cap goes toward `0.50 * v_sep` at up to 6.0 m/s^2; at `window_end - 5 m` with gate T
passing the Return starts and is counted as `LateReturnGeometry`; with gate T failing the offset and cap are kept and
`HoldBeyondWindow` is reported). Contract: [B2 hybrid contract](phase-4-blue-flag-b2-hybrid.md), Amendment 10.
Run: `B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v7-run3 cargo test --release -p sim-core --test
blue_flag_b2_fixtures_v7 -- --include-ignored --nocapture --test-threads=1` (17.8 s test time, once, nothing retried or
tuned). Evidence: `target/blue-flag-b2-fixtures-v7-run3/NN_name.log`, console output `target/v7_run3_output.txt`.
[Run 2](phase-4-blue-flag-b2-fixture-results-v7-run2.md) and [run 1](phase-4-blue-flag-b2-fixture-results-v7.md)
are retained unchanged.

**Result: 10 of 11 pass (#1 to #7, #9, #10, #11, each `ACCEPTED_BY_TEST (ADR-0008)`, which is not a proof). #8 fails
on its registered outcome (`wrap_crossed` false), identically to runs 1 and 2. No fixture regressed against run 2.**
No contact, recovery, teleport, non-finite state, non-converged projection or wheel outside the limits occurred inside
any episode window (all 11 fixtures: 0). Outside the windows contact is 0 and wheel-out-of-limits is 0 in every fixture
(non-converged projections occur outside the windows only: the flag-free hairpin finding in TODO.md).

`LateReturnGeometry`, `HoldBeyondWindow`, `SettlingUnavailable` and `interrupts_traffic` are 0 in every fixture, and
`late_returns` is 0. So no fixture reached the Amendment 10 situation: the new branches are covered by the unit tests
only (`a_failing_return_geometry_caps_toward_0_50_and_returns_late_at_the_window_end`,
`a_failing_gate_t_at_the_window_end_keeps_the_hold_and_reports_hold_beyond_window`,
`a_return_geometry_that_recovers_at_the_lower_speed_returns_before_the_window_end`,
`the_late_geometry_return_never_starts_into_an_overlapping_car`, `the_beyond_geometry_rule_branches`).

| # | Fixture | Verdict | Digest / key evidence | Episodes (started/completed) | Min clearance [m] (tick, yielder s) |
|---|---|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | `0xc46231e8cb9c8593`; concluded 2224 | 1/1 | 2.92 (2223, 2941) |
| 2 | occupied yield lane | PASS | Blocked 283 ticks; concluded 2522 | 1/1 | 1.64 (2455, 3094) |
| 3 | speed-only Avoidance during Outward | PASS | 1 Avoidance interruption, 1 settling; concluded 2378 | 2/2 | 1.48 (2346, 3124) |
| 4 | lateral hazard during Hold | PASS | Hold with Avoidance 31 ticks; concluded 2507 | 2/2 | 1.50 (2453, 3097) |
| 5 | blocked return | PASS | ReturnBlocked 278 ticks with passer >= 30 m ahead; concluded 2517 | 1/1 | 1.21 (2487, 3115) |
| 6 | unsuitable geometry | PASS | no Outward before the hairpin exit (s 3400); Geometry 0 + NoSide 238; concluded 3206 | 1/1 | 1.60 (2578, 3728) |
| 7 | two candidate passers | PASS | latched passer 0; concluded 2221 | 2/2 | 2.95 (2220, 2939) |
| 8 | start/finish wrap | FAIL (outcome) | delivered 1218 at s 3739.6; first Outward tick 2090 at s 222.3 (after the seam); `wrap_crossed` false | 1/1 | 1.44 (2721, 591) |
| 9 | stale or replaced signal | PASS | Stale 30 ticks, 1 episode missed | 0/0 | none |
| 10 | repeated run, bitwise | PASS | digest equals #1 (`0xc46231e8cb9c8593`) | as #1 | as #1 |
| 11 | flag-free baseline, bitwise | PASS | `0x2c948728897a46db` (equals 03b6504 and runs 1, 2) | none | none |

Minimum realised limit clearance over all episode windows: 1.21 m (#5), then 1.44 m (#8), 1.48 m (#3), 1.50 m (#4),
1.60 m (#6), 1.64 m (#2); #1 and #7 stay above 2.9 m.

## Comparison with run 2

Every digest, tick, station, clearance and counter of run 3 equals run 2 (the per-fixture logs differ only in the
printed `YieldCounters`, which now has one more `reasons` slot and the field `late_return_geometry`; with those two
removed the logs of #1, #5, #8, #11 compare equal). The fixtures do not exercise the new branches, so the behaviour
change of Amendment 10 is a no-op on this set, as designed. No regression.
#8 is unchanged in its cause (Amendment 8: not demonstrable on Aoyama under the final rules; Stage C reports how many
episodes span the seam).

## Verification

`cargo test --release --workspace`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`
(and sim-driver with `observation`) and `git diff --check` pass on 7314c25; the no-signal goldens and the flag-free
digest are unchanged. The only post-7314c25 edit is a comment in the v7 runner naming this run.
