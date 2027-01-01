# CC0 Formula neutral/native replay integration (Development only)

## Current source prepared, not installed

- The one shared measured 178 cm V9 asset remains the only new human model. The existing Crest private asset and its verified bindings are untouched. Formula morphs are additions to the same final shared mesh when the signed steering and complete harness geometry are verified. The final shared asset path and final GLB/import identity are not known yet; do not bind a second Formula-only skeletal asset.
- `CC0FormulaProofData.h/.cpp` provides a strict 15-piece FC0G loader, and a generic hidden pose bind for an explicitly pinned shared imported asset. Both are compiled only for non-Shipping Editor. No FormulaGrid integration yet; no new native runtime evidence.
- FC0G: exact neutral source file `formula-cc0-supported-neutral-native-design/FormulaCC0NeutralInterior.fc0g`, SHA256 0befaecb33b3a5c6cc4b403c3abf2c02c3e1e766c708332fab6f7c5b94b52eae, 836825 B, FNV b75ff4b0fddb4f28. The reader rejects a wrong file hash, section order/name/count/payload, nonfinite/out-of-range position, invalid index, trailing bytes. 15 sections, 2 MB cap. Moving pedal link+lever vertices are pivot-local, mount hardware car-local; return exact relative pivot for each side. Keep all fixed parts independent, no pedal animation until verified.
- Formula neutral pose source `formula-cc0-neutral-replay.json` FNV b8113121768e6aee, pose SHA 747d5a9bda09c82e538b98dd5a83dbf902406b45724afce1d47250b72d32fcab. Its asset_sha256 field is the original V6 NPZ, not final shared asset. The V9 handoff independently proves identical 50 bones/weights, triangles/UV/materials and original 508 garment correction lineage; new head intersection counts zero in the neutral proof. Freeze a new replay JSON identity after the final shared asset is explicitly exported/imported; retain this source.
- The replay helper requires complete exact morph name inventory, final imported asset object path, exact replay file FNV and JSON asset/pose identity, exact parent graph and imported rest coordinate matching one measured parity. It applies absolute position and imported-reference rotation delta to all 50 bones; all unused morph weights explicitly zero, named ones validated [0,1]. It creates the component hidden and verifies actual readback <=.01 cm and .001 rad before caller can expose it. Parent must be actual unit scale root.
- Updated supported hard-source candidate file `cc0-ax26-supported-h-true-elbow-local-rail-joined-candidate.npz` (SHA prefix 0ff3bc58; ordered hard FNV d2b41f0f4f8ee54e; 48 source grid nodes; minimum actual wall 2.666586 cm as formula_fit's source evidence). This is a future source-version candidate, not admitted by the neutral interior loader or the older manifest. Keep source-native lineage and final signed envelope proof pending; do not substitute a whole raw triangle soup.

## Separate source guard and installation

1. Gate explicit `-SimAppFormulaCC0NeutralProof` only, AX26 slot index22/23 with TeamBody==nullptr and Seat==zero. No ordinary driver-v2 or Shipping. Use current `FFormulaGrid::Bind` actual source procedural shell, wheel, normal legacy parts intact.
2. Native `FormulaAx26Body.h` and `FormulaAdultTurnClip.h::FContext` already capture/mark exact authored Rail and Nose source triangle ranges before previous relief. Preserve original source/floor/Halo, outer aero, wheel, other ranges. Generate source-local geometry using latest *final* signed envelope, genuine inner Rail/Nose/rear annulus/AppendLiner correction and existing FCorner interpolation for normal/UV/color. Verify old exact RFIT source ordered hash (including real native wheel) before admitting; verify new hard actual ordered source+collision. No source-index guess using cropped export as whole vehicle ownership. Do not install precomputed full hard triangle dump. Existing precomputed FC0G is authorized only for explicit 15 generated interior pieces; updated signed version/harness must be separately pinned and measured.
3. Only after all complete guards, create candidate shell/seat/harness/pedal pieces with caller's actual native material palette, correct source winding/normals and axle-root attachment. Use `FExactReplay.BindHidden` on existing Car.Tub root (procedural mesh parent) and final shared skeletal mesh. AX26 source pose is already physical axle-local cm: H(44.13577,0,27.60075), hand centers x36.89369, head x-7.40263. No artificial Seat offset; current `Seat(22/23)` is zero. Preserve wheel native mesh, set exact new wheel center (44,0,56.8), neutral pitch9deg; pedal pivots (119.751694,-9,21.2),(119.751697,+9,21.2).
4. For neutral, set FormulaHipSeatedNeutral=1, all three Crest morph targets and all other named targets explicitly 0. Later signed per-frame solver must compute exact body pose at actual recorded wheel+pressure+paddle; any new correction blend and intermediate frames require actual local geometry and limb/garment/seat/harness proofs. Do not interpolate arbitrary whole bone poses or reuse Crest pedal dynamics; do not claim runtime support until signed path verified.
5. Keep a single exact replay state and candidate component set in Development-only FCar (or keyed private state, explicit lifetime). Bind hidden first, then publish one transaction: candidate shell/fluidly mounted controls+interior+avatar visible, underlying legacy Tub/Helm/Arm parts hidden without recursively hiding new child components. On failure retain original legacy components and no CC0 visual. Apply must early-return from ordinary old Human/legacy steering and paddle code only if explicit fixed neutral proof was published. Later dynamic scope similarly must remain coherent and not flicker on transient unvalidated poses; don't ship diagnostic activation.
6. Existing Formula camera `FFormulaGrid::View` is driver-eye and may hide whole person. Use an explicit Development-only wider cockpit camera (actual axle frame, focus around H/upper body and forward pedal region x135,z32) only after scene exists. Use same camera/lighting across legacy and new actual frames; no standalone render stand-in. Current anti-sub pair geometry is not full six-point harness.
7. Native QA staged: actual NullRHI source hashes+geometry; measured CPU morph-aware skin at frame0, exact controls and actual bone readback; visual actual cockpit neutral and signed motion in same short run once final source exists. Existing source inputs/known digests not rerun. Test production path separately only after dynamic and user acceptance; old default/legacy unchanged. No native compile/run during this source prep.

## Limits

No wholebody shape variation or extra avatar. Source loader/replay is independent of currently verified Crest and remains unused until parent integration. Source package assembly, signed steering, full harness, other 11 real teams, performance and final desktop activation are NOT complete.

## Actual signed diagnostic source and native shadow ledger (supersedes earlier preparation)

- Commit 641b4d84 integrates exact 33 frozen sample keys using
  `-SimAppFormulaCC0Sample=neutral|left01..left16|right01..right16`, private imported
  V9 same-body geometry (50 bones, 37 morphs, 21,486 UE vertices), with a strict
  native source-local reconstruction gate. No continuous steering, ±66 range,
  full six-point harness or production acceptance.
- Native first failure was stage0 71,453 faces/FNV 76aba358eeae5b66 vs
  offline 72,064/FNV 30f39330d7b3b9fb. All 65,229 input roots matched exactly.
  Actual captured lineage: `runtime-cc0-formula-lineage-neutral/formula-cc0-signed-qa.stage0.lineage.bin`.
  109 roots had fewer partitions (611 total), no extra. Independent geometric
  comparison found 63,940 exact, remaining 1,289 all geometrically equivalent
  to 0.135 micrometres, no original/extra unauthorized changes. Corner UV/color
  all 25,062 pass; max UV 9.264e-9, RGBA 1.11e-16; source normals unit.
- Explicit Development shadow flag `-SimAppFormulaCC0ShadowStages` NEVER installs
  a candidate. Actual stage1 count 73,081/FNV cf14e6a47c971f2b independently
  verified. Root64053 extra triangle7.2045e-6 cm² closes a microscopic offline
  gap (native XZ area2.0000009473 vs authored2 cm²), maintains wall about1.2 cm,
  actual 33/seat/shell/support/web pairs0. Root55608 boundary matching corrected
  by actual Euclidean clustering (9/9 edges, max0.0438 micrometres, nonmanifold0).
  Stage1 all8,184 corner attributes pass.
- Stage2 actual count70,108/FNV393a6255875301ce initially failed semantic
  protection: exact six original native roots 13770,13771,13772,13796,13797,13798
  (original visible RFIT indices4758,4759,4760,4784,4785,4786) were erroneously
  listed as cavity permits. Offline stage1 promoted float32→float64; old
  `rint(v*1e4)` multiplied in different precision, making identical coordinates
  compare as 515639/515640 and -251203/-251202. Native protection was correct.
  Independent actual geometry: all 1,653 original roots exact, other 1,483
  mismatches equivalent ≤0.135 micrometres; restored six actual33/seat/shell/
  support/web all0. Proof:
  `runtime-cc0-formula-shadow-neutral/stage2-original-protection-dtype-proof.json`.
- Commit18406554 removes only these six erroneous entries (4,668→4,662), preserves
  generic bOriginal gate, pins independently verified native stage0/1 exact
  count/FNV. New INL SHA256
  3938a924336ba2c7f5a236d1ac548a4a060058df550c6ec333cf53a26631f2ec.
  Stage2 native identity remains shadow-only until actual tags/attribute check;
  stage3 still requires actual shadow geometry and attribute verification.
  Original visible product/legacy remain unchanged. No raw hard mesh substitute.

### Final four-stage shadow verification and frozen native identities

- Second actual shadow run `runtime-cc0-formula-shadow-final-neutral`:
  all four stages semantic/lineage pass and never install. Stage2 native count
  70,108/FNV393a6255875301ce, stage3 native count70,710/FNVd7f73cc519bb7a26.
- Stage2 all4,662 permitted roots/5,067 output corners affine attributes pass;
  maximum XZ residual1.903e-6 cm, linear RGBA1.11e-16, UV6.285e-9.
  Stage3 all453 roots/3,165 corners pass; XZ9.512e-7 cm, RGBA1.11e-16,
  UV1.497e-9. Source normal lengths unit1±3e-16. Proofs
  `runtime-cc0-formula-shadow-final-neutral/stage{2,3}-attribute-proof.json`.
- Independent Stage3 geometry: exact previous stage2 input bytes; 63,738
  exact roots, 1,484 remaining equivalent ≤1 micrometre (max0.135/0.116);
  seven previously separately proved exceptions unchanged (six protected
  source originals, root64053 microscopic coverage repair). All1,653
  original protected roots remain exact, no added unauthorized modifications.
  Stage3 actual 453 Rail-only roots (input453/output1055 faces), exact
  local correction against all33 frozen body samples + foam/shell/support/
  web left/right all0; actual raw outer lateral wall 3,545 points, minimum
  2.6665848574 cm, missing0, actual-source outer match5.18e-7 cm.
  See `cc0-ax26-stage3-native-python-root-comparison.json` and
  `cc0-ax26-stage3-actual-lower-rail-local-proof.json`.
- The normal explicit frozen diagnostic now pins all four actual native
  exact count/FNVs; generic original protection, exact initial source
  gate and all semantic checks unchanged. Shadow mode always returns false,
  never exposes the candidate. Normal mode still needs actual morph-aware
  UE neutral/left16/right16 skin/render proof; no continuous steering,
  ±66 range, six-point harness or product activation.
