# Removes build\wt-<Name> and everything built in it. The branch, the shared assets and the packages in target\app1 stay.
#   powershell -ExecutionPolicy Bypass -File tools\worktree\remove_worktree.ps1 -Name sound [-WhatIf]
# It stops when something would be lost: changed or unknown files, commits on no branch, a held asset mark, a running process.
# The work is in tools/clean_workspaces.py (remove-worktree), which first takes out the links and then deletes.
param(
    [Parameter(Mandatory = $true)][ValidatePattern('^[A-Za-z0-9][A-Za-z0-9-]*$')][string]$Name,
    [switch]$WhatIf
)
$Tool = Join-Path $PSScriptRoot "..\clean_workspaces.py"
$Python = "python"
if (Get-Command py -ErrorAction SilentlyContinue) { $Python = "py" }
$Rest = @("remove-worktree", $Name)
if (-not $WhatIf) { $Rest += "--apply" }
& $Python -I $Tool @Rest
exit $LASTEXITCODE
