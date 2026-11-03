# Phase 6A D3 diagnostics (§13b), run-1 code, read-only

Observers are test-side only (env-gated in `pb2_scratch/runner.rs`, `pb2_acceptance.rs`,
`phase6a_calibration.rs`). No production code changed.

## Digests
- D3b full R1 rerun: `0xd78bb17c2fa5818e` = run 1.
- D3c: 10 runs (R1/R2 x 5 configs) identical with and without the observer; lap-1 exits reproduce run 1
  (car 16 @ tick 3999, car 22 @ 4283).
- D3a: no digest; a repeat gives a byte-identical CSV.

## D3a — solo, seed 0x6AF30001, both models on, 100 min (`d3a-*`)
- Fuel runs out at lap 46 (~70 min), so lap 65 is never reached.
- RR lap-mean peaks at 103.8 C, 0 off-track. RR wear 0.57 @ lap 30, 0.91 @ lap 46.
- RR slip energy at lap 30: long/lat ≈ 323/541 kJ per lap.
- §13b rule (> +0.5 C/lap for 5 consecutive laps): fires only during warm-up from 60 C (laps 2–8); from
  lap 6 on, the longest run is 3. **Not met** if warm-up is excluded (Opus to rule).
- Supplement, fuel model off (`d3a-supp-*`): a real RR runaway.
  - RR lap-mean > 110 C from lap 54, 137.7 C @ lap 59.
  - 5-lap RR slope > 0.5 from lap 46.
  - Off-track from lap 54 (~19.6k ticks); RR wear 1.0, rear g 0.615.

## D3b — R1 rerun, 845 car-laps (`d3b-*`)
- First 8 onsets (car @ tick): 14 @ 158674, 15 @ 171482, 18 @ 171535, 22 @ 172473,
  12 @ 172768 (rejoin), 10 @ 176886, 6 @ 177883, 11 @ 179636.
- In the 5 laps before each of the 16 earliest onsets:
  - temperature: RR 99–116 C, RL 90–106, FR 89–101, FL 77–83;
  - wear: RR 0.53–0.91, FL 0.26–0.32.
- Fleet slip energy per lap (laps 3.., long/lat kJ): RR 387/577, RL 379/446, FR 192/397, FL 211/229.
- RR wear at lap 30: race 0.48–0.81 (mean ≈ 0.62) vs solo 0.566.
- Wake fraction (min front/rear `cl_mult` < 0.99): fleet mean 0.03.
  - Several early onsets are in clean air: cars 14, 22, 6, 5, 0 and 12 have wake and Engagement
    fractions of 0.00–0.02.
  - Laps with wake ≥ 0.05 (99 laps): RR long 619 kJ, 105.8 C. Laps with wake < 0.05 (698 laps): 355 kJ,
    103.1 C.
- In the 10 s before each of the first 8 onsets the rear axle saturates:
  - rear slip angle 11–77 deg vs front 1.5–49 deg;
  - rear usage ≥ 0.97 on 60–221 ticks vs 0–107 for the front;
  - max body slip 3.7–77 deg.

## D3c — lap 1 to tick 6000, first wheel > 1 m beyond the limits (`c/`)

| Config | R1 | R2 |
|---|---|---|
| run 1 (both on, 60 C) | 16 @ 3999, 21 @ 4620, 22 @ 4314 | 22 @ 4283 |
| tyre only | none | none (15 touches 0 m @ 3882) |
| fuel only | none | none |
| 90 C start | 23 @ 5930 | none |
| off path | none | none |

- Cars 16 and 22 reach the corner at s ≈ 2005–2010 at 35.6–35.9 m/s, with no car close ahead.
- Throttle goes to 0 with brake 0.2–0.4, and front/rear usage reaches 0.9–0.98.
- Then the rear slip angle exceeds the front (rear 13–21 deg, front 5–10 deg) and body slip hits −12 to
  −20 deg. The car runs wide to > 1 m beyond the limits at ≈ 23 m/s; owner is Reference, no REJOIN.
- The same corner in the other configs: max body slip 6–10 deg.
- So the lap-1 exits need both models on and the 60 C start: heavy fuel plus cold tyres together.
