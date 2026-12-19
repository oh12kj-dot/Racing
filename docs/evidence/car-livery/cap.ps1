param(
  [Parameter(Mandatory=$true)][string]$Exe,
  [Parameter(Mandatory=$true)][string]$Out,
  [string]$Extra = "",
  [string]$Cars = "1,2,3,4,5",
  [string]$Angles = "front,left,right,rear,aftleft,aftright",
  [double]$Seek = 2,
  [string]$Views = ""
)
if (Test-Path $Out) { Remove-Item -Recurse -Force $Out }
New-Item -ItemType Directory -Force $Out | Out-Null
$ops = @('wait:2','pause',"seek:$Seek",'wait:0.8')
foreach ($c in $Cars.Split(',')) { foreach ($a in $Angles.Split(',')) {
  if (-not $a) { continue }
  $ops += "venueview:qaref_${a}_$c"; $ops += 'wait:0.45'; $ops += "shot:car${c}_$a" } }
if ($Views) { $ops += "seek:9"; $ops += 'wait:0.8'
  foreach ($v in $Views.Split(',')) { $ops += "venueview:$v"; $ops += 'wait:0.5'; $ops += "shot:v_$v" } }
$ops += 'quit'
$script = $ops -join ';'
$pre = @(); if ($Exe -like "*UnrealEditor*") { $pre = @("C:\AI\App_Dev\Racing\ue\RaceSpectator.uproject","-game","-NoSplash") }
$argList = $pre + @('-RenderOffscreen','-unattended','-nosound','-NoCrashDialog','-Windowed','-ForceRes','-ResX=1920','-ResY=1080',
  '-SimAppSeed=1812594824','-SimAppLaps=1','-SimAppPreroll=6','-SimAppSeconds=60','-SimAppVenueWalls',
  "-UserDir=$Out\user","-SimAppOut=$Out","-SimAppScript=`"$script`"")
if ($Extra) { $argList += $Extra.Split(' ') }
$sw = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath $Exe -ArgumentList $argList -PassThru -WindowStyle Hidden
if (-not $p.WaitForExit(420000)) { $p.Kill(); Write-Output "timeout" }
Write-Output "exit=$($p.ExitCode) sec=$([int]$sw.Elapsed.TotalSeconds)"
(Get-ChildItem $Out -Filter *.png | Measure-Object).Count
