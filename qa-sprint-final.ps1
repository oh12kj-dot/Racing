param([Parameter(Mandatory)][string]$Package,[string]$Run='pit-brisk-qa',[int]$Seed=1812594824,[switch]$Direct)
$ErrorActionPreference='Stop'
$package=(Resolve-Path $Package).Path
$out=(New-Item -ItemType Directory -Force "$PSScriptRoot/$Run").FullName
$keys=[ordered]@{pre='1,-.35'; hose='1,1.95'; front='1,4.05'; rear='1,7.58'; ground='1,9.23'; clear='1,12.30'; repeat='1,4.05'; other='2,4.05'}
$script='pause;key:B;'
foreach($e in $keys.GetEnumerator()){
    $script+="pitseek:$($e.Value);wait:.35;pitcrewstate:$($e.Key);shot:$($e.Key);"
}
$script+='quit'
$args=@('-SimAppVenueWalls','-RenderOffscreen','-unattended','-notrace','-nosound','-Windowed',
    '-ResX=1600','-ResY=900','-ExecCmds="t.MaxFPS 30"',("-SimAppSeed="+$Seed),'-SimAppLaps=8','-SimAppPreroll=1',
    ('-UserDir='+$out+'/userdata'),('-SimAppOut='+$out),('-SimAppRaceReport='+$out+'/race.txt'),
    ('-SimAppPitCrewReport='+$out+'/crew.txt'),('-SimAppScript="'+$script+'"'))
$exe=if($Direct){"$package/RaceSpectator/Binaries/Win64/RaceSpectator-Win64-Shipping.exe"}else{"$package/RaceSpectator.exe"}
$p=Start-Process -FilePath $exe -ArgumentList $args -WorkingDirectory $package -WindowStyle Hidden -PassThru
try {
    if(!$p.WaitForExit(420000)){throw 'Pit animation smoke timeout'}
    if($p.ExitCode){throw "Pit animation smoke exit $($p.ExitCode)"}
    $check=@{}
    foreach($key in $keys.Keys) { $check[$key]=ConvertFrom-StringData ((Get-Content -Raw -LiteralPath "$out/crew.txt.$key").Trim()) }
    function Assert-Number($key,$name,$value) {
        $actual=[double]$check[$key][$name]
        if([math]::Abs($actual-$value) -gt 0.08){throw "$key $name expected $value, got $actual"}
    }
    foreach($key in @('front','rear','repeat','other')){
        Assert-Number $key selected_body_lift_cm 9
        Assert-Number $key selected_hub_lift_cm 5
        if([int]$check[$key].selected_workers -lt 1){throw "No mechanic at $key"}
    }
    foreach($key in @('pre','ground','clear')){
        Assert-Number $key selected_body_lift_cm 0
        Assert-Number $key selected_hub_lift_cm 0
    }
    foreach($key in @('pre','clear')){Assert-Number $key selected_workers 0}
    if($check.front.pose_hash -ne $check.repeat.pose_hash){throw "Paused seek did not reproduce the wheel pose"}
    $check.GetEnumerator() | Sort-Object Name | ForEach-Object { [PSCustomObject]@{phase=$_.Name;body_cm=$_.Value.selected_body_lift_cm;hubs_cm=$_.Value.selected_hub_lift_cm;crew=$_.Value.selected_workers;hash=$_.Value.pose_hash} } | Format-Table -Auto
    Get-ChildItem $out -File | Select Name,Length
    Get-Content -LiteralPath "$out/race.txt"
}finally{ if(!$p.HasExited){Stop-Process -Id $p.Id -ErrorAction SilentlyContinue} }
