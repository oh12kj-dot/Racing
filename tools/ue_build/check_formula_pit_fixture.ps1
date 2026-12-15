param([Parameter(Mandatory=$true)][string]$Package,[Parameter(Mandatory=$true)][string]$Out,[switch]$ReportsOnly)
$ErrorActionPreference='Stop'
$root=(New-Item -ItemType Directory -Force $Out).FullName
function Replay([string]$Name,[bool]$Formula,[int]$Laps,[string]$Ops,[int]$Seconds) {
  $dir=(New-Item -ItemType Directory -Force (Join-Path $root $Name)).FullName
  $a=@('-SimAppVenueWalls','-NullRHI','-unattended','-nosound','-NoCrashDialog','-Windowed','-SimAppSeed=3','-SimAppPreroll=1',"-SimAppLaps=$Laps","-SimAppSeconds=$Seconds","-UserDir=$dir/user","-SimAppOut=$dir","-SimAppRaceReport=$dir/race.txt","-SimAppPitCrewReport=$dir/crew.txt",('-SimAppScript="'+$Ops+'"'))
  if($Formula){$a+='-SimAppFormula'}
  $p=Start-Process -FilePath "$Package/RaceSpectator.exe" -WorkingDirectory $Package -ArgumentList $a -WindowStyle Hidden -PassThru
  if(!$p.WaitForExit(420000)) {throw "$Name native timed out"}
  if($p.ExitCode) {throw "$Name native exit $($p.ExitCode)"}
}
if(!$ReportsOnly){
Replay 'formula8' $true 8 'pause;wait:.10;pitcrewstate:grid;pitseek:1,-12;wait:.10;pitcrewstate:before;pitseek:1,-.45;wait:.10;pitcrewstate:hold;pitseek:1,3.40;wait:.10;pitcrewstate:release0;pitseek:1,3.60;wait:.10;pitcrewstate:release1;pitseek:1,3.85;wait:.10;pitcrewstate:release2;pitseek:1,4.10;wait:.10;pitcrewstate:release3;pitseek:1,9;wait:.10;pitcrewstate:after;pitseek:1,-12;wait:.10;pitcrewstate:rewind;quit' 460
Replay 'formula5' $true 5 'pause;wait:.10;pitcrewstate:grid;quit' 12
Replay 'gt3' $false 8 'pause;wait:.10;pitcrewstate:grid;quit' 12
}
Get-ChildItem $root -Recurse -Filter 'crew.txt.*' | Where-Object Name -like 'crew.txt.*' | ForEach-Object {
  $_.Directory.Name + '/' + $_.Name
  Get-Content -LiteralPath $_.FullName | Select-String 'formula_pit_|selected_cue|selected_pit_phase|approach_workers|active_crew|selected_workers|selected_box'
}


function Metric([string]$file,[string]$key) {
 $value=Get-Content -LiteralPath $file | Where-Object {$_ -like "$key=*"} | Select-Object -First 1
 if(!$value){throw "Missing $key in $file"}
 [int]$value.Split('=')[1]
}
$formula8=(Get-ChildItem "$root/formula8" -File -Filter 'crew.txt.*' | Where-Object Name -like 'crew.txt.*')
if($formula8.Count -ne 9){throw "Expected 9 F1-8 reports, got $($formula8.Count)"}
foreach($f in @($formula8) + @(Get-Item "$root/formula5/crew.txt.grid")){
 if((Metric $f.FullName 'formula_pit_fixtures') -ne 24){throw "Missing fixed fixture: $($f.FullName)"}
}
if((Metric "$root/formula8/crew.txt.grid" 'formula_pit_red') -ne 0 -or (Metric "$root/formula8/crew.txt.grid" 'formula_pit_green') -ne 0){throw 'Unclaimed bay active at grid'}
if((Metric "$root/formula8/crew.txt.hold" 'formula_pit_red') -lt 1){throw 'No red hold light'}
if((Metric "$root/formula8/crew.txt.rewind" 'formula_pit_green') -ne 0){throw 'Green persisted across rewind'}
if((Metric "$root/gt3/crew.txt.grid" 'formula_pit_fixtures') -ne 0){throw 'Formula fixture appeared in GT3'}
$green=@($formula8 | Where-Object { $_.Name -match 'release' -and (Metric $_.FullName 'selected_cue') -eq 2 -and (Metric $_.FullName 'formula_pit_green') -gt 0 })
if(!$green.Count){throw 'Selected recorded release did not show green'}
'Verified 24 fixed F1 fixtures at grid, arrival, stop, departure and rewind, and kept GT3 clear.'

