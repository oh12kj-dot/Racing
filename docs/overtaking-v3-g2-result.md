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
