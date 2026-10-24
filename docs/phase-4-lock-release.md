# Driver front-lock release (Phase 4 integration prerequisite)

2026-10-25. **OPUS DESIGN CONTRACT: APPROVED. Unfreezes `crates/sim-driver/**`
for this behaviour only.** `crates/sim-vehicle/**` stays frozen.

## Evidence

The diagnostics `e67998d` and `e18e67b` were run on a flag-free replica of
Stage C (seed `0x5C00_0001`). They show the same behaviour at `cbb8e38`, so it
predates B2.

- **Lock-ups:** front wheels lock routinely, with slip ratio −1.0. There were
  291 onsets in 60 minutes, and cars lock on nearly every lap.
- **Cause:** the Controller brakes at a front grip usage of 0.96–0.99.
  `tyre_brake_pedal_cap` assumes μ_s = 1.0. There is no slip feedback.
- **Departure:** on a kerb (grip 0.90), car 5 locked both fronts at the
  s≈3,300 hairpin, could not turn in, and spent 86 s on grass. That excursion
  is the source of all the Stage C wheel-out ticks and suspect crossings.
- **Discriminating check:** capping only car 5's pedal at 0.40 removed the
  departure. So did a lock-release emulation (pedal ×0.7 while front |slip| >
  0.15). The emulation applied to all cars for 60 minutes gave:
  - lock onsets 291 → 0
  - grass/gravel excursions 2 → 0
  - contacts unchanged at 46
  - lap times within 0.07 s

## Behaviour

A driver feels a front lock and releases the brake. The Controller output
applies `brake = 0.70 · brake_cmd`, not compounded, on every Driver tick where
both hold:

- the **perceived** front slip, max(|κ_FL|, |κ_FR|), is above 0.15
- the perceived speed is above 8 m/s

Otherwise the brake is unchanged.

- **Perception:** the true front slip ratios are passed read-only through
  `DriverObservation`. The cue uses a fixed tactile delay of 3 Driver ticks
  (50 ms). It is shorter than visual reaction time, as a vestibular/tactile cue
  is, and it is an engineering choice fixed now.
- **Constants:** threshold 0.15 (≈1.5× the peak slip ≈0.10 measured on normal
  laps), factor 0.70 and the 8 m/s floor are fixed before the confirmation runs
  and are not tuned afterwards.
- **Composition:** the release is applied after every existing brake cap and
  rate limit. It may only lower the brake, never raise it.
- **Invariants:** no RNG. The output is controls only (CLAUDE.md §5.1).
  Deterministic.

## Consequences

This is a deliberate global behaviour change. Every baseline whose run
contains braking with front slip above 0.15 changes. The implementer lists
every re-frozen digest, golden and acceptance hash with its old and new value.
Old evidence documents are retained, and their numbers are not rewritten.

## Verification

- **Unit tests:** threshold and floor boundaries, the delay, non-compounding,
  that the release only ever lowers the brake, and that it is inactive at zero
  slip.
- **Replay:** with this rule, re-run the car-5 replica and confirm the departure
  is gone and lock onsets fall toward 0.
- **Workspace:** `cargo test --release --workspace` passes after re-freezing.
  fmt, clippy with warnings denied and diff check are clean.

The B2 fixtures v7 and Stage C are re-run as part of the TASK-4-9 integration
acceptance, not here.

## Out of scope

- The `world_to_track` damped-Newton fallback for off-track points with
  |κt| > 1. It is tracked in TODO and only relevant once a car leaves the track.
- The kerb-aware racing line.
- Stage C monitor tolerance. TASK-4-9 counts non-convergence with |g| > 1e−6 m.
