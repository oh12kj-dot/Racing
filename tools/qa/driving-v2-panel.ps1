param(
 [Parameter(Mandatory)][string]$Stock,
 [Parameter(Mandatory)][string]$Trial,
 [Parameter(Mandatory)][string]$Assets,
 [Parameter(Mandatory)][string]$Output,
 [string[]]$Cases=@('F5:12345','F8:88579','F8:66231','G5:42','G8:42','W8:57631','R5:4','R5:42','R5:44213','R5:66231','R5:57631')
)
$ErrorActionPreference='Stop'
$Stock=(Resolve-Path -LiteralPath $Stock).Path
$Trial=(Resolve-Path -LiteralPath $Trial).Path
$Assets=(Resolve-Path -LiteralPath $Assets).Path
$null=New-Item -ItemType Directory -Path $Output -Force
$Output=(Resolve-Path -LiteralPath $Output).Path
$manifest = [ordered]@{cases=$Cases;step=12;greenDeadline=1200;stock=(Get-FileHash -LiteralPath $Stock).Hash;trial=(Get-FileHash -LiteralPath $Trial).Hash;assets=[ordered]@{}}
Get-ChildItem -LiteralPath $Assets -Recurse -File | Where-Object { $_.Extension -eq '.json' } | Sort-Object FullName | ForEach-Object {
 $relative=$_.FullName.Substring($Assets.Length).TrimStart('\')
 $manifest.assets[$relative]=(Get-FileHash -LiteralPath $_.FullName).Hash
}
$manifest | ConvertTo-Json -Depth 10 | Set-Content (Join-Path $Output 'inputs.json') -Encoding UTF8
$python = @((Join-Path $PSScriptRoot 'driving-v2.py'),'--track-m','4139.08709292','--output',(Join-Path $Output 'results.json'))
Push-Location -LiteralPath $Output
try {
 foreach($case in $Cases) {
  if($case -notmatch '^(F5|F8|G5|G8|W5|W8|R5):(\d+)$') { throw "Unsupported case $case" }
  $mode=$Matches[1]; $seed=$Matches[2]
  & $Stock 'stock' $mode $seed '1200' '12' $Assets
  if($LASTEXITCODE -ne 0){throw "Stock failed $case"}
  & $Trial 'trial' $mode $seed '1200' '12' $Assets
  if($LASTEXITCODE -ne 0){throw "Trial failed $case"}
  $python += @('--pair',(Join-Path $Output "target/exp/stock-$mode-$seed.csv"),(Join-Path $Output "target/exp/trial-$mode-$seed.csv"))
 }
 & python @python
 if($LASTEXITCODE -ne 0){throw 'Comparison failed'}
} finally {
 Pop-Location
}
