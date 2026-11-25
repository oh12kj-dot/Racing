# Overtaking v3: what holds the follower, and what decides the pass rate (Opus, 2026-11-26)

User: 原因をきちんと特定してください (the "0.3 s" of the prototype). Measurement only; every experiment is reverted.
Tools: `crates/sim-core/tests/overtaking_follow.rs` (kept), `docs/evidence/overtaking-v3/follow-ablation-experiment.diff`
(temporary switches: gap law off, safety bound off, reaction lag, lead expectation, dirty air), `docs/evidence/overtaking-v3/overtaking_proto.rs`.

## 1. The 0.3 s is not the bottleneck (correction)

`overtaking-v3-prototype.md` and the message after it said that cars arrive too far back. **In 24-car races the gaps are near the real ones.**
4 races of 26 min, attacks on, present code (1 425 car-laps), gap to the car ahead at the line:

| gap [s] | simulator | real (VIR, step 7) |
|---|---|---|
| < 0.1 | 0.0 % | 0.3 % |
| 0.1-0.2 | 0.5 % | 1.4 % |
| 0.2-0.3 | 5.7 % | 3.0 % |
| 0.3-0.4 | 4.0 % | 5.8 % |
| 0.4-0.5 | 4.5 % | 6.4 % |
| total < 0.5 | **14.7 %** | **16.9 %** |
| passed (< 0.5 s) | 2 of 209 = 1.0 % | 8.4 % |

The shortage is only at 0.1-0.2 s (0.5 against 1.4 %). The prototype's 0.44-0.80 s at the braking points came from placed pairs, half of them slower.

## 2. What sets the gap (two cars, 8 seeds, laps 3-5)

| follower faster by | gap at the T2 braking point | limiter |
|---|---|---|
| 0 s (equal) | 1.27 s | its own speed: equal cars never close; 1.12 s without the gap law |
| 0.72 s/lap | 0.87 s, 8 of 24 laps in Pressure | the normal gap law (0.4-0.9 s) before Pressure; 0.25 s with the law off, 0.28-0.40 s with `h` 0.25-0.4 |
| 1.50 s/lap | 0.25 s (Pressure) | see below |

- Removing the safety bound alone leaves 0.23-0.35; both off: the cars run through each other (no equilibrium, ended).
- Dirty air off: no effect. Tow 0.30 (0.15 today): 0.28 s instead of 0.87 s in the 0.72 s case. Anomaly latches: none.
- **The gap opens in the braking zones and closes slowly on the straights:** in Pressure it grows by 0.13 s at T2, 0.07 s at T3 and 0.3 s at the hairpin. T2: the
  reaction lag in the safety bound is about half of it (0.17 to 0.08 without). Hairpin: partly geometry, a body length at 15 m/s is 0.30 s, so a 0.25 s gap cannot stay; what is
  left over is the law's margin (2 m plus 0.15 s).
- The normal law holds a faster car far back until Pressure, which asks for evidence that it is held up. 0.72 s faster cars get stuck in this. Real drivers do not need it.

## 3. What decides the pass rate: the braking difference

Prototype (two cars, emergent gaps, 112 pairs), under 0.5 s at the line (real 8.4 %):

| dive | normal plan | passed | contacts per pass |
|---|---|---|---|
| `1 + 0.05 r` (today) | today's | 0.55 % (races) | - |
| to the limit, scaled by risk (run 3b) | today's | 2.5 % | 0 |
| **to the limit, everyone** | today's | **16 of 169 = 9.5 %** (0.3-0.4 s: 11.4 %, real 8.7; 0.4-0.5 s: 4.3 %, real 4.9; 0.5-1.0 s: 1.4 %, real 1.8) | 1 of 17 = 0.06 (limit 0.09) |
| to the limit, everyone | 97 % of the limit | **0 of 184** | - |

Corner mistakes on change little once the dive is deep (16 and 17 passes). So **the pass rate is set by how far the lead's normal braking is from the limit the attacker uses**.

- With everyone's dive at the limit the share fits the real ones in every bucket with samples; 0.2-0.3 s has 12 laps and 0 passes (not judged); 0.1-0.2 s 2 laps.
- **But it rests on defects.** 15 of 17 passes are at the hairpin, where the inside is 0.26 s faster than the line at the normal braking (P2, P3) and 0.4-0.9 s at 1.05. The passer gains 0.29 s there; a real one
  loses 0.08 s. When the normal plan is put at 97 % of the limit no pass happens. The truth is between, and the number that decides is the
  **real braking margin of a race driver**, which is not known here.
- The lead's lap loss is +0.43 s (real 0.78). Lead off-track ticks rose to 1 568 (0-98 in the other runs), not looked at: concession moves the lead outside, near the edge.

## 4. What follows

1. The dive is to the limit, all drivers; risk decides *whether* to go, not how deep (design 4.3 changes).
2. The normal braking margin becomes a calibrated quantity of Part S (S5): the anchor is the passer's net loss over the sector (real +0.08 s), the passed car's (0.78 s) and the
   pass share by gap, not a chosen number. P2, P3 first, because they inflate the hairpin.
3. A follower who is faster must not wait for Pressure to close (normal law before Pressure: 0.4-0.9 s). Design item of Part G or S, with the contact row.
4. 0.1-0.2 s gaps: the braking-zone growth (reaction lag in the safety bound, 2 m plus `h`): the remaining shortage against the real 1.4 %.
