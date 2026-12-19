param([string]$Exe,[string]$Out,[string]$Extra="")
if (Test-Path $Out) { Remove-Item -Recurse -Force $Out }
New-Item -ItemType Directory -Force $Out | Out-Null
$argList = @('-RenderOffscreen','-unattended','-nosound','-NoCrashDialog','-Windowed','-ForceRes','-ResX=1920','-ResY=1080',
  '-SimAppSeed=1812594824','-SimAppLaps=5','-SimAppPreroll=6','-SimAppSeconds=75','-SimAppVenueWalls',
  "-UserDir=$Out\user","-SimAppOut=$Out","-SimAppTimingReport=$Out\timing.csv")
if ($Extra) { $argList += $Extra.Split(' ') }
$p = Start-Process -FilePath $Exe -ArgumentList $argList -PassThru -WindowStyle Hidden
if (-not $p.WaitForExit(300000)) { $p.Kill(); "timeout" }
"exit=$($p.ExitCode)"
