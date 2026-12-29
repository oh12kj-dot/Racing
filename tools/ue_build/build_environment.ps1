# Environment for Racing's Windows build entry points. All writable cache/temp/log
# paths are derived from the owning checkout, not from the user profile.
# Dot-source, then call Get-RacingBuildPaths / Initialize-RacingBuildEnvironment.
function Assert-RacingOutputPath([string]$Main, [string]$Path) {
    $Root = [IO.Path]::GetFullPath($Main).TrimEnd('\','/')
    $Full = [IO.Path]::GetFullPath($Path)
    if ($Full -ne $Root -and -not $Full.StartsWith($Root + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw "Output path is outside Racing: $Full"
    }
    # Don't allow a pre-existing junction/symlink to silently point at global
    # temp, AppData etc. Shared INPUT junctions remain legal for read access.
    $Cursor = $Root
    $Rest = $Full.Substring($Root.Length).TrimStart('\','/')
    if ($Rest) {
        foreach ($Part in ($Rest -split '[\\/]')) {
            $Cursor = Join-Path $Cursor $Part
            $Item = Get-Item -LiteralPath $Cursor -Force -ErrorAction SilentlyContinue
            if ($Item) {
                if ($Item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                    throw "Output path traverses a reparse point: $Cursor"
                }
            }
        }
    }
    return $Full
}

function Get-RacingBuildPaths([string]$Repo, [string]$Run = 'session') {
    $Repo = (Resolve-Path -LiteralPath $Repo).Path
    $Common = (& git -C $Repo rev-parse --path-format=absolute --git-common-dir)
    if ($LASTEXITCODE -ne 0 -or -not $Common) { throw 'Cannot find owning Racing checkout' }
    $Main = (Resolve-Path -LiteralPath (Split-Path $Common -Parent)).Path
    $Repo = Assert-RacingOutputPath $Main $Repo
    if ($Run -notmatch '^[A-Za-z0-9_-]+$') { throw "Invalid run name: $Run" }
    $Local = Join-Path $Repo 'target\app1'
    $RunRoot = Join-Path $Local "build-runs\$Run"
    [pscustomobject]@{
        Main = $Main
        Repo = $Repo
        CargoTarget = Assert-RacingOutputPath $Main (Join-Path $Repo 'target')
        Ddc = Assert-RacingOutputPath $Main (Join-Path $Main 'build\shared\ue-ddc')
        Uba = Assert-RacingOutputPath $Main (Join-Path $Local 'uba')
        UserDir = Assert-RacingOutputPath $Main (Join-Path $Local 'ue-user')
        RunRoot = Assert-RacingOutputPath $Main $RunRoot
        Temp = Assert-RacingOutputPath $Main (Join-Path $RunRoot 'tmp')
        UatLog = Assert-RacingOutputPath $Main (Join-Path $RunRoot 'uat')
        UatFinalLog = Assert-RacingOutputPath $Main (Join-Path $RunRoot 'uat-final')
        PackageRoot = Assert-RacingOutputPath $Main (Join-Path $Main 'target\app1')
    }
}

# Save/restore process environment around *every* real wrapper. An unrelated
# UE project launched afterwards in this same terminal must not inherit
# Racing's DDC path. Never set Machine/User environment or editor preferences.
function Save-RacingBuildEnvironment {
    $Saved = @{}
    foreach ($Name in @('CARGO_TARGET_DIR','UE-LocalDataCachePath','UE-SharedDataCachePath','UE-ZenSharedDataCacheHost','UE-CloudDataCacheHost','UBA_ROOT','TEMP','TMP','uebp_LogFolder','uebp_FinalLogFolder','RACE_PACKAGES','RACE_UE_USER_DIR','RACE_UE_BUILD_RUN','UE_CMD')) {
        $Saved[$Name] = [Environment]::GetEnvironmentVariable($Name,'Process')
    }
    return $Saved
}

function Restore-RacingBuildEnvironment($Saved) {
    foreach ($Name in $Saved.Keys) {
        [Environment]::SetEnvironmentVariable($Name, $Saved[$Name], 'Process')
    }
}

function Initialize-RacingBuildEnvironment($Paths) {
    # Codex's pwsh may export its PS7 module path to Windows PowerShell 5.1
    # child processes. Import the Utility module *matching the executing
    # PowerShell*, not the first inherited PSModulePath match.
    Import-Module (Join-Path $PSHOME 'Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1') -Force -Global -ErrorAction Stop
    $null = Get-Command Get-FileHash -ErrorAction Stop
    # The UAT log directories are per invocation because AutomationTool clears
    # its incoming log dir. The expensive DDC and UBA caches persist.
    foreach ($Dir in @($Paths.CargoTarget,$Paths.Ddc,$Paths.Uba,$Paths.UserDir,$Paths.Temp,$Paths.UatLog,$Paths.UatFinalLog,$Paths.PackageRoot)) {
        New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    }
    $env:CARGO_TARGET_DIR = $Paths.CargoTarget
    ${env:UE-LocalDataCachePath} = $Paths.Ddc
    ${env:UE-SharedDataCachePath} = 'None'
    ${env:UE-ZenSharedDataCacheHost} = 'None'
    ${env:UE-CloudDataCacheHost} = 'None'
    $env:UBA_ROOT = $Paths.Uba
    $env:TEMP = $Paths.Temp
    $env:TMP = $Paths.Temp
    $env:uebp_LogFolder = $Paths.UatLog
    $env:uebp_FinalLogFolder = $Paths.UatFinalLog
    $env:RACE_PACKAGES = $Paths.PackageRoot
    $env:RACE_UE_USER_DIR = $Paths.UserDir
    $env:RACE_UE_BUILD_RUN = $Paths.RunRoot
}

function Get-RacingRunName([string]$Kind) {
    return "$Kind-$(Get-Date -Format yyyyMMdd-HHmmss)-$PID-$([guid]::NewGuid().ToString('N').Substring(0,8))"
}

function Assert-RacingUePermission([bool]$Allowed) {
    # UE 5.8 UBT/Editor/UAT have hard-coded standard paths (e.g. UBT's
    # KnownFolder Trace.uba and its temporary engine UbtRuns marker). Redirect
    # all supported paths, but never assert that these tools write 0 bytes
    # externally. Permission is invocation-specific; no global flag is saved.
    if (-not $Allowed) {
        throw 'UE may create standard logs/cache/markers outside Racing. Obtain KJ approval for this invocation, track only its own deltas, then pass -AllowStandardUeExternalFiles. No tool was launched.'
    }
}

function Get-RacingCookerOptions($Paths) {
    # InstalledNoZenLocalFallback uses the filesystem InstalledLocal node.
    # Explicit command options beat the editor's user preference fallback.
    return ('-ddc=InstalledNoZenLocalFallback -LocalDataCachePath="{0}" -SharedDataCachePath=None -ZenSharedDataCacheHost=None -CloudDataCacheHost=None -UserDir="{1}"' -f $Paths.Ddc,$Paths.UserDir)
}

function Remove-RacingOwnedStage([string]$Main, [string]$Archive, [bool]$Owned) {
    if (-not $Owned) { return }
    $StagePath = "$Archive.stage"
    # Only the unique stage which did not exist before this invocation.
    # Refuse to descend into a tree with links or an unexpected path.
    try {
        $StagePath = Assert-RacingOutputPath $Main $StagePath
        if (-not (Test-Path -LiteralPath $StagePath)) { return }
        if ($StagePath -notmatch '[\\/]package_Shipping_[a-f0-9]{32}\.stage$') { throw "Not an owned Shipping stage: $StagePath" }
        $Stack = New-Object 'System.Collections.Generic.Stack[string]'
        $Stack.Push($StagePath)
        while ($Stack.Count -gt 0) {
            foreach ($Item in Get-ChildItem -LiteralPath ($Stack.Pop()) -Force -ErrorAction Stop) {
                if ($Item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Stage contains a reparse point: $($Item.FullName)" }
                if ($Item.PSIsContainer) { $Stack.Push($Item.FullName) }
            }
        }
        Remove-Item -LiteralPath $StagePath -Recurse -Force -ErrorAction Stop
        Write-Output "removed staging dir $StagePath"
    } catch { Write-Warning "could not remove owned staging dir $StagePath : $_" }
}

# Capture limited, read-only standard-path evidence. Do not scan the global
# DDC recursively or claim ownership of any file another tool may have made.
function Write-RacingExternalFootprint($Paths, [string]$Phase, [string]$EngineDir = 'C:\Program Files\Epic Games\UE_5.8') {
    if ($Phase -notmatch '^[a-z0-9-]+$') { throw "Invalid footprint phase: $Phase" }
    $Watch = @(
        (Join-Path $env:LOCALAPPDATA 'UnrealBuildTool'),
        (Join-Path $env:LOCALAPPDATA 'UnrealEngine\Common\DerivedDataCache'),
        (Join-Path $env:LOCALAPPDATA 'UnrealEngine\Common\Zen'),
        (Join-Path $env:APPDATA 'Unreal Engine\AutomationTool\Logs'),
        (Join-Path $EngineDir 'Engine\Intermediate\UbtRuns')
    )
    $Rows = foreach ($Dir in $Watch) {
        if (Test-Path -LiteralPath $Dir) {
            Get-ChildItem -LiteralPath $Dir -Force -ErrorAction SilentlyContinue |
                ForEach-Object { [pscustomobject]@{path=$_.FullName;directory=$_.PSIsContainer;bytes=if($_.PSIsContainer){$null}else{$_.Length};modifiedUtc=$_.LastWriteTimeUtc.ToString('o')} }
        } else { [pscustomobject]@{path=$Dir;missing=$true} }
    }
    $Free = (Get-PSDrive -Name $Paths.Main.Substring(0,1)).Free
    $File = Assert-RacingOutputPath $Paths.Main (Join-Path $Paths.RunRoot "external-$Phase.json")
    [IO.File]::WriteAllText($File, (ConvertTo-Json -InputObject @{observedUtc=[DateTime]::UtcNow.ToString('o');freeBytes=$Free;topLevelOnly=$true;paths=@($Rows)} -Depth 6), [Text.UTF8Encoding]::new($false))
}

function Invoke-RacingScopedCommand([string]$Repo, [scriptblock]$Body, [switch]$AllowStandardUeExternalFiles) {
    Assert-RacingUePermission ([bool]$AllowStandardUeExternalFiles)
    $Paths = Get-RacingBuildPaths $Repo (Get-RacingRunName 'manual')
    $Saved = Save-RacingBuildEnvironment
    Push-Location $Paths.Repo
    try {
        Initialize-RacingBuildEnvironment $Paths
        Write-RacingExternalFootprint $Paths 'before'
        & $Body $Paths
    } finally {
        try { if (Test-Path -LiteralPath $Paths.RunRoot) { Write-RacingExternalFootprint $Paths 'after' } }
        finally {
            Restore-RacingBuildEnvironment $Saved
            Pop-Location
        }
    }
}
