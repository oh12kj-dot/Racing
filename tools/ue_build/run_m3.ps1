# APP1 M3: runs the app with a scripted sequence of playback operations (-SimAppScript, see
# RaceSpectatorGameMode::RunScript), waits for it to exit and prints the SIMAPP op/pose lines.
# Screenshots land in target/app1/m3_<name>.png. Pose hashes with the same play time must match.
param(
    [string]$EngineDir = "C:\Program Files\Epic Games\UE_5.8",
    [int]$TimeoutSec = 900,
    [int]$Seed = 1812594824,
    [string]$Script = ""
)

$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Uproject = Join-Path $Repo "ue\RaceSpectator.uproject"
$OutDir = Join-Path $Repo "target\app1"
New-Item -ItemType Directory -Force $OutDir | Out-Null
$Log = Join-Path $OutDir "m3_run.log"
if (Test-Path $Log) { Remove-Item $Log -Force }
Get-ChildItem $OutDir -Filter "m3_*.png" | Remove-Item -Force

if ($Script -eq "") {
    $Script = @(
        "waitframes:4200",
        "pause", "seek:30", "pose:t30_a", "shot:01_paused",
        "play", "speed:4", "wait:2", "shot:02_speed4",
        "speed:1", "seek:60", "key:Left", "shot:03_key_back10",
        "seek:120", "key:Left+shift", "shot:04_key_back60",
        "key:SpaceBar", "shot:05_key_pause", "key:SpaceBar",
        "key:Up", "key:Up", "shot:06_key_speed_up", "key:Down", "key:Down",
        "key:Right",
        "pause", "seek:30", "pose:t30_b", "play",
        "key:L", "wait:1", "shot:07_key_live",
        "waitframes:24000",
        "seek:0", "key:N", "wait:0.5", "shot:08_key_next_pass",
        "nextpass", "wait:0.5", "shot:09_next_pass_2",
        "key:Home", "pose:t0_home",
        "seekfinish:1", "wait:0.5", "shot:10_chequered",
        "live", "wait:1", "shot:11_final",
        "pause", "seek:30", "pose:t30_c",
        "quit"
    ) -join ";"
}

$Exe = Join-Path $EngineDir "Engine\Binaries\Win64\UnrealEditor.exe"
$Map = "/Game/Spike/Maps/L_Spike?game=/Script/RaceSpectator.RaceSpectatorGameMode"
$ArgList = @("`"$Uproject`"", $Map, "-game", "-SimAppNoVenueWalls", "-windowed", "-ResX=1920", "-ResY=1080",
    "-WinX=0", "-WinY=40", "-nosplash", "-log", "-unattended", "-SimAppSeed=$Seed",
    "-SimAppScript=`"$Script`"", "-abslog=`"$Log`"")

$P = Start-Process -FilePath $Exe -ArgumentList $ArgList -PassThru
if (-not $P.WaitForExit($TimeoutSec * 1000)) {
    Stop-Process -Id $P.Id -Force
    Write-Output "run timeout after $TimeoutSec s"
}
Write-Output "exit=$($P.ExitCode) log=$Log"
Select-String -Path $Log -Pattern "SIMAPP (op|pose|error|script|passes=|finish_frame|flag_frames|digest|nan|frames_hashed|frame_ms|playback race)" | ForEach-Object { $_.Line -replace '^.*SIMAPP ', '' }
Get-ChildItem $OutDir -Filter "m3_*.png" | ForEach-Object { "shot: $($_.Name) $($_.Length)" }
