# GT3 first-gear slip feedback: completed native gate, not adopted

Exact production source aa45073a (before the separate 2ae200e7 held-path cure) was compared with 78c80543 behind the opt-in RACING_GT3_FIRST_GEAR_SLIP_FEEDBACK gate. Mode, seed, assets, grid, race length and driver logic were fixed. No modifications to the production app, package, shortcut or master were made. This is a causal record, not a runtime change recommendation.

The coast and rejoin diagnostics were not mixed with the change. The hypothesis was specific: after stock clutch lock, native physical driven-wheel slip rises beyond the existing tire-force peak while the actually delivered torque continues; a bounded reduction can restore grip without increasing throttle, friction or launch RPM. This is distinct from also-observed conservative open-clutch torque, which this trial does not fix. Fixed-command torque boosts aggravated slip and failed to prove a solution. Four dry poles gained 0.220–0.241s to 100 but field medians gained only 0.000–0.066s; 0–20/50 medians were effectively identical. No comparable wet gain. The release unit test confirms positive-throttle-only, brake preservation and permanent disengagement on first upshift. Formula and ROAD native paired opening CSVs were exact byte matches across 24,480 rows each.

## Full matched native outcomes

| Preset/seed | Finishers | Valid pit stops | Passes | <60 km/h on >110 km/h profile, car-s | >=50 kN car-ticks | Peak kN | Heading excursions | Last finish (s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Dry G5/42 | 24→24 | n/a | 8→9 | 89.1→15.4 | 12→4 | 157.56→91.35 | 1→0 | 469.15→465.97 |
| Dry G8/44213 | 24→24 | 24→24 | 14→9 | 1.1→7.2 | 4→2 | 85.29→64.50 | 0→0 | 777.45→783.60 |
| Dry G8/66231 | 24→23 | 24→23 | 14→10 | 3.9→204.3 | 2→0 | 61.92→48.34 | 0→2 | 768.75→778.08 |
| Dry G5/40493 | 24→24 | n/a | 9→13 | 23.5→16.5 | 8→20 | 180.23→172.22 | 0→0 | 471.57→460.07 |
| Wet W5/88579 | 24→24 | n/a | 3→2 | 54.4→44.3 | 26→24 | 198.63→198.63 | 5→7 | 522.07→524.28 |

Owing to a DNF, G8/66231 last finish is for the last classified finisher; this is not an aggregate pace improvement. The <60 metric counts single cars too and cannot establish a slow train by itself. Under-70 connected train at +45–135s: G5/42 16.8→3.4s (longest 9.2→3.0); G8/44213 zero both; G5/40493 3.2→2.8s (longest 2.6 both). Wet first four accumulated excursion counts are the same events for #15 and #17; the baseline late #4 excursion is also exact, then the trial adds #18 at +494.92s and another #4 excursion at +501.65s. The logged wet stopping incident for #4 at +485.10 is the same in both variants, but stationary car-s rise 6.6→10.2.

## Material adverse causal witnesses

**Dry G8/66231 #13:** No direct traction-feedback cut on this driver. Redistribution allows the same bend to be approached at ~145 vs ~112 km/h at s≈1476 (clear vs following). Braking starts but heading is lost without an impact at onset, then #13 overturns (separately instrumented chassis up.y≈−0.999): the wheel support never distinguished an inverted kart-like contact from actual tires on the ground. This causes the unrealistic ~150–290s wrong-way crawl outside the wall followed by a DNF, not a multi-car slow-track queue. Independent FFI race preset gives the same loss of a legal visit and DNF. Fixing inverted ground support must not be confused with preventing intentional/natural driving mistakes, nor taken as proof that the first-gear trial is safe.

**Dry G5/40493:** At 60Hz the trial's 20 hard car-ticks are 10 physical ticks. 12 car-ticks belong to one +83.833–84.483s compression sequence involving #21, #22, #23, followed by three isolated incidents: #19/#20 at +175.267 (53.06kN, return geometry), #17/#18 at +213.967–213.983 (132.98kN, explicit CornerMistake), and #2/#4 at +245.217 (69.29kN, path still in motion). Baseline has one paired hard tick by +300, #22/#24 at +102.717, 78.70kN; its later maximum is another incident. This is not equivalent to six newly independent system faults, but the +84 chain is a real local safety regression for this trial. At +84.0 the candidate #22 has 65.25km/h and an actual in-line #23 at 39.03km/h, ds=7.02m (bumper gap ≈2.4m), dt=0.34m. Its selected brake bound instead references #20 (BrakingAvoidanceGap target42.90 with physical safe45.90 and pedal≈.407); striking #23 occurs shortly thereafter (172.22kN peak). This witness warrants reviewing forecast and authority independently, not changing launch torque or dismissing it as inverted recovery.

Do not enable the active trial for dry or wet. Preserve instrumentation and known regression fixtures. New source should be gated tree-to-tree after any independent rollover support fix; re-check actual corner stability and short-headway braking before reconsidering this launch change. Do not make the launch trial a dependency of the recovery fix.
