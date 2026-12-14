param([Parameter(Mandatory)][string]$Package,[Parameter(Mandatory)][string]$Out,[ValidateSet(5,9)][int]$ExpectedRoadFamilies=9)
$ErrorActionPreference='Stop'
$Package=(Resolve-Path -LiteralPath $Package).Path
$Out=(New-Item -Path $Out -ItemType Directory -Force).FullName
$cases=@(
 @{Mode='5-key';  Flags=@(); Match='setup_laps=5.*weather=dry'},
 @{Mode='8-click'; Flags=@('-SimAppRaceMenuTestRain','-SimAppRaceMenuTestDamage'); Match='setup_laps=8.*weather=wet.*damage=on'; Size=@(1280,720)},
 @{Mode='formula-click'; Flags=@(); Match='setup_laps=5.*weather=dry.*formula=AX-26'},
 @{Mode='formula8-key'; Flags=@(); Match='setup_laps=8.*weather=dry.*formula=AX-26'},
 @{Mode='road-click'; Flags=@(); Match="setup_laps=5.*weather=dry.*road=ROAD-SPORT models=$ExpectedRoadFamilies grid=24"; Size=@(960,540)},
 @{Mode='road-key'; Flags=@(); Match="setup_laps=5.*weather=dry.*road=ROAD-SPORT models=$ExpectedRoadFamilies grid=24"}
)
foreach($case in $cases){
 $name=$case.Mode
 $report=Join-Path $Out "$name.txt"
 if(Test-Path $report){throw "Use a fresh test output folder: $report"}
 $user=Join-Path $Out "user-$name"
 $args=@('-SimAppVenueWalls','-unattended','-nosound','-NoCrashDialog',("-UserDir=""$user"""),
 '-SimAppSeed=1812594824','-SimAppPreroll=2',"-SimAppRaceMenuTest=$name",("-SimAppRaceMenuReport=""$report"""))+$case.Flags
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
        if($v -notmatch 'family_order=(\d{24})$'){throw "Missing complete native family order: $v"}
        $ids=@($Matches[1].ToCharArray() | ForEach-Object {[int]$_ - [int][char]'0'} | Sort-Object -Unique)
        if(($ids -join ',') -cne ((0..($ExpectedRoadFamilies-1)) -join ',')){throw "Native grid does not cover every family: $v"}
    }
    if($case.Size -and !(Test-Path -LiteralPath $png)){throw "Missing native menu capture: $png"}
    Write-Output "$name : $v"
 }finally{if(!$p.HasExited){Stop-Process -Id $p.Id -ErrorAction SilentlyContinue}}
}
