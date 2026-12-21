from pathlib import Path
s=Path('native-playback-tab.ps1')
t=s.read_text(encoding='utf-8-sig')
t=t.replace('Get-Content -LiteralPath $report',r'''$rows=@{}
Get-Content -LiteralPath $report | ForEach-Object {
  $fields=$_.Split("`t"); $v=@{}
  foreach($f in $fields[1..($fields.Count-1)]) {
    $key,val=$f -split '=',2; $v[$key]=$val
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
Check outside_preference @{ controls=1; paused=1; capture=0; cursor=1 }'''.replace('$key,val','$key,$val'))
s.write_text(t,encoding='utf-8-sig')
