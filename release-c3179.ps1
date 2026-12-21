
param([switch]$CommitRelease)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$old='047a11c3dee101ebbe0ade5b252c089e049a2171'
$new='c3179bed51d7520a2dff54037f3ac58fd325bbc2'
$remoteExpected='2d715a50f0816558820f61507d07fe6cb3e7929a'
$summary='C:\Users\oh12k\racing-ireland-merge-release-c3179bed'
$master='C:\Users\oh12k\racing-road-four-master-sync'
$candidate='C:\Users\oh12k\racing-road-four-master-sync'
$dist='C:\AI\App_Dev\Racing\dist'
$live=Join-Path $dist 'RaceSpectator'
$link=Join-Path ([Environment]::GetFolderPath('Desktop')) 'Race Spectator.lnk'
$baseArgs='-SimAppVenueWalls'
$run=(Get-Date -Format yyyyMMdd-HHmmss)
$stage=Join-Path $dist "RaceSpectator-stage-c3179bed-$run"
$back=Join-Path $dist "RaceSpectator-rollback-047a11c3-$run"
$failed=Join-Path $dist "RaceSpectator-failed-c3179bed-$run"
$lockPath=Join-Path $dist '.racespectator-release.lock'
$evidence=Join-Path $summary "install-$run"
$audit=Get-Content "$summary\archive-verification.json" -Raw | ConvertFrom-Json
$archive=[IO.Path]::GetFullPath($audit.archive)
$mainExe=Join-Path $live 'RaceSpectator.exe'
$shipExe=Join-Path $live 'RaceSpectator\Binaries\Win64\RaceSpectator-Win64-Shipping.exe'
$smokePids=@{}
$published=$false
$publishAttempted=$false
$installed=$false
$oldMoved=$false
$lease=$null
$leaseOwned=$false
$shared=$null
$sharedLocked=$false
function Invoke-Git([string]$where,[string[]]$opts) {
  $v=& git -C $where @opts
  if($LASTEXITCODE){throw "git failed ($LASTEXITCODE) in ${where}: $opts"}
  $v
}
function Marker([string]$package){ (Get-Content -LiteralPath (Join-Path $package 'SOURCE_COMMIT.txt') -Raw).Trim() }
function Remote-Master {
  $r=@(Invoke-Git $master @('ls-remote','--exit-code','origin','refs/heads/master'))
  if($r.Count -ne 1 -or $r[0] -notmatch '^([0-9a-f]{40})\s+refs/heads/master$'){throw 'Unexpected direct origin master result'}
  $Matches[1]
}
function Check-Idle {
  $busy=@(Get-CimInstance Win32_Process | Where-Object { $_.Name -match '^(UnrealEditor.*|RaceSpectator.*|UbaAgent|cl|rustc|cargo|link|MSBuild)\.exe$' -or ($_.Name -eq 'dotnet.exe' -and $_.CommandLine -match 'AutomationTool|UnrealBuildTool') })
  if($busy.Count){$busy|ForEach-Object{"Busy: $($_.Name) $($_.ProcessId)"};throw 'Race Spectator/build process active; releasing without replacing package'}
  $sys=Get-CimInstance Win32_OperatingSystem
  $gpu=(nvidia-smi --query-gpu=utilization.gpu,memory.used --format=csv,noheader,nounits | Select-Object -First 1) -split ','
  if($gpu.Count -ne 2 -or [int]$gpu[0] -ge 8 -or [int]$gpu[1] -ge 2048 -or $sys.FreePhysicalMemory -lt 10MB -or $sys.FreeVirtualMemory -lt 12MB){throw 'Machine is not in an uncontended smoke-test state'}
}
function Test-Paths {
  $parent=[IO.Path]::GetFullPath($dist).TrimEnd('\')
  if((Resolve-Path -LiteralPath $dist).Path.TrimEnd('\') -ne $parent -or ((Get-Item $dist).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Unexpected release parent'}
  foreach($p in @($live,$stage,$back,$failed)){
    $full=[IO.Path]::GetFullPath($p)
    if([IO.Path]::GetDirectoryName($full).TrimEnd('\') -ne $parent -or $full -notlike (Join-Path $parent 'RaceSpectator*')){throw "Unexpected release path $full"}
    if((Test-Path -LiteralPath $full) -and ((Get-Item -LiteralPath $full).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Reparse point refused: $full"}
  }
  if($archive -notlike "$candidate\target\app1\package_Shipping_*\Windows" -or (Resolve-Path -LiteralPath $archive).Path -ne $archive){throw 'Unapproved archive path'}
}
function Check-Shortcut([string]$expectHash){
  $h=(Get-FileHash -LiteralPath $link -Algorithm SHA256).Hash
  if($expectHash -and $h -ne $expectHash){throw 'The desktop shortcut changed'}
  $sc=(New-Object -ComObject WScript.Shell).CreateShortcut($link)
  if($sc.TargetPath -ine $mainExe -or $sc.Arguments -cne $baseArgs){throw 'Unexpected shortcut configuration'}
  $h
}
function Check-Release([string]$package){
  if((Marker $package) -ne $new){throw "Unexpected release stamp in $package"}
  foreach($item in $audit.files){
    $f=Join-Path $package $item.file
    if((Get-Item -LiteralPath $f).Length -ne $item.bytes -or (Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash -ne $item.sha256){throw "Release hash mismatch: $f"}
  }
}
function Copy-Directory([string]$from,[string]$to){
  & robocopy $from $to /E /COPY:DAT /DCOPY:DAT /R:1 /W:1 /XJ /NFL /NDL /NJH /NJS /NP
  if($LASTEXITCODE -ge 8){throw "Robocopy failed: $LASTEXITCODE : $from"}
}
function Compare-Audio([string]$a,[string]$b) {
  $relative='RaceSpectator\SimAssets\Audio'
  $left=@(Get-ChildItem -LiteralPath (Join-Path $a $relative) -File | Sort-Object Name)
  $right=@(Get-ChildItem -LiteralPath (Join-Path $b $relative) -File | Sort-Object Name)
  if($left.Count -ne 3007 -or $right.Count -ne $left.Count){throw 'Audio inventory count changed'}
  for($i=0;$i -lt $left.Count;$i++){
    if($left[$i].Name -cne $right[$i].Name -or $left[$i].Length -ne $right[$i].Length -or
      (Get-FileHash -LiteralPath $left[$i].FullName -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $right[$i].FullName -Algorithm SHA256).Hash){throw "Audio differs: $($left[$i].Name)"}
  }
}
function Confirm-Master {
  if((Invoke-Git $master @('branch','--show-current')) -ne 'master' -or (Invoke-Git $master @('rev-parse','HEAD')) -ne $new -or @(Invoke-Git $master @('status','--porcelain=v1')).Count){throw 'Master checkout changed or dirty'}
  if((Remote-Master) -ne $remoteExpected){throw 'Direct remote changed; stop without publishing'}
  foreach($ref in @($old,$remoteExpected)){Invoke-Git $master @('merge-base','--is-ancestor',$ref,$new)|Out-Null}
}
function Remember-Children([int]$p){
  $processes=@(Get-CimInstance Win32_Process)
  $known=@($p)+@($smokePids.Keys)
  foreach($row in $processes){
    if($row.Name -notmatch '^RaceSpectator(-Win64-Shipping)?\.exe$' -or $row.ExecutablePath -notin @($mainExe,$shipExe)){continue}
    if($row.ProcessId -eq $p -or $row.ParentProcessId -in $known){
      $smokePids[[int]$row.ProcessId]=$row.CreationDate
    }
  }
}
function Close-Owned-Smoke {
  foreach($id in @($smokePids.Keys)){
    $row=Get-CimInstance Win32_Process -Filter "ProcessId=$id" -ErrorAction SilentlyContinue
    if(!$row -or $row.CreationDate -ne $smokePids[$id] -or $row.ExecutablePath -notin @($mainExe,$shipExe)){continue}
    $p=Get-Process -Id $id -ErrorAction SilentlyContinue
    if(!$p) {continue}
    if($p.MainWindowHandle -ne 0) {
      $null=$p.CloseMainWindow()
      if($p.WaitForExit(4000)){continue}
    }
    $row=Get-CimInstance Win32_Process -Filter "ProcessId=$id" -ErrorAction SilentlyContinue
    if($row -and $row.CreationDate -eq $smokePids[$id] -and $row.ExecutablePath -in @($mainExe,$shipExe)){Stop-Process -Id $id -ErrorAction SilentlyContinue}
  }
  Start-Sleep -Milliseconds 700
}
function Invoke-ExactMenuSmoke {
  $report=Join-Path $evidence 'actual-target-formula8-rain-damage.txt'
  $user=Join-Path $evidence 'isolated-user'
  $argv=$baseArgs+' -unattended -nosound -NoCrashDialog -NullRHI -SimAppRaceMenuTest=formula8-key -SimAppRaceMenuTestRain -SimAppRaceMenuTestDamage -SimAppSeed=1812594824 -SimAppPreroll=2 -UserDir="'+$user+'" -SimAppRaceMenuReport="'+$report+'"'
  $p=Start-Process -FilePath $mainExe -ArgumentList $argv -WorkingDirectory $live -WindowStyle Hidden -PassThru
  try {
    $end=(Get-Date).AddSeconds(120)
    do {Remember-Children $p.Id; if(!$p.WaitForExit(800)){continue};break} while((Get-Date) -lt $end)
    if(!$p.HasExited -or $p.ExitCode -ne 0){throw 'Installed menu smoke did not exit cleanly'}
    $value=(Get-Content -LiteralPath $report -Raw).Trim()
    if($value -notmatch '^menu=pass input=key requested=8 setup_laps=8 .*weather=wet matching_tyres=24 damage=on formula=AX-26 grid=24$'){throw "Installed menu smoke did not validate exact state: $value"}
    $value
  } finally {Remember-Children $p.Id; Close-Owned-Smoke}
}
function Invoke-OriginalLink {
  $p=Start-Process -FilePath $link -WorkingDirectory $live -WindowStyle Hidden -PassThru
  if(!$p){throw 'Original shortcut did not return an owned process'}
  try {
    $end=(Get-Date).AddSeconds(35)
    do {
      Remember-Children $p.Id
      foreach($id in @($smokePids.Keys)){
        $row=Get-CimInstance Win32_Process -Filter "ProcessId=$id" -ErrorAction SilentlyContinue
        if(!$row -or $row.CreationDate -ne $smokePids[$id] -or $row.ExecutablePath -ine $shipExe){continue}
        $proc=Get-Process -Id $id -ErrorAction SilentlyContinue
        if($proc -and $proc.MainWindowHandle -ne 0 -and $proc.Responding){
          if($row.CommandLine -notmatch '(?:^|\s)-SimAppVenueWalls(?:\s|$)' -or $row.CommandLine -match 'SimAppRaceMenuTest|NullRHI'){throw 'Unexpected bare shortcut runtime arguments'}
          [ordered]@{pid=$id;image=$row.ExecutablePath;window_title=$proc.MainWindowTitle;responsive=$proc.Responding;argument=$baseArgs}|ConvertTo-Json|Set-Content -LiteralPath "$evidence\actual-shortcut-smoke.json" -Encoding utf8
          Start-Sleep -Seconds 2
          $proc.Refresh()
          if($proc.HasExited -or !$proc.Responding){throw 'Original link startup did not remain responsive'}
          return
        }
      }
      if($p.HasExited -and !$smokePids.Count){break}
      Start-Sleep -Milliseconds 500
    } while((Get-Date) -lt $end)
    throw 'Original shortcut did not produce an owned responsive Shipping window'
  } finally {Remember-Children $p.Id; Close-Owned-Smoke}
}
Test-Paths
if($audit.candidate -ne $new -or $audit.menu_cases -ne 3 -or $audit.audio_files_exact -ne 3007){throw 'Unexpected archived test summary'}
if((Invoke-Git $candidate @('rev-parse','HEAD')) -ne $new -or @(Invoke-Git $candidate @('status','--porcelain=v1')).Count){throw 'Source candidate changed or dirty'}
if((Marker $live) -ne $old){throw 'Live release already moved'}
$shortcutHash=Check-Shortcut ''
Confirm-Master
Check-Release $archive
if(!$CommitRelease){"Read-only release preflight passes; candidate remains uninstalled.";return}
try {
  $sharedPath=Join-Path $env:USERPROFILE 'racing-sol-road-metrology\whole-r8\native-model-resource.lease'
  $shared=[IO.File]::Open($sharedPath,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::ReadWrite)
  $shared.Lock(0,1)
  $sharedLocked=$true
  $lease=[IO.File]::Open($lockPath,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
  $leaseOwned=$true
  $lockInfo=[Text.Encoding]::ASCII.GetBytes("PID=$PID candidate=$new")
  $lease.Write($lockInfo,0,$lockInfo.Length)
  $lease.Flush()
  New-Item -ItemType Directory -Path $evidence | Out-Null
  Start-Transcript -LiteralPath "$evidence\release-transcript.txt"
  $transcript=$true
  1..3|ForEach-Object{Check-Idle; if($_ -lt 3){Start-Sleep -Seconds 3}}
  Copy-Directory $archive $stage
  Check-Release $stage
  Compare-Audio $archive $stage
  foreach($rel in @('Saved','RaceSpectator\Saved')){
    $from=Join-Path $live $rel
    if(Test-Path -LiteralPath $from){Copy-Directory $from (Join-Path $stage $rel)}
  }
  Check-Idle
  Test-Paths
  Confirm-Master
  if((Marker $live) -ne $old -or (Test-Path -LiteralPath $back) -or (Test-Path -LiteralPath $failed)){throw 'Release paths changed before swap'}
  $null=Check-Shortcut $shortcutHash
  [IO.Directory]::Move($live,$back)
  $oldMoved=$true
  [IO.Directory]::Move($stage,$live)
  $installed=$true
  if((Marker $live) -ne $new -or (Marker $back) -ne $old){throw 'Unexpected release markers after swap'}
  Check-Idle
  Invoke-OriginalLink
  Check-Idle
  Invoke-ExactMenuSmoke
  Check-Idle
  $null=Check-Shortcut $shortcutHash
  Confirm-Master
  if((Marker $live) -ne $new){throw 'Installed candidate changed after smoke'}
  $publishAttempted=$true
  Invoke-Git $master @('push','origin',"$($new):refs/heads/master")
  $published=$true
  if((Remote-Master) -ne $new){throw 'Remote verification after push did not match'}
  Invoke-Git $master @('fetch','origin','refs/heads/master:refs/remotes/origin/master')
  if((Invoke-Git $master @('rev-parse','refs/remotes/origin/master')) -ne $new){throw 'Remote tracking ref did not match published candidate'}
  Invoke-Git $master @('merge','--ff-only',$new)
  $local=Invoke-Git $master @('rev-parse','HEAD')
  $remote=Remote-Master
  if($local -ne $new -or $remote -ne $new -or (Marker $live) -ne $new -or @(Invoke-Git $master @('status','--porcelain=v1')).Count){throw 'Final commit alignment failed'}
  $null=Check-Shortcut $shortcutHash
  [ordered]@{installed=(Marker $live);local_master=$local;remote_master=$remote;backup=$back;package=$archive;shortcut_hash=$shortcutHash;audio_files_exact=3007;menu_cases=3}|ConvertTo-Json|Set-Content -LiteralPath "$evidence\release-verification.json" -Encoding utf8
  "RELEASE_OK $new $evidence"
} catch {
  Write-Warning $_.Exception.Message
  if($publishAttempted -and !$published) {
    try { if((Remote-Master) -ne $remoteExpected){$published=$true;Write-Warning 'Remote changed during push; retain checked install and backup until git state is reviewed'} }
    catch {$published=$true;Write-Warning 'Push outcome unverified; retain checked install and backup rather than diverge by rolling back blindly'}
  }
  if($oldMoved -and !$published) {
    Close-Owned-Smoke
    $appAlive=@(Get-CimInstance Win32_Process | Where-Object {$_.Name -match '^RaceSpectator(-Win64-Shipping)?\.exe$' -and $_.ExecutablePath -in @($mainExe,$shipExe)})
    Test-Paths
    if(!$appAlive.Count -and (Marker $back) -eq $old) {
      if($installed -and (Test-Path -LiteralPath $live) -and (Marker $live) -eq $new){[IO.Directory]::Move($live,$failed)}
      if(!(Test-Path -LiteralPath $live)){[IO.Directory]::Move($back,$live); "ROLLBACK_OK $old"} else {Write-Warning 'Live path unexpectedly changed; old install retained at backup; manual recovery required'}
    } else {Write-Warning 'An app is still alive or rollback marker changed; do not replace running view; old package retained'}
  }
  throw
} finally {
  if((Get-Variable transcript -ErrorAction SilentlyContinue) -and $transcript){Stop-Transcript}
  if($lease){$lease.Dispose()}
  if($shared){if($sharedLocked){$shared.Unlock(0,1)};$shared.Dispose()}
  if($leaseOwned){Remove-Item -LiteralPath $lockPath -ErrorAction SilentlyContinue}
}

