$h=(Get-Location).Path
$py=(Get-Command python).Source
$cutoff=(Get-Date).AddMinutes(25)
$reported=$false
while((Get-Date) -lt $cutoff) {
    $p=Get-Process -Id 872 -ErrorAction SilentlyContinue
    if(Test-Path tactile-handoff-8-4.csv) {
        $line=Get-Content tactile-handoff-8-4.csv -Tail 1 | select -Last 1
        if($line -match '^\d+,([\d.]+),') {
            $t=[double]$Matches[1]
            if(!$reported -and $t -ge 572) {
                & $py splice-v2.py | Set-Content v2-prefix.txt
                & $py compare-handoff-case.py | Set-Content v2-case.txt
                & $py force-episodes.py tactile-handoff-8-4.err | Set-Content v2-force.txt
                $reported=$true
            }
        }
    }
    if(Test-Path tactile-handoff-8-4.log){
        & $py splice-v2.py | Set-Content v2-full-prefix.txt
        & $py eight-handoff-metrics.py | Set-Content v2-full-stats.txt
        break
    }
    if(!$p){break}
    Start-Sleep -Seconds 12
}
