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
$container='RaceSpectator-WetVisuals-Windows'
$materials=@('M_RaceSoftPuff')
$rsp="$out/wet-assets.rsp"
$materials | ForEach-Object {
    '"' + "$c/RaceSpectator/Content/Spike/Materials/$_" + '.uasset" "../../../RaceSpectator/Content/Spike/Materials/' + $_ + '.uasset"'
} | Set-Content $rsp -Encoding ascii
$cmd="$out/wet-iostore.rsp"
('-Output="'+$out+'/'+$container+'.utoc" -ContainerName='+$container+' -ResponseFile="'+$rsp+'"') | Set-Content $cmd -Encoding ascii
$opts=@($p,('-CreateGlobalContainer="'+$out+'/not-for-deploy.utoc"'),('-CookedDirectory="'+$c+'"'),('-Commands="'+$cmd+'"'),('-ProjectStore="'+$c+'/ue.projectstore"'),'-platform=Windows','-unattended')
& $UnrealPak @opts *> "$out/wet-iostore.log"
if($LASTEXITCODE -ne 0){Get-Content "$out/wet-iostore.log" -Tail 30; throw 'Wet Visuals IoStore pack failed'}
'Race soft particles 1.0' | Set-Content "$out/WetVisualVersion.txt" -Encoding ascii
('"'+$out+'/WetVisualVersion.txt" "../../../RaceSpectator/Content/Spike/Materials/WetVisualVersion.txt"') | Set-Content "$out/wet-marker.rsp" -Encoding ascii
& $UnrealPak "$out/$container.pak" "-Create=$out/wet-marker.rsp" *> "$out/wet-marker.log"
if($LASTEXITCODE -ne 0){Get-Content "$out/wet-marker.log" -Tail 30; throw 'Wet Visuals marker PAK failed'}
Get-ChildItem "$out/$container.*" | Get-FileHash -Algorithm SHA256
