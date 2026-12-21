$ErrorActionPreference='Stop'
$d=$PSScriptRoot
$r=(Resolve-Path "$d/../..").Path
$deadline=(Get-Date).AddMinutes(2)
while(!(Select-String -LiteralPath "$d/build-opposite.err" -SimpleMatch 'Finished `release` profile' -Quiet)){
 if((Get-Date) -gt $deadline){throw "Build not ready"}
 Start-Sleep -Seconds 2
}
$live="$r/dist/RaceSpectator-clearcoat-20261212/RaceSpectator"
Copy-Item "$d/target/release/sim_ffi.dll" "$d/opposite.dll"
$env:RACING_RECOVERY_TRIAL='opposite'
$procs=@(foreach($seed in 1,4,1812594824){
 $proc=Start-Process python -WindowStyle Hidden -PassThru -ArgumentList "$d/expanded_probe.py $live $seed $d/opposite-$seed.csv $d/opposite.dll 5" -RedirectStandardOutput "$d/opposite-$seed.out" -RedirectStandardError "$d/opposite-$seed.err"
 $proc.PriorityClass='BelowNormal'
 $proc
})
$procs | Wait-Process
Set-Location $r
python "$d/expanded_gate.py" opposite *> "$d/opposite-gate.json"
if($LASTEXITCODE){throw "Summary failed"}
