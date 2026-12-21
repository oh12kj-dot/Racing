# Aoyama Ring close broadleaf canopy

The two 1024 ? 1024 PNGs are the original Poly Haven Jacaranda Tree leaf maps
by Rico Cilliers, renamed for Unreal import. Download the 1K **Leaves Diff** and
**Leaves Alpha** PNGs and save them as `T_AoyamaLeafDiffuse.png` and
`T_AoyamaLeafOpacity.png`. Two UV regions select compound fronds from the 1K
atlas. The fronds provide broadleaf detail for the existing venue tree shapes.
[Jacaranda Tree](https://polyhaven.com/a/jacaranda_tree)
? [Poly Haven asset license](https://polyhaven.com/license)
? [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)

Use `python tools/ue_build/run_ue_steps.py --glb-dir build/distribution/vehicles`
for the distribution build. The material stage imports both PNGs and creates
`M_AoyamaFrondCards` under `/Game/Spike/Materials/Aoyama`. To regenerate only
these assets, run `tools/ue_python/build_aoyama_leaf_cards.py` from the Unreal
Editor Python environment for this project. The distribution manifest checks
all three generated packages.

Launch both variants from the same build and with the same replay and camera
settings. The default uses cards when the material loads. Add
`-SimAppNoLeafCards` for the previous solid canopy. Include
`-SimAppLandscapeReport=<absolute path>` in both runs to collect triangle and
section counts. Compare the placement CSVs byte for byte and check car visibility
at the same frames, particularly when the camera pans across the woodland. Tree
anchors, roadside clearance thresholds and camera code are shared, while the
new silhouettes and masked coverage affect the view through the crown.

Each converted tree replaces 924 solid canopy triangles with 392 simplified
inner canopy triangles, 224 outer frond card triangles and 140 twig triangles,
a net reduction of 168 triangles. Half the frond cards are along the twigs and half
are at their tips. The inner canopy retains shade and density at broadcast
distances. Photo tonal detail is bounded by the existing broadleaf palette
in linear space. Cards share one additional section for the entire woodland
component, with a draw submission for each applicable pass. The two-sided masked
material uses two texture samples and includes masked shadows. Multiple
overlapping cards may add pixel shading and shadow-map cost. Measure GPU frame
timing, base pass and shadow cost over matched frames to determine the net effect.
