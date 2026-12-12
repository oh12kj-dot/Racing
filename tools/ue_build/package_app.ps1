# APP1 M5: packages RaceSpectator for Win64 from the command line (no editor GUI).
# Usage: powershell -ExecutionPolicy Bypass -File tools/ue_build/package_app.ps1
# Prerequisites (from a fresh clone, in this order; ue/Content is not in git):
#   0. UE 5.8 at -EngineDir (default C:\Program Files\Epic Games\UE_5.8) with the Win64 C++
#      toolchain (Visual Studio 2026 / MSVC 14.44), Rust (cargo), Python 3.10, Store Blender.
#   1. python tools/blender/generate.py --spec assets/vehicles/gt_proto_a.spec.json
#        -> build/vehicles/gt_proto_a.glb (Blender via blender-launcher; see tools/blender/README.md)
#   2. tools/ue_python/import_vehicle.py, then tools/ue_python/build_scene.py, each run headless
#        through tools/ue_python/ue_env.py run_ue_python (UnrealEditor-Cmd -run=pythonscript;
#        see tools/ue_python/README.md) -> ue/Content/Spike (L_Spike, M_VehicleMaster, the cars)
#   3. cargo build --release -p sim-ffi   (sim_ffi.dll / sim_ffi.dll.lib; rebuild after any sim
#        change, this script packages whatever DLL is in target/release)
#   4. this script (it builds the RaceSpectator game target itself)
# Output: target/app1/package_<Config>/Windows. -Config Development (default) is the test build
# (run_m5.ps1 reads its SIMAPP log lines). -Config Shipping is the viewer build: no log, and no
# Unreal Trace control listener on TCP 1985 (the Development build's listener makes Windows
# Firewall ask for network access on first start). It is mirrored to dist/RaceSpectator (outside
# target/, so cargo clean keeps it). Double-click RaceSpectator.exe: a 5-lap race starts
# (-SimAppSeed=<n> / -SimAppLaps=<1..50> optional); README.txt lists the controls. The folder is
# self-contained and can be copied elsewhere. The sim inputs are copied to
# RaceSpectator/SimAssets (read by SimAssetsDir()); the log is RaceSpectator/Saved/Logs/RaceSpectator.log.
# -Shortcut also puts a "Race Spectator" shortcut on the desktop.
param(
    [string]$EngineDir = "C:\Program Files\Epic Games\UE_5.8",
    [string]$Config = "Development",
    [switch]$Shortcut
)

$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Uproject = Join-Path $Repo "ue\RaceSpectator.uproject"
$OutDir = Join-Path $Repo "target\app1"
$Archive = Join-Path $OutDir "package_$Config"
New-Item -ItemType Directory -Force $OutDir | Out-Null
$Log = Join-Path $OutDir "m5_package_$Config.log"

foreach ($F in @("target\release\sim_ffi.dll", "target\release\sim_ffi.dll.lib")) {
    if (-not (Test-Path (Join-Path $Repo $F))) {
        Write-Error "missing $F - run: cargo build --release -p sim-ffi"
        exit 2
    }
}
if (-not (Test-Path (Join-Path $Repo "ue\Content\Spike\Maps\L_Spike.umap"))) {
    Write-Error "missing ue/Content/Spike/Maps/L_Spike.umap - run import_vehicle.py and build_scene.py (prerequisite 2)"
    exit 2
}

$Uat = Join-Path $EngineDir "Engine\Build\BatchFiles\RunUAT.bat"
$ArgList = @("BuildCookRun", "-project=$Uproject", "-noP4", "-platform=Win64", "-clientconfig=$Config",
    "-build", "-cook", "-stage", "-pak", "-archive", "-archivedirectory=$Archive", "-unattended", "-utf8output")
"package: $Uat $($ArgList -join ' ')" | Out-File -Encoding utf8 $Log
& $Uat @ArgList | Out-File -Encoding utf8 -Append $Log
$Code = $LASTEXITCODE
"exit=$Code" | Out-File -Encoding utf8 -Append $Log
if ($Code -ne 0) {
    Write-Output "package exit=$Code log=$Log"
    exit $Code
}

$Game = Join-Path $Archive "Windows\RaceSpectator"
$SimAssets = Join-Path $Game "SimAssets"
foreach ($Rel in @("tracks\aoyama_ring.track.json", "tracks\aoyama_ring.pit.json", "tracks\aoyama_ring.frames.json",
        "tracks\aoyama_ring.venue.json", "tracks\aoyama_ring.cameras.json", "vehicles\gt_proto_a.spec.json")) {
    $Dst = Join-Path $SimAssets $Rel
    New-Item -ItemType Directory -Force (Split-Path $Dst) | Out-Null
    Copy-Item (Join-Path $Repo "assets\$Rel") $Dst -Force
}
foreach ($Name in 'crest','flare','ridge','mesa','ion') {
    $Rel="vehicles/gt3_${Name}.spec.json"
    Copy-Item -LiteralPath (Join-Path $Repo "assets/$Rel") -Destination (Join-Path $SimAssets $Rel) -Force -ErrorAction Stop
}
# Include only the editable CC0 derivatives and their source notice, never reference footage.
$AudioDir=Join-Path $SimAssets 'Audio'
New-Item -ItemType Directory -Force $AudioDir | Out-Null
foreach($Name in 'engine-texture-0.wav','engine-texture-1.wav','engine-texture-2.wav','engine-texture-credits.txt'){
    Copy-Item -LiteralPath (Join-Path $Repo "assets/audio/$Name") -Destination $AudioDir -Force -ErrorAction Stop
}
# Local PA cues are generated from the installed Windows voice, not from reference recordings.
if(Get-Command ffmpeg -ErrorAction SilentlyContinue){
    $PA=Join-Path $Repo "build\race-pa"
    try {
        & (Join-Path $PSScriptRoot "build_race_pa.ps1") -Out $PA
        $Dst=Join-Path $SimAssets "Audio"
        New-Item -ItemType Directory -Force $Dst | Out-Null
        foreach($Name in "green.wav","finish.wav"){Copy-Item -LiteralPath (Join-Path $PA $Name) -Destination $Dst -Force}
    } catch { Write-Warning "Race PA voice unavailable; runtime will use the event chime. $_" }
}
# Baked original English speech; no voice model or service is needed in the game.
$VoiceDir=if($env:RACE_SPEECH_ASSETS){$env:RACE_SPEECH_ASSETS}else{Join-Path $Repo 'build/race-speech-generated'}
try {
    if(!(Test-Path (Join-Path $VoiceDir 'speech-manifest.json')) -and $env:RACE_SPEECH_MODEL_DIR){
        python (Join-Path $PSScriptRoot 'render_race_speech.py') --model-dir $env:RACE_SPEECH_MODEL_DIR --out $VoiceDir
        if($LASTEXITCODE -ne 0){throw 'Voice synthesis failed'}
    }
    $Manifest=Get-Content -LiteralPath (Join-Path $VoiceDir 'speech-manifest.json') -Raw -ErrorAction Stop | ConvertFrom-Json
    if($Manifest.Count -ne 72){throw 'Voice bank must contain the 72 distinct FRaceAudio cast variants'}
    $Seen=@{}
    foreach($Voice in $Manifest){
        $Name=[string]$Voice.file
        if($Name -notmatch '^voice-\d+(?:-m[1-3])?\.wav$' -or $Seen.ContainsKey($Name)){throw "Invalid speech filename $Name"}
        $Seen[$Name]=$true
        Copy-Item -LiteralPath (Join-Path $VoiceDir $Name) -Destination $AudioDir -Force -ErrorAction Stop
    }
} catch { Write-Warning "English speech bank unavailable; see tools/ue_build/README-speech.md. $_" }
$Dll = Join-Path $Game "Binaries\Win64\sim_ffi.dll"
if (-not (Test-Path $Dll)) {
    Write-Error "sim_ffi.dll was not staged at $Dll"
    exit 3
}
# The viewer's copy (Shipping only). /MIR keeps it identical to the archive (its own Saved/ logs survive: /XD).
if ($Config -ne "Shipping") {
    $Exe = Join-Path $Archive "Windows\RaceSpectator.exe"
    $Size = (Get-ChildItem -Recurse (Join-Path $Archive "Windows") | Measure-Object -Sum Length).Sum
    Write-Output ("package exit=0 exe={0} size_mb={1:N0} log={2}" -f $Exe, ($Size / 1MB), $Log)
    exit 0
}
$Dist = Join-Path $Repo "dist\RaceSpectator"
New-Item -ItemType Directory -Force $Dist | Out-Null
& robocopy (Join-Path $Archive "Windows") $Dist /MIR /XD Saved /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) {
    Write-Error "robocopy to $Dist failed ($LASTEXITCODE)"
    exit 4
}
Copy-Item (Join-Path $PSScriptRoot "package_readme.txt") (Join-Path $Dist "README.txt") -Force
$Exe = Join-Path $Dist "RaceSpectator.exe"
if ($Shortcut) {
    $Wsh = New-Object -ComObject WScript.Shell
    $Lnk = $Wsh.CreateShortcut((Join-Path ([Environment]::GetFolderPath("Desktop")) "Race Spectator.lnk"))
    $Lnk.TargetPath = $Exe
    $Lnk.WorkingDirectory = $Dist
    $Lnk.Save()
    Write-Output "shortcut: $($Lnk.FullName)"
}
$Size = (Get-ChildItem -Recurse $Dist | Measure-Object -Sum Length).Sum
Write-Output ("package exit=0 exe={0} size_mb={1:N0} log={2}" -f $Exe, ($Size / 1MB), $Log)
exit 0
