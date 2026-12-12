param([int]$Laps = 5, [long]$Seed = 1)
$ea = 'RACING_EXPERIMENTAL_TOW_PERMISSION'
$log = 'RACING_TOW_PERMISSION_SHADOW'
$env:RACING_OWN_FORCE = '1'
$env:RACING_PAIR_START_AT_SEC = '0'
Set-Item "Env:$log" '180,60600'
$Limit = if($Laps -eq 5) {650} else {1000}
$Runs = @('off','on')
foreach ($arm in $Runs) {
  if ($arm -eq 'on') { Set-Item "Env:$ea" '1' } else { Remove-Item "Env:$ea" -ErrorAction SilentlyContinue }
  $p = "tow-$Laps-$Seed-$arm"
  python ../shared-a4-causal-observer-20261212/wave-pair-replay.py ../../dist/RaceSpectator-parallel-release-20261212/RaceSpectator $Seed "$p.csv" ./tow-clean-force.dll $Laps $Limit 2> "$p.txt"
  if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
python ../shared-a4-causal-observer-20261212/wave-late-report.py "tow-$Laps-$Seed-off.csv" "tow-$Laps-$Seed-on.csv"
