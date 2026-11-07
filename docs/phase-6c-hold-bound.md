# Phase 6C — Bound on the blue-flag Hold's speed cap: Contract (Opus, 2026-11-07)

Frozen crate `crates/sim-driver`, Opus gate: **APPROVED by the session that wrote it, on Opus. It is not independent, so section 7 requires an independent audit.** The user's words: "譲りを直して再実行", relayed by the session that started this one. Results go in `phase-6c-results.md`.

## 1. Evidence

**Before this, the cause was inferred. Now it is observed**, on race `0x6C0A_0007`, odd cars with a strategist (digest `0x3bda031c4b90b094`, rerun with the yield state traced; `docs/evidence/phase-6c/trace-7odd-yield.txt`):

- Car 15 is in `YieldState::Hold` from about tick 107000, episode 2, passer car 1, `v_sep` 29.4 m/s.
- From about tick 110000 it holds a cap of 14.70 m/s, `0.50 x v_sep`, note `HoldBeyondWindow`, for at least 24000 ticks (400 s, about 5 laps), apart from a short period around tick 122400 to 124800 at the higher caps.
- Its mode is `FreeAir`: nothing ahead of it.

**Mechanism, by reading the code.** `passer_overlaps` counts a car as overlapping up to the sum of half lengths plus 10 m, ahead or behind. A follower at low speed sits at 13-15 m, inside it. Past the window's end, an overlap on the return side gives the 0.50 cap and blocks the Return. The cap slows the car, and the follower stays at that distance. **So it sustains itself, for any follower, not only the passer.** The comment in `hold` says there is no blind timeout, and there isn't.

**Reproduced in a two-car world, the fixture F-H:** started at s 3400 with a car 15 m or 25 m behind and the flag alive, the leader's mean speed over the last 60 s of 240 s is **16.4 and 18.2 m/s** (free running is about 45), in Hold with `HoldBeyondWindow`. Started at s 600 or s 1500 it is 44.2 and 49.7 m/s. These cases are unaffected and stay as controls.

**How long episodes run now.** 124 completed episodes across 79 logs: median 12.5 s, 75 % 18.1 s, 90 % 64.7 s, longest 185 s. 24 exceed 30 s.

## 2. Change

**A hold's speed cap ends 30 s after the hold began.** At and after `HOLD_CAP_BOUND_S` = 30 s (from the first Hold tick of the latched episode):

- If the constant-offset gate G passes, the cap target goes away, and the cap rises by the existing ramp and is dropped. New factor `HoldCap::Released`.
- If gate G fails, `HoldCap::Limited` (0.80), as it does today before `s_dead`: the car is too fast for that offset ahead.
- Telemetry: the counter `hold_cap_releases`.

**Why this form.** A real driver who has moved over and hasn't been passed in 30 s gets back up to speed. The value is a judgement, between the median episode and the 90th percentile, with no sourced rate.

**What does not change.**
- The offset stays. **There is still no unconditional Return:** Return needs its gates, as every amendment says. Once back at pace, the follower's distance grows past the 15 m, and the ordinary rules return the car.
- Everything inside 30 s, and every overlap or geometry rule, is as it was.
- Only the Hold state's cap. Outward, Settling, Return are untouched.

**Known limit, not changed.** `travelled` wraps at a lap, so an episode over a lap reads its stations again. With the cap released it has no slow-down to apply. A car could keep its offset for a long time if gate T keeps failing.

## 3. Preregistered checks

**Fail before, pass after (run on the code before the change, evidence `hold-fail-before.txt`):**

| Check | Criterion |
|---|---|
| F-H, `phase6c_fixtures.rs` | Each of four cases: mean speed in the last 60 s >= 30 m/s (before: 16.4, 18.2) |
| `a_car_on_the_tail_does_not_hold_the_cap_past_the_bound` | The cap goes after the bound; state stays Hold, offset unchanged |
| `past_the_bound_the_return_still_needs_its_gates_and_then_starts` | No Return while the other car is close; Return once it has dropped back |
| `inside_the_bound_the_hold_cap_is_untouched` | No release inside 30 s (passes before too; it guards the change) |

**Replay:** race `0x6C0A_0007` odd: no retirement by stall, 24 cars classified. It's a seen seed, the race that showed the defect.

**Everything else:** the workspace and every Hold unit test of Amendments 9 and 10, unedited. **If one of those fails, it isn't edited to pass:** it goes through the stop rule.

## 4. What the fix moves

Any episode over 30 s changes its race, so digests are expected to move. Before re-establishing anything, this is measured:

- **Off path:** with no flags at all, nothing changes: the flag-free digest guards (Stage C criterion 5) must hold.
- **T1 at 126000 ticks** and **R2 against the pits-off reference:** run, and each digest recorded as moved or not, against `0x98adbba4c873d670` and 6B's run 5 hashes.
- **Goldens in the workspace:** one that moves is not re-frozen silently. It is listed with its old and new values, and the reason. Blue flags are part of a race, so 6B's race numbers can move: **6B's acceptance stands for its code, and the re-established baseline is new evidence, labelled so.**

## 5. Then 6C

As `phase-6c-strategy.md`, section 11, frozen before its acceptance seeds.

## 6. Stop rule

`CLAUDE.md` section 4, replacing the earlier wording of this contract. A fix never goes back to the user. Relaxing a criterion does.

## 7. Review

One independent Opus audit after the runs, with 6C's: diff, this contract, evidence.

## 8. Second change: the offset past the window (Opus review after 6C's second failure, 2026-11-07)

**Evidence.** Races 3 all, 2 even and 7 odd of the second acceptance fail criterion 4 by wheels beyond the limits, 1.4-2.9 m, at s 2530-2600. Traced: the held car is in `HoldBeyondWindow`, its line is at the track's edge (t -6), and the constant offset carries it to t -8.7 to -9.9. **The window is where the constant offset stops fitting, and the Hold keeps it past there.** The nearest car at those moments: behind 11, alongside 13, ahead 12, none 10. So it isn't only a car on the tail.

**Change.** Past the window's end (latched, because `travelled` wraps), the Hold's offset narrows toward the scenario offset until the wheels keep 0.2 m to the limit over the next 2 s, by steps of at least 0.25 m. A car on the return side that is not wholly behind by more than 1 m keeps the offset. **Still no unconditional Return; gate T is not bypassed by this: it is a smaller Hold, not a Return.**

**Proposed and not taken.**
- The review also proposed that past `s_r` only bodies alongside block the Return. It changes Amendment 9 for 3 more tests, and the diagnostic didn't show the car behind as the main blocker. The 30 s bound already ends the cap.
- The review's merge fix (an offset from the other car in `give_way_now`) **was rejected by its own falsifier:** car 22 was not at line + offset at the contact (t 2.56, target 7.69). See `phase-6c-strategy.md` section 12.

**Tests edited, with the reason: this changes a pinned behaviour, an Opus decision here.**
- `an_overlap_at_the_end_of_the_window_...` and `a_failing_gate_t_at_the_window_end_...` pinned a constant offset past the window. They now pin it up to the window's end, and past it only allow it to narrow. The second no longer reaches the late Return, which `a_return_geometry_...` and the late-Return tests still cover. **The first version of this contract said a failing Amendment test would not be edited; this replaces that, here only.**
- `a_car_on_the_tail_...`: dropped its constant-offset assertion. Its cap and no-Return assertions stay.

**New check, F-W:** `past_the_window_a_tail_does_not_keep_the_offset`. Fails with the narrowing disabled (`docs/evidence/phase-6c/hold-narrow-fail-before.txt`).

**Baselines.** This can move any race with a hold past its window. Measured by the 6B set (section 4).

## 9. Audit finding: a cap starting again after its release (2026-11-08)

**Finding (independent audit of 65a9005, by code reading).** After the release, a gate G failure brings `Limited` back, and `ramp_cap` restarted the cap from `v_sep`. A car at 45 m/s with `v_sep` 29 m/s would get a 29 m/s cap in one tick.

**Change.** A cap that starts again after the release starts at the car's speed. Check `a_cap_starting_again_after_its_release_starts_at_the_cars_speed`, which fails before the change (`docs/evidence/phase-6c/cap-restart-fail-before.txt`).

**Off path.** It acts only after a release. 6B's 17 digests did not move with the release added (so no release happened there), so it cannot move them either. T1's digest is checked again in the fifth acceptance.
