# A work folder for one session: build\wt-<Name>, on a new branch, with the shared inputs linked in. See docs/worktrees.md.
#   powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name sound [-Branch sound-20270104] [-Base origin/master]
# The folder of the main checkout is not touched, apart from build\ (the new folder and .keep-workspaces.json).
param(
    [Parameter(Mandatory = $true)][ValidatePattern('^[A-Za-z0-9][A-Za-z0-9-]*$')][string]$Name,
    [string]$Branch = "",
    [string]$Base = "origin/master",
    [switch]$NoFetch   # work offline, from the refs that are here
)
$ErrorActionPreference = "Stop"
$Made = $false
# Write-Host: the text of a function whose output is taken or dropped would be lost with Write-Output.
function Stop-Here([string]$Why, [int]$Code) { Write-Host "STOP: $Why"; exit $Code }
function Invoke-Git { $ErrorActionPreference = "Continue"; $Out = & git @args; if ($LASTEXITCODE -ne 0) { Stop-Here "git $($args -join ' ') failed ($LASTEXITCODE)" 3 }; $Out }
$Here = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Common = (Invoke-Git -C $Here rev-parse --path-format=absolute --git-common-dir)
$Main = (Resolve-Path (Split-Path $Common -Parent)).Path
if (-not $Branch) { $Branch = "$Name-$(Get-Date -Format yyyyMMdd)" }
$Tree = Join-Path $Main "build\wt-$Name"
$Python = "python"
if (Get-Command py -ErrorAction SilentlyContinue) { $Python = "py" }

if (Test-Path -LiteralPath $Tree) { Stop-Here "$Tree exists already" 2 }
& git -C $Main show-ref --verify --quiet "refs/heads/$Branch"
if ($LASTEXITCODE -eq 0) { Stop-Here "the branch $Branch exists already; pass another -Branch" 2 }

# What git does not hold: one place for all folders. Left: where a build looks for it. Right: where it is.
$Links = [ordered]@{
    "ue\Content"                  = "build\shared\ue-Content"
    "build\distribution"          = "build\shared\distribution"
    "build\venue-pa"              = "build\shared\venue-pa"
    "build\race-speech-generated" = "build\race-speech-generated"
}
foreach ($Rel in $Links.Values) {
    if (-not (Test-Path -LiteralPath (Join-Path $Main $Rel))) { Stop-Here "missing shared folder $(Join-Path $Main $Rel) (docs/worktrees.md, 'The shared folders')" 2 }
}

if (-not $NoFetch) { Invoke-Git -C $Main fetch --quiet origin | Out-Null }
$Commit = Invoke-Git -C $Main rev-parse --verify "$Base^{commit}"
$Free = (Get-PSDrive -Name $Main.Substring(0, 1)).Free
Invoke-Git -C $Main worktree add --quiet --no-track -b $Branch $Tree $Commit | Out-Null
$Made = $true

trap {
    Write-Host "STOP: $_"
    if ($Made) { Write-Host "HALF MADE: the folder $Tree and the branch $Branch exist. Take the folder away with tools\worktree\remove_worktree.ps1 -Name $Name; the branch stays." }
    exit 4
}
foreach ($Rel in $Links.Keys) {
    $At = Join-Path $Tree $Rel
    New-Item -ItemType Directory -Force (Split-Path $At -Parent) | Out-Null
    New-Item -ItemType Junction -Path $At -Target (Join-Path $Main $Links[$Rel]) | Out-Null
}
$Check = Join-Path $Tree "tools\ue_build\check_content.py"
$Same = "not checked (this commit has no check_content.py)"
if (Test-Path -LiteralPath $Check) {
    $ErrorActionPreference = "Continue"
    $Report = & $Python -I $Check --list 3
    $Same = $Report | Select-Object -Last 1
    if ($LASTEXITCODE -ne 0) {
        $Report | Out-Host
        Write-Output "NOTE: the shared ue\Content is not the one this commit lists. A package made here will not look like the released one (docs/worktrees.md)."
    }
    $ErrorActionPreference = "Stop"
}

# Read by the session: . .\.session-env.ps1
# The DDC is shared *inside Racing*. Keep Cargo and UBA worktree-local.
# Use the helper in the creating checkout (the selected Base may predate it).
. (Join-Path $Here "tools\ue_build\build_environment.ps1")
$SessionPaths = Get-RacingBuildPaths $Tree
# Create the filesystem cache before UE looks for it; no copy/move from AppData.
foreach ($Dir in @($SessionPaths.Ddc,$SessionPaths.CargoTarget,$SessionPaths.Uba,$SessionPaths.UserDir,$SessionPaths.Temp)) {
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
}
function EnvLine([string]$Name,[string]$Value) {
    # PowerShell literal value; apostrophes in paths must be escaped.
    return ('$' + '{env:' + $Name + "} = '" + $Value.Replace("'","''") + "'")
}
@(
    "# Written by tools/worktree/new_worktree.ps1. Load it with: . .\.session-env.ps1"
    "# Racing-specific path information only. Standard wrappers apply and restore actual tool env per invocation."
    "# Unrelated projects in this terminal do not inherit Racing's UE/Cargo/TEMP variables."
    (EnvLine "RACE_REPO" $SessionPaths.Repo)
    (EnvLine "RACE_DDC" $SessionPaths.Ddc)
    (EnvLine "RACE_CARGO_TARGET" $SessionPaths.CargoTarget)
    (EnvLine "RACE_UBA" $SessionPaths.Uba)
    (EnvLine "RACE_TEMP" $SessionPaths.Temp)
    (EnvLine "RACE_PACKAGES" $SessionPaths.PackageRoot)
) | Set-Content -LiteralPath (Join-Path $Tree ".session-env.ps1") -Encoding utf8

$Pins = Join-Path $Main "build\.keep-workspaces.json"
$Data = if (Test-Path -LiteralPath $Pins) { Get-Content -LiteralPath $Pins -Raw -Encoding utf8 | ConvertFrom-Json } else { [pscustomobject]@{ keep_substrings = @() } }
$Data.keep_substrings = @(@($Data.keep_substrings) + "build/wt-$Name" | Select-Object -Unique)
[IO.File]::WriteAllText($Pins, ($Data | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))

Write-Output "made     $Tree"
Write-Output "branch   $Branch from $Base ($($Commit.Substring(0,8)))"
foreach ($Rel in $Links.Keys) { Write-Output "link     $Rel -> $(Join-Path $Main $Links[$Rel])" }
Write-Output "assets   $Same"
Write-Output ("disk     {0:N1} GB free. This folder now: about 0.2 GB. After an editor, Development and Shipping build: about 9 GB in ue\, 2 to 10 GB in target\" -f ($Free / 1GB))
Write-Output "next     cd $Tree ; . .\.session-env.ps1"
Write-Output "at the end, from another folder: tools\worktree\remove_worktree.ps1 -Name $Name"
