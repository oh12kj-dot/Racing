param([string]$Arm,[string]$Dll,[int]$Seed=4,[double]$Play=29)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$s=New-Object -ComObject WScript.Shell
$lnk=$s.CreateShortcut((Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Race Spectator.lnk'))
$base=$lnk.WorkingDirectory
if($lnk.Arguments -ne '-SimAppVenueWalls' -or $lnk.TargetPath -ine "$base\RaceSpectator.exe"){throw 'Unexpected current shortcut'}
$target=Join-Path $PSScriptRoot "smoke-$Arm"
if(Test-Path $target){throw 'Candidate staging path exists'}
robocopy $base $target /E /XD Saved /NFL /NDL /NJH /NJS /NP
if($LASTEXITCODE -ge 8){throw 'Candidate clone failed'}
$rel='RaceSpectator/Binaries/Win64/sim_ffi.dll'
Copy-Item -LiteralPath (Resolve-Path $Dll).Path (Join-Path $target $rel) -Force
$report=Join-Path $target 'race-probe.txt'; $userdir=Join-Path $target 'qa-user'
$run=[Math]::Ceiling($Play+10)
$p=Start-Process (Join-Path $target 'RaceSpectator.exe') -WorkingDirectory $target -PassThru -WindowStyle Hidden -ArgumentList @('-SimAppVenueWalls','-nullrhi','-nosound','-unattended','-NoSplash','-NoCrashDialog',"-UserDir=$userdir","-SimAppSeed=$Seed", "-SimAppSeconds=$run","-SimAppPreroll=$run","-SimAppScript=seek:${Play};pose:pass;seek:$($Play+3);pose:exit;quit" ,"-SimAppRaceReport=$report")
if(!$p.WaitForExit(150000)){throw 'Product entrypoint timeout'}
if($p.ExitCode -ne 0 -or !(Test-Path $report)){throw 'No validated product report'}
Get-Content -LiteralPath $report
