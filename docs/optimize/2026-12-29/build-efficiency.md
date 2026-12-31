# Build efficiency and project-only write scope (2026-12-29)

## Scope

User requested the three changes together: consistent AGENTS/CLAUDE rules,
Racing-owned reusable caches, and script-level reuse/cleanup. Implemented on
an isolated worktree from bef7f4b1. No game, driving/physics, UE Content,
Windows/UE global configuration, other worktree, dist or shortcut was changed.

## Behavior

- Worktree setup exposes only RACE_ path metadata. No generic UE, Cargo or
  TEMP setting is made permanently by the session script. Build wrappers
  temporarily apply workspace-local target, shared filesystem DDC
  (build/shared/ue-ddc), local UBA/user directory, unique logs and TEMP, and
  restore the prior process environment on success or failure. Existing global
  UE caches remain untouched. If direct manual UE launch is required, use the
  scoped helper and explicit filesystem DDC options.
- Default distribution build uses existing exact-manifest Content. A clean
  re-generation is an explicit -RegenerateAssets operation; existing
  content-lock and release checks still apply. Cargo remains per worktree and
  uses locked/offline incremental builds. No implicit global prune follows a
  build.
- Shipping NoMirror can reuse a previous, fully audited immutable output
  only for the same clean checkout/commit, source-key, actual matched
  Content manifest, local config, built DLL/lib, materialized audio inputs,
  and the fingerprinted installed toolchain. The full output byte manifest
  includes the matching debug symbols; missing or edited proof fails closed.
  The installed toolchain is a trusted installation, not a complete hash of
  every engine file. A manually changed toolchain requires -Fresh.
- Reflect receives the actual archive path from packaging, never the newest
  candidate by timestamp. If the installed immutable file set already matches,
  skip creating a duplicate rollback/mirror; smoke checks remain. Otherwise
  normal rollback/mirror with failure checks remains. Only the invocation's
  new GUID Shipping stage is removed on success; failed stages/evidence,
  existing archives/symbols, and unrelated sessions are kept.
- UE 5.8 can write unavoidable standard logs/cache/temporary markers via
  Windows KnownFolder/engine defaults. This is not a zero-external-write
  guarantee: all actual wrapper launches require per-run KJ approval via the
  explicit flag, and limited standard-path before/after observations and free
  space are recorded locally (no full external cache scan, no inferred file
  ownership). No permission was requested or consumed for this script task:
  no real UE launch.

## Focused evidence

On KJPC, Windows PowerShell 5.1 and Python 3:
- Script fixture suite: 13/13 PASS, 21.473 seconds. The real wrapper entry
  points were used for Plan and rejected real launches without permission.
  An isolated fake engine/UAT/gate fixture exercised a first package,
  same-input reuse (one UAT call rather than two), changed audio rebuild,
  Fresh rebuild, source/Content-lock handling, successful owned-stage removal,
  and restoration of a different project's environment inside the same shell.
  No real engine, Rust compiler, SAPI or ffmpeg was launched by these fixtures.
- Exact byte tests reject missing proof, changed source/input, same-size/
  same-mtime corruption, missing PDB/extra immutable outputs, wrong provenance,
  and newer unverified archives. Saved runtime settings/logs are ignored by
  the exact mirror comparison.
- New worktree fixture ran the actual creation script with local Git/junctions
  and confirmed central cache and worktree-local path metadata without
  modifying other-project UE/Cargo variables. Actual helper scope test confirms
  generic DDC/Cargo/TEMP values are restored and an originally unset variable
  is removed again.
- Actual installed toolchain read-only fingerprint test: 24 entries, 0.206 s;
  two MSVC 14.44 toolset candidates at 14.44.35207 folder version, including
  actual tool hashes. Installed UE's BaseEngine.ini and AutomationTool source
  confirm filesystem DDC override and uebp_LogFolder/FinalLogFolder.
- Inherited Codex PowerShell 7 module paths had shadowed Windows PowerShell
  5.1's Utility module; first full-path fixture found Get-FileHash absent.
  Diagnosed by listing the child process module versions and explicitly loaded
  the Utility manifest of the executing PSHOME. Subsequent end-to-end fixture
  passed. No settings change was needed.
- run_checks.py source-key/list and PowerShell parse gates are read-only.
  No full product/digest/performance re-run: no game or asset source changed.
  The existing check cache deliberately keys results on the check runner's
  hash, so this runner-script change does not pretend prior runner results
  are automatically identical.

At start: build 35.31/40GB, 0 FAIL; other sessions ongoing. Shared Content had
50 extra prototype files, so an actual incremental build would intentionally
stop on manifest drift until its own owner resolves that. The result here is
a tested orchestration implementation, not a measured production UE speed or
SSD-write reduction. A real package/tool launch needs separate approval and
matching Content; the first successful audited package seeds the reusable
archive. If a materialized bank/config changes while creating the package, no
reuse proof is published until inputs are stable.

No main/master modification, GitHub push, dist or Desktop reflection.

### 21:31 JST correction (KJ approved)

The original per-run approval described above is superseded: only unavoidable small UE standard logs, temporary traces and markers are permitted by default. All configurable outputs remain project-local. No global settings changed. Bounded external snapshots record unknown ownership; at build checkpoints positive observed file growth over 256 MiB stops further work, without deleting external files. No actual UE build or SSD reduction measurement was run.
