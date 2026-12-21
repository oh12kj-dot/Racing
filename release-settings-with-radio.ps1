param([ValidateSet('Stage','Smoke','Publish')][string]$Action)
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/../..").Path
$prev=Join-Path $root 'dist\RaceSpectator-race-speech-r2-20261212'
$new=Join-Path $root 'dist\RaceSpectator-settings-and-radio-20261212'
$qaRoot=Join-Path $root 'build\settings-panel-work'
$stage=Join-Path $qaRoot 'staged-r3'
$neutral=Join-Path $PSScriptRoot 'build\race-speech-clear-static'
$names=@(0,1,2,3,7,8,9,10,11,12,13,14,26 | ForEach-Object {"RaceSpectator/SimAssets/Audio/voice-$_"+'.wav'})
$manifestFile=Join-Path $PSScriptRoot 'build\settings-and-radio-manifest.json'
function Sha($p){(Get-FileHash -LiteralPath $p).Hash}
if($Action -eq 'Stage'){
 $src=Get-Content "$qaRoot/stage-r3.json" -Raw | ConvertFrom-Json
 if($src.Count -ne 96){throw "Unexpected Settings manifest size: $($src.Count)"}
 foreach($f in $src){
  if((Sha "$stage/$($f.rel)") -ne $f.sha){throw "Settings staging mismatch: $($f.rel)"}
 }
 robocopy $stage $new /E /XD Saved /NFL /NDL /NJH /NJS /NP | Out-Null
 if($LASTEXITCODE -ge 8){throw 'Settings stage copy failed'}
 foreach($f in $names){Copy-Item -LiteralPath (Join-Path $neutral (Split-Path $f -Leaf)) -Destination "$new/$f" -Force}
 $next=foreach($f in $src){
   $digest=Sha "$new/$($f.rel)"
   if(($f.rel -replace '\\','/') -notin $names -and $digest -ne $f.sha){throw "Unexpected combined asset: $($f.rel)"}
   if(($f.rel -replace '\\','/') -in $names -and $digest -eq $f.sha){throw "Unchanged radio asset: $($f.rel)"}
   @{rel=$f.rel;sha=$digest}
 }
 $next | ConvertTo-Json | Set-Content -LiteralPath $manifestFile -Encoding utf8
 "Settings + $($names.Count) strengthened radio assets staged."
 return
}
if($Action -eq 'Smoke'){
 $out=(New-Item -ItemType Directory -Force "$PSScriptRoot/build/qa/settings-clear-radio").FullName
 if(Test-Path "$out/mix.wav"){throw 'Already tested'}
 $ops='pause;select:9;key:I;seek:0.5;play;waitplay:13;pause;quit'
 $cmd=@('-SimAppVenueWalls','-unattended','-notrace','-NoCrashDialog','-RenderOffscreen','-windowed','-ForceRes','-ResX=960','-ResY=540',
 "-UserDir=$out/User",'-NullRHI','-nosound','-SimAppLaps=5','-SimAppSeed=1','-SimAppPreroll=15',"-SimAppOut=$out",
 "-SimAppAudioCapture=$out/mix.wav","-SimAppRaceReport=$out/race.txt",('-SimAppScript="'+$ops+'"'))
 $p=Start-Process "$new/RaceSpectator.exe" -ArgumentList $cmd -WorkingDirectory $new -WindowStyle Hidden -PassThru
 if(!$p.WaitForExit(120000) -or $p.ExitCode -ne 0){throw 'Combined race smoke failed'}
 $t=Get-Content "$out/mix.wav.txt" -Raw
 foreach($id in 7,8,9){if($t -notmatch "speech kind=$id tick="){throw "Missing radio $id"}}
 if($t -notmatch 'commentary_samples=0' -or $t -notmatch 'radio_samples=[0-9]{5,}'){throw 'Unexpected speech routing'}
 Get-Content "$out/mix.wav.txt" | Select-String 'speech kind|radio_samples|peak'
 return
}
if(!(Test-Path "$PSScriptRoot/build/qualified-settings-radio.txt")){throw 'Combined QA sign-off missing'}
$lnk=Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Race Spectator.lnk'
$w=New-Object -ComObject WScript.Shell
$s=$w.CreateShortcut($lnk)
if($s.TargetPath -ine "$prev\RaceSpectator.exe" -or $s.WorkingDirectory -ine $prev -or $s.Arguments -cne '-SimAppVenueWalls'){
 throw 'Desktop shortcut changed during staging'
}
foreach($f in (Get-Content -LiteralPath $manifestFile -Raw|ConvertFrom-Json)){
 if((Sha "$new/$($f.rel)") -ne $f.sha){throw "Combined checksum changed: $($f.rel)"}
}
if(Test-Path "$prev/RaceSpectator/Saved"){
 robocopy "$prev/RaceSpectator/Saved" "$new/RaceSpectator/Saved" /E /XD Logs Screenshots Crashes /NFL /NDL /NJH /NJS /NP | Out-Null
 if($LASTEXITCODE -ge 8){throw 'User settings copy failed'}
 $srcCfg=Join-Path $prev 'RaceSpectator\Saved\Config'
 if(Test-Path $srcCfg){
  foreach($file in (Get-ChildItem -LiteralPath $srcCfg -Recurse -File)){
   if((Sha $file.FullName) -ne (Sha (Join-Path $new ($file.FullName.Substring($prev.Length+1))))){throw "Changed during saved-settings copy"}
  }
 }
}
$back=Join-Path $PSScriptRoot 'build\prior-settings-Race Spectator.lnk'
if(Test-Path $back){throw 'Backup already exists'}
Copy-Item -LiteralPath $lnk -Destination $back -Force
if((Sha $lnk) -ne (Sha $back)){throw 'Shortcut backup verification failed'}
try {
 $s.TargetPath="$new\RaceSpectator.exe";$s.WorkingDirectory=$new;$s.Save()
 $result=$w.CreateShortcut($lnk)
 if($result.TargetPath -ine "$new\RaceSpectator.exe" -or $result.WorkingDirectory -ine $new -or $result.Arguments -cne '-SimAppVenueWalls'){
  throw 'Desktop shortcut readback failed'
 }
 $result | fl TargetPath,WorkingDirectory,Arguments
} catch {Copy-Item -LiteralPath $back -Destination $lnk -Force;throw}

