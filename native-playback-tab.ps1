param([Parameter(Mandatory=$true)][string]$Package)
$ErrorActionPreference='Stop'
$d=$PSScriptRoot
$stage=(Resolve-Path -LiteralPath $Package).Path
$report="$d/playback-tab-report.txt"
$ops=@(
 'pause','waitframes:360','seek:5','play','broadcaststate:outside_visible','key:Tab','broadcaststate:outside_hidden',
 'pause','key:H','broadcaststate:outside_hidden_pause_help','key:H','hudsettings','broadcaststate:outside_no_hidden_button',
 'key:Tab','hudsettings','broadcaststate:outside_settings','settingspanel','broadcaststate:outside_restored_pause',
 'play','key:I','broadcaststate:cabin_hidden','key:Tab','broadcaststate:cabin_revealed','hudsettings',
 'broadcaststate:cabin_settings','settingspanel','broadcaststate:cabin_after_settings','key:Tab','broadcaststate:cabin_recaptured',
 'pause','key:H','broadcaststate:cabin_hidden_pause_help','key:H','broadcaststate:cabin_resume_capture',
 'key:I','broadcaststate:outside_preference','quit'
) -join ';'
$P=Start-Process -FilePath "$stage/RaceSpectator.exe" -WindowStyle Hidden -WorkingDirectory $stage -ArgumentList @(
  '-SimAppVenueWalls','-nullrhi','-nosound','-unattended','-nosplash',"-UserDir=$d/bar-test-user",
  '-SimAppLaps=1','-SimAppSeed=91',"-SimAppBroadcastHudReport=$report","-SimAppScript=`"$ops`"") -PassThru
if(!$P.WaitForExit(120000)){Stop-Process -Id $P.Id;throw 'native bar test timed out'}
if($P.ExitCode -ne 0){throw "native bar return $($P.ExitCode)"}
$rows=@{}
Get-Content -LiteralPath $report | ForEach-Object {
  $fields=$_.Split("`t"); $v=@{}
  foreach($f in $fields[1..($fields.Count-1)]) {
    $key,$val=$f -split '=',2; $v[$key]=$val
  }
  $rows[$fields[0]]=$v
  $_
}
function Check($tag,$want){
  if(!$rows.ContainsKey($tag)){throw "missing $tag"}
  foreach($k in $want.Keys){if([int]$rows[$tag][$k] -ne $want[$k]){throw "$tag expected $k=$($want[$k]), got $($rows[$tag][$k])"}}
}
Check outside_visible @{ controls=1; paused=0; settings=0 }
Check outside_hidden @{ controls=0; paused=0; settings=0 }
Check outside_hidden_pause_help @{ controls=0; paused=1 }
Check outside_no_hidden_button @{ controls=0; settings=0 }
Check outside_settings @{ controls=1; paused=1; settings=1; cursor=1 }
Check outside_restored_pause @{ controls=1; paused=1; settings=0 }
Check cabin_hidden @{ controls=0; paused=0; capture=1; cursor=0 }
Check cabin_revealed @{ controls=1; paused=0; capture=0; cursor=1 }
Check cabin_settings @{ controls=1; paused=1; settings=1; capture=0; cursor=1 }
Check cabin_after_settings @{ controls=1; paused=0; settings=0; capture=0; cursor=1 }
Check cabin_recaptured @{ controls=0; paused=0; capture=1; cursor=0 }
Check cabin_hidden_pause_help @{ controls=0; paused=1; capture=0; cursor=1 }
Check cabin_resume_capture @{ controls=0; paused=1; capture=1; cursor=0 }
Check outside_preference @{ controls=1; paused=1; capture=0; cursor=1 }
