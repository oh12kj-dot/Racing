[CmdletBinding()]
param(
    [switch]$CheckOnly,
    [switch]$BuildOnly,
    [switch]$ApproveNativeWork
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
. (Join-Path $PSScriptRoot 'road-native-eye-safety.ps1')

if ($CheckOnly) {
    if ($BuildOnly -or $ApproveNativeWork) { throw '-CheckOnly cannot be combined with execution switches.' }
    Assert-NativeEyeLane -Stage 'check only'
    return
}
if (-not $ApproveNativeWork) {
    throw 'Native work paused: obtain the racing coordinator approval, or use -CheckOnly without starting jobs.'
}

$expected = '307764ad84fbbb3e1355c6bc2e985b831a0ab193'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$package = 'C:\AI\App_Dev\Racing\dist\RaceSpectator'
$envOverrides = @(Get-ChildItem Env: | Where-Object Name -Like 'RACING_*')
if ($envOverrides.Count) { throw ('Refusing inherited racing feature overrides: ' + ($envOverrides.Name -join ', ')) }
$actual = & git -C $root rev-parse HEAD
if ($LASTEXITCODE -ne 0 -or $actual -cne $expected) { throw "The isolated source is not pinned to $expected." }
$assetRoot = Join-Path $root 'assets'
$mutex = New-Object System.Threading.Mutex($false, 'Local\KJPC.Racing.NativeEye')
$acquired = $false
try {
    try { $acquired = $mutex.WaitOne(0) } catch [System.Threading.AbandonedMutexException] { $acquired = $true }
    if (-not $acquired) { throw 'A native-eye QA runner already owns the lane.' }
    $capacity = Assert-NativeEyeLane -Stage 'copy locked witness inputs'
    $out = Join-Path (Join-Path $PSScriptRoot 'captures') ([DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffZ') + "-$PID")
    New-Item -Path $out -ItemType Directory -ErrorAction Stop | Out-Null
    $frozen = New-NativeEyeSnapshot -PackageRoot $package -CheckoutAssets $assetRoot -OutputRoot $out -ExpectedCommit $expected
    $capacity | ConvertTo-Json -Compress | Set-Content -LiteralPath (Join-Path $out 'lane.jsonl') -Encoding UTF8
    # Never share another active worktree's Cargo outputs or build a packaged game.
    $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'cargo-target'
    $env:CARGO_BUILD_JOBS = '1'
    $env:CARGO_TERM_COLOR = 'never'

    function Run-Low($Exe, $Parameters, $Name) {
        Assert-NativeEyeHashes -Root $frozen.Root -Expected $frozen.Hashes
        Assert-NativeEyeHashes -Root $assetRoot -Expected $frozen.Hashes
        $sensors = Assert-NativeEyeLane -Stage $Name
        [pscustomobject]@{ utc = [DateTime]::UtcNow.ToString('o'); stage = $Name; sensors = $sensors } |
            ConvertTo-Json -Depth 4 -Compress | Add-Content -LiteralPath (Join-Path $out 'lane.jsonl') -Encoding UTF8
        # The runner supplies only known literals, numbers and generated absolute paths.
        $quoted = foreach ($part in $Parameters) {
            if ($part -match '["\r\n]') { throw 'Invalid child argument.' }
            if ($part -match '\s') { '"' + $part + '"' } else { "$part" }
        }
        $child = @{
            FilePath = $Exe
            ArgumentList = ($quoted -join ' ')
            WorkingDirectory = $root
            WindowStyle = 'Hidden'
            RedirectStandardOutput = (Join-Path $out "$Name.stdout")
            RedirectStandardError = (Join-Path $out "$Name.stderr")
            PassThru = $true
        }
        $p = Start-Process @child
        try {
            try { $p.PriorityClass = 'BelowNormal' } catch {}
            $p.WaitForExit()
            if ($p.ExitCode -ne 0) {
                Get-Content -LiteralPath (Join-Path $out "$Name.stderr") -Tail 28 | Write-Host
                throw "$Name exited $($p.ExitCode)."
            }
        } finally { $p.Dispose() }
        Assert-NativeEyeHashes -Root $frozen.Root -Expected $frozen.Hashes
        Assert-NativeEyeHashes -Root $assetRoot -Expected $frozen.Hashes
    }

    $cargo = (Get-Command cargo -CommandType Application).Source
    $common = @('build','--locked','--release','--offline','-p','sim-session','--example','road_native_eye')
    $example = Join-Path $env:CARGO_TARGET_DIR 'release\examples\road_native_eye.exe'
    Run-Low $cargo $common 'build-default'
    $base = Join-Path $out 'road_native_eye_default.exe'
    Copy-Item -LiteralPath $example -Destination $base -ErrorAction Stop
    Run-Low $cargo ($common + @('--features','road-native-diag')) 'build-diagnostic'
    $diag = Join-Path $out 'road_native_eye_diagnostic.exe'
    Copy-Item -LiteralPath $example -Destination $diag -ErrorAction Stop
    if ($BuildOnly) { return }

    # Both binaries read the same immutable-by-verification witness bytes; neither sees live dist.
    foreach ($seed in @(42,66231)) {
        $prefix = Join-Path $out "witness-$seed"
        Run-Low $base @("$seed",$frozen.Root,"$prefix-default") "run-$seed-default"
        Run-Low $diag @("$seed",$frozen.Root,"$prefix-capture",'--capture') "run-$seed-capture"
        $a = Get-FileHash -LiteralPath "$prefix-default.bits"
        $b = Get-FileHash -LiteralPath "$prefix-capture.bits"
        if ($a.Hash -cne $b.Hash) { throw "Native state fingerprint mismatch on $seed." }
        if (Test-Path -LiteralPath "$prefix-default.native.csv") { throw 'Default-native capture should never be written.' }
        "$seed exact per-tick state fingerprints $($a.Hash)"
    }
    $python = (Get-Command python -CommandType Application).Source
    Run-Low $python @((Join-Path $PSScriptRoot 'audit_road_native_eye.py'),$out) 'validate-capture'
    Get-Content -LiteralPath (Join-Path $out 'validate-capture.stdout')
    "Run evidence: $out"
} finally {
    if ($acquired) { $mutex.ReleaseMutex() }
    $mutex.Dispose()
}
