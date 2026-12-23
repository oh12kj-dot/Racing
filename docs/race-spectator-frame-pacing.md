# Race Spectator: playback frame-pacing evidence

The UE actors tagged SimCar only render recorded Rust simulation poses. The Shipping build now prebinds existing car parts and wheel pivots once. Eligible movable static-mesh roots update render transforms without recreating a physics/overlap path on every frame. Unrecognized actors keep the old path. Timestamp interpolation, wheel pivots, per-car cockpit animation, camera selection, race classification and input physics are unchanged.

## Controlled 1080p comparison

Windows, 24 GT3 cars, fixed seed 1812594824, same packaged binary and assets. Both launches used the audio mixer/device path silently, separate UserDirs, a warmed preroll, and the automatic director. Timed on the common race interval 10.01–26.01 s. Lower is better (milliseconds):

| Measured workload | Legacy p50 | Optimized p50 | Legacy p95 | Optimized p95 |
| --- | ---: | ---: | ---: | ---: |
| Whole frame | 18.63 | 7.53 | 22.63 | 8.65 |
| Game thread | 15.73 | 3.71 | 19.24 | 4.94 |
| Car transforms and cockpit pose application | 10.87 | 1.45 | 13.32 | 2.00 |
| GPU execution | 6.90 | 7.12 | 7.91 | 8.14 |

The same two director edits occurred at approximately 14 s and 19 s. No replay starvation or non-finite samples. The longest frame over this comparison was 25.90 → 10.75 ms. This is an offscreen rendering comparison, not a measurement of Windows exclusive fullscreen or a physical monitor’s compositor/refresh. Earlier, less-controlled 1080p runs saw infrequent external or downstream stalls in addition to the high transform cost; this change does not prove that all ever-observed hitches disappeared.

## Repeat measurements

Use `-SimAppTimingReport=<writable path>` on a scripted run. Its per-frame CSV contains wall, game, render and GPU timings, simulation frame/available horizon, camera cuts, and the current tick’s scan/parts/director/effects/audio/HUD phase times. The wall time and engine counters belong to the preceding scheduling interval; compare against the preceding row’s phase costs. Use `perfreset` immediately after warmup to discard startup samples. `-SimAppLegacyPartTransforms` was an A/B switch only (audit note 2026-12-21: it was removed on 2026-12-13 in `a6bfe87e`, "Retire UE legacy switches and director v0 selection"; the current code has no such switch). Without an explicit report or scripted launch, no per-frame profiling arrays are populated.
