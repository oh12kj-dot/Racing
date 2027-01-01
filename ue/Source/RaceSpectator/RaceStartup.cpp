#include "RaceStartup.h"
#include "OfficialDriverRuntime.h"
#include "RaceSpectatorGameMode.h"
#include "BrakeLockSmoke.h"
#include "GenericPlatform/GenericWindow.h"
#include "GameFramework/GameModeBase.h"
#include "RaceHud.h"
#include "RaceDirector.h"
#include "RaceDirectorV1.h"
#include "RaceCameraStabilizer.h"
#include "BroadcastReplay.h"
#include "TrackMesh.h"
#include "VenueScene.h"
#include "VenueMotion.h"
#include "VenueFacilities.h"
#include "VenueScreens.h"
#include "CineCameraSettings.h"
#include "GT3Effects.h"
#include "RaceWetVisuals.h"
#include "RaceDust.h"
#include "CourseSmoke.h"
#include "CourseHeatShimmer.h"
#include "CourseLensDrops.h"
#include "RaceYellowFlags.h"
#include "RaceImpactFx.h"
#include "RaceBattlePip.h"
#include "GT3Cockpit.h"
#include "FormulaGrid.h"
#include "RoadCarGrid.h"
#include "GaragePhotoCamera.h"
#include "GT3RearView.h"
#include "PitCrewPlayback.h"
#include "RaceAudio.h"
#include "PitComparison.h"
#include "SeriesStore.h"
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
#include "RaceGarageStudio.h"
#include "RaceQaViews.h"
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
#include "RaceDisplayModes.h"
#include "RaceFiles.h"
#include "RaceStatus.h"
#include "RaceText.h"
#include "RaceWheels.h"
#include "RaceLineup.h"
#include "SimLibrary.h"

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

/** What the viewer chose last time: display, sound, cockpit motion, battle window, control bar. */
void FRaceStartup::ReadSavedSettings()
{
	Host.Display.ReadDisplayPreset();
    Host.RaceAudio.LoadSettings();
    if(GConfig) GConfig->GetFloat(TEXT("RaceSpectator.Cockpit"),TEXT("MotionStrength"),Host.Cabin.CabinMotionStrength,GGameUserSettingsIni);
    {
        bool bPip=true;
        if(GConfig) GConfig->GetBool(TEXT("RaceSpectator.Immersion"),TEXT("BattlePip"),bPip,GGameUserSettingsIni);
        Host.Pip.BattlePip.SetEnabled(bPip);
        bool bBarAuto=true;
        if(GConfig) GConfig->GetBool(TEXT("RaceSpectator.Immersion"),TEXT("ControlsAutoHide"),bBarAuto,GGameUserSettingsIni);
        Host.HudDesk.bControlsAutoHide=bBarAuto;
    }
    Host.Cabin.CabinMotionStrength=FMath::IsFinite(Host.Cabin.CabinMotionStrength)?FMath::Clamp(Host.Cabin.CabinMotionStrength,0.f,1.f):StandardCabinMotion;
    { double Parsed=Host.View.ExposureBias; if(FSimAppOptions::Get().ExposureBias.Read(Parsed)&&FMath::IsFinite(Parsed)) Host.View.ExposureBias=FMath::Clamp(float(Parsed),-8.f,8.f); }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP exposure_bias=%.2f"),Host.View.ExposureBias);
    {
        const auto* HdrSettings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
        const float PaperWhite=HdrSettings ? HdrSettings->GetHDRPaperWhiteNits() : RaceHdrOutput::DefaultPaperWhiteNits;
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP hdr available=%d enabled=%d nits=%d paper_white=%.0f"),
            Host.Display.IsHdrAvailable()?1:0,Host.Display.IsHdrEnabled()?1:0,Host.Display.HdrPeakNits(),PaperWhite);
    }
}

void FRaceStartup::ReadCommandLine()
{
    Host.Run.bRoadPhotoIsolate=FSimAppOptions::Get().bRoadPhotoIsolate;
	// The circuit's walls, run-off and scenery are the product, so they are on unless
	// -SimAppNoVenueWalls asks for the bare track. -SimAppVenueWalls is still accepted
	// (desktop shortcuts and older scripts pass it) but no longer does anything.
	Host.Run.bCmdVenueWalls = !FSimAppOptions::Get().bNoVenueWalls;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP venue_walls=%d"), Host.Run.bCmdVenueWalls ? 1 : 0);
	bCmdRaceReport = FSimAppOptions::Get().bRaceReport;
	bCmdSeconds = FSimAppOptions::Get().Seconds.Read(CmdSecondsValue);
	FSimAppOptions::Get().RaceReport.Read(Host.Reports.CmdRaceReportPath);
	FSimAppOptions::Get().GT3Report.Read(Host.Reports.CmdGT3ReportPath);
	Host.Qa.bCmdGarageMenuTest = FSimAppOptions::Get().bGarageMenuTest;
	Host.Drive.bCmdDriveInput = FSimAppOptions::Get().DriveInput.Read(Host.Drive.CmdDriveInput);
	Host.Drive.bCmdDriveLog = FSimAppOptions::Get().bDriveLog;
	Host.Run.bCmdRenderOffscreen = FSimAppOptions::Get().bRenderOffscreen;
}

void FRaceStartup::ReadGarageTravel()
{
	// Back from a test drive, or into one: the garage and the drive are entered by level reload.
	const FString GarageOpt = UGameplayStatics::ParseOption(Host.OptionsString, TEXT("SpectatorGarage"));
	if (!GarageOpt.IsEmpty())
	{
		Host.Run.bGarage = true;
		Host.Run.bRoadRace = GarageOpt.Equals(TEXT("road"), ESearchCase::IgnoreCase);
		Host.Run.bFormulaRace = GarageOpt.Equals(TEXT("formula"), ESearchCase::IgnoreCase);
		Host.Run.GarageStartIndex = FCString::Atoi(*UGameplayStatics::ParseOption(Host.OptionsString, TEXT("GarageCar")));
		Host.Run.bTestDrive = UGameplayStatics::HasOption(Host.OptionsString, TEXT("TestDrive"));
		Host.Menu.PendingMenuLaps = 5;
	}
}

/** A plain start (double click or the desktop shortcut) shows the start menu. Explicit playback and
 *  headless tools must still start the race directly without needing interactive input. */
bool FRaceStartup::WantsStartMenu() const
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
	return UGameplayStatics::HasOption(Host.OptionsString,TEXT("SpectatorMenuReturned")) ||
        !Host.Run.SettingsTest.IsEmpty() || Host.Run.StartMenuTestLaps > 0 || !Host.Qa.RaceSetupReport.IsEmpty() || !Host.Qa.GarageCatalogReport.IsEmpty() ||
		(Host.Run.bCmdVenueWalls && !bAutomation && !IsRunningDedicatedServer() && !FSimAppOptions::Get().Garage.IsSet());
}

bool FRaceStartup::OpenSetup()
{
	const FSimAppOptions& Options = FSimAppOptions::Get();
	const bool bMenu = WantsStartMenu();
	const bool bTest = Host.Run.StartMenuTestLaps > 0 || !Host.Run.SettingsTest.IsEmpty() || Host.Qa.bCmdGarageMenuTest || !Host.Qa.RaceSetupReport.IsEmpty();
	// Back in the menu after a race from a file: the viewer's own setup from here on.
	const bool bFile = Options.RaceSetup.IsSet() && !UGameplayStatics::HasOption(Host.OptionsString, TEXT("SpectatorMenuReturned"));
	const ERaceLaunch Launch = RaceLaunchOf(Host.Run.bGarage || Options.Garage.IsSet(), bTest && bMenu, bFile, bMenu);
	RaceLineup::Models.Reset();
	RaceLineup::Classes.Reset();
	if (Launch != ERaceLaunch::Garage && Launch != ERaceLaunch::Direct)
	{
		FString Error;
		if (!LoadSimulation()) return false;
		if (!Host.Setup.Open(Launch, bFile, !Host.Qa.RaceSetupReport.IsEmpty() ? Host.Qa.RaceSetupReport + TEXT(".json") : !Host.Qa.GarageCatalogReport.IsEmpty() ? Host.Qa.GarageCatalogReport + TEXT(".json") : FString(), Error))
		{
			Host.Fail(Error, 3);
			return false;
		}
		Host.Setup.Use(Launch == ERaceLaunch::SetupFile);
	}
	Host.Menu.SetWaitingForChoice(bMenu && Launch != ERaceLaunch::SetupFile);
	return true;
}

void FRaceStartup::StartRace(uint32 MenuLaps)
{
	FRacePlan Plan;
	if (!DecideRace(MenuLaps, Plan) || !ReadScript() || !ReadReportOptions() || !LoadSimulation()) return;
	FSimRaceInputs Inputs;
	if (!FillRaceInputs(Plan, Inputs) || !ReadRaceFiles(Inputs)) return;
	if (!PrepareCars(Inputs.SpecJson, Plan.Mixed)) return;
	Host.Facts.ResetFacts();
	ResetViews();
	if (Host.Qa.RunSelfTests()) return;
	// The race is computed on its own thread and needs nothing of the venue: it starts first, so that the seconds of
	// lead it must have before the picture starts pass while the venue is built. A drive waits: its clock is the player's.
	if (!DrawNames(Inputs)) return;
	if (Host.Qualifying.Begin(Inputs)) { HeldPlan = Plan; return; }
	FinishStart(Plan, MoveTemp(Inputs));
}

bool FRaceStartup::TickQualifying()
{
	const FRaceQualifying::EStep Step = Host.Qualifying.TickRun();
	if (Step == FRaceQualifying::EStep::Ready) { FinishStart(HeldPlan, Host.Qualifying.TakeInputs()); }
	return Step == FRaceQualifying::EStep::Busy;
}

void FRaceStartup::FinishStart(const FRacePlan& Plan, FSimRaceInputs&& Inputs)
{
	const bool bDrive = Inputs.bPlayerDrive;
	RaceRoster::Assignment().bQualified = Host.Qualifying.Ran();
	if (!bDrive && !StartWorker(MoveTemp(Inputs))) return;
	Host.IncidentLog.ResetIncidents();
	Host.Replay.ResetReplayNotes();
	Host.Desk.ResetAirTime();
	if (Host.Run.bUseDirector && !SetupTrackAndRigs())
	{
		return; // Fail() already called
	}
	if (Host.Run.bUseDirector) { Host.Field.HeatShimmer.Bind(GetWorld(), Host.Venue.Track, Host.Run.bRaceRain); }

	StartRaceAudio();
	if (bDrive && !StartWorker(MoveTemp(Inputs))) return;
	SaveLastRaceSetup(Plan);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP start preset=%u mixed=%u follow_gap=%u laps=%u seed=%llu arm=%u run_s=%.1f preroll_s=%.1f max_frames=%lld frame_bytes=%d cg_height_m=%.3f car_actor_groups=%d camera=%s"),
		Plan.Preset, Plan.Mixed, Plan.FollowGap, Plan.Laps, Host.Run.Seed, Host.Run.bRoadRace ? SIM_ARM_NONE : RaceArm, Host.Run.RunSeconds, Host.Run.PrerollSeconds, Host.Playback.Recording->MaxFrames(), static_cast<int32>(sizeof(FSimFrame)),
		Host.Run.CgHeightM, Host.Field.NumCarGroups, Host.Camera ? *Host.Camera->GetName() : TEXT("none"));
}

/** What the menu or the command line asked for. False: Fail() has been called (as in the steps below). */
bool FRaceStartup::DecideRace(uint32 MenuLaps, FRacePlan& Plan)
{
	if (bCmdSeconds) { Host.Run.RunSeconds = CmdSecondsValue; }
	FSimAppOptions::Get().Preroll.Read(Host.Run.PrerollSeconds);
	if (Host.Setup.InUse()) { Host.Run.Seed = Host.Setup.Chosen.Seed; }
	else { FSimAppOptions::Get().Seed.Read(Host.Run.Seed); }
	if (Host.Run.Seed == 0)
	{
		// Not given: a different race at every launch (wall clock mixed with the cycle counter;
		// the seed only picks the race, the sim itself stays deterministic for a given seed).
		Host.Run.Seed = static_cast<uint64>(FDateTime::UtcNow().GetTicks()) ^ (FPlatformTime::Cycles64() * 0x9E3779B97F4A7C15ull);
		Host.Run.Seed = (Host.Run.Seed & 0x7FFFFFFFFFFFFFFFull) | 1ull;
	}
	if (Host.Setup.InUse()) { DecideFromSetup(Plan); }
	else { DecideFromOptions(MenuLaps, Plan); }
    Host.RaceAudio.SetWetness(Host.Run.bRaceRain ? 1.f : 0.f);
    if (Host.Run.bRaceRain && !Plan.bWetOrDamage)
    {
        Host.Fail(TEXT("Light rain requires a GT3, F1 or Road Sport race"), 3);
        return false;
    }
    RaceRain::SetTrailFix(Host.Run.bRaceRain);
    if (Host.Run.bRaceRain) Host.Field.RainStreaks = RaceRain::Configure(&Host);
	Host.Run.PrerollSeconds = FMath::Max(0.0, Host.Run.PrerollSeconds);
    // The display car needs recorded frames in which its springs carry it.
    if (Host.Run.bGarage && !Host.Run.bTestDrive) Host.Run.PrerollSeconds = FMath::Max(Host.Run.PrerollSeconds, 1.5);
	Host.Run.bNoHud = FSimAppOptions::Get().bNoHud;
	return true;
}

/** The race of the start menu and the setup screen, or of a setup file. */
void FRaceStartup::DecideFromSetup(FRacePlan& Plan)
{
	FRaceSetup& Setup = Host.Setup.Chosen;
	RaceFiles::SelectedTrack() = Setup.Track;
	// A map without the full grid has cars of three models only.
	if (Setup.Class == FRaceSetup::GT3 && Setup.LineUp == FRaceSetup::Auto && !GetWorld()->GetMapName().EndsWith(TEXT("L_Expanded"))) { Setup.LineUp = FRaceSetup::AutoThree; }
	Host.Run.bRoadRace = Setup.FirstClass() == ERaceClass::Road;
	Host.Run.bFormulaRace = Setup.FirstClass() == ERaceClass::Formula;
	Host.Run.bRaceRain = Setup.Weather != 0;
	Host.Run.bRaceContactDamage = Setup.Damage != 0;
	Plan = {DefaultPreset, Host.Run.bRoadRace ? uint32(SIM_APP_FIELD_ROAD) : Host.Run.bFormulaRace ? 0u : Setup.LineUp == FRaceSetup::AutoThree ? 2u : 3u, 1u, Setup.Laps, true};
	if (Setup.Class == FRaceSetup::GT3) { FSimAppOptions::Get().FollowGap.Read(Plan.FollowGap); }
	RaceClearSky::Light(GetWorld(), FRaceSetup::Times()[Setup.Time].Sun, false);
}

/** The race of scripts and tools, the garage and the test drive, from the command line. It stays as it was before there
 *  were setups: a new choice belongs into FRaceSetup. */
void FRaceStartup::DecideFromOptions(uint32 MenuLaps, FRacePlan& Plan)
{
	RaceFiles::SelectedTrack() = 0; // scripts, the garage and the test drive stay on the default circuit
	const bool bExpandedGrid = GetWorld()->GetMapName().EndsWith(TEXT("L_Expanded"));
	Plan = {DefaultPreset, bExpandedGrid ? 3u : 2u, 1u, DefaultLaps};
	FSimAppOptions::Get().Preset.Read(Plan.Preset);
	if(!FSimAppOptions::Get().Mixed.Read(Plan.Mixed) && Plan.Preset!=SIM_PRESET_APP) Plan.Mixed=1;
	FSimAppOptions::Get().FollowGap.Read(Plan.FollowGap);
    if (!MenuLaps)
    {
        Host.Run.bRaceRain = FSimAppOptions::Get().bLightRain;
        Host.Run.bRaceContactDamage = FSimAppOptions::Get().bContactDamage;
        Host.Run.bRoadRace=FSimAppOptions::Get().bRoad;
        Host.Run.bFormulaRace=!Host.Run.bRoadRace && FSimAppOptions::Get().bFormula;
        if(const auto& GarageClass=FSimAppOptions::Get().Garage)
        {
            Host.Run.bGarage=true;
            Host.Run.bTestDrive=FSimAppOptions::Get().bTestDrive;
            Host.Run.bRoadRace=GarageClass->Equals(TEXT("road"),ESearchCase::IgnoreCase);
            Host.Run.bFormulaRace=GarageClass->Equals(TEXT("formula"),ESearchCase::IgnoreCase);
            FSimAppOptions::Get().GarageCar.Read(Host.Run.GarageStartIndex);
        }
    }
    if (Host.Run.bRoadRace || Host.Run.bFormulaRace)
    {
        Plan.Mixed=Host.Run.bRoadRace ? uint32(SIM_APP_FIELD_ROAD) : 0u;
        Plan.Preset=SIM_PRESET_APP;
        Plan.FollowGap=1;
    }
    Plan.bWetOrDamage = Plan.Preset == SIM_PRESET_APP && (Host.Run.bFormulaRace || Host.Run.bRoadRace || Plan.Mixed == 2 || Plan.Mixed == 3);
    if (MenuLaps) Plan.Laps = MenuLaps;
	else FSimAppOptions::Get().Laps.Read(Plan.Laps);
    if ((Host.Run.bRoadRace || Host.Run.bFormulaRace) && Plan.Laps != 8) Plan.Laps = 5;
}

bool FRaceStartup::ReadScript()
{
	FString ScriptText;
	if (FSimAppOptions::Get().Script.Read(ScriptText))
	{
		ScriptText.ParseIntoArray(Host.Qa.Script, TEXT(";"), true);
		Host.Run.bScripted = Host.Qa.Script.Num() > 0;
	}
    Host.Run.GaragePhotoCamera = FGaragePhotoCamera{};
    if (const auto& PhotoArgs = FSimAppOptions::Get().GaragePhoto)
    {
        const int32 Index = Host.Run.GarageStartIndex;
        const bool bKnownCar = Host.Run.bRoadRace ? RoadSportRoster::IsFamily(Index) : Host.Run.bFormulaRace && Index >= 0 && Index < SimMaxCars;
        if (!Host.Run.bGarage || !bKnownCar || Host.Run.bTestDrive || !Host.Run.bScripted
            || !Host.Run.GaragePhotoCamera.Parse(*PhotoArgs))
        {
            Host.Fail(TEXT("SimAppGaragePhoto requires a valid scripted Road Sport or Formula garage capture"), 3);
            return false;
        }
        Host.Run.bNoHud = true;
    }
	return true;
}

/** Where this run writes its measurements, and the checks that end the app at once. False: the app is ending. */
bool FRaceStartup::ReadReportOptions()
{
    FString DisplayProbeReport;
    if(Host.Run.bScripted && FSimAppOptions::Get().ResolutionReport.Read(DisplayProbeReport))
        Host.Display.DisplayProbe=FSceneViewExtensions::NewExtension<FRaceDisplayProbe>();
	FSimAppOptions::Get().TimingReport.Read(Host.Reports.TimingReportPath);
	FSimAppOptions::Get().LiveCameraReport.Read(Host.Reports.LiveCameraReportPath);
	if (FSimAppOptions::Get().bLiveCameraTest)
	{
		const bool bPass = RaceCameraStabilizer::SelfTest();
		if (!Host.Reports.LiveCameraReportPath.IsEmpty()) FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Host.Reports.LiveCameraReportPath);
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return false;
	}
	if (!Host.Reports.LiveCameraReportPath.IsEmpty()) Host.Reports.LiveCameraReportRows.Reserve(262144);
	const bool bReplayProbe = FSimAppOptions::Get().bEnableInstantReplay;
	Host.Replay.bInstantReplayEnabled = !FSimAppOptions::Get().bNoInstantReplay
		&& ((!Host.Run.bScripted && Host.Run.RunSeconds <= 0.0) || bReplayProbe);
	Host.Replay.bIncidentReplay = !FSimAppOptions::Get().bNoIncidentReplay;
	Host.Replay.bReplayHold = !FSimAppOptions::Get().bNoReplayHold;
	FSimAppOptions::Get().InstantReplayReport.Read(Host.Reports.InstantReplayReportPath);
	FSimAppOptions::Get().FinishReviewReport.Read(Host.Reports.FinishReviewReport);
	if (FSimAppOptions::Get().bInstantReplayTest)
	{
		const bool bPass = RunBroadcastReplaySelfTest();
		if (!Host.Reports.InstantReplayReportPath.IsEmpty()) FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Host.Reports.InstantReplayReportPath);
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return false;
	}
	FSimAppOptions::Get().BroadcastReport.Read(Host.Reports.BroadcastReportPath);
	FSimAppOptions::Get().SightReport.Read(Host.Reports.SightReportPath);
	Host.Reports.bCollectFrameStats = Host.Run.bScripted || Host.Run.RunSeconds > 0.0 || !Host.Reports.TimingReportPath.IsEmpty()
		|| bCmdRaceReport;
	if (!Host.Reports.TimingReportPath.IsEmpty()) { Host.Reports.PlaybackTiming.Reserve(16384); }
	if (Host.Reports.bCollectFrameStats)
	{
		Host.Reports.FrameMs.Reserve(16384); Host.Reports.GameMs.Reserve(16384); Host.Reports.RenderMs.Reserve(16384); Host.Reports.GpuMs.Reserve(16384);
	}
	return true;
}

bool FRaceStartup::LoadSimulation()
{
	Host.Playback.FfiDllHandle = SimLibrary::Load();
	if (!Host.Playback.FfiDllHandle)
	{
		Host.Fail(FString::Printf(TEXT("cannot load %s"), *SimLibrary::Path()), 3);
		return false;
	}
	const uint32 Abi = sim_ffi_abi_version();
	// ABI7 is legacy, ABI8 adds personas, ABI9 adds stewards and ABI10 adds strategy.
	if (!RacePersonaPolicy::AcceptAbi(Abi, SIM_FFI_ABI_VERSION))
	{
		Host.Fail(FString::Printf(TEXT("%s is of another version (%u, not %u)"), *SimLibrary::Path(), sim_ffi_abi_version(), SIM_FFI_ABI_VERSION), 3);
		return false;
	}
	return true;
}

bool FRaceStartup::FillRaceInputs(FRacePlan& Plan, FSimRaceInputs& Inputs)
{
    if(!FSimAppOptions::Get().bNoSurfaceWear)
    {
        Inputs.ReadSurfaces=reinterpret_cast<decltype(Inputs.ReadSurfaces)>(
            FPlatformProcess::GetDllExport(Host.Playback.FfiDllHandle,TEXT("sim_race_surfaces")));
        Inputs.ReadBrakeSlip=reinterpret_cast<decltype(Inputs.ReadBrakeSlip)>(
            FPlatformProcess::GetDllExport(Host.Playback.FfiDllHandle,TEXT("sim_race_wheel_brake_slip")));
    }
    Inputs.bWet = Host.Run.bRaceRain;
    Inputs.bStopAtFieldFinish = (Host.Run.RunSeconds <= 0.0 && !Host.Run.bScripted) ||
		FSimAppOptions::Get().bStopAtFinish;
    if (!(Host.Setup.InUse() ? FillFromSetup(Plan, Inputs) : FillFromOptions(Plan, Inputs))) return false;
    FString Figure=TEXT("legacy");
    FSimAppOptions::Get().DriverFigure.Read(Figure);
    if (OfficialDriverRuntime::Enabled()||Figure.Equals(TEXT("v2"),ESearchCase::IgnoreCase))
    {
        Inputs.ReadSteering=reinterpret_cast<decltype(Inputs.ReadSteering)>(
            FPlatformProcess::GetDllExport(Host.Playback.FfiDllHandle,TEXT("sim_race_steering")));
        if (!Inputs.ReadSteering)
            UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP driver_figure=v2 steering export missing; retaining legacy figure"));
    }
    else if (!Figure.Equals(TEXT("legacy"),ESearchCase::IgnoreCase))
        UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP unknown driver figure; retaining legacy figure"));
    Host.Run.bDriverFigureV2=Inputs.ReadSteering!=nullptr;

    const auto Mode=Inputs.PenaltyApi.Load(sim_ffi_abi_version(),[this](const char* Name)->void* {
        return FPlatformProcess::GetDllExport(Host.Playback.FfiDllHandle,UTF8_TO_TCHAR(Name));
    });
    const bool bRequested=RacePenalty::RequestedForRace(Inputs.bFromSetup ? Host.Setup.FeatureRequested(false) : FSimAppOptions::Get().bPenalties,
        Host.Run.bGarage,Inputs.bPlayerDrive);
    const auto Decision=RacePenalty::DecideLaunch(Mode,bRequested,
        Inputs.bFromSetup && !Inputs.bPlayerDrive && !Host.Run.bGarage);
    if (Decision==RacePenalty::LaunchDecision::Incompatible)
    {
        Host.Fail(TEXT("Incompatible steward exports in simulation DLL (ABI9/10 required in full)"),3);
        return false;
    }
    if (Decision==RacePenalty::LaunchDecision::Unsupported)
    {
        Host.Fail(TEXT("SimAppPenalties requires an ABI9 or ABI10 DLL and a configured spectator race (menu or -SimAppRaceSetup=; no garage/test drive)"),3);
        return false;
    }
    Inputs.bPenaltyRecording=Decision==RacePenalty::LaunchDecision::Enabled;
    Host.Run.bRacePenalties=Inputs.bPenaltyRecording;
    if (Inputs.bPenaltyRecording) Inputs.bStopAtFieldFinish=true;
    const auto StrategyMode=Inputs.StrategyApi.Load(sim_ffi_abi_version(),[this](const char* Name)->void* {
        return FPlatformProcess::GetDllExport(Host.Playback.FfiDllHandle,UTF8_TO_TCHAR(Name));
    });
    const bool bStrategyRequested=RacePenalty::RequestedForRace(Inputs.bFromSetup && Host.Setup.Chosen.Strategy!=0,Host.Run.bGarage,Inputs.bPlayerDrive);
    const bool bSetupSpectator=Inputs.bFromSetup && !Inputs.bPlayerDrive && !Host.Run.bGarage;
    const auto StrategyDecision=RaceStrategy::DecideLaunch(StrategyMode,bStrategyRequested,bSetupSpectator);
    if (StrategyDecision==RaceStrategy::LaunchDecision::Incompatible || StrategyDecision==RaceStrategy::LaunchDecision::Unsupported)
    {
        Host.Fail(TEXT("Race Strategy requires complete ABI10 strategy exports and a configured spectator race"),3);
        return false;
    }
    Inputs.bStrategy=StrategyDecision==RaceStrategy::LaunchDecision::Enabled;
    Host.Run.bRaceStrategy=Inputs.bStrategy;
    Host.Run.TotalLaps = Plan.Laps;
	return true;
}

bool FRaceStartup::FillFromSetup(const FRacePlan& Plan, FSimRaceInputs& Inputs)
{
	const FRaceSetup& Setup = Host.Setup.Chosen;
	SimRaceSetupFacts Facts;
	const uint32 Reason = RaceSetupRules::Reason(Setup);
	RaceLineup::Models.Reset();
	RaceLineup::Classes.Reset();
	for (const RaceSetupRules::FCar& Car : RaceSetupRules::Grid(Setup, Host.Run.Seed))
	{
		RaceLineup::Models.Add(Car.Model);
		if (Setup.Class == FRaceSetup::Mixed) { RaceLineup::Classes.Add(Car.Class); }
	}
	if (Reason || !RaceSetupRules::Facts(Setup, Facts) || !RaceLineup::IsChosen())
	{
		Host.Fail(TEXT("This race cannot be run: ") + RaceSetupRules::Words(Reason), 3);
		return false;
	}
	Inputs.bFromSetup = true;
	Inputs.Chosen = RaceSetupRules::Native(Setup, Host.Run.Seed, Inputs.Conditions);
	Inputs.Chosen.follow_gap_dr = Inputs.Chosen.follow_gap_geom = Plan.FollowGap;
	Inputs.Setup.total_laps = Plan.Laps;
	Inputs.RecordSeconds = Facts.recording_seconds;
	Host.Run.bPitStops = Facts.pit != FRaceSetup::NoStops;
	Host.Run.bMustStop = Facts.pit == FRaceSetup::MandatoryStop;
	return true;
}

bool FRaceStartup::FillFromOptions(FRacePlan& Plan, FSimRaceInputs& Inputs)
{
	Inputs.Setup.preset = Plan.Preset;
	Inputs.Setup.mixed = Plan.Mixed;
	Inputs.Setup.follow_gap_dr = Plan.FollowGap;
	Inputs.Setup.follow_gap_geom = Plan.FollowGap;
	Inputs.Setup.seed = Host.Run.Seed;
	Inputs.Setup.arm = Host.Run.bRoadRace ? SIM_ARM_NONE : RaceArm;
    Inputs.Setup.total_laps = Plan.Laps;
    if (Host.Run.bGarage && Host.Run.bTestDrive)
    {
        Host.Garage.BuildGarageSlots();
        Host.Run.DriveSlot = Host.Garage.GarageSlots.IsValidIndex(Host.Run.GarageStartIndex) ? Host.Garage.GarageSlots[Host.Run.GarageStartIndex] : 0;
        // Keep the garage road test drive at its existing five laps; the others may run without a finish.
        Inputs.Setup.total_laps = Host.Run.bRoadRace ? 5u : SIM_LAPS_UNLIMITED;
        Inputs.bPlayerDrive = true;
        Inputs.PlayerCar = static_cast<uint32>(Host.Run.DriveSlot);
        Host.Run.PrerollSeconds = 0.0; // the start sequence is part of the drive
    }
    if (Host.Run.bRaceRain)
    {
        Inputs.CreateWetRace = reinterpret_cast<decltype(Inputs.CreateWetRace)>(
            FPlatformProcess::GetDllExport(Host.Playback.FfiDllHandle, TEXT("sim_race_create_with_weather")));
        if (!Inputs.CreateWetRace)
        {
            Host.Fail(TEXT("This simulator build does not include wet weather"), 3);
            return false;
        }
    }
    if (Host.Run.bRaceContactDamage)
    {
        if (!Plan.bWetOrDamage)
        {
            Host.Fail(TEXT("Optional contact damage requires a GT3, F1 or Road Sport race"), 3);
            return false;
        }
        Inputs.EnableContactDamage = reinterpret_cast<decltype(Inputs.EnableContactDamage)>(
            FPlatformProcess::GetDllExport(Host.Playback.FfiDllHandle, TEXT("sim_race_enable_contact_consequence")));
    }
    if (Host.Run.bRaceContactDamage && !Inputs.EnableContactDamage)
    {
        Host.Fail(TEXT("This simulator build does not include optional contact damage"),3);
        return false;
    }
	if (Plan.Laps < 1 || Plan.Laps > MaxLaps)
	{
		UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP setup laps=%u out of range, clamped to [1, %u]"), Plan.Laps, MaxLaps);
		Plan.Laps = FMath::Clamp<uint32>(Plan.Laps, 1, MaxLaps);
		Inputs.Setup.total_laps = Plan.Laps;
	}
	Host.Run.bPitStops = Plan.Laps == 8;
	Host.Run.bMustStop = Plan.Laps >= 8;
	return true;
}

bool FRaceStartup::ReadRaceFiles(FSimRaceInputs& Inputs)
{
	const FString Assets = SimAssetsDir();
    if (Host.Run.bCmdVenueWalls &&
        !LoadUtf8(TrackFile(TEXT("venue")), Inputs.VenueJson))
    {
        Host.Fail(TEXT("Cannot read venue wall data"), 2);
        return false;
    }
	if (!LoadUtf8(TrackFile(TEXT("track")), Inputs.TrackJson)
		|| !LoadUtf8(Assets / (Host.Run.bRoadRace ? TEXT("vehicles/road_supra.spec.json") :
            Host.Run.bFormulaRace ? TEXT("vehicles/formula_x.spec.json") : TEXT("vehicles/gt_proto_a.spec.json")), Inputs.SpecJson)
		|| !LoadUtf8(TrackFile(TEXT("pit")), Inputs.PitJson))
	{
		Host.Fail(FString::Printf(TEXT("cannot read assets under %s"), *Assets), 3);
		return false;
	}
	// Another circuit is built by its own entry point, with its catalog entry and measured values.
	if (SelectedTrack() != 0)
	{
		if (!Inputs.bFromSetup || sim_ffi_abi_version() < 13
			|| !LoadUtf8(Assets / TEXT("tracks/tracks.json"), Inputs.CatalogJson)
			|| !LoadUtf8(TrackFile(TEXT("rules")), Inputs.RulesJson))
		{
			Host.Fail(FString::Printf(TEXT("%s needs a race setup and its catalog and rules"), Selected().Name), 3);
			return false;
		}
		Inputs.TrackId = TCHAR_TO_UTF8(Selected().Id);
	}
	return true;
}

/** Everything that follows the recorded cars: bodies, wheels, cabins, marks, smoke, rain. */
bool FRaceStartup::PrepareCars(const std::string& SpecJson, uint32 Mixed)
{
	if (!Host.Field.Wheels) { Host.Field.Wheels = MakeUnique<FWheelPlayback>(); }
	Host.Field.ReadCarHeights(SpecJson);
	if (!Host.Field.BindCarModels()) return false;
	Host.Field.BindCarEffects();
	if ((Mixed==2 || Mixed==3 || Host.Run.bRoadRace || RaceLineup::IsMixed()) && !Host.Field.ReadModelProfiles(Mixed)) return false;
	Host.Field.BindRenderParts();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP wheel parts=%d hub_offset_cm=%.2f"),
		Host.Field.Wheels->Parts.Num(), Host.Field.Wheels->HubOffsetCm);
	return true;
}

void FRaceStartup::ResetViews()
{
	Host.FreeCam.bFreeCam = false;
	Host.Pip.bPipEnabled = FSimAppOptions::Get().bPip;
	Host.Pip.PipLastFrame = -1;
	Host.Pip.PipLastCar = INDEX_NONE;
	Host.View.HeliPhase = 0.0;
	for (TActorIterator<ACineCameraActor> It(GetWorld()); It; ++It)
	{
		Host.Camera = *It;
		break;
	}
	Host.Run.bUseDirector = !FSimAppOptions::Get().bNoDirector;
	{
		Host.Desk.Director = MakeUnique<FRaceDirectorV1>();
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_version=v1"));
	}
}

bool FRaceStartup::DrawNames(FSimRaceInputs& Inputs)
{
    // This race's drivers are drawn from the common-name pool by the race seed (display only;
    // the sim never sees them). Set before the opening card, the audio cast (surname callouts) and the HUD draw.
    // In a series they are drawn once for all its races.
    Inputs.PersonaApi = FSimPersonaApi::Resolve(Host.Playback.FfiDllHandle);
    if (sim_ffi_abi_version()>=10 && !Inputs.PersonaApi.Ready())
    {
        Host.Fail(TEXT("Incomplete ABI10 personality exports"),3);
        return false;
    }
    const bool bRequested = RacePenalty::RequestedForRace(Inputs.bFromSetup ? Host.Setup.FeatureRequested(true) : FSimAppOptions::Get().bPersona,
        Host.Run.bGarage, Inputs.bPlayerDrive);
    Inputs.bPersona = bRequested && Inputs.PersonaApi.Ready();
    Host.Run.bRacePersona = Inputs.bPersona;
    if (bRequested && !Inputs.bPersona)
    {
        if (Inputs.bPenaltyRecording || Inputs.bStrategy)
        {
            Host.Fail(TEXT("Requested combined race mode lacks the complete personality exports"),3);
            return false;
        }
        UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP personality exports unavailable: using the original lineup and driving"));
    }
    Inputs.AbilityApi = FSimAbilityApi::Resolve(Host.Playback.FfiDllHandle);
    const bool bAbilitiesRequested = Inputs.bPersona
        && RaceSetupRules::AbilitiesRequested(Inputs.bFromSetup && Host.Setup.Chosen.Abilities != 0);
    Inputs.bAbilities = bAbilitiesRequested && Inputs.AbilityApi.Ready();
    Inputs.Chosen.abilities = Inputs.bAbilities ? 1 : 0;
    Host.Run.bRaceAbilities = Inputs.bAbilities;
    if (bAbilitiesRequested && !Inputs.bAbilities)
    {
        UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP ability exports unavailable: racing without abilities"));
    }
    const uint64 RosterSeed = Host.SeriesDesk.BeginSeriesRace(Inputs.bPersona, Inputs.bAbilities);
    RaceRoster::SetSeed(RosterSeed);
    if (!Inputs.bPersona) return true;
    // Personalities: the same seating as the race the worker is about to create, asked before it starts.
    Inputs.RosterSeed = RosterSeed;
    int32 Person[24], Type[24];
    uint32 Cars = 0;
    Inputs.Chosen.conditions = &Inputs.Conditions;
    const int32 Rc = Inputs.bFromSetup
        ? Inputs.PersonaApi.LineupFromSetup(&Inputs.Chosen, RosterSeed, Person, Type, 24, &Cars)
        : (Inputs.bAbilities ? Inputs.AbilityApi.Lineup : Inputs.PersonaApi.Lineup)(&Inputs.Setup, RosterSeed, Person, Type, 24, &Cars);
    if (Rc != SIM_OK)
    {
        Host.Fail(FString::Printf(TEXT("cannot seat the drivers (%d)"), Rc), 3);
        return false;
    }
    RaceRoster::Seat(Person, Type, static_cast<int32>(Cars));
    for (uint32 Car = 0; Car < Cars; ++Car)
    {
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP persona car=%u pool=%d type=%d"), Car + 1, Person[Car], Type[Car]);
        int32 Strong = -1, Weak = -1;
        if (Inputs.bAbilities && Inputs.AbilityApi.Of(uint32(Person[Car]), &Strong, &Weak) == SIM_OK)
        {
            RaceRoster::SetAbility(int32(Car), Strong, Weak);
            UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP ability car=%u pool=%d strong=%d weak=%d"), Car + 1, Person[Car], Strong, Weak);
        }
    }
    return true;
}

void FRaceStartup::StartRaceAudio()
{
    TArray<int32> SoundStyles;
    for(int32 C=0;C<RaceLineup::Num();++C)
    {
        const ERaceClass Class=Host.Run.ClassOf(C);
        SoundStyles.Add(Class==ERaceClass::Road ? RoadSportRoster::FamilyBySlot(C) : Class==ERaceClass::Formula ? (C/2)%5 : Host.Field.GT3Cockpit.BodyStyle(C));
    }
    Host.RaceAudio.Init(&Host,Host.Venue.Track,SimAssetsDir(),SoundStyles,Host.Run.Seed,Host.Run.bFormulaRace,Host.Run.bRoadRace,Host.Run.bRacePenalties);
    Host.RaceAudio.SetRaceFormat(Host.Run.TotalLaps,!Host.Run.bPitStops,Host.Run.bMustStop);
    Host.Facts.PitComparison.Reset();
    Host.Facts.PitCompareView={};
    Host.Facts.LastPitCompareKey=Host.Desk.LastPitSpokenKey=-1;
    FSimAppOptions::Get().PitCompareReport.Read(Host.Reports.PitCompareReport);
}

bool FRaceStartup::StartWorker(FSimRaceInputs&& Inputs)
{
	// A whole race must fit: about 70-85 s a lap here, so 120 s a lap plus 5 minutes for the field
	// to finish. Chunks are allocated as they fill, so a large capacity costs nothing until used.
	const double RaceSeconds = FMath::Max(MaxRaceSeconds, 120.0 * (Host.Run.TotalLaps + GridLineCrossings) + 300.0);
	const double RecordSeconds = Host.Run.RunSeconds > 0.0 ? Host.Run.RunSeconds + Host.Run.PrerollSeconds + 5.0
		: Inputs.RecordSeconds > 0.0 ? Inputs.RecordSeconds : RaceSeconds;
	Host.Playback.Recording = MakeUnique<FSimRecording>(static_cast<int64>(RecordSeconds * SimFrameHz) + 1);
	Host.Playback.Worker = MakeUnique<FSimWorker>(MoveTemp(Inputs), *Host.Playback.Recording);
	if (!Host.Playback.Worker->Start())
	{
		Host.Fail(TEXT("cannot start the sim worker thread"), 3);
		return false;
	}
	return true;
}

void FRaceStartup::SaveLastRaceSetup(const FRacePlan& Plan) const
{
    // Shipping discards the ordinary UE log. Keep only the latest normal race's
    // local replay key so a problem report can reconstruct the same random grid.
    // Test and scripted playback launches never replace the user's last run.
    if (!Host.Run.bScripted && !Host.Run.StartMenuTestLaps)
    {
        const FString SaveDir = FPaths::ProjectSavedDir();
        IFileManager& Files = IFileManager::Get();
        Files.MakeDirectory(*SaveDir, true);
        const FString Record = FPaths::Combine(SaveDir, TEXT("LastRaceSetup.txt"));
        const FString Draft = FString::Printf(TEXT("%s.%u.tmp"), *Record, FPlatformProcess::GetCurrentProcessId());
        FString Reproduction = FString::Printf(
            TEXT("seed=%llu\nlaps=%u\npreset=%u\nmixed=%u\nfollow_gap=%u\narm=%u\nvenue_walls=%u\n"),
            Host.Run.Seed, Plan.Laps, Plan.Preset, Plan.Mixed, Plan.FollowGap, Host.Run.bRoadRace ? SIM_ARM_NONE : RaceArm,
            Host.Run.bCmdVenueWalls ? 1u : 0u);
        if (Host.Run.bFormulaRace) Reproduction += TEXT("formula=AX-26\n");
        if (Host.Run.bRoadRace) Reproduction += TEXT("road=ROAD-SPORT\n");
        if (Host.Setup.InUse())
        {
            // The value is a whole file for -SimAppRaceSetup=.
            FRaceSetup Again = Host.Setup.Chosen;
            Again.Seed = Host.Run.Seed;
            Again.DriverPersonality = Host.Run.bRacePersona;
            Again.Abilities = Host.Run.bRaceAbilities ? 1 : 0;
            Again.Penalties = Host.Run.bRacePenalties;
            Again.Strategy = Host.Run.bRaceStrategy;
            Reproduction += TEXT("setup=") + FRaceSetupFile::OneLine(Again) + TEXT("\n");
        }
        if (FFileHelper::SaveStringToFile(Reproduction, *Draft, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM))
        {
            if (!Files.Move(*Record, *Draft, true, true)) Files.Delete(*Draft, false, false, true);
        }
    }
}

bool FRaceStartup::SetupTrackAndRigs()
{
	if (!Host.Venue.BuildCircuit()) return false;
	if (Host.Run.bCmdVenueWalls && !FSimAppOptions::Get().bNoVenueScenery)
	{
		FString PitJson;
		if (!Host.Venue.BuildVenue(PitJson) || !Host.Field.PreparePitCrew(PitJson) || !Host.Venue.BuildRoadDetail()) return false;
	}
	if (!Host.View.LoadRigs()) return false;
	Host.Desk.GiveRigsTo(*Host.Desk.Director);
	if (!Host.View.SpawnAppCamera()) return false;
	Host.Facts.FindSectorBounds();
	Host.HudDesk.DrawTrackMap();
	Host.Pip.SpawnPip();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP rigs=%d lap_m=%.1f sectors=%d map=%d pip=%d"), Host.View.RigS.Num(), Host.Venue.Track.Length,
		Host.Facts.Sectors.Num(), Host.HudDesk.bMapReady ? 1 : 0, Host.Pip.PipCamActor.IsValid() ? 1 : 0);
	return true;
}
