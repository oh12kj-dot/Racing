# Road driver fit / grip batch plan (2026-12-30)
No release, source or body scale change in this document. Actual source baseline for grip candidate 08e61bc1 (Dev only direct RSP proof; real visual comparison pending). The original contract is one shared approximately 178cm adult; no car-by-car body shrink. Corrected RFIT geometry search output is retained in target/driver-redesign-20261229/runtime-road-v2-fit-export-null/fit-search-corrected.json. Earlier fit-search.json is rejected due Y reflection/pitch errors. A neutral static screen is not dynamic proof. All distances cm in authored vehicle frame, no requested chassis, exterior, structural changes.

## 7/17 without candidates: actual RFIT roof locations and coupled constraints
The targeted 4x3 static samples confirm the limiting crown rays hit actual geometry, not missing-ray artifacts. Maximum whole-seat lowering = minimum actual cushion height minus real floor. Do not exceed it. Most limiting surface is trim (kind2), best 296 case shell1. Negative clearance means intrusion, positive is proposed geometric margin only; target >=0.30cm.

| Family | Safe whole-seat lowering | Best or arm-compatible trial | Remaining issue / action |
|---|---:|---|---|
| R8 | 3.78 | +12 X / 35°: roof +10.89, arm fails | Hand reach fails all tested coupled positions; examine actual seat forward range and wheel section position, no moving wheel. |
| ZR1 | 3.50 | +8 X / 35°: roof −1.91, arm fails | Need additional >=2.21cm clearance AND arm reach; not solve by sinking below floor. Verify inner trim thickness separately. |
| Camaro | 3.50 | +12 X / 35°: roof +7.38, arm fails; +12 X / 15° arms pass, roof −3.48 | Need >=3.78cm head clearance at arm-compatible posture, or a genuine coupled posture/arm solution, not an arbitrary lower whole seat. |
| DB11 | 0.00 | +12 X / 15°: arms pass, roof −0.343 | Most promising: ~0.643cm extra roof clearance; inspect local interior lining/actual thinner seat padding, not floor/roof structure. |
| 296 GTB | 3.38 | +12 X / 25°: arms pass, roof −1.163; +12 X / 35°: +5.85, arms fail | Need >=1.463cm extra clearance at arm-compatible pose, shell limitation requires caution. |
| 765LT | 3.38 | +12 X / 35°: roof −1.78, arms fail; +12 X / 25° arms pass, roof −7.55 | Large coupled conflict; don't shrink adult or push floor. |
| Revuelto | 3.38 | +12 X / 35°: roof −5.29, arms fail; +12 X / 15° arms pass roof −6.78 | Large coupled conflict; existing low roof is not by itself authorization to change chassis. |

For the actual 10 static candidates, priority Mustang (body-hard0, chair-hard0, back385) and Charger (body-hard0, chair-hard0, back60) then known actual Supra (body-hard0, seat0, grip unresolved). Z hard0/chair-hard52/back85; GT-R hard0/chair-hard74/back977; MC20 hard0/back0/ chair-hard124; M2/Cayman/Civic/GR86 body-hard112/137/186/663 respectively in approximate neutral solver. Translate/recline only seat-specific parts within actual floor/headroom and check actual support: back/cushion crossing count alone does not show penetration depth. Avoid applying all top-ranked fits blindly. Preserve original seat geometry and whole legacy assembly. Formula actual shoulder rail static conflict 4.61cm best/875 poses reported earlier; not solved by Road work.

## Shared grip section interface from actual authored steering mesh
Source wheel geometry is already differentiated by model, so support must derive from actual near-side centreline and elliptical radial/axial cross-section rather than universal GT3 or circular torus. The source-based candidate currently implements Coach and Civic/GR86 only. Next grouped batch should use checked-in source functions or shared compact analytic profile, not car-specific tuning to a screenshot. All geometry preserved. Current source FamilySteering dispatch and procedural shapes (local X steering axial, +/-Y side, Z up, T azimuth):

| Families | Existing source section, near side | Source |
|---|---|---|
| Supra/Z/Mustang/M2/Cayman | R=16.45, R-section=(1.77 except M2 1.94/ Cayman1.64)+.28 exp(-((abs(sinT)-.264)/.167)^2), X-centre=-.327*sameBell. Mustang/M2 D lower curve irrelevant for near 9/3 only | RoadCarGrid.cpp Steering |
| Civic/GR86 | R=16.92+.38*cos(T)^2, radial1.47/1.56, axial1.48; Civic flat-bottom outside near-side range | RoadCivicGr86Art.h CivicGr86Steering |
| R8/GT-R | X=-.75, Y=16.25cosT; Z=17.3sinT(R8 clipped low) or17.18sinT; section1.52+.194 exp(-(sinT/.44)^2) | RoadHeroCabin.h HeroSteering |
| ZR1/Camaro | near-side centre line X=.11+1.22*sinT^2; Y=RimHalf*Round(cosT,.71/.91); Z=height*Round(sinT,.79/.92), height14.7/16.0, bottom clipped; radial1.75, axial1.55 | RoadGmArt.h GmRoadSteering |
| DB11 AMR | centre X=.36V^2+.49B, Y=16.25*Round(U,.90/.94), Z=16.02*Round(V,.86/.94)+B, U=sinT,V=cosT,B=V<0?(-V)^7*.96:0; local tangent/perpendicular computed; radial1.47+.24*Bell((abs(V)-.13)/.28)+lower factor, axial1.61+.19*Grip | RoadDb11AmrSteering.h DbAmrSteering |
| MC20 | X=.41sinT, Y=15.65sinT, Z15.65cosT except compressed lower arc; segmented tube radius1.46, Rod Depth1.18 | RoadDb11Mc20Cabin.h EuroSteering |
| 296 GTB | X=.41sinT,Y15.65sinT,Z compressed below cosT=-.64; radius1.46 Depth1.18 | RoadAdd4.h FerrariSteering |
| 765LT | X=.4sinT,Y16sinT,Z16cosT; radius1.42 Depth1.16 | RoadAdd4.h McLarenSteering |
| Revuelto | X=.41sinT,Y15.9sinT,Z compressed below cosT=-.70; radius1.46 Depth1.18 | RoadAdd4.h LamboSteering |
| Charger | X=0,Y18.6sinT,Z18.6cosT; round tube1.05, near spokes at ±78° | RoadAdd4.h ChargerSteering |

Rod implementation builds local section around centreline chord, Right = cross(Axis, up-or-Y) and Up = cross(Axis, Right); Depth multiplies Up. Near side, cross-section should be solved using actual chord tangent rather than assume Depth always equals axial. Body/control mesh is never altered. Use real RFIT wheel part7 to cross-check analytical section (including stitching/spoke interference) and solve actual hands. Palm pad measured from one adult surface at 5.265cm down palm, 2.184cm half depth. Use thumb/index/middle/ring/little actual near-patch and wrist/forearm angles as recorded. Avoid evaluating all17 full replays; one grouped static frame per selected family plus representative MT and AT recorded operation.
 
SelectorMesh is common visual ellipsoid radii3.01/3.16/3.36 with cap at(-.37,0,2.91), cap max3.43. Lever actual pivot (1.10,0,-10), variable H gate via fixed-length shaft. Current approximate grip uses unrotated ellipsoid; final batch should derive near support from actual selector relative Stroke quaternion and account cap as real contact surface (small radial variation up to .35cm), not move knob. Keep observed gear history only, no fabricated clutch channel, no paddle on mere automatic shifts. Tested H gate Guide patch (1475 checks) remains in earlier run directory pending grouped header build. Preserve H4/H6 actual gate geometry and return-to-wheel timing. No production changes applied from this planning document.
