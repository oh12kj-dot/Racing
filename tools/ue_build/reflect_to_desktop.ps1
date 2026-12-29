# Fold one session's branch into master and deploy master to the desktop build.
# Every session ends with this instead of building dist from its own branch, so
# one session never removes another's work (see HANDOFF.md, 2026-12-20).
#
#   powershell -ExecutionPolicy Bypass -File tools/ue_build/reflect_to_desktop.ps1 [-Branch <name>] [-NoBuild]
#
# 1. merge <Branch> into master (temporary worktree; conflict => abort, nothing changes;
#    resolve by merging master into your branch, then run again)
# 2. update the release worktree (build/release-trunk) to master
#    The assets are the shared ones (build/shared, docs/worktrees.md), linked in, never made again here:
#    when they are not the ones in content-manifest.json, it stops before the build.
# 3. Shipping build, smoke start, roll back copy of the current dist, mirror to dist, smoke start
# -NoBuild stops after step 1 (merge into master only).
param(
    [string]$Branch = "",
    [switch]$NoBuild,
    [string]$DistRoot = "C:\AI\App_Dev\Racing",
    [switch]$Fresh,
    [switch]$AllowStandardUeExternalFiles,
    [switch]$Plan
)
$ErrorActionPreference = "Continue"  # native git writes progress to stderr; exit codes are checked explicitly
$Here = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
. (Join-Path $PSScriptRoot "build_environment.ps1")
$HerePaths = Get-RacingBuildPaths $Here
$DistRoot = Assert-RacingOutputPath $HerePaths.Main $DistRoot
if ($Plan) {
    [pscustomobject]@{Main=$HerePaths.Main;ReleaseTree=(Join-Path $HerePaths.Main "build\release-trunk");DistRoot=$DistRoot;ReuseVerified=(-not $Fresh);NoBuild=[bool]$NoBuild;ExternalUeApprovalRequired=(-not $NoBuild)} | ConvertTo-Json
    exit 0
}
if (-not $NoBuild) { Assert-RacingUePermission ([bool]$AllowStandardUeExternalFiles) }
$PreviousEnvironment = Save-RacingBuildEnvironment
Push-Location $Here
try {
if (-not $Branch) { $Branch = (git rev-parse --abbrev-ref HEAD).Trim() }
if ($Branch -eq "master") { Write-Output "branch is master: nothing to merge" }
$Common = (Resolve-Path (git rev-parse --git-common-dir)).Path
$Trunk = Join-Path (Split-Path $Common -Parent) "build\release-trunk"
$Lock = Assert-RacingOutputPath $HerePaths.Main (Join-Path $Common "reflect.lock")
$LockPid = Join-Path $Lock "pid"
if (Test-Path $Lock) {
    $Age = (Get-Date) - (Get-Item $Lock).LastWriteTime
    # A lock is stale only when it is old AND the run that wrote it is gone
    # (a long cook or a robocopy retry can take more than 3 hours).
    $Owner = Get-Content $LockPid -TotalCount 1 -ErrorAction SilentlyContinue
    $Alive = $false
    if ($Owner -match '^\d+$') { $Alive = [bool](Get-Process -Id ([int]$Owner) -ErrorAction SilentlyContinue) }
    if ($Alive -or $Age.TotalHours -lt 3) { Write-Error "another reflect is running (lock $Lock, $([int]$Age.TotalMinutes) min old, pid $Owner)"; exit 2 }
    Remove-Item -LiteralPath $Lock -Recurse -Force
}
# Creating a directory is atomic: of two runs that get here together only one
# succeeds, and the other stops without touching the winner's lock.
try { New-Item -ItemType Directory $Lock -ErrorAction Stop | Out-Null }
catch { Write-Error "another reflect is running (lock $Lock was just taken)"; exit 2 }
Set-Content -Path $LockPid -Value $PID -Encoding ASCII
try {
    # ---- 1. merge into master ----
    if ($Branch -ne "master") {
        $Tmp = Join-Path (Split-Path $Common -Parent) "build\tmp-reflect-merge"
        if (Test-Path $Tmp) {
            git worktree remove --force $Tmp
            git worktree prune
            # Never go on with a leftover plain folder: git inside it would find the
            # main checkout's .git and merge/push from whatever branch that has out.
            if (Test-Path $Tmp) { Write-Error "cannot remove the leftover merge folder $Tmp (locked, or not a worktree); remove it by hand, then re-run. master unchanged."; exit 10 }
        }
        git worktree add -q --detach $Tmp master
        if ($LASTEXITCODE -ne 0) { Write-Error "cannot create the merge worktree $Tmp; master unchanged."; exit 10 }
        try {
            # git -C: the merge and the push run in the temporary worktree whatever the current folder is.
            git -C $Tmp merge --no-edit $Branch 2>&1 | Out-Host
            if ($LASTEXITCODE -ne 0) {
                git -C $Tmp merge --abort 2>$null
                Write-Error "merge conflict: merge master into $Branch, resolve, commit, then re-run. master unchanged."
                exit 3
            }
            # git refuses a push into a branch that is checked out, so the main checkout moves itself when it is on master.
            $MainTree = Split-Path $Common -Parent
            if ((git -C $MainTree rev-parse --abbrev-ref HEAD) -eq "master") {
                if (git -C $MainTree status --porcelain --untracked-files=no) { Write-Error "$MainTree is on master and has uncommitted changes; master unchanged."; exit 3 }
                git -C $MainTree merge --ff-only (git -C $Tmp rev-parse HEAD) 2>&1 | Out-Host
            } else { git -C $Tmp push . HEAD:master 2>&1 | Out-Host }
            if ($LASTEXITCODE -ne 0) { Write-Error "master moved while merging; re-run"; exit 3 }
        } finally { git worktree remove --force $Tmp }
    }
    $Master = (git rev-parse master).Trim()
    Write-Output "master = $Master"
    if ($NoBuild) { Write-Output "NoBuild: done"; exit 0 }

    # ---- 2. release worktree ----
    $Main = Split-Path $Common -Parent
    if (-not (Test-Path $Trunk)) {
        git worktree add -q $Trunk -B release/trunk master
        if ($LASTEXITCODE -ne 0) { Write-Error "cannot create $Trunk"; exit 4 }
        $Keep = Join-Path $Main "build\.keep-workspaces.json"
        if (-not (Test-Path $Keep)) { '{"keep_substrings":["release-trunk"]}' | Set-Content $Keep -Encoding ASCII }
    } else {
        # UAT writes a SecurityToken line into DefaultEngine.ini at every package: take that line out again, nothing else.
        $Ini = Join-Path $Trunk "ue\Config\DefaultEngine.ini"
        $Text = [IO.File]::ReadAllText($Ini)
        $Clean = [regex]::Replace($Text, "(?m)^SecurityToken=.*\r?\n?", "")
        if ($Clean -ne $Text) { [IO.File]::WriteAllText($Ini, $Clean, (New-Object Text.UTF8Encoding $false)) }
        git -C $Trunk merge --ff-only master 2>&1 | Out-Host
        if ($LASTEXITCODE -ne 0) { Write-Error "release worktree has local changes/commits; fix $Trunk"; exit 4 }
    }
    # What git does not hold: links to the one place, as in tools/worktree/new_worktree.ps1. A folder of its own is never used.
    $Links = [ordered]@{ "ue\Content" = "build\shared\ue-Content"; "build\distribution" = "build\shared\distribution"
        "build\venue-pa" = "build\shared\venue-pa"; "build\race-speech-generated" = "build\race-speech-generated" }
    foreach ($Rel in $Links.Keys) {
        $At = Join-Path $Trunk $Rel; $To = Join-Path $Main $Links[$Rel]
        if (-not (Test-Path $To)) { Write-Error "missing shared folder $To (docs/worktrees.md)"; exit 4 }
        if (-not (Test-Path $At)) {
            New-Item -ItemType Directory -Force (Split-Path $At -Parent) | Out-Null
            New-Item -ItemType Junction -Path $At -Target $To | Out-Null
        }
        if ("$((Get-Item $At -Force).Target)" -ne $To) { Write-Error "$At is not a link to $To; put the link in its place (docs/worktrees.md)"; exit 4 }
    }

    # ---- 3. build, verify, deploy ----
    Push-Location $Trunk
    try {
        $Paths = Get-RacingBuildPaths $Trunk (Get-RacingRunName "reflect")
        Initialize-RacingBuildEnvironment $Paths
        Write-RacingExternalFootprint $Paths 'before'
        $Python = "python"
        if (Get-Command py -ErrorAction SilentlyContinue) { $Python = "py" }
        & $Python -I tools/ue_build/check_content.py --list 5 | Out-Host
        if ($LASTEXITCODE -ne 0) { Write-Error "the shared assets are not the ones master lists: this build would not look right. Nothing was built."; exit 5 }
        # Not build_dist.ps1: that one makes the assets again.
        cargo build --release --locked --offline -p sim-ffi 2>&1 | Out-Host
        if ($LASTEXITCODE -ne 0) { Write-Error "cargo build failed"; exit 5 }
        powershell -ExecutionPolicy Bypass -File tools/ue_build/build_app.ps1 -ExtraArgs "-CompilerVersion=14.44.35227" -AllowStandardUeExternalFiles | Out-Host
        if ($LASTEXITCODE -ne 0) { Write-Error "build_app failed"; exit 5 }
        # Consume the exact archive the package invocation returned; reusing
        # an older verified archive must never select a newer unrelated one.
        $PackageArgs = @("-ExecutionPolicy","Bypass","-File","tools/ue_build/package_app.ps1","-Config","Shipping","-NoMirror","-AllowStandardUeExternalFiles")
        if ($Fresh) { $PackageArgs += "-Fresh" }
        $PackageResult = @( & powershell @PackageArgs )
        $PackageExit = $LASTEXITCODE
        $PackageResult | Out-Host
        if ($PackageExit -ne 0) { Write-Error "package_app failed"; exit 5 }
        $ArchiveLines = @($PackageResult | Where-Object { $_ -like "PACKAGE_ARCHIVE=*" })
        if ($ArchiveLines.Count -ne 1) { Write-Error "Cannot identify exact verified archive"; exit 5 }
        $Archive = Assert-RacingOutputPath $Paths.Main ($ArchiveLines[0].Substring("PACKAGE_ARCHIVE=".Length))
        $ExpectedRoot = [IO.Path]::GetFullPath((Join-Path $Trunk "target\app1"))
        if ((Split-Path $Archive -Parent) -ne $ExpectedRoot -or (Split-Path $Archive -Leaf) -notmatch '^package_Shipping_[a-f0-9]{32}$') {
            Write-Error "Returned archive is outside the release worktree's package root"; exit 5
        }
        $Win = Join-Path $Archive "Windows"
        $Smoke = { param($Exe,$Extra)
            $SmokeLog = Join-Path $Paths.RunRoot ("smoke-" + [guid]::NewGuid().ToString("N") + ".log")
            $p = Start-Process $Exe -ArgumentList (@("-RenderOffscreen","-nosound","-unattended","-SimAppSeconds=8", ('-UserDir="{0}"' -f $Paths.UserDir), ('-abslog="{0}"' -f $SmokeLog)) + $Extra) -WindowStyle Hidden -PassThru -Wait
            $p.ExitCode
        }
        if ((& $Smoke (Join-Path $Win "RaceSpectator.exe") @("-SimAppNoVenueWalls")) -ne 0) { Write-Error "package smoke start failed"; exit 6 }
        $Dist = Assert-RacingOutputPath $Paths.Main (Join-Path $DistRoot "dist\RaceSpectator")
        # Avoid another full rollback/mirror when the installed immutable file
        # set already equals this verified package. Logs and Saved stay put.
        if (Test-Path -LiteralPath $Dist) {
            & $Python -I -B tools/ue_build/package_reuse.py compare --source $Win --dist $Dist
            if ($LASTEXITCODE -eq 0) {
                Write-Output "dist already matches verified archive; no rollback copy or mirror"
                $Readme = Join-Path $Dist "README.txt"
                if (-not (Test-Path -LiteralPath $Readme) -or (Get-FileHash -LiteralPath $Readme).Hash -ne (Get-FileHash tools/ue_build/package_readme.txt).Hash) {
                    Copy-Item tools/ue_build/package_readme.txt $Readme -Force
                }
                if ((& $Smoke (Join-Path $Dist "RaceSpectator.exe") @("-SimAppVenueWalls")) -ne 0) { Write-Error "dist smoke start failed"; exit 9 }
                Write-Output ("reflected: dist = " + (Get-Content (Join-Path $Dist "SOURCE_COMMIT.txt")))
                exit 0
            }
        }
        if (Test-Path (Join-Path $Dist "SOURCE_COMMIT.txt")) {
            $Old = ((Get-Content (Join-Path $Dist "SOURCE_COMMIT.txt") -TotalCount 1) -replace "-dirty$","").Trim()
            $Cur = (git rev-parse HEAD).Trim()
            git cat-file -e "$Old^{commit}" 2>$null
            if ($LASTEXITCODE -eq 0) { git merge-base --is-ancestor $Old $Cur 2>$null }
            if ($LASTEXITCODE -ne 0) { Write-Error "deployed build $Old is not contained in master; merge that branch into master first (nothing was overwritten)"; exit 7 }
            $Roll = Join-Path $DistRoot ("dist\RaceSpectator-rollback-{0}-{1}" -f $Old.Substring(0,8), (Get-Date -Format yyyyMMdd-HHmmss))
            $Roll = Assert-RacingOutputPath $Paths.Main $Roll
            robocopy $Dist $Roll /E /R:2 /W:5 /NFL /NDL /NJH /NJS /NP | Out-Null
            if ($LASTEXITCODE -ge 8) { Write-Error "rollback copy failed; dist untouched"; exit 8 }
        }
        # /R:2 /W:5: each file held open by a running game fails after about 10 s instead of the
        # robocopy default of 1,000,000 retries 30 s apart.
        robocopy $Win $Dist /MIR /XD Saved /R:2 /W:5 /NFL /NDL /NJH /NJS /NP | Out-Null
        if ($LASTEXITCODE -ge 8) { Write-Error "mirror failed"; exit 8 }
        Copy-Item tools/ue_build/package_readme.txt (Join-Path $Dist "README.txt") -Force
        if ((& $Smoke (Join-Path $Dist "RaceSpectator.exe") @("-SimAppVenueWalls")) -ne 0) { Write-Error "dist smoke start failed (rollback copy kept)"; exit 9 }
        Write-Output ("reflected: dist = " + (Get-Content (Join-Path $Dist "SOURCE_COMMIT.txt")))
    } finally {
        try { if ($Paths) { Write-RacingExternalFootprint $Paths 'after' } }
        catch { Write-Warning "Could not record final reflect footprint: $_" }
        Pop-Location
    }
} finally {
    Remove-Item -LiteralPath $Lock -Recurse -Force -ErrorAction SilentlyContinue
}
} finally {
    Restore-RacingBuildEnvironment $PreviousEnvironment
    Pop-Location
}
