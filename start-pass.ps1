param([string]$Arm='early',[int]$Laps=5)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$root=(Resolve-Path '../../dist/RaceSpectator-gt3-rejoin-20261212/RaceSpectator').Path
$active=@()
foreach($seed in @(1,4,1812594824)){
  $p=Start-Process python -ArgumentList @('expanded_probe.py',$root,$seed,"${Arm}-$seed.csv",(Resolve-Path "${Arm}.dll").Path,$Laps) -WindowStyle Hidden -RedirectStandardOutput "${Arm}-$seed.out" -RedirectStandardError "${Arm}-$seed.err" -PassThru
  $p.PriorityClass='BelowNormal'
  $active+=$p
}
$active|Wait-Process
foreach($p in $active){if($p.ExitCode){throw "Probe failed $($p.Id)"}}
