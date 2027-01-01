# ZR1 compact source-wall visual pedal / left-footrest package

## Reason for a distinct physical candidate

The original modeled visual pedals share a generic lever: source pivot (62, Y, 47), pad (50.6, Y, 30.5), actual measured inner toe wall ~95.1cm in source axle-centered coordinates. Earlier +16cm whole-module offset, raised pads and long support cheeks resolved individual boot contacts but left hand–knee intersections at steering -30°; moving the H-point rear 2.54cm and uprighting the torso produced roof/hard conflicts. See ROAD-ZR1-REVUELTO-COUPLED-PACKAGE-20261230.md. No limb shortening or exterior/physics change.

The [GM Genuine 84963780 Accelerator Pedal Assembly](https://parts.gmparts.com/product/gm-genuine-parts-accelerator-pedal-assembly-84963780) lists Corvette including 2025 ZR1 and 220mm assembly length. This is catalog overall length, not measured pivot-to-pad range or a CAD model. [GM Genuine brake pedal assembly](https://parts.chevrolet.com/product/gm-genuine-parts-brake-pedal-assembly-84948299) documents separate actuation hardware; [Chevrolet's 2025 ZR1 pricing/trim release](https://news.chevrolet.com/newsroom.detail.html/Pages/news/us/en/2025/jan/0109-zr1.html) specifies two actual paddles and 1LZ GT1/Competition Sport or 3LZ GT2/Competition Sport seats. The [C8 manufacturer seat comparison p17](https://www.chevrolet.com/content/dam/chevrolet/na/us/english/index/about/new-roads-issue-12/teasers/02-pdfs/CHEVY_OWNER_NR15_CORVETTE_interactive_rev102020.pdf#page=17) shows upholstered support and lateral bolsters. Exact OEM controller XYZ unavailable. All candidate coordinates below are source-constrained modeling, not OEM measurements.

## Geometry and support

Use a compact, separately hung module with center x78, pivot x91, attached via two side brackets to wall x95.1 (source ray measurements). Original visual plate width 5.5cm preserved; rounded closed brake 6.8cm high, gas 10.2cm high, both thickness1.4cm. Brake center (78,-39,34.5), pivot (91,-39,47); gas center (78,-31,34), pivot (91,-31,47). Both travel -12° display angle. Original H(-22,-35,42.85), recline15°, wheel center (16,-35,77), skin and engine unchanged. Previously derived ZR1 lower tunnel trim shape retained; no new hard trim.

The initial old parked ankle X47 caused right-hand vs parked shin/thigh at +30°; intersections first attributed after isolating mixed (pelvis/upper) same-joint surfaces from genuine leg triangles. Move parked foot to the same longitudinal reach as active controls, x55.36, y-52, z32.4135471, pitch15°, pole +10°, actual knee130.2317°. New 12x9cm inclined plate has 4 separately floor-supported mounts. The first 14cm proposal rear lip sat 0.068cm below sloping carpet; exact floor rays justified trimming rear2cm. Plate starts x61.36, ends73.36, Y[-56.5,-47.5], Z top27.5197964–30.7351867, bottom27.0520014. True heel clearance0.10cm, sole-to-plate .077274cm, parked/plate/hard crossings0.

## Static exact proof

- Four active endpoints cleared hard/wheel/arm/other leg and controls; the old molded cushion had161/194/183/215 pair intersections, back0/0/24/37 (gas neutral/held, brake neutral/held), head/mounts0. This demonstrates why the existing old-leg mold cannot be installed as-is.
- Full new mixed lower mesh incl stationary leg, pelvis and all influenced triangles: 78/78 exact cases (21 brake +21 gas pressures, nine causal transfer phase knots for four pressure-endpoint combinations). Genuine leg vs complete arm meshes at wheel angles -30/0/+30; all hard/rigid mount/deadrest/interleg/wheel/arm/pedal intersections0. Max knee140.594°, min126.789°, active face gap .07825–.0800cm, actual heel floor gap .10cm. Moving operator sweep42/42 fixed brackets/deadrest/adjacent controls0 independently.
- Active ankle endpoints gas (55.3609249,-31,32.3453522) to (57.7441213,-31,32.3460761); brake (55.3609249,-39,32.6001936) to (57.7356800,-39,32.6013092). Foot pitch0; knee pole -20 gas, -25 brake. Transfer: smooth retract first quarter to x54.4609249, lateral smoothstep middle half, smooth approach final quarter, Y and pole eased. True carpet Z solved at nine knots, four corner pressures. Do not claim unsampled continuous envelope or actual temporal performance.
- Exact mixed new lower arrays are authoritative. The static upper body mesh remains from prior ZR1 source-preserving poses; the parked leg formerly collided and must not be reused. Arm self intersections from triangles shared with pelvis/upper body are not lower-limb intersections; genuine leg-influence mask is retained for arm checks while complete mixed lower incl pelvis remains for hard/wheel/seat union.
- Seat independently recontoured against the new lower union plus unchanged upper skin by road_fit. Current control artifact is candidate only; native integration requires full seat+mount, actual output and dynamic verification. No UE/native build, no release or source edits in this diagnostic.

Files under target/driver-redesign-20261229:
- zr1-compact-wall-mounted-pedal-screen.json
- zr1-compact-wall-mounted-old-park-negative.json
- zr1-compact-wall-mounted-transfer-proof.json
- zr1-compact-wall-mounted-operator-sweep-proof.json
- zr1-compact-wall-mounted-full-lower-skins.npy
- zr1-compact-wall-mounted-lower-endpoints.npy
- zr1-compact-wall-mounted-control-meshes.npz
- RoadZR1CompactMountedControlsCandidate.inl, SHA256 47137A023C31345968F5AA92A68EBF8EDF445A0FD0FB23FEDEA85DBC74645BAC.

Reproducible diagnostics road_zr1_compact_wall_mounted_screen.py, road_zr1_compact_wall_mounted_emit.py. The one full 78 static sample batch completed within the user 10-minute check budget; no unrelated reruns.

## Native binding / source necessity addendum

The earlier lower tunnel correction is **not needed** for this compact mounted package. Exact original RFIT part2 vs prior proposed trim differs only 94 triangles; 216 faces match the authored RoadGmArt cabin Hide loft. Changes occurred only in negative-Y rings at X2/22/43, half widths12/14/16 to 10.2cm; all X/Z, positive side and non-tunnel triangles exact. Source formula reproduces numpy delta exactly and zero partially unmatched changed faces. Reinstating original 94 triangles has zero intersections against all78 new mixed lower samples,12 preserved upper poses, new cushion/back/head/seat mounts,42 operator pressure samples, fixed pedal mounts and dead-rest. Thus keep original source tunnel, no cabin change. This is a differential test only: all unaffected hard triangles already passed.

Use the exact ZR1 lower-clock reach grip proof, not the older section-transfer row: `RoadZR1CompactGripRowsCandidate.inl` SHA256 ACB3A46E3C988D53AA038E78C9651599EB065EB1CB5B6DEAC62B12AB12A645D6, proof SHA59e7f52fdd84544f272d4958d88b93c62a7ab95d1e41d37802d7706975c71cf9. Two rows only, each hand + 15 digit joints. H(-22,-35,42.85), B=Ry(-15), wheel C(16,-35,77), Q=Ry(+14)*Rx(offline roll). UE FRotator.Roll is negative offline roll in this mapping. Both arms use pole X=-.42, pole Y=-.45. At offline -30 R shoulder protraction5/L0, neutral both0, +30 R0/L5; native score including 100*root error chooses same six sampled arm solutions. Elbows 136.24–142.55°, wrists28.70–36.36°, root error effectively0. Runtime body load and full trajectory not yet verified.

Seat mounts array first384 triangles (1152 FVector entries) four floor rail blocks, last192 triangles (576 entries) head posts, total576. Transfer array ordering [Brake pressure corner][Gas pressure corner][phase knot]. Side0 parked pole+10°, pitch15° (FQuat Right -15°); side1 pole -20 gas to -25 brake around normalized current span (same sign as FQuat runtime), pitch0. Include Zr1 in causal 15-frame FootBlend path. Diagnostic `road_zr1_compact_package_binding.py`, result `zr1-compact-trim-necessity-proof.json`.

## Native actual ZR1 headliner residual: source gaze constraint

Runtime `runtime-road-zr1-mounted-actual` frame464 ZR1 brake showed actual headliner trim intersections11, all logged hit vertices weight head65535, shell/glass0. Exact actual 5 head-influenced skin chunks, source joint transforms and native hit vertex rigid registration established every1700 fully head/neck and259 chest-neck mixed source vertices (3765 affected native triangles). Rigid pose max residual1.3e-5cm. Original RFIT trim exactly reproduces native11 intersections. Neutral actual UE gaze pitch−3°, negative/positive turn−1.552/−1.790°, gas−2.578°, brake−4.79664°. DriverPlayback.Hemlet() authoring `-3.-1.82*Fore` produces extra down-pitch as forward acceleration load cue, lifting the back of helmet into low ZR1 roof. No car or roof error inferred.

Minimal ZR1-only lower bound of `Gaze.Pitch` from −10° to −3° (authored ordinary neutral), leaving yaw/roll, neck pivot, torso G, skin dimensions, arms/legs/seat, shell and physics unchanged. Apply in existing `BaseLook=FRotator(FMath::Clamp(Gaze.Pitch,...),...)` construction, not an arbitrary fixed translation. Exact weighted delta (head/neck transform around real neck pivot; mixed collar receives corresponding weighted rotation only) at brake11→0 trim, shell/glass/headrest/posts/back0, max head displacement1.16677cm. Other 4 actual poses unchanged to within .0000034cm; hard all0. Preserve natural turn gaze/head motions and normal neutral. This is five sampled actual input frames re-posed offline; subsequent native verification still required, no exhaustive motion envelope claim.

Existing seat-back native negative329/positive182/brake4 residuals remain separate; head/neck-influenced subset of negative38/positive26 unchanged with gaze cap. Seat not declared pass; independent upholstery adjustment handles that root. Brake boot gap.310cm at causal FootBlend .933333 and gas .253578/brake .132873 is not an active contact endpoint; no pedal changes.

Diagnostic `road_zr1_actual_head_roof.py`, actual proof `zr1-actual-head-roof-pitch-proof.json`. Head hard pass and no seat regression only. No native build or source edits.
