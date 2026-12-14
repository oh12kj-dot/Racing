param(
    [Parameter(Mandatory)][string]$Package,
    [Parameter(Mandatory)][string]$Out,
    [int]$Seed=1812594824,
    [int]$ControlSeed=3,
    [switch]$Replay,
    [switch]$AllContexts
)
$ErrorActionPreference='Stop'
$Package=(Resolve-Path -LiteralPath $Package).Path
$Out=(New-Item -ItemType Directory -Force $Out).FullName
$exe=Join-Path $Package 'RaceSpectator.exe'
if(!(Test-Path -LiteralPath $exe)){throw "Missing packaged RaceSpectator.exe"}
$Profile=Join-Path $Out 'profile'
$config=(New-Item -ItemType Directory -Force "$Profile/Saved/Config/Windows").FullName
$ini=Join-Path $config 'GameUserSettings.ini'
if(!(Test-Path -LiteralPath $ini)){
@"
[RaceSpectator.Audio]
Muted=False

[RaceSpectator.Speech]
TeamRadio=True
Commentary=True

[RaceSpectator.Subtitles]
English=True
Japanese=True
"@ | Set-Content -LiteralPath $ini -Encoding utf8
}
function Run-Opening([string]$Name,[int]$Expected,[int]$Laps,[int]$RaceSeed,[string[]]$Switches,[switch]$Repeat){
    $dest=(New-Item -ItemType Directory -Force (Join-Path $Out $Name)).FullName
    $trace=Join-Path $dest 'cast.txt'
    $wav=Join-Path $dest 'mix.wav'
    $script=if($Repeat){'waitplay:12;pause;skip:-12;play;waitplay:12;quit'}else{'waitplay:12;quit'}
    $params=@(
        '-SimAppVenueWalls','-NullRHI','-benchmark','-fps=60','-NoVSync','-unattended','-nosound','-NoCrashDialog',
        ('-UserDir="'+$Profile+'"'),"-SimAppSeed=$RaceSeed","-SimAppLaps=$Laps",'-SimAppPreroll=9','-SimAppSeconds=21',
        ('-SimAppAudioCapture="'+$wav+'"'),('-SimAppVoiceCastReport="'+$trace+'"'),
        ('-SimAppOut="'+$dest+'"'),('-SimAppScript="'+$script+'"')
    ) + $Switches
    $proc=Start-Process -FilePath $exe -ArgumentList $params -WorkingDirectory $Package -PassThru -WindowStyle Hidden
    try{
        if(!$proc.WaitForExit(180000) -or $proc.ExitCode){throw "Native validation failed on $Name (exit $($proc.ExitCode))"}
    }finally{if(!$proc.HasExited){Stop-Process -Id $proc.Id -ErrorAction SilentlyContinue}}
    $events=@(Get-Content -LiteralPath $trace | Where-Object {$_ -match '^voice_cast cue=6[0-5] mode=2 |^voice_cast cue=59 mode=2 '})
    $expectedCount=if($Repeat){2}else{1}
    if($events.Count -ne $expectedCount){throw "$Name expected $expectedCount opening(s): $events"}
    $takes=@($events | ForEach-Object {
        if($_ -notmatch "^voice_cast cue=$Expected mode=2 tick=(?<tick>\d+) .*?wording=(?<take>[01])\b"){throw "$Name wrong context/take: $_"}
        if([int]$Matches.tick -lt 120){throw "$Name played before green: $_"}
        [int]$Matches.take
    })
    if(@($takes | Select-Object -Unique).Count -ne 1){throw "Replay consumed a second opening: $events"}
    $saved=@(Get-Content -LiteralPath $ini | Where-Object {$_ -match "^Deck$Expected=$($takes[0])$"})
    if($saved.Count -ne 1){throw "$Name expected persisted Deck$Expected=$($takes[0])"}
    Write-Host "$Name opening cue=$Expected take=$($takes[0]) count=$expectedCount"
    return $takes[0]
}
$a=Run-Opening 'same-profile-1' 59 5 $Seed @()
$b=Run-Opening 'same-profile-2' 59 5 $Seed @()
$c=Run-Opening 'same-profile-3' 59 5 $Seed @()
if($a -eq $b -or $b -eq $c){throw 'Successive same-settings runs repeated an opening'}
if($Replay){
    $d=Run-Opening 'replay-same-opening' 59 5 $Seed @() -Repeat
    if($c -eq $d){throw 'New race should have advanced the intro deck before replay'}
}
$null=Run-Opening 'wet-control' 61 5 $ControlSeed @('-SimAppLightRain')
$null=Run-Opening 'formula-control' 63 5 $ControlSeed @('-SimAppFormula')
$null=Run-Opening 'road-control' 65 5 $ControlSeed @('-SimAppRoad')
if($AllContexts){
    $null=Run-Opening 'gt3-eight-control' 60 8 $ControlSeed @()
    $null=Run-Opening 'wet-eight-control' 62 8 $ControlSeed @('-SimAppLightRain')
    $null=Run-Opening 'formula-eight-control' 64 8 $ControlSeed @('-SimAppFormula')
}

