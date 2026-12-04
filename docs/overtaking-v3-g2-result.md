# Overtaking v3: P row and G2 result (STOPPED after step 2: the P row fails at the hairpin)

Contract: [overtaking-v3-g2.md](overtaking-v3-g2.md). Stop rule applied: the P bias row failed, so steps 3 (the switch and the
G2 behaviour) and 4 (G2 rows, G2-4 races) were **not done**. Nothing in the production behaviour changed: ownership is
telemetry and test hooks only.

## Done

- Step 1 (commit 7d4cfd9): `ownership.rs`, telemetry, no behaviour; unit tests.
- Step 2 (this commit): P row harness (`overtaking_placed.rs`, `two_car_ownership_p_row`, `#[ignore]`), prediction fixes below.

## P row (3 corners x 4 gaps x 20 seeds, Normal and Dive; error = predicted - realised `m_apex`)

Fixture: follower 65 m before the corner, scripted 3 m inside from `on - 60`, safety layers off (view and lead model kept),
lead blind and unscripted, Dive realised with brake scale 1.0 from the probe onset. Realised `M` at the apex station.

| corner | plan | n | median [m] | mean [m] | sigma [m] | row (|median| <= 0.3) |
|---|---|---|---|---|---|---|
| T2 | Normal | 80 | -0.00 | -0.14 | 1.75 | PASS |
| T2 | Dive | 80 | -0.11 | -0.64 | 2.13 | PASS |
| T3 | Normal | 80 | -0.42 | +0.00 | 2.04 | FAIL (0.42) |
| T3 | Dive | 80 | -0.61 | -0.15 | 1.99 | FAIL (0.61) |
| hairpin | Normal | 80 | -5.53 | -5.74 | 4.65 | FAIL |
| hairpin | Dive | 80 | -8.69 | -9.12 | 5.88 | FAIL |
| all | Normal | 240 | -1.09 | -1.96 | 4.09 | FAIL |
| all | Dive | 240 | -1.51 | -3.30 | 5.60 | FAIL |

Median error of the hairpin by gap (0.1 / 0.2 / 0.3 / 0.4 s): Normal -2.3 / -4.4 / -7.2 / -8.1; Dive -5.1 / -7.3 / -10.0 / -13.2.
`OWN_SIGMA_M` was **not** set from the Dive sigma (the bias row failed; it is still the placeholder 0.8). The Dive sigma is
about 2.1 m at T2 and T3, 5.9 m at the hairpin.

## Prediction fixes made (each from evidence)

1. **Apex finding.** The relative scan of `braking_ahead` moved the apex by 25 m with the grid phase (3305/3310/3330); now
   `apex_station`, an absolute 5 m grid (first falling-run station after which no lower speed within 40 m). Deviation from the
   contract text ("`braking_ahead`"): the contract's apex was not stable.
2. **Scan lattice.** The 5 m planner lattice made the ego replay and mirror table jitter by +-2.5 m between ticks. The ownership
   prediction scans every 1 m (`OWN_SCAN_STEP_M`), with per-station tables. The planner's and `lead_trajectory_braking`'s 5 m
   scans are unchanged.
3. **Rate limit of the opponent.** The mirror speed (the speed the lead *should* have) was used as the lead's speed, so it dropped
   17 m/s in one 0.1 s step and then oscillated (61, 65, 55, 63 ...). Now it cannot lose more than the deliverable decel per step.
   This moved the hairpin median from +5.5 / +6.6 m (Dive / Normal, 2 seeds) to the negative values above. It is the one
   allowed prediction fix; the P row was re-run once (above).

## Evidence of what remains (not fixed: out of the stop rule)

- T2 passes. T3 is 0.4 to 0.6 m (close). The hairpin error grows linearly with the gap (-0.29 m per metre of gap), so it is the
  lead's behaviour, not the ego's: in a seed-0 trace at the hairpin the real lead's `v_horizon` at the onset was 71.4 m/s where
  the model's nominal formula (skill 1.0 stations, `K_C` 0.9) gives about 57 m/s, i.e. the real lead starts braking about 16 m
  later (its braking decel and braking point come from its own random `DriverModel`; the mirror model is one nominal driver).
  With a rate limit the model lead still brakes at the maximum and early. The ego replay is within 4 to 9 m at 1 to 4 s
  (real ego slightly faster, controller lag).
- Open question for Opus (not decided): model the opponent's decel with the ego's own `skill_plan` instead of the skill-1.0
  mirror at `K_C`, or by the planner replay, or accept a hairpin-specific sigma. The contract's rule "if the bias fails, the
  prediction is fixed first" applies; this needs a design decision, not another patch.

## Bit identity and tests (after the step-2 changes)

- Attacks off, 15000 ticks: race 1 `0x3101e77ebe400a2b`, race 3 `0xddeccbf6501ccba3`, race 10 `0xda4077fa7c88e7df`,
  race 3 PB2_FOUNDATION=1 `0x5a6614b612f5bf18`: all identical to the baselines.
- Attacks on, ownership env off (PB2_OWNERSHIP=0), race 3: `0xafdc90af8795acc2`, identical (there is no switch yet).
- `cargo test --release -p sim-driver --lib`: 387 passed, 0 failed.
- Not run: `python -I tools/test-fast.py`, G2-1..G2-4, `pb2_session_equivalence` (no behaviour changed since step 1).

## Opus decision after the P failure (2026-12-04, registered before the re-run)

- **Cause found in the code, not in the lead model:** the prediction advances both cars by `v dt` in `s`. `s` is the
  centreline arc length, so a car at lateral position `t` advances `v dt / (1 - kappa_c t)` (`kappa_c` = `Track::frame_at(s).curvature`,
  left positive, `+t` left). The ego 3 m inside a hairpin covers several metres more `s` than predicted: the predicted `M` is
  too low, as measured (negative error). The error grows with the corner's curvature, which matches the pattern: T2 passes,
  T3 is slightly out, the hairpin is far out. The step-2 trace also shows the real ego 4-9 m ahead of its replay.
- **Fix:** each step of both cars is `v dt / max(1 - kappa_c t, 0.5)`. The ego uses its path `t` (reference plus the path's
  `dt`). The opponent uses the reference plus its `t_shift`. Nothing else changes, and `K_C` stays 0.9.
- **Prediction (falsifier):** the hairpin median rises by at least 3 m (Normal and Dive), and T2 changes by less than 0.5 m.
  If the hairpin moves by less than 2 m, this cause is rejected and the lead's braking model is next.
- The row is unchanged: `|median| <= 0.3 m` per corner and pooled.

**Result (same flags, baseline reproduced exactly):** hairpin median -5.53 to -4.60 (Normal, +0.9 m), -8.69 to -7.11 (Dive, +1.6 m);
T3 -0.42 to +1.88 and -0.61 to +1.80 (overshoot); T2 -0.00 to -0.36, -0.11 to -0.70. The hairpin moved by less than 2 m: **the
cause is rejected as the main one** and the change is reverted (logs `target/pb2-overtake-check/prow-{base,metric}.stdout`).

## Opus design review after the second P failure (2026-12-04)

Evidence (hairpin, `target/pb2-overtake-check/owndbg*.stdout`, six seeds at 0.4 s):
- The apex is stable: `apex_station` gives 3340 m from every station of the zone (new test
  `the_apex_is_the_same_from_anywhere_in_the_zone`, passes). It is not the cause.
- The perceived gap is within about 1 m of the true one. Both cars' perceived states are about 0.17 s old, equally.
- After aligning that delay, the predicted paths from the attacker's braking onset match the real ones: the
  opponent within 1 m for 3 s, the ego within 4 m (it is faster than its replay late in the corner).
- The bias comes from the last 1-2 s before the apex (3340 m, profile 14.0 m/s). The real lead runs 11.9-13.3 m/s
  there, against 13.5 predicted (`p_c v_ref`). The follower on the inside runs 14-15.6 m/s, above its replay. `M` changes
  by 4-5 m over those 38 m. Error by seed at 0.4 s: -15.1, -8.0, -6.9, -7.2, -5.1, -9.6 m. At 0.1 s it is mixed
  (+6.4 to -4.7 m).
- This is the foundation's known hairpin defect: the cars do not hold the reference through the slow corner (P2, S3 row 5
  accepted as failing). The longer horizon at a larger gap spends more time in it, so the error grows with the gap.

Decision (design §4.2 already says the opponent's braking is "learned from the zones this driver has watched"): **the
prediction learns speeds from observation.** The prototype's traces did this and gave a bias of -0.03 to -0.26 m.
- **Opponent:** each driver keeps, per opponent it has followed, the speed it observed at each 5 m station (from its own
  perception, the last lap seen, within view range). Its expected speed is that table; the mirror model at `K_C` is used
  only where the table has no entry. The measured decel of a car seen braking stays as now.
- **Ego, Normal:** its own realised speed at each 5 m station from its last lap (its own perception), with the replay where
  there is no entry. **Ego, Dive:** the replay, unchanged (no observation on a line it has not driven).
- Memory: one `f32` per 5 m station per car followed (about 920 per car on Aoyama). Deterministic; nothing random.
- P-row harness: one warm-up lap (the follower follows the lead for a lap before the measured zone), seeds and gaps unchanged.
- Registered prediction: hairpin and T3 `|median| <= 0.3 m`, T2 still passing; Dive `sigma` at most 3 m. If the hairpin
  is still beyond 1 m, the ego's replay on the inside line (Dive) is the next suspect.
