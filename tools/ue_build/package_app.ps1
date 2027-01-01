# APP1 M5: packages RaceSpectator for Win64 from the command line (no editor GUI).
# Usage: powershell -ExecutionPolicy Bypass -File tools/ue_build/package_app.ps1
# Standard incremental build: tools/ue_build/build_dist.ps1. This lower-level entry point
# requires the editor tree and Rust DLL to already exist; validates assets before UAT
# and the actual archive before updating dist. See README-distribution.md.
# Development archive retains target/app1/package_Development/Windows for run_m5.ps1.
# Shipping uses a fresh archive path and mirrors it only once the package passes all
# release checks. -NoMirror keeps the verified build in its archive; -Shortcut
# changes the desktop only for a successful Shipping mirror.
param(
    [string]$EngineDir = "C:\Program Files\Epic Games\UE_5.8",
    [string]$Config = "Development",
    [switch]$Shortcut,
    [switch]$NoMirror,
    [switch]$ForceOverwrite,
    # Shipping only: where package_Shipping_* goes. A work folder passes the main checkout's target\app1 (docs/worktrees.md),
    # so that removing the folder leaves its packages. reflect_to_desktop.ps1 looks in its own target\app1: never pass it there.
    [string]$ArchiveDir = "",
    [string]$CompilerVersion = "14.44.35227",
    [switch]$Fresh,
    [switch]$AllowStandardUeExternalFiles,
    [switch]$Plan
)

# Python selection (2026-12-15): see build_dist.ps1. Bare `python` may be the
# WindowsApps stub (exit 9009); prefer `py` then, but keep `python` in a venv.
$Python = "python"
if (-not $env:VIRTUAL_ENV) {
    $PyCmd = Get-Command py -ErrorAction SilentlyContinue
    $PyReal = Get-Command python -ErrorAction SilentlyContinue
    if ($PyCmd) {
        if (-not $PyReal) { $Python = "py" }
        elseif ($PyReal.Source -like "*\WindowsApps\*") { $Python = "py" }
    }
}
$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
. (Join-Path $PSScriptRoot 'build_environment.ps1')
$Paths = Get-RacingBuildPaths $Repo (Get-RacingRunName "package")
# Set here so the package-reuse check below hashes the same ability clips that get staged.
$AbilityBank = Join-Path $Paths.Main 'build/shared/race-speech-ability'
if(!$env:RACE_ABILITY_SPEECH_ASSETS -and (Test-Path -LiteralPath (Join-Path $AbilityBank 'speech-manifest.json'))){$env:RACE_ABILITY_SPEECH_ASSETS=$AbilityBank}
$Uproject = Join-Path $Repo "ue\RaceSpectator.uproject"
$OutDir = Join-Path $Repo "target\app1"
$PackageRoot = Assert-RacingOutputPath $Paths.Main $(if ($ArchiveDir -and $Config -eq "Shipping") { $ArchiveDir } else { $OutDir })
$Archive = Assert-RacingOutputPath $Paths.Main $(if ($Config -eq "Shipping") {
    Join-Path $PackageRoot ("package_Shipping_" + [Guid]::NewGuid().ToString("N"))
} else { Join-Path $PackageRoot "package_$Config" })
if ($Config -eq "Shipping" -and ((Test-Path -LiteralPath $Archive) -or (Test-Path -LiteralPath "$Archive.stage"))) {
    throw "New Shipping archive/stage unexpectedly exists: $Archive"
}
if ($Plan) {
    [pscustomobject]@{Paths=$Paths;Config=$Config;ArchiveRoot=$PackageRoot;ReuseVerified=($Config -eq "Shipping" -and $NoMirror -and -not $Fresh);ExternalUeApprovalRequired=$false} | ConvertTo-Json -Depth 5
    exit 0
}
$PreviousEnvironment = Save-RacingBuildEnvironment
try {
Initialize-RacingBuildEnvironment $Paths
New-Item -ItemType Directory -Force -Path $PackageRoot | Out-Null
$Log = Join-Path $Paths.RunRoot "m5_package_$Config.log"
# UAT's global mutex covers UAT, not the input snapshot or the audio staging.
# Hold a per-worktree lock through reuse/packaging; the OS releases it even
# on error, without deleting another session's lock.
$PkgLockPath = Assert-RacingOutputPath $Paths.Main (Join-Path $OutDir 'package.lock')
try { $PkgLock = [IO.File]::Open($PkgLockPath, [IO.FileMode]::OpenOrCreate, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None) }
catch { throw "Another package invocation owns $PkgLockPath. Wait, do not remove the lock." }
$OwnContentMark = $false
$ContentMark = Join-Path $Paths.Main 'build\locks\content.lock'
$ContentMarkTool = Join-Path $Repo 'tools\worktree\content_lock.py'
$MarkReason = "Package read/build $($Paths.RunRoot)"
try {
Write-RacingExternalFootprint $Paths "before" $EngineDir
# Use the repository's existing exclusive shared-content mark. A proper
# shared-asset writer cannot change the input during the cook/verification.
# Never release a pre-existing mark, even if owned by this same worktree.
$PriorMark = Test-Path -LiteralPath $ContentMark
& $Python -I -B $ContentMarkTool take $MarkReason
if ($LASTEXITCODE -ne 0) { throw 'Shared content is being modified by another worktree: wait, do not remove its mark.' }
$HeldMark = Get-Content -LiteralPath $ContentMark -Raw -Encoding UTF8 | ConvertFrom-Json
$OwnContentMark = (-not $PriorMark -and $HeldMark.why -ceq $MarkReason -and $HeldMark.worktree -eq $Repo)
foreach ($F in @("target\release\sim_ffi.dll", "target\release\sim_ffi.dll.lib")) {
    if (-not (Test-Path (Join-Path $Repo $F))) {
        Write-Error "missing $F - run: cargo build --release -p sim-ffi"
        exit 2
    }
}
$DistCheck = Join-Path $PSScriptRoot "distribution.py"
foreach ($Gate in @("preflight", "content")) {
    & $Python $DistCheck $Gate
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
# ue/Content is not in git and every work folder has its own: say so when it is not the listed one. A notice only;
# after a wanted change of an asset, write the list again (check_content.py --write) and commit it.
$ContentTool = Join-Path $PSScriptRoot "check_content.py"
& $Python -I -B $ContentTool --list 5
$ContentMatches = $LASTEXITCODE -eq 0
if (-not $ContentMatches) { Write-Warning "ue/Content is not the one in content-manifest.json: this package will not look like the released one" }
$Manifest = Get-Content -Raw (Join-Path $PSScriptRoot "distribution.json") | ConvertFrom-Json

# What this package is made from. Exact source and the complete, audited
# archive are both checked before reuse. A mere SOURCE_KEY match is not proof:
# the ignored Content, runtime DLL, generated speech/PA and toolchain matter.
$ReuseTool = Join-Path $PSScriptRoot 'package_reuse.py'
function Get-SourceKey {
    $Key = (& $Python -X utf8 -B (Join-Path $Repo "tools\check\run_checks.py") source-key | Select-Object -Last 1)
    if ($LASTEXITCODE -ne 0 -or $Key -notmatch '^[a-f0-9]{64}$') { throw 'Cannot compute package source-key' }
    return $Key
}
$SourceKey = Get-SourceKey
# Local PA inputs are materialized once (hash-verified recipe cache). Reuse
# never guesses that a missing/failed generator would give the old result.
$PA = Join-Path $Repo "build\race-pa"
$PaState = "not-installed"
if (Get-Command ffmpeg -CommandType Application -ErrorAction SilentlyContinue) {
    $PaState = "failed"
    try {
        & (Join-Path $PSScriptRoot "build_race_pa.ps1") -Out $PA -Fresh:$Fresh
        $PaState = "ready"
    } catch { Write-Warning "Race PA voice unavailable; runtime will use the event chime. $_" }
}
$InputKey = ""
$CleanCommit = ""
function Get-InputKey {
    $Key = (& $Python -I -B $ReuseTool key --repo $Repo --engine $EngineDir --compiler $CompilerVersion --source-key $SourceKey --pa-state $PaState | Select-Object -Last 1)
    if ($LASTEXITCODE -ne 0 -or $Key -notmatch '^[a-f0-9]{64}$') { return "" }
    return $Key
}
# Reuse across different branches/toolchains is intentionally conservative:
# the same checkout and exact clean source, Content and audio proof only.
if ($Config -eq "Shipping" -and $NoMirror -and $ContentMatches) {
    $CleanCommit = (& $Python -I -B $ReuseTool commit --repo $Repo | Select-Object -Last 1)
    if ($LASTEXITCODE -eq 0 -and $CleanCommit -match '^[a-f0-9]{40}$') {
        $InputKey = Get-InputKey
        if ($InputKey -and -not $Fresh) {
            $Prior = (& $Python -I -B $ReuseTool find --archive $PackageRoot --key $InputKey --source-key $SourceKey --commit $CleanCommit | Select-Object -Last 1)
            if ($LASTEXITCODE -eq 0 -and $Prior) {
                $Prior = Assert-RacingOutputPath $Paths.Main $Prior
                # Re-check source and actual live ignored Content after hashing
                # the archive. Another session may have changed shared inputs.
                & $Python -I -B $ContentTool --list 5
                if ($LASTEXITCODE -eq 0 -and (Get-SourceKey) -eq $SourceKey -and (Get-InputKey) -eq $InputKey) {
                    Write-Output "package reuse=verified source=$SourceKey archive=$Prior (previous release gate and identical bytes)"
                    Write-Output "PACKAGE_ARCHIVE=$Prior"
                    exit 0
                }
                Write-Warning "Inputs changed during reuse lookup; refusing to reuse"
                throw 'Package inputs changed mid-check; let the writer finish and retry'
            }
        }
    }
}
$Uat = Join-Path $EngineDir "Engine\Build\BatchFiles\RunUAT.bat"
$ArgList = @("BuildCookRun", "-project=$Uproject", "-noP4", "-platform=Win64", "-clientconfig=$Config",
    "-build", "-cook", "-stage", "-pak", "-archive", "-archivedirectory=$Archive", "-unattended", "-utf8output",
    "-WaitForUATMutex", ('-ubtargs=-CompilerVersion={0} -WaitMutex -UBARootDir="{1}"' -f $CompilerVersion,$Paths.Uba),
    "-AdditionalCookerOptions=$(Get-RacingCookerOptions $Paths)")
if ($Config -eq "Shipping") {
    $ArgList += "-stagingdirectory=$Archive.stage"
}
"package: $Uat $($ArgList -join ' ')" | Out-File -Encoding utf8 $Log
& $Uat @ArgList | Out-File -Encoding utf8 -Append $Log
$Code = $LASTEXITCODE
"exit=$Code" | Out-File -Encoding utf8 -Append $Log
if ($Code -ne 0) {
    Write-Output "package exit=$Code log=$Log"
    exit $Code
}
Assert-RacingExternalBudget $Paths "uat-complete" $EngineDir
# UAT can return success after silently substituting the checkerboard default
# material. Treat failures of the authored track materials as package failures.
if (Select-String -LiteralPath $Log -Pattern 'Failed to compile Material /Game/Spike/Materials/(M_AoyamaGround|M_AoyamaGroundVaried|M_VenueScreen|M_AoyamaCanopy|M_AoyamaCanopySway|Aoyama/M_AoyamaSurface|Aoyama/M_AoyamaGravelVaried)' -Quiet) {
    Write-Error "Aoyama track material compilation failed; see $Log"
    exit 4
}

$Game = Join-Path $Archive "Windows\RaceSpectator"
$SimAssets = Join-Path $Game "SimAssets"
$RuntimeInputs = @($Manifest.sim_assets) + @($Manifest.models | ForEach-Object { "vehicles/gt3_$_.spec.json" })
foreach ($Rel in $RuntimeInputs) {
    $OutRel = if ($Rel.StartsWith("audio/")) { "Audio/" + (Split-Path $Rel -Leaf) } else { $Rel }
    $Dst = Join-Path $SimAssets $OutRel
    New-Item -ItemType Directory -Force (Split-Path $Dst) | Out-Null
    Copy-Item -LiteralPath (Join-Path $Repo "assets/$Rel") -Destination $Dst -Force -ErrorAction Stop
}
$AudioDir = Join-Path $SimAssets 'Audio'
# Copy the exact materialized PA input pair (or use the event chime).
if ($PaState -eq "ready") {
    New-Item -ItemType Directory -Force $AudioDir | Out-Null
    foreach ($Name in "green.wav","finish.wav") {
        Copy-Item -LiteralPath (Join-Path $PA $Name) -Destination $AudioDir -Force -ErrorAction Stop
    }
}
# Baked original English speech; no voice model or service is needed in the game.
$VoiceDir=if($env:RACE_SPEECH_ASSETS){$env:RACE_SPEECH_ASSETS}else{Join-Path $Repo 'build/race-speech-generated'}
try {
    if(!(Test-Path (Join-Path $VoiceDir 'speech-manifest.json')) -and $env:RACE_SPEECH_MODEL_DIR){
        $null = Assert-RacingOutputPath $Paths.Main $VoiceDir
        & $Python -B (Join-Path $PSScriptRoot 'render_race_speech.py') --model-dir $env:RACE_SPEECH_MODEL_DIR --out $VoiceDir
        if($LASTEXITCODE -ne 0){throw 'Voice synthesis failed'}
    }
    $Manifest=Get-Content -LiteralPath (Join-Path $VoiceDir 'speech-manifest.json') -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json
    # Append the eight new strategy clips from a separate, project-local overlay. Never mutate/copy
    # the source bank; existing recordings and their exact captions are preserved.
    $StrategyOverlay=$env:RACE_STRATEGY_SPEECH_ASSETS
    $StewardOverlay=$env:RACE_STEWARD_SPEECH_ASSETS
    $OverlayFiles=@{}
    # The 14 driver-ability clips are kept apart from the bank, in the main checkout's shared folder.
    $AbilityOverlay=$env:RACE_ABILITY_SPEECH_ASSETS
    if($StewardOverlay){
        # A newer Formula-team-only bank may lack the already shipped steward lines.
        # Select only those existing 30 files from a verified prior bank, rather than
        # copying another complete bank or regenerating its original recordings.
        $Stewards=@(Get-Content -LiteralPath (Join-Path $StewardOverlay 'speech-manifest.json') -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json | Where-Object {$_.cue -ge 202 -and $_.cue -le 206})
        if($Manifest.Count -notin @(3500,3522) -or $Stewards.Count -ne 30){throw 'Steward overlay needs a base without steward cues and a complete 30-clip prior set'}
        foreach($Cue in 202..206){foreach($Take in @('','-v1','-v2')){foreach($Mask in @('','-m1')){
            $Name="voice-${Cue}${Take}${Mask}.wav"
            $Row=@($Stewards|Where-Object {$_.cue -eq $Cue -and $_.file -eq $Name})
            if($Row.Count -ne 1){throw "Missing prior steward clip $Name"}
            $OverlayFiles[$Name]=$StewardOverlay
        }}}
        $Manifest=@($Manifest)+$Stewards
    }
    if($StrategyOverlay){
        $Addition=@(Get-Content -LiteralPath (Join-Path $StrategyOverlay 'speech-manifest.json') -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json)
        if($Manifest.Count -notin @(3530,3552) -or $Addition.Count -ne 8){throw 'Strategy overlay needs the complete 3530/3552-clip base and exactly eight new clips'}
        foreach($Cue in 207..210){
            foreach($Mask in @('','-m1')){
                $Name="voice-${Cue}${Mask}.wav"
                $Row=@($Addition|Where-Object { $_.cue -eq $Cue -and $_.file -eq $Name })
                if($Row.Count -ne 1){throw "Missing strategy overlay clip $Name"}
                $OverlayFiles[$Name]=$StrategyOverlay
            }
        }
        $Manifest=@($Manifest)+$Addition
    }
    if($AbilityOverlay){
        $Addition=Get-Content -LiteralPath (Join-Path $AbilityOverlay 'speech-manifest.json') -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json
        $Addition=@($Addition) # PowerShell 5.1 keeps a piped JSON array as one object
        if($Manifest.Count -notin @(3522,3530,3538,3552,3560) -or @($Manifest|Where-Object { $_.cue -ge 211 -and $_.cue -le 217 }).Count -or $Addition.Count -ne 14){throw 'Ability overlay needs a complete base without ability cues and exactly fourteen new clips'}
        foreach($Cue in 211..217){
            foreach($Mask in @('','-m1')){
                $Name="voice-${Cue}${Mask}.wav"
                $Row=@($Addition|Where-Object { $_.cue -eq $Cue -and $_.file -eq $Name })
                if($Row.Count -ne 1){throw "Missing ability overlay clip $Name"}
                $OverlayFiles[$Name]=$AbilityOverlay
            }
        }
        $Manifest=@($Manifest)+$Addition
    }
    # 78 = the bank before immersion idea 7; 166 = with the quiet-spell cue, extra wordings and car callouts;
    # 1136 = with the December 2026 variations (new cues, more wordings, radio crews, replies, spoken numbers).
    # 1200 = all 1136 previous clips, plus two scripts for each context/launch cue and every presenter/analyst cast pairing.
    # 1306 = callouts split into a car-number piece and a per-surname pool piece (53 surnames; names rotate per race).
    # 1328 = pool balanced to four surnames per nation (64 surnames), so no nation is favored in the draw.
    # 1928 = 1676 plus incident, composed, wrap-up and hot calls and the presenter's number slots.
    # 1936 = 1928 plus four wordings of the on-screen battle line.
    # 2780 = 2292 plus driver backstories: bio-/bioa- parts and the CastBio lead-in (docs/driver-backstories.md).
    # 3000 = 2780 plus cues 124-145 and cast slots 210-232 (docs/commentary-phase456.md).
    # 3238 = 3000 plus cues 146-160, cast slots 233-238, more wordings and driver replies (docs/commentary/design-contract.md).
    # 2292 = 1936 plus the common-gaps cues 109-122 and cast slots 66-209 (docs/commentary-common-gaps.md).
    # 1676 = 1328 plus radio variety: more number openers, gap trend openers, lap and tyre facts and more driver replies.
    # 3428 = 3238 plus cues 161-177 and 180-189 and three wordings of cue 159 (docs/commentary/design-contract-2.md).
    # 3500 = 3428 plus the series lines, cues 190-201 (docs/commentary/design-contract-2.md 8).
    # 3522 = 3500 plus the 11 real Formula teams, two voices each; 3530 = 3500 plus steward cues; 3552 = both.
    # 3538/3560 adds the eight strategy cues to the complete steward base, without changing its files.
    # 3536/3544/3552/3566/3574 adds the fourteen ability clips (cues 211-217) to 3522/3530/3538/3552/3560.
    if($Manifest.Count -notin @(78,166,1136,1200,1306,1328,1676,1928,1936,2292,2780,3000,3238,3428,3500,3522,3530,3536,3538,3544,3552,3560,3566,3574)){throw 'Voice bank must contain a supported complete FRaceAudio clip count'}
    if($Manifest.Count -eq 1200){
        $Names=@($Manifest | ForEach-Object { [string]$_.file })
        foreach($Cue in (59..66)){
            foreach($Take in @('','-v1')){
                foreach($Mask in @('','-m1','-m2','-m3')){
                    if("voice-${Cue}${Take}${Mask}.wav" -notin $Names){throw "Opening bank is incomplete at cue $Cue"}
                }
            }
        }
    }
    $Seen=@{}
    foreach($Voice in $Manifest){
        $Name=[string]$Voice.file
        if($Name -notmatch '^(?:voice-\d+(?:-v[1-9])?(?:-c[12])?(?:-m[1-3])?|callout-\d+(?:-f)?|calloutnum-\d+(?:-f)?|calloutsur-\d+(?:-f)?|castnum-(?:[ptsl]\d+|t[io]\d+|s(?:in|out|st)|l[mstc]\d+|n[a-z]{3}|kf?\d+)(?:-f)?|reply-\d+-[1-3](?:-c[12])?(?:-f)?|num-[pgs]\d+(?:-c[12])?(?:-f)?|bio-\d+-[0-2](?:-f)?|bioa-[0-2]-[0-7]-[12](?:-f)?)\.wav$' -or $Seen.ContainsKey($Name)){throw "Invalid speech filename $Name"}
        $Seen[$Name]=$true
        if(@($Voice.lines | Where-Object { !$_.text -or !$_.ja }).Count -or !$Voice.lines){throw "Missing bilingual captions for $Name"}
        $SourceBank=if($OverlayFiles.ContainsKey($Name)){$OverlayFiles[$Name]}else{$VoiceDir}
        Copy-Item -LiteralPath (Join-Path $SourceBank $Name) -Destination $AudioDir -Force -ErrorAction Stop
    }
    if($OverlayFiles.Count -gt 0){[IO.File]::WriteAllText((Join-Path $AudioDir 'speech-manifest.json'),(ConvertTo-Json -InputObject @($Manifest) -Depth 12),[Text.UTF8Encoding]::new($false))}else{Copy-Item -LiteralPath (Join-Path $VoiceDir 'speech-manifest.json') -Destination $AudioDir -Force -ErrorAction Stop}
} catch {
    # A speechless Shipping build is a failed build, not a warning: without the
    # bank there is no commentary, team radio or subtitles at runtime. The
    # 2026-12-15 prune deleted build/race-speech-generated and this warning
    # shipped silently-silent packages. Development keeps the warning so
    # sound-only test packages can still be built without the bank.
    if($Config -eq "Shipping"){ Write-Error "English speech bank unavailable; refusing to package a speechless Shipping build (see tools/ue_build/README-speech.md). $_"; exit 4 }
    Write-Warning "English speech bank unavailable; see tools/ue_build/README-speech.md. $_"
}
# Venue PA announcer bank (tools/ue_build/render_venue_pa.py, docs/venue/notes.md). Optional: without it
# the game keeps the older two-line PA. Only the manifest and pa-*.wav files are copied.
$PADir=if($env:RACE_PA_ASSETS){$env:RACE_PA_ASSETS}else{Join-Path $Repo 'build/venue-pa'}
if(!(Test-Path (Join-Path $PADir 'pa-manifest.json')) -and $env:RACE_SPEECH_MODEL_DIR){
    $null = Assert-RacingOutputPath $Paths.Main $PADir
    & $Python -B (Join-Path $PSScriptRoot 'render_venue_pa.py') --model-dir $env:RACE_SPEECH_MODEL_DIR --out $PADir
}
if(Test-Path (Join-Path $PADir 'pa-manifest.json')){
    $PAOut=Join-Path $AudioDir 'PA'
    New-Item -ItemType Directory -Force -Path $PAOut | Out-Null
    Get-ChildItem -LiteralPath $PADir -File | Where-Object { $_.Name -match '^pa-[a-z0-9_-]+\.wav$' -or $_.Name -eq 'pa-manifest.json' } |
        ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $PAOut -Force -ErrorAction Stop }
    Write-Host "Venue PA bank copied from $PADir"
} else {
    Write-Warning "Venue PA bank not found at $PADir; the older two-line PA is used (see docs/venue/notes.md)."
}
$Dll = Join-Path $Game "Binaries\Win64\sim_ffi.dll"
if (-not (Test-Path $Dll)) {
    Write-Error "sim_ffi.dll was not staged at $Dll"
    exit 3
}
# UBT may reuse an older staged runtime dependency when the built DLL has an
# earlier file timestamp. The DLL is a loose delay-loaded binary, not cooked
# content. Make the archive match the exact DLL supplied for this build.
$BuiltDll = Join-Path $Repo "target/release/sim_ffi.dll"
$BuiltHash = (Get-FileHash -LiteralPath $BuiltDll).Hash
if ((Get-FileHash -LiteralPath $Dll).Hash -ne $BuiltHash) {
    Write-Warning "Replacing stale staged sim_ffi.dll with the provided build"
    Copy-Item -LiteralPath $BuiltDll -Destination $Dll -Force -ErrorAction Stop
}
if ((Get-FileHash -LiteralPath $Dll).Hash -ne $BuiltHash) {
    Write-Error "Packaged sim_ffi.dll does not match the provided build"
    exit 3
}

$UnrealPak = Join-Path $EngineDir "Engine/Binaries/Win64/UnrealPak.exe"
& $Python $DistCheck package --archive (Join-Path $Archive "Windows") --unrealpak $UnrealPak
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Assert-RacingExternalBudget $Paths "package-audit-complete" $EngineDir
# Never stamp a package with a source key that changed while it was built.
if ((Get-SourceKey) -ne $SourceKey) { throw 'Source changed during package; archive not verified for reuse/mirror' }
# The known UAT-only SecurityToken is ignored by run_checks.py too.
$Commit = (& git -C $Repo rev-parse HEAD 2>$null)
if (-not $Commit) { $Commit = "unknown" }
$AfterCommit = (& $Python -I -B $ReuseTool commit --repo $Repo | Select-Object -Last 1)
$Stamp = if ($LASTEXITCODE -eq 0 -and $AfterCommit -eq $Commit) { "$Commit" } else { "$Commit-dirty" }
Set-Content -LiteralPath (Join-Path $Archive "Windows\SOURCE_COMMIT.txt") -Value $Stamp -Encoding ASCII
Set-Content -LiteralPath (Join-Path $Archive "SOURCE_KEY.txt") -Value "$SourceKey" -Encoding ASCII
# The debug symbols (234 MiB, 18% of the package) are not needed to run the game. Shipping keeps them next to
# the package, outside Windows\, so they never reach dist but still match this exact build for crash analysis.
if ($Config -eq "Shipping") {
    $Symbols = Join-Path $Archive "Symbols"
    New-Item -ItemType Directory -Force $Symbols | Out-Null
    Get-ChildItem -LiteralPath (Join-Path $Game "Binaries\Win64") -File -Filter "*.pdb" |
        Move-Item -Destination $Symbols -Force -ErrorAction Stop
    Copy-Item -LiteralPath (Join-Path $Archive "Windows\SOURCE_COMMIT.txt") -Destination $Symbols -Force
}
# Save reusable proof only after the existing distribution gate passed,
# symbols were retained, and the source/content/audio inputs still match.
if ($InputKey -and $Stamp -eq $CleanCommit) {
    & $Python -I -B $ContentTool --list 5
    if ($LASTEXITCODE -eq 0 -and (Get-InputKey) -eq $InputKey) {
        & $Python -I -B $ReuseTool record --archive $Archive --key $InputKey --source-key $SourceKey --commit $CleanCommit
        if ($LASTEXITCODE -ne 0) { Write-Warning 'Package passed its gate, but reuse proof could not be saved; it will not be reused.' }
    } else { Write-Warning 'Package inputs changed during build: no reuse proof saved.' }
}
# The viewer's copy (Shipping only). /MIR keeps it identical to the archive (its own Saved/ logs survive: /XD).
if ($Config -ne "Shipping" -or $NoMirror) {
    $Exe = Join-Path $Archive "Windows\RaceSpectator.exe"
    $Size = (Get-ChildItem -Recurse (Join-Path $Archive "Windows") | Measure-Object -Sum Length).Sum
    Write-Output ("package exit=0 exe={0} size_mb={1:N0} log={2}" -f $Exe, ($Size / 1MB), $Log)
    Write-Output "PACKAGE_ARCHIVE=$Archive"
    Remove-RacingOwnedStage $Paths.Main $Archive ($Config -eq "Shipping")
    exit 0
}
$Dist = Assert-RacingOutputPath $Paths.Main (Join-Path $Repo "dist\RaceSpectator")
# Overwrite guard (2026-12-20): dist/RaceSpectator is shared by every session. A build whose
# commit does not contain the commit now deployed would silently remove that work (this
# happened to the photoreal garage build). Refuse unless -ForceOverwrite is given.
$Deployed = Join-Path $Dist "SOURCE_COMMIT.txt"
if ((Test-Path -LiteralPath $Deployed) -and -not $ForceOverwrite) {
    $Old = ((Get-Content -LiteralPath $Deployed -TotalCount 1) -replace "-dirty$","").Trim()
    if ($Old -match "^[0-9a-f]{40}$" -and $Commit -ne "unknown") {
        & git -C $Repo cat-file -e "$Old^{commit}" 2>$null
        $Known = ($LASTEXITCODE -eq 0)
        if ($Known) { & git -C $Repo merge-base --is-ancestor $Old $Commit 2>$null }
        if (-not $Known -or $LASTEXITCODE -ne 0) {
            Write-Error "Refusing to overwrite dist (deployed $Old is not contained in this build $Commit). Merge master/the deployed commit first, or pass -ForceOverwrite."
            exit 5
        }
    }
}
New-Item -ItemType Directory -Force $Dist | Out-Null
# /R:2 /W:5: each file held open by a running game fails after about 10 s instead of retrying for days.
& robocopy (Join-Path $Archive "Windows") $Dist /MIR /XD Saved /R:2 /W:5 /NFL /NDL /NJH /NJS /NP | Out-Null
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
Write-Output "PACKAGE_ARCHIVE=$Archive"
Remove-RacingOwnedStage $Paths.Main $Archive ($Config -eq "Shipping")
exit 0
} catch {
    Write-Error "Packaging aborted: $_" -ErrorAction Continue
    exit 1
} finally {
    $PreviousExit = $LASTEXITCODE
    try {
        if ($OwnContentMark -and (Test-Path -LiteralPath $ContentMark)) {
            $CurrentMark = Get-Content -LiteralPath $ContentMark -Raw -Encoding UTF8 | ConvertFrom-Json
            if ($CurrentMark.why -ceq $MarkReason -and $CurrentMark.worktree -eq $Repo) {
                & $Python -I -B $ContentMarkTool release | Out-Host
            }
        }
        Write-RacingExternalFootprint $Paths "after" $EngineDir
    } catch {
        Write-Warning "Package cleanup/footprint recording failed: $_"
    } finally {
        $PkgLock.Dispose()
        $global:LASTEXITCODE = $PreviousExit
    }
}
} finally { Restore-RacingBuildEnvironment $PreviousEnvironment }
