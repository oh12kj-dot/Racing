# Phase 6A fixtures — run 1 (2026-11-03, preregistered a6fb093, Opus pre-run ruling c00851e)

Run once, unmodified. **FAIL → stop-rule failure 1 (one Opus amendment).** Nothing was tuned.
Evidence: `docs/evidence/phase-6a/run1/` (solo log, race summary), `docs/evidence/phase-6a/fixtures/`
(per-fixture verdicts and JSON); the full race log is kept under `target/phase6a-run1/`.

| Fixture | Verdict | Detail |
|---|---|---|
| F1 tyre only | PASS | slope 0.0544 s/lap in [0.04, 0.12] |
| F2 fuel only | **FAIL** | consumption 1.514 kg/lap PASS; slope −0.0025 s/lap, band [−0.06, −0.012] |
| F3/F5/F6 both on | PASS | slope 0.0272; axles 85.2 / 96.6 C, spread 11.3, lap-max 104.5; 0 off-track; fuel 11.0 kg left; repeatable |
| F4 cold start | **FAIL** (narrow) | both axle means ≥ 75 C first at tick 16889 (2.994 laps driven); deadline tick 16811 (end of lap 3): 78 ticks late |
| F7 other specs | **FAIL** | slopes PASS (b 0.035, c 0.030, d 0.022); wear: b max 0.830 > 0.80 (FAIL), c 0.733, d 0.711 PASS |
| A6 grip perception | **FAIL (INVALID)** | perception on: 30/30 pass, 0 hard, 0 near; discriminating check with `g_plan` forced to 1: 0 of 30 not a pass → A6 does not test perception |
| Race R1 (6A on) | **FAIL** | crit. 1 FAIL (wheel points > 1 m beyond limits: 1,073,045; worst 79.4 m), crit. 2/3 PASS, crit. 4 FAIL, crit. 5 FAIL (14,095 wheel-ticks above 150 C, max 156.3 C) |
| Race R2 (6A on) | **FAIL** | crit. 1 FAIL (799,749; worst 70.5 m), crit. 4 FAIL (274 flags), crit. 5 PASS (max 140.2 C) |
| Race mixed (6A on) | **FAIL** | crit. 1 FAIL (314,368; worst 63.7 m), crit. 4 FAIL (6,892 flags), crit. 5 PASS (max 147.7 C) |

Race observations (information):
- Off-track car-ticks are almost all with REJOIN active ("Scenario+rejoin", "Reference+rejoin"): cars leave the
  track and rejoin repeatedly. With consumables off the same races were clean (criteria 1–4 PASS, 1c01bd5).
- Per-car lap-time slope over laps 3.. in R2: mean 0.341 s/lap (max 1.198); solo F3 is 0.027 s/lap. Tyres in
  traffic degrade/overheat far faster than in solo running; wheel temperatures reach 140–156 C in races
  versus a 104.5 C lap-max solo.
- Classification rank changes between 10 s samples: R2 174, mixed 92, R1 195 (most are off-track incidents,
  not overtakes).
