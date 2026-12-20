# Fold one session's branch into master and deploy master to the desktop build.
# Every session ends with this instead of building dist from its own branch, so
# one session never removes another's work (see HANDOFF.md, 2026-12-20).
#
#   powershell -ExecutionPolicy Bypass -File tools/ue_build/reflect_to_desktop.ps1 [-Branch <name>] [-NoBuild]
#
# 1. merge <Branch> into master (temporary worktree; conflict => abort, nothing changes;
#    resolve by merging master into your branch, then run again)
# 2. update the release worktree (build/release-trunk) to master
# 3. Shipping build, smoke start, roll back copy of the current dist, mirror to dist, smoke start
# -NoBuild stops after step 1 (merge into master only).
param(
    [string]$Branch = "",
    [switch]$NoBuild,
    [string]$DistRoot = "C:\AI\App_Dev\Racing"
)
$ErrorActionPreference = "Continue"  # native git writes progress to stderr; exit codes are checked explicitly
$Here = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $Here
if (-not $Branch) { $Branch = (git rev-parse --abbrev-ref HEAD).Trim() }
if ($Branch -eq "master") { Write-Output "branch is master: nothing to merge" }
$Common = (Resolve-Path (git rev-parse --git-common-dir)).Path
$Trunk = Join-Path (Split-Path $Common -Parent) "build\release-trunk"
$Lock = Join-Path $Common "reflect.lock"
if (Test-Path $Lock) {
    $Age = (Get-Date) - (Get-Item $Lock).LastWriteTime
    if ($Age.TotalHours -lt 3) { Write-Error "another reflect is running (lock $Lock, $([int]$Age.TotalMinutes) min old)"; exit 2 }
    Remove-Item $Lock -Recurse -Force
}
New-Item -ItemType Directory $Lock | Out-Null
try {
    # ---- 1. merge into master ----
    if ($Branch -ne "master") {
        $Tmp = Join-Path (Split-Path $Common -Parent) "build\tmp-reflect-merge"
        if (Test-Path $Tmp) { git worktree remove --force $Tmp }
        git worktree add -q --detach $Tmp master
        Push-Location $Tmp
        try {
            git merge --no-edit $Branch 2>&1 | Out-Host
            if ($LASTEXITCODE -ne 0) {
                git merge --abort 2>$null
                Write-Error "merge conflict: merge master into $Branch, resolve, commit, then re-run. master unchanged."
                exit 3
            }
            git push . HEAD:master 2>&1 | Out-Host
            if ($LASTEXITCODE -ne 0) { Write-Error "master moved while merging; re-run"; exit 3 }
        } finally { Pop-Location; git worktree remove --force $Tmp }
    }
    $Master = (git rev-parse master).Trim()
    Write-Output "master = $Master"
    if ($NoBuild) { Write-Output "NoBuild: done"; exit 0 }

    # ---- 2. release worktree ----
    if (-not (Test-Path $Trunk)) {
        git worktree add -q $Trunk -B release/trunk master
        # Ignored inputs are not in git: seed them once from the main checkout.
        $Main = Split-Path $Common -Parent
        foreach ($Rel in "ue\Content", "build\distribution", "build\race-speech-generated") {
            $Src = Join-Path $Main $Rel; $Dst = Join-Path $Trunk $Rel
            if ((Test-Path $Src) -and -not (Test-Path $Dst)) {
                New-Item -ItemType Directory -Force (Split-Path $Dst -Parent) | Out-Null
                robocopy $Src $Dst /E /NFL /NDL /NJH /NJS /NP | Out-Null
            }
        }
        $Keep = Join-Path $Main "build\.keep-workspaces.json"
        if (-not (Test-Path $Keep)) { '{"keep_substrings":["release-trunk"]}' | Set-Content $Keep -Encoding ASCII }
    } else {
        git -C $Trunk merge --ff-only master 2>&1 | Out-Host
        if ($LASTEXITCODE -ne 0) { Write-Error "release worktree has local changes/commits; fix $Trunk"; exit 4 }
    }

    # ---- 3. build, verify, deploy ----
    Push-Location $Trunk
    try {
        powershell -ExecutionPolicy Bypass -File tools/ue_build/build_dist.ps1 -SkipBlender -NoMirror
        if ($LASTEXITCODE -ne 0) { Write-Error "build_dist failed"; exit 5 }
        $Pkg = Get-ChildItem target/app1 -Directory -Filter "package_Shipping_*" | Where-Object { $_.Name -notmatch "stage" } |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        $Win = Join-Path $Pkg.FullName "Windows"
        $Smoke = { param($Exe,$Extra) $p = Start-Process $Exe -ArgumentList (@("-RenderOffscreen","-nosound","-unattended","-SimAppSeconds=8") + $Extra) -PassThru -Wait; $p.ExitCode }
        if ((& $Smoke (Join-Path $Win "RaceSpectator.exe") @()) -ne 0) { Write-Error "package smoke start failed"; exit 6 }
        $Dist = Join-Path $DistRoot "dist\RaceSpectator"
        if (Test-Path (Join-Path $Dist "SOURCE_COMMIT.txt")) {
            $Old = ((Get-Content (Join-Path $Dist "SOURCE_COMMIT.txt") -TotalCount 1) -replace "-dirty$","").Trim()
            $Cur = (git rev-parse HEAD).Trim()
            git cat-file -e "$Old^{commit}" 2>$null
            if ($LASTEXITCODE -eq 0) { git merge-base --is-ancestor $Old $Cur 2>$null }
            if ($LASTEXITCODE -ne 0) { Write-Error "deployed build $Old is not contained in master; merge that branch into master first (nothing was overwritten)"; exit 7 }
            $Roll = Join-Path $DistRoot ("dist\RaceSpectator-rollback-{0}-{1}" -f $Old.Substring(0,8), (Get-Date -Format yyyyMMdd-HHmmss))
            robocopy $Dist $Roll /E /NFL /NDL /NJH /NJS /NP | Out-Null
        }
        robocopy $Win $Dist /MIR /XD Saved /NFL /NDL /NJH /NJS /NP | Out-Null
        if ($LASTEXITCODE -ge 8) { Write-Error "mirror failed"; exit 8 }
        Copy-Item tools/ue_build/package_readme.txt (Join-Path $Dist "README.txt") -Force
        if ((& $Smoke (Join-Path $Dist "RaceSpectator.exe") @("-SimAppVenueWalls")) -ne 0) { Write-Error "dist smoke start failed (rollback copy kept)"; exit 9 }
        Write-Output ("reflected: dist = " + (Get-Content (Join-Path $Dist "SOURCE_COMMIT.txt")))
    } finally { Pop-Location }
} finally {
    Remove-Item $Lock -Recurse -Force -ErrorAction SilentlyContinue
}
