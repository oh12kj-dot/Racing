param([Parameter(Mandatory=$true)][string]$Package,[int]$Laps=5,[string]$Seed='1812594824',[string]$Samples='3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20')
$ErrorActionPreference='Stop'
$d=$PSScriptRoot
$stage=(Resolve-Path -LiteralPath $Package).Path
$last=($Samples.Split(',') | ForEach-Object {[double]$_} | Measure-Object -Maximum).Maximum
$runlabel="$Laps-$Seed"
$report="$d/combined-broadcast-$runlabel.txt"
$out="$d/combined-images-$runlabel"
New-Item -ItemType Directory -Force $out | Out-Null
$script=@('pause',"waitframes:$([int](($last+1)*60))")
foreach ($T in $Samples.Split(',')){ $script+=@("seek:$T","wait:0.12","broadcaststate:auto-$T") }
if($Laps -eq 5){ $script+=@('seek:5','play','wait:1.25','broadcaststate:natural-6','wait:2.2','broadcaststate:natural-8','wait:1.1','broadcaststate:natural-9','wait:2','broadcaststate:natural-11','pause') }
$script+=@('key:I','broadcaststate:cockpit_no_card','key:I','select:1','broadcaststate:manual_no_card','quit')
$S=$script -join ';'
$P=Start-Process -FilePath "$stage/RaceSpectator.exe" -WindowStyle Hidden -WorkingDirectory $stage -ArgumentList @(
  '-SimAppVenueWalls','-nullrhi','-nosound','-unattended','-nosplash',"-UserDir=$d/combined-user-$runlabel",
  "-SimAppLaps=$Laps","-SimAppSeed=$Seed","-SimAppBroadcastHudReport=$report","-SimAppScript=`"$S`"") -PassThru
if(!$P.WaitForExit(180000)){Stop-Process -Id $P.Id;throw 'combined native sample timeout'}
if($P.ExitCode -ne 0){throw ('app exit '+$P.ExitCode)}
Get-Content -LiteralPath $report
