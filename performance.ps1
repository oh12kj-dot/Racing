$root='C:\AI\App_Dev\Racing'
$asset="$root/dist/RaceSpectator-progress-20261212/RaceSpectator"
$here=(Get-Location).Path
$exe=(Get-Command python).Source
$env:RACING_EXPERIMENTAL_GREEN_PREP='1'
$env:RACING_PREP_TRACE='1'
$labels=@('stock','candidate','candidate','stock')
for($i=0;$i -lt $labels.Count;$i++) {
 $label=$labels[$i]
 $dll=if($label -eq 'stock'){"$asset/Binaries/Win64/sim_ffi.dll"}else{"$here/green-preparation.dll"}
 $stamp=Get-Date
 $p=Start-Process -PassThru -WindowStyle Hidden -FilePath $exe -ArgumentList @("$here/performance-probe.py",$asset,$dll,'4','180') -RedirectStandardError "$here/perf-$i-$label.err" -RedirectStandardOutput "$here/perf-$i-$label.out"
 $p.PriorityClass='BelowNormal'
 $p.WaitForExit()
 "$i $label cpu=$($p.TotalProcessorTime.TotalSeconds) wall=$(((Get-Date)-$stamp).TotalSeconds) exit=$($p.ExitCode)" | Add-Content "$here/performance.log"
}
