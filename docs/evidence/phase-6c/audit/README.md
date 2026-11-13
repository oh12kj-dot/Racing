# Phase 6C independent audit: evidence package (2026-11-13)

Scope: every change that the seventh acceptance passed on. Read only these files and the contract sections named here. Do not explore the repository, and do not run races or the routine tests.

## Diffs (code only, test digests included)

| File | Change | Contract |
|---|---|---|
| diff-e389ae2.txt | The Hold's speed cap ends after 30 s (yielding.rs, frozen sim-driver) | docs/phase-6c-hold-bound.md |
| diff-6492f3b.txt | Past its window, a held car's offset narrows to fit the limits | phase-6c-hold-bound.md section 8 |
| diff-5245d06.txt | The forward draw reaches 2 laps; a cap restarting after its release starts at the car's speed | phase-6c-strategy.md section 14; hold-bound section 9 |
| diff-f587e3d.txt | The narrowing starts one transition early; a car following behind gets the 0.80 cap | hold-bound sections 10-11; strategy section 15 |
| diff-c05d101.txt | The in-path predictor redesigned, M1+M2+M3 (interaction.rs, driver.rs, decision.rs) | strategy section 17 |
| diff-bcc4606.txt | The current-overlap term counts only for a car reached within 0.5 s | strategy section 17.1 |
| diff-e415407.txt | A lead seen braking is expected to keep braking for 1 s (predictive.rs) | strategy section 18 |
| diff-runner-P1-e415407.txt | Acceptance pool: proposal P1 rows, plus the seventh's seeds and dir | strategy "Proposal P1" and section 19 |
| diff-runner-interim-37bc9ce.txt | Interim stop (`c6_certain_fails`), pool refactor, launcher | docs/sim-speedup.md section 10; strategy section 19 |

## Verification evidence
- Seventh acceptance, docs/evidence/phase-6c/run7/: pool.txt, races.txt, perf.txt, launcher.txt, FAILFAST, fixtures-sum.txt, workspace-sum.txt.
  - One row fails: races failing criterion 4 on the pairs, 3 against 0, limit +2. The user accepted it as failing.
  - Every other row passes; "does it pay" is +0.347 (se 0.145).
- 6B set after section 18, docs/evidence/phase-6c/chain-braking/6b-set-criteria.txt: 18 of 18 pass every criterion.
- Section 18's unit test fails before the fix (chain-braking/test-fail-before.txt). The 6A R2 diagnostic is in 6a-r2-diag-car14-view.txt.
- Section 17 and 17.1 checks: docs/evidence/phase-6c/predictor-m3/.
- Workspace before the seventh: 871 passed, 0 failed.
- The interim back-test on runs 4-6 passes: the interim check gives exactly the pool's FAIL rows among the judged rows.

## Invariants (CLAUDE.md section 5)
- AI outputs only steering, throttle, brake, gear, clutch and drs. `VehicleState` is written only by `Vehicle::step()`.
- No global or time-based random numbers; fixed step.
- Track position is continuous `s`; ranking is `(laps_completed, s)`.
- The Simulation Core knows nothing of rendering.

## Questions
1. Does any diff break a CRITICAL invariant above, or determinism (iteration order, floating-point order across the step pool)?
2. Section 17 / 17.1: can the redesigned predictor judge as clear a car the ego will reach in its path, so that a contact is more likely than before? Check the clamps of M3, the 0.5 s current-overlap window, and the Avoidance hold hysteresis.
3. Section 18: is the decel mean reset correctly when a car leaves the view and comes back? Is `Mirror` truly unchanged, and is `decel <= 0` bitwise the old trajectory? Does it risk over-conservatism, such as trains bunching or stalling?
4. Hold fixes: is each car's speed cap bounded in time, and does the narrowing respect the limits without leaving a held car past them when a car is alongside?
5. Runner: can `c6_certain_fails` ever stop a run that the full pool would pass? Are the P1 rows (`retired_no_box`, open versus over-60 s) parsed correctly from summary, strat and criterion 7?
6. Anything that makes the seventh acceptance's evidence unsound as the basis for "accepted with notes".

Answer with exactly one of APPROVED, APPROVED WITH NOTES or REJECTED. Give each finding with its file and line, its severity (blocking or note), and the reason.
