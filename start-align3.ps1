$ErrorActionPreference='Stop'
$d=$PSScriptRoot; $root=(Resolve-Path "$d/../..").Path
$exe=(Get-Command python).Source
$base="$root/dist/RaceSpectator-board-pit-20261212/RaceSpectator"
$probe="$root/build/race-passing-20261212/expanded_probe.py"
$limit=[DateTime]::UtcNow.AddMinutes(8)
while(!(Test-Path "$d/align3.dll")){
 if([DateTime]::UtcNow -gt $limit){throw 'No candidate'}
 if((Test-Path "$d/align3-build.log") -and (Select-String -Path "$d/align3-build.log" -SimpleMatch 'error[' -Quiet)){throw 'Rust compile failed'}
 Start-Sleep -Seconds 2
}
foreach($s in '37','4','1','1812594824'){
    $args=@($probe,$base,$s,"$d/align3-$s.csv","$d/align3.dll",'5')
    $p=Start-Process $exe -ArgumentList $args -WorkingDirectory $root -WindowStyle Hidden -PassThru -RedirectStandardOutput "$d/align3-$s.out" -RedirectStandardError "$d/align3-$s.err"
    try{$p.PriorityClass='BelowNormal'}catch{}
}


