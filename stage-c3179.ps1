
param([switch]$Run)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$c='c3179bed51d7520a2dff54037f3ac58fd325bbc2'
$prev='047a11c3dee101ebbe0ade5b252c089e049a2171'
$base='2d715a50f0816558820f61507d07fe6cb3e7929a'
$master='C:\Users\oh12k\racing-road-four-master-sync'
$live='C:\AI\App_Dev\Racing\dist\RaceSpectator'
$kit='C:\Users\oh12k\racing-ireland-merge-release-c3179bed'
$baseKit='C:\Users\oh12k\racing-astra-other-road-dec19\road-pit-release-kit'
$receipt=Get-Content "$baseKit\isolated_archive_receipt.json" -Raw|ConvertFrom-Json
$source=$receipt.archive
$archive=Join-Path $master 'target\app1\package_Shipping_recomposed_c3179bed\Windows'
$engine='C:\Program Files\Epic Games\UE_5.8\Engine'
$leasePath=Join-Path $env:USERPROFILE 'racing-sol-road-metrology\whole-r8\native-model-resource.lease'
function Check-State {
  if((Get-Content "$live\SOURCE_COMMIT.txt" -Raw).Trim() -ne $prev){throw 'A new live install exists; stop before changing anything'}
  if((git -C $master rev-parse HEAD).Trim() -ne $c -or @(git -C $master status --porcelain).Count){throw 'Pinned clean master moved'}
  $diff=@(git -C $master diff --name-only $base $c)
  if($diff.Count -ne 1 -or $diff[0] -ne 'tools/ue_build/render_broadcast_intonation.py'){throw 'Unexpected runtime source difference'}
  $r=(git -C $master ls-remote --exit-code origin refs/heads/master)
  if($LASTEXITCODE -or (("$r" -split '\s+')[0] -ne $base)){throw 'Direct remote changed'}
}
function Foreign([int]$owned=0) {
 @(Get-CimInstance Win32_Process|Where-Object { $_.ProcessId -ne $owned -and ($_.Name -match '^(UnrealEditor.*|RaceSpectator.*|UbaAgent|cl|rustc|cargo|link|MSBuild|UnrealPak|ShaderCompileWorker)\.exe$' -or ($_.Name -eq 'dotnet.exe' -and $_.CommandLine -match 'AutomationTool|UnrealBuildTool')) })
}
function Idle {
  if(@(Foreign).Count){throw 'Outside native job now active'}
  $ss=Get-CimInstance Win32_OperatingSystem
  $g=(nvidia-smi --query-gpu=utilization.gpu,memory.used --format=csv,noheader,nounits | Select-Object -First 1) -split ','
  if($g.Count -ne 2 -or [int]$g[0] -ge 8 -or [int]$g[1] -ge 2048 -or $ss.FreePhysicalMemory -lt 10MB -or $ss.FreeVirtualMemory -lt 12MB){throw 'Native headroom insufficient'}
}
function Smoke([string]$mode,[string]$expected,[string]$ship,[string]$evidence) {
  Idle
  $user=Join-Path $evidence ($mode+'-user')
  $report=Join-Path $evidence ($mode+'.txt')
  $args="-SimAppVenueWalls -unattended -nosound -NoCrashDialog -NullRHI -SimAppRaceMenuTest=$mode -SimAppRaceMenuTestRain -SimAppRaceMenuTestDamage -SimAppSeed=1812594824 -SimAppPreroll=2"+" -UserDir=""$user"" -SimAppRaceMenuReport=""$report"""
  $p=Start-Process -FilePath $ship -WorkingDirectory $archive -ArgumentList $args -WindowStyle Hidden -PassThru
  try{
    $deadline=(Get-Date).AddSeconds(150)
    while(!$p.WaitForExit(1300)){
      if((Get-Date) -gt $deadline){throw "$mode did not finish"}
      if(@(Foreign $p.Id).Count){throw 'Foreign process during candidate smoke'}
    }
    if($p.ExitCode){throw "$mode exited $($p.ExitCode)"}
    $result=(Get-Content $report -Raw).Trim()
    if($result -notmatch $expected){throw "$mode report mismatch $result"}
    $result
  }finally{if(!$p.HasExited){$p.Kill();$null=$p.WaitForExit(5000)}}
}
Check-State
if(!$Run){'Read-only source preflight passes; no compose or smoke executed.';return}
$l=[IO.File]::Open($leasePath,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::ReadWrite)
$locked=$false
try {
  $l.Lock(0,1); $locked=$true
  1..3|%{Idle;if($_ -lt 3){Start-Sleep 3}}
  Check-State
  if(Test-Path $archive){throw 'Archive path not fresh'}
  New-Item -ItemType Directory -Path $archive | Out-Null
  "RECOMPOSE_BEGIN $(Get-Date -Format HH:mm:ss)"
  robocopy $source $archive /E /COPY:DAT /DCOPY:DAT /R:1 /W:1 /XJ /NFL /NDL /NJH /NJS /NP
  if($LASTEXITCODE -ge 8){throw 'Archive clone failed'}
  Idle
  $pre=Join-Path $kit 'archive-recomposed-receipt.json'
  py -I 'C:\Users\oh12k\racing-weather-damage-native-0e34794d\compose-c3179-release.py' --source $source --live $live --archive $archive --prior-receipt "$baseKit\isolated_archive_receipt.json" --receipt $pre
  if($LASTEXITCODE){throw 'Audio closure/native equivalence failed'}
  Idle
  Set-Location $master
  py -I tools/ue_build/distribution.py package --archive $archive --unrealpak "$engine\Binaries\Win64\UnrealPak.exe"
  if($LASTEXITCODE){throw 'Canonical archive verifier failed'}
  Check-State
  "NATIVE_SMOKES_BEGIN $(Get-Date -Format HH:mm:ss)"
  $e=Join-Path $kit 'staged-menu'
  New-Item -ItemType Directory -Path $e | Out-Null
  $ship=Join-Path $archive 'RaceSpectator\Binaries\Win64\RaceSpectator-Win64-Shipping.exe'
  Smoke 'formula8-key' '^menu=pass.*requested=8 setup_laps=8.*weather=wet matching_tyres=24 damage=on formula=AX-26 grid=24$' $ship $e
  Smoke 'road-click' '^menu=pass.*requested=5 setup_laps=5.*weather=wet matching_tyres=24 damage=on road=ROAD-SPORT models=13 grid=24 family_order=.*?,9$' $ship $e
  Smoke '8-click' '^menu=pass.*requested=8 setup_laps=8.*weather=wet matching_tyres=24 damage=on$' $ship $e
  Check-State
  Idle
  $r=Get-Content $pre -Raw | ConvertFrom-Json
  $r|Add-Member -NotePropertyName menu_cases -NotePropertyValue 3
  $r|Add-Member -NotePropertyName persisted_2d_native_shape_six -NotePropertyValue "$baseKit\native-six-01"
  $r|Add-Member -NotePropertyName persisted_2d_gt3_pit_batch -NotePropertyValue 'C:\Users\oh12k\qa-formula-pitfps-1217\integrated-gt3-2d715a50-44213-20261219-111005'
  $r|ConvertTo-Json -Depth 6|Set-Content (Join-Path $kit 'archive-verification.json') -Encoding UTF8
  "STAGING_COMPLETE $archive"
}finally{if($locked){$l.Unlock(0,1)};$l.Dispose()}

