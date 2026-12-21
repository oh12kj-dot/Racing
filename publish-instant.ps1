$ErrorActionPreference='Stop'
$d=$PSScriptRoot
$stage=Get-Content "$d/instant-stage.json" -Raw|ConvertFrom-Json
if(!(Get-Content "$d/instant-qa.json" -Raw|ConvertFrom-Json).ok){throw 'No successful queue QA'}
$old=$stage.old
$new=$stage.new
$link=Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Race Spectator.lnk'
$ws=New-Object -ComObject WScript.Shell
$cur=$ws.CreateShortcut($link)
if($cur.TargetPath -ine "$old\RaceSpectator.exe" -or $cur.WorkingDirectory -ine $old -or $cur.Arguments -cne '-SimAppVenueWalls'){throw 'Desktop version changed during QA; do not overwrite'}
foreach($f in $stage.files){
    if((Get-FileHash -LiteralPath "$new/$($f.file)").Hash -ne $f.sha){throw "Altered file: $($f.file)"}
}
if(Test-Path "$old/RaceSpectator/Saved"){
    robocopy "$old/RaceSpectator/Saved" "$new/RaceSpectator/Saved" /E /XD Logs Screenshots Crashes /NFL /NDL /NJH /NJS /NP
    if($LASTEXITCODE -ge 8){throw 'Failed to preserve local settings'}
}
$backup="$d/instant-prior-Race Spectator.lnk"
if(Test-Path $backup){throw 'Prior publish attempt'}
Copy-Item -LiteralPath $link -Destination $backup
try{
    $cur.TargetPath="$new\RaceSpectator.exe"; $cur.WorkingDirectory=$new; $cur.Save()
    $verify=$ws.CreateShortcut($link)
    if($verify.TargetPath -ine "$new\RaceSpectator.exe" -or $verify.WorkingDirectory -ine $new -or $verify.Arguments -cne '-SimAppVenueWalls'){throw 'Readback failed'}
    $verify|Format-List TargetPath,WorkingDirectory,Arguments
}catch{
    Copy-Item -LiteralPath $backup -Destination $link -Force
    throw
}



