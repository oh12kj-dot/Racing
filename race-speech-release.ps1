param([ValidateSet('Stage','Run','Menu','Publish')][string]$Action,[string]$Case,[int]$Laps=8,[int]$Seed=91,[int]$Preroll=2,[string]$Ops,[switch]$Device)
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/../..").Path
$old=Join-Path $root 'dist\RaceSpectator-cabin-mix-20261212'
$new=Join-Path $root 'dist\RaceSpectator-race-speech-r2-20261212'
$link=Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Race Spectator.lnk'
$w=New-Object -ComObject WScript.Shell
$exe='RaceSpectator/Binaries/Win64/RaceSpectator-Win64-Shipping.exe'
$pdb='RaceSpectator/Binaries/Win64/RaceSpectator-Win64-Shipping.pdb'
function Sha($p){(Get-FileHash -LiteralPath $p).Hash}
if($Action -in 'Run','Menu'){
 $out=(New-Item -ItemType Directory -Force "$PSScriptRoot/build/qa/$Case").FullName
 $cmd=@('-SimAppVenueWalls','-unattended','-notrace','-NoCrashDialog','-RenderOffscreen','-windowed','-ForceRes','-ResX=960','-ResY=540',"-UserDir=$out/User",'-NullRHI')
 if($Action -eq 'Menu'){
  $cmd+=@("-SimAppRaceMenuTest=$Case","-SimAppRaceMenuReport=$out/result.txt",'-nosound')
 } else {
  if(Test-Path "$out/mix.wav"){throw 'Already run'}
  $cmd+=@("-SimAppLaps=$Laps","-SimAppSeed=$Seed","-SimAppPreroll=$Preroll","-SimAppOut=$out","-SimAppAudioCapture=$out/mix.wav","-SimAppRaceReport=$out/race.txt",('-SimAppScript="'+$Ops+'"'))
  if($Device){$cmd+='-SimAppAudioSilentDeviceCheck'}else{$cmd+='-nosound'}
 }
 $p=Start-Process "$new/RaceSpectator.exe" -ArgumentList $cmd -WorkingDirectory $new -WindowStyle Hidden -PassThru
 if(!$p.WaitForExit(310000)){throw "QA timeout: $Case"}
 if($p.ExitCode -ne 0){throw "QA failed $Case exit=$($p.ExitCode)"}
 if($Action -eq 'Menu'){Get-Content "$out/result.txt";return}
 if(!(Test-Path "$out/mix.wav.txt") -or !(Test-Path "$out/race.txt")){throw "No QA output $Case"}
 Get-Content "$out/mix.wav.txt" | Select-String 'speech kind|speech_mode|radio_samples|commentary_samples|peak|device_'
 return
}
if($Action -eq 'Stage'){
 if(!(Test-Path "$old/RaceSpectator.exe")){throw 'Missing cabin baseline'}
 robocopy $old $new /E /XD Saved /NFL /NDL /NJH /NJS /NP | Out-Null
 if($LASTEXITCODE -ge 8){throw 'Clone failed'}
 foreach($f in $exe,$pdb){
  Copy-Item -LiteralPath "$PSScriptRoot/ue/Binaries/Win64/$(Split-Path $f -Leaf)" -Destination "$new/$f" -Force
 }
 foreach($i in 0..26){
  Copy-Item -LiteralPath "$PSScriptRoot/build/race-speech-generated/voice-$i.wav" -Destination "$new/RaceSpectator/SimAssets/Audio/" -Force
 }
 Copy-Item -LiteralPath "$PSScriptRoot/tools/ue_build/package_readme.txt" -Destination "$new/README.txt" -Force
 $files=foreach($file in (Get-ChildItem $new -Recurse -File | Where-Object {$_.FullName -notmatch '\\Saved\\'})){
   $rel=$file.FullName.Substring($new.Length+1)
   $h=Sha $file.FullName
   if(($rel -replace '\\','/') -notin @($exe,$pdb,'README.txt') -and $rel -notmatch '\\Audio\\voice-\d+\.wav$' -and $h -ne (Sha "$old/$rel")){throw "Unexpected package diff: $rel"}
   @{rel=$rel;sha=$h}
 }
 $files|ConvertTo-Json|Set-Content "$PSScriptRoot/build/stage.json" -Encoding utf8
 if((Sha "$new/$exe") -eq (Sha "$old/$exe")){throw 'Identical game binary'}
 Write-Output "Staged $($files.Count) files, game SHA256 $(Sha "$new/$exe")"
 return
}
$cur=$w.CreateShortcut($link)
if($cur.TargetPath -ine "$old\RaceSpectator.exe" -or $cur.WorkingDirectory -ine $old -or $cur.Arguments -cne '-SimAppVenueWalls'){throw 'Shortcut changed; not publishing'}
if(!(Test-Path "$PSScriptRoot/build/qualified.txt")){throw 'Needs QA'}
foreach($f in (Get-Content "$PSScriptRoot/build/stage.json" -Raw|ConvertFrom-Json)){
 if((Sha "$new/$($f.rel)") -ne $f.sha){throw "Candidate changed: $($f.rel)"}
}
if(Test-Path "$old/RaceSpectator/Saved"){
 robocopy "$old/RaceSpectator/Saved" "$new/RaceSpectator/Saved" /E /XD Logs Screenshots Crashes /NFL /NDL /NJH /NJS /NP | Out-Null
 if($LASTEXITCODE -ge 8){throw 'Settings copy failed'}
}
$backup="$PSScriptRoot/build/prior-Race Spectator.lnk"
if(Test-Path $backup){throw 'Backup exists'}
Copy-Item -LiteralPath $link -Destination $backup
try{
 $cur.TargetPath="$new\RaceSpectator.exe";$cur.WorkingDirectory=$new;$cur.Save()
 $verified=$w.CreateShortcut($link)
 if($verified.TargetPath -ine "$new\RaceSpectator.exe" -or $verified.WorkingDirectory -ine $new -or $verified.Arguments -cne '-SimAppVenueWalls'){throw 'Shortcut readback failed'}
 $verified | Format-List TargetPath,WorkingDirectory,Arguments
} catch {Copy-Item -LiteralPath $backup -Destination $link -Force;throw}

