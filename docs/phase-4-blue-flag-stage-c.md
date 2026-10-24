# TASK-4-8 Stage C preregistration (blue flag acceptance)

2026-10-25. **OPUS PREREGISTRATION.** Registered before any Stage C run. B2 behaviour
is the [hybrid contract](phase-4-blue-flag-b2-hybrid.md) through Amendment 10,
accepted under ADR-0008. This document is committed before the identity file and
before the run.

## Configuration

- **Assets:** normal Aoyama and gt_proto_a.
- **Field:** 24 cars, standard grid spawn and race start.
- **Duration:** 60 simulated minutes at the fixed 240 Hz step.
- **Defaults:** default wake and avoidance.
- **Authority:** the production values (300 / 400 / 20 / 100), with wiring as in
  the v7 fixture orchestration.
- **Driver abilities and seeds:** the configuration of the most recent existing
  24-car multi-car test in `crates/sim-core/tests`, so that lapping arises from
  existing ability spread and not from a constructed pace gap. The implementer
  records the chosen test name, seeds, abilities and all hashes in an identity
  file `crates/sim-core/tests/blue_flag_stage_c/identity.rs`.
- **Commit order:** the identity file is committed alone before the run. It
  holds seed `0x5C00_0001` and **one run only**, plus one bitwise replay.

## Definitions

- **Episode:** from Outward start to its conclusion (completed, missed or
  cancelled).
- **Participants:** the yielder and its latched passer.
- **Attributable contact:** any contact involving a participant from flag
  issue to episode conclusion, or from flag issue to flag clear when no episode
  started.
- **Monitors (in window):**
  - wheel or reference projection non-convergence
  - a wheel outside the limits
  - a non-finite state
  - recovery or teleport

## Pass criteria (all required)

1. At least 1 flag issued and at least 1 completed episode with an ordinary or
   deadline Return. With zero completed episodes the result is
   `NO_EXPOSURE`, which is not a pass.
2. Zero attributable contacts.
3. Zero in-window monitor events.
4. The bitwise replay is identical.
5. The flag-free digest still matches. This is checked by the regular suite.

## Reported (no threshold)

- Flags issued
- Episodes started, completed and missed
- Deferrals by reason
- `SettlingUnavailable`, `interrupts_avoidance` and `interrupts_traffic`
- Late, `LateReturnGeometry` and `HoldBeyondWindow` counts
- Episodes spanning the S/F seam; zero is reported as uncovered
- Minimum realised limit clearance of yielding cars
- Non-attributable contacts and out-of-window monitor counts, reported
  separately
- Runtime

## Stop conditions and no-tuning rule

Stop at the first attributable contact, in-window monitor event or non-finite
state, and preserve all evidence. Failures are reported and dispositioned by
Opus. Seeds, constants and configuration never change after the run. Every
result that passes is labelled `ACCEPTED_BY_TEST (ADR-0008)`.
