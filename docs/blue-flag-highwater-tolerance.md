# Blue flag: highwater tolerance (Opus, 2026-11-18): REJECTED after the race check

Closes the TODO item "sim-race BlueFlagAuthority: a stopped car that moves 4 µm back on the S/F line is permanently ineligible under the exact highwater rule". This is a change to the Stage A frozen contract, approved by Opus as the design gate.

## Evidence

- Stage A's readiness rule is `travel >= highwater`: a car that has moved backward is not eligible until it regains its furthest point.
- `docs/interaction-model.md` (ADR-0011 S2) recorded this case:
  - a held car on the S/F line is pushed about 1 mm by a passing car's wake;
  - it settles 4 µm backward, then jitters at about 1e-10 m;
  - under the exact rule it stays ineligible for good, because a held car never moves forward again.
- The fixture `blue_flag_transport::real_timing_authority_to_driver_transport` worked around it with a second `reanchor` at tick 1500.
- Today that fixture passes even without the workaround under the exact rule, because later math changes moved the residue's sign. So it no longer discriminates. The new unit test below does.

## Rule

A car is ready when `travel >= highwater - HIGHWATER_TOLERANCE_M`, with `HIGHWATER_TOLERANCE_M = 0.01 m` (`crates/sim-race/src/blue_flag.rs`).

- **Below 1 cm** is projection and contact noise of a standing car (µm), not reversing.
- **Reversing** moves a car decimetres to metres. It still makes the car ineligible until it regains its furthest point.
- **Nothing else changes:** an active flag still ends when either car's delta is negative (`advance`), and the highwater itself is unchanged.

## Verification

- **New test** `sim-race/tests/blue_flag.rs::a_standing_car_settling_backward_by_noise_stays_eligible`:
  - a standing lapped car still gets its flag after settling 4 µm back;
  - a car that reversed 0.5 m does not get one;
  - with the tolerance set to 0 (the exact rule), the 4 µm case fails.
- **Fixture:** the tick 1500 re-anchor workaround in `blue_flag_transport` is removed, and the test still passes.
- **Regression:** the workspace, plus the 26 races of acceptance design 2 compared digest by digest with the run of 3eb5f64. A moved race must be explained by this rule.

## Result: rejected, the code reverted

- **Unit test:** passed, and it failed on the exact rule, as designed.
- **Fixture:** passed without the workaround.
- **Races:** RUN PASS, but **14 of the 25 race digests moved**. Only race 4 none changed a lap time (car 19, lap 35, 91.63 to 91.58 s) or a flag count (31 to 27, episodes 4 to 4).
- **Diagnostic replay of race 1 all** (a temporary print where the tolerance changes readiness; reverted): 1,624 events. Every one is a car standing in its pit box (s 3810-4130), rolling back up to 1 cm as it stops; car 17 did so for its whole 25 s stop. The authority is fed these cars as eligible. The exact rule blocked them by accident, and the tolerance makes them ready. The session strips the flags of a car on a call after the authority (`holds_call`), so the signals never reached the drivers, but the authority's internal state, and so the races, changed.

**Decision (Opus):** the tolerance is rejected.
- It fixes a case that no race produces: a car standing still on the S/F line is held there only in one test fixture.
- In exchange it changes every race with a stop through the pit boxes.
- The exact rule stays, and so does the fixture's second `reanchor`.

The original TODO item is closed as a known limit: an eligible car that never moves after a backward settle stays ineligible. That cannot happen to a car on the circuit in a race (it moves on), and a stopped car in its box gets no flags anyway.

If the pit wiring ever feeds boxed cars to the authority as ineligible, the tolerance can be reconsidered then.
