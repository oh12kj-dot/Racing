# Windows distribution build

From a clean worktree use PowerShell:

```powershell
# Inspect the intended project-local paths, without building:
powershell -ExecutionPolicy Bypass -File tools/ue_build/build_dist.ps1 -NoMirror -Plan
# Normal incremental build (small unavoidable standard UE files allowed):
powershell -ExecutionPolicy Bypass -File tools/ue_build/build_dist.ps1 -NoMirror
```

Requires UE 5.8 (installed editor and Win64 toolchain), Rust from the checked-in
`rust-toolchain.toml`, Python 3.10+, and the Store Blender launcher understood by
`tools/blender/blender_env.py`. Specify `-EngineDir` and `-CompilerVersion` for
another matching installation (defaults: UE 5.8 and MSVC 14.44.35227). `-NoMirror`
builds a fresh archive under `target/app1/package_Shipping_<id>/Windows`
without mirroring to `dist/RaceSpectator` or touching a desktop shortcut.
The default is incremental: use the existing `ue/Content` only when the
actual bytes match the manifest, and keep Rust/UE intermediate caches.
If an intentional asset rebuild is needed, explicitly pass `-RegenerateAssets`
(with the existing shared-content lock, or a private worktree copy).
`-SkipBlender` / `-SkipImport` are modifiers of that explicit asset-generation
workflow; supplying either also selects it. They never silently regenerate
assets during the ordinary incremental path.

`tools/ue_build/distribution.json` is the release manifest for the required
runtime inputs, maps, per-family mesh parts and material packages/generators.
The standard startup map is `L_Expanded`: 24 numbered cars of five model
families (Crest 4, Flare 4, Ridge 8, Mesa 4 and Ion 4). `L_Spike` remains a
three-family diagnostic map. Match `ue/Config/DefaultEngine.ini` and
`DefaultGame.ini` to the manifest when changing maps; preflight rejects drift.

### Incremental path (normal)

1. Preflight tracked runtime inputs and verify the actual existing Content
   against the complete manifest (refuse drift).
2. Cargo builds the changed Rust inputs with its worktree-local target and
   `--locked --offline`; UBT uses its existing worktree intermediates.
3. Package only when required for assets/config or distribution. For isolated
   short C++/Rust QA use the existing `run_checks.py --changed` path; it uses
   the last proved cooked package, not a new Shipping cook. UBT runs under the same scoped environment.
4. Shipping `-NoMirror` checks for an already audited archive with the same
   clean source commit/source-key, exact Content manifest, built DLL/lib,
   actual speech/PA inputs and fingerprinted installed toolchain. Its
   `REUSE_MANIFEST.json` was written only after the release package gate
   passed. Verify every immutable archived file including symbols by SHA-256.
   The installed UE/SDK/toolchain are trusted installations (version and
   critical binaries/config are fingerprinted, not every byte of the installed
   engine). After a manual engine/toolchain modification, use a fresh build.
   Missing/changed proof causes an ordinary full package; `-Fresh` bypasses
   reuse on purpose. Direct mirroring never bypasses the normal package gate.
   Reuse returns `PACKAGE_ARCHIVE=<exact path>`, not "newest archive".
5. `reflect_to_desktop.ps1` uses release-trunk and that exact archive. The
   normal smoke checks still run. An identical immutable installed package
   needs no new rollback copy or mirror; otherwise existing rollback/mirror
   and smoke checks apply. The unique newly generated Shipping stage is
   deleted after success. Keep verified archives/symbols and useful caches;
   do not automatically prune another session's files.

The wrappers pin DDC, UBA, TEMP, UAT/UBT logs, and the UE user directory under
Racing (see [worktrees.md](../../docs/worktrees.md)) only during the invocation,
restoring the process environment on both success and failure. No Machine/User
environment variables or UE global settings are changed. `-Plan` shows these
locations without launching UE. UE 5.8 may still write standard files via a
Windows KnownFolder, or temporary engine markers; this is *not* a universal
external-write guarantee. Small unavoidable standard logs, traces and markers
are permitted without per-run approval. The old flag remains accepted for
compatibility only. Before/after bounded standard-path snapshots and free
space are saved with run logs. At checkpoints, positive observed file growth
over 256 MiB stops further build steps. Changes to unmeasured directories are
reported, not attributed or deleted; the monitor does not recursively scan
external caches or prove all writes. DDC, large caches and custom outputs
remain inside Racing.

### Explicit asset regeneration

The full sequence is:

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
# Commandlet generation uses build_dist.ps1 -RegenerateAssets (scoped env + KJ permission).
# Direct run_ue_steps.py requires that scoped environment and the matching explicit approval.
py tools/ue_build/distribution.py content
py tools/ue_build/distribution.py package --archive <Windows-folder> --unrealpak "<EngineDir>/Engine/Binaries/Win64/UnrealPak.exe"
```

`-SkipBlender` still rejects absent or invalid generated GLBs. `-SkipImport`
reuses existing level/meshes; it still rebuilds material generators and checks
all 24 actors/mesh families plus the required assets. It is not a clean-build
substitute. Generated content, staging directories, Blender timestamps and
Unreal package file hashes are not committed; separate clean builds must have
the same required data and asset membership, not identical timestamped binaries.
