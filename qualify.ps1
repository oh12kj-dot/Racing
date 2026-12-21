$here=(Get-Location).Path
$root='C:\AI\App_Dev\Racing'
$exe=(Get-Command python).Source
$dll="$here/green-preparation.dll"
for($i=0;!(Test-Path $dll) -and $i -lt 100;$i++){Start-Sleep 2}
if(!(Test-Path $dll)){throw 'Candidate build did not complete'}
$env:RACING_EXPERIMENTAL_GREEN_PREP='1'
$env:RACING_PREP_TRACE='1'
$joined=@(@(1,4),@(1812594824,37))
foreach($batch in $joined) {
    $runs=@()
    foreach($seed in $batch) {
        $p=Start-Process -PassThru -WindowStyle Hidden -FilePath $exe -ArgumentList @("$root/build/race-passing-20261212/expanded_probe.py","$root/dist/RaceSpectator-progress-20261212/RaceSpectator","$seed","$here/candidate-$seed.csv",$dll,'5','660') -RedirectStandardError "$here/candidate-$seed.err" -RedirectStandardOutput "$here/candidate-$seed.out"
        $p.PriorityClass='BelowNormal'
        $runs+=@(@{p=$p;seed=$seed;start=Get-Date})
        Write-Output "start seed=$seed pid=$($p.Id)"
    }
    foreach($r in $runs) {
        $r.p.WaitForExit()
        $elapsed=((Get-Date)-$r.start).TotalSeconds
        Write-Output "end seed=$($r.seed) persistent_wall_s=$([Math]::Round($elapsed,2)) exit=$($r.p.ExitCode)"
    }
}
