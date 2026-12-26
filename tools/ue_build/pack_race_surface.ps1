param(
    [Parameter(Mandatory=$true)][string]$Project,
    [Parameter(Mandatory=$true)][string]$Output,
    [string]$UnrealPak = 'C:/Program Files/Epic Games/UE_5.8/Engine/Binaries/Win64/UnrealPak.exe'
)
$ErrorActionPreference='Stop'
$p=(Resolve-Path -LiteralPath $Project).Path
$c=Join-Path (Split-Path -Parent $p) 'Saved/Cooked/Windows'
if(!(Test-Path -LiteralPath "$c/ue.projectstore")) { throw 'No Windows cook project store' }
$out=(New-Item -ItemType Directory -Force $Output).FullName
$container='RaceSpectator-SurfaceImmersion-Windows'
$materials=@('M_RaceGrime','M_RaceRubberDeposit','M_RaceRubberMarbles','M_RaceRubberStreak')
$rsp="$out/surface-assets.rsp"
$materials | ForEach-Object {
    '"' + "$c/RaceSpectator/Content/Spike/Materials/$_" + '.uasset" "../../../RaceSpectator/Content/Spike/Materials/' + $_ + '.uasset"'
} | Set-Content $rsp -Encoding ascii
$cmd="$out/surface-iostore.rsp"
('-Output="'+$out+'/'+$container+'.utoc" -ContainerName='+$container+' -ResponseFile="'+$rsp+'"') | Set-Content $cmd -Encoding ascii
$opts=@($p,('-CreateGlobalContainer="'+$out+'/not-for-deploy.utoc"'),('-CookedDirectory="'+$c+'"'),('-Commands="'+$cmd+'"'),('-ProjectStore="'+$c+'/ue.projectstore"'),'-platform=Windows','-unattended')
& $UnrealPak @opts *> "$out/surface-iostore.log"
if($LASTEXITCODE -ne 0){Get-Content "$out/surface-iostore.log" -Tail 30; throw 'Surface IoStore pack failed'}
'Replay-linked Race Surface 1.0' | Set-Content "$out/SurfaceWearVersion.txt" -Encoding ascii
('"'+$out+'/SurfaceWearVersion.txt" "../../../RaceSpectator/Content/Spike/Materials/SurfaceWearVersion.txt"') | Set-Content "$out/surface-marker.rsp" -Encoding ascii
& $UnrealPak "$out/$container.pak" "-Create=$out/surface-marker.rsp" *> "$out/surface-marker.log"
if($LASTEXITCODE -ne 0){Get-Content "$out/surface-marker.log" -Tail 30; throw 'Surface marker PAK failed'}
Get-ChildItem "$out/$container.*" | Get-FileHash -Algorithm SHA256
