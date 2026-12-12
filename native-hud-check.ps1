$ErrorActionPreference='Stop'
$d=$PSScriptRoot
$source=(Resolve-Path "$d/../../dist/RaceSpectator-variable-english-cast-20261212").Path
$exeRel='RaceSpectator/Binaries/Win64/RaceSpectator-Win64-Shipping.exe'
$simRel='RaceSpectator/Binaries/Win64/sim_ffi.dll'
$stage="$d/native-stage"
$exe="$d/ue/Binaries/Win64/RaceSpectator-Win64-Shipping.exe"
if(!(Test-Path -LiteralPath $exe)){throw 'No isolated Shipping exe'}
if(!(Test-Path -LiteralPath $stage)){
    robocopy $source $stage /E /XD Saved /NFL /NDL /NJH /NJS /NP
    if($LASTEXITCODE -ge 8){throw 'stage copy failed'}
}
Copy-Item -LiteralPath $exe -Destination "$stage/$exeRel" -Force
if((Get-FileHash "$source/$simRel").Hash -ne (Get-FileHash "$stage/$simRel").Hash){throw 'sim asset changed'}
$rootexe="$stage/RaceSpectator.exe"
$sim=@(
 'pause','waitframes:900','seek:0','broadcaststate:grid0','seek:1.7','broadcaststate:grid5',
 'seek:2.2','broadcaststate:green','seek:5','broadcaststate:race',
 'key:I','broadcaststate:cabin_default','play','wait:0.1','broadcaststate:cabin_controls',
 'key:B','broadcaststate:cabin_board','key:I','broadcaststate:exterior',
 'key:B','broadcaststate:exterior_hidden','key:I','broadcaststate:cabin_saved',
 'pause','waitframes:8000','seekfinish:1','wait:0.1','broadcaststate:checker',
 'seek:1.7','wait:0.1','broadcaststate:rewind_grid','quit'
) -join ';'
$common=@('-SimAppVenueWalls','-nullrhi','-nosound','-unattended','-nosplash','-NoSplash')
$P=Start-Process -WindowStyle Hidden -FilePath $rootexe -WorkingDirectory $stage -ArgumentList ($common + @(
 '-SimAppLaps=1','-SimAppSeed=91',"-SimAppBroadcastHudReport=$d/lifecycle-report.txt","-SimAppScript=`"$sim`"")) -PassThru
if(!$P.WaitForExit(180000)){Stop-Process -Id $P.Id;throw 'timed out'}
if($P.ExitCode -ne 0){throw ('app exit '+$P.ExitCode)}
Get-Content -LiteralPath "$d/lifecycle-report.txt"
