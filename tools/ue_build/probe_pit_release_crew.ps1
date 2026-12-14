param([Parameter(Mandatory=$true)][string]$Package,[Parameter(Mandatory=$true)][string]$Output,[switch]$Formula,[switch]$Wet,[switch]$Render,[switch]$Fixed,[int]$Seed=3,[int]$Seconds=470,[int]$Bays=5,[int]$BayStart=1,[string]$AgeList='')
$ErrorActionPreference='Stop'
$out=(New-Item -ItemType Directory -Force $Output).FullName
$ops='pause;key:Tab;'
$times=if($Formula){@(-1.6,-.45,.12,.85,1.30,1.65,2.10,2.65,2.98,3.15,3.30,3.45,3.55,3.65,3.8,4.05,4.35,4.8,5.25,6.,8.,10.,12.,15.,18.,20.)}else{@(-1.6,-.45,.15,2.53,5.69,7.83,8.92,9.03,9.20,9.38,9.52,9.68,9.83,10.0,10.20,10.45,10.7,11.1,11.6,12.3,13.5,15.,18.,20.)}
if($AgeList){$times=$AgeList.Split(',') | ForEach-Object {[double]::Parse($_,[cultureinfo]::InvariantCulture)}}
for($i=$BayStart;$i -lt ($BayStart+$Bays);$i++){
 for($j=0;$j -lt $times.Count;$j++){
  $t=([double]$times[$j]).ToString('0.000',[cultureinfo]::InvariantCulture)
  $label="b$i-t$($j.ToString('00'))"
  $shot=if($Render){"shot:$label;"}else{''}
  $ops+="pitseek:$i,$t;wait:.08;pitcrewstate:$label;$shot"
 }
}
$ops+='quit'
$mode=if($Render){'-RenderOffscreen'}else{'-NullRHI'}
$a=@('-SimAppVenueWalls',$mode,'-unattended','-nosound','-NoCrashDialog','-Windowed','-ResX=1350','-ResY=760',"-SimAppSeed=$Seed",'-SimAppPreroll=1','-SimAppLaps=8',("-SimAppSeconds="+$Seconds),"-UserDir=$out/user","-SimAppOut=$out","-SimAppRaceReport=$out/race.txt","-SimAppPitCrewReport=$out/crew.txt",('-SimAppScript="'+$ops+'"'))
if($Formula){$a+='-SimAppFormula'}
if($Wet){$a+='-SimAppLightRain'}
if($Fixed){$a+='-SimAppFixedPitProbe'}
$p=Start-Process -FilePath "$Package/RaceSpectator.exe" -ArgumentList $a -WorkingDirectory $Package -WindowStyle Hidden -PassThru
if(!$p.WaitForExit(420000)){throw 'Crew capture timed out'}
if($p.ExitCode){throw "Native exit $($p.ExitCode)"}
Get-ChildItem "$out/crew.txt.*" | Measure-Object
Get-Content "$out/crew.txt" | Select-String 'chassis|wheel_body|lane_side_no_room|held_withdrawal|crew_red|crew_green|crew_premature|controller'
