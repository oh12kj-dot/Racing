# Overtaking v3: the realistic two-car test (2026-12-05)

> Audit note (2026-12-21): the `gf/*.stdout`, `gf/*_registered.txt` and `gf/*.txt` files cited below were never committed (only nine `gf/bp1_rev*.stdout` logs were, and those were untracked again on 2026-12-13 in `596c0cd7`; they can be read with `git show 596c0cd7^:gf/<name>`). The rest exist, if at all, only in the KJPC working folder. `target/...` records are not in git either.

User 2026-12-05: keep the two-car test, with the conditions of real passes (the lead's loss, the drivers' skill); more passes
than the real ones are acceptable for now. Test: `two_car_realistic` in `crates/sim-core/tests/overtaking_placed.rs`
(the lead starts the straight `lead_dv` 0/3/6/9 m/s below its line speed: a slow exit; `faster`: the follower is the better
of the two drawn drivers; spawn gaps 0.3/0.5/0.8 s; T2, T3, hairpin; 10 seeds; passes by the realised gap at the lead's braking
onset against the VIR table).

## Baseline (current code, `target/g6/real0.stdout`)

- Ownership on: 1 pass in 720 runs; off: 0. Realised gaps at the onset: <0.1 s 0, 0.1-0.2 s 30 runs.
- **The follower does not close on a slow lead.** Median onset gap by `lead_dv` 0/3/6/9: 0.59/0.57/0.58/0.62 s; median closing
  at the onset -1.4/-0.8/-2.0/-2.6 m/s (the follower slower than the lead). From spawn 0.3 s with the lead 9 m/s slower, T2
  ends 0.51 s behind.
- **Cause (trace, hairpin seed 0, gap 0.3, dv 9):** the safety bound `v_S` (lead 56.5 m/s) sets the safety brake
  feed-forward (`safe_brake_decel` 16-17 m/s^2) while `perceived.speed > v_S`. The Planner and the speed loop use the speed
  delayed by `reaction_time` (preview path): perceived 57.9 m/s while the true speed is 54.6. The braking runs on to 52.6 m/s,
  4 m/s below the lead, and the follower (power-limited at 55 m/s) never gets the distance back (19 -> 34 m).

## Amendment R1 (Opus, registered before the change)

Behind the ownership switch (off: bitwise unchanged). The speed loop and the release of the safety brake feed-forward use the
stabilisation-path speed (0.08 s, the vestibular path) instead of the preview-delayed one: a driver feels its own deceleration
much faster than it sees the scene.
- Change: `Plan.fast_speed` (set by the Planner from the ownership switch) and `Plan.safe_v` (`v_S`); in the Controller, with
  `fast_speed`, `e = v_target - stabilise.speed`, and the feed-forward only while `stabilise.speed > safe_v`.
- Registered: the trace case undershoots `v_S` by at most 1 m/s (was 3.9); the median closing at the onset is >= 0 for
  `lead_dv` >= 3; more runs reach 0.1-0.2 s at the onset than the baseline (30). Contacts per pass reported.

### R1 result (`target/g6/real_r1.stdout`): fails as registered

- Undershoot of `v_S` in the trace case: 2.4 m/s (registered <= 1; was 3.9). **Fails.**
- Median closing at the onset by `lead_dv` 0/3/6/9: -1.30/-0.53/-0.99/-1.42 m/s (registered >= 0 for dv >= 3). **Fails.**
- Runs at 0.1-0.2 s at the onset: 25 (registered > 30). **Fails.** Passes: 1 of 720 (contacts 2).
- R1 stays in (behind the switch): it reduces the undershoot and is the realistic path; it is not the main cause.

### Cause found after R1 (trace `GANOM`, `OWN_WHY=3`, hairpin T2 seed 0, all 24 configurations)

The follower treats the lead as an **anomalous car** (a stopped or broken car) for the first 2-4 s of nearly every run, so
the worst-case bound `v_S = sqrt(v_c^2 + 2 a (g - d0 - v tau))` applies: with `v tau` about 25 m at 55 m/s, it holds the
follower at the lead's speed 20-28 m back, and the follower's speed advantage is braked away (trace dv 6: 55.5 -> 49.8 m/s
behind a lead at 52.8).
- **Speed criterion (reason 1)** in every dv 6 and 9 run and some dv 3 runs: a lead below `0.85 pace v_ref` (pace starts at
  1.0) is latched, and the latch holds 2 s after the speed recovers (released at ticks 210-245). This is the lead's loss
  itself: the slow exit that makes real passes (53 % of them) is read as a breakdown. It would happen in races as well.
- **Stop-or-spin criterion (reason 2)** at ticks 10-21 in dv 0 and 3 runs: the spawn transient. The harness clears the latch
  only to tick 30; when the criterion holds past it (to about tick 35), the latch holds to tick 155-195.

## Amendment R2 (Opus, registered before the change)

1. **Driver (behind the ownership switch; off bitwise unchanged).** The speed criterion does not mark a car that is
   accelerating: measured mean acceleration (`-decel`) at least 1.0 m/s^2. The normal prediction already starts such a car
   from its own speed and accelerates it by the envelope, capped by `pace v_base`. A crawling or broken car (not
   accelerating) is still marked; the stop-or-spin, hard-braking and track-limit criteria are unchanged.
2. **Harness.** The spawn transient: the latch is cleared on every tick to 60 (was 30). A lead that is still slow after
   tick 60 is judged by the driver's rule.

Registered (ownership on, 10 seeds, the same 720 runs):
- (a) Speed-criterion latches (reason 1) in the run starts fall by at least 80 %; stop-or-spin latches after tick 60: 0.
- (b) Median closing at the onset >= 0 m/s for `lead_dv` 6 and 9.
- (c) More than 10 passes in 720 runs; contacts per pass reported (no limit registered at this stage).
- (d) Ownership-off digests unchanged (`0x3101e77ebe400a2b`, `0xafdc90af8795acc2`).

### R2 result (`target/g6/real_r2c.stdout`, with the spawn fix below)

- (a) **Passes.** Speed latches after tick 60: 17 in 720 runs (before: about one in every dv 6/9 run, held to tick 210-245);
  stop-or-spin latches after tick 60: 0.
- (b) **Fails.** Median closing at the onset by dv 0/3/6/9: -0.94/-0.90/-0.81/-0.76 m/s. Median onset gap 0.57/0.57/0.50/0.48 s.
- (c) **Fails.** 2 passes in 720 (hairpin; contacts 2).
- (d) **Passes**, after a fix: R1's two new `Plan` fields changed the digest text (the race digest hashes `{:?}` of the plan)
  without changing any behaviour (bisected: R2 alone and the controller alone were identical). `Plan` now prints the derived
  text of the old fields and the new ones only when `fast_speed` is set: attacks off race 1 `0x3101e77ebe400a2b`, attacks
  on ownership off race 3 `0xafdc90af8795acc2`, both identical.

Harness fix found on the way (`spawn_yaw`, `World::spawn_with_driver_rolling_heading`, default 0 = the plain rolling spawn
bit for bit): T2's spawn is in a kink where the line crosses the track at about 10 deg; the plain rolling spawn points the car
along the track, and the lead lifted (throttle 0) for about 1 s after the spawn, so "the lead 6 m/s slower" became "the lead
not accelerating", which also latched the anomaly. The realistic test now spawns both cars along the line. A settling lift of
about 0.3 s after any rolling spawn remains (the solo car takes the same bends flat); the result is binned by the realised
gap at the onset, so it is reported, not corrected.

### Cause after R2 (trace T2 seed 0, gap 0.3, dv 6, faster; `target/g6/t_dv6f.stdout`)

The follower closes from 25 m to 13.8 m (centre) at 5.5 m/s. Then the Pressure gap law switches on (Following region), already
inside its desired gap (`d0 + h v` = 11 m bumper at h 0.15 s), and asks for the lead's speed at once: `v_target` 72 -> 60.1 m/s,
brake 0.62. The follower undershoots to 58.7 m/s (lead 61) and then runs 1.5-2.5 m/s slower and 14-24 m back to the braking
zone, full throttle; at that distance the tow does not give the speed back. The speed advantage is braked away by the soft
gap law, not by a safety bound (`v_safe` was +inf).

## Amendment R3 (Opus, registered before the change)

Behind the ownership switch (off: bitwise; `Plan`'s debug text unchanged off). A driver catching a car lifts and lets the
car run in; it does not brake for the gap it would like to keep. When the gap law is the binding limit of `v_target` (below
the free target and below `v_safe`), the Controller does not brake for it: the brake demand of the speed loop is 0 (coast;
throttle 0 as before). Every safety bound (`v_safe`, the safety feed-forward, the mirror pair) is unchanged and still brakes.
- `Plan.gap_coast` (set by the Planner with `fast_speed` when `v_gap < v_free` and `v_gap < v_safe` and `v_target == v_gap`).

Registered (ownership on, 10 seeds, 720 runs):
- (a) Trace case: no brake from the gap-law entry; the follower's lowest speed before the lead's braking onset is at least the
  lead's speed there - 0.5 m/s.
- (b) Median onset gap <= 0.25 s for dv >= 3.
- (c) More than 10 passes.
- (d) Contacts before the lead's braking onset (a rear-end on the straight) in at most 2 % of runs (14); all contacts
  reported per pass.
- (e) Ownership-off digests unchanged.

### Corrections before the R3 run was measured

- **R3 hole (found in the first trace, fixed before the measured run):** in a braking zone the gap law can also be the binding
  limit; coasting there took the follower into T2 at 47-51 m/s (profile 37) and off the track. `gap_coast` now also needs
  `v_free >= v` (the free target itself does not brake); in a braking zone the gap law brakes as before.
- **Harness: the rolling spawn starts in gear 0 at idle rpm** (`Vehicle::new_with_init`): every spawned car has no drive for
  about 0.6 s and the lead loses up to 2 m/s at full throttle; the follower sees that deceleration (4.4 m/s^2) through its
  perception delay and latches the lead. With `aligned`, the follower starts 1.5 s further back (not at T3: its straight starts
  in T2's exit, and 1.5 s further back is inside T2, 66 of 240 runs left the track) and the follower's anomaly detector is
  suspended for the first 90 ticks (`Driver::suspend_anomalies_for_tests`, a test hook; off by default).

### R3 result (`target/g6/real_r3c.stdout`, ownership on and off, 10 seeds, 720 runs each)

| | before (R1) | R3 |
|---|---|---|
| runs with the onset gap < 0.1 s | 1 | 62 |
| runs at 0.1-0.2 s | 25 | 140 |
| passes | 1 | 17 (all at the hairpin: 12 of 40 at < 0.1 s, 5 of 43 at 0.1-0.2 s) |
| contact ticks | 2 | 20, in 12 runs, all at the hairpin apex during an abort with the lead conceding; none before the onset |

- (a) **Fails in part.** No brake from the gap-law entry (coast). The lowest follower speed before the onset is 1.8 m/s below
  the lead's (registered 0.5): the gap law's floor is the lead's *perceived* speed, which lags.
- (b) **Fails for dv 3 and 6.** Median onset gap by dv 0/3/6/9: 0.48/0.36/0.29/0.17 s (registered <= 0.25 for dv >= 3).
- (c) **Passes.** 17 passes (> 10).
- (d) **Passes.** No contact before the lead's braking onset.
- (e) **Passes.** Attacks off race 1 `0x3101e77ebe400a2b`, attacks on ownership off race 3 `0xafdc90af8795acc2`.
- Ownership off for comparison: 0 passes, 0 runs < 0.1 s.

**Where the passes are now stopped:** T2 has 89 runs under 0.2 s at the onset and T3 30, with 0 passes; their Go attacks all give
up (T2 go 7 give-up 7, T3 go 10 give-up 10), and most runs never Go (no_go). The gap is no longer the limit at these corners;
the G2 decision (the ownership prediction) is. Next: trace a T2 run under 0.1 s that does not Go and one that gives up.

## R4 (registered 2026-12-05 before the behaviour changes; Opus contract)

### Harness fixes found by trace (test-only; Opus Q3 APPROVED WITH NOTES)
1. **T2 spawn at s = 880 m** (`OWN_T2_SPAWN`). The R3 warm-up put the T2 spawn at about 1000 m, the entry of the
   kink at 950-1120 m. A car spawned there with no yaw rate left its line and lifted (thr 0 for 1.2 s, the lead fell
   from 65 to 56 m/s) and latched as hard braking at tick 90. The fix is not a driver fault.
2. **Rolling spawns start in the gear for their speed** (`select_gear_for_speed_for_tests`, `#[doc(hidden)]`, called
   only from the realistic harness). The controller climbed from first gear one dwell at a time.
3. **Corner mistakes on** (`OWN_R4_MISTAKES`), as in races (`error_rate` x 0.3 Hz, each car's own seeded stream).

Result with the harness fixes (`target/g6/real_r4m.stdout`, 20 seeds, 1431 runs): 38 passes, all at the hairpin
(<0.1 s 32/97, 0.1-0.2 3/71, 0.2-0.3 3/59). T2 0/480 (no Go), T3 0/480 (Go 11, give-up 11). 70 contacts (50 at the
hairpin). Median closing at the lead's braking onset is negative in every dv group (dv 0/3/6/9: -0.59/-0.11/-0.57/-0.43 m/s).

### Q1: an anomalous lead is passed, not queued behind (user's question; APPROVED WITH NOTES)
With ownership only. The anomaly is split: **Slow** (reason 0 or 1, |t_dot| <= 1.0 m/s, inside the limits) and
**Erratic** (reason 2 or 3, or |t_dot| > 1.0 m/s; Erratic wins). Erratic keeps today's behaviour (v_S, no commit,
abort). Slow: an `avoid_pass` branch in `try_attack` ahead of the dwell/tow/gap/advantage gates picks a side with free
width >= car width + 2 x 0.5 m to the point of being clear ahead, no other car in that corridor, and the Planner fit;
both sides free -> the side away from the lead's t. v_S binds while the path overlaps the lead's corridor
(|dt| < half widths + 0.5 m) within the stopping distance, and is released once laterally clear. `abort_anomalous`
alongside fires only for Erratic. No side -> v_S, reason `avoid_no_side`.

Acceptance, new test `broken_lead` (the lead slowed by a cause: a test-only 30 % power cap from the straight before T2;
follower 0.3/0.5/0.8 s behind; seeds 0..20):
- (a) >= 90 % of runs the follower is ahead within 600 m of the failure; (b) 0 contacts; (c) 0 follower track-limit exits.
- Spin variant (steering perturbed): (d) 0 commits while Erratic; (e) 0 contacts.
- (f) Both digests bit-identical; `cargo test --release` passes.

### Q2: why the follower has no run
Step 1 (read-only): per tick from spawn to the onset, which limit binds the follower (free, v_P, gap law, v_S, path);
shares by dv and pairing; closing at the onset faster vs random.
Step 2 (only if the gap law or v_P binds > 30 % of straight ticks in dv 6/9): on a power-limited straight with a
non-anomalous pair opponent, h_pair = H_TOW = 0.10 s. v_P unchanged; corners keep h_pair.
Falsifier: free-bound > 90 % of straight ticks in dv 9 with negative closing -> not the gap law; revert, back to Opus.
Wake strength unchanged (REJECTED as a first change). T2's small dive gain is accepted (T2 is a low-pass corner).

Acceptance after Step 2 (1431 runs): (1) median closing at the T2 onset >= +0.5 m/s in dv 6 and 9; (2) >= 10 passes at
T2+T3; (3) per bin <= 2.5 x real (<0.1 <= 70 %, 0.1-0.2 <= 65 %, 0.2-0.3 <= 15 %, >= 0.3 <= 7 %); (4) contacts per
pass <= 0.6, none on straights; (5) digests bit-identical. Row 2 alone failing with 1, 3, 4, 5 holding is reported,
not a failure.

Order: harness commit -> Q2 step 1 -> Q1 + `broken_lead` -> rerun -> Q2 step 2 if triggered.

### R4 revision (Opus, after the attribution and the broken_lead baseline; registered before the code)
Evidence: the follower is free-bound 75-100 % of approach ticks (gap law <= 25 %, H_TOW trigger met only at hairpin dv9:
Q2 step 2 **not taken**). Wake off -> 0 passes (the slipstream helps). broken_lead baseline (30 % throttle cap): 1/30 ahead
within 600 m, 7 contacts, 2 exits; the lead is **not** latched anomalous (53 m/s > 0.85 pace min_v); on the straight after
T2 the follower closes at +6..8 m/s from 23 m but is refused by the tow gate (`no_dive_or_tow_straight`, cd_mult > 0.97 beyond
~20 m) and then by `commit_gap`/`commit_window`. Q1's Slow/Erratic `avoid_pass` is **dropped** (it needs a latch); Avoiding
stays the emergency fallback.

**Closing commit** (ownership and live abort only), in `try_attack` before the tow check, on a power-limited straight, not in a
zone, no dive window: `closing_05 >= V_CLOSE_MPS = 3.0`; `0 < gap <= G_CLOSE_MAX_M = 40`; overlap before braking
`gap + sum_hl <= closing_05 t_avail` (`t_avail = d_brake / v`); transition before the tail `gap / closing_05 >= l_trans / v`
(else `closing_late`); lead not Erratic (`is_erratic = anomalous && !speed_only`, else `closing_erratic`). Skips the tow,
`commit_gap`, `T_PULL_S` and `insufficient_run` gates; keeps dwell, view, path, `d_start`, geometry, traffic, conflict
station, two wide, bail-out. `AttackState.closing`; for it `abort_anomalous` only when Erratic, and `abort_closing_lost`
while `ds > sum_hl` and `closing_05 < 1.0`.

Acceptance: broken_lead (cap 0.3 kept): (a) >= 27/30 ahead within 600 m, (b) 0 contacts, (c) 0 follower exits; spin variant
(d) no closing commit on an Erratic lead, (e) 0 contacts; (f) ownership-off digests identical. two_car_realistic vs 6962db3:
contacts per pass not higher, no bin > 2.5x real, total passes not lower, closing entries at dv 0-3 <= ~1 per 100 runs.

### R4 closing commit: results (failed; reverted)
- First version (`target/g6/real_r4c2.stdout`): two_car_realistic regressed: passes 38 -> 35, contacts 70 -> 140
  (hairpin 50 -> 120), contacts per pass 1.84 -> 4.0. Closing commits in 75 runs, all at the hairpin, dv 6/9; most ended
  `abort_closing_lost` and the pair reached the hairpin braking side by side. broken_lead: (a) 1/30 (unchanged),
  (b) 7 contacts, (c) 3 exits; 2 closing commits, 268 `closing_late` ticks. (`abort_closing_lost` was implemented with the
  instantaneous closing `< 1.0`, not the registered `closing_05`.)
- Opus fix: closing-trend gate (instantaneous closing >= `closing_05`), falsifier F1: if dv 6/9 closing entries stay >= 30
  runs, the "recovering lead" diagnosis is wrong, revert. Result (`target/g6/real_r4d.stdout`): **69 runs with closing
  commits** (F1 falsified); passes 37, contacts 107 (2.89 per pass). **Reverted** (engagement.rs, predictive.rs at 6962db3).
- Second failure of the closing-commit design: Opus reviews the whole design before the next patch.
- Open questions recorded: the broken_lead row (a) "ahead within 600 m" may be geometrically unreachable with a 0.3 cap
  (the lead only drops 65 -> 53 m/s before T2; 600 m from the failure is on the short straight before T3) - a
  feasibility oracle is registered before any change to it (a change needs the user); the `path_in_motion` lock behind a
  crippled car (a long return transition blocks every commit for ~5 s while v_P pins the follower to the lead's speed).

## Race settings (2026-12-08): ownership + AO1/AA2/MM1/MJ1, 20 seeds, 1440 runs
Env `OWN_LB OWN_HW OWN_PLG OWN_WT OWN_AAF OWN_AO OWN_AAF2 OWN_MM OWN_MJ = 1` (`target/g6/real_race/race.stdout`).

| corner | passes | contacts | Go | give-up | off-track runs |
|---|---|---|---|---|---|
| T3 | 2 | 22 | 89 | 88 | 0 |
| T2 | 7 | 29 | 23 (run logs) | 16 | 12 |
| hairpin | 33 | 53 | 24 | | 22 |

T2's RROW counters read 0 although the run logs show Go (open; the wrap hypothesis was disproved: start 1079 < apex 1515).

### DI1-B (dive takes the inside bound at the window entry; default off, kept): failed
`OWN_DI=1` (`race_di1.stdout`): T3 give-up stayed 88/89, T3 contacts 22 -> 40, off-track runs 0 -> 54. Cause: the
transition is not cancelled at give-up, and at the edge clamp the path curvature term reached kappa*dt 0.147. Opus rule:
any later path-changing contract restarts the transition back to the original target at give-up.

### Go prediction bias (`OWN_DIAG=1`, `GOPRED`, `MeetDbg::xe_k/xo_k`)
Median lead travel error act - pred at Go (step = 6 ticks): T3 k3 -0.06, k6 +0.42, k10 +2.15, k15 +4.38, k20 +6.71 m
(n 89): the lead travels further than predicted, so the meet is found and then lost. Follower error +0.1..+0.9 m.

### OK1 (lead mirror factor `k_b` in the attacker's ownership prediction; `OWN_KC`, default off, bitwise checked)
Pre-registered read-only precheck (same Go states recomputed, `MeetDbg::xo_kb`, `target/g6/real_race/kc_pre.stdout`):
pick the smallest k_b in {0.95, 1.0} with T3 |median k10| < 0.5 and |median k20| < 1.5 m. **Failed**: T3 k10
+2.15/+2.08/+2.03, k20 +6.71/+6.49/+6.28 for k_b 0.9/0.95/1.0; k_b is not the lever. Hairpin is biased the other way
(k10 -4.20, k20 -7.35, the lead travels less) and T2 k20 +0.85. At the Go eval tick the lead model's measured decel is
median -1.62 at T3 (only 19/89 above the 2.0 keep gate, while the lead's brake input is median 0.51), but 18.8 / 19.8 at
T2 / hairpin (all kept for 1 s). Per the registration the next step is Opus's per-corner diagnosis.

### Per-corner diagnosis of the bias (Opus; `GTERM`, `target/g6/real_race/term.stdout`)
Terms per prediction step: the full-brake floor F (`v_cur - a_brake dt`) leads the first ~1 s at every corner, then
`pace v_mb` (A). Wrong inputs: v_c = `opp.s_dot` is the perception-delayed speed (+5.7 / +1.65 / +6.2 m/s vs the true
speed at T2 / T3 / hairpin; the snapshot is `preview_delay` = reaction time old, by design), and the modelled pace
(0.86 / 0.91) is below the effective pace 0.97-0.99. The relative `ds` is *not* stale (ego and lead delayed alike).

### OK2 / OK2' (default off, `OWN_PSF_A` / `OWN_PSF_B`; read-only precheck `psf_pre.stdout`): failed
| median act - pred [m] | T3 k10 / k20 | T2 k10 / k20 | hairpin k10 / k20 |
|---|---|---|---|
| off | +2.15 / +6.71 | -1.56 / +0.85 | -4.20 / -7.35 |
| (a') extrapolate ds and v | +2.23 / +8.03 | +3.24 / +6.98 | +0.28 / +0.95 |
| (b) pace 1.0 | +0.13 / -0.24 | -1.80 / -2.43 | unchanged |
| both | +0.95 / +1.93 | +2.84 / +4.49 | +0.28 / +0.95 |
Position check failed ((a') puts the lead 11-19 m ahead of the true gap). Second failure of the prediction contract:
Opus rejected further input corrections.

### Give-up counterfactual (`OWN_CF=1`, `cf.stdout`; reproduces 100% of the give-ups)
Give-ups that would not fire: (b) 0/88 T3, 0/16 T2, 0/4 hairpin; (v) speed-only extrapolation 46/88, 16/16, 0/4. The
accurate prediction (b) keeps every give-up; only (v), which is *more optimistic* at T3/T2 (k20 +8.03 / +6.98), removes
them. Verdict (Opus): prediction error is not the cause; the give-ups are physically right. Interpretation note: the
registration assumed the variants move toward the actual travel; this premise was not written down - an interpretation
supplement, not a relaxed criterion.

### Go inventory (`OWN_CF=1`, hindsight = the lead's actual travel from a first pass, `hs2.stdout`; diagnosis only)
Off reproduces 100% of the Go. Owned in hindsight (m_meet >= 0 and m_apex >= 0) at the Go tick: T3 2/89, T2 4/23,
hairpin 24/24. Go with (b): T3 0/89, T2 0/23, hairpin 18/24. Median m_meet at Go (off / (b) / hindsight): T3 +2.08 /
-8.60 / -9.75, T2 +2.36 / -3.24 / -1.86, hairpin +6.28 / +2.52 / +12.33. Verdict A at T3: the T3 Go are false Go
from the pace error and the give-up is right; these T3 states hold no real ownership chance.

### OK3 (pace 1.0 in the ownership prediction, `OWN_PSF_B=1`): race comparison (`ok3.stdout` vs `hs2.stdout`)
Rows: T3 give-up 88 -> 0 pass; hairpin passes 32 (>= 30) pass; hairpin contacts 56 (<= 58) pass; total contacts 106
(<= 114) pass but **T3 contacts 22 -> 34 fail**; excursions 30 (<= 37) pass; `cargo test --release` pass, off bitwise.
Record only: T3 passes 2 -> 4, T2 passes 7 -> 2 (T2 also loses its 4/23 Go owned in hindsight), hairpin Go 24 -> 14.
Observation (`OWN_SAFE_TRACE`, `safe_on/off.stdout`): 19 new T3 contacts (9 runs); in all 19 the lead is the safety
bound's car over the last 1 s (H1 0/19); v_safe >= v_f + 1 at t-0.5 s in 10/19 (H2 threshold 67% not met), v_safe ~ v_f
in the other 9. Off: 11 of the 22 T3 contacts have the same form. Opus judgment (in the "none of these" branch, not H2
re-read as a pass): the following safety bound, aimed at the right car, lets the follower close at 1.5-4 m/s inside the
corner; not an OK3 defect and not criterion 2 (in-path threshold outside braking zones). OK3 stays failed; user decides.

### Safety bound C-d1/C-d2 (following-gap corrections; default off; commit 2a9dcc42)
Contract (Opus APPROVED WITH NOTES): only the gap of the following safety bound in `assess_with_fix` (the expected
bound's gap and start ds, `safe_speed`'s gap) changes. In-path relation, lead record, v_X, ownership unchanged.
C-d1 `FOLLOW_GAP_DR`: ds' = ds + (v_c - v_ego)·d (perceived, equally delayed; d = preview delay).
C-d2 `FOLLOW_GAP_GEOM`: gap' = ds·(1 - κ(s_mid)·t_mid) - hl_ego,proj(psi_p) - hl_c,proj (κ from the frame heading change
over ±1 m). Both: ds' into C-d2. Race settings, 1440 runs, `target/g6/real_race/gf/{off,dr,geom,both}.stdout`.

| variant | passes T2/T3/hp (all) | contacts T2/T3/hp (all) | excursion runs | T3 following contacts |
|---|---|---|---|---|
| off | 7/2/33 (42) | 29/22/53 (104) | 34 | 11 |
| C-d1 | 7/1/44 (52) | 26/15/41 (82) | 35 | 3 |
| C-d2 | 7/1/32 (40) | 28/15/35 (78) | 30 | 8 |
| **both** | 7/2/41 (50) | 26/3/38 (67) | 36 | 0 |

Rows (judged on both): 1 T3 following contacts 11 -> 0, T3 contacts 3 <= 22 pass; 2 passes 50 >= 38, per corner >= floors
pass; 3 contacts 67 <= 109, excursions 36 <= 37 pass (close to the limit); 4 mechanism pass; 5 off RROW/REAL identical to
`race.stdout`, `cargo test --release` pass (+2 unit tests). Row 4, all SAFE ticks in the 2 s before each contact:
E_delay median 0.565 -> -0.005 (C-d1), E_geom 0.441 -> 0.056 (C-d2), sum 1.168 -> 0.094 (both). At the contact tick only:
both sum 0.21; C-d1 alone E_delay 0.34 vs off 0.29 is not comparable (the contact set changed). Opus audit: APPROVED WITH
NOTES. Known limits: first-order delay (relative acceleration over d ignored, ~0.2 m), over-compensation in the first
`preview_delay` ticks after spawn, symmetric correction (a pulling-away lead or the outside of a bend gets a larger gap).

### OK3 re-judged on top of both (second failure)
Rows registered before reading (`gf/ok3_rows_registered.txt`, same form as the original OK3 rows), `gf/ok3_both.stdout`:
T3 give-up 81 -> 0 pass; hairpin passes 40 >= 37 pass; **hairpin contacts 46 > 41 fail**; total contacts 66 <= 73 pass,
**T3 contacts 7 > 3 fail**; excursions 36 <= 39 pass; tests pass. Record only: T2 passes 7 -> 2, Go 129 -> 29.
Contacts: T3 5 x (phase '-', path_in_motion, follower 1.0-1.9 m laterally offset, bound active on the lead with a used
gap ~0.1-1 m, closing 0.5-1.5 m/s at contact) in 4 runs; hairpin 31 x no_go/abort_wait_return at ~2 m offset (both: 19).
Opus whole-design review (APPROVED WITH NOTES): OK3 does what it says; both failing rows are in the layer below the
decision - a partial-overlap zone (1-2 m offset next to the lead) that no controller owns. Next: read-only evidence E1
(hairpin No-Go return: rate per episode vs volume), E2 (T3: required gap vs bumper gap in the overlap zone), E3 (share of
contacts after > 0.3 s of partial overlap with bumper gap < 1.5 m), registered before reading; then one contract
"partial-overlap following and return" (switch, default off); then OK3 again. If that contract fails twice or OK3 a third
time, re-review whether the pre-decision partial offset (`attack_offset`) should exist.

### E1-E3 evidence (read-only, registered in `gf/e123_registered.txt`)
- E1 hairpin No-Go/give-up return: episodes 78 -> 88; contacts per episode 0.359 -> 0.477 (+33 %, just past the +-30 %
  falsifier), but runs with a contact per episode 0.256 -> 0.261 (same); the rise is repeat contacts in a run. No-Go
  decided at the same place (130 vs 128 m before the apex, bumper 5.1 vs 4.5 m). First return: bumper median 1.2 m,
  < 1 m in about half. Example: the lead moves laterally into the follower holding its offset (`lead_conceding`).
- E2 T3 (5 contacts): prediction not confirmed. From t-0.5 s the follower is 2-3 m/s above `vsafe` with brake only
  0.28-0.45; the used gap (C-d1+C-d2) is 1-1.5 m below the true bumper gap under hard braking (second-order delay
  residual, d 0.35 s) and goes negative. The bound is conservative; the speed tracking does not follow it.
  vf > vsafe + 1 in the last 0.5 s: T2 8/13, T3 4/7, hairpin 13/46 (OK3+both).
- E3 partial overlap (|dt| < 2.2 m, bumper < 1.5 m, > 0.3 s) before contact: T3 71 %, hairpin 80 %, T2 15 % -> one
  contract. Pending: Opus contract "partial-overlap following and return" ((i) standoff, (ii) return gate, (iii) a
  pedal response to a v_safe overshoot?) - the request was cut off by the usage limit.

### OV1 (hard bound at the pedals; `OVERLAP_TRACK`, default off, kept): REJECTED (premise falsified)
Contract (Opus): P1 pedal response to an overshoot above v_hard = min(v_safe, Abort cap while laterally near),
`bound_pedal` 0.3 / 0.4 / 0.8; P2 Abort cap on a lateral threat. Row A (`gf/both_ov1.stdout`): passes 50 -> 74,
**contacts 67 -> 152** (hairpin 38 -> 102), **excursion runs 36 -> 44**, **overshoot contacts 24 -> 80**; off bitwise.
Cause: at the hairpin the follower already brakes at the grip limit; the extra demand locks the fronts and the lock
release holds the brake at 0.56 (brake histogram 0.6:2411 of 2720 ticks), losing lateral grip side by side. Opus: the
Abort cap ("drop behind") is an infeasible order at the No-Go; no second OV1 patch. OK3+both+OV1 recorded only
(contacts 131).

### E5/E6 (`gf/e56_both.stdout`, both with `OWN_DIAG_ALL=1`; registered in `gf/e56_registered.txt`)
a_need = max(0, v_f - v_l)^2 / (2 max(bumper - 1, 0.1)) at the No-Go/give-up tick. Hairpin: contact episodes median
1.54 m/s^2 (22), no-contact 0.27 (58): confirmed. T3: 28.8 (2) vs 0.44 (208). The offset (>= 2.1 m) precedes the
decision in every episode (22/22 contact, 58/58 no contact): universal, not discriminating. Next: Opus finalises
contract AF1 (abort feasibility: before Go, `v_f <= v_l + sqrt(2 A_AB max(0, g - G_MIN))` as a planner target).

### AF1 (abort-feasible closing cap before a committed Go; `ABORT_FEASIBLE`, default off, kept): failed twice
Contract (Opus): planner cap `v_l + sqrt(2·0.8·max(0, g - 1))` on the engagement opponent before a committed Go (and
the nearest car ahead when not engaged), in a window of 3 s before the turn-in or while the lead brakes.
Row A (`gf/both_af1.stdout`): **passes 39 < 45**; contacts 67 -> 44 (T2 26 -> 6, T3 3 -> 2, hairpin 38 -> 36), no
corner up; excursions 36; **hairpin contact episodes 22 -> 17 (> 11)**; off bitwise. B (record): OK3+both+AF1 passes
31, contacts 31. Cause (`gf/af1_hp_trace.stdout`): at the hairpin No-Go the cap is in window at 77/77 decisions but
binds at 0: the perceived lead speed is ~0.35 s old while the lead brakes at ~20 m/s^2 (cap ~10 m/s too high).
Opus: no extrapolation (a cap inside the zone fights the tyre limit, OV1); AF1b = the same cap before the zone, gated
by E7. **E7 falsified** (`gf/e7_both_hp.stdout`, registered `gf/e7_registered.txt`): at the lead's deceleration onset
contact and no-contact episodes are both at equal speed (v_f - v_l -0.08 vs +0.31, a_need 0.00 vs 0.01, bumper 6.5 m);
the closing builds inside the braking zone. AF1 failure 2 -> Opus reviews offset-only-after-Go.

### Opus review after AF1 failure 2 (2026-12-08)
AF1 closed (REJECTED after two failures); offset-only-after-Go REJECTED (the offset is universal, E6; the groups are equal
at the lead's onset, E7). The defect: the follower out-brakes on its attack offset before the ownership decision; the
No-Go comes after the late braking is committed and dropping back is then infeasible (OV1). Candidate contract BP1 "no
out-braking before Go": decision deadline at the follower's own brake point (OK3 prediction there), and until Go a
planner target `v_l_pred + sqrt(2·0.8·max(0, g - 1))` with `v_l_pred` the lead line's reference profile at its
extrapolated station (switch `BRAKE_WITH_LEAD`, default off; rows: passes >= 45, contacts <= 67 no corner up, hairpin
No-Go contact episodes <= 11, excursions <= 39, median v_f - v_l at No-Go <= 1.0; then OK3 again). BP1 is the deferred
braking-battle area and a third contract only for OK3: a phase choice for the user (option 1, recommended: shelve OK3,
keep "both", go to graphics/app with BP1 first in the advanced overtaking phase; option 2: BP1 now). Record: AF1's
plain-following branch cut T2 contacts 26 -> 6 at a cost in passes (candidate for the advanced phase).
User decision (2026-12-08): option 1. OK3 is shelved (not adopted, no row relaxed); the "both" following-gap corrections
are the behaviour going forward; known limitations: the T3 false Go from the pace error, and hairpin side contacts after a
No-Go from out-braking before the decision. BP1 is the first task of the advanced overtaking phase.

### BP1 P0 and baseline bisect (2026-12-10)
BP1 ("no out-braking before Go", `BRAKE_WITH_LEAD`, default off, bit-identical off: 1515 RROW/REAL lines equal to HEAD) was implemented
and its P0 telemetry run (`gf/bp1_pre.stdout`, registered in `gf/bp1_registered.txt`). **P0 b falsified**: the lead-speed estimate
`v_hat_l` is 92 % above the true lead speed (signed median +4.46 m/s, |err| median 3.82, p90 5.99; the lead brakes earlier and
harder than the reference profile). **The premise vanished**: hairpin No-Go/give-up episodes with contact are 3 of 62 on HEAD
(was 22). BP1 is shelved, not counted as a failed contract (no production run).
Cause of the moved baseline (bisect, `gf/bis_*.stdout`, registered in `gf/bisect_registered.txt`; both config, 20 seeds, RROW sums):
| commit | T2 setups/contacts | T3 setups/go/contacts | hairpin go/contacts | passes/contacts |
|---|---|---|---|---|
| 43a5804a, 665b6bff | 179 / 26 | 211 / 82 / 3 | 47 / 38 | 50 / 67 |
| dc5ac41e (straight knots tied) | 198 / 66 | 0 / 0 / 0 | 61 / 28 | 70 / 94 |
| fdf181d3 = HEAD | 198 / 57 | 0 / 0 / 0 | 70 / 16 | 63 / 73 |
`dc5ac41e` (user request 2026-12-09, straight-line wobble) removes every T3 attack set-up and raises T2 plain-following contacts
26 -> 66; the prediction (one commit explains >= 80 %) held. New baseline for any later overtaking contract: `gf/bp1_head.stdout`
(passes 63, contacts 73: T2 57 / T3 0 / hairpin 16, excursion runs 29). Next: a new Opus contract for T3 set-ups and T2 contacts on top of the baked straights.

### T3 set-up recovery: D1, F1 (`SETUP_APEX_END`), D3 (2026-12-10)
Kept: the straight-knot bake (user decision). Cause of T3 set-ups 211 -> 0 (`gf/d1_T3_*.stdout`, `gf/dbg_*.txt`): the 2026-12-10 rebake left a
1.3 m/s rise inside the T3 braking zone (s 1855-1865); `try_setup` measures the zone drop over the falling run (to s 1855: 22.8 < 25) while
`dive_limits::heavy_braking_zones` measures to the apex (29.0). **F1** (Opus APPROVED WITH NOTES; default off, off bitwise: 1515 RROW/REAL lines
equal to `bp1_head.stdout`): `try_setup` and the defender's `zone_window` measure the drop to the apex (`heavy_measure_end`); unit tests
`crates/sim-core/tests/setup_apex_end.rs`. Rows (`gf/f1_all.stdout`): T2 and hairpin rows byte-identical (pass), T3 contacts 0 <= 3 (pass),
passes 63 >= 57 and excursion runs 29 <= 31 (pass), **T3 set-ups 76 < 158 (FAIL, first failure of this contract)**, T3 go 36 (old 82; record).
**D3** (`gf/d3_T3_f1.stdout`, `gf/d3_T3_old.stdout`; of 148 runs that set up in the old line but not with F1): predictions a, b, c falsified:
14 % of the remaining heavy refusals are `heavy_drop` (not `distance`); 101/148 are `offset_insufficient` (old: 3 runs), 0 are ds > 21 for the whole
window; ego speed at the window is equal (41.4 vs 41.8 m/s), but the follower is much closer to the lead (bumper 8.8 vs 13.3 m at window entry,
4.7 vs 14.2 m at its close), the same quantity that may drive the T2 contacts (26 -> 57). Next (Opus, registered when run): D2/D4 gap time series,
heavy_drop inside vs outside the window, direct offset margin. Row 1 (>= 158) is kept, not relaxed.

### T3 recovery: D4/D5, F2-T3' (rejected), P0-F3 (2026-12-10/11)
D4 (`gf/d4_off.txt`, 5415 `offset_insufficient` ticks, HEAD+F1): clamped 0 %; the lead is on the reference line (|t - line| median 0.07 m, D5);
at the predicted meet step the line is 3.4 m further inside at the lead's station than at the ego's (turn-in sweep), so a constant 3 m pull-out
lands 0.36 m from the lead (reach 2.7 m); Q1 held 100 %, Q2/Q3 not met (line slope on the straight -0.011). **F2-T3'** (`SETUP_LEAD_RELATIVE`,
constant offset + line drift; default off, off bitwise, NOT adopted): T3 set-ups 76 -> 86, offset_insufficient runs 165 -> 164 (predicted <= 40),
hairpin contacts 16 -> 22 and total 73 -> 77 (R4 violated): 2nd failed patch of the F1 series; Opus review: approximating the predictor is the wrong
design. **P0-F3** (`gf/p0f3_T3.txt`; smallest corridor-clamped offset, 3.0-9.0 m, with no entry conflict and m_apex >= 0): only 24 % of the refused
ticks (median 4.5 m when found); P-F3b (>= 60 %) falsified: in most of them the refusal is physically right (no offset avoids the lead's line at
the turn-in), so F3 (`SETUP_OFFSET_SEARCH`) is not built. F1 alone (set-ups 0 -> 76; R1 63, R2 pass, R4 73 within each corner, R6 29) stays; R3
(proxy set-ups / (set-ups + offset_insufficient runs) ~ 0.31 < 0.75) and R5 are open. The refused set-ups are the lead closing the door; whether
R3's opportunity definition should exclude "no offset avoids the lead's line at the turn-in" is the user's call (a row change).
