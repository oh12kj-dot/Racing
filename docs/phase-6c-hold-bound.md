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

## 10. Third change: the narrowing starts in time (Opus design review after 6C's fifth failure, 2026-11-10)

**Evidence (per-tick replay of seed `0x6C0A_0043` all, ticks 108000-108400, digest-equal code; `docs/evidence/phase-6c/run5/replay/trace-3all-cars-4-5-16-18-every10.txt`, and an instrumented run printing the narrowing's inputs).**
- **The reading after the fifth acceptance was wrong on two points.** The alongside exception (section 8) did nothing here: car 16's yield offset narrowed from -3.35 to -0.44 on the first tick past the guard (108110), with no body alongside. A patch that let the narrowing go on beside a car, bounded by its body, gave a byte-identical trace and was reverted. And car 18's cap was never released: it never started (`v_sep` none, no separation from its passer yet).
- **What happened:** the narrowing starts at `window_end - 5 m`, which is where the constant offset already stops fitting, and the Planner then needs a whole transition (about 3 s, 60-80 m here) to move the car. Through s 2480-2560 the racing line swings 2.6 m toward the right edge, so car 16 stayed at t -7.5 to -8.1 against a limit of -7.5. It was sliding (projected half width up to 1.7 m) at its 20 m/s cap. Its body reached the line of car 18, which ran at 44 m/s behind car 21 and got Avoidance only 19 m short. Contact at about tick 108265, then the spin.

**Change.** The narrowing starts one transition length (for the whole way back to the scenario offset, at the current speed) before the guard, and while the window is not over its fit covers the rest of the window plus the 2 s preview (clamped to that transition length plus the guard, since `travelled` wraps). One transition then reaches an offset that fits where the constant offset stops fitting. Everything else of section 8 stays: it moves toward the scenario offset only, by steps of at least 0.25 m, keeps 0.2 m from the wheels to the limit, keeps the offset with a body alongside on the return side, and is a smaller Hold, not a Return.
- **Starting earlier alone made it worse** (2.28 m past the limits in F-W2 against 1.98 m): the first, early narrowing saw only 2 s ahead, moved 0.3 m, and the Planner then rode that transition out. Both parts are needed.

**Proposed in the brief and not taken:** "outer car to the limits, inner car's cap back". The outer car is what this changes. The inner car had no released cap to give back.

**New check, F-W2:** `past_the_window_the_narrowing_keeps_the_wheels_inside_the_limits`: a held car with a car on the tail, from 150 m before the guard to 250 m past it, wheels never past the limits. Fails before (1.977 m past them, 32.8 m after the window's end: `docs/evidence/phase-6c/hold-narrow-early-fail-before.txt`), passes after (0.32 m inside at worst).

**Discriminating replay with the change (seed `0x6C0A_0043` all):** car 16 stays at t -6.1 to -6.3 through s 2480-2690 (wheels about 0.2 m inside), at its 32 m/s cap. Car 18 runs 45-48 m behind at the same speed. No contact, no spin there. Its whole-race criteria: section 10.1.

**Tests edited, with the reason (an Opus decision here, as in section 8).** The window's end is where the constant offset stops fitting, so the narrowing now always starts before it.
- The Amendment 9 and 10 tests that pinned the offset up to the guard now pin it up to the narrowing's start, and after it only allow it to narrow (`assert_offset_kept_or_narrowed`).
- `a_failing_gate_t_at_the_window_end_...` also checks that the narrowing starts no earlier than one transition length (at the run's top speed) before the guard.
- `a_failing_return_geometry_caps_toward_0_50_and_returns_late_at_the_window_end` no longer reaches the late Return at the guard: the narrowed offset's return passes gate G. **Three of its assertions are removed:** `capped > 10`, the fast-ramp count `> 10`, and `min_cap < 0.80 v_sep - 3`. At 80 m/s the narrowing starts before the car reaches `s_r + 2 m`, where the test places it, so the capped stretch before the narrowing is empty (1 tick). The counts are printed. Kept: the cap ramp at most 6.0 m/s², the 0.50 `v_sep` floor, the offset only narrowing, no Return before the narrowing, at most one Return. The late-Return rule itself stays covered by `beyond_geometry_rule`'s unit test.
- **Consequence, labelled:** Amendment 10's capped stretch (past `s_r`, gate G failing on the return) now exists only where the window runs on more than a transition length past `s_r`.

**Seen while testing, not changed:** a car narrowed to the scenario offset (7 mm from it) stays in Hold with a `Limited` cap while gate T sees the passer closing from behind, because the Return to the line still needs gate T. It doesn't move it sideways any more. Not seen in a race. Open.

**Baselines.** It moves any race with a Hold that reaches its narrowing. Measured by the 6B set (section 4) before the sixth acceptance.

## 11. Fourth change: a car following behind is not a reason to drop behind (Opus, 2026-11-10)

**Evidence.** The replay of seed `0x6C0A_0043` with section 10 alone removed car 16's incident, but a new one appeared earlier in the same race (tick 105611, s 273, cars 23 and 6, then 23 and 10 at s 315; traced in `docs/evidence/phase-6c/run5/replay/`). Car 17 is in Hold past its window, and its cap falls from 29 to 18 m/s (0.50 `v_sep`, `HoldBeyondWindow`). The car that keeps the overlap on the return side is car 6, 13 m behind it. That is not car 17's passer (car 4) and not alongside. Car 6 goes into Avoidance and slows from 30 to 16.6 m/s, and car 23 (not yielding) reaches it at 40 m/s.
- **Car 16 in the original incident had the same shape:** after car 21 (alongside) had gone, its 0.50 cap (20 m/s) was kept by car 18 coming from behind, the car that then hit it.
- **So, by Amendment 9's rule** (beyond `s_r`, any car overlapping on the return side lowers the cap toward 0.60, or 0.50 from the guard, "to drop behind the overlapping car"), a held car brakes to half speed in front of a car that is following it. Dropping behind a car that is already behind doesn't let it by. It is the rear-end a lapped car must not cause.

**Change.** The drop-behind caps (`Overlap` 0.60, `BeyondWindow` 0.50) apply when the latched passer overlaps (anywhere in the margin, as Amendment 9's own test pins, 8 m behind), or when a car is alongside or ahead on the return side (not wholly behind by more than 1 m, as section 8). A car wholly behind that is not the passer still blocks the Return (`side_clear` unchanged), and the cap is `Limited` (0.80 `v_sep`). Nothing else of Amendment 9 or 10 changes, and gate T is not touched.

**New check, F-W3:** `a_car_following_behind_is_not_a_reason_to_drop_behind_it`: past `s_r`, the passer 200 m ahead, another car 12 m behind on the return side at the ego's speed. No `Overlap` or `BeyondWindow` cap, and the cap stays at or above 0.80 `v_sep`. Fails before (`Overlap` after 14 ticks: `docs/evidence/phase-6c/hold-tail-cap-fail-before.txt`), passes after. No other test needed an edit.

**Baselines.** It moves any race with a Hold past `s_r` that has a non-passer car behind in the margin. Measured by the 6B set (section 4) before the sixth acceptance.
