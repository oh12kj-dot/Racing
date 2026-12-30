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
