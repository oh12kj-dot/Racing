$ErrorActionPreference='Stop'
$d=$PSScriptRoot
$stage="$d/native-stage"
$out="$d/hud-images-final"
New-Item -ItemType Directory -Force $out | Out-Null
$script=@('pause','waitframes:360','seek:1.75','shot:grid','seek:4','key:I','play','wait:0.2','pause','shot:cabin','play','wait:0.1','shot:cabin_sparse','quit') -join ';'
$P=Start-Process -FilePath "$stage/RaceSpectator.exe" -WindowStyle Hidden -WorkingDirectory $stage -ArgumentList @('-SimAppVenueWalls','-RenderOffscreen','-nosound','-unattended','-nosplash','-windowed','-ResX=1280','-ResY=720',"-UserDir=$d/render-settings",'-SimAppLaps=1','-SimAppSeed=91',"-SimAppOut=$out","-SimAppScript=`"$script`"") -PassThru
if(!$P.WaitForExit(100000)){Stop-Process -Id $P.Id; throw 'offscreen test timeout'}
Get-ChildItem -LiteralPath $out -Filter '*.png' | Select-Object Name,Length

