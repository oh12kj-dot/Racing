# Official CC0 realistic male source and single 178cm calibration

## Authorized source, provenance and scope

KJ authorized the official Blender realistic male base topology (single adult only). Source is the official Blender commit 4c4293010c2e21122b54681cd22556b727efbb11, `release/ios/starter_assets/sources/human_base_meshes.blend`, object/mesh **Human Male Realistic**. Original asset Blender Studio and community contributions, Human Base Meshes v1.4.1 (body male realistic, multires base with eyes). License is explicitly CC0 in the official SOURCES.md:

- https://github.com/blender/blender/blob/4c4293010c2e21122b54681cd22556b727efbb11/release/ios/starter_assets/sources/SOURCES.md
- https://github.com/blender/blender/blob/4c4293010c2e21122b54681cd22556b727efbb11/release/ios/starter_assets/sources/human_base_meshes.blend
- https://creativecommons.org/publicdomain/zero/1.0/

Pinned binary SHA-256 `70d8b693009819383c3da1fc92965e3c6b260a41c4de2b18c900fc9bf1deef26`, size **3,312,125 bytes**. GitHub raw was the exact 132-byte LFS pointer; GitHub media/object endpoint had no binary. Standard official Blender project Git LFS public download endpoint returned the exact requested object. No CAPTCHA solving, no substituted bundle, no tutorial CC-BY asset, no other human anatomy or asset data-block appended, no program code from source distributed. Source files and pinned SOURCES.md retained within target/driver-redesign-20261229/official-base-human-cc0. This is synthetic adult body anatomy, not identifiable individual, and not a licensed impersonation or endorsement.

`tools/blender/inspect_official_cc0_male.py` loads only the requested male mesh datablock using installed Blender 5.3.1. Raw extraction 11674 vertices (10582 body + 546 each eyes), 23346 edges, 11678 polygons (11658 quads/20 tris), 23336 triangulated faces, original loop IDs and UVMap corner coordinates. Original source extent X lateral88.07cm/Y depth29.04cm/Z stature168.996cm; source ground and proper Rz(+90deg) conversion +X forward/+Y left/+Z up. All raw source IDs and UV retained. No other source mesh appended.

## Calibration

`tools/diagnostics/official_cc0_male_178_calibration_v3.py` is the single selected diagnostic generator. It uses same prior 913-male ANSUR II cohort (176–180cm, raw SHA e468eb5787b8ba6c716a86378cf476ba9bd8c57e09493f0fc65b1b8f33e48db8 in retained audit), previously derived true internal centers with explicit uncertainty, and no uniform global scaling. External source landmark geometry mapped by anatomical source station and topology-connected branch labels. The exact axes/centers and source marker IDs are in JSON; NPZ includes body/eyes masks, original polygon triangulation, source branch masks, and shape-calibration fields (not final skin weights).

Final body file **official-male-178-calibrated-v3.npz**, SHA-256 `40edad9361315230e605656e78b35d8f9339e8bfb98877edfc195ff1f4e46b96`.

- Standard anatomical stature 178.0cm; natural wider A stance with identical true legs lowers actual vertical span to 177.33884cm (0.66116 difference, no body shrinking). True arm lengths28.895/28.95, thigh/shin40.75464/43.63946cm. All 18 main body/limb centers inside body by three independent ray parity tests. New natural rest ankle(-6.19974,±17.65894,-83.70381), compared prior artificial narrow A stance.
- Source skin external acromion 42.17cm breadth, acromial height146.06188, crotch85.91051, cervicale153.82946, suprasternale145.82475 (selected surface landmark hypotheses, not measured scan), naked scalp marker178.
- Actual **closed final contour** tape-hull girth: chest106.44655 (depth25.541, breadth36.84455 uncompressed), waist94.65783 (breadth32.92773, depth23.95845), buttock102.80613 (breadth34.90581, depth24.70635), verified after full branch blend. Preserve real source anatomical shape; no compressed chest breadth conflation.
- A true topological source shoulder saddle: anterior source IDs3097/8353 at raw124.8469/124.8366cm; posterior IDs2992/8248 at122.1411/122.1241. Final anterior scye134.82004, posterior132.1142/132.1076cm using source differential. This corrected branch-attachment height, not artificial chest compression. Eight unique long edge ratios during *calibration* >2, max2.16965 at measured axilla remapping; no degenerate triangle (min area .0005304cm²). Actual motion strain must compare against calibrated source separately.
- Barefoot dimensions exact 27.5×10.253669cm, both. Actual boot remains independently corrected 28.9cm exterior with toe space. Existing exact glove equipment remains independent: nude source 26/30 old digit centers outside due different naked finger rest posture. Do not falsely skin native digits with old glove bones. Explicit source cut at physical cuff in final apparel, retain validated adult glove mesh and true grip. Boot and head/collar similarly covered; underlying naked diagnostic is not a renderable race outfit.
- Original raw strict triangle intersection set60 (53 feet/toes and 7 head), calibrated v3 exact same set, **zero new pairs**, max inherited signed depth .01588 foot/.01365 head cm, under .3cm contact tolerance; no visible new body interference. These are neutral source checks, not posed motion acceptance.

## Rejected calibration witnesses and cause

- First source candidate SHA6285…ba657: actual waist near target but chest contour still included arms, hip tape98.30, new medial crotch pairs54 due forcing narrow artificial stance and branch hard cut.
- V2 SHA0f3d…ae154: actual chest/hip closed sections corrected, source anatomical wider A stance; remaining24 new medial crossings, signed max .83749cm/23 over .3. Exact source vertex lineage shows asymmetric 0/1 hard branch cutoff near raw z75.8cm/Y±0.75cm, producing Y-side inversion and >4cm Z discontinuity. No acceptance.
- V3 replaces hard proximal-medial seed with a continuous harmonic source topology transition and anchored actual central perineum. Same exterior volume/size, fixed true body lengths, no car-outcome-dependent shrink. New pairs0, signed0. Old evidence and exact diagnostic scripts preserved under official-base-human-cc0/calibration-history. All other source scripts and proof JSON retained. Independent shape bind and physical representative posed gate still separate.

Run only project-local scripts with the sanctioned installed Blender launcher (as needed) and host Python. No UE build/import/package or GLB produced or deployed. Actual racing suit outer surface, equipment seams, vertex weights, posed skin deformation, all car visual physical fit and performance remain separate gates.

