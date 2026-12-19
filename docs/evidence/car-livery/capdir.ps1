param(
  [Parameter(Mandatory=$true)][string]$Exe,
  [Parameter(Mandatory=$true)][string]$Out,
  [string]$Extra = "",
  [string]$Times = "12,30,48,66,84,100"
)
if (Test-Path $Out) { Remove-Item -Recurse -Force $Out }
New-Item -ItemType Directory -Force $Out | Out-Null
$ops = @('wait:2','pause')
foreach ($t in $Times.Split(',')) { $ops += "seek:$t"; $ops += 'wait:1.2'; $ops += "shot:dir_$t" }
$ops += 'quit'
$script = $ops -join ';'
$pre = @(); if ($Exe -like "*UnrealEditor*") { $pre = @("C:\AI\App_Dev\Racing\ue\RaceSpectator.uproject","-game","-NoSplash") }
$argList = $pre + @('-RenderOffscreen','-unattended','-nosound','-NoCrashDialog','-Windowed','-ForceRes','-ResX=1920','-ResY=1080','-SimAppNoHud',
  '-SimAppSeed=1812594824','-SimAppLaps=2','-SimAppPreroll=6','-SimAppSeconds=60','-SimAppVenueWalls',
  "-UserDir=$Out\user","-SimAppOut=$Out","-SimAppScript=`"$script`"")
if ($Extra) { $argList += $Extra.Split(' ') }
$sw = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath $Exe -ArgumentList $argList -PassThru -WindowStyle Hidden
if (-not $p.WaitForExit(420000)) { $p.Kill(); Write-Output "timeout" }
Write-Output "exit=$($p.ExitCode) sec=$([int]$sw.Elapsed.TotalSeconds)"
(Get-ChildItem $Out -Filter *.png | Measure-Object).Count
