param([Parameter(Mandatory)][string]$Dll,[Parameter(Mandatory)][string]$Sha)
$ErrorActionPreference='Stop'
$d=$PSScriptRoot; $root=(Resolve-Path "$d/../..").Path
$p="$root/build/aoyama-blue-20261212/ue"
$old=[IO.Path]::GetFullPath("$root/dist/RaceSpectator-pit-animation-r2-20261212")
$new=[IO.Path]::GetFullPath("$root/dist/RaceSpectator-progress-20261212")
$rel='RaceSpectator/Binaries/Win64/RaceSpectator-Win64-Shipping.exe'
$sim='RaceSpectator/Binaries/Win64/sim_ffi.dll'
$asset='RaceSpectator/SimAssets/tracks'
function Hash($f){(Get-FileHash -LiteralPath $f).Hash}
if((Hash $Dll) -ne $Sha){throw 'Unexpected simulation build'}
if(Test-Path $new){throw 'stage exists'}
robocopy $old $new /E /XD Saved /NFL /NDL /NJH /NJS /NP
if($LASTEXITCODE -ge 8){throw 'Clone failed'}

Copy-Item -LiteralPath $Dll -Destination "$new/$sim" -Force
$changes=@($sim)
$items=@(foreach($f in Get-ChildItem -LiteralPath $old -Recurse -File){
    $r=$f.FullName.Substring($old.Length+1).Replace('\','/')
    if($r.StartsWith('RaceSpectator/Saved/')){continue}
    $h=Hash "$new/$r"
    if($r -notin $changes -and $h -ne (Hash $f.FullName)){throw "Unexpected alteration: $r"}
    @{file=$r;sha=$h}
})
@{old=$old;new=$new;files=$items}|ConvertTo-Json -Depth 4|Set-Content "$d/queue-stage.json"



