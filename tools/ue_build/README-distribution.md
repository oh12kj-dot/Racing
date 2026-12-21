# Windows distribution build

From a clean worktree use PowerShell:

```powershell
py -m pip install numpy pillow
powershell -ExecutionPolicy Bypass -File tools/ue_build/build_dist.ps1 -NoMirror
```

Requires UE 5.8 (installed editor and Win64 toolchain), Rust from the checked-in
`rust-toolchain.toml`, Python 3.10+, and the Store Blender launcher understood by
`tools/blender/blender_env.py`. Specify `-EngineDir` and `-CompilerVersion` for
another matching installation (defaults: UE 5.8 and MSVC 14.44.35227). `-NoMirror`
builds a fresh archive under `target/app1/package_Shipping_<id>/Windows`
without mirroring to `dist/RaceSpectator` or touching a desktop shortcut.
Use a separate worktree if the prepared editor project must be preserved;
without `-SkipImport` this recipe regenerates `ue/Content`, including both race maps.

`tools/ue_build/distribution.json` is the release manifest for the required
runtime inputs, maps, per-family mesh parts and material packages/generators.
The standard startup map is `L_Expanded`: 24 numbered cars of five model
families (Crest 4, Flare 4, Ridge 8, Mesa 4 and Ion 4). `L_Spike` remains a
three-family diagnostic map. Match `ue/Config/DefaultEngine.ini` and
`DefaultGame.ini` to the manifest when changing maps; preflight rejects drift.

The normal sequence is:

1. Validate tracked simulation/audio inputs and the project cook/default map.
2. Generate all five GLBs from their individual GT3 specs, check the GLB header,
   wheelbase/parts/summary.
3. Build the Rust DLL and editor C++ module; one NullRHI commandlet imports the
   base cars, builds the scene, adds Mesa/Ion to a distinct race map, applies
   the wheelhouse/openings finish and regenerates the shipped weather, surface,
   cabin, race-number and effect materials including `M_DustPuff`. The commandlet
   checks each numbered car's family and referenced parts, and actually loads
   all manifest assets before trying to cook.
4. Build/cook/package Windows Shipping in a new stage/archive. Verify packaged
   loose simulation files against their source SHA-256 and inspect Pak/IoStore
   memberships before any mirror. The English speech bank is generated
   locally (not from the git tree), but a Shipping package requires it: the
   archive must carry a complete bilingual bank of an accepted size, or the
   package is refused; see README-speech.md. No reference media is required or
   bundled.

Intermediate-only, non-publishing checks (`py` is the Windows launcher that
build_dist.ps1 also prefers; a bare `python` can hit the Microsoft Store stub):

```powershell
py tools/ue_build/distribution.py preflight
py tools/ue_build/distribution.py generate
py tools/ue_build/run_ue_steps.py --glb-dir build/distribution/vehicles
py tools/ue_build/distribution.py content
py tools/ue_build/distribution.py package --archive <Windows-folder> --unrealpak "<EngineDir>/Engine/Binaries/Win64/UnrealPak.exe"
```

`-SkipBlender` still rejects absent or invalid generated GLBs. `-SkipImport`
reuses existing level/meshes; it still rebuilds material generators and checks
all 24 actors/mesh families plus the required assets. It is not a clean-build
substitute. Generated content, staging directories, Blender timestamps and
Unreal package file hashes are not committed; separate clean builds must have
the same required data and asset membership, not identical timestamped binaries.
