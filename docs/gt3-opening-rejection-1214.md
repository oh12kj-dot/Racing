# Launch alternatives, 2026-12-14 JST: engineering rejection

**Do not cherry-pick, do not ship.** Trial only (integration/astra-grid-pressure-1213), no change to master, desktop shortcut or cooking. Stage uses f7df6aba with shipping dry+wet Q11, same simulation sources under 2260863b. C=f0e8047f; G=e199f5da; J=e526ad29. H and I were intermediate local binaries. No FFI/UI claim for these rejected candidates.

## Reproduce

Use this worktree as cwd. target/grid-replay/replay-inputs.txt gives exact binary/asset SHA-256s, input commands with fresh output names, original CSV and log hashes. Static cfg and 60 Hz stepping / 20 Hz export are in crates/sim-session/examples/drive_stage_check.rs. Each replay starts from the seed, NOT from rounded telemetry. The *_pack.csv files preserve 24-car full rows for the decisive pre-impact windows; target/rear_cases.py extracts pairs (CSV car IDs start at 0; numbers here start at 1). Green-relative seconds, not wall/session seconds. Regenerate analyses:

    python target/mgrid.py q11clean_3 gridI_3 q11clean_w42 gridCprod_w42 gridI_w42 gridJ_w42
    python target/gridcase.py gridI_3 gridCprod_w42 gridI_w42 gridJ_w42
    python tools/summarize_drive_stage.py 8 target/q11clean_w42.csv target/gridJ_w42.csv
    python tools/audit_clear_road.py 8 target/gridJ_w42-lines.csv target/q11clean_w42.csv target/gridJ_w42.csv

See target/grid{Cprod,G,H,I,J}_*-gate.txt. Existing q3full and q11clean logs are archived shipped-equivalent dry and wet paired runs. J unit tests 2/2 launch cases only, I 478 driver +17 FFI passed (4 ignored); passing isolated tests was not a release criterion by itself.

## Opening

Current start planner suppresses alternative offsets during its initial lane; only afterwards it tries to feed back to the reference. Trial lets an observed closing advantage choose a single quintic branch within the lane phase after front/side/rear and edge checks. G also lets an admitted branch defer a merge if that would surrender clear space to a slower line. I required projected gain of one vehicle length during the move; J required same opponent and direction with sustained observed approach across a perception delay. No rank, seed, slot or random swerve logic. No change to ordinary braking or adhesion.

* Dry seed 3 I: total time with three centers separated laterally >=2.15 m in any 12 m longitudinal cluster at 0–280 m was 0→3.55 s and at 280–550 m 0→0.10 s. Order changes persisting >1 s by segment 5+9→6+10 (not necessarily passes). #9 closed from 20.91 m behind #7 at 6.95 s to 10.90 m behind by s280, 4.12 m behind by s550: a duel, not a completed pass. No sampled contact in first 35 s.
* Wet 42 C: same metric 0→7.70 and 0→2.30 s, but convergence at 24 s unchanged (17/24 within 0.8 m of reference). More conservative J: 0→0.45 and 0→0.35 s; 7+14→10+10 sustained order changes. #15 moves from 22.35 m behind #13 at 9.55 s to 14.33 m behind by s280 and 29.33 m ahead by s550, with >=3.2 m lateral center separation while |ds|<5 m before s550. First 35 s no sampled contact, but 18/24 already near reference by 24 s. An alternative can work, not a fix for general single-file convergence.

## Full race blockers

Elapsed/contact metrics are 20 Hz active car-seconds excluding pit and finish, not accident counts. Peak contact is a sampled kN proxy. Close slow screen: after 15 s, <16.67 m/s, leadgap <20 m, excluding s3300–3400. It is a screen, not proof of avoidability.
* Dry 3 C: 24 finish and race pass counter 11→13 but #17 slowed with seven behind and close slow screen 12.70→34.35. Wet 42 C: 24 finish but contact 5.50→14.15, peak 38.4→151.7 kN.
* Dry 8 (seed 8, five laps) G: 24→21 finish. H: restored 24 but 40.1→281 kN peak. I: byte-identical to baseline on that seed. Dry 3 I: 24/24 and 11 passes, but close slow 12.70→18.30.
* Dry 1812594824 (8 laps) I: all 24 stop and finish; 14→11 passes, 37.6→241.7 kN peak, 6.15→27.50 close slow. Wet 42 I: all 24 stop and finish but contact 5.50→18.80, peak 38.4→132.5 kN; 7→5 passes; 42.85→62.60 close slow, 1.0→12.4 s winner margin.
* Wet 42 J: 24/24 completed on lap-3/4/5 single stops but passes 7→3, front margin 1.0→10.4 s, contact 5.50→14.40, peak 38.4→273.5 kN, close slow 42.85→61.60, whole body off 10.25→24.10. Stopped further J launches after this failure.

## Why a different engineering gate

Lead presence isn't the only issue. J wet 42 #12 followed #10 continuously: from 82.30→83.70, center separation 12.22→5.38 m, follower 35.45→22.47 m/s vs leader 31.76→16.50. Mean deceleration ~9.27 vs 10.90 m/s², closing **increased** from 3.69 to 5.97 m/s despite target 30.92→15.51 and brake .47→.34. First pair contact at 83.80 (143.7 kN), then #14→#12 at 85.05 (273.5 kN). H dry 8 #23→#21: 173.10→175.50 s closing ~11 m/s as center gap 33.20→5.72 m; impact 175.60 s (281 kN). C wet #11→#8 at 180.25 s (35.1 kN) before #13→#11 at 181.35 s (151.7 kN) in the same braking zone. This is downstream of the launch, not evidence of a still-active launch offset. The starting permutation exposes insufficient subsequent headway, not proof the release causes these same crashes.

Do not tune admission thresholds further. Existing normal prediction (interaction.rs, predictive.rs) already has a six-second horizon with observed decel carried for the first second. Ego travel in min_predicted_gap takes the LOWER of the speed profile and an assumed constant-decel trajectory after delay (a lower profile may demand an unreachable deceleration). Planner applies safe_brake_decel only above v_safe; controller.rs can coast for a gap-only demand and then add a tyre-capped safety feed-forward and pedal dynamics. A low displayed target is not guaranteed deceleration. Traces cannot by themselves distinguish lead model, current brake envelope, contact from another car, gap-coast arbitration and actuator limiting. Do not claim a specific one was causal without logging them.

Next independent test: recreate trajectories from before braking, not 0.1 s before impact. Compare predicted and actual minimum yaw-projected bumper reserve per potential path occupant, measured lead decel and sustained decel hypotheses, ego delay/tyre budget/wake and achievable pedal ramp at 60 Hz. Record binding ID, v_safe, v_gap, gap_coast, raw/limited brake and achieved decel. Use a physically reachable ego speed floor rather than instant profile clipping. Ask for a lift or earlier brake only when depleted reserve is forecast. Test a braking column, a newly crossing car, and clear lateral/receding/ordinary-pass controls on both grip states, retaining unscripted competition and no extra braking on clear lanes. Then retry openings on all paired races with no hidden 60 km/h queue, new serious contact/retirement or pit regressions. No production policy change proposed solely from these data.
