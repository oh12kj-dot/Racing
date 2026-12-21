param([switch]$Formula)
$ErrorActionPreference='Stop'
$shortcut=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) 'Race Spectator.lnk'))
$mode=if($Formula){'formula'}else{'gt3'}
$out=(New-Item -ItemType Directory -Force "$PSScriptRoot/native-$mode").FullName
$ops=if($Formula){'pause;pitseek:1,-.7;wait:.24;pitcrewstate:arrive;pitseek:1,1.2;wait:.24;pitcrewstate:off;pitseek:1,2.65;wait:.24;pitcrewstate:clear;quit'}else{'pause;pitseek:1,-.7;wait:.24;pitcrewstate:arrive;pitseek:1,2.53;wait:.24;pitcrewstate:front;pitseek:1,5.69;wait:.24;pitcrewstate:rear;pitseek:1,8.92;wait:.24;pitcrewstate:clear;quit'}
$a=@($shortcut.Arguments,'-NullRHI','-unattended','-nosound','-NoCrashDialog','-Windowed','-SimAppSeed=1812594824','-SimAppPreroll=1','-SimAppLaps=8','-SimAppSeconds=380',"-UserDir=$out/user","-SimAppOut=$out","-SimAppRaceReport=$out/race.txt","-SimAppPitCrewReport=$out/crew.txt",('-SimAppScript="'+$ops+'"'))
if($Formula){$a+='-SimAppFormula'}
$p=Start-Process -FilePath $shortcut.TargetPath -ArgumentList $a -WorkingDirectory $shortcut.WorkingDirectory -WindowStyle Hidden -PassThru
if(!$p.WaitForExit(300000)){throw 'Native capture timed out'}
if($p.ExitCode){throw "Native failure $($p.ExitCode)"}
Get-ChildItem "$out/crew.txt.*" | ForEach-Object { $_.Name; Get-Content $_.FullName | Select-String 'selected_(.*mask|.*lift|.*crew|.*clear|.*gap|.*service)|blocked|no_room|pose_hash' }
