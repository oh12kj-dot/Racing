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

## Observed-speed tables: implementation and P row (2026-12-04, after the Opus design review) - FAILED

Implementation (commits `1741c4e` tables, `6639580` harness):
- `crates/sim-driver/src/observed.rs`: `SpeedTable` (one `f32` per 5 m station, `NaN` = none; written when the observed `s`
  crosses a station, speed interpolated linearly at the crossing; a jump above 30 m or a step back does not write; the
  last cell wraps at the lap line) and `ObservedSpeeds` (own table, one per followed car, `BTreeMap`). The driver records its own
  perceived `(s, speed)` and every car perceived 0 to 200 m ahead (`OBS_RANGE_M`; the view itself has no range limit) from the fresh
  view, each tick. Nothing reads them to drive.
- Use (`ownership.rs`, `predictive.rs`): the opponent's expected speed is the table entry at its station (the model
  `pace * v_mb` where an entry is missing; the rate limit, `v_acc` and the measured decel are unchanged); `Normal`'s ego target is its own
  last-lap entry (the replay where missing); `Dive` and `Full` are unchanged. Interpolation needs both neighbouring stations.
- Unit tests (7 new, `cargo test --release -p sim-driver --lib`: 394 passed): an entry replaces the model (equal tables give exactly the gap
  term); no entries / entries elsewhere are bitwise the models; the Dive and Full plans ignore the ego table; the lap line wraps; jumps
  and jitter; the latest lap replaces the earlier.
- **Bits (unchanged behaviour):** attacks off, 15000 ticks, race 1 `0x3101e77ebe400a2b`; attacks on, race 3 `0xafdc90af8795acc2`. Both identical.
- Harness: `warm_up` runs the pair as spawned (same seed and gap, everything on, lead sighted) for one lap and 30 m; the follower's
  `ObservedSpeeds` are handed to the measured run (a hook), so the follower has followed the lead for a lap; seeds, gaps, the
  fixture and the measured quantities are unchanged. Deviation: the lap is a separate world, not the same world before the zone,
  because a lap with the follower's gap law on does not return to the nominal gap 0.1-0.4 s. `OWN_WARM=0|opp|ego` switch the tables.

**P row** (same flags `TYRE_SIM=1 TRACK_ON=1 OPT_LINES=1 CEIL_FLATOUT=1`, 3 corners x 4 gaps x 20 seeds, 480 runs, all with a prediction;
log `target/pb2-overtake-check/prow-warm.stdout`). Registered: `|median| <= 0.3 m` (hairpin and T3, Normal and Dive), T2 still passing,
Dive sigma at most 3 m.

| corner | plan | n | median [m] | mean [m] | sigma [m] | row |
|---|---|---|---|---|---|---|
| T2 | Normal | 80 | -1.72 | -1.77 | 1.85 | FAIL (was -0.00) |
| T2 | Dive | 80 | -5.78 | -6.32 | 2.52 | FAIL (was -0.11) |
| T3 | Normal | 80 | -1.40 | -0.74 | 5.91 | FAIL (was -0.42) |
| T3 | Dive | 80 | -4.74 | -5.06 | 4.58 | FAIL (was -0.61) |
| hairpin | Normal | 80 | -11.86 | -11.70 | 5.96 | FAIL (was -5.53) |
| hairpin | Dive | 80 | -23.93 | -23.72 | 6.56 | FAIL (was -8.69) |
| all | Normal | 240 | -3.10 | -4.74 | 7.00 | FAIL |
| all | Dive | 240 | -9.31 | -11.70 | 9.79 | FAIL (sigma limit 3) |

Worse than before everywhere (T2, which passed, now fails). `OWN_SIGMA_M` is **not** set (still the placeholder 0.8). Stop rule: no
further patch was made.

**Evidence (not a fix)**, same row split by table (`OWN_WARM`):

| tables | T2 N / D | T3 N / D | hairpin N / D |
|---|---|---|---|
| none (earlier row) | -0.00 / -0.11 | -0.42 / -0.61 | -5.53 / -8.69 |
| opponent only | -5.55 / -5.78 | -4.70 / -4.74 | -20.67 / -23.93 |
| ego only | +4.30 / -0.11 | +3.96 / -0.61 | +4.87 / -8.69 |
| both | -1.72 / -5.78 | -1.40 / -4.74 | -11.86 / -23.93 |

- The opponent table is accurate: in the seed 0, 0.4 s hairpin trace (`OWN_TRACE=0:0.4:false`, `TTRACE` lines) the table
  at the lead's station equals the lead's real speed (58.0 / 58.0 at s 3212, 47.4 / 47.4 at 3244, 12.6 vs 12.4 at 3337). Yet the error
  grows by 5 to 15 m. The old model lead (early, hard braking) was *cancelling* a too-slow ego replay.
- With the real lead the prediction at the first evaluation (tick 12, M now -31.0) gives `m_apex` -46.6 (Normal) and -45.6 (Dive),
  against the realised -16.6: the ego is predicted to cover about 315 m while the lead covers 331 m to the apex, but it really covers
  about 346 m. The **ego's longitudinal replay is about 30 m short** over the straight and the zone, for both Normal and Dive
  (the replay, not the lead, is now the dominant error; the previous "4 to 9 m" was measured only from the braking onset).
- The ego table is wrong in the other direction for this fixture: the warm-up follower, held by the lead (gap law, safety on), runs
  56 to 59 m/s on s 3061 to 3181 where the measured follower (safety off, free) runs 66 to 67 m/s. The last-lap speed of a car that has
  been following is its held-up speed, not the speed it takes when it attacks. This is a property of the design (last lap, own
  perception), not a bug: the unit tests pin the lookups.
- Not yet measured: why the Dive replay (free target `v_cap * scale`, the offset path, controller lag) is slow on the straight
  before the zone. The next discriminating check is the replay's `x_ego(t)` against the real ego's `s(t)` on the straight (no braking),
  at one seed, for the `Dive` plan; it needs a trace of the prediction's trajectories (not exported now).

Open for Opus (per the stop rule, no change made): the opponent table works as specified; the ego half does not (a held-up
warm-up lap, and the free replay is about 30 m short). The criterion `|median| <= 0.3 m` is not loosened.

## Opus review after the third P failure (2026-12-04)

- The learned-table code is reverted (929ad96, d99a4c2). It changed no driving, and the result is kept above.
- Re-measured without tables (seed 0, hairpin, 0.4 s, `target/pb2-overtake-check/owndbg4.stdout`, perceived delay aligned):
  the ego's Normal replay is **not** 30 m short.
  - From the first evaluation it is +7 to +14 m ahead on the straight, because the replay holds 67.8 m/s and the real car
    dips to 65.5-66.
  - It is -4 to -9 m behind in the slow exit, because the real car is faster than its plan at 15-19 m/s.
  - From the braking onset it is +2 to -6 m.
  - The opponent model was within 1 m from the onset (earlier trace). The 30 m in the table run came from the held-up own
    table. The opponent table making things 15 m worse, although its speeds match, points to an integration error.
    Not pursued.
- What is left of the hairpin bias (-5.5 Normal, -8.7 Dive): the attacker's own speed in the slowest part of the hairpin
  is above its plan. This is the hairpin tracking defect of the foundation (S2/S3 row 5, accepted as failing). T2 passes,
  and T3 is 0.4-0.6 m out.
- **The 0.3 m bias row cannot be met at the hairpin without fixing the foundation's hairpin driving (S5).** Two ways on:
  (a) the user accepts the P row as failing at the hairpin and T3, with the measured bias kept as a correction
  (+5.5 m Normal, +8.7 m Dive at the hairpin) and sigma (2-6 m) in the G2 thresholds, and G2 is judged by its own rows
  (pass share, contacts); or (b) the hairpin tracking is fixed first (part of S5), then P is re-run.
  Either way the criterion is not loosened here without the user (`CLAUDE.md` §4).

## Amendment 1 in the prediction (step A, 2026-12-04)

`ownership.rs`: the predicted `m_meet` and `m_apex` each get `c(v_a) = b_plan max(0, 30 - v_a)` (`b_Normal` 0.34, `b_Dive` 0.54 m per m/s;
`Full`, which the amendment does not name, takes the Normal slope), `v_a` the reference profile at the apex station. `Ownership` carries
`sigma(v_a) = 2.1 + 0.24 max(0, 30 - v_a)`; `OWN_SIGMA_M` is replaced by `own_sigma_m`. P row re-run (same flags, 480 runs, log
`target/pb2-overtake-check/prow-corr.stdout`), corrected prediction against the realised `m_apex`:

| corner | plan | median [m] | mean [m] | sigma [m] | re-check `|median| <= 1 m` |
|---|---|---|---|---|---|
| T2 | Normal | -0.00 | -0.14 | 1.75 | yes |
| T2 | Dive | -0.11 | -0.64 | 2.13 | yes |
| T3 | Normal | -0.42 | +0.00 | 2.04 | yes |
| T3 | Dive | -0.61 | -0.15 | 1.99 | yes |
| hairpin | Normal | -0.10 | -0.31 | 4.65 | yes |
| hairpin | Dive | -0.08 | -0.50 | 5.88 | yes |
| all | Normal / Dive | -0.07 / -0.20 | -0.15 / -0.43 | 3.10 / 3.79 | yes |

The fit holds: no re-fit. The original 0.3 m row stays failing at T3 (0.42 / 0.61) by the user decision.

## G2 behaviour (steps B and C, 2026-12-05)

Code (commits in `git log`): `AttackOptions::ownership`, `World::set_dive_ownership_enabled`, `PB2_OWNERSHIP=1`; Position, Go, dive braking,
waivers against the opponent only, give-up with the point of no return, counters and trace fields (`go / nogo / giveup / refused`,
last `(m_meet, m_apex)`). Unit tests for each step in `engagement/attack_tests.rs` and `ownership/tests.rs`.
Three small test hooks (not in a production path): `Driver::force_pressure_for_tests`, `clear_anomalies_for_tests` (`LeadModel::clear_anomalies`),
and `OwnTelemetry`/`own_position` read-outs. Row harness: `two_car_ownership` in `crates/sim-core/tests/overtaking_placed.rs`
(`OWN_SEEDS`, `OWN_ONLY`; both modes run by default; log `target/g2/rows1.stdout`).

One fix found while building the harness (a bug, not a retune): the Go decision waited for the ego's braking onset, but the
lead's turn-in station comes first and the existing TI abort ended the attack before any Go. With ownership on, the Go is now
also due when the ego's front axle is at the lead's turn-in station and M has not been seen (`ti_due`). Ownership off is untouched.

### Rows G2-1 .. G2-3 (20 seeds x 3 corners x 4 gaps = 240 runs per mode)

| gap [s] | ownership on, follower ahead 300 m after the apex | ownership off |
|---|---|---|
| 0.10 | 0 / 60 | 0 / 60 |
| 0.20 | 0 / 60 | 0 / 60 |
| 0.30 | 0 / 60 | 0 / 60 |
| 0.40 | 0 / 60 | 0 / 60 |

Per corner (T2, T3, hairpin) the share is 0/20 at every gap in both modes.

- **G2-1: FAIL.** No run ends with the follower ahead, so there is no fall with the gap and nothing at 0.10 s at the hairpin.
- **G2-2: FAIL as registered.** Contact episodes 1 in 0 passes (per pass undefined, the row needs at most 0.09). Runs with a Go: 0 (so no
  excursion in a Go run, trivially). Runs with an excursion: 15 with ownership on (deep > 1 m: 1), 24 off (deep > 1 m: 5).
- **G2-3: PASS, vacuous.** Off 0 ahead, on 0 ahead.
- Ownership-on counters over the 240 runs: attacks 46, set-ups 10, refusals 4046 ticks (`no_ownership`), Go 0, no-Go 10, give-up 0, aborts 11.
  Ownership off: attacks 96, set-ups 96, Go 0, aborts 96 (every set-up ends in the existing abort; the baseline here also has 0 passes).

What the smoke runs showed (evidence, not a fix): at T2 the Position check refuses or the Go is a no-Go; at T3 `m_apex(Dive)` is
negative in every committed attempt (-2 to -10 m); at the hairpin no set-up ever reaches a commit in the 160 m approach, so
the prediction is never evaluated. The contract's `on - 65 m` start gives a braking point under 1 s ahead at 65 m/s, below the
set-up window (2.5-3.5 s), so no set-up is possible from there. No bug was shown for these, so the stop rule's single fix was not used on them.

Harness deviations from the contract: the follower starts at the straight start before the set-up window, not at `on - 65 m`, for T3 and
the hairpin (starting in the corner gave 90 m excursions); the Pressure hook is applied from tick 5 once a lead is seen, and the
lead's anomaly latch caused by the rolling spawn is cleared at tick 30 (it blocked every prediction for about 2 s).

### G2-4: races 1, 3, 10, 12, 93600 ticks, PB2_FOUNDATION=1 PB2_ATTACK=1 PB2_FLATOUT=1, ownership off / on

| race | attacks | overtakes | pair incidents | attack episodes with a contact | contact ticks [start, rear, side, other] | excursion episodes (car-ticks beyond 1 m) | Go / no-Go / give-up |
|---|---|---|---|---|---|---|---|
| 1 off | 53 | 0 | 0 | 0 | [0,0,0,0] | 2 (52) | - |
| 1 on | 50 | 0 | 0 | 0 | [0,0,0,0] | 2 (45) | 2 / 16 / 2 |
| 3 off | 56 | 0 | 0 | 0 | [0,0,0,0] | 5 (2134) | - |
| 3 on | 55 | 1 | 3 | 0 | [0,0,0,0] | 4 (779) | 1 / 15 / 1 |
| 10 off | 28 | 2 | 3 | 2 | [0,19,43,0] | 6 (1820) | - |
| 10 on | 28 | 2 | 5 | 2 | [0,16,43,7] | 6 (1820) | 3 / 4 / 1 |
| 12 off | 56 | 0 | 7 | 4 | [0,7,8,10] | 2 (73) | - |
| 12 on | 46 | 3 | 6 | 2 | [0,0,30,15] | 4 (289) | 2 / 6 / 0 |
| total off | 193 | 2 | 10 | 6 | 87 | 15 (4079) | - |
| total on | 179 | 6 | 14 | 4 | 111 | 16 (2933) | 8 / 41 / 4 |

- **G2-4: FAIL on the strict reading.** Pair incidents 14 against 10 and contact ticks 111 against 87 are above the off run;
  attack episodes with a contact (4 against 6), excursion car-ticks (2933 against 4079) are below. Excursion episodes 16 against 15.
  Passes (overtakes) 6 against 2. Race 1 and 3 attacks-on-ownership-off digests below are unchanged. The "refused" column of the trace stays 0
  (the trace prints the Go counters, the refusal count is in the row harness only).
- Criteria 6 and 13 of the runner fail in all eight runs: the 26-min cut leaves every stop open (pre-existing for these runs, not caused by G2).

### Bits and tests

- Attacks off, 15000 ticks, race 1 (no FLATOUT): `0x3101e77ebe400a2b`, identical. Attacks on, PB2_FOUNDATION=1, ownership off, race 3: `0xafdc90af8795acc2`, identical.
- Re-run after the final code: both digests identical (attacks off race 1 `0x3101e77ebe400a2b`; attacks on, ownership off, race 3 `0xafdc90af8795acc2`); `pb2_session_equivalence` ok.
- `python -I tools/test-fast.py`: ALL PASSED (919 passed, 0 failed, 133 ignored).

### Open risks

- G2-1 and G2-2 fail as registered; G2-4 fails on pair incidents (14 against 10) and contact ticks (111 against 87) while attack episodes with a contact and excursion car-ticks fall.
- In the row harness every committed T3 attempt has `m_apex(Dive) < 0`, T2 mostly no-Go, and the hairpin never reaches a commit from the 160 m approach. The cause (prediction, plan limit, or the harness start) is not separated by evidence yet. Next discriminating check: log `(m_meet, m_apex)` for the Normal and Dive plans at the first Position test per run, against the realised `M` at the apex, at T3.
- In races the ownership switch gives 8 Go, 41 no-Go and 4 give-up (a Go ends in a give-up in 4 of 8), and 6 overtakes against 2; the sample is small.

## Amendment 2 (2026-12-05): the Dive at the baked per-zone limit, the harness from 4.0 s before braking

Commits: `296d406` (step 1: bake tool, `baked_dive_limits.rs`, `heavy_braking_zones`, `DiveLimits`), `4ba9e9d` and `3e4eaa9` (step 2: Dive plan and
ownership prediction at `f_lim`, `b_Dive` refit), `ab56670` (step 3: harness). Ownership off is untouched (the planner's `dive_brake_scale` is `None`
unless the ownership switch is on).

### Step 1: baked limits (`cargo test --release -p sim-core --test bake_dive_limits -- --ignored --nocapture bake`, about 12 s for 4 specs)

Rule as implemented: from `f = 1.00` in steps of 0.01 up to 1.30, one car alone, no mistakes, foundation on, 3 m inside; a step passes when the time
300 m after the apex is within 0.05 s of the `f = 1.00` time and the wheel excursion (the harness's `beyond_limits`) is within 0.25 m of the
`f = 1.00` excursion (the literal "within limits" failed at `f = 1.00` itself at T3). The limit is the last `f` before the first failure.

| zone (braking point / apex) | GT Proto A | B | C | D |
|---|---|---|---|---|
| T2 (about 1380 / 1515) | 1.29 | 1.30 | 1.10 | 1.07 |
| T3 (about 1790 / 1920) | 1.30 | 1.30 | 1.30 | 1.30 |
| hairpin (about 3165 / 3340) | 1.00 | 1.01 | 1.00 | 1.02 |

Spec B and C have a second entry for a wobbling zone (same apex). Hashes of track, spec, tyre (Similarity) and line key each table; a mismatch is an
error (`every_race_spec_has_its_baked_limits`, `a_different_tyre_or_line_is_an_error`, `any_hash_mismatch_is_an_error`), an unlisted zone uses 1.00.
These limits differ from the prototype's (1.15 / 1.15 / 1.03): T2 and T3 are higher, the hairpin the same in effect.

### Step 2: P row with the Dive at `f_lim`

| Dive median error [m] (predicted - realised `m_apex`) | T2 | T3 | hairpin |
|---|---|---|---|
| Dive at `f_lim`, `b_Dive` = 0.54 | -1.85 | -0.83 | +1.11 |
| refit, `b_Dive` = 0.47 | -1.85 | -0.83 | -0.00 |

Only the hairpin was beyond 1 m with a correction that can act (T2's apex speed is 30 m/s or more, where `c = 0`, so `b_Dive` cannot move T2; it stays at
-1.85 m, reported, not fitted). Dive sigma is unchanged (hairpin 5.95 m, T2 1.94 m, T3 2.03 m).

### Step 3: rows G2-1 .. G2-3 with the pair starting 4.0 s before the braking point (240 runs per mode)

| gap [s] | ownership on, ahead | off |
|---|---|---|
| 0.10 / 0.20 / 0.30 | 0 / 60 each | 0 / 60 each |
| 0.40 | 1 / 60 (hairpin) | 1 / 60 (hairpin) |

- **G2-1: FAIL.** Ahead at 0.10 s at the hairpin and at T2 is 0 / 20 each (registered prediction falsified); the pooled share does not fall with the gap (0, 0, 0, 1).
- **G2-2: FAIL.** Contacts per pass 0 / 1 = 0.000 (at most 0.09: ok), but the one Go run (the one pass) has an excursion, and the row requires none.
  Runs with an excursion 35 on (deep > 1 m: 3), 34 off (3).
- **G2-3: PASS** (1 on, 1 off).
- Counters, ownership on: attacks 99, set-ups 96, refused 84, Go 1 (Dive 1), no-Go 95, give-up 1, aborts 96. Off: attacks 101, set-ups 99, aborts 99.

Refusal and gating evidence (G2WHY, ticks, per corner): the existing set-up gates decide almost everything.
- Hairpin: no ownership phase ever starts. Set-up decisions: `setup_window` 3782, `geometry` 1944 (Gate G `heading_add` 0.166 rad > 0.15), `heavy_zone_or_distance` 451.
  The existing Gate G refuses the hairpin set-up geometry. A design limit, not a bug: not fixed.
- T2: ownership phases `no_go` 17212, `pending` 12787, `gave_up` 475, `go_dive` 1. T3: `no_go` 13573, `pending` 7463.
- `m_meet` (Normal and Dive) is constant at about -6.7 m, so the meet never passes the Go threshold `(1 - r) * sigma`; `m_apex(Dive)` at Go is mostly negative.
  The follower's gap law opens the nominal gap to about 0.2 s before the zone, which costs the position the Dive then has to win back.

### G2-4: races 1, 3, 10, 12, 93600 ticks, PB2_FOUNDATION=1 PB2_ATTACK=1 PB2_FLATOUT=1 (copied exe, 4 parallel)

| race | attacks | overtakes | pair incidents | attack episodes with a contact | contact ticks [start, rear, side, other] | excursion episodes (car-ticks) | digest |
|---|---|---|---|---|---|---|---|
| 1 off | 53 | 0 | 0 | 0 | [0,0,0,0] | 2 (52) | `0xd5662db6e2695c1e` |
| 1 on | 49 | 0 | 0 | 0 | [0,0,0,0] | 2 (48) | `0x7d47b7f23d771720` |
| 3 off | 56 | 0 | 0 | 0 | [0,0,0,0] | 5 (2134) | `0xfd18f06b5cf72b63` |
| 3 on | 50 | 1 | 2 | 1 | [0,0,0,6] | 3 (1593) | `0xe5920cfa4f7d9110` |
| 10 off | 28 | 2 | 3 | 2 | [0,19,43,0] | 6 (1820) | `0x07556b9f663f9143` |
| 10 on | 44 | 1 | 6 | 2 | [0,16,43,19] | 5 (647) | `0x85a0ae56bd57d82d` |
| 12 off | 56 | 0 | 7 | 4 | [0,7,8,10] | 2 (73) | `0x7f740e6e38b5dd11` |
| 12 on | 48 | 2 | 11 | 4 | [0,6,61,35] | 5 (137) | `0x26cd85626fb19bd8` |
| total off | 193 | 2 | 10 | 6 | 87 | 15 (4079) | |
| total on | 191 | 4 | 19 | 7 | 186 | 15 (2425) | |

Ownership on, Go / no-Go / give-up (from the OVERTAKE trace, last line per ego car summed; trace runs reproduce the digests above): race 1: 4 / 13 / 4,
race 3: 2 / 15 / 2, race 10: 7 / 2 / 5, race 12: 7 / 2 / 3; total 20 / 32 / 14.

- **G2-4: FAIL.** Pair incidents 19 against 10 and contact ticks 186 against 87 are above the off runs (the registered prediction said not above); attack episodes
  with a contact 7 against 6; excursion episodes equal (15), car-ticks lower (2425 against 4079). Overtakes 4 against 2.
- The extra contacts are at races 10 and 12 (side and other contact ticks), where more attacks and Go decisions occur
  (Go 20 against 8 in the first G2 result).

### Bits and tests

- Ownership off, final sim code: attacks off, 15000 ticks, race 1 `0x3101e77ebe400a2b`; attacks on, PB2_FOUNDATION=1, ownership off, race 3 `0xafdc90af8795acc2`. Both identical.
  (Step 3 changes only `tests/overtaking_placed.rs`.)
- `python -I tools/test-fast.py`: ALL PASSED (929 passed, 0 failed, 134 ignored).
- `pb2_session_equivalence` (`--ignored`): ok (1 passed, 837 s).

### Open risks and next suspects

- All three behavioural rows (G2-1, G2-2, G2-4) still fail. Depth is not the cause alone: with the Dive at `f_lim` and a long approach, the hairpin never reaches a Go (Gate G),
  and at T2 and T3 the Go almost never passes because `m_meet` is about -6.7 m. Next suspects, in this order: the meet term (m_meet) construction, the follower's
  gap law opening the gap before the zone, Gate G at the hairpin.
- The stop rule's single fix was not used: no code bug was shown by the evidence.
- The Dive prediction at T2 stays 1.85 m pessimistic (no correction acts there).

## Opus design review after the second G2 failure (2026-12-05): APPROVED WITH NOTES

- The obstacles, most binding first:
  1. Suspected: the construction of `m_meet`. The window is `sum_hl + COMPLETE_MARGIN_M` (about 7.6 m) and `reach` is 2.66 m, so a 3 m
     offset leaves 0.34 m of slack. The meet may fire at the first step inside the window, giving `M = 0.92 - 7.6 = -6.7` m.
  2. Gate G at the hairpin (`heading_add` 0.166 > 0.15).
  3. The gap law and the harness bucketing (use the realised gap at the braking point).
  4. No G1.
  5. The 1.30 bake at T3 is unverified; use 1.15 there until a re-bake with a higher cap.
- G2 is judged together with G1 after `m_meet` is fixed. The contacts with ownership on block a default-on, not the next step.
- **Registered measurement** (T2 and T3, gap 0.10 s, 20 seeds, ownership on, Dive): log the meet step, `ds`, `|t_e - t_o|`, `reach` and the
  terms (corridor clamp, `t_shift`, projected `opp_hw`) at each Go evaluation.
  - Confirms the defect: in at least 80 % of no-Go evaluations the meet is the first step inside the window, the separation is
    already below reach, and `M` is within 0.3 m of -6.7.
  - Falsifier: the meet comes later, with the separation falling from reach or more.

### The registered `m_meet` measurement (2026-12-05; logs `target/pb2-overtake-check/meetdbg-{T2,T3}.stdout`, all Dive evaluations)

| | T2 | T3 |
|---|---|---|
| evaluations | 2406 | 1405 |
| meet at the first step inside the window | 36 % | 82 % |
| ... and `M` within 0.3 m of -6.7 and separation below reach | 23 % | 55 % |
| median (separation - reach) at window entry | +0.16 m | -0.18 m |
| corridor clamp active | 1 % | 1 % |

- **The registered confirmation (at least 80 %) is not met.** It is partly confirmed at T3. At T2 most meets are later, with
  separation falling from above reach: real turn-in conflicts, some with `M` > 0.
- What it shows: with the 3 m inside offset, `reach` (2.66-2.80 m) and the lead's `t_shift` (about +0.2 m toward the inside)
  leave -0.2 to +0.2 m. The attacker is laterally in or at the edge of the lead's path when it closes in. The clamp is not the cause.

**Opus decision (G2 amendment 3).** With ownership on:
- The set-up offset is `max(I_INSIDE_OFFSET_M, sign * t_shift + reach + 0.3 m)`, clamped to the corridor, so that the attacker
  lines up clear of the lead's body.
- The meet is the first step inside the window at which the separation **falls** below reach. A separation already below reach
  at entry is in-path: refuse, decision `offset_insufficient`.
- Dive limit at T3: 1.15 (the prototype's value) until a re-bake with a higher cap finds a real limit.
- Harness: bucket by the realised gap at the lead's braking onset.
- Then G1 by design §4.4. G2-1, G2-2 and G2-4 are judged together with G1. G2-3 and the bit checks stay as they are.

## Amendment 3 and G1 (2026-12-05)

Commits: `88796e3` (G2 amendment 3), `0218bb4` (G1), and the one with this section (rows). Logs: `target/g3/` (`rows_g2.stdout`, `rows_g11.stdout`, `rt/r{1,3,10,12}_o{0,1}.stdout`,
`trace_r3.stdout`). All rows as registered; no row was loosened; no bug fix was made (the stop rule's single fix was not used: see "Why the rows fail").

### What was built

- **Offset (G2 amendment 3).** With ownership on the set-up offset is `max(I_INSIDE_OFFSET_M, sign t_shift + reach + 0.3 m)`, then clamped to the corridor at the lead's station
  (`clamp_target` with the ego half width). Off: unchanged.
- **Meet rule.** `ownership_prediction` takes the first step inside the window (`|ds| < sum_hl + 3 m`) at which the separation **falls** below `reach`. A separation already
  below `reach` at the window's entry sets `Ownership::entry_in_path`; `at_least` is then false. Position refuses with the set-up decision `offset_insufficient`
  (`ownership_refused` and `ownership_offset_insufficient`); at the Go decision an in-path prediction is a no-Go and is counted in `ownership_offset_insufficient`.
- **T3 dive limit 1.15: a cap on the baked value, not a re-bake.** `baked_dive_limits.rs` (above the bake marker, so a re-bake keeps it) has `ZONE_CAPS = [(350, 366, 1.15)]`,
  applied in `dive_limits_in`. Zone keys 350-366 are braking points 1750-1830 m: T3 for all four specs (keys 354, 358, 360). T2 (1.29 / 1.30 / 1.10 / 1.07) and the hairpin
  (1.00-1.02) are untouched. A re-bake with a higher range remains to be done.
- **Harness.** `two_car_ownership` buckets by the bumper gap in seconds of the follower's speed at the lead's braking onset (its brake input above 0.10 from 120 m before the
  braking point): edges 0.15, 0.25, 0.35, 0.50; prints `G2B` lines and the G1 lines. `two_car_g1_scripted` is G1-1. The race runner sums the ownership and G1 counters
  (`SCRATCH attack counters`).
- **G1** (`docs/overtaking-v3-g1.md`; `ownership::defender_eval`, `room.rs`, driver wiring). Candidate: behind within 21 m (centre), laterally clear of the defender by the two
  half widths, on the inside of the corner of a heavy zone it is in or within 3.5 s of. The defender predicts the follower at the Dive with `ownership_prediction`, roles swapped
  (the follower holds its present offset; the follower's plan numbers are the defender's own; the zone's baked limit). Gives the corner at `at_least(-(1 - r_d) sigma)`;
  releases (before the meet) when there is no prediction, the follower is in path at the entry, or `m_meet < -2 sigma`. The obligation is the existing room bound with the follower's
  present offset held and `+0.3 m`. Decision re-taken (held for 6 updates) until the follower is within `sum_hl + 2 m` behind or beside; after that kept to the exit or until it is
  more than `sum_hl + 2 m` behind; a pass is not a release. Counters `concede`, `concede_released`, `no_concede`, `status.conceding`, and `concede {0|1} {n} {no_concede}` at the end
  of the `OVERTAKE` trace line.
- Unit tests: meet rule (falling vs already below at entry, `a_separation_*`), offset (`the_set_up_offset_*`), `offset_insufficient` at Go, T3 cap, the defender's candidate
  (inside only, not in path, window, gap), give / release / risk scaling / in path, the room tracker (bound with 0.3 m, band, release rules, kept after the meet, pass is not a release,
  no concession to a follower not a candidate, mirror rule as fallback).

### Rows G1-1, G1-2, G2-1, G2-2, G2-3 (two-car, 20 seeds x 3 corners x 4 gaps = 240 runs per mode)

**G2-1: FAIL.** Follower ahead 300 m after the apex, ownership on (off is the same): nominal gap 0.10 / 0.20 / 0.30 / 0.40: 0 / 0 / 0 / 1 of 60 each.
By the realised gap at the lead's braking onset (the follower's gap law opens the gap: no run is below 0.15 s):

| realised gap [s] | pooled ahead | T2 | T3 | hairpin |
|---|---|---|---|---|
| <0.15 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| 0.15-0.25 | 0 / 88 | 0 / 47 | 0 / 18 | 0 / 23 |
| 0.25-0.35 | 0 / 56 | 0 / 13 | 0 / 22 | 0 / 21 |
| 0.35-0.50 | 1 / 52 | 0 / 0 | 0 / 18 | 1 / 34 |
| >=0.50 | 0 / 44 | 0 / 20 | 0 / 22 | 0 / 2 |

The share does not fall with the gap (0, 0, 1.9 %, 0) and is 0 in the lowest populated bucket at the hairpin (0 / 23). Ownership off: the same table.
**G2-2: contacts per pass 0 / 1 = 0.000 (at most 0.09: ok, one pass, which is also the ownership-off pass);** the registered clause of the G2 contract "no excursion of
either car in a run with a Go" fails: 3 runs with a Go, 2 with an excursion (runs with an excursion 31, deep > 1 m: 1; off 34, deep 3). Read on the G1 contract's wording the row is met
on a sample of one pass; read as registered in the G2 contract it fails. **G2-3: PASS** (off 1, on 1).
Counters on: attacks 87, set-ups 67, Position refusals 1535, Go 3 (dive 3), no-Go 64, give-up 3 (late 0), aborts 67, `offset_insufficient` 1595 (Position and no-Go).
(Before amendment 3: set-ups 96, refused 84, Go 1, no-Go 95.) Per corner, set-up decisions (ticks): T2 `offset_insufficient` 395, T3 1535; hairpin: no ownership phase,
Gate G `geometry` 1944 (as before: design limit, not touched).

**G1-1: PASS.** Scripted follower (attack options off, stays behind in the lead's path), 240 runs: concessions 0; candidates not given 5 (hairpin); follower attacks 0.
**G1-2: not exercised.** Real follower, ownership on: 1 run of 240 with a concession (T2, released, no contact, follower not ahead); candidates not given 73 (T2 49, T3 21, hairpin 3);
contact runs among the runs with a concession 0 of 1; the lead's loss to 300 m after the apex in that run 0.000 s (n = 1: not comparable with the real 0.78 s).

### Why the rows fail (evidence, no fix made)

- At the Go decision the Dive `m_meet` is the entry value (about -6.7 m) in 37 of 51 decisions at T2 and 19 of 19 at T3 (none at the hairpin: no commit); `m_meet >= 1 m` in 0.
- Diagnostic print (not committed), T3, 3 seeds: at the window entry the separation exceeds `reach` by only 0.03-0.2 m (offset 3.0-3.3 m, `reach` 2.65-2.74 m). The reference line moves
  toward the inside as the lead's station is ahead of the attacker's (`t_ref` -5.93 at the attacker's station, -5.70 at the lead's, 7 m ahead, at the zone start), and the separation
  falls below `reach` one to three steps after the entry. So the meet is again at the window's entry, now by the line's convergence rather than by the clamp; the 0.3 m margin is
  smaller than that convergence. That is a design shortfall of the offset rule (a margin that does not include the line's slope over the window), not a code defect: the code does what the
  decision says. An Opus design question: size the offset on the predicted paths (the largest convergence over the window), or evaluate the Go on a plan with that offset.
- The two-car T3 Go never happens, the hairpin never commits (Gate G, unchanged), so G1 is almost never exercised in the rows (1 concession in 240 runs).

### G2-4: races 1, 3, 10, 12, 93600 ticks, PB2_FOUNDATION=1 PB2_ATTACK=1 PB2_FLATOUT=1 (copied exe, 8 in parallel), ownership off / on

| race | attacks | overtakes | pair incidents | attack episodes with a contact | contact ticks [start, rear, side, other] | excursion episodes (car-ticks) | Go / no-Go / give-up | concede / released / no_concede (offset_insufficient) | digest |
|---|---|---|---|---|---|---|---|---|---|
| 1 off | 53 | 0 | 0 | 0 | [0,0,0,0] | 2 (52) | - | - | `0xd5662db6e2695c1e` |
| 1 on | 60 | 0 | 1 | 1 | [0,0,3,0] | 5 (1573) | 6 / 15 / 5 | 0 / 0 / 38 (15) | `0x7eb48a3cf63f49e9` |
| 3 off | 56 | 0 | 0 | 0 | [0,0,0,0] | 5 (2134) | - | - | `0xfd18f06b5cf72b63` |
| 3 on | 29 | 0 | 2 | 1 | [0,1,9,0] | 6 (4225) | 4 / 9 / 4 | 1 / 1 / 18 (54) | `0x4a0ca2dde9942bd3` |
| 10 off | 28 | 2 | 3 | 2 | [0,19,43,0] | 6 (1820) | - | - | `0x07556b9f663f9143` |
| 10 on | 31 | 1 | 1 | 2 | [0,16,43,19] | 2 (11) | 5 / 2 / 3 | 9 / 7 / 28 (2) | `0xdb0f624f903ca7e8` |
| 12 off | 56 | 0 | 7 | 4 | [0,7,8,10] | 2 (73) | - | - | `0x7f740e6e38b5dd11` |
| 12 on | 28 | 3 | 6 | 2 | [0,0,57,0] | 4 (1864) | 4 / 3 / 1 | 16 / 13 / 11 (3) | `0x3cf514fd96d0473c` |
| total off | 193 | 2 | 10 | 6 | 87 | 15 (4079) | | | |
| total on | 148 | 4 | 10 | 6 | 148 | 17 (7673) | 19 / 29 / 13 (Position refusals 45) | 29 / 21 / 95 (74) | |

(The off digests equal the earlier G2-4 off digests.) **G2-4: FAIL on contact ticks (148 against 87).** Pair incidents are equal (10 against 10: not above), attack episodes with a
contact equal (6), overtakes 4 against 2; excursion car-ticks 7673 against 4079 (not a registered criterion). Pair incidents are no longer above off (before: 19 against 10).
Concessions: 29 made (released 21), 95 candidates not given the corner.
The excess is race 3 on: four MAJOR incidents at ticks 30079-30954 (cars 17-22, a pile-up at s about 1560, the exit of T2); a traced re-run (33000 ticks, `trace_r3.stdout`) shows
no concession by any of those cars (`conceding` 0, `concede` 0), car 17 with one earlier Go and give-up, car 18 slowing to a stop at s 1560 behind it at tick 29876; the cause of that
stop is not established.

### Bits and tests

- Ownership off, final code: attacks off, race 1, 15000 ticks `0x3101e77ebe400a2b`; attacks on, PB2_FOUNDATION=1, ownership off, race 3, 15000 ticks `0xafdc90af8795acc2`. Both identical.
- `python -I tools/test-fast.py`: ALL PASSED (942 passed, 0 failed, 135 ignored).
- `pb2_session_equivalence` (`--ignored`): ok (1 passed, 925 s).

### Deviations and open risks

- G1: the mirror-rule trigger is kept as the fallback beside the decision (the contract says "replacing"): a follower that has earned the mirror keeps its room.
  "The meet" of the G1 decision is the follower within `sum_hl + 2 m` behind or beside, not the prediction's window (`sum_hl + 3 m`), so that "kept until fully behind" has a band.
  The evaluation is held for 6 updates (the engagement's own period). The defender uses its own plan numbers for the follower and the lead model's defaults for its own pace and decel.
- The offset clamp at the lead's station is one station, the planner clamps along the path.
- `entry_in_path` also makes the Go a no-Go (not only the Position refusal).
- `overtaking_placed.rs` has a clippy `eq_op` error (`wid - wid`, in `p_run`) from before this work; not touched.
- Open: the offset rule needs the line's convergence (above); the T3 limit needs a re-bake with a higher range; G1 has to be judged again once G2 produces Go decisions
  (G1-2 had n = 1); the race 3 pile-up with ownership on is not diagnosed; the hairpin still never commits (Gate G).

## Opus review after the third failure (2026-12-05): the binding constraints, measured

Logs: `target/g4/rows_g2.stdout` (rows, harness fix), `target/g4/exp_hairpin.stdout` (experiment, reverted). Diagnostic test `inside_room_at_the_zones` (ignored, prints only).

- **Inside room is not the limit (amendment-4 "go further inside" idea dropped).** Track limits are +-8.5 m at T2/T3/the hairpin approach (7.5 m at the hairpin apex); the
  racing line runs at -5.5 to -6 m on every approach, so there is about 14 m on the inside. But the meet is where the lead's line converges on the inside limit near the apex
  (the line reaches +4 to +5 at the apexes); a larger set-up offset does not move that station, and a path pinned to the inside edge while the line sweeps across exceeds the
  0.15 rad heading gate (the line's own heading reaches 0.22-0.34 rad in the turn-ins).
- **Harness artefact fixed (test-only).** The start-up latch ("lead stopped") was cleared only at tick 30; the follower braked (0.53) on it before and lost 2.4 m/s (trace T2 seed 0
  gap 0.10). Now cleared on every tick to 30. Effect on the rows: none worth noting (G2-1 table unchanged within one run per bucket): the realised gap is set by the follower's
  own gap law (it lifts to its Pressure gap; the braking-zone latency floor), not by the spawn.
- **The tow is weak at the set-up distances.** At 11-13 m behind and 0.5 m lateral the wake gives about 11 % drag reduction (about 0.2 m/s^2 at 60 m/s); the follower's speed
  deficit after the spawn stayed 1.1-1.5 m/s in the tow. The set-up (3 s before the braking point, production transition about 140 m for 3.2 m) takes it out of the tow; the
  time gap went 0.19 -> 0.30 s from the spawn to the braking point at T2. A later pull-out would gain under 0.1 m/s: not the lever.
- **T2/T3: the turn-in comes 50-80 m after the braking point**, so the attacker must be nearly alongside at the braking point; from 0.15-0.25 s it is not. The dive prediction is
  then correctly negative. These corners are hard passing places by geometry.
- **Hairpin: Gate G is the blocker, and it is about the apex.** The heading violation is where the inside offset is pinned at the engagement bound around the apex (3315-3350 m;
  the line's heading 0.15-0.19 rad there while the attacker follows the kerb). **Experiment (reverted):** heading test skipped on clamped samples, hairpin rows only:
  - ownership on: set-ups 25, Go 10 (dive 7), follower ahead 3 of 80 (gap 0.10: 2/19, gap 0.40: 1/20); the lowest realised bucket <0.15 s: 1/9;
  - **contacts 22 episodes in 14 runs (per pass 7.3)**; 25 concessions, contact in 14 of them; excursions 8 runs (deep 4); one run did not end;
  - ownership off: 40 set-ups, 1 pass, contacts 14 episodes in 11 runs.
  - In the contact runs the Go was taken on a positive prediction (`m_meet` +0.4 to +4.8 m) and then **given up**. (Corrected after the trace below: the `position_apex`
    values 5-10 m in the `GROW` lines are the Position prediction, not the realised position.)
- **Trace (hairpin, gap 0.10, seed 0, experiment switch on; reverted after).** Go (dive) at tick 270 with `m_meet` +0.43 m while the follower is 15.7 m (centre) behind,
  before the lead brakes; one update later (tick 276) the lead is braking and the Dive `m_meet` is -5.2 m: given up, the follower brakes behind (12-15 m). In the hairpin the
  follower, on the inside (+3.3 m) and faster at the apex (15.8 against 13.5 m/s), closes to 3.4-4 m (centre) beside the lead at the exit while the lead's exit line comes back
  across: the contact is there, after a give-up, not in the dive. So at the hairpin the Go prediction flips sign at the lead's braking onset (the P row's known hairpin bias,
  accepted with a correction on 2026-12-04, is not covered by that correction for this case), and a given-up attacker left on the inside at the exit is not separated from the
  lead's exit line.
- **Decision.** No production change from this review. The hairpin pass is reachable (the attacker gets ahead at the apex) once Gate G admits the pinned apex, but it then gives
  up and collides. Next registered questions (Opus, before any patch), with the experiment switch at the hairpin:
  (1) the Go before the lead's braking onset: is the hairpin Go prediction biased while the lead has not braked (compare `m_meet` at Go with the realised `M` at the meet,
  all Go runs, seeds 0-19; falsifier: the Go `m_meet` is within 2 sigma of the realised); (2) the exit contact after a give-up: the given-up attacker's lateral target
  (abort return) against the lead's exit line, seeds 0, 6, 8 (contact ticks, both cars' `t`). Gate G is changed only together with fixes for both, as one amendment.

## Amendment 4, 4b, 4c (2026-12-05): hairpin first, failures attributable

User 2026-12-05: hairpin first; make each failure attributable. Contract: `docs/overtaking-v3-g2.md` Amendment 4 / 4b / 4c.

**Diagnostics added (test only).** `OWN_DIAG=1` in `two_car_ownership` prints, for every run with a Go or a contact, an event log:
the lead's braking onset, each ownership phase change with the predictions, the realised `M` at the meet and the apex, each
contact with both cars' `t`, their lateral speeds toward each other, the follower's phase and target, and the return decisions.
Logs: `target/g5/diag_hairpin2.stdout` (before, with the old experiment switch), `a4_rows.stdout`, `a4b_rows.stdout`,
`final_rows2.stdout` (final code).

**Answers to the registered questions (before the change).** Q2: 34 of 36 hairpin contacts were the follower in
`abort_wait_return`, moving into the lead near the apex from the inside, in the dead band between the Abort cap (`sum_hl + 1 m`)
and the return margin (`sum_hl + 2 m`); with ownership off as well. Q1: every Go taken within 9 ticks of the lead's braking onset
was given up (6 of 6); the Go read a lead deceleration not yet measured (`DECEL_TAU_S` 0.1 s).

**Hairpin, A-C (`a4_rows.stdout`).** P4-A pass (Go 2). P4-B: give-ups 0 of 2 (pass); Go bias +6.7 m (n = 2) above one sigma: **fail**.
P4-C: abort contacts 1 (was 34): pass. The event log attributes the bias: 9 ticks after the realised meet the prediction (meet at
its first step, `M` observed) was +4.6 m against -2.8 m: the Amendment-1 correction is applied at zero horizon (4b).

**4b.** P row re-check (hairpin): Normal median -0.07 m, Dive -0.00 m (pass, `a4b_prow.stdout`). Rows: no Go at any corner (the
predictions no longer own the hairpin from the realised gaps).

**Rows, final code (`final_rows2.stdout`, identical to 4b):**
- G2-1 **FAIL**: follower ahead 1/60, 0/60, 0/60, 1/60 (0.10 / 0.20 / 0.30 / 0.40 s); hairpin 1/20 at 0.10. Realised buckets:
  <0.15 s 0/10, 0.15-0.25 0/78, 0.25-0.35 0/56, 0.35-0.50 2/52.
- G2-2 **FAIL**: 1 contact episode for 2 passes (0.5 per pass, limit 0.09). The contact (hairpin seed 10, gap 0.10): after a no-Go,
  in `abort_wait_return`, the follower 4.2 m/s faster than the lead despite the cap, the lead turning in across it (5.4 m/s
  lateral) while conceding; the follower then completed the pass.
- G2-3 pass (off: 1 pass; on: 2).
- G1: hairpin 24 concessions, 1 contact run; T2 and T3 0.

**G2-4 races (1, 3, 10, 12, 93600 ticks; on = final code `target/g5/ft2`, off = same exe path, `target/g5/ft`).**
- Before 4c, race 12 with ownership on stopped the whole field from tick 24000 to the end (the release yield ratchet, 4c).
  With 4c no interval of 10 s with 3 cars below 1 m/s in any race.
- Totals on / off: attacks 191 / 193; pair incidents **33 / 10**; attack episodes with a contact 5 / 6; contact ticks **98 / 87**;
  excursion episodes **33 / 15** (car-ticks 2922 / 4079); Go / no-Go / give-up 31 / 39 / 28. Race 12 alone: 18 pair incidents,
  19 excursion episodes. **G2-4 FAIL** (pair incidents, contact ticks, excursion episodes above off).
- Passes by the real-data rule (`tools/overtaking_passes_sector.py`): on 4 in 293 close sector-laps (0.1-0.2 s: 1/36), off 1 in 300.
  Real (VIR): 0.1-0.2 s 26 %, 0.2-0.3 s 5.6 %.

**Bits and tests.** Ownership off, final code: attacks off race 1 `0x3101e77ebe400a2b`; attacks on race 3 `0xafdc90af8795acc2`.
`cargo test -p sim-driver --lib` 417 passed (new: `go_waits_until_the_leads_braking_is_measured`); `python -I tools/test-fast.py`
ALL PASSED (943 passed, 0 failed, 136 ignored).

**Conclusions.**
- The hairpin contacts and the early Go were two attributable defects and are fixed (contacts 22 -> 1, give-ups 6 -> 0).
- With the prediction now honest, no corner is owned from the realised gaps (>= 0.15 s at the lead's onset, the lead braking
  normally). The P row and the event logs agree: the dive ends about 3 m short at the hairpin meet. In this harness the lead has
  no braking margin against the dive (P4); passes there need it, and P4 is fitted in S5 to the real gap table. G2-1 cannot
  pass before that.
- Amendment 4 has failed twice (rows, races): by the stop rule the next patch waits for the Opus review of the whole design. Its first
  input is the race-12 incident attribution (18 pair incidents, 19 excursions) with the same event-log method.
- The release-yield ratchet (4c) is also in the ownership-off path (kept for bit identity).
