# APP1 M5: runs the PACKAGED app (target/app1/package_Development, from package_app.ps1 -Config Development) through a whole 5-lap
# race at x1, records the window with ffmpeg (ddagrab), samples VRAM with nvidia-smi and prints the
# SIMAPP evidence (digest, frame times, director). Same flow as run_m4.ps1 / run_m1.ps1.
# -Stub launches RaceSpectator.exe (the launcher a user double-clicks) instead of the real
# binary; the launcher starts a child process, so the window/exit code are then not tracked.
param(
    [int]$Seed = 1812594824,
    [double]$PlayUntil = 425,
    [int]$VideoSec = 440,
    [int]$TimeoutSec = 1200,
    [string]$Script = "",
    [string]$Tag = "m5",
    [switch]$Stub,
    [switch]$NoSeed,
    [string]$ExtraArgs = ""
)

$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$OutDir = Join-Path $Repo "target\app1"
$Pkg = Join-Path $OutDir "package_Development\Windows"
$Log = Join-Path $OutDir "$($Tag)_run.log"
$Video = Join-Path $OutDir "$($Tag)_video.mp4"
$VramCsv = Join-Path $OutDir "$($Tag)_vram.csv"
foreach ($F in @($Log, $Video, $VramCsv)) { if (Test-Path $F) { Remove-Item $F -Force } }
if ($Script -eq "") { $Script = "waitplay:$PlayUntil;quit" }

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class RsWin5 {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
}
"@
[void][RsWin5]::SetProcessDPIAware()

$Exe = if ($Stub) { Join-Path $Pkg "RaceSpectator.exe" } else { Join-Path $Pkg "RaceSpectator\Binaries\Win64\RaceSpectator.exe" }
if (-not (Test-Path $Exe)) { Write-Error "missing $Exe - run package_app.ps1"; exit 2 }
$ArgList = @("-SimAppNoVenueWalls", "-windowed", "-ResX=1920", "-ResY=1080", "-WinX=0", "-WinY=40", "-log", "-unattended",
    "-SimAppOut=`"$OutDir`"", "-SimAppScript=`"$Script`"", "-abslog=`"$Log`"")
if (-not $NoSeed) { $ArgList += "-SimAppSeed=$Seed" }
if ($ExtraArgs -ne "") { $ArgList += $ExtraArgs.Split(" ") }

$Baseline = (& nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits | Select-Object -First 1).Trim()
$Smi = Start-Process -FilePath "nvidia-smi" -ArgumentList @("--query-gpu=timestamp,memory.used", "--format=csv,noheader,nounits", "-lms", "500") -RedirectStandardOutput $VramCsv -PassThru -WindowStyle Hidden
$P = Start-Process -FilePath $Exe -ArgumentList $ArgList -PassThru
$Deadline = (Get-Date).AddSeconds($TimeoutSec)
$Recorded = $false
$Done = { if ($Stub) { (Test-Path $Log) -and (Select-String -Path $Log -Pattern "SIMAPP (digest|exit|error)" -Quiet) -and -not (Get-Process RaceSpectator -ErrorAction SilentlyContinue) } else { $P.HasExited } }
while (-not (& $Done) -and (Get-Date) -lt $Deadline) {
    Start-Sleep -Milliseconds 500
    if (-not $Recorded -and $VideoSec -gt 0 -and (Test-Path $Log) -and (Select-String -Path $Log -Pattern "SIMAPP playback start" -Quiet)) {
        $Win = if ($Stub) { Get-Process RaceSpectator -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero } | Select-Object -First 1 } else { $P.Refresh(); $P }
        $H = if ($Win) { $Win.MainWindowHandle } else { [IntPtr]::Zero }
        $R = New-Object RsWin5+RECT
        $Pt = New-Object RsWin5+POINT
        if ($H -ne [IntPtr]::Zero -and [RsWin5]::GetClientRect($H, [ref]$R) -and [RsWin5]::ClientToScreen($H, [ref]$Pt)) {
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
if (-not (& $Done)) {
    Get-Process RaceSpectator -ErrorAction SilentlyContinue | Stop-Process -Force
    Write-Output "run timeout after $TimeoutSec s"
}
if (-not $Stub) { $P.WaitForExit(); Write-Output "exit=$($P.ExitCode) log=$Log" } else { Start-Sleep -Seconds 2; Write-Output "stub run finished log=$Log" }
if ($Ff -and -not $Ff.HasExited) { $Ff.WaitForExit(60000) | Out-Null; if (-not $Ff.HasExited) { Stop-Process -Id $Ff.Id -Force } }
Stop-Process -Id $Smi.Id -Force -ErrorAction SilentlyContinue
$Peak = 0
if (Test-Path $VramCsv) {
    foreach ($Line in Get-Content $VramCsv) {
        $Parts = $Line.Split(",")
        if ($Parts.Count -ge 2) { $V = [int]$Parts[1].Trim(); if ($V -gt $Peak) { $Peak = $V } }
    }
}
Write-Output "vram_mib baseline=$Baseline peak=$Peak delta=$($Peak - [int]$Baseline) csv=$VramCsv"
Select-String -Path $Log -Pattern "SIMAPP (pass_cover|director|error|track|rigs|digest|nan|frames_hashed|frame_ms|playback race|passes=|finish_frame|op shot|seed|setup)" | ForEach-Object { $_.Line -replace '^.*SIMAPP ', '' }
if (Test-Path $Video) { "video bytes: $((Get-Item $Video).Length)" }
