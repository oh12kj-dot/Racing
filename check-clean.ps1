$ErrorActionPreference='Stop'
$d=$PSScriptRoot
$root=(Resolve-Path "$d/../..").Path
$until=(Get-Date).AddMinutes(4)
while(!(Test-Path "$d/sim_ffi-production.dll")){
  if((Get-Date) -gt $until){throw "Clean DLL not built"}
 Start-Sleep 2
}
$env:RACING_PROBE_END='361'
[Environment]::SetEnvironmentVariable('RACING_RECOVERY_TRIAL',$null,'Process')
$live="$root/dist/RaceSpectator-clearcoat-20261212/RaceSpectator"
python "$d/prefix_probe.py" $live 1 "$d/promotion-1.csv" "$d/sim_ffi-production.dll" 5
if($LASTEXITCODE){throw 'probe failed'}
python "$d/check_prefix.py"
if($LASTEXITCODE){throw 'prefix check failed'}
