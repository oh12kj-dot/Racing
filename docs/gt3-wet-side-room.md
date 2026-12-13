# GT3 wet side-by-side: smooth the exit before deciding pace

Companion to [clear-road release](gt3-clear-road-release.md). Use the same diagnostic scripts and conditions, but with the rain preset, 8 laps and matching wet profiles. The comparison here is **against the dry-only release**, whose rain output was byte-identical to R. All car numbers are one-based. Times are green-relative; add 2 s for the standalone clock.

## Reproduction and decision

Rain 42, 103–113 s. A failed overtake has left #10 on the outside, #12 on the inside and #17 behind. #10 is already near the shoulder. The outer driver holds an offset roughly 3.05 m outside its reference. As #12 draws alongside, a keep-out request says "more room, farther out." At that instant the shoulder is already closer than this request. Converting the pointwise limit back to a long-lived planner offset steers the outer car **inward**, toward #12. The projected path goes from +3.05 to +1.10 m, then back toward +3.05 m, over two successive transitions of about 95 m. On the inside the braking safety check sees this squeeze coming. #12 slows; the outer driver yields to #12's falling pace. A real side overlap makes the dry, fully-separated-follower correction alone insufficient here.

1. Do not turn an outward side-clearance request into a persistent inward path when the limit reverses its direction. Preserve the prior requested offset; the planner's body-aware limits **still apply at each actual aim station**. This does not allow moving farther out on the road.
2. When holding the inside on an opening straight with an outside neighbour near the shoulder, anticipate a half-second of inward motion (bounded by 1 m) and leave enough space for it to come back. Check the inside ahead and behind including age and closing rate; require the route to fit over the next 36 m. The result is an additional side-room constraint, never a waiver. Existing avoidance, yellow, blue flag, rejoin and pit paths take priority.
3. This path operates on the delayed driver observation, not on future truth. It neither lifts a speed cap directly nor rewards a grid slot, driver, course station or seed. Stock drivers and dry grip are unaffected. Unit tests mirror both directions, and include occupied inside, closing rear, receding rear, ordinary pace and a non-reversing clamp.

## Paired experiments

Rain 42 through 145.05 s, same initial state, same conditions. Close/slow outside the hairpin and contact are car-seconds. The force sum in the last column is from 100 to 145 s at 20 Hz, per car; it is not an integrated physics impulse.

|Candidate|Close/slow|Contact|Car centre out|Sampled kN·s|
|---|---:|---:|---:|---:|
|Current (R on rain)|83.35|3.00|12.30|11.8|
|Late extra lateral space only|54.45|3.20|12.30|21.6|
|Early space that fades when the other car starts to return|91.80|2.60|12.10|11.0|
|Projected room only|20.75|4.30|12.80|12.4|
|Retain offset only|22.10|2.70|15.05|9.1|
|Both (Q11)|20.75|2.20|12.05|5.7|

At 110.35 s, #10 goes from 53.5 to 134.2 km/h; #12 has overtaken, 42.6 m ahead. There is still light contact near 104 s. It would not be accurate to say every interaction is fixed. The projected-space-only arm had a new #10/#14 rub at 120.9–122.5 s that the combined arm avoided. The following rows use full races, not just this local segment.

## Whole wet races and holdout

Q11, the **combined** rule, versus the current dry-only deployment (R on wet). Identical track, cars, tyres, grid, pit rules and seeds within each pair. The validation seed 11 was not used to design either rule. “Slow” is the broad close-following screen **outside the 3300–3399 m hairpin**; “Out” counts the whole projected body outside the road. The contact columns are 20 Hz per-car samples, not unique crashes or integrated physical impulses. All six runs finish 24/24, one stop each in laps 3–5.

|Rain seed|Clock s|Scored passes|Slow car-s|Contact car-s|Peak kN|Sampled kN·s|Out car-s|
|---|---:|---:|---:|---:|---:|---:|---:|
|42|852.40 → 845.90|7 → 7|93.10 → 42.85|11.70 → 5.50|177.1 → 38.4|72.39 → 41.07|10.00 → 10.25|
|1812594824|872.30 → 853.65|8 → 8|49.85 → 46.30|8.85 → 9.60|135.1 → 97.8|114.58 → 61.99|50.95 → 15.40|
|11|850.90 → 845.15|6 → 7|43.85 → 42.00|6.60 → 10.90|116.1 → 60.9|46.77 → 61.12|17.75 → 14.10|
|Total (maximum for peak)| |21 → 22|186.80 → 131.15|27.15 → 26.00|177.1 → 97.8|233.74 → 164.18|78.70 → 39.75|

Including the hairpin, close-slow time is 338.35 → 346.15, 343.25 → 337.90 and 333.80 → 320.65 respectively. The overall gains are not uniform: in particular, contact time and integrated-sample proxy **increase on seed 11**. The count of deep excursions rises 32 → 34, 32 → 38 and 34 → 36, even though aggregate whole-body time drops. Heading losses are unchanged at 1, 2 and 1 respectively. On 1812594824 #9 avoids the old stall in this run, not evidence of a change to the existing reverse-recovery code.

|Rain seed|Confirmed release car-s|Also >5 m rear car-s|Winner|Lead changes|Lead within 20 m, s|First-to-second gap, s|
|---|---:|---:|---|---:|---:|---:|
|42|7.90 → 0.25|1.40 → 0|#1 → #2|1 → 1|23.20 → 82.95|2.60 → 1.00|
|1812594824|3.60 → 3.05|3.05 → 3.00|#1 → #2|2 → 0|199.65 → 96.30|0.60 → 3.65|
|11|0 → 2.10|0 → 0|#3 → #3|1 → 0|75.90 → 16.30|3.45 → 11.65|

Lead pressure excludes the opening 30 s and compares on-track leaders with equal completed stop counts. These comparisons do **not** support a claim of tighter racing at the front generally. Neither rank nor desired result is an input.

* Rain 42: using the same clear-road and low-follower screen irrespective of decision source, the subset at or below 60 km/h goes from 5.55 to 0 car-s. In the native packaged run #10 at 112.35 s changes from 53.5 to 134.2 km/h.
* Rain 1812594824: the ≤60 km/h subset falls only 2.85 → 2.40 car-s. The old #16 sequence is absent but #10 has a different late episode: after a recovery it is accelerating on Profile around 737 s, then alternating release_yield and release_wait at 739–742 s despite space in front. This remains a follow-up, not a solved case.
* Rain 11: the same subset rises 0 → 0.30 car-s. #22 briefly slows to 58.6 km/h with #21 alongside. #21 goes from 4.48 m behind at 112.5 s to 1.81 m ahead at 116 s and 10.41 m ahead at 118 s; #22 has recovered to 121 km/h. This is not a long single-file queue, but it is counted. The largest Q11 contact is #5/#9 at 61.7 s, not the original #18/#21 at 663.35 s.

## Release checks and rejected restriction

The extracted helper functions and explicit rain preset in the final Q11 build reproduced the trial CSV, line profile and end log byte-for-byte for both primary rain seeds. A complete dry 5-lap seed 3 rerun matched the dry-only release byte-for-byte in all three files; the other dry runs in the earlier report are **not** claimed as new repeats. The Rust library tests passed (476 driver, 17 FFI, 4 existing ignored in total); the mirror fixture checks that a meaningful non-reversing correction is still honoured. No changes to the FFI contract or pit strategy.

**Rejected Q12:** extending the inside car's speed/straight eligibility gate to the outer car's anti-reversal rule seemed conservative, but removed protection during a slow hairpin overlap. On wet 42 the first physical difference from Q11 appears at 721.80 s on #16 (steering, aim point and planner offset); the field times out at 1020.05 s with #16 still off track at s ≈ 3588 m, only 23/24 finished. On 1812594824 an apparent zero confirmed exposure masks a changed #12 recovery and an additional #12/#19 contact near 641.2 s (~88 kN). No Q12 policy is included in this release.
