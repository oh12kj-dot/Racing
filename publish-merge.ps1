param([Parameter(Mandatory)][string]$ExpectedCommit,[Parameter(Mandatory)][string]$ExpectedPrior,[Parameter(Mandatory)][string]$BinaryProof)
$ErrorActionPreference='Stop'
$repo='C:/AI/App_Dev/Racing'
$release=Join-Path $repo 'dist/RaceSpectator-git-merge-1213'
$link=Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Race Spectator.lnk'
$backup=Join-Path $PSScriptRoot ("previous-"+$ExpectedPrior.Substring(0,8)+".lnk")
$w=New-Object -ComObject WScript.Shell
$s=$w.CreateShortcut($link)
$previous=Split-Path $s.TargetPath
if($previous -notlike "$($repo.Replace('/','\'))\dist\RaceSpectator*"){throw "Unexpected shortcut $($s.TargetPath)"}
$from=(Get-Content -LiteralPath (Join-Path $previous 'SOURCE_COMMIT.txt') -Raw).Trim()
if($from -cne $ExpectedPrior){throw "Installed source changed from expected $ExpectedPrior to $from"}
& git -C $repo merge-base --is-ancestor $from $ExpectedCommit
if($LASTEXITCODE){throw 'Not a descendant of the currently installed source'}
$source=(Get-Content -LiteralPath (Join-Path $release 'SOURCE_COMMIT.txt') -Raw).Trim()
if($source -cne $ExpectedCommit){throw 'Package source mismatch'}
$bin=Join-Path $release 'RaceSpectator/Binaries/Win64'
$pak=Join-Path $release 'RaceSpectator/Content/Paks'
$components=@("$bin/RaceSpectator-Win64-Shipping.exe","$bin/sim_ffi.dll") + @(Get-ChildItem $pak -File|Sort-Object Name|% FullName)
$current=($components|%{(Get-FileHash -LiteralPath $_).Hash}) -join ' '
if($current -cne $BinaryProof){throw 'Installed assets differ from the tested candidate'}
if(Test-Path -LiteralPath $backup){throw 'Rollback copy already exists'}
$priorSave=Join-Path $previous 'RaceSpectator/Saved'
if(Test-Path -LiteralPath $priorSave){
    robocopy $priorSave (Join-Path $release 'RaceSpectator/Saved') /E /XD Logs Crashes Screenshots /R:1 /W:1 /NFL /NDL /NJH /NJS /NP|Out-Null
    if($LASTEXITCODE -ge 8){throw 'Could not preserve the previous saves'}
}
Copy-Item -LiteralPath $link -Destination $backup
try {
    $beforeArgs=$s.Arguments
    $s.TargetPath=Join-Path $release 'RaceSpectator.exe'
    $s.WorkingDirectory=$release
    $s.Save()
    $v=$w.CreateShortcut($link)
    if($v.TargetPath -ine (Join-Path $release 'RaceSpectator.exe') -or $v.WorkingDirectory -ine $release -or $v.Arguments -cne $beforeArgs){throw 'Desktop shortcut did not round trip'}
    $v|Format-List TargetPath,WorkingDirectory,Arguments
} catch {Copy-Item -LiteralPath $backup -Destination $link -Force; throw}






