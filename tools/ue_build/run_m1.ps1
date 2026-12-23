# APP1 M1: runs the real-time drive with `-game` at 1080p for -Seconds of race time, samples
# VRAM with nvidia-smi, records -VideoSec seconds of the window's client area with ffmpeg once
# playback starts, and prints the exit code, the SIMAPP lines and the VRAM peak.
# Capture uses Desktop Duplication (ddagrab): GDI capture (gdigrab) returns stale frames for the
# DX12 window. The client rect is read DPI-aware so it is in physical pixels.
param(
    [string]$EngineDir = "C:\Program Files\Epic Games\UE_5.8",
    [int]$Seconds = 180,
    [int]$VideoSec = 30,
    [int]$VideoDelaySec = 3,
    [int]$TimeoutSec = 900,
    # Render size. On a high-DPI desktop Windows stretches the window (150 %: 2880x1620 on
    # screen) but the viewport stays ResX x ResY (the SIMAPP "viewport=" line confirms it).
    [int]$ResX = 1920,
    [int]$ResY = 1080,
    [string]$ExecCmds = ""
)

$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Uproject = Join-Path $Repo "ue\RaceSpectator.uproject"
$OutDir = Join-Path $Repo "target\app1"
New-Item -ItemType Directory -Force $OutDir | Out-Null
$Log = Join-Path $OutDir "m1_run.log"
$VramCsv = Join-Path $OutDir "m1_vram.csv"
$Video = Join-Path $OutDir "m1_video.mp4"
foreach ($F in @($Log, $VramCsv, $Video)) { if (Test-Path $F) { Remove-Item $F -Force } }

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class RsWin {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
}
"@
[void][RsWin]::SetProcessDPIAware()

$Exe = Join-Path $EngineDir "Engine\Binaries\Win64\UnrealEditor.exe"
$Map = "/Game/Spike/Maps/L_Spike?game=/Script/RaceSpectator.RaceSpectatorGameMode"
$ArgList = @("`"$Uproject`"", $Map, "-game", "-SimAppNoVenueWalls", "-windowed", "-ResX=$ResX", "-ResY=$ResY",
    "-WinX=0", "-WinY=40", "-nosplash", "-log", "-unattended", "-SimAppSeconds=$Seconds", "-abslog=`"$Log`"")
if ($ExecCmds -ne "") { $ArgList += "-ExecCmds=`"$ExecCmds`"" }

$Baseline = (& nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits | Select-Object -First 1).Trim()
$Smi = Start-Process -FilePath "nvidia-smi" -ArgumentList @("--query-gpu=timestamp,memory.used", "--format=csv,noheader,nounits", "-lms", "500") -RedirectStandardOutput $VramCsv -PassThru -WindowStyle Hidden

$P = Start-Process -FilePath $Exe -ArgumentList $ArgList -PassThru
$Deadline = (Get-Date).AddSeconds($TimeoutSec)
$Recorded = $false
while (-not $P.HasExited -and (Get-Date) -lt $Deadline) {
    Start-Sleep -Milliseconds 500
    if (-not $Recorded -and (Test-Path $Log) -and (Select-String -Path $Log -Pattern "SIMAPP playback start" -Quiet)) {
        Start-Sleep -Seconds $VideoDelaySec
        $P.Refresh()
        $H = $P.MainWindowHandle
        $R = New-Object RsWin+RECT
        $Pt = New-Object RsWin+POINT
        if ($H -ne [IntPtr]::Zero -and [RsWin]::GetClientRect($H, [ref]$R) -and [RsWin]::ClientToScreen($H, [ref]$Pt)) {
            $W = ($R.R - $R.L) - (($R.R - $R.L) % 2)
            $Hh = ($R.B - $R.T) - (($R.B - $R.T) % 2)
            $Src = "ddagrab=output_idx=0:framerate=30:offset_x=$($Pt.X):offset_y=$($Pt.Y):video_size=$($W)x$($Hh):draw_mouse=0,hwdownload,format=bgra"
            & ffmpeg -hide_banner -loglevel error -y -f lavfi -i $Src -t $VideoSec -vf scale=$($ResX):$($ResY) -c:v libx264 -preset veryfast -crf 20 -pix_fmt yuv420p "$Video"
            Write-Output "video: $Video client=$($W)x$($Hh) at $($Pt.X),$($Pt.Y)"
        } else {
            Write-Output "video: no window handle"
        }
        $Recorded = $true
    }
}
if (-not $P.HasExited) {
    Stop-Process -Id $P.Id -Force
    Write-Output "run timeout after $TimeoutSec s"
}
$P.WaitForExit()
$Code = $P.ExitCode
Stop-Process -Id $Smi.Id -Force -ErrorAction SilentlyContinue

$Peak = 0
if (Test-Path $VramCsv) {
    foreach ($Line in Get-Content $VramCsv) {
        $Parts = $Line.Split(",")
        if ($Parts.Count -ge 2) { $V = [int]$Parts[1].Trim(); if ($V -gt $Peak) { $Peak = $V } }
    }
}
Write-Output "run exit=$Code log=$Log"
Write-Output "vram_mib baseline=$Baseline peak=$Peak csv=$VramCsv"
if (Test-Path $Log) {
    Select-String -Path $Log -Pattern "SIMAPP" | ForEach-Object { $_.Line }
}
exit $Code
