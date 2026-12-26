#include "RaceSpectatorGameMode.h"
#include "SimAppOptions.h"
#include "VenueCrowdAnimation.h"
#include "RoadSportRoster.h"
#include "GT3Roster.h"
#include "CoreGlobals.h"
#include "RaceBroadcastIntro.h"
#include "RaceDisplayPresets.h"
#include "ClearSkyAppearance.h"
#include "RoadHotParts.h"
#include "CourseLook.h"
#include "RaceRainAppearance.h"
#include "RaceStartMenu.h"
#include "RaceSettings.h"
#include "VenueRoadDetail.h"
#include "RaceRoster.h"
#include "RaceDisplayModes.h"
#include "RaceFiles.h"
#include "RaceGarageStudio.h"
#include "RaceQaViews.h"
#include "RaceStatus.h"
#include "RaceText.h"
#include "RaceWheels.h"

#include "RaceSpectator.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "SimWorker.h"
#include "Misc/App.h"
#include "Misc/MessageDialog.h"

#include "CineCameraActor.h"
#include "CineCameraComponent.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include <limits>
#include "Engine/GameViewportClient.h"
#include "Engine/LocalPlayer.h"
#include "Kismet/GameplayStatics.h"
#include "GameFramework/GameUserSettings.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Framework/Application/SlateApplication.h"
#include "Components/InputComponent.h"
#include "Components/StaticMeshComponent.h"
#include "InputCoreTypes.h"
#include "EngineUtils.h"
#include "HAL/IConsoleManager.h"
#include "HAL/FileManager.h"
#include "UnrealClient.h"
#include "Slate/SceneViewport.h"
#include "Camera/PlayerCameraManager.h"
#include "GameFramework/PlayerController.h"
#include "GameFramework/PlayerInput.h"
#include "GameFramework/SpectatorPawn.h"
#include "HAL/PlatformProcess.h"
#include "HAL/PlatformTime.h"
#include "Misc/FileHelper.h"
#include "Misc/ConfigCacheIni.h"
#include "GenericPlatform/GenericApplication.h"
#include "Widgets/SWindow.h"
#include "SceneViewExtension.h"
#include "SceneView.h"
#include "DynamicResolutionState.h"
#include "Misc/Paths.h"
#include "RenderCore.h"
#include "RHI.h"
#include "HDRHelper.h"
#include "RaceScreenshot.h"
#include "RaceHdrOutput.h"
#include "RaceHudAutoHide.h"
#include "Components/PointLightComponent.h"
#include "Components/LightComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/DirectionalLightComponent.h"
#include "Components/ExponentialHeightFogComponent.h"
#include "Engine/DirectionalLight.h"
#include "Engine/SkyLight.h"
#include "Engine/ExponentialHeightFog.h"
#include "ProceduralMeshComponent.h"
#include "Components/MeshComponent.h"
#include "SpectatorBodyMesh.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

using namespace RaceDisplayModes;
using namespace RaceFiles;
using namespace RaceStatus;
using namespace RaceText;
using namespace RaceWheels;

namespace
{
	constexpr uint32 RaceArm = SIM_ARM_ALL; // accepted race wiring (same as G0)
	// The app's race (PLAN APP1, user decisions 2026-12-08/09): Pb2Config::app — pb2_current + following-gap fix
	// (both), real 8 m grid, two-wide start lanes (S10b), incident flags; 5 laps.
	constexpr uint32 DefaultPreset = SIM_PRESET_APP;
	constexpr uint32 DefaultLaps = 5;
	// Recording cap when running without -SimAppSeconds: 15 min of race (~0.5 GB, PLAN APP1 §1-3).
	constexpr double MaxRaceSeconds = 15.0 * 60.0;
	// -SimAppLaps= is clamped to this (the recording grows with the race length).
	constexpr uint32 MaxLaps = 50;
}

ARaceSpectatorGameMode::ARaceSpectatorGameMode()
{
	PrimaryActorTick.bCanEverTick = true;
	PrimaryActorTick.bStartWithTickEnabled = true;
	DefaultPawnClass = ASpectatorPawn::StaticClass();
}

void ARaceSpectatorGameMode::BeginPlay()
{
	Super::BeginPlay();
	RaceClearSky::Apply(GetWorld());
	RaceClearSky::FreezeCloudWind(GetWorld());
	ReadSavedSettings();
	ReadCommandLine();
	if (Qa.RunSettingsSelfTests()) return;
	Menu.ReadIntroOptions();
	if (!Qa.ReadMenuTests()) return;
	ReadGarageTravel();
	Menu.SetWaitingForChoice(WantsStartMenu());
	if (!Menu.bWaitingForRaceChoice) StartRace();
}

/** What the viewer chose last time: display, sound, cockpit motion, battle window, control bar. */
void ARaceSpectatorGameMode::ReadSavedSettings()
{
	Display.ReadDisplayPreset();
    RaceAudio.LoadSettings();
    if(GConfig) GConfig->GetFloat(TEXT("RaceSpectator.Cockpit"),TEXT("MotionStrength"),Cabin.CabinMotionStrength,GGameUserSettingsIni);
    {
        bool bPip=true;
        if(GConfig) GConfig->GetBool(TEXT("RaceSpectator.Immersion"),TEXT("BattlePip"),bPip,GGameUserSettingsIni);
        Pip.BattlePip.SetEnabled(bPip);
        bool bBarAuto=true;
        if(GConfig) GConfig->GetBool(TEXT("RaceSpectator.Immersion"),TEXT("ControlsAutoHide"),bBarAuto,GGameUserSettingsIni);
        HudDesk.bControlsAutoHide=bBarAuto;
    }
    Cabin.CabinMotionStrength=FMath::IsFinite(Cabin.CabinMotionStrength)?FMath::Clamp(Cabin.CabinMotionStrength,0.f,1.f):.65f;
    { double Parsed=View.ExposureBias; if(FSimAppOptions::Get().ExposureBias.Read(Parsed)&&FMath::IsFinite(Parsed)) View.ExposureBias=FMath::Clamp(float(Parsed),-8.f,8.f); }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP exposure_bias=%.2f"),View.ExposureBias);
    {
        const auto* HdrSettings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
        const float PaperWhite=HdrSettings ? HdrSettings->GetHDRPaperWhiteNits() : RaceHdrOutput::DefaultPaperWhiteNits;
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP hdr available=%d enabled=%d nits=%d paper_white=%.0f"),
            Display.IsHdrAvailable()?1:0,Display.IsHdrEnabled()?1:0,Display.HdrPeakNits(),PaperWhite);
    }
}

void ARaceSpectatorGameMode::ReadCommandLine()
{
    Run.bRoadPhotoIsolate=FSimAppOptions::Get().bRoadPhotoIsolate;
	// The circuit's walls, run-off and scenery are the product, so they are on unless
	// -SimAppNoVenueWalls asks for the bare track. -SimAppVenueWalls is still accepted
	// (desktop shortcuts and older scripts pass it) but no longer does anything.
	Run.bCmdVenueWalls = !FSimAppOptions::Get().bNoVenueWalls;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP venue_walls=%d"), Run.bCmdVenueWalls ? 1 : 0);
	bCmdRaceReport = FSimAppOptions::Get().bRaceReport;
	bCmdSeconds = FSimAppOptions::Get().Seconds.Read(CmdSecondsValue);
	FSimAppOptions::Get().RaceReport.Read(Reports.CmdRaceReportPath);
	FSimAppOptions::Get().GT3Report.Read(Reports.CmdGT3ReportPath);
	Qa.bCmdGarageMenuTest = FSimAppOptions::Get().bGarageMenuTest;
	Drive.bCmdDriveInput = FSimAppOptions::Get().DriveInput.Read(Drive.CmdDriveInput);
	Drive.bCmdDriveLog = FSimAppOptions::Get().bDriveLog;
	Run.bCmdRenderOffscreen = FSimAppOptions::Get().bRenderOffscreen;
}

void ARaceSpectatorGameMode::ReadGarageTravel()
{
	// Back from a test drive, or into one: the garage and the drive are entered by level reload.
	const FString GarageOpt = UGameplayStatics::ParseOption(OptionsString, TEXT("SpectatorGarage"));
	if (!GarageOpt.IsEmpty())
	{
		Run.bGarage = true;
		Run.bRoadRace = GarageOpt.Equals(TEXT("road"), ESearchCase::IgnoreCase);
		Run.bFormulaRace = GarageOpt.Equals(TEXT("formula"), ESearchCase::IgnoreCase);
		Run.GarageStartIndex = FCString::Atoi(*UGameplayStatics::ParseOption(OptionsString, TEXT("GarageCar")));
		Run.bTestDrive = UGameplayStatics::HasOption(OptionsString, TEXT("TestDrive"));
		Menu.PendingMenuLaps = 5;
	}
}

/** A plain start (double click or the desktop shortcut) shows the start menu. Explicit playback and
 *  headless tools must still start the race directly without needing interactive input. */
bool ARaceSpectatorGameMode::WantsStartMenu() const
{
	uint32 ExplicitLaps = 0;
	double ExplicitSeconds = CmdSecondsValue;
	FString ScriptArg;
	const bool bAutomation = FSimAppOptions::Get().bFormula || FSimAppOptions::Get().bRoad || FSimAppOptions::Get().Laps.Read(ExplicitLaps)
		|| (bCmdSeconds && ExplicitSeconds > 0.)
		|| FSimAppOptions::Get().Script.Read(ScriptArg)
		|| FSimAppOptions::Get().bNoHud || FSimAppOptions::Get().bRenderOffscreen
		|| FSimAppOptions::Get().bNullRhi || FSimAppOptions::Get().bUnattended
		|| bCmdRaceReport || FSimAppOptions::Get().bStopAtFinish
		|| FSimAppOptions::Get().bDirectorTest || FSimAppOptions::Get().bVenueSightTest
		|| FSimAppOptions::Get().bFacilityTest || FSimAppOptions::Get().bRoadDetailTest
		|| FSimAppOptions::Get().bFieldFinishTest || FSimAppOptions::Get().bInstantReplayTest || FSimAppOptions::Get().bLiveCameraTest;
	return UGameplayStatics::HasOption(OptionsString,TEXT("SpectatorMenuReturned")) ||
        !Run.SettingsTest.IsEmpty() || Run.StartMenuTestLaps > 0 ||
		(Run.bCmdVenueWalls && !bAutomation && !IsRunningDedicatedServer() && !FSimAppOptions::Get().Garage.IsSet());
}

void ARaceSpectatorGameMode::StartRace(uint32 MenuLaps)
{
	FRacePlan Plan;
	if (!DecideRace(MenuLaps, Plan) || !ReadScript() || !ReadReportOptions() || !LoadSimulation()) return;
	FSimRaceInputs Inputs;
	if (!FillRaceInputs(Plan, Inputs) || !ReadRaceFiles(Inputs)) return;
	if (!PrepareCars(Inputs.SpecJson, Plan.Mixed)) return;
	Facts.ResetFacts();
	ResetViews();
	if (Qa.RunSelfTests()) return;
	IncidentLog.ResetIncidents();
	Replay.ResetReplayNotes();
	Desk.ResetAirTime();
	if (Run.bUseDirector && !SetupTrackAndRigs())
	{
		return; // Fail() already called
	}
	if (Run.bUseDirector) { Field.HeatShimmer.Bind(GetWorld(), Venue.Track, Run.bRaceRain); }

	StartRaceAudio(MenuLaps);
	if (!StartWorker(MoveTemp(Inputs))) return;
	SaveLastRaceSetup(Plan);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP start preset=%u mixed=%u follow_gap=%u laps=%u seed=%llu arm=%u run_s=%.1f preroll_s=%.1f max_frames=%lld frame_bytes=%d cg_height_m=%.3f car_actor_groups=%d camera=%s"),
		Plan.Preset, Plan.Mixed, Plan.FollowGap, Plan.Laps, Run.Seed, Run.bRoadRace ? SIM_ARM_NONE : RaceArm, Run.RunSeconds, Run.PrerollSeconds, Playback.Recording->MaxFrames(), static_cast<int32>(sizeof(FSimFrame)),
		Run.CgHeightM, Field.NumCarGroups, Camera ? *Camera->GetName() : TEXT("none"));
}

/** What the menu or the command line asked for. False: Fail() has been called (as in the steps below). */
bool ARaceSpectatorGameMode::DecideRace(uint32 MenuLaps, FRacePlan& Plan)
{
	if (bCmdSeconds) { Run.RunSeconds = CmdSecondsValue; }
	FSimAppOptions::Get().Preroll.Read(Run.PrerollSeconds);
	FSimAppOptions::Get().Seed.Read(Run.Seed);
	if (Run.Seed == 0)
	{
		// Not given: a different race at every launch (wall clock mixed with the cycle counter;
		// the seed only picks the race, the sim itself stays deterministic for a given seed).
		Run.Seed = static_cast<uint64>(FDateTime::UtcNow().GetTicks()) ^ (FPlatformTime::Cycles64() * 0x9E3779B97F4A7C15ull);
		Run.Seed = (Run.Seed & 0x7FFFFFFFFFFFFFFFull) | 1ull;
	}
	const bool bExpandedGrid = GetWorld()->GetMapName().EndsWith(TEXT("L_Expanded"));
	Plan = {DefaultPreset, bExpandedGrid ? 3u : 2u, 1u, DefaultLaps};
	FSimAppOptions::Get().Preset.Read(Plan.Preset);
	if(!FSimAppOptions::Get().Mixed.Read(Plan.Mixed) && Plan.Preset!=SIM_PRESET_APP) Plan.Mixed=1;
	FSimAppOptions::Get().FollowGap.Read(Plan.FollowGap);
    if (!MenuLaps)
    {
        Run.bRaceRain = FSimAppOptions::Get().bLightRain;
        Run.bRaceContactDamage = FSimAppOptions::Get().bContactDamage;
    }
    if (!MenuLaps)
    {
        Run.bRoadRace=FSimAppOptions::Get().bRoad;
        Run.bFormulaRace=!Run.bRoadRace && FSimAppOptions::Get().bFormula;
        if(const auto& GarageClass=FSimAppOptions::Get().Garage)
        {
            Run.bGarage=true;
            Run.bTestDrive=FSimAppOptions::Get().bTestDrive;
            Run.bRoadRace=GarageClass->Equals(TEXT("road"),ESearchCase::IgnoreCase);
            Run.bFormulaRace=GarageClass->Equals(TEXT("formula"),ESearchCase::IgnoreCase);
            FSimAppOptions::Get().GarageCar.Read(Run.GarageStartIndex);
        }
    }
    if (Run.bRoadRace)
    {
        Plan.Mixed=SIM_APP_FIELD_ROAD;
        Plan.Preset=SIM_PRESET_APP;
        Plan.FollowGap=1;
    }
    if (Run.bFormulaRace)
    {
        Plan.Mixed = 0;
        Plan.Preset = SIM_PRESET_APP;
        Plan.FollowGap = 1;
    }
    RaceAudio.SetWetness(Run.bRaceRain ? 1.f : 0.f);
    Plan.bWetOrDamage = Plan.Preset == SIM_PRESET_APP && (Run.bFormulaRace || Run.bRoadRace || Plan.Mixed == 2 || Plan.Mixed == 3);
    if (Run.bRaceRain && !Plan.bWetOrDamage)
    {
        Fail(TEXT("Light rain requires a GT3, Formula AX-26 or Road Sport race"), 3);
        return false;
    }
    RaceRain::SetTrailFix(Run.bRaceRain);
    if (Run.bRaceRain) Field.RainStreaks = RaceRain::Configure(this);
    if (MenuLaps) Plan.Laps = MenuLaps;
	else FSimAppOptions::Get().Laps.Read(Plan.Laps);
    if ((Run.bRoadRace || Run.bFormulaRace) && Plan.Laps != 8) Plan.Laps = 5;
	Run.PrerollSeconds = FMath::Max(0.0, Run.PrerollSeconds);
    // The display car needs recorded frames in which its springs carry it.
    if (Run.bGarage && !Run.bTestDrive) Run.PrerollSeconds = FMath::Max(Run.PrerollSeconds, 1.5);
	Run.bNoHud = FSimAppOptions::Get().bNoHud;
	return true;
}

bool ARaceSpectatorGameMode::ReadScript()
{
	FString ScriptText;
	if (FSimAppOptions::Get().Script.Read(ScriptText))
	{
		ScriptText.ParseIntoArray(Qa.Script, TEXT(";"), true);
		Run.bScripted = Qa.Script.Num() > 0;
	}
    Run.GaragePhotoCamera = FGaragePhotoCamera{};
    if (const auto& PhotoArgs = FSimAppOptions::Get().GaragePhoto)
    {
        if (!Run.bGarage || !Run.bRoadRace || Run.bTestDrive || !RoadSportRoster::IsFamily(Run.GarageStartIndex) || !Run.bScripted
            || !Run.GaragePhotoCamera.Parse(*PhotoArgs))
        {
            Fail(TEXT("SimAppGaragePhoto requires a valid scripted Road Sport garage capture"), 3);
            return false;
        }
        Run.bNoHud = true;
    }
	return true;
}

/** Where this run writes its measurements, and the checks that end the app at once. False: the app is ending. */
bool ARaceSpectatorGameMode::ReadReportOptions()
{
    FString DisplayProbeReport;
    if(Run.bScripted && FSimAppOptions::Get().ResolutionReport.Read(DisplayProbeReport))
        Display.DisplayProbe=FSceneViewExtensions::NewExtension<FRaceDisplayProbe>();
	FSimAppOptions::Get().TimingReport.Read(Reports.TimingReportPath);
	FSimAppOptions::Get().LiveCameraReport.Read(Reports.LiveCameraReportPath);
	if (FSimAppOptions::Get().bLiveCameraTest)
	{
		const bool bPass = RaceCameraStabilizer::SelfTest();
		if (!Reports.LiveCameraReportPath.IsEmpty()) FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Reports.LiveCameraReportPath);
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return false;
	}
	if (!Reports.LiveCameraReportPath.IsEmpty()) Reports.LiveCameraReportRows.Reserve(262144);
	const bool bReplayProbe = FSimAppOptions::Get().bEnableInstantReplay;
	Replay.bInstantReplayEnabled = !FSimAppOptions::Get().bNoInstantReplay
		&& ((!Run.bScripted && Run.RunSeconds <= 0.0) || bReplayProbe);
	Replay.bIncidentReplay = !FSimAppOptions::Get().bNoIncidentReplay;
	Replay.bReplayHold = !FSimAppOptions::Get().bNoReplayHold;
	FSimAppOptions::Get().InstantReplayReport.Read(Reports.InstantReplayReportPath);
	FSimAppOptions::Get().FinishReviewReport.Read(Reports.FinishReviewReport);
	if (FSimAppOptions::Get().bInstantReplayTest)
	{
		const bool bPass = RunBroadcastReplaySelfTest();
		if (!Reports.InstantReplayReportPath.IsEmpty()) FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Reports.InstantReplayReportPath);
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return false;
	}
	FSimAppOptions::Get().BroadcastReport.Read(Reports.BroadcastReportPath);
	FSimAppOptions::Get().SightReport.Read(Reports.SightReportPath);
	View.bRigSight = !FSimAppOptions::Get().bNoRigSight;
	Reports.bCollectFrameStats = Run.bScripted || Run.RunSeconds > 0.0 || !Reports.TimingReportPath.IsEmpty()
		|| bCmdRaceReport;
	if (!Reports.TimingReportPath.IsEmpty()) { Reports.PlaybackTiming.Reserve(16384); }
	if (Reports.bCollectFrameStats)
	{
		Reports.FrameMs.Reserve(16384); Reports.GameMs.Reserve(16384); Reports.RenderMs.Reserve(16384); Reports.GpuMs.Reserve(16384);
	}
	return true;
}

bool ARaceSpectatorGameMode::LoadSimulation()
{
	// The editor exe lives in the engine directory, so delay-load would not find the DLL that
	// RuntimeDependencies copied next to the module. Load it explicitly by full path.
	const FString DllPath = FPaths::ConvertRelativePathToFull(
		FPaths::Combine(FPaths::ProjectDir(), TEXT("Binaries/Win64/sim_ffi.dll")));
    // Process lifetime: the import table and native thread cleanup can still
    // refer to this module across world travel and after each worker returns.
    static void* ProcessFfiDll=nullptr;
    if(!ProcessFfiDll) ProcessFfiDll=FPlatformProcess::GetDllHandle(*DllPath);
    Playback.FfiDllHandle=ProcessFfiDll;
	if (!Playback.FfiDllHandle)
	{
		Fail(FString::Printf(TEXT("cannot load %s"), *DllPath), 3);
		return false;
	}
	return true;
}

bool ARaceSpectatorGameMode::FillRaceInputs(FRacePlan& Plan, FSimRaceInputs& Inputs)
{
    if(!FSimAppOptions::Get().bNoSurfaceWear)
    {
        Inputs.ReadSurfaces=reinterpret_cast<decltype(Inputs.ReadSurfaces)>(
            FPlatformProcess::GetDllExport(Playback.FfiDllHandle,TEXT("sim_race_surfaces")));
        Inputs.ReadBrakeSlip=reinterpret_cast<decltype(Inputs.ReadBrakeSlip)>(
            FPlatformProcess::GetDllExport(Playback.FfiDllHandle,TEXT("sim_race_wheel_brake_slip")));
    }
	Inputs.Setup.preset = Plan.Preset;
	Inputs.Setup.mixed = Plan.Mixed;
	Inputs.Setup.follow_gap_dr = Plan.FollowGap;
	Inputs.Setup.follow_gap_geom = Plan.FollowGap;
	Inputs.Setup.seed = Run.Seed;
	Inputs.Setup.arm = Run.bRoadRace ? SIM_ARM_NONE : RaceArm;
    Inputs.Setup.total_laps = Plan.Laps;
    if (Run.bGarage && Run.bTestDrive)
    {
        Garage.BuildGarageSlots();
        Run.DriveSlot = Garage.GarageSlots.IsValidIndex(Run.GarageStartIndex) ? Garage.GarageSlots[Run.GarageStartIndex] : 0;
        // Keep the garage road test drive at its existing five laps; the others may run without a finish.
        Inputs.Setup.total_laps = Run.bRoadRace ? 5u : SIM_LAPS_UNLIMITED;
        Inputs.bPlayerDrive = true;
        Inputs.PlayerCar = static_cast<uint32>(Run.DriveSlot);
        Run.PrerollSeconds = 0.0; // the start sequence is part of the drive
    }
    if (Run.bRaceRain)
    {
        Inputs.CreateWetRace = reinterpret_cast<decltype(Inputs.CreateWetRace)>(
            FPlatformProcess::GetDllExport(Playback.FfiDllHandle, TEXT("sim_race_create_with_weather")));
        if (!Inputs.CreateWetRace)
        {
            Fail(TEXT("This simulator build does not include wet weather"), 3);
            return false;
        }
    }
    if (Run.bRaceContactDamage)
    {
        if (!Plan.bWetOrDamage)
        {
            Fail(TEXT("Optional contact damage requires a GT3, Formula AX-26 or Road Sport race"), 3);
            return false;
        }
        Inputs.EnableContactDamage = reinterpret_cast<decltype(Inputs.EnableContactDamage)>(
            FPlatformProcess::GetDllExport(Playback.FfiDllHandle, TEXT("sim_race_enable_contact_consequence")));
    }
    if (Run.bRaceContactDamage && !Inputs.EnableContactDamage)
    {
        Fail(TEXT("This simulator build does not include optional contact damage"),3);
        return false;
    }
    Inputs.bStopAtFieldFinish = (Run.RunSeconds <= 0.0 && !Run.bScripted) ||
		FSimAppOptions::Get().bStopAtFinish;
	if (Plan.Laps < 1 || Plan.Laps > MaxLaps)
	{
		UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP setup laps=%u out of range, clamped to [1, %u]"), Plan.Laps, MaxLaps);
		Plan.Laps = FMath::Clamp<uint32>(Plan.Laps, 1, MaxLaps);
		Inputs.Setup.total_laps = Plan.Laps;
	}
	Run.TotalLaps = Plan.Laps;
	return true;
}

bool ARaceSpectatorGameMode::ReadRaceFiles(FSimRaceInputs& Inputs)
{
	const FString Assets = SimAssetsDir();
    if (Run.bCmdVenueWalls &&
        !LoadUtf8(Assets / TEXT("tracks/aoyama_ring.venue.json"), Inputs.VenueJson))
    {
        Fail(TEXT("Cannot read venue wall data"), 2);
        return false;
    }
	if (!LoadUtf8(Assets / TEXT("tracks/aoyama_ring.track.json"), Inputs.TrackJson)
		|| !LoadUtf8(Assets / (Run.bRoadRace ? TEXT("vehicles/road_supra.spec.json") :
            Run.bFormulaRace ? TEXT("vehicles/formula_x.spec.json") : TEXT("vehicles/gt_proto_a.spec.json")), Inputs.SpecJson)
		|| !LoadUtf8(Assets / TEXT("tracks/aoyama_ring.pit.json"), Inputs.PitJson))
	{
		Fail(FString::Printf(TEXT("cannot read assets under %s"), *Assets), 3);
		return false;
	}
	return true;
}

/** Everything that follows the recorded cars: bodies, wheels, cabins, marks, smoke, rain. */
bool ARaceSpectatorGameMode::PrepareCars(const std::string& SpecJson, uint32 Mixed)
{
	if (!Field.Wheels) { Field.Wheels = MakeUnique<FWheelPlayback>(); }
	Field.ReadCarHeights(SpecJson);
	if (!Field.BindCarModels()) return false;
	Field.BindCarEffects();
	if ((Mixed==2 || Mixed==3 || Run.bRoadRace) && !Field.ReadModelProfiles(Mixed)) return false;
	Field.BindRenderParts();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP wheel parts=%d hub_offset_cm=%.2f"),
		Field.Wheels->Parts.Num(), Field.Wheels->HubOffsetCm);
	return true;
}

void ARaceSpectatorGameMode::ResetViews()
{
	FreeCam.bFreeCam = false;
	Pip.bPipEnabled = FSimAppOptions::Get().bPip;
	Pip.PipLastFrame = -1;
	Pip.PipLastCar = INDEX_NONE;
	View.HeliPhase = 0.0;
	for (TActorIterator<ACineCameraActor> It(GetWorld()); It; ++It)
	{
		Camera = *It;
		break;
	}
	Run.bUseDirector = !FSimAppOptions::Get().bNoDirector;
	{
		Desk.Director = MakeUnique<FRaceDirectorV1>();
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_version=v1"));
	}
}

void ARaceSpectatorGameMode::StartRaceAudio(uint32 MenuLaps)
{
    TArray<int32> SoundStyles;
    for(int32 C=0;C<SimMaxCars;++C)
        SoundStyles.Add(Run.bRoadRace ? RoadSportRoster::FamilyBySlot(C) : Run.bFormulaRace ? (C/2)%5 : Field.GT3Cockpit.BodyStyle(C));
    // This race's drivers are drawn from the common-name pool by the race seed (display only;
    // the sim never sees them). Set before the audio cast (surname callouts) and the HUD draw.
    // In a series they are drawn once for all its races.
    RaceRoster::SetSeed(SeriesDesk.BeginSeriesRace(MenuLaps!=0));
    RaceAudio.Init(this,Venue.Track,SimAssetsDir(),SoundStyles,Run.Seed,Run.bFormulaRace,Run.bRoadRace);
    Facts.PitComparison.Reset();
    Facts.PitCompareView={};
    Facts.LastPitCompareKey=Desk.LastPitSpokenKey=-1;
    FSimAppOptions::Get().PitCompareReport.Read(Reports.PitCompareReport);
}

bool ARaceSpectatorGameMode::StartWorker(FSimRaceInputs&& Inputs)
{
	// A whole race must fit: about 70-85 s a lap here, so 120 s a lap plus 5 minutes for the field
	// to finish. Chunks are allocated as they fill, so a large capacity costs nothing until used.
	const double RaceSeconds = FMath::Max(MaxRaceSeconds, 120.0 * (Run.TotalLaps + GridLineCrossings) + 300.0);
	const double RecordSeconds = Run.RunSeconds > 0.0 ? Run.RunSeconds + Run.PrerollSeconds + 5.0 : RaceSeconds;
	Playback.Recording = MakeUnique<FSimRecording>(static_cast<int64>(RecordSeconds * SimFrameHz) + 1);
	Playback.Worker = MakeUnique<FSimWorker>(MoveTemp(Inputs), *Playback.Recording);
	if (!Playback.Worker->Start())
	{
		Fail(TEXT("cannot start the sim worker thread"), 3);
		return false;
	}
	return true;
}

void ARaceSpectatorGameMode::SaveLastRaceSetup(const FRacePlan& Plan) const
{
    // Shipping discards the ordinary UE log. Keep only the latest normal race's
    // local replay key so a problem report can reconstruct the same random grid.
    // Test and scripted playback launches never replace the user's last run.
    if (!Run.bScripted && !Run.StartMenuTestLaps)
    {
        const FString SaveDir = FPaths::ProjectSavedDir();
        IFileManager& Files = IFileManager::Get();
        Files.MakeDirectory(*SaveDir, true);
        const FString Record = FPaths::Combine(SaveDir, TEXT("LastRaceSetup.txt"));
        const FString Draft = FString::Printf(TEXT("%s.%u.tmp"), *Record, FPlatformProcess::GetCurrentProcessId());
        FString Reproduction = FString::Printf(
            TEXT("seed=%llu\nlaps=%u\npreset=%u\nmixed=%u\nfollow_gap=%u\narm=%u\nvenue_walls=%u\n"),
            Run.Seed, Plan.Laps, Plan.Preset, Plan.Mixed, Plan.FollowGap, Run.bRoadRace ? SIM_ARM_NONE : RaceArm,
            Run.bCmdVenueWalls ? 1u : 0u);
        if (Run.bFormulaRace) Reproduction += TEXT("formula=AX-26\n");
        if (Run.bRoadRace) Reproduction += TEXT("road=ROAD-SPORT\n");
        if (FFileHelper::SaveStringToFile(Reproduction, *Draft, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM))
        {
            if (!Files.Move(*Record, *Draft, true, true)) Files.Delete(*Draft, false, false, true);
        }
    }
}

void ARaceSpectatorGameMode::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
	Menu.TickGarageLoading();
	if (Menu.TickGarageReload() || Menu.TickReturnToStart()) return;
	Display.RefreshDisplayRenderScale();
	if (Menu.bWaitingForRaceChoice)
	{
		uint32 Laps = 0;
		const ERaceMenuStep Step = Menu.TickStartMenu(Laps);
		if (Step == ERaceMenuStep::StartRace) StartRace(Laps);
		else if (Step == ERaceMenuStep::Open) Qa.TickMenuTests();
		return;
	}
	if (Menu.BroadcastIntroPendingLaps)
	{
		const uint32 Laps = Menu.TakeIntroLaps();
		if (!Laps) return;
		StartRace(Laps);
		if (Screen.BroadcastIntro && Playback.Worker) Menu.TraceBroadcastIntro(TEXT("worker"));
	}
	if (Playback.Phase == ERacePhase::Done || !Playback.Worker) return;
	if (Playback.Worker->HasFailed())
	{
		Fail(FString::Printf(TEXT("worker: %s"), *Playback.Worker->GetError()), 3);
		return;
	}
	View.TakeViewTarget();
	if (!Screen.Hud && !Run.bNoHud && !Screen.BroadcastIntro)
	{
		Controls.CreateHud();
		Controls.BindKeys();
	}
	if (Screen.Hud) HudDesk.TickControlsAutoHide();
	Cabin.CheckCockpitMouse();
	if (Qa.TickMenuTestReport()) return;
	if (Playback.Phase == ERacePhase::Preroll)
	{
		TickPreroll();
		return;
	}

	FRaceFrameTimer Timer(Reports.AddFrameStats());
	FRaceFrameRow* const Perf = Timer.Row;
	AdvanceClock(DeltaSeconds);
	Playback.RefreshPasses();
	Facts.ScanFlags();
	Facts.ScanLaps();
	if (Run.bUseDirector) IncidentLog.ScanIncidents();
	if (Perf) Playback.NoteScan(Timer);
	Facts.UpdatePitCompare();
	const bool bWasReplay = Replay.InstantReplay.OnAir().IsSet();
	TickReplay(DeltaSeconds, bWasReplay);
	const auto& Insert = Replay.InstantReplay.OnAir();
	const bool bReplay = Insert.IsSet();
	const double PictureSeconds = bReplay ? Insert->Video : Playback.PlaySeconds;
	// What moves by itself (venue, rain, haze) runs through the time before the race on the show's clock.
	const double MotionSeconds = Playback.GridShow < 0.0 ? Playback.GridShow : PictureSeconds;
	Desk.IsolatePhotoCar();
	Field.ApplyPlayback(PictureSeconds);
	if (Perf) Timer.Mark(Perf->Parts);
	const FRaceShotMark Before = Desk.ShotMark();
	MoveCamera(DeltaSeconds, bReplay, bWasReplay);
	Pip.UpdatePipPicture(Desk.OnboardWindowCar());
	Desk.ReportLiveCamera(MotionSeconds, DeltaSeconds, bReplay);
	if (Perf) Desk.NoteShot(Timer, Before);
	// Every picture effect samples the same frame and camera, including while
	// a broadcast insert runs behind the live HUD clock.
	const FPictureMoment Picture = DescribePicture(PictureSeconds, MotionSeconds);
	if (Picture.View && Picture.Frame >= 0) Field.UpdateEffects(Picture);
	HudDesk.UpdateVenueScreens(PictureSeconds);
	if (Perf) Timer.Mark(Perf->Effects);
	if (Picture.View && Playback.Recording) UpdateSound(Picture, DeltaSeconds);
	if (Perf) Timer.Mark(Perf->Audio);
	if (Facts.PitCompareView.Stage!=FPitComparison::EStage::Off)
	{
		Facts.ReportPitCompare();
		Desk.SpeakPitCompare(bReplay);
	}
	HudDesk.UpdateHud();
	if (Perf) Timer.Mark(Perf->HUD);

	if (Run.bScripted) Qa.RunScript(DeltaSeconds);
	else if (Run.RunSeconds > 0.0 && Playback.PlaySeconds >= Run.RunSeconds - 1e-9) Summary.FinishRun();
}

/** Waits until enough of the race is computed, with the opening card up, then starts playback. */
void ARaceSpectatorGameMode::TickPreroll()
{
	const int64 Published = Playback.Recording->NumPublished();
	const int64 Needed = static_cast<int64>(Run.PrerollSeconds * SimFrameHz) + 1;
	const int64 Target = FMath::Min(Needed, Playback.Recording->MaxFrames());
	if (Screen.BroadcastIntro) Menu.ShowPreroll(Published, Target);
	if (Published >= Target || (Playback.Worker->IsFinished() && Published > 0)) BeginPlayback(Published, Target);
}

/** From the opening card (or the first recorded frame) to the first picture. The order matters. */
void ARaceSpectatorGameMode::BeginPlayback(int64 Published, int64 Target)
{
	Playback.StartPlayback();
	Reports.StartFrameClock();
	FIntPoint Size(0, 0);
	if (GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport)
	{
		Size = GEngine->GameViewport->Viewport->GetSizeXY();
	}
	static const IConsoleVariable* ScreenPct = IConsoleManager::Get().FindConsoleVariable(TEXT("r.ScreenPercentage"));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP playback start recorded_frames=%lld viewport=%dx%d screen_pct=%.1f"),
		Published, Size.X, Size.Y, ScreenPct ? ScreenPct->GetFloat() : -1.f);
	if (Run.bGarage) Garage.GarageBegin();
	if (Run.bGarage && Run.bTestDrive && Desk.Director) Desk.Director->SetManual(Run.DriveSlot, ECamKind::Chase, 0.);
    if (Run.bGarage && !Run.bTestDrive) Playback.ShowAt(Garage.GarageRestSeconds(Published));
	Desk.IsolatePhotoCar();
	Field.ApplyPlayback(0.0);
    // The subject transform is first populated by the recorded grid pose.
    if (Run.GaragePhotoCamera.bEnabled) Garage.GarageSetStudio(true);
	if (Grid.WantsGridShow()) { Grid.BeginGridShow(); Grid.UpdateGridCamera(); }
	if (Screen.BroadcastIntro)
	{
		// Cut from the graphic to the actual stationary grid at frame zero,
		// never to an uninitialized view or to an already-running race.
		if (Run.bUseDirector && Desk.Director && AppCam && Playback.GridShow >= 0.0) Desk.UpdateDirector(0.f);
		if (!Screen.Hud && !Run.bNoHud) { Controls.CreateHud(); Controls.BindKeys(); }
		Menu.TraceBroadcastIntro(TEXT("live"), Published, Target);
		Menu.RemoveBroadcastIntro();
	}
	if (Run.StartMenuTestLaps) Qa.BeginMenuTestReport();
}

/** The shown time follows the frame delta. */
void ARaceSpectatorGameMode::AdvanceClock(float DeltaSeconds)
{
	Playback.ClearWaiting();
	if (!Playback.bPaused) Playback.AdvancePicture((Playback.GridShow < 0.0 ? Grid.AdvanceGridShow(DeltaSeconds) : double(DeltaSeconds)) * Playback.Speed);
	Playback.HoldAtLiveEdge(Run.bTestDrive);
	if (Run.bTestDrive) Drive.TickDrive(DeltaSeconds);
}

/** Moves the replay on or off air; a change is a camera cut and a cut in the sound. */
void ARaceSpectatorGameMode::TickReplay(float DeltaSeconds, bool bWasReplay)
{
	View.NoteCameraCut(false);
	if (Replay.bInstantReplayEnabled) Replay.UpdateInstantReplay(DeltaSeconds);
	const bool bReplay = Replay.InstantReplay.OnAir().IsSet();
	if (bReplay == bWasReplay) return;
	View.NoteCameraCut(true);
	RaceAudio.ReplayCut(Playback.PlaySeconds);
	if (!bReplay) Desk.ForgetShot();
}

/** Exactly one camera moves per frame. */
void ARaceSpectatorGameMode::MoveCamera(float DeltaSeconds, bool bReplay, bool bWasReplay)
{
	if (FreeCam.bFreeCam)
	{
		Desk.RestDirector();
		Pip.BattlePip.Hide();
		FreeCam.UpdateFreeCamera(DeltaSeconds);
	}
	else if (Playback.GridShow < 0.0)
	{
		if (Run.VenueOverview.IsEmpty()) { Grid.UpdateGridCamera(); }
	}
	else if (Run.bUseDirector)
	{
		Desk.UpdateDirector(DeltaSeconds, bReplay);
		if (bReplay) Replay.AimInstantReplay(DeltaSeconds, !bWasReplay);
	}
	else
	{
		View.UpdateCamera(DeltaSeconds);
	}
}

/** The shown moment and what the shot is like, for the effects and the sound. */
FPictureMoment ARaceSpectatorGameMode::DescribePicture(double PictureSeconds, double MotionSeconds) const
{
	FPictureMoment P;
	P.Seconds = PictureSeconds;
	P.Motion = MotionSeconds;
	P.Frame = BroadcastPictureFrame(PictureSeconds, SimFrameHz, Playback.Recording->NumPublished());
	P.View = Run.bUseDirector && AppCam ? AppCam.Get() : Camera.Get();
	P.Focal = View.CamFocal;
	P.Rig = Desk.AppliedShot.Cam;
	P.FinishFrame = Facts.LeaderFinishFrame;
	P.bCloseUp = Cabin.bCockpit || View.bInspect || FreeCam.bFreeCam
		|| (Run.VenueOverview.IsEmpty() && Desk.bHasAppliedShot && (Desk.AppliedShot.Kind == ECamKind::Onboard || Desk.AppliedShot.Kind == ECamKind::Chase));
	P.bTrackside = !Cabin.bCockpit && !View.bInspect && !FreeCam.bFreeCam && Playback.GridShow >= 0.0 && Run.VenueOverview.IsEmpty()
		&& Run.bUseDirector && Desk.bHasAppliedShot && Desk.AppliedShot.Kind == ECamKind::Trackside;
	P.Cabin = Cabin.bCockpit && !View.bInspect && Run.VenueOverview.IsEmpty() ? Cabin.LastCabinCameraCar : INDEX_NONE;
	return P;
}

void ARaceSpectatorGameMode::UpdateSound(const FPictureMoment& P, float DeltaSeconds)
{
	const auto& Insert = Replay.InstantReplay.OnAir();
	const bool bReplay = Insert.IsSet();
    const int32 CabinCar=Cabin.bCockpit && !View.bInspect && Desk.Director && Run.VenueOverview.IsEmpty() ? Desk.Director->Shot().Car : INDEX_NONE;
	// Replay pictures and engine position share one clock; the live HUD uses PlaySeconds.
    const bool bOnAir=!bReplay && Desk.IsLiveBroadcastView();
    const bool bShown=bOnAir && Desk.bHasAppliedShot;
    RaceAudio.SetBroadcastContext(bShown ? TConstArrayView<FRaceAudioOnAir>(Desk.OnAirRing,Desk.OnAirRingSize) : TConstArrayView<FRaceAudioOnAir>(),
        bShown ? Desk.NewestOnAir : -1,IncidentLog.IncidentNotes);
    SeriesDesk.UpdateSeries();
    RaceAudio.SetReplay(bReplay ? &*Insert : nullptr,Playback.PlaySeconds,Replay.bFinishReviewClip,Replay.InstantReplayBroke);
    RaceAudio.Update(*Playback.Recording,P.Seconds,DeltaSeconds,Playback.Speed,!Playback.bPaused && !Playback.bWaiting,
        P.View->GetActorTransform(),CabinCar,bReplay ? -1 : Facts.LeaderFinishFrame,
        bOnAir, Run.TotalLaps, Playback.PassCache, Menu.bGridPreviewShown && P.Seconds<.75 && Playback.GridShow>=0.0);
    if(Playback.GridShow<0.0)
    {
        double Since=0., Left=0.;
        const int32 Shown=Grid.GridShownCar(Since,Left);
        RaceAudio.UpdateGridShow(Playback.GridShow,Grid.GridShowLength(),Playback.Recording->Get(0),Run.TotalLaps,Shown,Since,Left);
    }
    // Screen match measurement: while a clip about a car plays, is that car in the picture?
    FRaceAudio::FSpeakingSubject Said;
    if(bOnAir && Desk.bHasAppliedShot && Playback.GridShow>=0.0 && RaceAudio.HasVoiceReport() && RaceAudio.SpeakingSubject(Said))
    {
        const auto Seen=[this](int32 Car)
        {
            return Car!=INDEX_NONE && (View.IsOnScreen(Car) || (Desk.AppliedShot.Kind==ECamKind::Onboard && Desk.AppliedShot.Car==Car));
        };
        RaceAudio.TraceVisibility(P.Frame,DeltaSeconds,Said,Seen(Said.Car),Seen(Said.Car2),
            Desk.AppliedShot.Car,Desk.AppliedShot.Car2,int32(Desk.AppliedShot.Kind));
    }
}

void ARaceSpectatorGameMode::Fail(const FString& What, int32 ExitCode)
{
	if (Screen.BroadcastIntro) Menu.TraceBroadcastIntro(TEXT("failed"));
	Menu.RemoveBroadcastIntro();
	Playback.EndPlayback();
	UE_LOG(LogRaceSpectator, Error, TEXT("SIMAPP error %s"), *What);
	if (!FApp::IsUnattended())
	{
		// A double-clicked package has no console: say why it is closing and where the log is.
		FMessageDialog::Open(EAppMsgType::Ok, FText::FromString(FString::Printf(
			TEXT("Race Spectator cannot start:\n%s\n\nLog: %s"), *What,
			*FPaths::ConvertRelativePathToFull(FPaths::ProjectLogDir()))));
	}
	Playback.ShutdownWorker();
	FPlatformMisc::RequestExitWithStatus(false, static_cast<uint8>(ExitCode));
}

void ARaceSpectatorGameMode::EndPlay(const EEndPlayReason::Type EndPlayReason)
{
	// Saved results first, then what draws or plays, the widgets, and last the worker with its recording.
	SeriesDesk.LeaveSeries();
	Garage.EndStudio();
	Field.GT3RearView.Stop(GetWorld());
	Pip.BattlePip.Stop();
	Menu.CloseStartMenuPrompt(false);
	if (Screen.SettingsPanel) Menu.CloseSettings(false);
	RaceAudio.Stop();
	Field.PitCrew.Stop();
	Garage.RemoveGarageOverlay();
	Menu.HideLoading(); // the next world draws its own card from its first tick
	Field.ReleaseWheels();
	Menu.RemoveStartMenu();
	Menu.RemoveBroadcastIntro();
	HudDesk.RemoveHud();
	Playback.ReleaseRecording();
	Super::EndPlay(EndPlayReason);
}

bool ARaceSpectatorGameMode::SetupTrackAndRigs()
{
	if (!Venue.BuildCircuit()) return false;
	if (Run.bCmdVenueWalls && !FSimAppOptions::Get().bNoVenueScenery)
	{
		FString PitJson;
		if (!Venue.BuildVenue(PitJson) || !Field.PreparePitCrew(PitJson) || !Venue.BuildRoadDetail()) return false;
	}
	if (!View.LoadRigs()) return false;
	Desk.GiveRigsTo(*Desk.Director);
	if (!View.SpawnAppCamera()) return false;
	Facts.FindSectorBounds();
	HudDesk.DrawTrackMap();
	Pip.SpawnPip();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP rigs=%d lap_m=%.1f sectors=%d map=%d pip=%d"), View.RigS.Num(), Venue.Track.Length,
		Facts.LapSectorCount, HudDesk.bMapReady ? 1 : 0, Pip.PipCamActor.IsValid() ? 1 : 0);
	return true;
}

