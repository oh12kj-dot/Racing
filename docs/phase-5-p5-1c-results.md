# Phase 5 P5-1c results (Setup close-up through the preceding corner)

2026-10-25. Fixture `phase5_p5_1c` (spec 4cc6494, behaviour 8ea33ef). It ran once;
the digest is `0x4b797dce4511cf3f`. Evidence: `target/phase5-p5-1c/fixture.log`.
The implementing agent hit a usage limit before writing this document, so the
root session (Opus) recorded the results from the preserved evidence. Nothing
was rerun or tuned.

**Verdict: FAIL (P2 and P3).** P1 (≥1 Setup entry), P4 (`cd_mult` < 1 in Setup)
and P5 (no contact) passed.

- **Setup phases:** 7 phases and 445 Setup ticks. **All 445 ticks were on a
  straight and none in a corner.**
- **Phase length:** each phase lasted 7–98 ticks and ended through "gain ≤ 0"
  (5 exits) as the remaining straight was consumed.
- **Gap during Setup:** the gap grew in every phase. Examples: 33.8 → 37.5 m,
  28.3 → 30.7 m, and 32.7 → 37.2 m against a normal target of 24–31 m.
- **Minimum:** the minimum Setup gap was 20.46 m. That is above the normal
  target of 19.44 m and far above `g_setup` (12.7 m).
- **Closing estimate:** the held-up estimate was 3.8–7.7 m/s at Setup entry,
  while the realised gap still grew.
- **Wake:** `cd_mult` in Setup had a mean of 0.988 and a minimum of 0.959.

Race-level results (TASK-4-9 configurations, report only, from a scratch runner
copy that was deleted afterwards):

| | R1 | R2 |
|---|---|---|
| Setup entries (cars) | 49 (13) | 53 (15) |
| Min centre gap in Setup | 22.12 m | 22.59 m |
| Rear-end outside excluded windows | 0 | 0 |
| Criterion 3, centre-gap definition | 0 | 0 |
| Digest | `0x246bad47daf47732` | `0x716e135e6f65bd79` |

**Cause, from the evidence.** Setup is entered only while on a straight, and
it ends there when the gain on the *remaining* straight falls to ≤ 0. So the
contracted close-up "through the preceding corner" never reaches a corner. On
the straight itself the lead accelerates away (corner-exit effect). Opus
disposition: see Amendment 3 in `phase-5-engagement.md`.
