# Distribution build, single entry point (ue/ tree only; no separated copy tree).
#
# Usage: powershell -ExecutionPolicy Bypass -File tools/ue_build/build_dist.ps1 [-SkipBlender] [-SkipImport]
#
# Steps (each must succeed before the next runs):
#   1. cargo build --release -p sim-ffi
#   2. Blender: generate the 3 grid variants (crest/flare/ridge) -> build/vehicles/*.glb
#   3. UE headless: import_vehicle.py --grid -> build_scene.py -> sync_vehicle_parts.py
#      -> tune_grid_materials.py   (tools/ue_build/run_ue_steps.py, summary-JSON judged)
#   4. package_app.ps1 -Config Shipping  -> dist/RaceSpectator
#
# Prerequisites: UE 5.8 + Win64 C++ toolchain, Rust 1.95.0 (rust-toolchain.toml),
# Python 3.10, Store Blender 5.2.1 LTS. See tools/ue_build/package_app.ps1 header.
# Note: some UE-side scripts still contain the repo absolute path
# (C:/AI/App_Dev/Racing); a clone at another path needs those adjusted first.
param(
    [switch]$SkipBlender,
    [switch]$SkipImport
)

$ErrorActionPreference = "Stop"
$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $Repo

function Step([string]$Label, [scriptblock]$Body) {
    Write-Output "== $Label"
    & $Body
    if ($LASTEXITCODE -ne 0) {
        Write-Error "FAILED: $Label (exit=$LASTEXITCODE)"
        exit $LASTEXITCODE
    }
}

Step "cargo build sim-ffi" {
    cargo build --release -p sim-ffi
}

if (-not $SkipBlender) {
    foreach ($Variant in @("crest", "flare", "ridge")) {
        Step "blender generate $Variant" {
            python tools/blender/generate.py --spec assets/vehicles/gt_proto_a.spec.json --variant $Variant
        }
    }
}

$StepArgs = @("tools/ue_build/run_ue_steps.py")
if ($SkipImport) { $StepArgs += "--skip-import" }
Step "UE steps (import/build_scene/sync/tune)" {
    python @StepArgs
}

Step "package Shipping -> dist/RaceSpectator" {
    & (Join-Path $PSScriptRoot "package_app.ps1") -Config Shipping
}

Write-Output "build_dist: OK -> dist/RaceSpectator/RaceSpectator.exe"
