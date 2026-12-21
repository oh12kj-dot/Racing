[CmdletBinding()]
param([Parameter(Mandatory)][ValidateSet('stock','candidate')][string]$Arm,
      [Parameter(Mandatory)][string]$Out,
      [switch]$LaneGranted)
$ErrorActionPreference='Stop'
if(-not $LaneGranted){throw 'Native lane not granted. Do not start while ZR1 or any other heavy job owns it.'}
$root=Join-Path $PSScriptRoot 'candidate'
$release='C:\AI\App_Dev\Racing'
$ext=Join-Path $release 'dist\RaceSpectator'
$base='0e34794df8edce168369078d897af504adf3b604'
$ffi='142D11DB2C8B057D42217C82C47681B6B7601AC2E43568FFDE0BEE04D9850BD4'
$implib='D8359663711DDC406DA57BE48C05BA5B5A29453CAE4594E62F01D11D5646BA8B'
$site=Join-Path $env:USERPROFILE 'racing-sol-road-metrology\whole-r8'
$src=(Get-Content (Join-Path $PSScriptRoot 'cam_optic_sources.json') -Raw|ConvertFrom-Json).$Arm.qa
function Sha([string]$f){(Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash}
function CheckQuiet(){
  $all=@(Get-CimInstance Win32_Process|Where-Object {
    $_.Name -match '^(UnrealEditor|UnrealBuildTool|AutomationTool|ShaderCompileWorker|RaceSpectator|UnrealPak|UbaAgent|cl\.exe)' -or
    ($_.Name -match '^(dotnet|cmd)\.exe$' -and $_.CommandLine -match 'BuildCookRun|RunUAT|UnrealBuildTool')
  })
  $os=Get-CimInstance Win32_OperatingSystem;$gpu=((& nvidia-smi --query-gpu=utilization.gpu,memory.used --format=csv,noheader,nounits) -split ',')
  if($all.Count -or $os.FreePhysicalMemory/1MB -lt 10 -or $os.FreeVirtualMemory/1MB -lt 12 -or $gpu.Count -ne 2 -or [int]$gpu[0] -ge 8 -or [int]$gpu[1] -ge 2048){throw 'External work active / clean memory or GPU window missing; retain pending'}
}
function ContentKey([string]$directory){
  $basepath=(Resolve-Path -LiteralPath $directory).Path
  $lines=@(Get-ChildItem -LiteralPath $basepath -File -Recurse | Sort-Object FullName | ForEach-Object { $_.FullName.Substring($basepath.Length)+' '+(Sha $_.FullName)})
  $hash=[Security.Cryptography.SHA256]::Create();try{return ([BitConverter]::ToString($hash.ComputeHash([Text.Encoding]::UTF8.GetBytes(($lines -join [char]10))))).Replace('-','')}finally{$hash.Dispose()}
}
$lease=[IO.File]::Open((Join-Path $site 'native-model-resource.lease'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
try {
  for($j=0;$j -lt 3;$j++){CheckQuiet; if($j -lt 2){Start-Sleep -Seconds 6}}
  $m=(Get-Content (Join-Path $ext 'SOURCE_COMMIT.txt') -Raw).Trim()
  if($m -notmatch [regex]::Escape($base.Substring(0,8))){throw "Desktop changed since pair was prepared: $m"}
  if((git -C $root status --porcelain)){throw 'Refuse to switch dirty isolated checkout'}
  if((Resolve-Path $root).Path -eq (Resolve-Path $release).Path){throw 'Refuse production root'}
  git -C $root switch --detach $src; if($LASTEXITCODE -or (git -C $root rev-parse HEAD).Trim() -ne $src){throw 'Wrong source'}
  $r=Join-Path $root 'target\release'; $b=Join-Path $root 'ue\Binaries\Win64'
  New-Item -ItemType Directory -Force -Path $r,$b,$Out | Out-Null
  if(Test-Path (Join-Path $Out ($Arm+'.build.json'))){throw 'Choose a fresh run; do not overwrite receipts'}
  # Lab uses the preceding dry replay cached from the previous 7x2 capture.
  # New desktop 0e34794d is EXPECTED, but its different FFI is not loaded into these historical arms.
  $ff=Join-Path $PSScriptRoot 'cam-optic-frozen-8e-ffi/sim_ffi.dll';$lib=Join-Path $PSScriptRoot 'cam-optic-frozen-8e-ffi/sim_ffi.dll.lib'
  if((Sha $ff) -ne $ffi -or (Sha $lib) -ne $implib){throw 'ABI provenance changed'}
  Copy-Item -LiteralPath $ff -Destination $r;Copy-Item -LiteralPath $ff -Destination $b;Copy-Item -LiteralPath $lib -Destination $r
  $dst=Join-Path $root 'ue\Content';$sample=Join-Path $release 'ue\Content'
  if(-not(Test-Path -LiteralPath $dst)){Copy-Item -LiteralPath $sample -Destination $dst -Recurse}
  $asset=ContentKey $dst
  if($Arm -eq 'stock' -and $asset -ne (ContentKey $sample)){throw 'Isolated assets differ from chosen baseline'}
  if($Arm -eq 'candidate'){
    $before=Get-Content -LiteralPath (Join-Path $Out 'stock.build.json') -Raw|ConvertFrom-Json
    if($before.content -ne $asset -or $before.ffi -ne $ffi){throw 'A/B inputs changed'}
  }
  CheckQuiet
  if($Arm -eq 'stock'){
    $reuse=Get-Content (Join-Path $PSScriptRoot 'native-mc-arch-from-523-01/candidate.build.json') -Raw|ConvertFrom-Json
    $mod=Join-Path $b 'UnrealEditor-RaceSpectator.dll'
    if(Test-Path -LiteralPath $mod){ $hash=Sha $mod }else{ $hash='' }
    if($reuse.source -ne $src -or $hash -ne $reuse.editor -or $reuse.content -ne $asset -or $reuse.ffi -ne $ffi){throw 'Previous exact native editor no longer matches; do not reuse'}
    Write-Output 'Reusing hashed original exact editor (no old-arm rebuild)'
  }else{
  & (Join-Path $root 'tools\ue_build\build_app.ps1') -Target RaceSpectatorEditor -ExtraArgs '-MaxParallelActions=2 -CompilerVersion=14.44.35227'
  if($LASTEXITCODE){throw "Editor build failed: $LASTEXITCODE"}
  }
  if((Sha (Join-Path $b sim_ffi.dll)) -ne $ffi){throw 'UBT staged different FFI'}
  $ed=Sha (Join-Path $b 'UnrealEditor-RaceSpectator.dll')
  if($Arm -eq 'candidate' -and $ed -eq $before.editor){throw 'Identical editor binaries despite changed model source'}
  @{source=$src;editor=$ed;ffi=$ffi;content=$asset;project=(Resolve-Path $root).Path}|ConvertTo-Json|Set-Content (Join-Path $Out ($Arm+'.build.json')) -Encoding UTF8
  & (Join-Path $PSScriptRoot 'cam_optic_capture_guard.ps1') -Arm $Arm -Out $Out -WaitSeconds 90
} finally {$lease.Dispose()}
