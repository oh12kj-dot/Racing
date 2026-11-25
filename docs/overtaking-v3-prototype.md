# Overtaking v3: two-car feasibility prototype (Opus, 2026-11-25)

User decision 2026-11-25: prototype first. Throwaway; test harness only (`crates/sim-core/tests/overtaking_proto.rs`), no
production code. Design: `overtaking-v3-design.md` section 4. Base: both experiment diffs (tyre, line `LINE_OPT=40,9,0`) and the
flat-out switch, applied for the runs and reverted afterwards.

## What it is (frozen before the first run)

- Two cars, one lap of Aoyama. The abilities of both are drawn per seed from the demo ranges (pace included: the start order is random).
  Corner mistakes off, production attack commits off. The gap at the line is 0.15, 0.25, 0.35, 0.45 s; 96 pairs per gap.
- The lead is a production driver (it sees the follower: side clearance, room) plus the concession of design 4.4. The
  follower is a production driver that follows, and becomes the scripted attacker (blind: no safety layer) from Position to the end.
- The decisions use a copy of the production perception: state delayed by the driver's reaction time, the same low-passed noise.
- The prediction uses traces each driver has from alone laps (normal line; 3 m inside, normal braking; 3 m inside, braking
  `skill (1 + 0.05 r)`, i.e. production's late-braking factor). `KNOW=1` (main): the traces of the other car are known (a driver who has followed
  it for laps). `KNOW=0` (reported): the other car is assumed to drive like oneself.
- Thresholds as in the design: Position `M_hat(Dive) >= 0` and the retreat possible, 2.5-3.5 s before the own braking point; Go
  `M_hat(Dive) >= (1 - r) sigma`; the defender concedes at `M_hat >= -(1 - r) sigma`. `sigma` comes from row 1.
  Zones: T2, T3, hairpin.

## Rows

1. Prediction (no decisions: every attacker dives, the lead is blind): `|median(M_hat - M)| <= 0.3 m` at Position, braking point and turn-in.
   `sigma` (standard deviation at the braking point) is recorded and used in rows 2 and 3.
2. Share of laps that end with the follower ahead, by gap: real 36 / 17 / 8.7 / 4.9 %. Falls with the gap, and the 95 % (Wilson) interval of each share
   overlaps real times 0.67-1.65 (the spread of the real per-race pass rates, 2.10-5.15 around 3.12).
3. Contacts (any body overlap in a fight) per pass at most 0.09 (real at-fault contacts per pass). Stricter than at-fault: every contact counts.
4. Reported: time lost by both, excursions, how the attempts end.

**Go** = rows 1-3. Otherwise the cause is taken apart and the design goes back to review before Part S. Limits: best-case self knowledge, no
safety layer for the attacker (worse than production), P2 not fixed (the lead runs wide and leaves room: better than production).

## Run 1 (2026-11-25): FAIL

- Row 1: pooled median error -0.23 / +0.01 / +0.08 m at Position / braking point / turn-in: pass. By zone the Position is off (+0.63 T2, -0.69 T3, -0.25 hairpin).
  `sigma` 0.81 m at the braking point (0.42-1.28 by zone). **The prediction is good enough**; that was the main worry.
- Row 2 FAIL: 0 / 3.1 / 2.1 / 2.1 % (real 36 / 17 / 8.7 / 4.9), does not fall. Row 3 FAIL: 1.57 contacts per pass (11 in 7 passes; all in the hairpin, nose to tail at the give-up).
- Cause: 14 attempts in 384 laps. The gap at the braking point is at least 0.2 s in all but 1 % of cases, and the production dive (`1 + 0.05 r`) gains nothing: owned corners 24 of 1 066 (14 of them already ahead).
- Split-up (56 pairs, exploration): corner mistakes on 4 passes of 224, tow 0.30 instead of 0.15 5, **dive depth 1.10 of the deliverable 19**, all three 23.
  So depth is the lever; mistakes and tow are not.
- Limit (one car, inside line, `limit` test): T2 and T3 stand 1.15 (0.27 and 0.18 s to the apex, no loss 300 m later), the hairpin 1.00-1.05 (gains 0.2-0.9 s,
  1.10 misses the corner by 16-29 m). So **the normal braking plan leaves 5-15 % of the car unused**, a further foundation defect (P4).

## Run 2 (frozen before it runs)

The same rows and pairs. Changed: the Dive factor is `skill + r (limit - skill)`, limit 1.15 / 1.15 / 1.03 by zone (the largest of the `limit` test that
keeps the corner); the Go decision is taken one reaction before the onset, so that the dive is not started in an ongoing brake. `sigma` from its own row 1.

## Run 2: FAIL (2 of 3 rows)

- Row 1 (48 pairs): -0.24 / +0.06 / +0.21 m pass; `sigma` 0.53 m.
- Row 2: 6.2 / 3.1 / 4.2 / 4.2 %: the 0.35 and 0.45 s buckets overlap the real band, the 0.15 and 0.25 ones do not. Row 3: 0.82 (14 contacts, 17 passes).
- The passes look real: the passed car loses 0.69 s (real 0.78), the passer -0.15 (real +0.08). 17 passes against 7 in run 1.

## Design review after two failures (Opus, 2026-11-25)

Looked at tick by tick (seeds 90 and 83, hairpin). The plan holds; three errors in the harness do not:

1. **The gap is not held.** A car placed 0.15-0.45 s behind is let back to 0.31-0.44 s within 12 s by the follow law. In the races the close gaps come from
   Pressure, which needs 5 s of dwell. A placed gap does not measure what the real numbers are bucketed by. Now: laps in a row; the bucket is the gap at the line that arose.
2. **Where the lines meet is a station, not a path.** The lead is ahead on the curve and cuts in earlier than the attacker's station, so the bodies meet
   before `M >= 0` at `s_x`. Now: the first moment the predicted *paths* are within body + 0.3 m. The concession's displacement too.
3. The concession was decided once and released at once while the attacker was still arriving. Now: decided until the lines meet, released when
   the attacker is predicted well behind. The give-up needs a possible retreat.

## Run 3 (frozen before it runs)

Rows as before; 192 pairs, up to 6 laps each, ended at a pass or a gap over 1.5 s. Buckets 0.1 s at the line (0.1-0.5, the real shares). Laps with fewer than 20 samples are reported
but not judged. Go = rows 1-3.

Run 3 is void: row 1 compared the predicted M at the *path conflict* with the realised M at a *station*, so `sigma` came out as 4.8 m and distorted every threshold.
Row 1 now compares M at the apex on both sides; the rest of run 3 is repeated unchanged (run 3b).

## Run 3b (2026-11-25): rows 1 and 3 pass, row 2 FAILS

- Row 1: -0.26 / -0.07 / -0.03 m at Position / braking point / turn-in, `sigma` 0.67 m: pass (T3 Position -0.63 alone is off).
- Row 2, laps by gap at the line (77 % of the laps under 0.5 s are in 0.3-0.4, see limits):

  | gap [s] | laps | passed | real | band |
  |---|---|---|---|---|
  | 0.1-0.2 | 2 | 0 | 36 % | not judged |
  | 0.2-0.3 | 29 | 0 % (0-11.7) | 17 % | 11.4-28: overlaps by 0.3 |
  | 0.3-0.4 | 241 | 2.9 % (1.4-5.9) | 8.7 % | 5.8-14.4: overlaps by 0.1 |
  | 0.4-0.5 | 43 | 2.3 % (0.4-12.1) | 4.9 % | 3.3-8.1 |

  It does not fall with the gap (0, 2.9, 2.3): **FAIL**. Under 0.5 s 8 of 315 laps = 2.5 %, real 8.4 %, today's code 0.55 %. Every pass but one is in the hairpin.
- Row 3: 0 contacts in 10 passes (limit 0.09): pass. The 95 % upper bound with 10 passes is about 0.28, so it is not proof.
- The passed car loses +0.45 s (real 0.78), the passer -0.12 (real +0.08).

## Split-up of the missing share (exploration, not judged, 112 pairs)

| change | passes, contact laps | under 0.5 s |
|---|---|---|
| follow law target 0.15 s | 8, 4 | 6 of 207 = 2.9 % |
| + tow 0.28 | 9, 1 | 7 of 216 = 3.2 % |
| + corner mistakes | 14, 2 | 11 of 217 = 5.1 % |

- The follow-law target alone does not bring the cars closer; what holds them at about 0.3 s is **not found**. Tow is worth a little (the simulator has +1.4-2.0 km/h, real GT3 +2.7: step 7).
  Published two-car drag figures are for open-wheel cars (13 % at eight car lengths, 28 % at half a length; up to 23 %), none for GT, so nothing is changed on them.
- Corner mistakes bring passes, as the real data says (a lead losing 0.5 s or more).

## Limits

The placed first lap (0.30 s) is most of the 0.3-0.4 bucket; gaps of 0.1-0.2 s hardly occur. Two cars, best-case self knowledge, no safety layer, throwaway foundation
(P2 not fixed, braking margin not fixed). Harness: `docs/evidence/overtaking-v3/overtaking_proto.rs`, run against both experiment diffs; a temporary edit for the follow target was reverted.

## Verdict (Opus)

**Not a Go by the registered rows** (row 2). What is settled: the prediction is accurate enough to decide on; deciding on it gives contact-free, realistic-looking passes. What
is not: the rate (about a third, 60 % with mistakes and tow), in the hairpin only, and what keeps followers at 0.3 s.
Design changes that follow (into the design): dive depth up to the car's limit, not `1 + 0.05 r`; ownership judged on the predicted paths, not a station; the concession
re-decided until the lines meet; a braking margin defect P4 (5-15 % of the car unused in the normal plan) added to Part S; a new diagnosis of the 0.3 s floor before G.
