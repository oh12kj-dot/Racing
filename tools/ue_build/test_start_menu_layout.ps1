param([Parameter(Mandatory)][string]$Package,[Parameter(Mandatory)][string]$Out,[ValidateSet(5,9,13,17)][int]$ExpectedRoadFamilies=17)
$ErrorActionPreference='Stop'
$Package=(Resolve-Path -LiteralPath $Package).Path
$Out=(New-Item -Path $Out -ItemType Directory -Force).FullName
$cases=@(
 @{Mode='5-key';  Flags=@(); Match='setup_laps=5.*weather=dry.*damage=off'},
 @{Mode='8-click'; Flags=@('-SimAppRaceMenuTestRain','-SimAppRaceMenuTestDamage'); Match='setup_laps=8.*weather=wet.*damage=on'; Size=@(1280,720)},
 @{Mode='formula-click'; Flags=@(); Match='setup_laps=5.*weather=dry.*damage=off.*formula=AX-26'},
 @{Mode='formula8-key'; Flags=@(); Match='setup_laps=8.*weather=dry.*damage=off.*formula=AX-26'},
 @{Mode='road8-wet-click'; Input='road8-click'; Flags=@('-SimAppRaceMenuTestRain','-SimAppRaceMenuTestDamage'); Match="setup_laps=8.*weather=wet.*matching_tyres=24.*damage=on.*road=ROAD-SPORT models=$ExpectedRoadFamilies grid=24"; Size=@(960,540)},
 @{Mode='road8-key'; Flags=@('-SimAppNoPitCrew'); Match="setup_laps=8.*weather=dry.*damage=off.*road=ROAD-SPORT models=$ExpectedRoadFamilies grid=24"},
 @{Mode='road-click'; Flags=@(); Match="setup_laps=5.*weather=dry.*damage=off.*road=ROAD-SPORT models=$ExpectedRoadFamilies grid=24"; Size=@(960,540)},
 @{Mode='road-key'; Flags=@(); Match="setup_laps=5.*weather=dry.*damage=off.*road=ROAD-SPORT models=$ExpectedRoadFamilies grid=24"},
 @{Mode='formula-wet-click'; Input='formula-click'; Flags=@('-SimAppRaceMenuTestRain'); Match='setup_laps=5.*weather=wet.*matching_tyres=24.*damage=off.*formula=AX-26'; Size=@(1280,720)},
 @{Mode='formula8-wet-key'; Input='formula8-key'; Flags=@('-SimAppRaceMenuTestRain'); Match='setup_laps=8.*weather=wet.*matching_tyres=24.*damage=off.*formula=AX-26'},
 @{Mode='road-wet-click'; Input='road-click'; Flags=@('-SimAppRaceMenuTestRain'); Match="setup_laps=5.*weather=wet.*matching_tyres=24.*damage=off.*road=ROAD-SPORT models=$ExpectedRoadFamilies grid=24"; Size=@(960,540)},
 @{Mode='road-wet-key'; Input='road-key'; Flags=@('-SimAppRaceMenuTestRain'); Match="setup_laps=5.*weather=wet.*matching_tyres=24.*damage=off.*road=ROAD-SPORT models=$ExpectedRoadFamilies grid=24"},
 @{Mode='gt3-damage-key'; Input='5-key'; Flags=@('-SimAppRaceMenuTestDamage'); Match='setup_laps=5.*weather=dry.*damage=on'},
 @{Mode='formula-damage-click'; Input='formula-click'; Flags=@('-SimAppRaceMenuTestDamage'); Match='setup_laps=5.*weather=dry.*damage=on.*formula=AX-26'},
 @{Mode='formula8-wet-damage-key'; Input='formula8-key'; Flags=@('-SimAppRaceMenuTestRain','-SimAppRaceMenuTestDamage'); Match='setup_laps=8.*weather=wet.*matching_tyres=24.*damage=on.*formula=AX-26'},
 @{Mode='road-wet-damage-click'; Input='road-click'; Flags=@('-SimAppRaceMenuTestRain','-SimAppRaceMenuTestDamage'); Match="setup_laps=5.*weather=wet.*matching_tyres=24.*damage=on.*road=ROAD-SPORT models=$ExpectedRoadFamilies grid=24"},
 @{Mode='road-damage-key'; Input='road-key'; Flags=@('-SimAppRaceMenuTestDamage'); Match="setup_laps=5.*weather=dry.*damage=on.*road=ROAD-SPORT models=$ExpectedRoadFamilies grid=24"}
)
foreach($case in $cases){
 $name=$case.Mode
 $inputMode=if($case.Input){$case.Input}else{$name}
 $report=Join-Path $Out "$name.txt"
 if(Test-Path $report){throw "Use a fresh test output folder: $report"}
 $user=Join-Path $Out "user-$name"
 $args=@('-SimAppVenueWalls','-unattended','-nosound','-NoCrashDialog',("-UserDir=""$user"""),
 '-SimAppSeed=1812594824','-SimAppPreroll=2',"-SimAppRaceMenuTest=$inputMode",("-SimAppRaceMenuReport=""$report"""))+$case.Flags
 if($case.Size){
   $png=Join-Path $Out "$name.png"
   $args+=@('-RenderOffscreen','-Windowed',"-ResX=$($case.Size[0])","-ResY=$($case.Size[1])",("-SimAppRaceMenuCapture=""$png"""))
 }else{$args+='-NullRHI'}
 $p=Start-Process -FilePath (Join-Path $Package 'RaceSpectator.exe') -WorkingDirectory $Package -ArgumentList $args -PassThru -WindowStyle Hidden
 try{
    if(!$p.WaitForExit(180000) -or $p.ExitCode){throw "$name native check failed: $($p.ExitCode)"}
    $v=(Get-Content -LiteralPath $report -Raw).Trim()
    if($v -notmatch ('menu=pass.*'+$case.Match)){throw "Unexpected result: $v"}
    if($name -like 'road-*'){
        if($ExpectedRoadFamilies -ge 13){
            if($v -notmatch 'family_order=(\d{1,2}(?:,\d{1,2}){23})$'){throw "Missing complete native family order: $v"}
            $order=@($Matches[1].Split(',') | ForEach-Object {[int]$_})
            if($order[-1] -ne 9 -or @($order | Where-Object { $_ -eq 9 }).Count -ne 1){throw "Expected one Corvette ZR1, starting last: $v"}
        }else{
            if($v -notmatch 'family_order=(\d{24})$'){throw "Missing complete legacy native family order: $v"}
            $order=@($Matches[1].ToCharArray() | ForEach-Object {[int]$_ - [int][char]'0'})
        }
        $ids=@($order | Sort-Object -Unique)
        if(($ids -join ',') -cne ((0..($ExpectedRoadFamilies-1)) -join ',')){throw "Native grid does not cover every family: $v"}
    }
    if($case.Size -and !(Test-Path -LiteralPath $png)){throw "Missing native menu capture: $png"}
    Write-Output "$name : $v"
 }finally{if(!$p.HasExited){Stop-Process -Id $p.Id -ErrorAction SilentlyContinue}}
}
