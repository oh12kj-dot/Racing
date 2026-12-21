# Light tests only: no Cargo, app or native replay.
param([switch]$VerifyLiveAssets)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
. (Join-Path $PSScriptRoot 'road-native-eye-safety.ps1')
$script:passed = 0
function Check($condition, [string]$name) {
    if (-not $condition) { throw "FAIL $name" }
    $script:passed++
    "PASS $name"
}
function Blocked([scriptblock]$body, [string]$wanted, [string]$name) {
    $msg = ''
    try { $null = & $body } catch { $msg = $_.Exception.Message }
    Check ($msg -like "*$wanted*") "$name (got: $msg)"
}
function Proc([string]$name, [int]$id, [string]$line) {
    [pscustomobject]@{Name=$name; ProcessId=$id; CommandLine=$line}
}
$found = @(Get-NativeEyeBusyProcesses -Processes @(
    (Proc 'dotnet.exe' 1 '"c:\dotnet.exe" "c:\UE build\AutomationTool.dll" BuildCookRun'),
    (Proc 'dotnet.EXE' 2 'dotnet exec c:/UE/UnrealBuildTool.dll RaceSpectator'),
    (Proc 'cl.exe' 3 'cl /c a.cpp'),
    (Proc 'UbaAgent.exe' 4 'UbaAgent'),
    (Proc 'RaceSpectator-Win64-Shipping.exe' 5 'RaceSpectator -NullRHI'),
    (Proc 'ShaderCompileWorker.exe' 6 'ShaderCompileWorker'),
    (Proc 'road_native_eye_default.exe' 7 'road_native_eye_default'),
    (Proc 'dotnet.exe' 8 ''),
    (Proc 'claude.exe' 9 'claude'),
    (Proc 'dotnet.exe' 10 'dotnet "c:\Workspace\AutomationTool.dll.old"'),
    (Proc 'dotnet.exe' 11 'dotnet service.dll --label=UnrealBuildTool')
))
Check ($found.Count -eq 8) 'matched eight blockers and skipped three unrelated hosts'
Check ($found[0] -like 'dotnet/AutomationTool*') 'quoted UAT DLL'
Check ($found[1] -like 'dotnet/UnrealBuildTool*') 'unquoted UBT DLL'
Check ($found[7] -like 'dotnet command line unreadable*') 'unreadable host fails closed'
Check (@(Get-NativeEyeBusyProcesses -Processes @()).Count -eq 0) 'empty mock match set'
$room=[pscustomobject]@{AvailableBytes=6GB; CommitLimit=48GB; CommittedBytes=40GB}
Check ((Assert-NativeEyeCapacity -Memory $room -GpuLines @('3072, 20','7000, 1')).CommitHeadroomBytes -eq 8GB) 'threshold equality allowed'
Blocked { Assert-NativeEyeCapacity -Memory ([pscustomobject]@{AvailableBytes=(6GB-1); CommitLimit=48GB; CommittedBytes=40GB}) -GpuLines @('8000, 0') } 'Insufficient headroom' 'low physical RAM'
Blocked { Assert-NativeEyeCapacity -Memory ([pscustomobject]@{AvailableBytes=10GB; CommitLimit=48GB; CommittedBytes=(40GB+1)}) -GpuLines @('8000, 0') } 'Insufficient headroom' 'low committed headroom'
Blocked { Assert-NativeEyeCapacity -Memory $room -GpuLines @('6000, 1','3071, 0') } 'Busy GPU' 'VRAM activity on second sample only'
Blocked { Assert-NativeEyeCapacity -Memory $room -GpuLines @('6000, 21') } 'Busy GPU' 'busy GPU'
Blocked { Assert-NativeEyeCapacity -Memory $room -GpuLines @('6000, 101') } 'outside sensor range' 'invalid GPU telemetry'
Blocked { Assert-NativeEyeCapacity -Memory $room -GpuLines @('N/A, N/A') } 'missing or invalid' 'unparseable GPU telemetry'
Blocked { Assert-NativeEyeCapacity -Memory $room -GpuLines @() } 'No NVIDIA GPU reading' 'no GPU results'
Blocked { & (Join-Path $PSScriptRoot 'run-road-native-eye.ps1') } 'obtain the racing coordinator approval' 'runner cannot start unauthorized'
$record = [Collections.Generic.List[string]]::new()
$mock=[pscustomobject]@{Mode='busy'; GpuCount=0}
& {
    function Get-CimInstance {
        param($ClassName,$Property,$OperationTimeoutSec,$ErrorAction)
        $record.Add($ClassName)
        if ($ClassName -eq 'Win32_Process') {
            if ($mock.Mode -eq 'busy') { Proc 'dotnet.exe' 42 'dotnet "x:\UE build\AutomationTool.dll"' }
            else { Proc 'notepad.exe' 44 'notepad' }
        } else { $room }
    }
    function Get-NativeEyeGpuLines {
        $record.Add('gpu')
        $mock.GpuCount++
        if ($mock.Mode -ne 'missing-second' -or ($mock.GpuCount % 2) -eq 1) { '3200, 2' }
    }
    function Start-Sleep { param($Milliseconds) $record.Add('sleep') }
    Blocked { Assert-NativeEyeLane -Stage 'test child' } 'dotnet/AutomationTool' 'busy child never starts'
    Check (($record.ToArray() -join ',') -eq 'Win32_Process') 'busy lane never polls memory/GPU'
    $mock.Mode = 'quiet'
    $ready = Assert-NativeEyeLane -Stage 'test child'
    Check ($ready.GpuSamples.Count -eq 2) 'quiet lane checks two GPU samples'
    $mock.Mode = 'missing-second'
    Blocked { Assert-NativeEyeLane -Stage 'test child' } 'Second NVIDIA GPU reading missing' 'second missing GPU sample fails closed'
}
$fixture = Join-Path (Join-Path $PSScriptRoot 'captures') ('safety-fixture-' + [Guid]::NewGuid().ToString('N'))
$pkg = Join-Path $fixture 'package'
$pkgAssets = Join-Path $pkg 'RaceSpectator\SimAssets'
$src = Join-Path $fixture 'source'
$out = Join-Path $fixture 'freeze'
$out2 = Join-Path $fixture 'reject'
foreach ($dir in @($out,$out2,$src,$pkgAssets)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
$head = '307764ad84fbbb3e1355c6bc2e985b831a0ab193'
Set-Content -LiteralPath (Join-Path $pkg 'SOURCE_COMMIT.txt') -Value $head
foreach ($p in (@($nativeEyeWitnessFiles) + @($nativeEyeEmbeddedSpecs))) {
    foreach ($dir in @($pkgAssets,$src)) {
        $dst = Join-Path $dir $p
        New-Item -ItemType Directory -Path (Split-Path -Parent $dst) -Force | Out-Null
        Set-Content -LiteralPath $dst -Value "input for $p" -Encoding ascii
    }
}
$frozen = New-NativeEyeSnapshot -PackageRoot $pkg -CheckoutAssets $src -OutputRoot $out -ExpectedCommit $head
$manifest = Get-Content -LiteralPath (Join-Path $out 'inputs.json') -Raw | ConvertFrom-Json
Check ($manifest.runtime_reads.Count -eq 4 -and $manifest.embedded_specs.Count -eq 13 -and $frozen.Hashes.Count -eq 17) 'manifest: four runtime reads and 13 compile-embedded specs'
Blocked { New-NativeEyeSnapshot -PackageRoot $pkg -CheckoutAssets $src -OutputRoot $out -ExpectedCommit $head } 'already exists' 'each pair has a clean run folder'
$path = 'tracks\aoyama_ring.track.json'
Set-Content -LiteralPath (Join-Path $pkgAssets $path) -Value 'fake deployment changed bytes'
Blocked { New-NativeEyeSnapshot -PackageRoot $pkg -CheckoutAssets $src -OutputRoot $out2 -ExpectedCommit $head } 'Input SHA256 mismatch' 'dist/checkout byte mismatch blocks pairing'
Assert-NativeEyeHashes -Root $frozen.Root -Expected $frozen.Hashes
Check $true 'existing snapshot independent of changed dist'
Set-Content -LiteralPath (Join-Path $frozen.Root $path) -Value 'fake local snapshot edit'
Blocked { Assert-NativeEyeHashes -Root $frozen.Root -Expected $frozen.Hashes } 'Input SHA256 mismatch' 'post-copy snapshot drift detected'
Set-Content -LiteralPath (Join-Path $pkg 'SOURCE_COMMIT.txt') -Value 'new deployment'
Blocked { New-NativeEyeSnapshot -PackageRoot $pkg -CheckoutAssets $src -OutputRoot $out2 -ExpectedCommit $head } 'SOURCE_COMMIT mismatch' 'marker drift fails before copying'
if ($VerifyLiveAssets) {
    $light = Join-Path $fixture 'live'
    New-Item -ItemType Directory -Path $light | Out-Null
    $liveAssets = New-NativeEyeSnapshot -PackageRoot 'C:\AI\App_Dev\Racing\dist\RaceSpectator' -CheckoutAssets (Join-Path (Split-Path -Parent $PSScriptRoot) 'assets') -OutputRoot $light -ExpectedCommit $head
    Check ($liveAssets.Hashes.Count -eq 17) '17 exact released/checkout files matched and copied to isolated fixture'
}
"PASS total $script:passed"
"Test evidence: $fixture"
