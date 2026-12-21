[CmdletBinding()]param([switch]$LaneGranted,[switch]$Package)
$ErrorActionPreference='Stop'
$w=(Resolve-Path (Join-Path $PSScriptRoot '..\combined-narrow-0e')).Path
$weather=Join-Path $env:USERPROFILE 'racing-weather-damage-8e5a1e0e'
$proof=Get-Content (Join-Path $env:USERPROFILE 'racing-weather-damage-native-0e34794d\archive-verification.json') -Raw |ConvertFrom-Json
$base='0e34794df8edce168369078d897af504adf3b604'
$goal='8f0999e7ec9216c4b5f8a555ea31cf23f0f8f9fc'
$desktop='C:\AI\App_Dev\Racing\dist\RaceSpectator'
function Good(){if($LASTEXITCODE -ne 0){throw "Command exited $LASTEXITCODE; no install or push"}}
function Sha($path){(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash}
function Quiet(){
 $all=@(Get-CimInstance Win32_Process|Where-Object {$_.Name -match '^(UnrealEditor|UnrealBuildTool|AutomationTool|ShaderCompileWorker|RaceSpectator|UnrealPak|UbaAgent|cl\.exe)' -or ($_.Name -match '^(dotnet|cmd)\.exe$' -and $_.CommandLine -match 'BuildCookRun|RunUAT|UnrealBuildTool')})
 $os=Get-CimInstance Win32_OperatingSystem
 $g=((& nvidia-smi --query-gpu=utilization.gpu,memory.used --format=csv,noheader,nounits) -split ',')
 if($all.Count -or $os.FreePhysicalMemory/1MB -lt 10 -or $os.FreeVirtualMemory/1MB -lt 12 -or (Get-PSDrive C).Free/1GB -lt 16 -or $g.Count -ne 2 -or [int]$g[0] -ge 8 -or [int]$g[1] -ge 2048){throw 'Too busy; no new package launch'}
}
if((Get-Content (Join-Path $desktop 'SOURCE_COMMIT.txt') -Raw).Trim() -ne $base -or $proof.candidate -ne $base){throw 'Changed release needs explicit rebase/review'}
& python (Join-Path $PSScriptRoot 'verify.py');Good
& python (Join-Path $PSScriptRoot 'stage_cook_source.py');Good
$voice=Join-Path $proof.archive 'RaceSpectator\SimAssets\Audio'
if((Sha (Join-Path $voice 'speech-manifest.json')) -ne '198D109D3A7A6410E0A99E3073F5A6D3E03C1C1B122F373591EC28197873BE5F' -or @(Get-ChildItem -LiteralPath $voice -File).Count -ne 3007){throw 'Prior voice bank changed'}
if((Sha (Join-Path $weather 'target\release\sim_ffi.dll')) -ne '6B5CDAA59EAF6FC435CCE2ADCB057CFE153679CBBDE6F24C1B693DB7DE7C1755' -or (Sha (Join-Path $weather 'target\release\sim_ffi.dll.lib')) -ne 'D8359663711DDC406DA57BE48C05BA5B5A29453CAE4594E62F01D11D5646BA8B'){throw 'Weather DLL/lib missing or modified'}
if(-not $Package){Write-Output 'READY / NO BUILD OR DEPLOYMENT REQUESTED. Actual Shipping requires -Package -LaneGranted.';return}
if(-not $LaneGranted){throw 'No explicit Windows heavy-lane grant'}
$lock=Join-Path $env:USERPROFILE 'racing-sol-road-metrology\whole-r8\native-model-resource.lease'
$lease=[IO.File]::Open($lock,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
$prev=$env:RACE_SPEECH_ASSETS
try {
 Quiet;Start-Sleep -Seconds 4;Quiet
 git -C $w sparse-checkout add assets ue/Config ue/Shaders crates/sim-ffi/include;Good
 & python (Join-Path $PSScriptRoot 'stage_cook_source.py') --copy-isolated;Good
 $ffi=Join-Path $w 'target\release';New-Item -ItemType Directory -Path $ffi -Force |Out-Null
 foreach($v in @('sim_ffi.dll','sim_ffi.dll.lib')){
  $old=Join-Path $weather ('target\release\'+$v);$new=Join-Path $ffi $v
  if(Test-Path -LiteralPath $new){if((Sha $new) -ne (Sha $old)){throw "Different pinned artifact at $new"}}else{Copy-Item -LiteralPath $old -Destination $new}
 }
 $env:RACE_SPEECH_ASSETS=$voice
 $udir=Join-Path $w 'target\app1';$pre=@();if(Test-Path $udir){$pre=@(Get-ChildItem $udir -Directory -Filter 'package_Shipping_*'|% FullName)}
 if((git -C $w rev-parse HEAD) -ne $goal -or @(git -C $w status --porcelain).Count){throw 'Source dirty after staging'}
 & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $w 'tools\ue_build\package_app.ps1') -Config Shipping -NoMirror;Good
 $post=@(Get-ChildItem $udir -Directory -Filter 'package_Shipping_*'|Where-Object{$_.FullName -notin $pre -and -not $_.Name.EndsWith('.stage')})
 if($post.Count -ne 1){throw 'Cannot identify exactly one owned archive'}
 $candidate=Join-Path $post[0].FullName 'Windows'
 & python (Join-Path $PSScriptRoot 'verify.py') --archive $candidate --keep-pa;Good
 if((Get-Content (Join-Path $desktop 'SOURCE_COMMIT.txt') -Raw).Trim() -ne $base){throw 'Concurrent desktop change'}
 Write-Output "Isolated package ready for visual inspection; NO INSTALL: $candidate"
}finally{$env:RACE_SPEECH_ASSETS=$prev;$lease.Dispose()}
