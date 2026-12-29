# APP1: builds the RaceSpectator C++ module from the command line (no editor GUI).
# Usage: powershell -ExecutionPolicy Bypass -File tools/ue_build/build_app.ps1 [-Target RaceSpectatorEditor] [-ExtraArgs "-CompilerVersion=14.44"]
# Prerequisite: cargo build --release -p sim-ffi   (sim_ffi.dll / sim_ffi.dll.lib)
param(
    [string]$Target = "RaceSpectatorEditor",
    [string]$Config = "Development",
    [string]$EngineDir = "C:\Program Files\Epic Games\UE_5.8",
    [string]$ExtraArgs = "",
    [switch]$AllowStandardUeExternalFiles,
    [switch]$Plan
)

$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Uproject = Join-Path $Repo "ue\RaceSpectator.uproject"
. (Join-Path $PSScriptRoot "build_environment.ps1")
$Paths = Get-RacingBuildPaths $Repo (Get-RacingRunName "ubt")
if ($Plan) { $Paths | ConvertTo-Json; exit 0 }
Assert-RacingUePermission ([bool]$AllowStandardUeExternalFiles)
$PreviousEnvironment = Save-RacingBuildEnvironment
try {
Initialize-RacingBuildEnvironment $Paths
$Log = Join-Path $Paths.RunRoot "g0_build.log"

$Dll = Join-Path $Repo "target\release\sim_ffi.dll.lib"
if (-not (Test-Path $Dll)) {
    Write-Error "missing $Dll - run: cargo build --release -p sim-ffi"
    exit 2
}

$BuildBat = Join-Path $EngineDir "Engine\Build\BatchFiles\Build.bat"
$ArgList = @($Target, "Win64", $Config, "-Project=$Uproject", "-WaitMutex", "-NoHotReloadFromIDE", "-UBARootDir=$($Paths.Uba)", "-Log=$(Join-Path $Paths.RunRoot 'UBT.log')")
if ($ExtraArgs -ne "") {
    if ($ExtraArgs -match '(?i)(?:^|\s)-(?:Log|UBARootDir|XmlConfigCache|Clean|Project)(?:=|\s|$)') {
        throw 'ExtraArgs may not override the project/cache/log paths or request a clean build'
    }
    $ArgList += $ExtraArgs.Split(" ")
}

Write-RacingExternalFootprint $Paths 'before' $EngineDir
try {
"build: $BuildBat $($ArgList -join ' ')" | Out-File -Encoding utf8 $Log
# Pipe through Out-File so the whole log stays UTF-8 (PS 5.1 `>>` appends UTF-16).
& $BuildBat @ArgList | Out-File -Encoding utf8 -Append $Log
$Code = $LASTEXITCODE
"exit=$Code" | Out-File -Encoding utf8 -Append $Log
Write-Output "build exit=$Code log=$Log"
exit $Code
} finally { Write-RacingExternalFootprint $Paths "after" $EngineDir }
} finally { Restore-RacingBuildEnvironment $PreviousEnvironment }
