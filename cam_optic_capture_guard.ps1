[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Out,[ValidateSet('stock','candidate')][string]$Arm,[int]$WaitSeconds=90)
$ErrorActionPreference='Stop'
$root=Join-Path $PSScriptRoot 'candidate'
$src=(Get-Content (Join-Path $PSScriptRoot 'cam_optic_sources.json') -Raw | ConvertFrom-Json).$Arm.qa
$fixture=Join-Path $PSScriptRoot 'cam_optic_capture.py'
function Get-Candidates($all) {
  @($all | Where-Object {
    $_.Name -match '^(UnrealEditor|UnrealBuildTool|AutomationTool|ShaderCompileWorker|RaceSpectator|UnrealPak|UbaAgent|cl\.exe)' -or
    ($_.Name -match '^(dotnet|cmd)\.exe$' -and $_.CommandLine -match 'BuildCookRun|RunUAT|UnrealBuildTool')
  })
}
function Test-IsDescendant($process,[int]$Ancestor, $byId) {
  $parent=[int]$process.ParentProcessId
  $seen=@{}
  while($parent -gt 0){
    if ($parent -eq $Ancestor){return $true}
    if($seen.ContainsKey($parent) -or -not $byId.ContainsKey($parent)){break}
    $seen[$parent]=$true
    if($byId[$parent].CreationDate -gt $process.CreationDate){break}
    $parent=[int]$byId[$parent].ParentProcessId
  }
  return $false
}
function Test-Quiet {
  $all=@(Get-CimInstance Win32_Process)
  $os=Get-CimInstance Win32_OperatingSystem
  $raw=nvidia-smi --query-gpu=utilization.gpu,memory.used --format=csv,noheader,nounits
  $gpu=$raw -split ','
  (Get-Candidates $all).Count -eq 0 -and $os.FreePhysicalMemory/1MB -ge 10 -and $os.FreeVirtualMemory/1MB -ge 12 -and $gpu.Count -eq 2 -and [int]$gpu[0] -lt 8 -and [int]$gpu[1] -lt 2048
}
if((git -C $root rev-parse HEAD).Trim() -ne $src -or (git -C $root status --porcelain)){throw 'Unexpected release measurement source or working changes'}
$compiled=@(Get-ChildItem -LiteralPath (Join-Path $root 'ue\Binaries\Win64') -Filter 'UnrealEditor-RaceSpectator.dll' -ErrorAction Ignore)
if($compiled.Count -ne 1){throw 'Built editor module unavailable'}
$pins=Get-Content (Join-Path $Out ($Arm+'.build.json')) -Raw | ConvertFrom-Json
if($pins.source -ne $src -or $pins.ffi -ne '142D11DB2C8B057D42217C82C47681B6B7601AC2E43568FFDE0BEE04D9850BD4'){throw 'Wrong build receipt or installed replay engine'}
$pinnedSha=$pins.editor
if((Get-FileHash -LiteralPath $compiled[0].FullName -Algorithm SHA256).Hash -ne $pinnedSha){throw 'Editor module differs from exact per-arm build receipt'}
$until=(Get-Date).AddSeconds($WaitSeconds)
$passes=0
while((Get-Date) -lt $until -and $passes -lt 3){
  if(Test-Quiet){$passes++}else{$passes=0}
  if($passes -lt 3){Start-Sleep -Seconds 6}
}
if($passes -ne 3){throw 'Render slot did not clear'}
if((git -C $root rev-parse HEAD).Trim() -ne $src -or (git -C $root status --porcelain) -or
    (Get-FileHash -LiteralPath $compiled[0].FullName -Algorithm SHA256).Hash -ne $pinnedSha){throw 'MC20 exact module changed during waiting'}
if(-not (Test-Quiet)){throw 'New contention appeared immediately before capture'}
$outPath=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
$runparent=Split-Path -Parent $outPath
if(-not (Test-Path -LiteralPath $runparent)){throw 'Render output parent must already exist'}
New-Item -ItemType Directory -Force -Path $outPath | Out-Null
$stdout=Join-Path $outPath "$Arm.capture.out"
$stderr=Join-Path $outPath "$Arm.capture.err"
$monitor=Join-Path $outPath "$Arm.monitor.tsv"
if(Test-Path -LiteralPath $stdout){throw "Do not overwrite capture outputs: $stdout"}
('Time','ChildPID','Subtree','External' -join [char]9) | Set-Content -LiteralPath $monitor -Encoding UTF8
$py=(python -c 'import sys; print(sys.executable)').Trim()
$argv=@(('"' + $fixture + '"'),'--worktree',('"' + $root + '"'),'--out',('"' + $outPath + '"'),'--only',$Arm)
$p=Start-Process -FilePath $py -ArgumentList $argv -WindowStyle Hidden -WorkingDirectory $root -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
Write-Output "RENDER_START $Arm $((Get-Date).ToString('HH:mm:ss')) root PID=$($p.Id)"
$interference=$false
while(-not $p.HasExited){
  $all=@(Get-CimInstance Win32_Process); $byId=@{}
  foreach($q in $all){$byId[[int]$q.ProcessId]=$q}
  $our=@();$other=@();$owned=@()
  foreach($q in (Get-Candidates $all)){
    $label="$($q.Name):$($q.ProcessId)"
    if(Test-IsDescendant $q $p.Id $byId){$our+=$label;$owned+=$q}else{$other+=$label}
  }
  if($other.Count){$interference=$true}
  (@(('{0:o}' -f (Get-Date)), $p.Id, ($our -join ','), ($other -join ',')) -join [char]9) | Add-Content -LiteralPath $monitor -Encoding UTF8
  if($interference){
    # This runner may interrupt only its own new editor/shader subtree,
    # never external editor/Shipping/NullRHI processes, and only after
    # verifying process creation and ancestry one more time.
    $fresh=@(Get-CimInstance Win32_Process); $freshById=@{}
    foreach($z in $fresh){$freshById[[int]$z.ProcessId]=$z}
    foreach($z in ($owned | Sort-Object CreationDate -Descending)){
      $now=$freshById[[int]$z.ProcessId]
      if($null -ne $now -and $now.CreationDate -eq $z.CreationDate -and (Test-IsDescendant $now $p.Id $freshById)){
        Stop-Process -Id ([int]$now.ProcessId) -ErrorAction SilentlyContinue
      }
    }
    if(-not $p.WaitForExit(12000)){throw "Own runner did not exit after stopping its verified subtree; inspect $monitor"}
    throw "Capture aborted on competing external process; preserve diagnostic files only: $monitor"
  }
  if(-not $p.HasExited){Start-Sleep -Seconds 4}
  $p.Refresh()
}
Get-Content -LiteralPath $stdout
if((Get-Item -LiteralPath $stderr).Length -gt 0){Get-Content -LiteralPath $stderr}
if($p.ExitCode -ne 0){throw "Capture failed exit=$($p.ExitCode)"}
if($interference){throw "Capture contaminated by external process; preserve output but do not accept. Monitor: $monitor"}
'Clean capture: '+$Arm
