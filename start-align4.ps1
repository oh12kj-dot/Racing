$ErrorActionPreference='Stop'
$d=$PSScriptRoot; $root=(Resolve-Path "$d/../..").Path
$exe=(Get-Command python).Source
$base="$root/dist/RaceSpectator-board-pit-20261212/RaceSpectator"
$probe="$root/build/race-passing-20261212/expanded_probe.py"
$limit=[DateTime]::UtcNow.AddMinutes(8)
while(!(Test-Path "$d/align4.dll")){
 if([DateTime]::UtcNow -gt $limit){throw 'No candidate'}
 if((Test-Path "$d/align4-build.log") -and (Select-String -Path "$d/align4-build.log" -SimpleMatch 'error[' -Quiet)){throw 'Rust compile failed'}
 Start-Sleep -Seconds 2
}
foreach($s in '4','37','1','1812594824'){
    $args=@($probe,$base,$s,"$d/align4-$s.csv","$d/align4.dll",'5')
    $p=Start-Process $exe -ArgumentList $args -WorkingDirectory $root -WindowStyle Hidden -PassThru -RedirectStandardOutput "$d/align4-$s.out" -RedirectStandardError "$d/align4-$s.err"
    try{$p.PriorityClass='BelowNormal'}catch{}
}


