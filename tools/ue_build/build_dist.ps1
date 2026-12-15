# Canonical Windows build. Material/model/runtime input manifest: distribution.json.
# See README-distribution.md for tools, intermediate and verification commands.
param(
    [switch]$SkipBlender,
    [switch]$SkipImport,
    [switch]$NoMirror,
    [string]$CompilerVersion = "14.44.35227",
    [string]$EngineDir = "C:\Program Files\Epic Games\UE_5.8"
)

$ErrorActionPreference = "Stop"
$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $Repo
# Python selection (2026-12-15): bare `python` may resolve to the WindowsApps
# stub (exit 9009) after a per-user Python upgrade. Prefer the `py` launcher
# then, but keep `python` inside an activated venv (e.g. the speech env).
$Python = "python"
if (-not $env:VIRTUAL_ENV) {
    $PyCmd = Get-Command py -ErrorAction SilentlyContinue
    $PyReal = Get-Command python -ErrorAction SilentlyContinue
    if ($PyCmd) {
        if (-not $PyReal) { $Python = "py" }
        elseif ($PyReal.Source -like "*\WindowsApps\*") { $Python = "py" }
    }
}
Write-Output "python launcher: $Python"

function Step([string]$Label, [scriptblock]$Body) {
    Write-Output "== $Label"
    & $Body
    if ($LASTEXITCODE -ne 0) {
        Write-Error "FAILED: $Label (exit=$LASTEXITCODE)"
        exit $LASTEXITCODE
    }
}

Step "distribution input preflight" {
    & $Python tools/ue_build/distribution.py preflight
}
$Gen = @("tools/ue_build/distribution.py", "generate")
if ($SkipBlender) { $Gen += "--skip" }
Step "Blender generation/manifest validation" {
    & $Python @Gen
}
Step "cargo build sim-ffi" {
    cargo build --release -p sim-ffi
}
# A clean editor target must exist before UnrealEditor-Cmd loads our C++ project.
Step "build editor module" {
    & (Join-Path $PSScriptRoot "build_app.ps1") -EngineDir $EngineDir -ExtraArgs "-CompilerVersion=$CompilerVersion"
}
$Editor = Join-Path $EngineDir "Engine/Binaries/Win64/UnrealEditor-Cmd.exe"
$env:UE_CMD = $Editor
$StepArgs = @("tools/ue_build/run_ue_steps.py")
if ($SkipImport) { $StepArgs += "--skip-import" }
Step "build and check the editable expanded race grid" {
    & $Python @StepArgs
}
Step "package and audit Shipping before mirroring" {
    & (Join-Path $PSScriptRoot "package_app.ps1") -Config Shipping -EngineDir $EngineDir -CompilerVersion $CompilerVersion -NoMirror:$NoMirror
}
# Retention enforcement (docs/retention.md): prune stale hand-mirrored dist dirs.
# Canonical output dist/RaceSpectator and the pinned shortcut/rollback dirs are
# kept by the tool; the 6h grace protects same-day QA candidates. A prune failure
# must not fail a verified build, so this warns instead of using Step.
try {
    & $Python -I tools/clean_workspaces.py prune-dist --apply --grace-hours 6
    if ($LASTEXITCODE -ne 0) { Write-Warning "retention prune-dist exited $LASTEXITCODE (build itself is OK)" }
} catch { Write-Warning "retention prune-dist skipped: $_" }

Write-Output "build_dist: OK"
