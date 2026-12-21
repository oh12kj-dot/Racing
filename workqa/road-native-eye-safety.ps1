# ROAD diagnostics only. Dot-source as a library: no probes, builds or file writes on load.
$nativeEyeWitnessFiles = @(
    'tracks\aoyama_ring.track.json',
    'tracks\aoyama_ring.pit.json',
    'tracks\aoyama_ring.venue.json',
    'vehicles\gt_proto_a.spec.json'
)
# include_str! inputs at sim-session/src/lib.rs:1172-1184 on the pinned source.
$nativeEyeEmbeddedSpecs = @(
    'road_supra', 'road_z', 'road_mustang', 'road_m2', 'road_718', 'road_r8',
    'road_gtr', 'road_fl5', 'road_gr86', 'road_zr1', 'road_camaro_zl1', 'road_db11', 'road_mc20'
) | ForEach-Object { "vehicles\$_.spec.json" }

function Get-NativeEyeBusyProcesses {
    param([Parameter(Mandatory)][AllowEmptyCollection()][object[]]$Processes)
    $heavy = '^(?:UnrealEditor|UnrealBuildTool|AutomationTool|UnrealPak|ShaderCompileWorker|LiveCodingConsole|RaceSpectator|road_native_eye|blender|cl|clang(?:-cl)?|link|lld-link|msbuild|cmake|ninja|rustc|cargo|sccache|UbaAgent|UbaHost|UbaCli|UbaCoordinator)(?:[._-].+)?$'
    $ueDotnet = '(?:^|[\s"\\/])(?<tool>AutomationTool|UnrealBuildTool)\.dll(?=$|[\s"])'
    foreach ($proc in $Processes) {
        $name = [System.IO.Path]::GetFileNameWithoutExtension([string]$proc.Name)
        if ($name -match $heavy) {
            "$name (PID $($proc.ProcessId))"
        } elseif ($name -ieq 'dotnet') {
            $line = [string]$proc.CommandLine
            if ([string]::IsNullOrWhiteSpace($line)) {
                "dotnet command line unreadable (PID $($proc.ProcessId))"
            } elseif ($line -match $ueDotnet) {
                "dotnet/$($Matches.tool) (PID $($proc.ProcessId))"
            }
        }
    }
}

function Assert-NativeEyeCapacity {
    param(
        [Parameter(Mandatory)][object]$Memory,
        [Parameter(Mandatory)][AllowEmptyCollection()][string[]]$GpuLines,
        [long]$MinRamBytes = 6GB,
        [long]$MinCommitBytes = 8GB,
        [int]$MinVramMiB = 3072,
        [int]$MaxGpuPct = 20
    )
    if ($null -eq $Memory.AvailableBytes -or $null -eq $Memory.CommittedBytes -or $null -eq $Memory.CommitLimit) {
        throw 'RAM/commit counters unavailable.'
    }
    $ram = [long]$Memory.AvailableBytes
    $commit = [long]$Memory.CommitLimit - [long]$Memory.CommittedBytes
    if ($ram -lt $MinRamBytes -or $commit -lt $MinCommitBytes) {
        throw ('Insufficient headroom: free RAM {0:F2}/{1:F2} GiB, commit headroom {2:F2}/{3:F2} GiB.' -f ($ram / 1GB), ($MinRamBytes / 1GB), ($commit / 1GB), ($MinCommitBytes / 1GB))
    }
    if ($GpuLines.Count -eq 0) { throw 'No NVIDIA GPU reading.' }
    foreach ($line in $GpuLines) {
        if ($line -notmatch '^\s*(?<vram>[0-9]+)\s*,\s*(?<util>[0-9]+)\s*$') { throw 'NVIDIA GPU reading missing or invalid.' }
        $vram = [int]$Matches.vram
        $util = [int]$Matches.util
        if ($util -gt 100) { throw 'NVIDIA GPU utilisation outside sensor range.' }
        if ($vram -lt $MinVramMiB -or $util -gt $MaxGpuPct) {
            throw "Busy GPU: free VRAM $vram/$MinVramMiB MiB, usage $util/$MaxGpuPct%."
        }
    }
    [pscustomobject]@{
        AvailableRamBytes = $ram
        CommitHeadroomBytes = $commit
        GpuSamples = [string[]]$GpuLines
    }
}

function Get-NativeEyeGpuLines {
    $cmd = Get-Command nvidia-smi.exe -CommandType Application -ErrorAction Stop
    $start = New-Object System.Diagnostics.ProcessStartInfo
    $start.FileName = $cmd.Source
    $start.Arguments = '--query-gpu=memory.free,utilization.gpu --format=csv,noheader,nounits'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $probe = [System.Diagnostics.Process]::Start($start)
    try {
        $stdout = $probe.StandardOutput.ReadToEndAsync()
        $stderr = $probe.StandardError.ReadToEndAsync()
        if (-not $probe.WaitForExit(4000)) {
            try { $probe.Kill() } catch {} # this one probe only, never other apps
            throw 'NVIDIA GPU probe did not return within four seconds.'
        }
        if ($probe.ExitCode -ne 0) { throw "NVIDIA GPU probe exited $($probe.ExitCode)." }
        $stdout.GetAwaiter().GetResult() -split '\r?\n' | Where-Object { $_ -match '\S' }
    } finally {
        $probe.Dispose()
    }
}

function Assert-NativeEyeLane {
    param([Parameter(Mandatory)][string]$Stage)
    try {
        $processes = @(Get-CimInstance -ClassName Win32_Process -Property Name,CommandLine,ProcessId -OperationTimeoutSec 5 -ErrorAction Stop)
        if ($processes.Count -eq 0) { throw 'Process inventory unavailable.' }
        $busy = @(Get-NativeEyeBusyProcesses -Processes $processes)
        if ($busy.Count) {
            $first = @($busy | Select-Object -First 12) -join ', '
            throw "Racing/build/render jobs present ($($busy.Count)): $first"
        }
        $memory = Get-CimInstance -ClassName Win32_PerfFormattedData_PerfOS_Memory -Property AvailableBytes,CommittedBytes,CommitLimit -OperationTimeoutSec 5 -ErrorAction Stop
        $null = Assert-NativeEyeCapacity -Memory $memory -GpuLines @('3072, 0')
        $gpu = @(Get-NativeEyeGpuLines)
        if (-not $gpu.Count) { throw 'First NVIDIA GPU reading missing.' }
        Start-Sleep -Milliseconds 150
        $second = @(Get-NativeEyeGpuLines)
        if (-not $second.Count) { throw 'Second NVIDIA GPU reading missing.' }
        Assert-NativeEyeCapacity -Memory $memory -GpuLines ($gpu + $second)
    } catch {
        throw ('Lane not clear before {0}: {1}' -f $Stage, $_.Exception.Message)
    }
}

function Get-NativeEyeHashMap {
    param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string[]]$Files)
    $map = [ordered]@{}
    foreach ($relative in $Files) {
        $item = Get-Item -LiteralPath (Join-Path $Root $relative) -ErrorAction Stop
        if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Expected a regular input file: $relative"
        }
        $map[$relative] = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
    }
    $map
}

function Assert-NativeEyeHashes {
    param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][System.Collections.IDictionary]$Expected)
    $current = Get-NativeEyeHashMap -Root $Root -Files @($Expected.Keys)
    foreach ($key in $Expected.Keys) {
        if ($current[$key] -cne $Expected[$key]) { throw "Input SHA256 mismatch: $key" }
    }
}

function Assert-NativeEyeSourceMarker {
    param([Parameter(Mandatory)][string]$PackageRoot, [Parameter(Mandatory)][string]$ExpectedCommit)
    $markerPath = Join-Path $PackageRoot 'SOURCE_COMMIT.txt'
    $marker = (Get-Content -LiteralPath $markerPath -Raw -ErrorAction Stop).Trim()
    if ($marker -cne $ExpectedCommit) { throw "Desktop SOURCE_COMMIT mismatch (expected $ExpectedCommit; got $marker)." }
}

function New-NativeEyeSnapshot {
    param(
        [Parameter(Mandatory)][string]$PackageRoot,
        [Parameter(Mandatory)][string]$CheckoutAssets,
        [Parameter(Mandatory)][string]$OutputRoot,
        [Parameter(Mandatory)][string]$ExpectedCommit
    )
    Assert-NativeEyeSourceMarker -PackageRoot $PackageRoot -ExpectedCommit $ExpectedCommit
    $package = Join-Path $PackageRoot 'RaceSpectator\SimAssets'
    $all = @($nativeEyeWitnessFiles) + @($nativeEyeEmbeddedSpecs)
    $original = Get-NativeEyeHashMap -Root $package -Files $all
    Assert-NativeEyeHashes -Root $CheckoutAssets -Expected $original
    $snapshot = Join-Path $OutputRoot 'SimAssets'
    if (Test-Path -LiteralPath $snapshot) { throw 'Input snapshot directory already exists; refusing to reuse a run.' }
    New-Item -Path $snapshot -ItemType Directory -ErrorAction Stop | Out-Null
    foreach ($relative in $all) {
        $dest = Join-Path $snapshot $relative
        New-Item -Path (Split-Path -Parent $dest) -ItemType Directory -Force | Out-Null
        Copy-Item -LiteralPath (Join-Path $package $relative) -Destination $dest -ErrorAction Stop
    }
    Assert-NativeEyeHashes -Root $snapshot -Expected $original
    Assert-NativeEyeHashes -Root $package -Expected $original
    Assert-NativeEyeSourceMarker -PackageRoot $PackageRoot -ExpectedCommit $ExpectedCommit
    $metadata = [ordered]@{
        schema = 1
        release_commit = $ExpectedCommit
        extracted_utc = [DateTime]::UtcNow.ToString('o')
        runtime_reads = @($nativeEyeWitnessFiles)
        embedded_specs = @($nativeEyeEmbeddedSpecs)
        sha256 = $original
    }
    $metadata | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $OutputRoot 'inputs.json') -Encoding UTF8
    [pscustomobject]@{ Root = $snapshot; Hashes = $original }
}
