# Road control and low-cabin fit evidence — 2026-12-30

## Charger: clutch visible operation (static handoff)

Current RFIT 9/10/11 pedal arrays are byte-identical to the earlier exact pedal-face calibration (384 triangles each). Native report `runtime-road-db11-civic-gtr-charger/cockpit.txt.charger-hold` frame 945, cue 1, shows clutch boot 12 crossing pairs. The component transform reconstructed from actual pose bones reproduces 12 pairs, with neutral/turn 0. AABB foot targets were accurately identified as the cause of the contact mismatch. The prior nominal FloorTopCm was also approximately 3cm above actually measured carpet support; a nominal-floor-only fix is insufficient.

Use Charger V2-only side0 fixed 10° toe-up pitch (BootQ=rotation about vehicle +Y by −10°), fixed existing hip and +20° knee plane. From current causal gear-event derived estimated clutch cue `c` (not a physical clutch input), let `S(t)=clamp(t,0,1)^2*(3-2*clamp(t,0,1))`, `A=S(c/.2)`, `P=S((c-.2)/.8)`. Set the visual clutch pedal's source pivot travel to P (existing −12° maximum); ankle in cm is `park+(neutral-park)*A+(full-neutral)*P`. This waits to rotate the pedal until the foot is near the actual neutral face, and reverses naturally on decline of cue.

| Point | X | Y | Z |
|---|---:|---:|---:|
| released park | 35.941 | -46 | 32.2118500924 |
| neutral contact | 38.8895245044 | -46 | 32.4025442929 |
| full contact | 41.9656476643 | -46 | 32.6014908662 |

41 distinct cue samples: true rotating pad and complete boot 0 active/adjacent pairs, max engaged face gap 0.099571cm, true floor heel min/max 0.100cm (2 near heel vertices at each sample), released face gap 2.991cm. Actual native neutral/hold/turn reconstructed R leg, hip fixed and adult bone lengths exact: hard, seat, complete wheel, other leg, clutch and other pedals all 0, plus fixed signed ±30 steering samples 0. Hold 12→0. Real runtime rendering and temporal motion verification still pending. No source runtime edits by this diagnostic; no physics, input semantics or other vehicle changes.

Proof: `target/driver-redesign-20261229/charger-clutch-true-floor-contact-travel-proof.json`, `charger-clutch-true-floor-candidates.json`; scripts `road_charger_clutch_contact.py`, `road_charger_clutch_true_floor.py`. The earlier contact-only nominal floor report was physically inadequate (heel floated ~3cm).

## Revuelto: explicit competing constraints, do not activate

Actual current RFIT with H=(-9,-37,38.35)cm, recline 25°, modest candidate wheel −4X/+3Z (OEM adjustment range not metrologically established). Original park shin contacts tiny door-card triangles near X25–27,Y−66.60,Z59.31–59.57, eliminated by natural knee pole +10→+7.5° at exactly same ankle [43,-56,30.419998], pitch0; brake neutral lower wheel 39 pairs eliminated by −25→−27.5°. Full brake remains −25; gas −20. All four signed −30 pressure endpoints then exterior/trim/whole wheel/pedals/interleg/right-side self 0. Exact R/L wheel contact six groups pass. But actual nonadjacent L glove/forearm vs left thigh contacts brake 65/9, gas175/167, including pelvis-mixture upper thigh. This is a genuine fit conflict, not a pedal-contact threshold issue.

Higher-grip station 10–30°: L +10 nominal elbow142.75° but source bounded load case151.45°; +20/+30 nominal151.72/165.51°, over150. R −10 nominal151.25°/load164.69°, larger worse. Minimal L +5° contact-directed little/middle adjustment exact six contacts and wheel/self0, worst elbow146.655°, but actual first signed gas neutral arm/thigh175→123 remains nonzero. R original static signed passes, synthetic load-corner150.0079 slightly exceeds source bound. No gate relaxation, no larger wheel movement, no source/asset adoption, no repeat of broad fit scans.

Next method needs independently accurate real cabin packaging: genuine manufacturer cockpit/seat/footwell reference and ideally measured seat/column adjustment envelope (the OEM Revuelto emergency response guide p30 establishes adjustability, not dimensions), locate actual wheel axis relative to cushion H, pedal planes and roof/roll cage. Separate inaccurate authored interior liner from real fixed exterior/structural surfaces. Solve with fixed adult segment lengths and genuine fit range; investigate operator hand contact/regrasp only if a new physically grounded placement can preserve exact contact and reasonable joint limits. Reuse all existing exact skin and negative proof; no further blind knee or clock sweeps, no distorting dimensions to fit. Keep legacy fail-closed until exact static and actual runtime evidence.

Proof: `revuelto-local-park-brake-fit.json`, `revuelto-combined-local-wholebody-proof.json`, `revuelto-combined-self-contact-classification.json`, `runtime-road-v2-fit-export-null/exact-revuelto-higher-clock-reach-v17.json`, `exact-revuelto-minimal-higher-left-screen.json`, `revuelto-combined-higher-left-wholebody-proof.json` within target directory. Relevant diagnostic commits 34784e6e and f7d38bc9.