# Overtaking v3 S4: flat out on straights and the pit-exit return (Opus contract, 2026-11-26)

User 2026-11-26: S3 accepted, go to S4. Frozen `sim-driver`: **APPROVED for this scope only**; the one bounded Opus audit of S1-S5 is at S6.

S4 is F1 and F1b (`overtaking-v3-step7.md` sections 6 and 13).
- **F1** is built (`set_flat_out_straights_enabled`, default off). Its rows 1-4 passed, and its acceptance failed on criterion 4 (blue flag) at the pit exit. Nothing new for F1 here.
- **F1b** is the pit-exit fix that F1 needs.

## Evidence (step 7 section 13, races 10, 11, 12)

An out-lap car holds the exit give-way's offset off the line and lets a faster car past. Then it moves back toward the line from s 850 while that car is still alongside: overlap -0.6 to -2.8 m, lateral distance 3.9 to 1.9 m in 1 s. The cars touch at s 879-892.

By code reading, `PitMachine::give_way_now` drops the offset as soon as `merge_conflict` finds no car in its gate. Nothing checks the return itself. Engagement and rejoin both hold a return with gate T; the pit exit does not.

## Change (switch `Driver/World::set_pit_return_check_enabled`, default off, off bitwise)

When the give-way gave an offset on the previous tick and gives none on this tick, the car keeps the previous offset while the **return is blocked**. The offset is narrowed to the room ahead (`path_least_room` over `GIVE_WAY_ROOM_REACH_S`, as the give-way does). There is no speed cap: a car holding its side does not lift.

The return is blocked by a perceived car `c` that meets three conditions:
- **On the return side:** `c.t < ego_t - GIVE_WAY_MERGED_DT_M`, the same side test as the give-way, and its body within 0.5 m of the line the return goes to (`c.t + hw_c + hw_ego + 0.5 > ` the lowest line `t` over the return).
- **Not entirely ahead:** `c.ds <= hl_sum + RETURN_AHEAD_MARGIN_M (2 m)`, with `hl_sum` the two half lengths.
- **Alongside, or closing so it would be alongside within the return:** `c.ds >= -(hl_sum + 2 + max(0, c.s_dot - v) * RETURN_TIME_S)`, with `RETURN_TIME_S = GIVE_WAY_PREVIEW_S` (3 s, about one offset transition at race speed).

The hold counts as the give-way holding (`give_way_held`), so after the call it is bounded by the existing 20 s (`GIVE_WAY_AFTER_CALL_TICKS`). Nothing else changes.

## Rows (frozen before code)

1. **Off is bitwise:** `test-fast` 0 failed, nothing re-frozen.
2. **Unit:** a held give-way whose conflict clears.
   - It keeps its offset with a car alongside on the return side (ds 0, lateral 2.5 m).
   - It keeps its offset with a car 20 m behind closing at 8 m/s.
   - It releases for a car entirely ahead, for a car 20 m behind and not closing, and for a car on the far side.
   - The 20 s bound holds after the call.
   - Switch off: the offset drops at once, as today.
3. **Races:** strategy races 10, 11 and 12 of the F1 acceptance (`PB2_FLATOUT=1`), plus the new switch.
   - No contact within s 820-1000 that involves a car on its out-lap.
   - Criterion 4 passes in at least 2 of the 3 races (they all failed before).
   - Reported: every other row of those races.
4. The full 26 races with all switches are S6 (design section 3).

## Result 1 (2026-11-26): row 2 pass, row 3 FAIL (S4 failure 1)

- Row 1: `test-fast` 893 passed, 0 failed, nothing re-frozen. Row 2: pass.
- Row 3: races 10, 11, 12 (`PB2_FLATOUT=1`) with and without the switch are **identical** in every line of their output. Criterion 4 fails in all three, as before (attributable contact ticks 2 / 59 / 16). The hold never acted.
- **Evidence (race 10, `PB2_6B_DIAG`, cars 17 and 19, ticks 111400-111835):**
  - Car 17 is on its out-lap, and its give-way is held at every tick, from the exit road to the contact (`gw (true, ...)`, after the call from s 826). So the give-way does not let go, and the contract's premise was wrong.
  - Its offset is the least room over 6 s ahead (section 18). That room is **1.5 m**, at the s 1050 kink, where the racing line comes near the white line (line t -6.5 at s 850, width 8).
  - Off the exit road, car 17 goes from t -2.9 (s 855) to -4.2 (s 893), toward line + 1.5. Car 19 is alongside on the line (t -6.3 to -6.8, 65 m/s against 58). The bodies need about 2.6 m between centres. Contact at s 891.
- **Cause:** the give-way's offset fits the room far ahead, not the car beside it. A car alongside gets less than the room two cars need.

## Fix 2 (Opus, preregistered 2026-11-26, before it runs)

With the switch on, a car that blocks the return (the three conditions above) sets a floor on the offset.
- **Floor:** `c.t + hw_c + hw_ego + 0.6 - t_line(s)`: side by side with the corridor's side clearance.
- **Limit:** the room here (`width_left(s) - t_line(s)`), not the least room ahead.
- **Lift:** the give-way's cap for that car (`c.s_dot - GIVE_WAY_LIFT_MPS`, at least 15 m/s), so the out-lap car drops behind before the room ends.
- This applies whether the give-way still holds or has just let go (the hold of the contract). Off is unchanged.
- **Pre-check** (a read-only replay of race 10 to tick 111840): while car 19 is alongside, car 17's centre stays at least 2.4 m from car 19's, and there is no contact at s 891. If the Planner does not take up the new offset during a transition, this shows it, and the fix is reviewed before any race.
- Then rows 1-3 again.

## Result 2 (fix 2, 2026-11-26): rows 1, 2, 3 pass

- Row 1: `test-fast` 893 passed, 0 failed, nothing re-frozen. Row 2: pass (the floor and lift added to the unit test).
- Pre-check pass (race 10 to tick 111900): while car 19 is alongside, the centres stay at least 2.83 m apart. Car 17 lifts to 53 m/s and moves back once car 19 is 9 m ahead. No contact (before: s 891).
- **Row 3** (`target/pb2-s4-fix2`, against `target/pb2-s4-base` = the F1 acceptance's races, which reproduced bit for bit):

| race | before: criteria failing (attributable contact ticks) | fix 2 |
|---|---|---|
| 10 | 2, 4 (2) | **all pass** (0) |
| 11 | 2, 4 (59, the pit exit at s 889-973) | 4 (32): cars 2 and 20 at s 970-1035, tick 211 497, both released more than 110 000 ticks before: not an out-lap |
| 12 | 2, 4 (16) | **all pass** (0) |

  No contact in s 820-1000 involves an out-lap car, and criterion 4 passes in 2 of 3. The race 11 contact (end of the race) is reported for S6.
- The F1 acceptance itself (26 races, all switches) is S6.
