# APP1 M4: plays a whole 5-lap race at x1 under the automatic director, records the window with
# ffmpeg (ddagrab, as run_m1.ps1) and prints the director evidence: every cut with its reason and
# the shot it ended, per-pass coverage and the summary line (short cuts, pass coverage).
param(
    [string]$EngineDir = "C:\Program Files\Epic Games\UE_5.8",
    [int]$Seed = 1812594824,
    [double]$PlayUntil = 425,
    [int]$VideoSec = 440,
    [int]$TimeoutSec = 1200,
    [string]$Script = "",
    [string]$Director = "",   # v0 | v1 (default v1, docs/director-v1.md)
    [switch]$SelfTest         # -SimAppDirectorTest: the director v1 scripted checks only
)

$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Uproject = Join-Path $Repo "ue\RaceSpectator.uproject"
$OutDir = Join-Path $Repo "target\app1"
New-Item -ItemType Directory -Force $OutDir | Out-Null
$Log = Join-Path $OutDir "m4_run.log"
$Video = Join-Path $OutDir "m4_video.mp4"
foreach ($F in @($Log, $Video)) { if (Test-Path $F) { Remove-Item $F -Force } }
if ($Script -eq "") { $Script = "waitplay:$PlayUntil;quit" }

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class RsWin4 {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
}
"@
[void][RsWin4]::SetProcessDPIAware()

$Exe = Join-Path $EngineDir "Engine\Binaries\Win64\UnrealEditor.exe"
$Map = "/Game/Spike/Maps/L_Spike?game=/Script/RaceSpectator.RaceSpectatorGameMode"
$ArgList = @("`"$Uproject`"", $Map, "-game", "-SimAppNoVenueWalls", "-windowed", "-ResX=1920", "-ResY=1080",
    "-WinX=0", "-WinY=40", "-nosplash", "-log", "-unattended", "-SimAppSeed=$Seed",
    "-SimAppScript=`"$Script`"", "-abslog=`"$Log`"")
if ($Director -ne "") { $ArgList += "-SimAppDirector=$Director" }
if ($SelfTest) { $ArgList += "-SimAppDirectorTest" }

$P = Start-Process -FilePath $Exe -ArgumentList $ArgList -PassThru
$Deadline = (Get-Date).AddSeconds($TimeoutSec)
$Recorded = $false
while (-not $P.HasExited -and (Get-Date) -lt $Deadline) {
    Start-Sleep -Milliseconds 500
    if (-not $Recorded -and $VideoSec -gt 0 -and (Test-Path $Log) -and (Select-String -Path $Log -Pattern "SIMAPP playback start" -Quiet)) {
        $P.Refresh()
        $H = $P.MainWindowHandle
        $R = New-Object RsWin4+RECT
        $Pt = New-Object RsWin4+POINT
        if ($H -ne [IntPtr]::Zero -and [RsWin4]::GetClientRect($H, [ref]$R) -and [RsWin4]::ClientToScreen($H, [ref]$Pt)) {
            $W = ($R.R - $R.L) - (($R.R - $R.L) % 2)
            $Hh = ($R.B - $R.T) - (($R.B - $R.T) % 2)
            $Src = "ddagrab=output_idx=0:framerate=30:offset_x=$($Pt.X):offset_y=$($Pt.Y):video_size=$($W)x$($Hh):draw_mouse=0,hwdownload,format=bgra"
            $Ff = Start-Process -FilePath "ffmpeg" -ArgumentList @("-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", $Src,
                "-t", $VideoSec, "-vf", "scale=1920:1080", "-c:v", "libx264", "-preset", "veryfast", "-crf", "24", "-pix_fmt", "yuv420p", "`"$Video`"") -PassThru -WindowStyle Hidden
            Write-Output "video: $Video client=$($W)x$($Hh)"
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
if ($Ff -and -not $Ff.HasExited) { $Ff.WaitForExit(60000) | Out-Null; if (-not $Ff.HasExited) { Stop-Process -Id $Ff.Id -Force } }
Write-Output "exit=$($P.ExitCode) log=$Log"
Select-String -Path $Log -Pattern "SIMAPP (cut|pass_cover|director|director_air|director_test|director_version|incident|incident_kinds|incident_ref|error|track|rigs|digest|nan|frames_hashed|frame_ms|playback race|passes=|finish_frame)" | ForEach-Object { $_.Line -replace '^.*SIMAPP ', '' }
if (Test-Path $Video) { "video bytes: $((Get-Item $Video).Length)" }
