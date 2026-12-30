# Road all-frame audit — 2026-12-30 09:07 JST

Source c1abc822; actual private NullRHI native run 33.816s, completed published 1921 frames × 24 slots; direct existing-record pose loop 2.491s (46,104 total), no mesh skin/geometry scan. Seed 1812594824, existing short 15s + preroll12. Full steering 46,104/46,104, max error 9.642e-05deg.
This audit proves deterministic input/pose availability and runtime joint/hand-target sanity, not continuous physical nonintersection or all-seed performance. Each actual representative fit report remains separate. Unbound is not fallback on a bound human; neither is a pass.

| Family | slots | frames | visible | fallback | unbound | all-slot pose PASS | first failures (slot/frame/reason) |
|---|---:|---:|---:|---:|---:|---|---|
| Supra | 9,10 | 3842 | 3842 | 0 | 0 | yes |  |
| Nissan Z | 7,8 | 3842 | 3812 | 30 | 0 | no | 7/400/elbow_positive, 8/405/elbow_positive |
| Mustang | 5,6 | 3842 | 3842 | 0 | 0 | yes |  |
| M2 | 11,12 | 3842 | 3817 | 25 | 0 | no | 11/413/elbow_positive, 12/387/elbow_positive |
| Cayman | 13,14 | 3842 | 2734 | 1108 | 0 | no | 13/504/elbow_positive, 14/546/elbow_positive |
| R8 | 18 | 1921 | 1921 | 0 | 0 | yes |  |
| GT-R | 16 | 1921 | 1921 | 0 | 0 | yes |  |
| Civic | 3,4 | 3842 | 3842 | 0 | 0 | yes |  |
| GR86 | 1,2 | 3842 | 3504 | 338 | 0 | no | 1/287/elbow_positive, 2/327/elbow_positive |
| ZR1 | 24 | 1921 | 1921 | 0 | 0 | yes |  |
| Camaro | 22 | 1921 | 1638 | 283 | 0 | no | 22/269/elbow_negative |
| DB11 | 15 | 1921 | 1921 | 0 | 0 | yes |  |
| MC20 | 17 | 1921 | 1921 | 0 | 0 | yes |  |
| 296GTB | 20 | 1921 | 1832 | 89 | 0 | no | 20/362/elbow_positive |
| 765LT | 21 | 1921 | 0 | 0 | 1921 | no | 21/0/unbound |
| Revuelto | 23 | 1921 | 0 | 0 | 1921 | no | 23/0/unbound |
| Charger | 19 | 1921 | 1919 | 2 | 0 | no | 19/1483/elbow_positive |

11 slots / 8 families with all active pose frames visible. Total fallback=1875; unbound=3842; visible=40387. All visible-frame finite/ROM/hand target checks 0 failures. Steering always represented the recorded input, including unbound legacy vehicle control art. First failure reason remains a diagnostic, not proof of absence of other failure reasons. Do not activate unfinished families or intermittent switching in product.

Existing Formula 24x400 20s steering audit: 9600 samples, abs >33deg 0, abs >30deg 2; only AX26 two cars have candidate geometry, 22 other slots unsupported. AX26 explicit paddle-preview .2deg steering-compatible 123/800, not a gear-event rate (CSV lacks gear/paddle phase). GT3 final V15 samples: four cars, 14 distinct frames (60 unique car/frame/alpha keys), not all-frame coverage.

Source runtime.log SHA256: 0626940d41e4585fb764776b323885b45ebe92290f35d2960aaeb990bcb70291
Per-slot exact output preserved in target/runtime-road-all-frame-audit/summary.csv. Native source defaults unchanged, no push or desktop.

# Bounded reach follow-up — 09:19 JST

Source bb91edf6 plus bounded 2cm measured shoulder fallback-only candidate, no geometry/limit alteration. Actual complete 46,104 pose samples, 1921frames×24, NullRHI run31.561s/immutable direct audit1.598s, coverage complete. Fallback1875→1320 (−555); unchanged unbound3842; visible40942, full success12 slots /9 families. All visible finite/ROM/grip-target error0; all steering input exact within 0.0001deg. First-failure actual 11/11 restored legal pose, but prior wheel/seat physical geometry failures remain separate.

| Family | slots | prior fallback | new fallback | max rejected elbow | new first reason | all-slot pose pass |
|---|---|---:|---:|---:|---|---|
| Supra | 9,10 | 0 | 0 | 0.000 |  | yes |
| Nissan Z | 7,8 | 30 | 6 | 159.738 | 7@1687:elbow_positive, 8@1792:elbow_positive | no |
| Mustang | 5,6 | 0 | 0 | 0.000 |  | yes |
| M2 | 11,12 | 25 | 17 | 0.000 | 11@425:wrist_positive, 12@399:wrist_positive | no |
| Cayman | 13,14 | 1108 | 972 | 171.920 | 13@505:elbow_positive, 14@547:elbow_positive | no |
| R8 | 18 | 0 | 0 | 0.000 |  | yes |
| GT-R | 16 | 0 | 0 | 0.000 |  | yes |
| Civic | 3,4 | 0 | 0 | 0.000 |  | yes |
| GR86 | 1,2 | 338 | 150 | 171.920 | 1@293:elbow_positive, 2@329:elbow_positive | no |
| ZR1 | 24 | 0 | 0 | 0.000 |  | yes |
| Camaro | 22 | 283 | 121 | 161.493 | 22@273:elbow_negative | no |
| DB11 | 15 | 0 | 0 | 0.000 |  | yes |
| MC20 | 17 | 0 | 0 | 0.000 |  | yes |
| 296GTB | 20 | 89 | 54 | 168.617 | 20@363:elbow_positive | no |
| 765LT | 21 | 0 | 0 | 0.000 | 21@0:unbound | no |
| Revuelto | 23 | 0 | 0 | 0.000 | 23@0:unbound | no |
| Charger | 19 | 2 | 0 | 0.000 |  | yes |

Charger full pose 1921/1921 + prior representative physical body/hard/seat0 including new shift hold first1483 and old945. M2 representative held first413/387/417 exact hard/rim/pedals/cushion0; soft lumbar actual signed normal .059/.094/.060cm ≤0.3cm, posterior mount0, 4cm foam, true support~29.7cm²; but 4+13 remaining wrist fallback. GR86 first normal recovered physically intersects knee/wheel376/370; Z205/206; current Cayman187/244. 296/Camaro recovered first frames whole-wheel/hard0, seat contact allowable signed .011/.064cm; normal reach still incomplete other frames. Deep samples exact in runtime-road-deep-and-wrist-diagnostic, no need guess steering or reach. Distinguish actual gear hold vs ordinary steering; regrasp is not remedy for the off-wheel shifter hand.
Runtime SHA256 f1199bdb07843dfd8ade832062c6689fd572b5be7b5ac3b6146e71668eafe665
No production binding/push/desktop, no performance claim.

## c5360d00 final M2 measured rear/cross-column profile
Native compiled 78.15s; H4/H6 deterministic fixture1488 checks PASS including selected alternate, rapid >90 history and seek. Actual GPU11 changed scenes 40.110s, no fallback; full skin34668 against wheel4482/selector1040/hard all0, selected physical contact signed foam .059258/.058999cm, hard seat rear0. Prior before425/399 solved by rear selection; cross departure1160/1253 wrist64.52/64.53 ->57.000/57.010. GPU audit requires NullRHI (explicit refusal), only unexecuted audit was run separately 31.516s (loop1.470s), 46104 samples, coverage1, visible40959, fallback1303, unbound3842, 14 slots/10 families full recorded pose pass. M2 slots11/12 each1921/1921, fallback0, max wrist57.077/57.076, grip error0. All non-M2 counts unchanged. `runtime-road-m2-chain-audit/summary.csv`, log SHA0EBE7A9A4AB7DF2C355051E3D36C936D9577AD48405BF2A5F0FF2375F696A71D; GPU log SHA AB39393B09B35799B9C393CC4EA79B3AADA2DE70C8AFF0D01C70150DB16E5946; signed foam proof SHA1E92A4C55DEB48AEB0C0C5CB0C136141DAFE08D38D415B6CE3F1BABB27AC127E. No full-frame geometry scan, general far-corner overlapping event remains unvalidated. No product enable.
