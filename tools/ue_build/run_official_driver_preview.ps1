# Launch the private common adult-driver preview. This is not the Shipping release
# and never changes dist, desktop shortcuts, the master checkout or global settings.
param([ValidateSet('Formula','GT3','Road')][string]$Class='Formula',
      [string]$EngineDir='C:\Program Files\Epic Games\UE_5.8',
      [int]$Seed=1812594824)
$ErrorActionPreference='Stop'
$Root=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Editor=Join-Path $EngineDir 'Engine\Binaries\Win64\UnrealEditor.exe'
if(!(Test-Path -LiteralPath $Editor)){throw 'UE editor not found'}
$Run=Join-Path $Root ('target\driver-redesign-20261229\user-preview\'+(Get-Date -Format yyyyMMdd-HHmmss)+'-'+$Class)
New-Item -ItemType Directory -Path $Run -Force | Out-Null
. (Join-Path $PSScriptRoot 'build_environment.ps1')
$ArgsList=@(
    (Join-Path $Root 'ue\RaceSpectator.uproject'),
    '/Game/Spike/Maps/L_Expanded?game=/Script/RaceSpectator.RaceSpectatorGameMode',
    '-game','-SimAppVenueWalls','-NoSplash','-NoAnalytics','-NoCrashDialog',
    '-NoZenAutoLaunch','-ddc=InstalledNoZenLocalFallback',
    "-LocalDataCachePath=$Root\target\driver-redesign-20261229\ddc",
    '-SharedDataCachePath=None',"-SimAppSeed=$Seed",'-SimAppLaps=5',
    '-SimAppDriverFigure=v2',"-UserDir=$Run\user","-abslog=$Run\runtime.log","-SimAppOut=$Run"
)
switch($Class){
    Formula {$ArgsList+=@('-SimAppFormula','-SimAppFormulaCC0RaisedSample=closure','-SimAppFormulaCC0PhotoWheel','-SimAppFormulaCC0ApprovedGrip','-SimAppFormulaCC0FullGripRange','-SimAppFormulaCC0HeadYaw','-SimAppFormulaRBPreview','-SimAppFormulaMCLPreview','-SimAppFormulaAdditionalPreview','-SimAppFormulaExtendedPreview')}
    GT3 {$ArgsList+='-SimAppGT3OfficialAdultPreview'}
    Road {$ArgsList+=@('-SimAppRoad','-SimAppRoadOfficialAdultPreview')}
}
$ArgsList|Set-Content (Join-Path $Run 'args.txt')
Write-Host "Private driver preview: $Class. Logs: $Run"
Invoke-RacingScopedCommand $Root { & $Editor @ArgsList; if($LASTEXITCODE -ne 0){throw "UE preview exit: $LASTEXITCODE"} } -AllowStandardUeExternalFiles