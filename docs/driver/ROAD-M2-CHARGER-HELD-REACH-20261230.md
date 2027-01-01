# M2 and Charger actual held manual shift reach, 2026-12-30

## Exact failing input and causal correction

Native first-bad reports from runtime-road-zr1-final-legal-arm-actual (recorded actual frame, fixed selector event, actual load) showed car11 M2 frame413 elbow152.346°, car12 M2 frame387 150.558°, car19 Charger frame1483 150.253°, all reach=1 and 0 legal shift-side candidates. No rendered skin or wheel quaternion exists for these fallback frames; do not invent the missing opposite-hand or gaze pose.

Reconstruct source H/recline and lumbar pivot, measured UERotator load pitch/roll, real selector stem pivot (1.10,0,-10) and actual H gate. Use exact source calibrated M2/Charger knob-local positions and joint rotations at held grip (no physics, control position or grip change; palm-roll reduced to zero at Reach1). Source fixed arm lengths 33.9/27.2cm; elbow limit150 remains. Replay six legal shoulder/pole choices, as native source excludes >5° protraction with >2cm displacement. Current manual lean3° reproduces failed elbow152.34563/150.55754/150.25337 within .001°. All three select pro5°, pole-.20, root error0; source reach spans59.351/59.119/59.078cm.

Increasing manual-only forward lumbar lean to **5° at full reach** (existing Reach scaling, neutral and other classes unchanged) is a small 2° change, below separately proven Civic7°. Fixed knob side wrist/hand and original threshold unchanged; candidate elbow146.890/145.341/145.904°, wrist31.047/30.454/6.868°, 3 legal choices per event. Existing 4° would be legal but margins .486/2.139/1.979° to cap versus 3.11/4.66/4.10° at 5°. Choose 5° candidate based on actual reach evidence; no blanket 155° limit or stretching.

## Exact geometry partial, no claim full frame

Use 8,866 skin triangles per frame, all influences known from reconstructed pelvis, chest, spine, shifting left arm and held knob digits. Source hard geometry and independently verified v2 seat mesh:
- Charger 5°: shell/trim/glass/selector/cushion/seat back0.
- M2 car11 and12 5°: shell/trim/glass/selector/base/cushion/headrest/mounts0. Existing molded seat back19/21 pairs, all dominant pelvis cloth. Both hit local lumbar X[-50.75,-50.07], Y[-40.02,-33.14], Z[50.56,56.04], max local signed counterpart-plane span .09365cm (not closed-solid penetration). At 4° back2/26, larger lean6–7 not justified.
- One exact local cloth projection into full prior123 mixed lower and waist + prior original3 + actual7 + new2 partials: max rearward relief .14577cm, 34 nodes z48.5–56.4cm. Remaining crossings4/9, actual7 still0, hard0, but brake support23.49→2.45cm², hold29.47→23.70. **Rejected**. No source seat change or candidate INL emitted. Avoid blind repeats; use actual five-degree frame, including other hand/head and limbs, before determining any new upholstery relief.
- New shift posture neck position change from prior3° at held reach: approximately +1.20cm X/+0.35 Z M2 and +1.07 X/+0.65 Z Charger. Head gaze and wheel pose in failed report absent. Actual verification is required for roof, opposite-hand wheel grip, full body/seat/leg contact, other shift gates and intermediate motions. Do not claim full runtime pass from this static partial.

Diagnostics `road_m2_charger_held_reach_lean.py`, `road_m2_held_reach_lean5_lumbar.py`. Project target outputs:
- road-m2-charger-held-reach-lean-proof.json
- road-m2-held-reach-lean5-back-classification.json
- road-m2-held-reach-lean5-partial-skins.npy
- road-m2-held-reach-lean5-lumbar-proof.json (rejected)
No UE/native builds, source or physics modifications in this diagnostic.

## Native held 5-degree lumbar contact: exact depth and area

New actual source run `runtime-road-bounded-reach-actual` renders all3 sampled M2 holds, hard/wheel/controls/cushion0. Raw full skin exports first-bad-11, first-bad-12 and m2-held reproduce 44/54/44 back intersection pairs exactly. Every intersecting seat face belongs to front upholstered pad; rear face, perimeter, independent headrest, UpperBridge, HeadPosts, BaseRails crossings all0. Explicit modeled foam thickness4cm.

Measure whole seat front surface, not intersection-count or local symmetric plane span: for each disjoint front seat triangular facet, clip each overlapping body triangle in exact YZ projection, solve linear X depth of front foam minus posterior body surface. Maximum is at convex overlap polygon vertex. Positive signed depth polygons clipped by affine zero plane, exact planar union via all polygon vertices and segment crossing events, midpoint interval-union integration; scale area by facet normal direction. +X depth conservative relative to signed perpendicular facet depth. Include fully interior overlap polygons, not just crossing triangle vertices. Results:

| Actual frame | Front pairs | Maximum +X depth cm | Maximum perpendicular cm | Positive front pad area cm² | Existing near-support area cm² |
|---|---:|---:|---:|---:|---:|
| first-bad-11 | 44 | .059970 | .059374 | 11.4449 | 29.6856 |
| first-bad-12 | 54 | .094830 | .093887 | 17.8995 | 29.7528 |
| m2-held | 44 | .060493 | .059892 | 11.5303 | 29.6866 |

All depths below original DRIVER-PROMPT body/seat 0.3cm tolerance. Positive overlap constrained to low lumbar Y−40.038…−33.896, Z49.575…54.217cm. No overlap reached rear 4cm foam surface, any hard mount or rigid seat component. Existing near-contact support remains. These shallow clothing/pad geometric overlaps are contract-allowed; do not claim simulated material compression or that triangle count is zero. No extra seat alteration: earlier relief reduced support and was rejected. Exact source proof `road-m2-held-actual-lumbar-depth-area-proof.json`, diagnostic `road_m2_held_actual_lumbar_depth_area.py`; all3 pass, observed frames only. No new native runtime or source edit.

## M2 rear-shift actual frames425/399

Reuse exact signed full front-foam depth/projected union method on `runtime-road-m2-rear-skin/cockpit.txt.skin-export-m2-11-425.bin` and `...m2-12-399.bin`, separate evidence from earlier hold3. Native44/45 pairs reproduced exactly, all front cloth; rear/cap/head/UpperBridge/HeadPosts/BaseRails0. Conservative +X depths .0592753/.0673325cm; perpendicular .0586862/.0666633cm; positive pad surface areas11.35488/12.65850cm², actual near support29.68421/29.69972cm². Both <0.3cm contract; no through 4cm pad or hardware. Actual wheel/selector/hard0 per source native logs. No extra geometry edit or UE run.

Distinct result `road-m2-rear-held-actual-lumbar-depth-area-proof.json` (all_pass true). Reused script with `--case-dir runtime-road-m2-rear-skin --case m2-11-425 44 --case m2-12-399 45 --out road-m2-rear-held-actual-lumbar-depth-area-proof.json`. Old proof unchanged.
