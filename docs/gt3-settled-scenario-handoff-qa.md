# Dry GT3 near-settled route handoff release evidence

Source 38e7d4db atop 5752a414. The opt-in qualification implementation was b16d6134 atop e428f935 (same crates and Cargo.lock tree). The release source changes only sim-driver; no launch, engine, surface, traffic brake, gear, or race configuration change. Existing clear_road_release is set only for dry expanded GT3 native 5-/8-lap incident-enabled presets; the existing experimental green-preparation disable remains respected. No new environment flag.

**Reproduction.** G5/40493 in the original rejected launch trial, native #21 has a Scenario return lasting 149.66m for about 0.17m residual after SideClearance. Continuing that almost-ended move occupied the only planner authority, so normal proposed setup did not run. Freezing actual route offset and all sensed traffic for a diagnostic showed five previously masked setup snapshots; four also passed with data eight 60Hz ticks older. The next snapshot correctly refused for #23 present in its predicted swept corridor. This is not a permit to move a car already returning, carrying large lateral momentum, outside paint, or following unsafe traffic. The actual implemented path uses continuous q/q'/q'' and all normal geometry/traffic gates, plus raw body/paint and final authority checks. Missing or competing authority preserves the old path. Side-room pair augmentation is local to the same arbitration, never a persistent relationship. Monotone BlueFlag settling is unchanged.

**Matched full data for the handoff-only variant** (>=50 kN counts duplicated per car, not independent crash episodes):

| Dry mode / seed | Finish / legal stops | Hard car-ticks | Peak kN | Contact ticks | <60 on >110, car-s | Passes | Last finish, s |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| G5/40493 | 24→24 / n/a | 2→2 | 78.70→78.70 | 331→261 | 4.0→3.9 | 13→13 | 461.03→460.95 |
| G5/42 | 24→24 / n/a | 12→12 | 157.56→157.56 | 504→504 | 82.6→82.6 | 12→12 | 467.70→467.70 |
| G8/66231 | 24→24 / 24→24 | 2→2 | 61.92→61.92 | 360→265 | 3.9→1.4 | 14→14 | 768.75→768.75 |
| G8/44213 | 24→24 / 24→24 | 4→2 | 85.29→61.35 | 309→193 | 1.1→1.5 | 14→10 | 777.45→779.58 |

G5/42 is exact physical parity over 54,172 samples (only 50 exploratory setup-report strings differed in opt-in; clean source suppresses them). Its stock spin/short stalls are unchanged, not hidden by the candidate. G8/44213 shows a real tradeoff: fewer passes and marginally greater <60 exposure in this run, but no new spin/stops and no <70/<80 connected train at +45–135 either arm. G5/40493 <70/80 train unchanged (0.2/1.4s); recognized independent capability is avoiding unnecessary route blockage, not a blanket claim to eliminate slow trains. Dry queue/rollover or launch changes are not included. Wet GT3, Formula and ROAD no-activation controls are exact opening byte matches. 517 sim-driver tests passed, two intentionally ignored.
