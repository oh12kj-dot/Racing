# APP1 G0: runs the RaceSpectator game mode with `-game` (no editor GUI), waits for it to
# exit by itself, and prints the exit code and the SIMAPP lines of the log.
param(
    [string]$EngineDir = "C:\Program Files\Epic Games\UE_5.8",
    [int]$TimeoutSec = 600
)

$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Uproject = Join-Path $Repo "ue\RaceSpectator.uproject"
$OutDir = Join-Path $Repo "target\app1"
New-Item -ItemType Directory -Force $OutDir | Out-Null
$Log = Join-Path $OutDir "g0_run.log"
if (Test-Path $Log) { Remove-Item $Log -Force }

$Exe = Join-Path $EngineDir "Engine\Binaries\Win64\UnrealEditor.exe"
$Map = "/Game/Spike/Maps/L_Spike?game=/Script/RaceSpectator.RaceSpectatorGameMode"
$ArgList = @("`"$Uproject`"", $Map, "-game", "-SimAppNoVenueWalls", "-windowed", "-ResX=1280", "-ResY=720",
    "-nosplash", "-log", "-unattended", "-abslog=`"$Log`"")

$P = Start-Process -FilePath $Exe -ArgumentList $ArgList -PassThru
if (-not $P.WaitForExit($TimeoutSec * 1000)) {
    Stop-Process -Id $P.Id -Force
    Write-Output "run timeout after $TimeoutSec s"
    exit 124
}
$Code = $P.ExitCode
Write-Output "run exit=$Code log=$Log"
if (Test-Path $Log) {
    Select-String -Path $Log -Pattern "SIMAPP" | ForEach-Object { $_.Line }
}
exit $Code
