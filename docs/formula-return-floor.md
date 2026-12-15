# Formula floor-speed return recurrence (b01354a0)

This is a follow-up to the V18 rolling-queue work, not a start-policy, pit,
road-boundary, or rejoin change. Exact native replay uses the same published
Aoyama track/vehicle assets and desktop presets.

| F8/57631 baseline | Return blocker | Actual pace reference | Ordinary safety target |
|---|---|---|---|
| #10 +70.45 s, s3389 | still moving | #13 trailing by 10.92 m at 51.8 km/h (former opponent #11 is ahead and pulling away) | none |
| #23 +79.15 s, s3389 | still moving | former opponent #24 trailing by 10.92 m at 50.0 km/h | none |
| #24 +152.80 s, s3392 | traffic on checked return | former opponent #20 trailing by 9.70 m at 52.2 km/h | none |

Peer positions above are delayed-driver frames, not spectator HUD distances.
The three high-profile below-70 km/h target exposures lasted 1.70, 1.75,
and 1.45 s respectively. A slower car behind adopts ordinary safety pace
from the capped ego, not the other way around. Exact first-lap events
also fail the original early-field moving-path and all-cars 30 m proof.

A broader moving-path proof removed both first-lap incidents in the
matched prefix but moved worse compression to around s3644–3741:
5.75 s of intermittent #10 clear-ahead inhibition near the outer edge,
up to 10 slowed cars and total high-profile <60 exposure at 120 s
3.4→44.4 vehicle-seconds in the first rejected prototype. An explicit
lead-braking envelope did not remove that recurrence. Do not accept
the apparent first-lap gains as a resolution.

The remaining candidate tests only a settled held path with a traffic-
blocked lateral return. Low pace + ordinary response headway establish
the need. Full aged, consecutive swept proof covers every relevant rear
body and an opening front gap that survives a bounded braking forecast.
An actual overlap, an approaching rear opponent, stale traffic or a
front obstruction still disqualifies the fork. No normal safety target,
overtake permission, or lateral return gate is touched. The moving-path
first-lap cases intentionally remain unchanged.
The same peer/return must keep its consecutive certificate after initial
qualification; otherwise crossing the speed floor would reintroduce
the slowdown. The continuation does *not* bypass any physical proof, and
a changed peer, stale view, unsafe body sweep, or forward compression
revokes it. The moving-path rule is unchanged.

Initial 10 Hz paired results (release candidate only): #24 planned
sub-70 pace time at high solo profile 1.5→0.5 s, versus 1.3 s without
the continuation. At +153.000 V5 target112.820 and actual58.349 km/h,
still held on the same path; +153.600 actual72.388 km/h. At +180 s all
severe rows/peak unchanged (4, 114.49 kN), contact ticks115→114,
no spin, aggregate high-profile true sub-60 car-s6.0→5.7.
Formula /44213 and GT3 /66231 held-out full replays are in progress.
Sim-driver tests: 496 passed, two ignored. No deployment.
## Whole native A/B (V5)

| Preset, seed | Result |
|---|---|
| Formula 8, 57631 | 24/24 finished, 24/24 legal stops (unchanged). Winner 602.82 s, finish 640.02 s, four passes, six severe samples, peak 114.49 kN, no spins, all unchanged. Contact ticks 145→144, impact score 33.50→34.21, paint-centre out 34.02→34.10 vehicle-s, true high-profile <60 km/h 6.0→5.7 vehicle-s. |
| Formula 8, 44213 | Entire common 5 Hz CSV bit-identical to the shipped V18 runtime data (75,027 rows; normalized SHA-256 bda97d1fc204ad3dcbd119c8dcb7bf49af967a22791d4f1649a606ec5797631e). All 24 finished with legal stop. |
| GT3 8, 66231 | Original convoy control. Entire common 5 Hz CSV bit-identical (91,359 rows; normalized SHA-256 949f0b06580d3e42fbefb261361eb6e001f8ca685b85d0ce466fcb6426ca3b35). All 24 finished with legal stop; original V18 fixes, two yaw excursions and legal racing events unchanged. |

Baseline Formula /57631 used the full exact shipped-preset observer;
its +180 results match the separately instrumented b01354a0 readout.
Common held-outs compare every shared telemetry row after 10 to 5 Hz
decimation, LF-normalized before hashing. These outcomes qualify the
specific settled, rear-opponent feedback correction, not all false
abort caps or all first-lap train cases. No claim of perfect safety,
deployed app state or corrected pit strategy is made here.