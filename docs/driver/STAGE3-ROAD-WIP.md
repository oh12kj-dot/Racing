# Stage 3 — Road controls and fit (work in progress)

Base: local integration 523058ec (Stage 2 V15 94ff6eee + origin/master afc42329). No master, dist, push or physics edits. The current V15 adult mesh, 50 bones, fixed upper/forearm/thigh/shin lengths (33.9/27.2/43.5/43.0 cm) are reused unchanged. The existing car controls/session Gear, Pedals and optional steering recording are the sole visual inputs; a real clutch channel or driver-requested automatic paddle shifts are not present.

## Transmission mapping

- MT H6: FL5, GR86 (RHD), Nissan Z Performance, Mustang GT, BMW M2, 718 Cayman GTS 4.0, Camaro ZL1 1LE. MT H4: current Charger R/T trim. H4 applies to the current asset and does not claim the film car's exact transmission.
- AT/DCT, paddle-capable: Supra, GT-R, R8, Corvette ZR1, DB11 AMR, MC20, 296 GTB, 765LT, Revuelto. A gear transition alone never triggers a simulated paddle command: absent a recorded paddle request, the hands stay at the wheel. The transmission still changes gear from the existing recorded state.
- MT: H gate movement is derived from gear state changes and past history only. At 60 Hz the hand moves to the real local selector over 8 ticks, the estimated clutch engages over 5 ticks, gate transitions through neutral and lateral movement from ticks 8–21, hand returns by tick 29. Consecutive events preserve continuity; no future frame input. Precise clutch/hand timing is a visual estimate rather than measured actuator input. 1473 standalone H4/H6/continuity checks passed. No full race needed to test this pure function.
- Source-pedal art is separated only under v2, preserving the default legacy meshes. Supra/Z/Mustang lacked authored pedal plates, so v2 candidate visual plates are estimated against the source floor/firewall; not real-car pedal metrology. The RHD FL5/GR86 left-edge long pedal geometry was role-inconsistent, and candidate v2 visual shape roles are corrected. Source gear lever control positions, no generic hand between cars.

## Static fit counterexamples (NOT runtime fit proof)

Roof proxy: original road agent's exact outer shell ray samples around the old helmet location, minus 2.2 cm margin. H from current driver's seat surface/cushion seed; candidate adult head crown and neutral wheel reach <=59cm. No mesh scale change; no physical model or exterior changes. Proxy does not guarantee head/seat contact or clearance and does not account for actual shifted helmet XY. An additional recline rotates the existing ~20 degree torso; seatback must support it. Candidate X may move forward within existing cushion. Additional negative H.Z is an exploratory bound only, NOT approved production geometry or actual seat contact. Source floor below must retain clearance.

| Family | Original neutral proxy | Search candidate dx/dz/additional recline (cm/cm/deg) |
|---|---|---|
| Supra | reject | +8/0/25 |
| Nissan Z | reject | +4/0/15 |
| Mustang | candidate | 0/0/0 |
| M2 | candidate | 0/0/0 |
| 718 | reject | +8/0/25 |
| R8 | reject | +10/-8/5, requires seat/floor investigation |
| GT-R | reject | +12/0/0 |
| FL5 | candidate | 0/0/0 |
| GR86 | reject | +10/0/25 |
| ZR1 | reject | no candidate in explored range |
| Camaro | reject | +6/-10/10, requires seat/floor investigation |
| DB11 | reject | +4/-10/5, requires seat/floor investigation |
| MC20 | reject | no candidate in explored range |
| 296 GTB | reject | no candidate in explored range |
| 765LT | reject | no candidate in explored range |
| Revuelto | reject | no candidate in explored range |
| Charger | candidate | 0/0/10 |

These values initially screen x-z reach only and can overstate feasibility; real 3D IK, skin/cabin intersection, seated contact and eye clearance are mandatory. For most low supercars the authored legacy head mount and compressed seat art are inconsistent with adult anatomy. Do not lower a pelvis into the floor, distort the body or claim an unbound model is a completed upgrade. Road driver asset/pose failures use the explicit legacy visual fallback, with correct v2 gear/pedal control choreography. The fallback is not acceptance.

## Actual QA plan

One recorded Road race, seed 1812594824, representative sample at 7 s for each of the 17 unique families (slots 1,3,5,7,9,11,13,15–24), actual observed upshift at offsets around 12 ticks for Civic/Mustang/Supra/Charger, cockpit and foot images, 9-frame Civic motion sequence. Geometry QA will report actual rendered CPU skeletal versus actual cabin triangles for bound candidates, and explicitly record fallback otherwise. Visual motion acceptance and all-model adult fit remain pending. No unrelated full FFI/digest repeat: latest merged FFI release build 22.9 s passed. Runtime build 87 actions due to newly merged qualifying/FFI/UE changes; one parallel under concurrent course capture memory pressure. Parent distinguishes essential compile from optional >10m validation; no stale old objects with new ABI.

Formula independently found original hard rail width inner ±16.07–16.28 cm vs adult shoulder joints ±21.085 cm; best among 875 static posture options retains 4.61 cm hard overlap even before cloth. Current rail/seat and real shoulder fit must be assessed, not shrink the human. No Formula changes in this Road-first step.

### Source seat and real-vehicle reference constraints

Independent static review: source centerline recline Supra/Z 18.4°, Mustang17.7° (`RoadCoach.h:697–745`); R8 18.0°, GT-R16.6° (`RoadHeroCabin.h:24–79`); MC20 21.2°, DB11 23.1° (`RoadDb11Mc20Cabin.h:33–48`); 296/765LT/Revuelto 21.2° (`RoadAdd4.h:14–29`). Nominal whole-seat lowering room (seat envelope bottom minus floor upper bound) Supra 0 cm, R8 0.7 cm, MC20 3.5 cm, 765LT 2.5 cm. Whole seat lowering 8–10 cm is therefore not a valid fix. Some hypothetical candidates move existing seat forward 16–22 cm and tilt beyond the source recline, which must first be validated against real floor, backrest, eyes, knee, wheel and heel conditions. As a low-supercar example, 765LT rough candidate +18 cm X, -4 cm H, extra35° yields crown102.5 cm vs nominal outer roof105.93, neutral reach58.5, nominal pelvis-support surface5.8 cm above floor. This is **not** a real trim measurement, and 35° extra recline is not a recommendation or production setting.

Official supporting references (accessed 2026-12-29): [Toyota 2021 GR Supra brochure, page31](https://engage.toyota.com/static/files/ebrochures/2021_gr_supra_eBrochure.pdf#page=31) includes a real helmeted driver in the sports seat, with the power-adjusted sport-seat description; [Toyota Supra owner's manual](https://assets.sia.toyota.com/publications/en/om-s/OM9A457U/pdf/OM9A457U.pdf#page=24) indicates seat/backrest and steering adjustment where equipped; [McLaren official owner's handbooks](https://www.mclaren.com/cars/uk_en/ownership/service-and-maintenance/owners-handbook) lists MY22 720S/765LT manuals (race-seat fore/aft and dealer adjustment of height/tilt differ from normal seats); [Maserati official MC20](https://www.maserati.com/global/en/models/mc20) identifies DCT 8-speed and driver control layout. They support evaluating realistic seating adjustment and actual control type, but do not publish sufficient model-specific 3D coordinates to establish exact seat travel or recline. Never assert our numerical source-model fit ranges are measured factory ranges.

## First actual Road replay, then targeted prototype (23:40–23:43 JST)

Current merged FFI SHA256 BF1CC19EB08CEAE43F5ECE6AF1BFCAB9374C18854C2882B0E3BE568D5426C7F7 matched installed private Editor copy. Editor initial 87-action build 421.4s; one C4459 local `Y` shadowing existing `SpectatorBody::Y` corrected (PadY), exact 4-action increment 22.3s passed. Actual Road run `target/driver-redesign-20261229/runtime-road-v2`, 196.05 s, exit 0; all 17 unique family reports at frame423. All 24 loaded same adult asset, four families bound (FL5, Mustang, M2, Charger), but only Mustang/Charger visible at frame423. Mustang 870 and Charger 881 intersecting triangle pairs across actual shell/trim/glass (not signed depth, not proof of hard penetration). FL5/M2 bound but IK fallback, 13 families rejected conservative roof/reach. No family-level adult fit acceptance. Renderer emitted a nonfatal `!Geometry->IsEvicted()` ray-tracing ensure (continued to all shots and exit0); no rendering performance claim.

Recorded upshifts slots3 Civic frame416→428, 5 Mustang536→548, 9 Supra338→350, 19 Charger933→945. At these four events all reported fallback, so the actual screenshots show the control-path proof using legacy hands, **not** adult skeletal motion acceptance. Civic/Mustang/Charger hand-grip on manual knob visible; no manual-paddle motion for Supra. Actual Mustang image exposes new bug: translated H gate and approximate shaft rotation disconnect lower shaft from boot. Root cause uses SelectorMesh local base `(1.10,0,-10)` but prior transform independently rotates arbitrary angles. Fix: hold `Pivot=selector+shaftBase`, required relative horizontal x/y from H gate; derive positive vertical arc by `sqrt(length²−horizontal²)` and rotate the real shaft vector to solved direction. 6820 H4/H6 grid samples yield shaft length error max1.78e-15 cm, min Z displacement −1.636cm. This is numerical proof only pending actual image.

Targeted prototype: reuse V15 palm/MCP roll, bounded forearm pronation and humeral axial alignment, up to5° real shoulder protraction; select bounded elbow plane (6 candidates per side) with neutral contact target, no scale. Thumb fixed-end solve and rejected-constraint reason retained. QA reports actual fallback reason, limb flexion/deviation/pronation, shell/trim/glass/seat crossings and local plane span (not a closed-solid penetration depth). For Supra only, extract driver seat cushion/back separately, preserve original seat for fallback, test +8cm forward and an additional25° backrest angle candidate while preserving floor/exterior/passenger seat. No certification of physical support or factory adjustment until actual measurements. RoadCarGrid compile passed, RoadHuman QA C4456 local distance shadow fixed (SignedDistance), 4-action increment12.30s successful. Focused Civic/Supra actual QA only, 15s recording, original seed, no all-family rerun. External budget first complete QA positive observed 58,518B / limit268,435,456B.

## Focused Road results and next single-export fit path

Prototype #2 `runtime-road-v2-fit-prototype`, 48.08s exit0: Supra bound adult visible at frames350/423, fail0, shell/glass/seat0; trim58, local plane span1.388cm, wrist48.2°. Civic recorded manual shift frame428 left root error4.385cm, wrist93.888°, fallback; rigid GT3 rim orientation wrongly reused for gear knob. Fix approach from shoulder to actual knob. Source female/male proportions unchanged.

Prototype #3 `runtime-road-v2-grip-axis`, 61.879s exit0: Civic left root error4.385→0.000cm, wrist93.888→10.793° at frame428, actual adult manual hand grips visible. 8/12/16/20-tick main action hand visible; pre/at gear event wrist61.96–62.13° triggered fallback. Actual CPU hand-contact zero gap but knob crossing465–531, wheel70; trim629–698 local span2.98cm. No completed adult fit. Supra actual auto remains no manual reach, failures0, 45.8° wrist, wheel368/362 crossings. Exact trim hit location body X18.763–42.565, Z18.310–22.480, cabin floor Z19.912–20.000: boot penetrates floor due to fixed toe placement, not seating shell.

Prototype #4 `runtime-road-v2-dedicated-grasp`, 43.89s exit0: fix exact V15 boot 15-point convex hull from 156 points per side, floor support+0.15cm and heel gap<=0.8cm; Supra trim58→0, shell/glass/seat also0 before and after auto shift, fail0, wheel intersections257/236, wrist41.65/41.61. Civic pre/return adult visible, wrist53.2/37.5; dedicated real ellipsoid knob grip at20 ticks crosses220 vs465–531 (not yet accepted). At8/12/16 ticks new upper-palm support places wrist too far for elbow<=150°, fallback; at24 ticks partially closed fingers reject. Additional prototype adjusts knob contact toward shoulder by33°, causal 3° torso forward lean during shift only, opens fingers through first85% reach and re-solves each fixed phalanx against actual wheel rim source shape (Supra R16.45, section1.77; Civic R16.92+.38cos², section1.48). One TU+link12.26s successful; exact candidate runtime `runtime-road-v2-hand-wrap` ready, waiting for user's actual dist game to finish; no other process stopped. No claim this final correction passed yet. Keep verified earlier source and evidence.

Plan for remaining 17: avoid serial full replays. Extract separate driver chair/seat surfaces preserving default legacy. Development-only bounded binary export of exact actual near-driver shell/trim/glass, seat and real wheel/selector/pedal triangles (unique family each, cropped in car coordinates, no external files). Offline V15 fixed-bone candidate solver against that true geometry; only then one grouped UE actual fit/operation verification. Preserve head/hand/foot and real floor constraints; no moving car exterior or scaling adult.
