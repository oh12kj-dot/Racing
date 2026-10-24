# TASK-4-8 B2 scenario fixtures v7, run 2 results

2026-10-25. The 11 preregistered v7 fixtures (`crates/sim-core/tests/blue_flag_b2/spec_v7.rs`, unchanged since
777660d) were re-run once on the Amendment 9 behaviour (b3626c4: no unconditional Return, overlap-conditioned
Return with the 0.60/0.50 cap ramp, `HoldBeyondWindow`, gate-T settling switch for every Return, window bound
`L/2`, 0.80 cap on any longitudinal overlap). Contract:
[B2 hybrid contract](phase-4-blue-flag-b2-hybrid.md), Amendment 9. Fixture code and spec are unchanged; the
only runner change is the evidence directory, selected by `B2_EVIDENCE_DIR` (default unchanged), so run 1 is not
overwritten.
Run: `B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v7-run2 cargo test --release -p sim-core --test
blue_flag_b2_fixtures_v7 -- --include-ignored --nocapture --test-threads=1` (17.9 s, once, nothing retried or tuned).
Evidence: `target/blue-flag-b2-fixtures-v7-run2/NN_name.log`, console output `target/v7_run2_output.txt`.
[Run 1](phase-4-blue-flag-b2-fixture-results-v7.md) (10 PASS, #8 FAIL) is retained unchanged.

**Result: 10 of 11 pass (#1 to #7, #9, #10, #11, each `ACCEPTED_BY_TEST (ADR-0008)`, which is not a proof).
#8 fails on its registered outcome (`wrap_crossed` false), identically to run 1.** No contact, recovery,
teleport, non-finite state, non-converged projection or wheel outside the limits occurred inside any episode
window (all 11 fixtures: 0). Outside the windows contact is 0 and wheel-out-of-limits is 0 in every fixture
(non-converged projections occur outside the windows only: the flag-free hairpin finding in TODO.md).

New counters over the whole run (`HoldBeyondWindow`, `SettlingUnavailable`, `interrupts_traffic`) are 0 in
every fixture; `late_returns` (Returns at or after `s_r`) is 0 as well. So no fixture reached the overlap-beyond-`s_r`
situation or the end of the constant-offset window: the new code paths are covered by the unit tests only.

| # | Fixture | Verdict | Key evidence (run 2) | Episodes (started/completed) | HoldBeyondWindow / SettlingUnavailable / interrupts_traffic | Min clearance [m] (tick, yielder s) |
|---|---|---|---|---|---|---|
| 1 | ordinary two-car lapping | PASS | delivery 1500, concluded 2224; digest `0xc46231e8cb9c8593` | 1/1 | 0 / 0 / 0 | 2.92 (2223, 2941) |
| 2 | occupied yield lane | PASS (Blocked 283 ticks) | concluded 2522 | 1/1 | 0 / 0 / 0 | 1.64 (2455, 3094) |
| 3 | speed-only Avoidance during Outward | PASS (1 Avoidance interruption, 1 settling) | hazard 1545 at s 2715.4, t -1.54; concluded 2378; episode 2 pass tick 4941 | 2/2 | 0 / 0 / 0 | 1.48 (2346, 3124) |
| 4 | lateral hazard during Hold | PASS (Hold with Avoidance 31 ticks) | hazard 1734; concluded 2507 | 2/2 | 0 / 0 / 0 | 1.50 (2453, 3097) |
| 5 | blocked return | PASS (ReturnBlocked 278 ticks, passer >= 30 m ahead) | concluded 2517 | 1/1 | 0 / 0 / 0 | 1.21 (2487, 3115) |
| 6 | unsuitable geometry | PASS | delivered 1450 at s 3263.1; no Outward before the hairpin exit (s 3400); Geometry 0 + NoSide 238 (LowSpeed 248 not counted); concluded 3206 | 1/1 | 0 / 0 / 0 | 1.60 (2578, 3728) |
| 7 | two candidate passers | PASS (latched passer 0) | concluded 2221 | 2/2 | 0 / 0 / 0 | 2.95 (2220, 2939) |
| 8 | start/finish wrap | FAIL (outcome) | delivered 1218 at s 3739.6; Geometry 623 + NoSide 119 ticks; first Outward tick 2090 at s 222.3 (after the seam); Hold 2261, pass 2470, Return 2563, concluded 2755; `wrap_crossed` false; as run 1 | 1/1 | 0 / 0 / 0 | 1.44 (2721, 591) |
| 9 | stale or replaced signal | PASS (Stale 30 ticks, 1 episode missed) | no episode | 0/0 | 0 / 0 / 0 | none |
| 10 | repeated run, bitwise | PASS | digest `0xc46231e8cb9c8593` equals #1 (two runs) | as #1 | as #1 | as #1 |
| 11 | flag-free baseline, bitwise | PASS | digest `0x2c948728897a46db` equals 03b6504 and run 1 | none | none | none |

The counters are those of the whole 90 s run (they accumulate over its 1 or 2 episodes; #3, #4 and #7 have two).
`deadline_returns` is 1 in #3 (episode 2), #4 (episode 2) and #5, and 0 elsewhere.

**Minimum realised limit clearance over all episode windows: 1.21 m (#5, tick 2487, s 3115)**; then 1.44 m (#8),
1.48 m (#3), 1.50 m (#4), 1.60 m (#6), 1.64 m (#2); #1 and #7 stay above 2.9 m. (Run 1: 1.24 m.)

## Differences from run 1

- Behaviour changed as intended where a car overlapped during the Hold: the cap goes to 0.80 on any longitudinal
  overlap (Amendment 9, item 4), so the digests of #1 to #8 and #10 changed (#9, with no episode, is unchanged; #1/#10 `0xee5ca8638b2b74fd` to
  `0xc46231e8cb9c8593`); the flag-free digest (#11) is unchanged.
- The predicates passed as before with the same outcomes; clearances moved by at most 0.1 m except #1 (2.74 to 2.92),
  #7 (2.75 to 2.95) and #8 (1.39 to 1.44).
- #8 is unchanged in its cause: the Outward starts at tick 2090 / s 222.3 after the seam (Amendment 8: not demonstrable on Aoyama
  under the final rules; Stage C reports how many episodes span the seam).

## Verification

Run once as above. The v7 tests in the normal suite pass (#8 stays `#[ignore]` with its reason). `cargo test
--release --workspace`, `cargo test --release -p sim-driver --features observation`, `cargo fmt --check`,
`cargo clippy --workspace --all-targets -D warnings` (and with `observation`), `git diff --check` pass; the
no-signal goldens and the flag-free digest are unchanged.
