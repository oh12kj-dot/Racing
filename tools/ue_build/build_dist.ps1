# Canonical Windows incremental distribution build. Regenerate assets only on request.
# See README-distribution.md for tools, intermediate and verification commands.
param(
    [switch]$RegenerateAssets,
    [switch]$SkipBlender,
    [switch]$SkipImport,
    [switch]$NoMirror,
    [string]$CompilerVersion = "14.44.35227",
    [string]$EngineDir = "C:\Program Files\Epic Games\UE_5.8",
    [switch]$Fresh,
    [switch]$AllowStandardUeExternalFiles,
    [switch]$Plan
)

$ErrorActionPreference = "Stop"
$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
. (Join-Path $PSScriptRoot "build_environment.ps1")
$Paths = Get-RacingBuildPaths $Repo (Get-RacingRunName "dist")
$Regenerate = $RegenerateAssets -or $SkipBlender -or $SkipImport
if ($Plan) {
    [pscustomobject]@{Paths=$Paths;RegenerateAssets=$Regenerate;ReuseVerified=($NoMirror -and -not $Fresh);ExternalUeApprovalRequired=$false} | ConvertTo-Json -Depth 5
    exit 0
}
$PreviousEnvironment = Save-RacingBuildEnvironment
Push-Location $Repo
try {
Initialize-RacingBuildEnvironment $Paths
Write-RacingExternalFootprint $Paths 'before' $EngineDir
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
if ($Regenerate) {
    # Explicit asset-generation workflow, preserving the existing content lock
    # enforced by distribution.py/run_ue_steps.py.
    $Gen = @("tools/ue_build/distribution.py", "generate")
    if ($SkipBlender) { $Gen += "--skip" }
    Step "Blender generation/manifest validation" {
        & $Python -B @Gen
    }
} else {
    Step "incremental content identity (no asset regeneration)" {
        & $Python -I -B tools/ue_build/check_content.py --list 5
    }
    Step "existing editor asset preflight" {
        & $Python -B tools/ue_build/distribution.py content
    }
}
Step "cargo build sim-ffi (incremental worktree-local target)" {
    cargo build --release --locked --offline -p sim-ffi
}
# A matching editor module is required to load/cook the project.
Step "build editor module (incremental)" {
    & (Join-Path $PSScriptRoot "build_app.ps1") -EngineDir $EngineDir -ExtraArgs "-CompilerVersion=$CompilerVersion" -AllowStandardUeExternalFiles:$AllowStandardUeExternalFiles
}
Assert-RacingExternalBudget $Paths "editor-build-complete" $EngineDir
# build_app sets its own per-invocation environment; restore this run's paths.
Initialize-RacingBuildEnvironment $Paths
if ($Regenerate) {
    $Editor = Join-Path $EngineDir "Engine/Binaries/Win64/UnrealEditor-Cmd.exe"
    $env:UE_CMD = $Editor
    $StepArgs = @("tools/ue_build/run_ue_steps.py","--allow-standard-ue-external-files")
    if ($SkipImport) { $StepArgs += "--skip-import" }
    Step "build and check the editable expanded race grid" {
        & $Python -B @StepArgs
    }
}
Assert-RacingExternalBudget $Paths "pre-package" $EngineDir
Step "package and audit Shipping before mirroring (reuse verified same inputs)" {
    & (Join-Path $PSScriptRoot "package_app.ps1") -Config Shipping -EngineDir $EngineDir -CompilerVersion $CompilerVersion -NoMirror:$NoMirror -Fresh:$Fresh -AllowStandardUeExternalFiles:$AllowStandardUeExternalFiles
}
# package_app removes only the unique stage made by this invocation after
# success. No implicit prune of other sessions' dist/worktree outputs.
Write-Output "Review retention separately with tools/clean_workspaces.py inventory; do not automatically prune other sessions."
Write-Output "build_dist: OK"
} finally {
    try { if (Test-Path -LiteralPath $Paths.RunRoot) { Write-RacingExternalFootprint $Paths "after" $EngineDir } }
    catch { Write-Warning "Could not record final build footprint: $_" }
    finally {
        Restore-RacingBuildEnvironment $PreviousEnvironment
        Pop-Location
    }
}
