$ErrorActionPreference='Stop'
$bin=(Resolve-Path 'target/release/examples/split_audit.exe').Path
function invoke-audit($args2){
 $p=Start-Process -FilePath $bin -WorkingDirectory (Get-Location).Path -ArgumentList $args2 -WindowStyle Hidden -PassThru
 try { $p.PriorityClass='BelowNormal' } catch {if (!$p.HasExited){throw}}
 $p.WaitForExit(); if ($p.ExitCode -ne 0){throw "audit failed: $args2 ($($p.ExitCode))"}
}
Remove-Item Env:AX26_BITE -ErrorAction SilentlyContinue
invoke-audit @('stock','solo','3','18','5')
$env:AX26_BITE='1'
invoke-audit @('bite','solo','3','18','5')
foreach($row in @(@('3','5'),@('1812594824','5'),@('42','8'))){
 foreach($tag in @('stock','bite')){
  if($tag -eq 'bite'){$env:AX26_BITE='1'}else{Remove-Item Env:AX26_BITE -ErrorAction SilentlyContinue}
  invoke-audit @($tag,'F',$row[0],'18',$row[1])
 }
}
python docs/evidence/formula-launch-exact/compare-mech.py
exit $LASTEXITCODE
