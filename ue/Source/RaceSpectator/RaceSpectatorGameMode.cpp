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
    constexpr TCHAR DisplayPresetSection[]=TEXT("RaceSpectator.Display");
	constexpr uint32 RaceArm = SIM_ARM_ALL; // accepted race wiring (same as G0)
	// The app's race (PLAN APP1, user decisions 2026-12-08/09): Pb2Config::app — pb2_current + following-gap fix
	// (both), real 8 m grid, two-wide start lanes (S10b), incident flags; 5 laps.
	constexpr uint32 DefaultPreset = SIM_PRESET_APP;
	constexpr uint32 DefaultLaps = 5;
	// Recording cap when running without -SimAppSeconds: 15 min of race (~0.5 GB, PLAN APP1 §1-3).
	constexpr double MaxRaceSeconds = 15.0 * 60.0;
	// -SimAppLaps= is clamped to this (the recording grows with the race length).
	constexpr uint32 MaxLaps = 50;
	// Fixed long-lens camera: frame about this many metres of track width at the target.
	constexpr double CameraFrameWidthM = 30.0;
	// Follow only cars within this range: from the 40 m rig, cars farther away put the view at a
	// grazing angle where the placeholder road renders washed out (M1 run, 2026-12-08).
	constexpr double CameraFollowRangeCm = 20000.0;
	// "Next pass" lands this long before the pass tick (PLAN APP1 §3 M3).
	constexpr double PassLeadSeconds = 4.0;
	constexpr float Speeds[] = {0.5f, 1.f, 2.f, 4.f, 8.f};
	float Percentile(TArray<float> V, double P)
	{
		if (V.Num() == 0)
		{
			return 0.f;
		}
		V.Sort();
		const int32 Idx = FMath::Clamp(static_cast<int32>(FMath::CeilToDouble(P * V.Num())) - 1, 0, V.Num() - 1);
		return V[Idx];
	}
	FString Stats(const TCHAR* Name, const TArray<float>& V)
	{
		float Max = 0.f;
		for (float X : V) { Max = FMath::Max(Max, X); }
		return FString::Printf(TEXT("%s_ms p50=%.2f p95=%.2f max=%.2f n=%d"), Name,
			Percentile(V, 0.50), Percentile(V, 0.95), Max, V.Num());
	}
	/** The studio looks at one car from close by: with the race values the edge of a shadow on the paint is a row of
	 *  steps. Finer shadow pages and a larger normal bias while it is on; the race values come back afterwards. */
	void StudioShadows(bool bOn)
	{
	    static const TPair<const TCHAR*, float> Fine[] = { {TEXT("r.Shadow.Virtual.NormalBias"), 4.f},
	        {TEXT("r.Shadow.Virtual.ResolutionLodBiasLocal"), -1.f}, {TEXT("r.Shadow.Virtual.MaxPhysicalPages"), 4096.f} };
	    static float Race[UE_ARRAY_COUNT(Fine)];
	    static bool bNow = false;
	    if (bNow == bOn) return;
	    bNow = bOn;
	    for (int32 I = 0; I < UE_ARRAY_COUNT(Fine); ++I)
	        if (IConsoleVariable* C = IConsoleManager::Get().FindConsoleVariable(Fine[I].Key))
	        {
	            if (bOn) Race[I] = C->GetFloat();
	            C->Set(bOn ? Fine[I].Value : Race[I], ECVF_SetByConsole);
	        }
	}
	// Per-car liveries now live in RaceRoster.h (shared with the helmets and the tower).
	using RaceRoster::FLivery;
	using RaceRoster::Liveries;
	constexpr TCHAR LiveryParam[] = TEXT("BaseColorFactor"); // glTF-imported material instances
	void CopyPaintScalar(UMaterialInterface& Base, UMaterialInstanceDynamic& MID, FName Name, float Default)
	{
		Base.GetScalarParameterValue(FMaterialParameterInfo(Name), Default);
		MID.SetScalarParameterValue(Name, Default);
	}
	constexpr float TracksideFrameWidthM = 16.f; // long lens: hold about this much road width on the car
	constexpr float ChaseFocal = 28.f;
	constexpr float OnboardFocal = 16.f;
	constexpr double MaxVisibleM = 600.0;
	constexpr double MinCarScreenShare = 0.02; // a 4.7 m car must span at least 2 % of the frame width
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
	if (RunSettingsSelfTests()) return;
	ReadIntroOptions();
	if (!ReadMenuTests()) return;
	ReadGarageTravel();
	SetWaitingForChoice(WantsStartMenu());
	if (!bWaitingForRaceChoice) StartRace();
}

/** What the viewer chose last time: display, sound, cockpit motion, battle window, control bar. */
void ARaceSpectatorGameMode::ReadSavedSettings()
{
	ReadDisplayPreset();
    RaceAudio.LoadSettings();
    if(GConfig) GConfig->GetFloat(TEXT("RaceSpectator.Cockpit"),TEXT("MotionStrength"),CabinMotionStrength,GGameUserSettingsIni);
    {
        bool bPip=true;
        if(GConfig) GConfig->GetBool(TEXT("RaceSpectator.Immersion"),TEXT("BattlePip"),bPip,GGameUserSettingsIni);
        BattlePip.SetEnabled(bPip);
        bool bBarAuto=true;
        if(GConfig) GConfig->GetBool(TEXT("RaceSpectator.Immersion"),TEXT("ControlsAutoHide"),bBarAuto,GGameUserSettingsIni);
        bControlsAutoHide=bBarAuto;
    }
    CabinMotionStrength=FMath::IsFinite(CabinMotionStrength)?FMath::Clamp(CabinMotionStrength,0.f,1.f):.65f;
    { double Parsed=ExposureBias; if(FSimAppOptions::Get().ExposureBias.Read(Parsed)&&FMath::IsFinite(Parsed)) ExposureBias=FMath::Clamp(float(Parsed),-8.f,8.f); }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP exposure_bias=%.2f"),ExposureBias);
    {
        const auto* HdrSettings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
        const float PaperWhite=HdrSettings ? HdrSettings->GetHDRPaperWhiteNits() : RaceHdrOutput::DefaultPaperWhiteNits;
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP hdr available=%d enabled=%d nits=%d paper_white=%.0f"),
            IsHdrAvailable()?1:0,IsHdrEnabled()?1:0,HdrPeakNits(),PaperWhite);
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
	bCmdGarageMenuTest = FSimAppOptions::Get().bGarageMenuTest;
	bCmdDriveInput = FSimAppOptions::Get().DriveInput.Read(CmdDriveInput);
	bCmdDriveLog = FSimAppOptions::Get().bDriveLog;
	Run.bCmdRenderOffscreen = FSimAppOptions::Get().bRenderOffscreen;
}

/** The checks that need no race. True: one was asked for and the app is ending. */
bool ARaceSpectatorGameMode::RunSettingsSelfTests()
{
	if (FSimAppOptions::Get().bDisplayPresetTest)
	{
		const bool bPass = RaceDisplayPresets::SelfTest();
		FString Report;
		if (FSimAppOptions::Get().ResolutionReport.Read(Report))
			FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Report);
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return true;
	}
	if (FSimAppOptions::Get().bHdrTest)
	{
		const bool bPass = RaceHdrOutput::SelfTest();
		FString Report;
		if (FSimAppOptions::Get().HdrReport.Read(Report))
			FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Report);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP hdr_test=%s"), bPass ? TEXT("pass") : TEXT("fail"));
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return true;
	}
	if (FSimAppOptions::Get().bHudAutoHideTest)
	{
		const bool bPass = RaceHudAutoHide::SelfTest();
		FString Report;
		if (FSimAppOptions::Get().HudAutoHideReport.Read(Report))
			FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Report);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP hud_autohide_test=%s"), bPass ? TEXT("pass") : TEXT("fail"));
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return true;
	}
	return false;
}

/** What the start menu and settings checks have to press. False: the request was not understood. */
bool ARaceSpectatorGameMode::ReadMenuTests()
{
    FSimAppOptions::Get().SettingsTest.Read(Run.SettingsTest);
    FSimAppOptions::Get().SettingsReport.Read(SettingsTestReport);
    FSimAppOptions::Get().SettingsCapture.Read(SettingsTestCapture);
	FString TestChoice;
	if (FSimAppOptions::Get().RaceMenuTest.Read(TestChoice))
	{
		if (TestChoice == TEXT("5-key") || TestChoice == TEXT("5-click")) Run.StartMenuTestLaps = 5;
		if (TestChoice == TEXT("8-key") || TestChoice == TEXT("8-click")) Run.StartMenuTestLaps = 8;
		if (TestChoice == TEXT("formula8-click") || TestChoice == TEXT("formula8-key"))
        {
            Run.StartMenuTestLaps = 8;
            bStartMenuTestFormula = true;
        }
        if (TestChoice == TEXT("formula-click") || TestChoice == TEXT("formula-key"))
        {
            Run.StartMenuTestLaps = 5;
            bStartMenuTestFormula = true;
        }
        if (TestChoice == TEXT("road-click") || TestChoice == TEXT("road-key") ||
            TestChoice == TEXT("road8-click") || TestChoice == TEXT("road8-key"))
        {
            Run.StartMenuTestLaps = TestChoice.StartsWith(TEXT("road8-")) ? 8 : 5;
            bStartMenuTestRoad = true;
        }
        if (!Run.StartMenuTestLaps)
        {
			Fail(TEXT("Race menu test expects 5, 8, formula, formula8, road or road8 followed by -key or -click"), 4);
			return false;
		}
		bStartMenuTestMouse = TestChoice.EndsWith(TEXT("-click"));
		bStartMenuTestRain = FSimAppOptions::Get().bRaceMenuTestRain;
		bStartMenuTestDamage = FSimAppOptions::Get().bRaceMenuTestDamage;
		FSimAppOptions::Get().RaceMenuReport.Read(StartMenuReportPath);
		FSimAppOptions::Get().RaceHudCapture.Read(StartMenuHudCapturePath);
	}
    if(FSimAppOptions::Get().MenuRoundTrip.Read(StartMenuReportPath))
    {
        bMenuRoundTripFirst=!UGameplayStatics::HasOption(OptionsString,TEXT("SpectatorMenuReturned"));
        Run.StartMenuTestLaps=bMenuRoundTripFirst?8:5;
        bStartMenuTestRain=bMenuRoundTripFirst;
        bStartMenuTestDamage=false;
        bStartMenuTestMouse=bMenuRoundTripFirst;
    }
	FSimAppOptions::Get().RaceMenuCapture.Read(StartMenuCapturePath);
	return true;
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
		PendingMenuLaps = 5;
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

void ARaceSpectatorGameMode::FocusStartMenu()
{
	APlayerController* PC = GetWorld()->GetFirstPlayerController();
	if (!PC || !Screen.StartMenu) return;
	PC->bShowMouseCursor = true;
	FInputModeGameAndUI Mode;
	Mode.SetWidgetToFocus(Screen.StartMenu);
	Mode.SetHideCursorDuringCapture(false);
	Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
	PC->SetInputMode(Mode);
	if (FSlateApplication::IsInitialized())
	{
		FSlateApplication::Get().SetKeyboardFocus(Screen.StartMenu, EFocusCause::SetDirectly);
	}
}

void ARaceSpectatorGameMode::FocusSettings()
{
    auto* PC=GetWorld() ? GetWorld()->GetFirstPlayerController() : nullptr;
    if(!Screen.SettingsPanel || !PC) return;
    PC->bShowMouseCursor=true;
    FInputModeUIOnly Mode;
    Mode.SetWidgetToFocus(Screen.SettingsPanel);
    Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
    PC->SetInputMode(Mode);
    if(FSlateApplication::IsInitialized()) FSlateApplication::Get().SetKeyboardFocus(Screen.SettingsPanel,EFocusCause::SetDirectly);
}

void ARaceSpectatorGameMode::ToggleSettings()
{
    if(Screen.SettingsPanel) { CloseSettings(); return; }
    auto* World=GetWorld();
    auto* Viewport=World ? World->GetGameViewport() : nullptr;
    auto* PC=World ? World->GetFirstPlayerController() : nullptr;
    if(!PC || !Viewport) return;
    bSettingsPriorPaused=bPaused;
    bSettingsPriorCapture=bCockpitMouseCaptured;
    bSettingsPriorCursor=PC->bShowMouseCursor;
    if(bSettingsPriorCapture) SetCockpitMouseCapture(false);
    SetPaused(true);

    FRaceSettingsActions Actions;
    Actions.Choice=[this](ERaceSetting Id)
    {
        const auto* GS=GEngine ? GEngine->GetGameUserSettings() : nullptr;
        switch(Id)
        {
        case ERaceSetting::Resolution: return RaceDisplayPresets::Find(DisplayPreset,bDisplayUpscaled);
        case ERaceSetting::Window:
        {
            const auto Mode=GS ? GS->GetFullscreenMode() : EWindowMode::Windowed;
            return Mode==EWindowMode::Windowed?0:Mode==EWindowMode::WindowedFullscreen?1:2;
        }
        case ERaceSetting::HdrPaperWhite: return HdrPaperWhiteIndex();
        default: return int32(INDEX_NONE);
        }
    };
    Actions.Choose=[this](ERaceSetting Id,int32 I)
    {
        static const EWindowMode::Type Modes[]={EWindowMode::Windowed,EWindowMode::WindowedFullscreen,EWindowMode::Fullscreen};
        if(Id==ERaceSetting::Resolution && I>=0 && I<RaceDisplayPresets::Count)
            SetDisplayResolution(RaceDisplayPresets::Table[I].Output,RaceDisplayPresets::Table[I].bUpscaled);
        if(Id==ERaceSetting::Window && I>=0 && I<UE_ARRAY_COUNT(Modes)) SetDisplayWindowMode(Modes[I]);
        if(Id==ERaceSetting::HdrPaperWhite) SetHdrPaperWhite(I);
        FocusSettings(); // a changed window takes the focus away
    };
    Actions.Enabled=[this](ERaceSetting Id)
    {
        switch(Id)
        {
        case ERaceSetting::Hdr: return IsHdrEnabled();
        case ERaceSetting::MasterSound: return !RaceAudio.IsMuted();
        case ERaceSetting::TeamRadio: return RaceAudio.IsRadioEnabled();
        case ERaceSetting::Commentary: return RaceAudio.IsCommentaryEnabled();
        case ERaceSetting::SubtitleEnglish: return RaceAudio.SubtitleEnabled(ERaceSubtitle::English);
        case ERaceSetting::SubtitleJapanese: return RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese);
        case ERaceSetting::BattlePip: return BattlePip.IsEnabled();
        case ERaceSetting::Surround: return RaceAudio.IsSurround();
        case ERaceSetting::ControlsAutoHide: return bControlsAutoHide;
        default: return false;
        }
    };
    Actions.Toggle=[this](ERaceSetting Id)
    {
        switch(Id)
        {
        case ERaceSetting::Hdr: ToggleHdr(); FocusSettings(); break;
        case ERaceSetting::MasterSound: RaceAudio.ToggleMute(); break;
        case ERaceSetting::TeamRadio: RaceAudio.ToggleRadio(); break;
        case ERaceSetting::Commentary: RaceAudio.ToggleCommentary(); break;
        case ERaceSetting::SubtitleEnglish: RaceAudio.ToggleSubtitle(ERaceSubtitle::English); break;
        case ERaceSetting::SubtitleJapanese: RaceAudio.ToggleSubtitle(ERaceSubtitle::Japanese); break;
        case ERaceSetting::BattlePip:
            BattlePip.SetEnabled(!BattlePip.IsEnabled());
            if(GConfig) GConfig->SetBool(TEXT("RaceSpectator.Immersion"),TEXT("BattlePip"),BattlePip.IsEnabled(),GGameUserSettingsIni);
            break;
        case ERaceSetting::Surround: RaceAudio.SetSurround(!RaceAudio.IsSurround()); break;
        case ERaceSetting::ControlsAutoHide: SetControlsAutoHide(!bControlsAutoHide); break;
        default: break;
        }
    };
    // The four volume rows are in the order of ERaceAudioBus.
    static const auto Bus=[](ERaceSetting Id) { return static_cast<ERaceAudioBus>(int32(Id)-int32(ERaceSetting::RadioVolume)); };
    static_assert(int32(ERaceSetting::LiveVolume)-int32(ERaceSetting::RadioVolume)==int32(ERaceAudioBus::Live));
    Actions.Level=[this](ERaceSetting Id) { return Id==ERaceSetting::CabinMotion ? CabinMotionStrength : RaceAudio.GetVolume(Bus(Id)); };
    Actions.SetLevel=[this](ERaceSetting Id,float V) { if(Id==ERaceSetting::CabinMotion) SetCabinMotion(V); else RaceAudio.SetVolume(Bus(Id),V); };
    Actions.HdrAvailable=[this]() { return IsHdrAvailable(); };
    Actions.DisplayStatus=[this]()
    {
        const auto* ViewportClient=GetWorld() ? GetWorld()->GetGameViewport() : nullptr;
        const FIntPoint ViewSize=ViewportClient && ViewportClient->Viewport ? ViewportClient->Viewport->GetSizeXY() : FIntPoint::ZeroValue;
        return FText::FromString(FString::Printf(TEXT("出力 %d × %d  /  3D 描画 %d × %d"),
            ViewSize.X,ViewSize.Y,DisplayRenderSize.X,DisplayRenderSize.Y));
    };
    Actions.Flush=[this](){RaceAudio.SaveSettings();};
    Actions.Close=[this](){CloseSettings();};
    SAssignNew(Screen.SettingsPanel,SRaceSettings,MoveTemp(Actions));
    Viewport->AddViewportWidgetContent(Screen.SettingsPanel.ToSharedRef(),90);
    FocusSettings();
}

void ARaceSpectatorGameMode::CloseSettings(bool bRestore)
{
    if(!Screen.SettingsPanel) return;
    RaceAudio.SaveSettings();
    if(GetWorld() && GetWorld()->GetGameViewport())
        GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(Screen.SettingsPanel.ToSharedRef());
    Screen.SettingsPanel.Reset();
    if(!bRestore || !GetWorld()) return;
    SetPaused(bSettingsPriorPaused);
    if(Screen.StartMenu) { FocusStartMenu(); return; }
    if(bCockpit && bSettingsPriorCapture) { SetCockpitMouseCapture(true); return; }
    if(auto* PC=GetWorld()->GetFirstPlayerController())
    {
        PC->bShowMouseCursor=bSettingsPriorCursor;
        FInputModeGameAndUI Mode;
        Mode.SetHideCursorDuringCapture(false);
        Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
        PC->SetInputMode(Mode);
        if(FSlateApplication::IsInitialized()) FSlateApplication::Get().SetAllUserFocusToGameViewport(EFocusCause::SetDirectly);
    }
}

FString ARaceSpectatorGameMode::SettingsReport() const
{
    const auto* GS=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    return FString::Printf(TEXT("open=%d\npause=%d\ncapture=%d\nresolution=%dx%d\nupscaled=%d\nwindow=%d\nmaster=%d\nradio=%d\ncommentary=%d\nsubtitles_en=%d\nsubtitles_ja=%d\nvolumes=%.2f,%.2f,%.2f,%.2f\nhdr_available=%d\nhdr=%d\nhdr_nits=%d\nhdr_paper_white=%.0f\n"),
        Screen.SettingsPanel.IsValid(),bPaused,bCockpitMouseCaptured,DisplayPreset.X,DisplayPreset.Y,bDisplayUpscaled,
        GS?int32(GS->GetFullscreenMode()):-1,!RaceAudio.IsMuted(),RaceAudio.IsRadioEnabled(),RaceAudio.IsCommentaryEnabled(),
        RaceAudio.SubtitleEnabled(ERaceSubtitle::English),RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese),
        RaceAudio.GetVolume(ERaceAudioBus::Radio),RaceAudio.GetVolume(ERaceAudioBus::Commentary),
        RaceAudio.GetVolume(ERaceAudioBus::Cabin),RaceAudio.GetVolume(ERaceAudioBus::Live),
        IsHdrAvailable()?1:0,IsHdrEnabled()?1:0,HdrPeakNits(),GS?GS->GetHDRPaperWhiteNits():0.f);
}

void ARaceSpectatorGameMode::TickSettingsTest(double MenuAge)
{
    if(SettingsTestFinishedAt>0.)
    {
        if(MenuAge>SettingsTestFinishedAt+.55) FPlatformMisc::RequestExitWithStatus(false,uint8(SettingsTestExit));
        return;
    }
    if(!Screen.SettingsPanel && MenuAge>.30)
    {
        const FKeyEvent Event(EKeys::F8,FModifierKeysState(),0,false,0,0);
        Screen.StartMenu->OnKeyDown(Screen.StartMenu->GetCachedGeometry(),Event);
        SettingsTestOpenedAt=MenuAge;
    }
    if(!Screen.SettingsPanel || MenuAge<SettingsTestOpenedAt+.90) return;
    const bool bWrite=Run.SettingsTest==TEXT("write");
    const bool bWritten=!bWrite || Screen.SettingsPanel->RunWriteCheck();
    const auto* GS=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    bool bPass=bWritten && GS && GS->GetFullscreenMode()==EWindowMode::Windowed &&
        RaceDisplayPresets::Find(DisplayPreset,bDisplayUpscaled)==RaceDisplayPresets::Wqhd &&
        RaceAudio.IsMuted() && !RaceAudio.IsRadioEnabled() && !RaceAudio.IsCommentaryEnabled() &&
        RaceAudio.SubtitleEnabled(ERaceSubtitle::English) && RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese);
    for(int32 I=0;I<4;++I)
    {
        const float Expected=I==3?FRaceAudio::MaxUserVolume:FRaceAudio::MaxUserVolume*(.45f+float(I)*.15f);
        bPass &= FMath::IsNearlyEqual(RaceAudio.GetVolume(static_cast<ERaceAudioBus>(I)),Expected,.075f);
    }
    const FString Report=FString::Printf(TEXT("settings=%s\n"),bPass?TEXT("pass"):TEXT("fail"))+SettingsReport();
    if(!SettingsTestReport.IsEmpty()) FFileHelper::SaveStringToFile(Report,*SettingsTestReport);
    if(!SettingsTestCapture.IsEmpty()) FScreenshotRequest::RequestScreenshot(SettingsTestCapture,true,false);
    SettingsTestExit=bPass?0:7;
    SettingsTestFinishedAt=MenuAge;
}

void ARaceSpectatorGameMode::SetWaitingForChoice(bool bWait)
{
	bWaitingForRaceChoice = bWait;
}

void ARaceSpectatorGameMode::ReadIntroOptions()
{
	bForceBroadcastIntro = FSimAppOptions::Get().bEnableBroadcastIntro;
	FSimAppOptions::Get().BroadcastIntroCapture.Read(Reports.BroadcastIntroCapturePath);
	FSimAppOptions::Get().BroadcastIntroReport.Read(Reports.BroadcastIntroReportPath);
}

ERaceMenuStep ARaceSpectatorGameMode::TickStartMenu(uint32& RaceLaps)
{
	if (PendingMenuLaps)
	{
		const uint32 Laps = PendingMenuLaps;
		if (Run.bGarage)
		{
			// The race build below blocks for seconds: put the loading card on screen first.
			if (!Screen.LoadingOverlay.IsValid()) { ShowLoading(Run.bTestDrive ? TEXT("Test drive") : TEXT("Garage")); LoadingHoldFrames = 3; return ERaceMenuStep::Busy; }
			if (LoadingHoldFrames > 0) { --LoadingHoldFrames; return ERaceMenuStep::Busy; }
		}
		bWaitingForRaceChoice = false;
		RemoveStartMenu();
		if (FSlateApplication::IsInitialized()) FSlateApplication::Get().SetAllUserFocusToGameViewport();
		if (!Run.bGarage && QueueBroadcastIntro(Laps)) return ERaceMenuStep::Busy;
		RaceLaps = Laps;
		return ERaceMenuStep::StartRace;
	}
	if (!Screen.StartMenu)
	{
		UGameViewportClient* Viewport = GetWorld()->GetGameViewport();
		if (!Viewport || !GetWorld()->GetFirstPlayerController()) return ERaceMenuStep::Busy;
		SAssignNew(Screen.StartMenu, SRaceStartMenu, StartMenuActions());
		Viewport->AddViewportWidgetContent(Screen.StartMenu.ToSharedRef(), 20);
		StartMenuShownAt = FPlatformTime::Seconds();
		bRefocusStartMenu = true;
	}
	if (bRefocusStartMenu)
	{
		if(!Screen.SettingsPanel) FocusStartMenu();
		bRefocusStartMenu = false;
	}
	return ERaceMenuStep::Open;
}

/** What the buttons and keys of the start menu do. */
FRaceStartActions ARaceSpectatorGameMode::StartMenuActions()
{
	FRaceStartActions Actions;
	Actions.Formula = [this](uint32 Laps)
    {
        if (PendingMenuLaps) return;
        Run.bFormulaRace = true; Run.bRoadRace = false;
        PendingMenuLaps = Laps;
    };
    Actions.Road = [this](uint32 Laps)
    {
        if (PendingMenuLaps) return;
        Run.bFormulaRace = false; Run.bRoadRace = true;
        PendingMenuLaps = Laps;
    };
    Actions.Garage = [this](int32 ClassIndex)
    {
        if (PendingMenuLaps) return;
        Run.bGarage = true;
        Run.bFormulaRace = ClassIndex==1; Run.bRoadRace = ClassIndex==2;
        PendingMenuLaps = 5;
    };
    Actions.Start = [this](uint32 Laps)
    {
        if (PendingMenuLaps) return;
        Run.bFormulaRace = Run.bRoadRace = false;
        PendingMenuLaps = Laps;
    };
	Actions.Weather = [this](bool bRain) { if (!PendingMenuLaps) Run.bRaceRain = bRain; };
    Actions.ContactDamage = [this](bool bEnable) { if (!PendingMenuLaps) Run.bRaceContactDamage = bEnable; };
	Actions.Exit = []() { FPlatformMisc::RequestExitWithStatus(false, 0); };
    Actions.Settings=[this](){ToggleSettings();};
    Actions.Series = [this](bool bOn) { if (!PendingMenuLaps) ChooseSeries(bOn); };
    Actions.NewSeries = [this]() { if (!PendingMenuLaps) RestartSeries(); };
    Actions.SeriesProgress = [this](FString& Text) { return SeriesProgress(Text); };
    Actions.bSeries = SeriesChosen();
	Actions.CycleResolution = [this]() { CycleDisplayResolution(); bRefocusStartMenu = true; };
	Actions.CycleWindowMode = [this]() { ToggleDisplayFullscreen(); bRefocusStartMenu = true; };
	Actions.SelectResolution = [this](FIntPoint Size, bool bUpscale) { SetDisplayResolution(Size, bUpscale); bRefocusStartMenu = true; };
	Actions.SelectWindowMode = [this](EWindowMode::Type Mode) { SetDisplayWindowMode(Mode); bRefocusStartMenu = true; };
	Actions.DisplayStatus = [this]()
	{
		const auto* Settings = GEngine ? GEngine->GetGameUserSettings() : nullptr;
		const EWindowMode::Type Mode = Settings ? Settings->GetFullscreenMode() : EWindowMode::Windowed;
		const TCHAR* ModeText = Mode == EWindowMode::Fullscreen ? TEXT("Fullscreen") :
			Mode == EWindowMode::WindowedFullscreen ? TEXT("Borderless") : TEXT("Windowed");
		return FText::FromString(FString::Printf(TEXT("DISPLAY   /   %d x %d%s   /   %s"),
			DisplayPreset.X, DisplayPreset.Y, bDisplayUpscaled ? TEXT(" upscaled") : TEXT(""), ModeText));
	};
	return Actions;
}

/** Verification: presses what a user would press, once the menu has been open for a moment. */
void ARaceSpectatorGameMode::TickMenuTests()
{
	const double MenuAge = FPlatformTime::Seconds() - StartMenuShownAt;
    if(!Run.SettingsTest.IsEmpty()) { TickSettingsTest(MenuAge); return; }
	if (!bStartMenuCaptureRequested && !StartMenuCapturePath.IsEmpty() && MenuAge >= .25)
	{
		FScreenshotRequest::RequestScreenshot(StartMenuCapturePath, true, false);
		bStartMenuCaptureRequested = true;
	}
	// Verification: press the menu's own Garage key (V), as a user would.
	if (bCmdGarageMenuTest && !bStartMenuTestInputSent && MenuAge >= 1.)
	{
		bStartMenuTestInputSent = true;
		const FKeyEvent Event(EKeys::V, FModifierKeysState(), 0, false, 0, 0);
		Screen.StartMenu->OnKeyDown(Screen.StartMenu->GetCachedGeometry(), Event);
	}
	if (Run.StartMenuTestLaps && !bStartMenuTestInputSent && MenuAge >= 1.)
	{
		bStartMenuTestInputSent = true;
		if (Worker || Recording || PendingMenuLaps ||
			!Screen.StartMenu->RunInputCheck(Run.StartMenuTestLaps, bStartMenuTestMouse, bStartMenuTestRain, bStartMenuTestDamage, bStartMenuTestFormula, bStartMenuTestRoad)
            || Run.bRoadRace != bStartMenuTestRoad || Run.bFormulaRace != bStartMenuTestFormula || PendingMenuLaps != Run.StartMenuTestLaps || Run.bRaceRain != bStartMenuTestRain || Run.bRaceContactDamage != bStartMenuTestDamage)
		{
			Fail(TEXT("Race menu input did not select the expected format before the worker started"), 4);
		}
	}
}

void ARaceSpectatorGameMode::BuildGarageSlots()
{
    GarageSlots.Reset();
    if (Run.bRoadRace)
    {
        // One entry per model: the first slot the simulation grid gives it.
        for (int32 Family=0; Family<RoadSportRoster::FamilyCount; ++Family)
            for (int32 Slot=0; Slot<SimMaxCars; ++Slot)
                if (RoadSportRoster::FamilyBySlot(Slot)==Family) { GarageSlots.Add(Slot); break; }
    }
    else
    {
        for (int32 Slot=0; Slot<SimMaxCars; ++Slot) GarageSlots.Add(Slot);
    }
}

// Frame zero is recorded before the first physics step: every spring is still
// unloaded and the wheels hang about 5 cm too low. Show the last frame within
// the first 1.2 s in which the whole grid is still standing.
double ARaceSpectatorGameMode::GarageRestSeconds(int64 Published) const
{
    if (!Recording) return 0.;
    const int64 Last = FMath::Min<int64>(Published - 1, static_cast<int64>(1.2 * SimFrameHz));
    int64 Rest = 0;
    for (int64 F = 1; F <= Last; ++F)
    {
        const FSimFrame& Frame = Recording->Get(F);
        for (uint32 C = 0; C < Frame.CarCount; ++C)
            if (FMath::Abs(Frame.Status[C].speed_mps) > .05) return Rest / static_cast<double>(SimFrameHz);
        Rest = F;
    }
    return Rest / static_cast<double>(SimFrameHz);
}

void ARaceSpectatorGameMode::GarageBegin()
{
    BuildGarageSlots();
    GarageIndex = GarageSlots.IsValidIndex(Run.GarageStartIndex) ? Run.GarageStartIndex : 0;
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP garage begin class=%s entries=%d"), Run.bRoadRace ? TEXT("road") : Run.bFormulaRace ? TEXT("formula") : TEXT("gt3"), GarageSlots.Num());
    GarageDist = Run.bFormulaRace ? 720. : 820.;
    // Explicit QA capture options only; absent options leave the normal viewer untouched.
    bool bQaPose = false;
    auto QaValue = [&](const TSimAppValue<double>& Option, const TCHAR* Key, double Min, double Max, double& Out) {
        double Value = 0.;
        if (!Option.Read(Value)) return false;
        if (!FMath::IsFinite(Value)) {
            UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP garage QA invalid %s"), Key);
            return false;
        }
        Out = FMath::Clamp(Value, Min, Max);
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP garage QA %s%.4f"), Key, Out);
        return true;
    };
    bQaPose |= QaValue(FSimAppOptions::Get().GarageYaw, TEXT("SimAppGarageYaw="), -360., 360., GarageYaw);
    bGarageQaPitch = QaValue(FSimAppOptions::Get().GaragePitch, TEXT("SimAppGaragePitch="), -45., 75., GaragePitch);
    bGarageQaDistance = QaValue(FSimAppOptions::Get().GarageDistance, TEXT("SimAppGarageDistance="), 330., 10000., GarageDist);
    bQaPose |= bGarageQaPitch || bGarageQaDistance;
    bGarageQaFocus = QaValue(FSimAppOptions::Get().GarageFocus, TEXT("SimAppGarageFocus="), -100., 300., GarageQaFocus);
    bGarageQaFocal = QaValue(FSimAppOptions::Get().GarageFocal, TEXT("SimAppGarageFocal="), 10., 1200., GarageQaFocal);
    if (bQaPose || bGarageQaFocus || bGarageQaFocal) bGarageAuto = false;
    // Paused at the stationary grid; the viewer never advances the race.
    SetPaused(!Run.bTestDrive);
    Screen.bShowRaceHud = false;
    Screen.bShowRaceInfo = false;
    if (Run.bTestDrive)
    {
        GarageIndex = GarageSlots.IndexOfByKey(Run.DriveSlot) != INDEX_NONE ? GarageSlots.IndexOfByKey(Run.DriveSlot) : 0;
        GarageYaw = 0.; GaragePitch = 12.; GarageDist = Run.bFormulaRace ? 600. : 700.;
        bGarageAuto = false;
    }
    if (auto* World=GetWorld(); World && World->GetGameViewport() && !Screen.GarageOverlay && !Run.GaragePhotoCamera.bEnabled)
    {
        SAssignNew(Screen.GarageOverlay, SRaceGarageOverlay,
            TFunction<FText()>([this]() { return GarageTitle(); }),
            TFunction<FText()>([this]() { return GarageDetail(); }),
            Run.bTestDrive
                ? FString(TEXT("W / S  throttle, brake        A / D  steer        E / Q  shift        M  auto / manual        I  view        R  restart        Esc  garage"))
                : FString(TEXT("Left / Right  or  A / D   car        C  paint        Drag  rotate        Wheel  zoom        I  seat view        L  studio        Enter  test drive        Space  auto-rotate        F12  photo        Esc  menu")));
        World->GetGameViewport()->AddViewportWidgetContent(Screen.GarageOverlay.ToSharedRef(), 30);
    }
    GarageSubject();
}

FText ARaceSpectatorGameMode::GarageTitle() const
{
    if (!GarageSlots.IsValidIndex(GarageIndex)) return FText::GetEmpty();
    const int32 Slot = GarageSlots[GarageIndex];
    if (Run.bRoadRace)
    {
        const int32 Family = RoadSportRoster::FamilyBySlot(Slot);
        return FText::FromString(RoadSportRoster::IsFamily(Family) ? RoadSportRoster::DisplayNames[Family] : TEXT("Road Sport"));
    }
    return FText::FromString(FString::Printf(TEXT("%s  /  CAR %d"), Run.bFormulaRace ? TEXT("Formula AX-26") : GT3Roster::DisplayName(GT3Cockpit.BodyStyle(Slot)), Slot+1));
}

FText ARaceSpectatorGameMode::GarageDetail() const
{
    if (Run.bTestDrive)
    {
        const int64 N = Recording ? Recording->NumPublished() : 0;
        if (N <= 0) return FText::GetEmpty();
        const FSimFrame& F = Recording->Get(N-1);
        const bool bGreen = F.SimTick >= F.GreenTick;
        return FText::FromString(FString::Printf(TEXT("%3.0f km/h     gear %s     %4.0f rpm     %s     %s"),
            F.Status[Run.DriveSlot].speed_mps*3.6, F.Gear[Run.DriveSlot]<0 ? TEXT("R") : *FString::FromInt(F.Gear[Run.DriveSlot]),
            F.EngineRpm[Run.DriveSlot], bDriveAuto ? TEXT("auto") : TEXT("manual"), bGreen ? TEXT("GO") : TEXT("wait for the start")));
    }
    const TCHAR* PaintNames[]={TEXT("original"),TEXT("red"),TEXT("blue"),TEXT("white"),TEXT("black"),TEXT("yellow")};
    const int32 PaintChoice=GaragePaintChoices.FindRef(GarageSlots.IsValidIndex(GarageIndex) ? GarageSlots[GarageIndex] : -1);
    return FText::FromString(FString::Printf(TEXT("%d / %d     paint: %s     %s     %s     %s"), GarageIndex+1, GarageSlots.Num(), PaintNames[PaintChoice],
        Run.bRoadRace ? TEXT("Road Sport") : Run.bFormulaRace ? TEXT("Open-wheel single-seater") : TEXT("Purpose-built GT race car"),
        bGarageStudio ? TEXT("studio") : TEXT("track"),
        GarageView==0 ? (bGarageAuto ? TEXT("orbit / auto-rotate on") : TEXT("orbit / auto-rotate off"))
            : GarageView==1 ? TEXT("driver's seat") : TEXT("passenger's seat")));
}

void ARaceSpectatorGameMode::GarageSubject()
{
    if (!GarageSlots.IsValidIndex(GarageIndex)) return;
    ShowOnlyCar(GarageSlots[GarageIndex]);
    GaragePlaceStudio();
}

/** Hides every car but this one (the garage). */
void ARaceSpectatorGameMode::ShowOnlyCar(int32 Slot)
{
    OnlyCar = Slot;
    if (Run.bRoadRace) RoadGrid.SetPhotoSubject(Slot);
    else if (Run.bFormulaRace) FormulaGrid.SetSubject(Slot);
    // GT3 parts are hidden by ApplyPlayback; force one more pass over the cached frame.
    if (Wheels) Wheels->LastFrame = -1;
}

/** Fixture only: the road car on camera stands alone in the picture. Also on a paused, cached frame. */
void ARaceSpectatorGameMode::IsolatePhotoCar()
{
    if(Run.bRoadRace && Run.bScripted && Run.bRoadPhotoIsolate && Director)
        RoadGrid.SetPhotoSubject(Run.VenueOverview.StartsWith(TEXT("road")) ? Director->Shot().Car : INDEX_NONE);
}

void ARaceSpectatorGameMode::GarageCyclePaint()
{
    if (!Run.bGarage || Run.bTestDrive || Screen.SettingsPanel || !GarageSlots.IsValidIndex(GarageIndex)) return;
    const int32 Slot=GarageSlots[GarageIndex];
    int32& Choice=GaragePaintChoices.FindOrAdd(Slot);
    Choice=(Choice+1)%6;
    const FLinearColor Colors[]={FLinearColor::White, FLinearColor(.75f,.025f,.025f), FLinearColor(.025f,.12f,.75f), FLinearColor(.8f,.8f,.8f), FLinearColor(.015f,.015f,.015f), FLinearColor(.85f,.55f,.015f)};
    const FLinearColor* Color=Choice ? &Colors[Choice] : nullptr;
    if (Run.bRoadRace) RoadGrid.SetGaragePaint(Slot,Color);
    else if (Run.bFormulaRace) FormulaGrid.SetGaragePaint(Slot,Color);
    else if (CarActors.IsValidIndex(Slot))
    {
        for (const TWeakObjectPtr<AActor>& Weak : CarActors[Slot])
        {
            const auto* Actor=Cast<AStaticMeshActor>(Weak.Get());
            auto* Comp=Actor ? Actor->GetStaticMeshComponent() : nullptr;
            const UStaticMesh* Mesh=Comp ? Comp->GetStaticMesh() : nullptr;
            if (!Mesh) continue;
            const auto& Slots=Mesh->GetStaticMaterials();
            for (int32 I=0; I<Slots.Num(); ++I)
            {
                if (Slots[I].MaterialSlotName != TEXT("M_Body")) continue;
                UMaterialInterface* Base=Comp->GetMaterial(I);
                if (!Base) continue;
                auto* Mat=Cast<UMaterialInstanceDynamic>(Base);
                if (!Mat)
                {
                    Mat=UMaterialInstanceDynamic::Create(Base,Comp);
                    if (!Mat) continue;
                    Comp->SetMaterial(I,Mat);
                }
                if (!GarageOriginalPaint.Contains(Mat))
                {
                    FLinearColor Original;
                    if (!Mat->GetVectorParameterValue(FMaterialParameterInfo(TEXT("BaseColorFactor")),Original)) continue;
                    GarageOriginalPaint.Add(Mat,Original);
                }
                Mat->SetVectorParameterValue(TEXT("BaseColorFactor"), Color ? *Color : GarageOriginalPaint.FindChecked(Mat));
            }
        }
    }
}

void ARaceSpectatorGameMode::GarageStep(int32 Delta)
{
    if (!Run.bGarage || Run.bTestDrive || Screen.SettingsPanel || GarageSlots.IsEmpty() || Run.GaragePhotoCamera.bEnabled) return;
    const int32 Count = GarageSlots.Num();
    GarageIndex = ((GarageIndex + Delta) % Count + Count) % Count;
    GarageSubject();
}

void ARaceSpectatorGameMode::GarageResetView()
{
    if (!Run.bGarage || Screen.SettingsPanel) return;
    GarageYaw = 35.; GaragePitch = 12.; GarageDist = Run.bFormulaRace ? 720. : 820.;
    bGarageQaFocus = bGarageQaFocal = bGarageQaPitch = bGarageQaDistance = false;
    GarageView = 0; GarageSeatYaw = GarageSeatPitch = 0.;
    bGarageAuto = true; GarageIdleUntil = 0.;
}

void ARaceSpectatorGameMode::GarageToggleAuto()
{
    if (!Run.bGarage || Screen.SettingsPanel) return;
    bGarageAuto = !bGarageAuto;
}

void ARaceSpectatorGameMode::GarageLook(FVector2D Delta)
{
    if (!FMath::IsFinite(Delta.X) || !FMath::IsFinite(Delta.Y)) return;
    if (GarageView != 0)
    {
        // Seat views: drag looks around from the seat (right = look right, up = look up).
        GarageSeatYaw = FMath::Clamp(GarageSeatYaw + Delta.X*.20, -140., 140.);
        GarageSeatPitch = FMath::Clamp(GarageSeatPitch + Delta.Y*.20, -60., 60.);
        return;
    }
    GarageYaw = FMath::Fmod(GarageYaw - Delta.X*.30, 360.);
    GaragePitch = FMath::Clamp(GaragePitch - Delta.Y*.25, bGarageQaPitch ? -45. : 1., 75.);
    GarageIdleUntil = FPlatformTime::Seconds() + 3.;
}

void ARaceSpectatorGameMode::GarageZoom(float Notches)
{
    if (!FMath::IsFinite(Notches) || Notches==0.f) return;
    if (GarageView != 0) return;
    GarageDist = FMath::Clamp(GarageDist * FMath::Pow(1.12, -static_cast<double>(Notches)), 330., bGarageQaDistance ? 10000. : (bGarageStudio ? 1250. : 1500.));
}

void ARaceSpectatorGameMode::ShowLoading(const TCHAR* Subtitle)
{
    if (Screen.LoadingOverlay.IsValid()) return;
    auto* World = GetWorld();
    if (!World || !World->GetGameViewport()) return;
    SAssignNew(Screen.LoadingOverlay, SRaceLoadingOverlay, FString(Subtitle));
    World->GetGameViewport()->AddViewportWidgetContent(Screen.LoadingOverlay.ToSharedRef(), 100);
    LoadingShownFrames = 0;
}

void ARaceSpectatorGameMode::HideLoading()
{
    if (!Screen.LoadingOverlay.IsValid()) return;
    if (GEngine && GEngine->GameViewport) GEngine->GameViewport->RemoveViewportWidgetContent(Screen.LoadingOverlay.ToSharedRef());
    Screen.LoadingOverlay.Reset();
}

FString ARaceSpectatorGameMode::TakeGarageReload()
{
    FString Options=MoveTemp(GarageReloadOptions);
    GarageReloadOptions.Reset();
    return Options;
}

void ARaceSpectatorGameMode::RemoveGarageOverlay()
{
    if (GEngine && GEngine->GameViewport && Screen.GarageOverlay.IsValid())
    {
        // Its text lambdas capture the garage: leaving it up across a level reload crashes in Prepass.
        GEngine->GameViewport->RemoveViewportWidgetContent(Screen.GarageOverlay.ToSharedRef());
    }
    Screen.GarageOverlay.Reset();
}

void ARaceSpectatorGameMode::GarageReload(bool bDrive)
{
    if (!Run.bGarage || !GarageSlots.IsValidIndex(GarageIndex) || !GarageReloadOptions.IsEmpty() || Screen.SettingsPanel) return;
    GarageReloadOptions = FString::Printf(TEXT("SpectatorMenuReturned=1?SpectatorGarage=%s?GarageCar=%d%s"),
        Run.bRoadRace ? TEXT("road") : Run.bFormulaRace ? TEXT("formula") : TEXT("gt3"), GarageIndex, bDrive ? TEXT("?TestDrive=1") : TEXT(""));
}

void ARaceSpectatorGameMode::ShiftUp()
{
    ++DriveInput.shift_up_count;
}

void ARaceSpectatorGameMode::ShiftDown()
{
    ++DriveInput.shift_down_count;
}

void ARaceSpectatorGameMode::ToggleAutoShift()
{
    bDriveAuto = !bDriveAuto;
}

void ARaceSpectatorGameMode::TickDrive(float DeltaSeconds)
{
    auto* PC = GetWorld() ? GetWorld()->GetFirstPlayerController() : nullptr;
    if (!Worker || !PC || !PC->PlayerInput) return;
    const auto Key = [PC](const FKey& K) { return PC->PlayerInput->GetRawKeyValue(K) > .5f; };
    const auto Axis = [PC](const FKey& K) { return PC->PlayerInput->GetRawKeyValue(K); };
    double Steer = (Key(EKeys::D) || Key(EKeys::Right) ? 1. : 0.) - (Key(EKeys::A) || Key(EKeys::Left) ? 1. : 0.);
    double Throttle = (Key(EKeys::W) || Key(EKeys::Up)) ? 1. : 0.;
    double Brake = (Key(EKeys::S) || Key(EKeys::Down)) ? 1. : 0.;
    uint32 Flags = (bDriveAuto ? 1u : 0u);
    const bool bKeyboardSteer = Steer != 0.;
    bool bKeyboardPedal = Throttle > 0. || Brake > 0.;
    const double Stick = Axis(EKeys::Gamepad_LeftX);
    if (FMath::Abs(Stick) > .08) { Steer = FMath::Clamp((FMath::Abs(Stick)-.08)/.92, 0., 1.) * FMath::Sign(Stick); }
    else if (bKeyboardSteer) Flags |= 2u;
    const double Rt = Axis(EKeys::Gamepad_RightTriggerAxis), Lt = Axis(EKeys::Gamepad_LeftTriggerAxis);
    if (Rt > .03 || Lt > .03) { Throttle = FMath::Max(Throttle, Rt); Brake = FMath::Max(Brake, Lt); bKeyboardPedal = false; }
    if (bKeyboardPedal) Flags |= 4u;
    // Verification: -SimAppDriveInput=throttle_brake_steer (for example 1_0_-0.2) overrides the keys.
    if (bCmdDriveInput)
    {
        TArray<FString> F; CmdDriveInput.ParseIntoArray(F, TEXT("_"));
        if (F.Num() == 3) { Throttle = FCString::Atod(*F[0]); Brake = FCString::Atod(*F[1]); Steer = FCString::Atod(*F[2]); Flags = (bDriveAuto ? 1u : 0u) | 4u; }
    }
    DriveInput.steer = Steer; DriveInput.throttle = Throttle; DriveInput.brake = Brake; DriveInput.flags = Flags;
    Worker->SetPlayerInput(DriveInput);
    static double LastLog = 0.;
    const double Now = FPlatformTime::Seconds();
    if (bCmdDriveLog && Now - LastLog > 1.0 && Recording && Recording->NumPublished() > 0)
    {
        LastLog = Now;
        const FSimFrame& F = Recording->Get(Recording->NumPublished()-1);
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP drive tick=%llu v=%.1f gear=%d rpm=%.0f in=%.2f/%.2f/%.2f published=%lld"),
            F.SimTick, F.Status[Run.DriveSlot].speed_mps, F.Gear[Run.DriveSlot], F.EngineRpm[Run.DriveSlot], Throttle, Brake, Steer, Recording->NumPublished());
    }
}

void ARaceSpectatorGameMode::GarageCycleView()
{
    if (!Run.bGarage || Screen.SettingsPanel) return;
    // GT3 and Formula cars have a driver's seat only.
    GarageView = (GarageView + 1) % (Run.bRoadRace ? 3 : 2);
    GarageSeatYaw = GarageSeatPitch = 0.;
}

void ARaceSpectatorGameMode::EndStudio()
{
    StudioShadows(false);
}

void ARaceSpectatorGameMode::GarageSetStudio(bool bOn)
{
    if (!Run.bGarage || Screen.SettingsPanel || bGarageStudio==bOn) return;
    auto* World = GetWorld();
    if (!World) return;
    bGarageStudio = bOn;
    StudioShadows(bOn);
    if (bOn)
    {
        HideCircuit(World);
        StudioRoom = RaceGarageStudio::BuildRoom(World, Run.GaragePhotoCamera);
        GaragePlaceStudio();
    }
    else
    {
        if (auto* Room = StudioRoom.Get()) Room->Destroy();
        StudioRoom.Reset();
        for (const auto& A : StudioHiddenScenery) if (auto* P = A.Get()) P->SetActorHiddenInGame(false);
        StudioHiddenScenery.Reset();
        for (const auto& C : StudioMuted) if (auto* P = C.Get()) P->SetVisibility(true);
        StudioMuted.Reset();
    }
}

/** Daylight, sky, fog and everything around the shown car go away while the studio is up. */
void ARaceSpectatorGameMode::HideCircuit(UWorld* World)
{
    // Daylight off: the room is lit only by its own lamps.
    const auto Mute = [this](USceneComponent* C)
    {
        if (C && C->IsVisible()) { C->SetVisibility(false); StudioMuted.Add(C); }
    };
    for (TActorIterator<ADirectionalLight> It(World); It; ++It) Mute(It->GetLightComponent());
    for (TActorIterator<ASkyLight> It(World); It; ++It) Mute(It->GetLightComponent());
    for (TActorIterator<AExponentialHeightFog> It(World); It; ++It) Mute(It->FindComponentByClass<UExponentialHeightFogComponent>());
    // Hide the circuit (track, walls, stands) so nothing stands inside the room. The shown car's
    // own parts are small and next to it; everything big or far from it goes.
    if (GarageSlots.IsValidIndex(GarageIndex) && CarTransforms.IsValidIndex(GarageSlots[GarageIndex]))
    {
        const FVector CarAt = CarTransforms[GarageSlots[GarageIndex]].GetLocation();
        for (TActorIterator<AActor> It(World); It; ++It)
        {
            AActor* A = *It;
            if (A == this || A->IsHidden() || A->IsA<ACineCameraActor>() || A->IsA<APawn>() || A->IsA<AController>()) continue;
            if (!A->FindComponentByClass<UMeshComponent>()) continue;
            // Keep the actor when one of its own meshes is small and beside the car (the car's body,
            // wheels and cabin parts); venue actors are made of large or distant meshes.
            bool bCarPart = false;
            TArray<UMeshComponent*> Meshes;
            A->GetComponents<UMeshComponent>(Meshes);
            for (const UMeshComponent* M : Meshes)
                if (M->IsVisible() && M->Bounds.SphereRadius < 700. && FVector::Dist(M->Bounds.Origin, CarAt) < 700.) { bCarPart = true; break; }
            if (bCarPart) continue;
            A->SetActorHiddenInGame(true);
            StudioHiddenScenery.Add(A);
        }
    }
}

void ARaceSpectatorGameMode::GaragePlaceStudio()
{
    auto* Room = StudioRoom.Get();
    if (!Room || !GarageSlots.IsValidIndex(GarageIndex) || !CarTransforms.IsValidIndex(GarageSlots[GarageIndex])) return;
    const FTransform& Body = CarTransforms[GarageSlots[GarageIndex]];
    const double Yaw = Body.GetRotation().Rotator().Yaw;
    // The body origin sits at the axle line near the ground, the same height the tyres touch.
    Room->SetActorLocationAndRotation(FVector(Body.GetLocation().X, Body.GetLocation().Y, Body.GetLocation().Z + 1.), FRotator(0., Yaw, 0.));
}

void ARaceSpectatorGameMode::GarageAim(float DeltaSeconds)
{
    if (!GarageSlots.IsValidIndex(GarageIndex) || !CarTransforms.IsValidIndex(GarageSlots[GarageIndex])) return;
    const FTransform& Body = CarTransforms[GarageSlots[GarageIndex]];
    if (Run.GaragePhotoCamera.bEnabled)
    {
        SetCameraPose(Body.TransformPositionNoScale(Run.GaragePhotoCamera.Eye),
            Body.TransformRotation(Run.GaragePhotoCamera.Rotation.Quaternion()).Rotator(),
            Run.GaragePhotoCamera.bOrtho ? 35.f : 36.f * Run.GaragePhotoCamera.FocalPx / Run.GaragePhotoCamera.Width);
        return;
    }
    if (bGarageAuto && FPlatformTime::Seconds() >= GarageIdleUntil)
        GarageYaw = FMath::Fmod(GarageYaw + DeltaSeconds*16., 360.);
    if (GarageView != 0)
    {
        FVector SeatEye, SeatTarget;
        const int32 Slot = GarageSlots[GarageIndex];
        const bool bOk = Run.bRoadRace ? FRoadCarGrid::View(Slot, GarageView==2, SeatEye, SeatTarget)
            : Run.bFormulaRace ? FFormulaGrid::View(SeatEye, SeatTarget) : GT3Cockpit.View(Slot, SeatEye, SeatTarget);
        if (bOk)
        {
            FRotator Look = (SeatTarget - SeatEye).Rotation();
            Look.Yaw = FMath::UnwindDegrees(Look.Yaw + GarageSeatYaw);
            // QA-only fixed seat-look offset (degrees); mouse drag adds to it.
            static const double QaSeatPitch=[]{ double V=0.; FSimAppOptions::Get().GarageSeatPitch.Read(V); return FMath::Clamp(V,-40.,40.); }();
            Look.Pitch = FMath::Clamp(Look.Pitch + GarageSeatPitch + QaSeatPitch, -68., 63.);
            SetCameraPose(Body.TransformPosition(SeatEye), Body.TransformRotation(Look.Quaternion()).Rotator(), 15.4f);
            return;
        }
        GarageView = 0;
    }
    if (Run.bTestDrive)
    {
        // Chase view: behind the car, following its heading with a lag; drag looks around.
        const FVector Fwd = Body.GetRotation().GetForwardVector();
        const FVector Flat = FVector(Fwd.X, Fwd.Y, 0.).GetSafeNormal();
        if (!bChaseInit) { ChaseFlat = Flat; bChaseInit = true; }
        ChaseFlat = (ChaseFlat + (Flat - ChaseFlat) * FMath::Min(1., DeltaSeconds * 4.5)).GetSafeNormal();
        const FVector Back = FRotator(0., GarageYaw, 0.).RotateVector(-ChaseFlat);
        const FVector Focus = Body.GetLocation() + FVector(0., 0., Run.bFormulaRace ? 55. : 85.);
        const double Pitch = FMath::DegreesToRadians(GaragePitch);
        const FVector Loc = Focus + Back * (GarageDist * FMath::Cos(Pitch)) + FVector(0., 0., GarageDist * FMath::Sin(Pitch));
        SetCameraPose(Loc, (Focus + ChaseFlat * 250. - Loc).Rotation(), 32.f);
        return;
    }
    // The body's local frame (+X forward, +Y right, +Z up); yaw 0 looks at the nose.
    const FVector Target(Run.bFormulaRace ? 10. : 0., 0., bGarageQaFocus ? GarageQaFocus : (Run.bFormulaRace ? 48. : 62.));
    const double Yaw = FMath::DegreesToRadians(GarageYaw), Pitch = FMath::DegreesToRadians(GaragePitch);
    const FVector Eye = Target + GarageDist*FVector(FMath::Cos(Pitch)*FMath::Cos(Yaw), FMath::Cos(Pitch)*FMath::Sin(Yaw), FMath::Sin(Pitch));
    const FVector Loc = Body.TransformPositionNoScale(Eye);
    SetCameraPose(Loc, (Body.TransformPositionNoScale(Target) - Loc).Rotation(),
        bGarageQaFocal ? static_cast<float>(GarageQaFocal) : 35.f);
}

void ARaceSpectatorGameMode::RemoveStartMenu()
{
	if (Screen.StartMenu && GetWorld() && GetWorld()->GetGameViewport())
	{
		GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(Screen.StartMenu.ToSharedRef());
	}
	Screen.StartMenu.Reset();
}

bool ARaceSpectatorGameMode::QueueBroadcastIntro(uint32 Laps)
{
	// Normal menu starts get the card. Existing unattended menu regressions stay
	// fast and unchanged unless explicitly probing this presentation.
	if (!bForceBroadcastIntro && (Run.StartMenuTestLaps || FApp::IsUnattended() ||
		FSimAppOptions::Get().bRenderOffscreen || FSimAppOptions::Get().bNullRhi)) return false;
	auto* Viewport = GetWorld() ? GetWorld()->GetGameViewport() : nullptr;
	if (!Viewport || !FSlateApplication::IsInitialized()) return false;

	SAssignNew(Screen.BroadcastIntro, SRaceBroadcastIntro, Laps, Run.bRaceRain, Run.bFormulaRace, Run.bRoadRace)
		.Visibility(EVisibility::HitTestInvisible);
	Viewport->AddViewportWidgetContent(Screen.BroadcastIntro.ToSharedRef(), 30);
	BroadcastIntroPendingLaps = Laps;
	BroadcastIntroQueuedFrame = GFrameCounter;
	TraceBroadcastIntro(TEXT("card"));
	return true;
}

void ARaceSpectatorGameMode::TraceBroadcastIntro(const TCHAR* Stage, int64 Published, int64 Target)
{
	if (Reports.BroadcastIntroReportPath.IsEmpty()) return;
	const FRaceSubtitleText IntroSubtitle = RaceAudio.CurrentSubtitle();
	FFileHelper::SaveStringToFile(FString::Printf(TEXT("%s frame=%llu painted=%d published=%lld target=%lld live_s=%.3f subtitle=%d\n"),
		Stage, static_cast<unsigned long long>(GFrameCounter), Screen.BroadcastIntro && Screen.BroadcastIntro->HasPainted(),
		static_cast<long long>(Published), static_cast<long long>(Target), PlaySeconds,
			!IntroSubtitle.English.IsEmpty() || !IntroSubtitle.Japanese.IsEmpty()),
		*Reports.BroadcastIntroReportPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append);
}

void ARaceSpectatorGameMode::RemoveBroadcastIntro()
{
	BroadcastIntroPendingLaps = 0;
	if (Screen.BroadcastIntro && GetWorld() && GetWorld()->GetGameViewport())
		GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(Screen.BroadcastIntro.ToSharedRef());
	Screen.BroadcastIntro.Reset();
}

void ARaceSpectatorGameMode::ReportStartMenuTest()
{
	const FString Expected = FString::Printf(TEXT("LAP 1 / %u"), Run.StartMenuTestLaps);
    uint32 CompoundCount = 0;
    if (Recording && Recording->NumPublished() > 0)
    {
        const FSimFrame& Frame = Recording->Get(0);
        const uint32 ExpectedTyre = Run.bRoadRace ? 3u : bStartMenuTestRain ? RaceRain::WetTyreId : RaceRain::SlickTyreId;
        for (const SimCarStatus& C : Frame.Status) CompoundCount += (C.compound_id == ExpectedTyre);
    }
    uint32 RoadMask=0;
    int32 Zr1Count=0;
    FString RoadOrder;
    if(Run.bRoadRace)
    {
        for(int32 C=0;C<SimMaxCars;++C)
        {
            const int32 Family=RoadSportRoster::FamilyBySlot(C);
            if(Family>=0 && Family<RoadSportRoster::FamilyCount) RoadMask|=1u<<Family;
            Zr1Count += Family==RoadSportRoster::Zr1;
            if(C>0) RoadOrder+=TEXT(",");
            RoadOrder += FString::FromInt(Family);
        }
    }
    const bool bPass = Run.TotalLaps == Run.StartMenuTestLaps && Screen.Hud && !Screen.StartMenu && Worker && Recording
        && Run.bFormulaRace == bStartMenuTestFormula && (!Run.bFormulaRace || FormulaGrid.Num() == SimMaxCars)
        && Run.bRoadRace == bStartMenuTestRoad && (!Run.bRoadRace || (RoadGrid.Num() == SimMaxCars && RoadMask==((1u<<RoadSportRoster::FamilyCount)-1)
            && Zr1Count==1 && RoadSportRoster::FamilyBySlot(SimMaxCars-1)==RoadSportRoster::Zr1))
        && Screen.HudModel->Header == Expected && Recording->NumPublished() > 0
        && Run.bRaceRain == bStartMenuTestRain && Run.bRaceContactDamage == bStartMenuTestDamage && CompoundCount == SimMaxCars;
	FString Message = FString::Printf(TEXT("menu=%s input=%s requested=%u setup_laps=%u hud=%s weather=%s matching_tyres=%u damage=%s"),
		bPass ? TEXT("pass") : TEXT("fail"), bStartMenuTestMouse ? TEXT("click") : TEXT("key"),
		Run.StartMenuTestLaps, Run.TotalLaps, *Screen.HudModel->Header, Run.bRaceRain ? TEXT("wet") : TEXT("dry"), CompoundCount, Run.bRaceContactDamage ? TEXT("on") : TEXT("off"));
    if (Run.bRoadRace) Message += FString::Printf(TEXT(" road=ROAD-SPORT models=%d grid=%d family_order=%s"),RoadSportRoster::FamilyCount,RoadGrid.Num(),*RoadOrder);
    if (Run.bFormulaRace) Message += FString::Printf(TEXT(" formula=AX-26 grid=%d"),FormulaGrid.Num());
    if(bMenuRoundTripFirst)
    {
        if(!bPass || !HudActions->OpenStartMenu)
        {
            Fail(TEXT("First leg of menu round trip did not start correctly"),4);
            return;
        }
        const FString First=StartMenuReportPath+TEXT(".first");
        if(!FFileHelper::SaveStringToFile(Message,*First))
        {
            Fail(TEXT("Could not write first leg of menu round trip"),4);
            return;
        }
        const bool bWasPaused=bPaused;
        HandleEscape();
        if(!Screen.StartMenuPrompt || !bPaused)
        {
            Fail(TEXT("Escape did not show and pause the return prompt"),4);
            return;
        }
        FKeyEvent Cancel(EKeys::Escape,FModifierKeysState(),0,false,0,0);
        Screen.StartMenuPrompt->OnKeyDown(Screen.StartMenuPrompt->GetCachedGeometry(),Cancel);
        if(Screen.StartMenuPrompt || bPaused!=bWasPaused || bReturnToStartPending)
        {
            Fail(TEXT("Cancel did not restore playback"),4);
            return;
        }
        HudActions->OpenStartMenu();
        if(!Screen.StartMenuPrompt)
        {
            Fail(TEXT("Bottom menu action did not show the prompt"),4);
            return;
        }
        FKeyEvent Confirm(EKeys::Enter,FModifierKeysState(),0,false,0,0);
        Screen.StartMenuPrompt->OnKeyDown(Screen.StartMenuPrompt->GetCachedGeometry(),Confirm);
        if(!bReturnToStartPending)
        {
            Fail(TEXT("Confirm did not queue a return to the start menu"),4);
            return;
        }
        Run.StartMenuTestLaps=0;
        return;
    }
	const bool bWritten = StartMenuReportPath.IsEmpty() || FFileHelper::SaveStringToFile(Message, *StartMenuReportPath);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Message);
	RaceAudio.Save();
	Run.StartMenuTestLaps = 0;
	Phase = ERacePhase::Done;
	ShutdownWorker();
	FPlatformMisc::RequestExitWithStatus(false, bPass && bWritten ? 0 : 4);
}

void ARaceSpectatorGameMode::StartRace(uint32 MenuLaps)
{
	FRacePlan Plan;
	if (!DecideRace(MenuLaps, Plan) || !ReadScript() || !ReadReportOptions() || !LoadSimulation()) return;
	FSimRaceInputs Inputs;
	if (!FillRaceInputs(Plan, Inputs) || !ReadRaceFiles(Inputs)) return;
	if (!PrepareCars(Inputs.SpecJson, Plan.Mixed)) return;
	ResetFacts();
	ResetViews();
	if (RunSelfTests()) return;
	ResetIncidents();
	ResetReplayNotes();
	ResetAirTime();
	if (Run.bUseDirector && !SetupTrackAndRigs())
	{
		return; // Fail() already called
	}
	if (Run.bUseDirector) { HeatShimmer.Bind(GetWorld(), Track, Run.bRaceRain); }

	StartRaceAudio(MenuLaps);
	if (!StartWorker(MoveTemp(Inputs))) return;
	SaveLastRaceSetup(Plan);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP start preset=%u mixed=%u follow_gap=%u laps=%u seed=%llu arm=%u run_s=%.1f preroll_s=%.1f max_frames=%lld frame_bytes=%d cg_height_m=%.3f car_actor_groups=%d camera=%s"),
		Plan.Preset, Plan.Mixed, Plan.FollowGap, Plan.Laps, Run.Seed, Run.bRoadRace ? SIM_ARM_NONE : RaceArm, Run.RunSeconds, Run.PrerollSeconds, Recording->MaxFrames(), static_cast<int32>(sizeof(FSimFrame)),
		Run.CgHeightM, NumCarGroups, Camera ? *Camera->GetName() : TEXT("none"));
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
    if (Run.bRaceRain) RainStreaks = RaceRain::Configure(this);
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
		ScriptText.ParseIntoArray(Script, TEXT(";"), true);
		Run.bScripted = Script.Num() > 0;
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
        DisplayProbe=FSceneViewExtensions::NewExtension<FRaceDisplayProbe>();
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
	bInstantReplayEnabled = !FSimAppOptions::Get().bNoInstantReplay
		&& ((!Run.bScripted && Run.RunSeconds <= 0.0) || bReplayProbe);
	bIncidentReplay = !FSimAppOptions::Get().bNoIncidentReplay;
	bReplayHold = !FSimAppOptions::Get().bNoReplayHold;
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
	bRigSight = !FSimAppOptions::Get().bNoRigSight;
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
    FfiDllHandle=ProcessFfiDll;
	if (!FfiDllHandle)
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
            FPlatformProcess::GetDllExport(FfiDllHandle,TEXT("sim_race_surfaces")));
        Inputs.ReadBrakeSlip=reinterpret_cast<decltype(Inputs.ReadBrakeSlip)>(
            FPlatformProcess::GetDllExport(FfiDllHandle,TEXT("sim_race_wheel_brake_slip")));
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
        BuildGarageSlots();
        Run.DriveSlot = GarageSlots.IsValidIndex(Run.GarageStartIndex) ? GarageSlots[Run.GarageStartIndex] : 0;
        // Keep the garage road test drive at its existing five laps; the others may run without a finish.
        Inputs.Setup.total_laps = Run.bRoadRace ? 5u : SIM_LAPS_UNLIMITED;
        Inputs.bPlayerDrive = true;
        Inputs.PlayerCar = static_cast<uint32>(Run.DriveSlot);
        Run.PrerollSeconds = 0.0; // the start sequence is part of the drive
    }
    if (Run.bRaceRain)
    {
        Inputs.CreateWetRace = reinterpret_cast<decltype(Inputs.CreateWetRace)>(
            FPlatformProcess::GetDllExport(FfiDllHandle, TEXT("sim_race_create_with_weather")));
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
            FPlatformProcess::GetDllExport(FfiDllHandle, TEXT("sim_race_enable_contact_consequence")));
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
	if (!Wheels) { Wheels = MakeUnique<FWheelPlayback>(); }
	ReadCarHeights(SpecJson);
	if (!BindCarModels()) return false;
	BindCarEffects();
	if ((Mixed==2 || Mixed==3 || Run.bRoadRace) && !ReadModelProfiles(Mixed)) return false;
	BindRenderParts();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP wheel parts=%d hub_offset_cm=%.2f"),
		Wheels->Parts.Num(), Wheels->HubOffsetCm);
	return true;
}

/** Centre of gravity and hub offset of the class's own specification. */
void ARaceSpectatorGameMode::ReadCarHeights(const std::string& SpecJson)
{
	FWheelPlayback& WheelPlayback = *Wheels;
	TSharedPtr<FJsonObject> Spec;
	const TSharedRef<TJsonReader<>> Reader = TJsonReaderFactory<>::Create(UTF8_TO_TCHAR(SpecJson.c_str()));
	const TSharedPtr<FJsonObject>* Mass = nullptr;
	if (FJsonSerializer::Deserialize(Reader, Spec) && Spec.IsValid() && Spec->TryGetObjectField(TEXT("mass"), Mass))
	{
		(*Mass)->TryGetNumberField(TEXT("cg_height"), Run.CgHeightM);
		const TSharedPtr<FJsonObject>* Dimensions = nullptr;
		double WheelbaseM = 0.0;
		double FrontDistribution = 0.5;
		if (Spec->TryGetObjectField(TEXT("dimensions"), Dimensions)
			&& (*Dimensions)->TryGetNumberField(TEXT("wheelbase"), WheelbaseM)
			&& (*Mass)->TryGetNumberField(TEXT("distribution_front"), FrontDistribution))
		{
			// Sim hubs are measured from the CG. The meshes put the axles at +/- half the wheelbase.
			WheelPlayback.HubOffsetCm = (FrontDistribution - 0.5) * WheelbaseM * 100.0;
		}
	}
}

bool ARaceSpectatorGameMode::BindCarModels()
{
	FWheelPlayback& WheelPlayback = *Wheels;
	FindCarActors();
    // The cooked level contains one GT3 group per grid slot. Suppress all of
    // those meshes before painting and binding any articulated Formula parts.
    if (Run.bFormulaRace || Run.bRoadRace)
    {
        for (auto& Group : CarActors)
        {
            for (auto& Weak : Group) if (auto* Old=Weak.Get()) Old->SetActorHiddenInGame(true);
            Group.Reset();
        }
    }
	for (const auto& Group : CarActors)
	{
		BindWheelParts(Group, WheelPlayback);
	}
	ApplyLiveries();
	if (Run.bFormulaRace)
    {
        if (!FormulaGrid.Bind(GetWorld(), Screen.HudModel->CarColors))
        {
            Fail(TEXT("Could not assemble Formula grid"),3);
            return false;
        }
    }
    else if (Run.bRoadRace)
    {
        uint32 RoadFamiliesInField=0;
        for(int32 Slot=0;Slot<SimMaxCars;++Slot)
        {
            const int32 Family=RoadSportRoster::FamilyBySlot(Slot);
            if(!RoadSportRoster::IsFamily(Family))
            { Fail(TEXT("Road Sport grid contains an unknown vehicle family"),3); return false; }
            RoadFamiliesInField|=1u<<Family;
        }
        if(RoadFamiliesInField!=((1u<<RoadSportRoster::FamilyCount)-1))
        { Fail(TEXT("Road Sport roster does not match the installed simulation"),3); return false; }
        if (!RoadGrid.Bind(GetWorld(),Screen.HudModel->CarColors,Run.bRaceRain))
        {
            Fail(TEXT("Could not assemble the Road Sport grid"),3);
            return false;
        }
    }
    else GT3Effects.Bind(GetWorld(),CarActors,&Track);
	return true;
}

void ARaceSpectatorGameMode::BindCarEffects()
{
    if ((Run.bFormulaRace || Run.bRoadRace) && CourseLook::ClassTyreMarks())
    {
        // Wide slicks at the back of a Formula car; narrower treaded tyres, and no marbles, on road cars.
        FTyreMarkStyle Marks;
        if (Run.bFormulaRace) { Marks.FrontM=.29f; Marks.RearM=.38f; }
        else { Marks.FrontM=.24f; Marks.RearM=.28f; Marks.bMarbles=false; }
        ClassMarks.Bind(GetWorld(),{},&Track,Marks);
    }
    {
        const ECourseCar Kind=Run.bFormulaRace ? ECourseCar::Formula : Run.bRoadRace ? ECourseCar::Road : ECourseCar::GT3;
        CourseSmoke.Bind(GetWorld(),Kind,Run.bCmdVenueWalls,Run.bRaceRain,VenueMotion::WindDirection(Run.Seed));
        ImpactFx.SetClass(Kind);
    }
    if (!Run.bRaceRain && (!CourseSmoke.IsBound() || !CourseLook::LockSmoke())) BrakeLockSmoke.Bind(this);
	if (!CourseSmoke.IsBound() || !CourseLook::Dust()) { RaceDust.Bind(GetWorld(), Run.bCmdVenueWalls); }
	YellowFlags.Bind(GetWorld(),Track);
	{
		TArray<FRaceImpactFx::FWheelDisc> Hot;
		TArray<FGT3Effects::FPipe> Pipes;
		if (Run.bFormulaRace) { HotParts::Formula(FormulaGrid, Hot, Pipes); }
		else if (Run.bRoadRace) { HotParts::Road(RoadGrid, Hot, Pipes); }
		ImpactFx.Bind(this, CarActors, Hot);
		if (!Pipes.IsEmpty() && CourseLook::ClassExhaust()) { GT3Effects.BindPipes(Pipes); }
	}
	LensDrops.Bind(this, Run.bRaceRain);
    if (!Run.bFormulaRace && !Run.bRoadRace) GT3Cockpit.Bind(GetWorld(),CarActors,Track);
    if (Run.bRaceRain) WetVisuals.Bind(this,CarActors,!Run.bFormulaRace && !Run.bRoadRace,Run.bRoadRace?&RoadGrid:nullptr);
}

/** Wheelbase, height, balance and rev limit of each model, and which car has which. */
bool ARaceSpectatorGameMode::ReadModelProfiles(uint32 Mixed)
{
	const FString Assets = SimAssetsDir();
	FWheelPlayback& WheelPlayback = *Wheels;
    static constexpr const TCHAR* Files[]={TEXT("crest"),TEXT("flare"),TEXT("ridge"),TEXT("mesa"),TEXT("ion")};
    static_assert(RoadSportRoster::FamilyCount<=UE_ARRAY_COUNT(WheelPlayback.Style));
    const int32 ProfileCount=Run.bRoadRace ? RoadSportRoster::FamilyCount : Mixed==3 ? 5 : 3;
    for(int32 S=0;S<ProfileCount;++S)
    {
        FString Json;
        TSharedPtr<FJsonObject> Model;
        const TSharedPtr<FJsonObject>* D=nullptr;
        const TSharedPtr<FJsonObject>* M=nullptr;
        const TSharedPtr<FJsonObject>* E=nullptr;
        auto& P=WheelPlayback.Style[S];
        if(!FFileHelper::LoadFileToString(Json,*(Assets/(Run.bRoadRace ? FString::Printf(TEXT("vehicles/%s.spec.json"),RoadSportRoster::SpecNames[S]) :
                FString::Printf(TEXT("vehicles/gt3_%s.spec.json"),Files[S])))) ||
            !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json),Model) || !Model.IsValid() ||
            !Model->TryGetObjectField(TEXT("dimensions"),D) || !Model->TryGetObjectField(TEXT("mass"),M) ||
            !Model->TryGetObjectField(TEXT("engine"),E) ||
            !(*D)->TryGetNumberField(TEXT("wheelbase"),P.Wheelbase) || P.Wheelbase<2.4 || P.Wheelbase>3.0 ||
            !(*M)->TryGetNumberField(TEXT("cg_height"),P.CgHeight) ||
            !(*M)->TryGetNumberField(TEXT("distribution_front"),P.Distribution) ||
            !(*E)->TryGetNumberField(TEXT("limiter_rpm"),P.Limiter))
        { Fail(TEXT("Missing or invalid vehicle body / physics profile"),3); return false; }
    }
    for(int32 C=0;C<SimMaxCars;++C)
    {
        const int32 S=Run.bRoadRace ? RoadSportRoster::FamilyBySlot(C) : GT3Cockpit.BodyStyle(C);
        static constexpr int32 Expanded[]={0,1,2,3,4,2};
        if(!Run.bRoadRace && (S!=(Mixed==3 ? Expanded[C%6] : C%3) || !CarActors.IsValidIndex(C)))
        { Fail(TEXT("Cooked GT3 body order does not match simulation field"),3); return false; }
        WheelPlayback.CarStyle[C]=S;
        const auto& P=WheelPlayback.Style[S];
        if(Run.bRoadRace) continue;
        GT3Cockpit.SetTachLimit(C,P.Limiter);
        for(const auto& Weak:CarActors[C])
            if(AActor* Part=Weak.Get(); Part && !WheelPlayback.Parts.Contains(Weak))
            {
                FVector Scale=Part->GetActorScale3D();
                Scale.X*=P.Wheelbase/2.75;
                Part->SetActorScale3D(Scale);
            }
    }
    WheelPlayback.bModelledGT3=!Run.bRoadRace;
	return true;
}

void ARaceSpectatorGameMode::BindRenderParts()
{
	FWheelPlayback& WheelPlayback = *Wheels;
	// SimCar actors only display frames recorded by the solver. Moving their
	// decorative meshes through Unreal's collision and overlap path duplicates
	// work and can block the game thread on physics. Bind once and retain the
	// original wheel pivot, so no map lookup is needed while playing.
	for (int32 C = 0; C < CarActors.Num(); ++C)
	{
		auto& RenderParts = WheelPlayback.RenderParts[C];
		RenderParts.Reserve(CarActors[C].Num());
		for (const TWeakObjectPtr<AActor>& Weak : CarActors[C])
		{
			FRenderPartBinding& Binding = RenderParts.AddDefaulted_GetRef();
			Binding.Actor = Weak;
			if (const auto* Wheel = WheelPlayback.Parts.Find(Weak)) { Binding.Wheel = *Wheel; }
			auto* Actor = Cast<AStaticMeshActor>(Weak.Get());
			auto* Visual = Actor ? Actor->GetStaticMeshComponent() : nullptr;
			if (Visual && Actor->GetRootComponent() == Visual && !Visual->GetAttachParent()
				&& Visual->GetMobility() == EComponentMobility::Movable && !Visual->IsSimulatingPhysics())
			{
				Binding.Visual = Visual;
				Visual->SetGenerateOverlapEvents(false);
				Visual->SetCanEverAffectNavigation(false);
				Visual->SetCollisionEnabled(ECollisionEnabled::NoCollision);
			}
		}
	}
}

void ARaceSpectatorGameMode::ResetFacts()
{
	FlagFrame.Init(-1, SimMaxCars);
	FlagLaps.Init(0, SimMaxCars);
	LapsAtFinish.Init(0, SimMaxCars);
	// Lap/sector scan state (rebuilt from the recording by ScanLaps).
	LapScanFrame = 0;
	for (int32 C = 0; C < SimMaxCars; ++C)
	{
		LapHist[C].Empty();
		SectorEvents[C].Empty();
		PrevLastLap[C] = 0.f;
		bPrevLapInit[C] = false;
		SecU[C] = SecPrevRaw[C] = SecNextBoundU[C] = 0.0;
		SecNextIdx[C] = SecCur[C] = 0;
		SecBoundFrame[C] = -1;
		SecInit[C] = false;
		SecHonest[C] = false;
	}
	LapSectorBounds.Reset();
	LapSectorSfIdx = INDEX_NONE;
	LapSectorCount = 0;
}

void ARaceSpectatorGameMode::ResetViews()
{
	bFreeCam = false;
	bPipEnabled = FSimAppOptions::Get().bPip;
	PipLastFrame = -1;
	PipLastCar = INDEX_NONE;
	HeliPhase = 0.0;
	for (TActorIterator<ACineCameraActor> It(GetWorld()); It; ++It)
	{
		Camera = *It;
		break;
	}
	Run.bUseDirector = !FSimAppOptions::Get().bNoDirector;
	{
		Director = MakeUnique<FRaceDirectorV1>();
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_version=v1"));
	}
}

/** The checks that need a prepared race. True: one was asked for and the app is ending. */
bool ARaceSpectatorGameMode::RunSelfTests()
{
	if (FSimAppOptions::Get().bDirectorTest)
	{
		int32 Failed = 0;
		FString Result;
		for (const TPair<FString, bool>& T : RunDirectorSelfTest())
		{
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_test name=%s pass=%d"), *T.Key, T.Value ? 1 : 0);
			Failed += T.Value ? 0 : 1;
			if (!Reports.BroadcastReportPath.IsEmpty()) Result += FString::Printf(TEXT("%s=%d\n"), *T.Key, int32(T.Value));
		}
		if (!Reports.BroadcastReportPath.IsEmpty()) FFileHelper::SaveStringToFile(Result, *Reports.BroadcastReportPath);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_test failed=%d"), Failed);
		FPlatformMisc::RequestExitWithStatus(false, Failed == 0 ? 0 : 4);
		return true;
	}
    if (FSimAppOptions::Get().bVenueSightTest)
    {
        const bool bPassed = FVenueScene::RunSightTest();
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP scenery sight test pass=%d"), bPassed ? 1 : 0);
        FPlatformMisc::RequestExitWithStatus(false, bPassed ? 0 : 4);
        return true;
    }
    if (FSimAppOptions::Get().bFacilityTest)
    {
        FPlatformMisc::RequestExitWithStatus(false, FVenueFacilities::RunSelfTest() ? 0 : 4);
        return true;
    }
    if (FSimAppOptions::Get().bRoadDetailTest)
    {
        FPlatformMisc::RequestExitWithStatus(false, RunVenueRoadDetailTest() ? 0 : 4);
        return true;
    }
	if (FSimAppOptions::Get().bFieldFinishTest)
	{
		FString Report;
		const bool bPass=FFieldFinish::SelfTest();
		if (!(Report = Reports.CmdRaceReportPath).IsEmpty())
		{
			FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Report);
		}
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return true;
	}
	return false;
}

void ARaceSpectatorGameMode::ResetIncidents()
{
	OffRun.Init(0, SimMaxCars);
	LastIncident.Init(INDEX_NONE, SimMaxCars);
	IncidentOpen.Init(false, SimMaxCars);
	IncidentNoted.Init(0, SimMaxCars);
	IncidentNotes.Reset();
	ContactNoted.Reset();
	YellowNoted = 0;
	LastRunState.Init(SIM_RUN_RUNNING, SimMaxCars);
	SlowRun.Init(0, SimMaxCars);
	RefLastBin.Init(INDEX_NONE, SimMaxCars);
}

void ARaceSpectatorGameMode::StartRaceAudio(uint32 MenuLaps)
{
    TArray<int32> SoundStyles;
    for(int32 C=0;C<SimMaxCars;++C)
        SoundStyles.Add(Run.bRoadRace ? RoadSportRoster::FamilyBySlot(C) : Run.bFormulaRace ? (C/2)%5 : GT3Cockpit.BodyStyle(C));
    // This race's drivers are drawn from the common-name pool by the race seed (display only;
    // the sim never sees them). Set before the audio cast (surname callouts) and the HUD draw.
    // In a series they are drawn once for all its races.
    RaceRoster::SetSeed(BeginSeriesRace(MenuLaps!=0));
    RaceAudio.Init(this,Track,SimAssetsDir(),SoundStyles,Run.Seed,Run.bFormulaRace,Run.bRoadRace);
    PitComparison.Reset();
    PitCompareView={};
    LastPitCompareKey=LastPitSpokenKey=-1;
    FSimAppOptions::Get().PitCompareReport.Read(Reports.PitCompareReport);
}

bool ARaceSpectatorGameMode::StartWorker(FSimRaceInputs&& Inputs)
{
	// A whole race must fit: about 70-85 s a lap here, so 120 s a lap plus 5 minutes for the field
	// to finish. Chunks are allocated as they fill, so a large capacity costs nothing until used.
	const double RaceSeconds = FMath::Max(MaxRaceSeconds, 120.0 * (Run.TotalLaps + GridLineCrossings) + 300.0);
	const double RecordSeconds = Run.RunSeconds > 0.0 ? Run.RunSeconds + Run.PrerollSeconds + 5.0 : RaceSeconds;
	Recording = MakeUnique<FSimRecording>(static_cast<int64>(RecordSeconds * SimFrameHz) + 1);
	Worker = MakeUnique<FSimWorker>(MoveTemp(Inputs), *Recording);
	if (!Worker->Start())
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

void ARaceSpectatorGameMode::FindCarActors()
{
	CarActors.SetNum(SimMaxCars);
	CarTransforms.SetNum(SimMaxCars);
	for (TActorIterator<AActor> It(GetWorld()); It; ++It)
	{
		for (const FName& Tag : It->Tags)
		{
			const FString S = Tag.ToString();
			if (S.StartsWith(TEXT("SimCar_")))
			{
				const int32 Idx = FCString::Atoi(*S.Mid(7));
				if (Idx >= 0 && Idx < SimMaxCars)
				{
					CarActors[Idx].Add(*It);
				}
				break;
			}
		}
	}
	NumCarGroups = 0;
	for (const auto& G : CarActors) { NumCarGroups += G.Num() > 0 ? 1 : 0; }
}

void ARaceSpectatorGameMode::ApplyLiveries()
{
	if (Run.bRaceRain)
	{
		// Beaded water on the exterior of every canopy. The material reads RainWet; a dry race
		// keeps the shared asset untouched. Cockpit glass drops and wipers are a separate layer.
		int32 Wetted = 0;
		for (const TArray<TWeakObjectPtr<AActor>>& Parts : CarActors)
		{
			for (const TWeakObjectPtr<AActor>& Weak : Parts)
			{
				const AStaticMeshActor* Actor = Cast<AStaticMeshActor>(Weak.Get());
				UStaticMeshComponent* Comp = Actor ? Actor->GetStaticMeshComponent() : nullptr;
				const UStaticMesh* Mesh = Comp ? Comp->GetStaticMesh() : nullptr;
				if (!Mesh || Mesh->GetFName() != TEXT("glass"))
				{
					continue;
				}
				const TArray<FStaticMaterial>& Slots = Mesh->GetStaticMaterials();
				for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
				{
					UMaterialInterface* Glass = Slots[Slot].MaterialSlotName == TEXT("M_Glass") ? Comp->GetMaterial(Slot) : nullptr;
					if (!Glass)
					{
						continue;
					}
					UMaterialInstanceDynamic* Mid = UMaterialInstanceDynamic::Create(Glass, Comp);
					Mid->SetScalarParameterValue(TEXT("RainWet"), 1.f);
					Comp->SetMaterial(Slot, Mid);
					++Wetted;
				}
			}
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP wet glass slots=%d"), Wetted);
	}
	if (FSimAppOptions::Get().bNoLivery)
	{
		return;
	}
	Screen.HudModel->CarColors.Init(FLinearColor::Transparent, SimMaxCars);
	UMaterialInterface* NumberPaint = nullptr;
	{
		NumberPaint = LoadObject<UMaterialInterface>(nullptr,
			TEXT("/Game/Spike/Materials/M_RaceNumberV2.M_RaceNumberV2"), nullptr, LOAD_NoWarn);
	}
	if (!NumberPaint)
	{
		NumberPaint = LoadObject<UMaterialInterface>(nullptr,
			TEXT("/Game/Spike/Materials/M_RaceNumber.M_RaceNumber"), nullptr, LOAD_NoWarn);
	}
	UE_LOG(LogTemp, Display, TEXT("[Livery] registration panel material: %s"), *GetNameSafe(NumberPaint));
	int32 Painted = 0;
	int32 Numbered = 0;
	for (int32 Car = 0; Car < CarActors.Num(); ++Car)
	{
		const FLivery& L = Liveries[Car % UE_ARRAY_COUNT(Liveries)];
		const FLinearColor Body = FLinearColor::FromSRGBColor(L.Body);
		const FLinearColor Accent = FLinearColor::FromSRGBColor(L.Accent);
		Screen.HudModel->CarColors[Car] = Body;
		for (const TWeakObjectPtr<AActor>& Weak : CarActors[Car])
		{
			const AStaticMeshActor* Actor = Cast<AStaticMeshActor>(Weak.Get());
			UStaticMeshComponent* Comp = Actor ? Actor->GetStaticMeshComponent() : nullptr;
			const UStaticMesh* Mesh = Comp ? Comp->GetStaticMesh() : nullptr;
			if (!Mesh)
			{
				continue;
			}
			const TArray<FStaticMaterial>& Slots = Mesh->GetStaticMaterials();
			const bool bNumberBody = NumberPaint && Mesh->GetFName() == TEXT("body")
				&& Slots.ContainsByPredicate([](const FStaticMaterial& Slot)
				{
					return Slot.MaterialSlotName == TEXT("M_GridAccent");
				});
			for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
			{
				const FName Name = Slots[Slot].MaterialSlotName;
				const bool bBody = Name == TEXT("M_Body");
				if (!bBody && Name != TEXT("M_GridAccent"))
				{
					continue;
				}
				UMaterialInterface* Base = Comp->GetMaterial(Slot);
				if (!Base)
				{
					continue;
				}
				UMaterialInstanceDynamic* Mid = UMaterialInstanceDynamic::Create(bNumberBody ? NumberPaint : Base, Comp);
				Mid->SetVectorParameterValue(LiveryParam, bBody ? Body : Accent);
				// Suppress the grazing-angle Fresnel term on paint too: the
				// long-lens trackside camera blew out to white at distance
				// (docs/vehicle-visual-upgrade.md 3.1). No-op if the parent
				// glTF material has no SpecularFactor parameter.
				Mid->SetScalarParameterValue(TEXT("SpecularFactor"), 0.05f);
				if (bNumberBody)
				{
					CopyPaintScalar(*Base, *Mid, TEXT("MetallicFactor"), bBody ? 0.30f : 0.0f);
					CopyPaintScalar(*Base, *Mid, TEXT("RoughnessFactor"), bBody ? 0.29f : 0.31f);
					CopyPaintScalar(*Base, *Mid, TEXT("ClearCoatFactor"), bBody ? 0.45f : 0.40f);
					// Keep the paint glossy without reflecting road edges as stepped white stripes.
                    Mid->SetScalarParameterValue(TEXT("ClearCoatRoughnessFactor"), 0.18f);
					Mid->SetScalarParameterValue(TEXT("LiveryNumber"), Car + 1);
					Mid->SetVectorParameterValue(TEXT("LiveryTrim"), Accent);
					Mid->SetScalarParameterValue(TEXT("RainWet"), Run.bRaceRain ? 1.f : 0.f);
					Numbered += bBody ? 1 : 0;
				}
				Comp->SetMaterial(Slot, Mid);
				++Painted;
			}
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP liveries slots=%d numbered=%d"), Painted, Numbered);
}

void ARaceSpectatorGameMode::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
	TickGarageLoading();
	if (TickGarageReload() || TickReturnToStart()) return;
	RefreshDisplayRenderScale();
	if (bWaitingForRaceChoice)
	{
		uint32 Laps = 0;
		const ERaceMenuStep Step = TickStartMenu(Laps);
		if (Step == ERaceMenuStep::StartRace) StartRace(Laps);
		else if (Step == ERaceMenuStep::Open) TickMenuTests();
		return;
	}
	if (BroadcastIntroPendingLaps)
	{
		const uint32 Laps = TakeIntroLaps();
		if (!Laps) return;
		StartRace(Laps);
		if (Screen.BroadcastIntro && Worker) TraceBroadcastIntro(TEXT("worker"));
	}
	if (Phase == ERacePhase::Done || !Worker) return;
	if (Worker->HasFailed())
	{
		Fail(FString::Printf(TEXT("worker: %s"), *Worker->GetError()), 3);
		return;
	}
	TakeViewTarget();
	if (!Screen.Hud && !Run.bNoHud && !Screen.BroadcastIntro)
	{
		CreateHud();
		BindKeys();
	}
	if (Screen.Hud) TickControlsAutoHide();
	CheckCockpitMouse();
	if (TickMenuTestReport()) return;
	if (Phase == ERacePhase::Preroll)
	{
		TickPreroll();
		return;
	}

	FRaceFrameTimer Timer(Reports.AddFrameStats());
	FRaceFrameRow* const Perf = Timer.Row;
	AdvanceClock(DeltaSeconds);
	RefreshPasses();
	ScanFlags();
	ScanLaps();
	if (Run.bUseDirector) ScanIncidents();
	if (Perf) NoteScan(Timer);
	UpdatePitCompare();
	const bool bWasReplay = InstantReplay.OnAir().IsSet();
	TickReplay(DeltaSeconds, bWasReplay);
	const auto& Insert = InstantReplay.OnAir();
	const bool bReplay = Insert.IsSet();
	const double PictureSeconds = bReplay ? Insert->Video : PlaySeconds;
	// What moves by itself (venue, rain, haze) runs through the time before the race on the show's clock.
	const double MotionSeconds = GridShow < 0.0 ? GridShow : PictureSeconds;
	IsolatePhotoCar();
	ApplyPlayback(PictureSeconds);
	if (Perf) Timer.Mark(Perf->Parts);
	const FRaceShotMark Before = ShotMark();
	MoveCamera(DeltaSeconds, bReplay, bWasReplay);
	UpdatePipPicture(OnboardWindowCar());
	ReportLiveCamera(MotionSeconds, DeltaSeconds, bReplay);
	if (Perf) NoteShot(Timer, Before);
	// Every picture effect samples the same frame and camera, including while
	// a broadcast insert runs behind the live HUD clock.
	const FPictureMoment Picture = DescribePicture(PictureSeconds, MotionSeconds);
	if (Picture.View && Picture.Frame >= 0) UpdateEffects(Picture);
	UpdateVenueScreens(PictureSeconds);
	if (Perf) Timer.Mark(Perf->Effects);
	if (Picture.View && Recording) UpdateSound(Picture, DeltaSeconds);
	if (Perf) Timer.Mark(Perf->Audio);
	if (PitCompareView.Stage!=FPitComparison::EStage::Off)
	{
		ReportPitCompare();
		SpeakPitCompare(bReplay);
	}
	UpdateHud();
	if (Perf) Timer.Mark(Perf->HUD);

	if (Run.bScripted) RunScript(DeltaSeconds);
	else if (Run.RunSeconds > 0.0 && PlaySeconds >= Run.RunSeconds - 1e-9) FinishRun();
}

void ARaceSpectatorGameMode::TickGarageLoading()
{
    if (Run.bGarage && !Run.GaragePhotoCamera.bEnabled)
    {
        if (!Screen.LoadingOverlay.IsValid() && LoadingShownFrames == 0 && !Screen.GarageOverlay.IsValid()) { ShowLoading(Run.bTestDrive ? TEXT("Test drive") : TEXT("Garage")); LoadingHoldFrames = 3; }
        if (Screen.LoadingOverlay.IsValid() && Screen.GarageOverlay.IsValid() && GarageReloadOptions.IsEmpty()
            && Recording && Recording->NumPublished() > 0 && ++LoadingShownFrames > 20)
        {
            HideLoading();
            LoadingShownFrames = -1; // done: never show again in this world
        }
    }
}

/** Another garage class or the test drive was asked for. True: this world is about to be replaced. */
bool ARaceSpectatorGameMode::TickGarageReload()
{
	if (GarageReloadOptions.IsEmpty()) return false;
    // Draw the loading card first: the level load below blocks, and the last drawn frame stays up.
    if (!Screen.LoadingOverlay.IsValid())
    {
        ShowLoading(Run.bTestDrive || GarageReloadOptions.Contains(TEXT("TestDrive=1")) ? TEXT("Test drive") : TEXT("Garage"));
        LoadingHoldFrames = 3;
        return true;
    }
    if (LoadingHoldFrames > 0) { --LoadingHoldFrames; return true; }
    const FString Options=TakeGarageReload();
    const FString Map=UGameplayStatics::GetCurrentLevelName(this,true);
    if(!Map.IsEmpty())
    {
        RaceAudio.SaveSettings();
        UGameplayStatics::OpenLevel(this,FName(*Map),true,Options);
    }
    return true;
}

/** True: the viewer goes back to the start menu and this world is about to be replaced. */
bool ARaceSpectatorGameMode::TickReturnToStart()
{
	if (!bReturnToStartPending) return false;
    bReturnToStartPending=false;
    const FString Map=UGameplayStatics::GetCurrentLevelName(this,true);
    if(Map.IsEmpty())
    {
        CloseStartMenuPrompt(true);
        return true;
    }
    RaceAudio.SaveSettings();
    // Non-seamless travel gives the next race a new world, worker, replay and widget tree.
    // EndPlay releases the current recording, render actors and input before the new menu.
    UGameplayStatics::OpenLevel(this,FName(*Map),true,TEXT("SpectatorMenuReturned=1"));
    return true;
}

/** The laps of the race waiting behind the opening card, or 0 while the card is not on screen yet. */
uint32 ARaceSpectatorGameMode::TakeIntroLaps()
{
	// Give Slate a render opportunity before synchronous map preparation. A
	// minimized or unattached window must not wait indefinitely for a paint.
	if (!Screen.BroadcastIntro->HasPainted() && GFrameCounter <= BroadcastIntroQueuedFrame) return 0;
	const uint32 Laps = BroadcastIntroPendingLaps;
	BroadcastIntroPendingLaps = 0;
	TraceBroadcastIntro(TEXT("setup"));
	return Laps;
}

void ARaceSpectatorGameMode::TakeViewTarget()
{
	if (!bViewTargetSet && Camera)
	{
		if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
		{
			PC->SetViewTarget(Run.bUseDirector && AppCam ? AppCam.Get() : Camera.Get());
			CameraRot = CameraHomeRot = Camera->GetActorRotation();
			if (UCineCameraComponent* Cine = Camera->GetCineCameraComponent())
			{
				CameraHomeFocal = Cine->CurrentFocalLength;
				Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
			}
			bViewTargetSet = true;
		}
	}
}

/** Gives the mouse back when the window lost the capture. */
void ARaceSpectatorGameMode::CheckCockpitMouse()
{
    if(bCockpitMouseCaptured && !Run.bCmdRenderOffscreen &&
        FPlatformTime::Seconds()-CaptureStartedAt>.25)
    {
        const auto* VP=GetWorld()->GetGameViewport();
        if(!VP || !VP->Viewport || !VP->Viewport->HasMouseCapture() ||
            !FSlateApplication::Get().IsActive())
            SetCockpitMouseCapture(false);
    }
}

bool ARaceSpectatorGameMode::TickMenuTestReport()
{
	if (!(Run.StartMenuTestLaps && StartMenuHudCaptureAt > 0. && FPlatformTime::Seconds() - StartMenuHudCaptureAt > .5)) return false;
	ReportStartMenuTest();
	return true;
}

/** Waits until enough of the race is computed, with the opening card up, then starts playback. */
void ARaceSpectatorGameMode::TickPreroll()
{
	const int64 Published = Recording->NumPublished();
	const int64 Needed = static_cast<int64>(Run.PrerollSeconds * SimFrameHz) + 1;
	const int64 Target = FMath::Min(Needed, Recording->MaxFrames());
	if (Screen.BroadcastIntro) ShowPreroll(Published, Target);
	if (Published >= Target || (Worker->IsFinished() && Published > 0)) BeginPlayback(Published, Target);
}

void ARaceSpectatorGameMode::ShowPreroll(int64 Published, int64 Target)
{
	// Loading only prepares the card. The first Playing tick owns the grid call.
	Screen.BroadcastIntro->SetPrerollProgress(Published, Target);
	if (Published > 0)
	{
		const auto& GridFrame = Recording->Get(0);
		if (!bGridPreviewShown && GridFrame.ClassCount >= 5)
		{
			FString Line = FString::Printf(TEXT("FRONT ROW   #%u / #%u      WATCH   #%u  (P5)"),
				GridFrame.Classification[0]+1, GridFrame.Classification[1]+1, GridFrame.Classification[4]+1);
			if (RaceRoster::Enabled())
			{
				// Grid introduction (immersion idea 6): the first five on the grid by name, team and nation.
				for (int32 P = 0; P < 5; ++P)
					Line += FString::Printf(TEXT("\nP%d   %s"), P + 1, *RaceRoster::Introduce(int32(GridFrame.Classification[P])));
			}
			Screen.BroadcastIntro->SetGridLine(MoveTemp(Line));
			bGridPreviewShown = true;
			TraceBroadcastIntro(TEXT("grid_preview"), Published, Target);
			if (!Reports.BroadcastIntroCapturePath.IsEmpty())
				FScreenshotRequest::RequestScreenshot(Reports.BroadcastIntroCapturePath, true, false);
		}
	}
}

/** From the opening card (or the first recorded frame) to the first picture. The order matters. */
void ARaceSpectatorGameMode::BeginPlayback(int64 Published, int64 Target)
{
	StartPlayback();
	Reports.StartFrameClock();
	FIntPoint Size(0, 0);
	if (GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport)
	{
		Size = GEngine->GameViewport->Viewport->GetSizeXY();
	}
	static const IConsoleVariable* ScreenPct = IConsoleManager::Get().FindConsoleVariable(TEXT("r.ScreenPercentage"));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP playback start recorded_frames=%lld viewport=%dx%d screen_pct=%.1f"),
		Published, Size.X, Size.Y, ScreenPct ? ScreenPct->GetFloat() : -1.f);
	if (Run.bGarage) GarageBegin();
	if (Run.bGarage && Run.bTestDrive && Director) Director->SetManual(Run.DriveSlot, ECamKind::Chase, 0.);
    if (Run.bGarage && !Run.bTestDrive) ShowAt(GarageRestSeconds(Published));
	IsolatePhotoCar();
	ApplyPlayback(0.0);
    // The subject transform is first populated by the recorded grid pose.
    if (Run.GaragePhotoCamera.bEnabled) GarageSetStudio(true);
	if (WantsGridShow()) { BeginGridShow(); UpdateGridCamera(); }
	if (Screen.BroadcastIntro)
	{
		// Cut from the graphic to the actual stationary grid at frame zero,
		// never to an uninitialized view or to an already-running race.
		if (Run.bUseDirector && Director && AppCam && GridShow >= 0.0) UpdateDirector(0.f);
		if (!Screen.Hud && !Run.bNoHud) { CreateHud(); BindKeys(); }
		TraceBroadcastIntro(TEXT("live"), Published, Target);
		RemoveBroadcastIntro();
	}
	if (Run.StartMenuTestLaps) BeginMenuTestReport();
}

void ARaceSpectatorGameMode::BeginMenuTestReport()
{
	if (Run.bFormulaRace && Run.bUseDirector && Director && AppCam) UpdateDirector(0.f);
	UpdateHud();
	if (StartMenuHudCapturePath.IsEmpty()) ReportStartMenuTest();
	else
	{
		FScreenshotRequest::RequestScreenshot(StartMenuHudCapturePath, true, false);
		StartMenuHudCaptureAt = FPlatformTime::Seconds();
	}
}

void ARaceSpectatorGameMode::NoteScan(FRaceFrameTimer& Timer)
{
	Timer.Mark(Timer.Row->Scan);
	Timer.Row->RaceT = PlaySeconds; Timer.Row->Frame = static_cast<int32>(ShownFrame());
	Timer.Row->Published = static_cast<int32>(Recording->NumPublished());
	Timer.Row->bWaiting = bWaiting; Timer.Row->bPaused = bPaused;
}

/** The shown time follows the frame delta. */
void ARaceSpectatorGameMode::AdvanceClock(float DeltaSeconds)
{
	ClearWaiting();
	if (!bPaused) AdvancePicture((GridShow < 0.0 ? AdvanceGridShow(DeltaSeconds) : double(DeltaSeconds)) * Speed);
	HoldAtLiveEdge(Run.bTestDrive);
	if (Run.bTestDrive) TickDrive(DeltaSeconds);
}

/** Moves the replay on or off air; a change is a camera cut and a cut in the sound. */
void ARaceSpectatorGameMode::TickReplay(float DeltaSeconds, bool bWasReplay)
{
	NoteCameraCut(false);
	if (bInstantReplayEnabled) UpdateInstantReplay(DeltaSeconds);
	const bool bReplay = InstantReplay.OnAir().IsSet();
	if (bReplay == bWasReplay) return;
	NoteCameraCut(true);
	RaceAudio.ReplayCut(PlaySeconds);
	if (!bReplay) ForgetShot();
}

/** Exactly one camera moves per frame. */
void ARaceSpectatorGameMode::MoveCamera(float DeltaSeconds, bool bReplay, bool bWasReplay)
{
	if (bFreeCam)
	{
		RestDirector();
		BattlePip.Hide();
		UpdateFreeCamera(DeltaSeconds);
	}
	else if (GridShow < 0.0)
	{
		if (Run.VenueOverview.IsEmpty()) { UpdateGridCamera(); }
	}
	else if (Run.bUseDirector)
	{
		UpdateDirector(DeltaSeconds, bReplay);
		if (bReplay) AimInstantReplay(DeltaSeconds, !bWasReplay);
	}
	else
	{
		UpdateCamera(DeltaSeconds);
	}
}

FRaceShotMark ARaceSpectatorGameMode::ShotMark() const
{
	return {bHasAppliedShot, AppliedShot.StartT, AppliedShot.Cam, AppliedShot.Car, AppliedShot.Kind};
}

void ARaceSpectatorGameMode::NoteShot(FRaceFrameTimer& Timer, const FRaceShotMark& Before)
{
	Timer.Mark(Timer.Row->Director);
	if (!Run.bUseDirector || !bHasAppliedShot) return;
	Timer.Row->Camera = static_cast<int32>(AppliedShot.Kind); Timer.Row->Rig = AppliedShot.Cam; Timer.Row->Car = AppliedShot.Car;
	Timer.Row->bCut = !Before.bShot || Before.StartT != AppliedShot.StartT || Before.Rig != AppliedShot.Cam
		|| Before.Car != AppliedShot.Car || Before.Kind != AppliedShot.Kind;
}

void ARaceSpectatorGameMode::ReportLiveCamera(double MotionSeconds, float DeltaSeconds, bool bReplay)
{
	if (Reports.LiveCameraReportPath.IsEmpty() || !AppCam || Reports.LiveCameraSamples >= 54000) return;
	++Reports.LiveCameraSamples;
	const FVector P = AppCam->GetActorLocation();
	const FRotator R = AppCam->GetActorRotation();
	const auto* Lens = AppCam->GetCineCameraComponent();
	Reports.LiveCameraReportRows += FString::Printf(
		TEXT("%.6f,%.6f,%.6f,%d,%d,%d,%d,%d,%d,%d,%.4f,%.4f,%.4f,%.6f,%.6f,%.6f,%.5f\n"),
		PlaySeconds, MotionSeconds, DeltaSeconds, int32(bLiveCameraCut), int32(bReplay), int32(bWaiting),
		int32(bPaused), int32(AppliedShot.Kind), AppliedShot.Cam, AppliedShot.Car,
		P.X, P.Y, P.Z, R.Pitch, R.Yaw, R.Roll, Lens ? Lens->CurrentFocalLength : 0.);
}

/** The shown moment and what the shot is like, for the effects and the sound. */
FPictureMoment ARaceSpectatorGameMode::DescribePicture(double PictureSeconds, double MotionSeconds) const
{
	FPictureMoment P;
	P.Seconds = PictureSeconds;
	P.Motion = MotionSeconds;
	P.Frame = BroadcastPictureFrame(PictureSeconds, SimFrameHz, Recording->NumPublished());
	P.View = Run.bUseDirector && AppCam ? AppCam.Get() : Camera.Get();
	P.Focal = CamFocal;
	P.Rig = AppliedShot.Cam;
	P.FinishFrame = LeaderFinishFrame;
	P.bCloseUp = bCockpit || bInspect || bFreeCam
		|| (Run.VenueOverview.IsEmpty() && bHasAppliedShot && (AppliedShot.Kind == ECamKind::Onboard || AppliedShot.Kind == ECamKind::Chase));
	P.bTrackside = !bCockpit && !bInspect && !bFreeCam && GridShow >= 0.0 && Run.VenueOverview.IsEmpty()
		&& Run.bUseDirector && bHasAppliedShot && AppliedShot.Kind == ECamKind::Trackside;
	P.Cabin = bCockpit && !bInspect && Run.VenueOverview.IsEmpty() ? LastCabinCameraCar : INDEX_NONE;
	return P;
}

/** Exhaust heat, dust, smoke, haze, rain, brake smoke, flags, impacts: all from the same frame. */
void ARaceSpectatorGameMode::UpdateEffects(const FPictureMoment& P)
{
	const FVector Eye = P.View->GetActorLocation();
    if ((!Run.bFormulaRace && !Run.bRoadRace) || CourseLook::ClassExhaust()) GT3Effects.UpdateHeat(*Recording, P.Frame, P.Motion, CarTransforms, Eye);
    RaceDust.Update(*Recording, P.Frame, Track, Eye);
    CourseSmoke.Update(*Recording, P.Frame, Track, Eye);
    HeatShimmer.Update(P.Motion, P.Focal, P.bCloseUp);
    if (Run.bRaceRain)
    {
        if (const auto* Cine = Cast<ACineCameraActor>(P.View)) LensDrops.Update(Cine->GetCineCameraComponent(), P.Motion, P.Rig, P.bTrackside);
        for (const auto& Weak : WetPavingMaterials())
            if (auto* Paving = Weak.Get()) Paving->SetScalarParameterValue(TEXT("RainTime"), float(FMath::Fmod(P.Motion + 600.0, 600.0)));
    }
    if (Run.bRaceRain && RainStreaks.IsValid())
    {
        if (!WetVisuals.HasCabinGlass(P.Cabin) && !WetVisuals.HasAirRain())
            RaceRain::Draw(*RainStreaks.Get(), P.View->GetActorTransform(), P.Motion);
        else
            RainStreaks->Flush();
        WetVisuals.Draw(*Recording, P.Frame, P.Motion, P.View->GetActorTransform(), P.Cabin);
    }
    if (!Run.bRaceRain && BrakeLockSmoke.IsBound())
        BrakeLockSmoke.Update(*Recording, P.Frame, Eye);
    YellowFlags.Update(*Recording, P.Frame, P.FinishFrame, P.Seconds);
    ImpactFx.Update(*Recording, P.Frame, Eye);
}

void ARaceSpectatorGameMode::UpdateSound(const FPictureMoment& P, float DeltaSeconds)
{
	const auto& Insert = InstantReplay.OnAir();
	const bool bReplay = Insert.IsSet();
    const int32 CabinCar=bCockpit && !bInspect && Director && Run.VenueOverview.IsEmpty() ? Director->Shot().Car : INDEX_NONE;
	// Replay pictures and engine position share one clock; the live HUD uses PlaySeconds.
    const bool bOnAir=!bReplay && IsLiveBroadcastView();
    const bool bShown=bOnAir && bHasAppliedShot;
    RaceAudio.SetBroadcastContext(bShown ? TConstArrayView<FRaceAudioOnAir>(OnAirRing,OnAirRingSize) : TConstArrayView<FRaceAudioOnAir>(),
        bShown ? NewestOnAir : -1,IncidentNotes);
    UpdateSeries();
    RaceAudio.SetReplay(bReplay ? &*Insert : nullptr,PlaySeconds,bFinishReviewClip,InstantReplayBroke);
    RaceAudio.Update(*Recording,P.Seconds,DeltaSeconds,Speed,!bPaused && !bWaiting,
        P.View->GetActorTransform(),CabinCar,bReplay ? -1 : LeaderFinishFrame,
        bOnAir, Run.TotalLaps, PassCache, bGridPreviewShown && P.Seconds<.75 && GridShow>=0.0);
    if(GridShow<0.0)
    {
        double Since=0., Left=0.;
        const int32 Shown=GridShownCar(Since,Left);
        RaceAudio.UpdateGridShow(GridShow,GridShowLength(),Recording->Get(0),Run.TotalLaps,Shown,Since,Left);
    }
    // Screen match measurement: while a clip about a car plays, is that car in the picture?
    FRaceAudio::FSpeakingSubject Said;
    if(bOnAir && bHasAppliedShot && GridShow>=0.0 && RaceAudio.HasVoiceReport() && RaceAudio.SpeakingSubject(Said))
    {
        const auto Seen=[this](int32 Car)
        {
            return Car!=INDEX_NONE && (IsOnScreen(Car) || (AppliedShot.Kind==ECamKind::Onboard && AppliedShot.Car==Car));
        };
        RaceAudio.TraceVisibility(P.Frame,DeltaSeconds,Said,Seen(Said.Car),Seen(Said.Car2),
            AppliedShot.Car,AppliedShot.Car2,int32(AppliedShot.Kind));
    }
}

void ARaceSpectatorGameMode::UpdatePitCompare()
{
	PitCompareView = Run.TotalLaps==8 ? PitComparison.Update(*Recording,ShownFrame(),Track.Length)
		: FPitComparison::FView{};
}

void ARaceSpectatorGameMode::ReportPitCompare()
{
    const auto& V=PitCompareView;
    const auto K=V.Id*4+int64(V.Stage);
    if (!Reports.PitCompareReport.IsEmpty() && K!=LastPitCompareKey)
    {
        const FString Line=FString::Printf(TEXT("frame=%lld stage=%d a=%d b=%d before=%+.3f rejoin_m=%+.3f after=%+.3f both_m=%+.3f\n"),
            ShownFrame(),int32(V.Stage),V.A+1,V.B+1,V.Before,V.Rejoin,V.After,V.Both);
        FFileHelper::SaveStringToFile(Line,*Reports.PitCompareReport,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
            &IFileManager::Get(),FILEWRITE_Append);
        LastPitCompareKey=K;
    }
}

void ARaceSpectatorGameMode::SpeakPitCompare(bool bReplay)
{
	const auto& V=PitCompareView;
	const auto K=V.Id*4+int64(V.Stage);
    // No calls from an inspection or a skim through clips; the RaceAudio
    // commentary setting and cast still own the cadence and voice.
    if(K!=LastPitSpokenKey && !bReplay && !bPaused && !bWaiting && FMath::Abs(Speed-1.)<.05 &&
        IsLiveBroadcastView() &&
        V.Stage!=FPitComparison::EStage::Entry && AppliedShot.BroadcastFocus!=EBroadcastFocus::SideBySide &&
        // The result may be about the car that stopped later; the audio names only a car in the picture.
        (AppliedShot.Car==V.A || AppliedShot.Car2==V.A ||
            (V.Stage==FPitComparison::EStage::Result && (AppliedShot.Car==V.B || AppliedShot.Car2==V.B))) &&
        RaceAudio.CuePitComparison(V,ShownFrame()))
    { LastPitSpokenKey=K; }
}

void ARaceSpectatorGameMode::SetPaused(bool bPause)
{
	bPaused = bPause;
}

/** Moves the read position. Nothing is recomputed. */
void ARaceSpectatorGameMode::ShowAt(double Seconds)
{
	PlaySeconds = Seconds;
}

void ARaceSpectatorGameMode::SetGridClock(double Seconds)
{
	GridShow = Seconds;
}

void ARaceSpectatorGameMode::ShowBanner(const FString& Text, uint64 UntilTick)
{
	BannerText = Text;
	BannerUntilTick = UntilTick;
}

void ARaceSpectatorGameMode::StartPlayback()
{
	Phase = ERacePhase::Playing;
	PlaySeconds = 0.0;
}

void ARaceSpectatorGameMode::EndPlayback()
{
	Phase = ERacePhase::Done;
}

void ARaceSpectatorGameMode::ReleaseRecording()
{
	ShutdownWorker();
	Worker.Reset();
	Recording.Reset(); // after the join: nothing reads or writes it any more
}

void ARaceSpectatorGameMode::AdvancePicture(double RaceSeconds)
{
	PlaySeconds += RaceSeconds;
}

/** The shown time never passes the computed edge (LIVE). */
void ARaceSpectatorGameMode::HoldAtLiveEdge(bool bDrive)
{
	const double LiveEdge = LiveEdgeSeconds();
	if (PlaySeconds > LiveEdge)
	{
		PlaySeconds = LiveEdge;
		if (!Worker->IsFinished() && !bPaused)
		{
			++StarvedFrames;
			bWaiting = true;
		}
	}
	if (bDrive)
	{
		// Real-time drive: show the newest finished tick one tick late, interpolated, never "buffering".
		PlaySeconds = FMath::Max(0.0, LiveEdge - 1.0 / SimFrameHz);
		bWaiting = false;
	}
}

void ARaceSpectatorGameMode::ClearWaiting()
{
	bWaiting = false;
}

double ARaceSpectatorGameMode::LiveEdgeSeconds() const
{
	const int64 Published = Recording ? Recording->NumPublished() : 0;
	return Published > 0 ? static_cast<double>(Published - 1) / SimFrameHz : 0.0;
}

int64 ARaceSpectatorGameMode::ShownFrame() const
{
	const int64 Published = Recording ? Recording->NumPublished() : 0;
	if (Published == 0)
	{
		return -1;
	}
	// The frame at or just before the shown time (the HUD shows recorded values, not interpolated ones).
	return FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(PlaySeconds * SimFrameHz + 1e-6)), 0, Published - 1);
}

void ARaceSpectatorGameMode::TogglePause()
{
	bPaused = !bPaused;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op %s play_s=%.3f"), bPaused ? TEXT("pause") : TEXT("play"), PlaySeconds);
}

void ARaceSpectatorGameMode::SetSpeed(float NewSpeed)
{
	Speed = FMath::Clamp(NewSpeed, 0.5f, 8.f);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op speed=%.1f play_s=%.3f"), Speed, PlaySeconds);
}

void ARaceSpectatorGameMode::StepSpeed(int32 Dir)
{
	int32 Idx = 1;
	for (int32 I = 0; I < static_cast<int32>(UE_ARRAY_COUNT(Speeds)); ++I)
	{
		if (FMath::IsNearlyEqual(Speeds[I], Speed)) { Idx = I; }
	}
	SetSpeed(Speeds[FMath::Clamp(Idx + Dir, 0, static_cast<int32>(UE_ARRAY_COUNT(Speeds)) - 1)]);
}

void ARaceSpectatorGameMode::SeekSeconds(double Seconds)
{
	if (Phase != ERacePhase::Playing)
	{
		return;
	}
	// Before the race every jump goes to its start.
	if (GridShow < 0.0) { EndGridShow(); return; }
	ShowAt(FMath::Clamp(Seconds, 0.0, LiveEdgeSeconds()));
	NoteDirectorJump();
	if (InstantReplay.OnAir().IsSet()) { MarkReplayCameraCut(); ForgetShot(); }
	CancelReplay();
    RaceAudio.Discontinuity();
    NoteCabinJump();
	IsolatePhotoCar();
	ApplyPlayback(PlaySeconds);
	UpdateHud();
}

void ARaceSpectatorGameMode::SkipSeconds(double Delta)
{
	SeekSeconds(PlaySeconds + Delta);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op skip=%+.0f play_s=%.3f"), Delta, PlaySeconds);
}

void ARaceSpectatorGameMode::GoLive()
{
	SeekSeconds(LiveEdgeSeconds());
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op live play_s=%.3f"), PlaySeconds);
}

void ARaceSpectatorGameMode::NextPass()
{
	if (Phase != ERacePhase::Playing || Recording->NumPublished() == 0)
	{
		return;
	}
	RefreshPasses();
	const uint64 Tick0 = Recording->Get(0).SimTick;
	for (const SimPassEvent& P : PassCache)
	{
		const double PassSeconds = static_cast<double>(P.tick - Tick0) / SimFrameHz;
		if (PassSeconds > LiveEdgeSeconds())
		{
			break;
		}
		const int64 SwapFrame = OvertakeFrame(P);
		const double Target = FMath::Max(0.0, static_cast<double>(SwapFrame) / SimFrameHz - PassLeadSeconds);
		// Strictly after the shown time, so pressing again moves on to the following pass.
		// A pass is only listed once the frame of its tick is published, so it is always reachable.
		if (Target > PlaySeconds + 0.5)
		{
			FollowPass(static_cast<int32>(P.car), Target);
			ShowBanner(P.opponent >= 0
				? FString::Printf(TEXT("PASS   %s  ON  %s"), *RaceRoster::Label(int32(P.car)), *RaceRoster::Label(P.opponent))
				: FString::Printf(TEXT("PASS   %s"), *RaceRoster::Label(int32(P.car))), P.tick + 3 * SimFrameHz);
			SeekSeconds(Target);
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op next_pass tick=%llu car=%u opp=%d swap_frame=%lld play_s=%.3f"), P.tick, P.car, P.opponent, SwapFrame, PlaySeconds);
			return;
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op next_pass none play_s=%.3f passes=%d"), PlaySeconds, PassCache.Num());
}

int64 ARaceSpectatorGameMode::OvertakeFrame(const SimPassEvent& P) const
{
	// The event is logged when the engagement is resolved, after the cars have swapped places.
	// The overtake on screen is the first frame of the last stretch in which the passing car is
	// ahead of the opponent (by (laps, s), the classification order), looking back up to 60 s.
	const int64 PassFrame = FMath::Clamp<int64>(static_cast<int64>(P.tick - Recording->Get(0).SimTick), 0, Recording->NumPublished() - 1);
	if (P.opponent < 0)
	{
		return PassFrame;
	}
	auto Ahead = [this, &P](int64 I)
	{
		const FSimFrame& F = Recording->Get(I);
		const SimCarStatus* Car = FindStatus(F, P.car);
		const SimCarStatus* Opp = FindStatus(F, static_cast<uint32>(P.opponent));
		return Car && Opp && AtOrPast(*Car, *Opp);
	};
	if (!Ahead(PassFrame))
	{
		return PassFrame;
	}
	const int64 Floor = FMath::Max<int64>(0, PassFrame - 60 * SimFrameHz);
	int64 I = PassFrame;
	while (I > Floor && Ahead(I - 1))
	{
		--I;
	}
	return I;
}

void ARaceSpectatorGameMode::RefreshPasses()
{
	if (Worker)
	{
		TArray<SimPassEvent> New;
		Worker->CopyPasses(PassCache.Num(), New);
		PassCache.Append(New);
		// Director view of each new pass: actual swap and the sim's completion, in race seconds.
		const uint64 Tick0 = Recording->NumPublished() > 0 ? Recording->Get(0).SimTick : 0;
		for (const SimPassEvent& P : New)
		{
			FDirectorPass D;
			D.SwapT = static_cast<double>(OvertakeFrame(P)) / SimFrameHz;
			D.DoneT = static_cast<double>(P.tick - Tick0) / SimFrameHz;
			D.Car = static_cast<int32>(P.car);
			D.Opp = P.opponent;
			DirPasses.Add(D);
		}
	}
}

void ARaceSpectatorGameMode::ScanFlags()
{
	// Incremental and from the recording only: the result is a fact about the race; the HUD then
	// shows the part of it that has happened by the shown frame, so rewinding shows the same thing.
	const int64 Published = Recording->NumPublished();
	if (Run.TotalLaps == 0)
	{
		ScannedFrames = Published;
		return;
	}
	for (; ScannedFrames < Published; ++ScannedFrames)
	{
		const FSimFrame& F = Recording->Get(ScannedFrames);
		if (LeaderFinishFrame >= 0)
		{
			// After the leader's finish every running car takes the flag at its next line crossing.
			for (uint32 I = 0; I < F.CarCount; ++I)
			{
				const SimCarStatus& S = F.Status[I];
				if (S.car < static_cast<uint32>(SimMaxCars) && FlagFrame[S.car] < 0
					&& S.run_state == SIM_RUN_RUNNING && S.laps > LapsAtFinish[S.car])
				{
					FlagFrame[S.car] = ScannedFrames;
					FlagLaps[S.car] = S.laps;
				}
			}
			continue;
		}
		bool bFinished = false;
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			bFinished |= F.Status[I].laps >= Run.TotalLaps + GridLineCrossings;
		}
		if (!bFinished)
		{
			continue;
		}
		LeaderFinishFrame = ScannedFrames;
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			const SimCarStatus& S = F.Status[I];
			if (S.car >= static_cast<uint32>(SimMaxCars)) { continue; }
			LapsAtFinish[S.car] = S.laps;
			if (S.laps >= Run.TotalLaps + GridLineCrossings)
			{
				FlagFrame[S.car] = ScannedFrames;
				FlagLaps[S.car] = S.laps;
			}
		}
	}
}

void ARaceSpectatorGameMode::CreateHud()
{
	if (!GEngine || !GEngine->GameViewport)
	{
		return;
	}
	HudActions->TogglePause = [this]() { TogglePause(); };
	HudActions->SetSpeed = [this](float S) { SetSpeed(S); };
	HudActions->Skip = [this](double D) { SkipSeconds(D); };
	HudActions->SeekFraction = [this](float V) { SeekSeconds(static_cast<double>(V) * LiveEdgeSeconds()); };
	HudActions->GoLive = [this]() { GoLive(); };
	HudActions->NextPass = [this]() { NextPass(); };
	HudActions->SelectCar = [this](int32 Car) { SelectCar(Car); };
	HudActions->ToggleHelp = [this]() { ToggleHelp(); };
	HudActions->ToggleBoard = [this]() { ToggleBoard(); };
	HudActions->ToggleTower = [this]() { ToggleTower(); };
    HudActions->ToggleSettings = [this]() { ToggleSettings(); };
    HudActions->OpenStartMenu = [this]() { OpenStartMenuPrompt(); };
	HudActions->DisplayResolution = [this](FIntPoint Size, bool bUpscaled) { SetDisplayResolution(Size,bUpscaled); };
	HudActions->DisplayWindowMode = [this](EWindowMode::Type Mode) { SetDisplayWindowMode(Mode); };
	SAssignNew(Screen.Hud, SRaceHud, Screen.HudModel, HudActions).Visibility(EVisibility::Visible);
	GEngine->GameViewport->AddViewportWidgetContent(Screen.Hud.ToSharedRef(), 10);
	StartControlsBar();
	UpdateHud();
}

void ARaceSpectatorGameMode::KeyScreenshot()
{
	const auto* GS = GEngine ? GEngine->GetGameUserSettings() : nullptr;
	RaceScreenshot::Take(RaceScreenshot::NextPath(), GS ? GS->GetHDRPaperWhiteNits() : RaceHdrOutput::DefaultPaperWhiteNits);
}

void ARaceSpectatorGameMode::BindKeys()
{
	APlayerController* PC = GetWorld()->GetFirstPlayerController();
	if (!PC)
	{
		return;
	}
	EnableInput(PC);
	if (!InputComponent)
	{
		return;
	}
	// The only list of the viewer's keys. The input component belongs to this actor, so the calls end with it.
	const auto Press = [this](const FInputChord& Chord, TFunction<void()> Do)
	{
		FInputKeyBinding Binding(Chord, IE_Pressed);
		Binding.KeyDelegate.GetDelegateForManualSet().BindLambda(MoveTemp(Do));
		InputComponent->KeyBindings.Emplace(MoveTemp(Binding));
	};
	const auto Move = [this](const FKey& Axis, TFunction<void(float)> Do)
	{
		FInputAxisKeyBinding Binding(Axis);
		Binding.AxisDelegate.GetDelegateForManualSet().BindLambda(MoveTemp(Do));
		InputComponent->AxisKeyBindings.Emplace(MoveTemp(Binding));
	};
	Press(EKeys::F12, [this]() { KeyScreenshot(); });
	if (Run.bGarage)
	{
		// Only the viewer's own keys: none of the race, camera or replay controls apply here.
		if (Run.bTestDrive)
		{
			Press(EKeys::E, [this]() { ShiftUp(); });
			Press(EKeys::Q, [this]() { ShiftDown(); });
			Press(EKeys::Gamepad_RightShoulder, [this]() { ShiftUp(); });
			Press(EKeys::Gamepad_LeftShoulder, [this]() { ShiftDown(); });
			Press(EKeys::M, [this]() { ToggleAutoShift(); });
			Press(EKeys::R, [this]() { GarageReload(true); });
			Press(EKeys::I, [this]() { GarageCycleView(); });
			Press(EKeys::Escape, [this]() { HandleEscape(); });
			Move(EKeys::MouseX, [this](float Value) { CabinMouseX(Value); });
			Move(EKeys::MouseY, [this](float Value) { CabinMouseY(Value); });
			Move(EKeys::MouseWheelAxis, [this](float Value) { FreeMouseWheel(Value); });
			return;
		}
		Press(EKeys::Enter, [this]() { GarageReload(true); });
		Press(EKeys::Left, [this]() { GarageStep(-1); });
		Press(EKeys::A, [this]() { GarageStep(-1); });
		Press(EKeys::Right, [this]() { GarageStep(1); });
		Press(EKeys::D, [this]() { GarageStep(1); });
		Press(EKeys::C, [this]() { GarageCyclePaint(); });
		Press(EKeys::SpaceBar, [this]() { GarageToggleAuto(); });
		Press(EKeys::R, [this]() { GarageResetView(); });
		Press(EKeys::I, [this]() { GarageCycleView(); });
		Press(EKeys::L, [this]() { GarageSetStudio(!bGarageStudio); });
		Press(EKeys::F8, [this]() { ToggleSettings(); });
		Press(EKeys::Escape, [this]() { HandleEscape(); });
		Move(EKeys::MouseX, [this](float Value) { CabinMouseX(Value); });
		Move(EKeys::MouseY, [this](float Value) { CabinMouseY(Value); });
		Move(EKeys::MouseWheelAxis, [this](float Value) { FreeMouseWheel(Value); });
		return;
	}
	Press(EKeys::SpaceBar, [this]() { TogglePause(); });
	Press(FInputChord(EKeys::Left, false, false, false, false), [this]() { SkipSeconds(-10.0); });
	Press(FInputChord(EKeys::Left, true, false, false, false), [this]() { SkipSeconds(-60.0); });
	Press(EKeys::Right, [this]() { SkipSeconds(10.0); });
	Press(EKeys::Up, [this]() { StepSpeed(1); });
	Press(EKeys::Down, [this]() { StepSpeed(-1); });
	Press(EKeys::Home, [this]() { SeekSeconds(0.0); });
	Press(EKeys::L, [this]() { GoLive(); });
	Press(EKeys::N, [this]() { NextPass(); });
    Press(EKeys::F8, [this]() { ToggleSettings(); });
    Press(EKeys::M, [this]() { ToggleRaceAudio(); });
    Press(EKeys::J, [this]() { ToggleTeamRadio(); });
    Press(EKeys::K, [this]() { ToggleCommentary(); });
	Press(EKeys::Escape, [this]() { HandleEscape(); });
	Press(EKeys::C, [this]() { KeyCamera(); });
	Press(EKeys::V, [this]() { KeyInspect(); });
	Press(EKeys::I, [this]() { KeyCockpit(); });
    Press(EKeys::R, [this]() { ResetCockpitLook(); });
    Press(EKeys::Tab, [this]() { ToggleRaceHud(); });
    Move(EKeys::MouseX, [this](float Value) { CabinMouseX(Value); });
    Move(EKeys::MouseY, [this](float Value) { CabinMouseY(Value); });
    Move(EKeys::MouseWheelAxis, [this](float Value) { FreeMouseWheel(Value); });
	Press(EKeys::A, [this]() { KeyAuto(); });
	Press(EKeys::X, [this]() { KeyFreeCam(); });
	Press(EKeys::P, [this]() { TogglePip(); });
	Press(EKeys::F9, [this]() { CycleDisplayResolution(); });
	Press(EKeys::F10, [this]() { ToggleDisplayFullscreen(); });
	Press(EKeys::H, [this]() { ToggleHelp(); });
	Press(EKeys::B, [this]() { ToggleBoard(); });
	Press(EKeys::T, [this]() { ToggleTower(); });
	Press(EKeys::Zero, [this]() { KeyDigit(0); });
	Press(EKeys::One, [this]() { KeyDigit(1); });
	Press(EKeys::Two, [this]() { KeyDigit(2); });
	Press(EKeys::Three, [this]() { KeyDigit(3); });
	Press(EKeys::Four, [this]() { KeyDigit(4); });
	Press(EKeys::Five, [this]() { KeyDigit(5); });
	Press(EKeys::Six, [this]() { KeyDigit(6); });
	Press(EKeys::Seven, [this]() { KeyDigit(7); });
	Press(EKeys::Eight, [this]() { KeyDigit(8); });
	Press(EKeys::Nine, [this]() { KeyDigit(9); });

	PC->bShowMouseCursor = true;
	FInputModeGameAndUI Mode;
	Mode.SetHideCursorDuringCapture(false);
	Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
	PC->SetInputMode(Mode);
}

// The running order (or the final result) of a recorded frame: header, rows, gaps. The timing tower and the
// spectators' screens both show this. Returns the number of rows.
int32 ARaceSpectatorGameMode::FillTower(int64 FrameIdx, FHudModel& M) const
{
	const FSimFrame& F = Recording->Get(FrameIdx);
	const SimCarStatus* Leader = F.ClassCount > 0 ? FindStatus(F, F.Classification[0]) : nullptr;
	const bool bFinal = LeaderFinishFrame >= 0 && FrameIdx >= LeaderFinishFrame;
    const bool bTimingAvailable = F.GreenTick != TNumericLimits<uint64>::Max()
        && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick >= SimFrameHz * 3 / 2;
	int32 Row = 0;
	if (!bFinal)
	{
		// Running order is the recorded classification, shown as is.
		const uint32 LeaderLap = Leader ? RacingLaps(Leader->laps) + 1 : 1;
		M.Header = Run.TotalLaps > 0
			? FString::Printf(TEXT("LAP %u / %u"), FMath::Min(LeaderLap, Run.TotalLaps), Run.TotalLaps)
			: FString::Printf(TEXT("LAP %u"), LeaderLap);
		for (uint32 I = 0; I < F.ClassCount && Row < FHudModel::MaxRows; ++I)
		{
			const SimCarStatus* S = FindStatus(F, F.Classification[I]);
			if (!S)
			{
				continue;
			}
			FTowerRow& R = M.Rows[Row++];
			const bool bOut = S->run_state != SIM_RUN_RUNNING;
			const SimCarStatus* Ahead = I > 0 ? FindStatus(F, F.Classification[I - 1]) : nullptr;
			R.Pos = FString::Printf(TEXT("%u"), I + 1);
			R.Num = FString::Printf(TEXT("#%u"), S->car + 1);
			R.Gap = !bTimingAvailable || bOut ? FString() : I == 0 ? FString(TEXT("LEADER"))
				: GapText(TimeBehind(FrameIdx, F.Classification[0], *S), Leader ? LapsDown(*Leader, *S) : 0);
			R.Interval = !bTimingAvailable || I == 0 || bOut ? FString()
				: GapText(TimeBehind(FrameIdx, F.Classification[I - 1], *S), Ahead ? LapsDown(*Ahead, *S) : 0);
			R.State = bOut ? FString(TEXT("DNF"))
				: (S->pit_phase == SIM_PIT_IN_LANE || S->pit_phase == SIM_PIT_STATIONARY || S->pit_phase == SIM_PIT_RELEASED) ? FString(TEXT("PIT"))
				: FString();
			R.Lap = FString::Printf(TEXT("%u"), RacingLaps(S->laps));
			R.Car = static_cast<int32>(S->car);
			R.bFocus = static_cast<int32>(S->car) == FocusCar;
		}
	}
	else
	{
		// Final result: cars that have taken the flag by the shown frame, by laps then flag time;
		// then the cars still on their last lap in running order; then the retirements.
		M.Header = TEXT("FINAL RESULT");
		uint32 LeaderLaps = 0;
		TArray<uint32> Flagged = FinishOrderAt(FrameIdx), Running, Out;
		for (uint32 I = 0; I < F.ClassCount; ++I)
		{
			const uint32 Car = F.Classification[I];
			const SimCarStatus* S = FindStatus(F, Car);
			if (!S || Car >= static_cast<uint32>(SimMaxCars)) { continue; }
			if (FlagFrame[Car] >= 0 && FlagFrame[Car] <= FrameIdx) { LeaderLaps = FMath::Max(LeaderLaps, FlagLaps[Car]); }
			else if (S->run_state == SIM_RUN_RUNNING) { Running.Add(Car); }
			else { Out.Add(Car); }
		}
		int32 Pos = 0;
		uint32 Prev = 0;
		for (uint32 Car : Flagged)
		{
			if (Row >= FHudModel::MaxRows) { break; }
			FTowerRow& R = M.Rows[Row++];
			const int32 Down = static_cast<int32>(LeaderLaps) - static_cast<int32>(FlagLaps[Car]);
			R.Pos = FString::Printf(TEXT("%d"), ++Pos);
			R.Num = FString::Printf(TEXT("#%u"), Car + 1);
			R.Gap = Pos == 1 ? FString(TEXT("WINNER")) : GapText(static_cast<double>(FlagFrame[Car] - LeaderFinishFrame) / SimFrameHz, Down);
			R.Interval = Pos == 1 ? FString()
				: GapText(static_cast<double>(FlagFrame[Car] - FlagFrame[Prev]) / SimFrameHz, static_cast<int32>(FlagLaps[Prev]) - static_cast<int32>(FlagLaps[Car]));
			R.State = TEXT("FIN");
			R.Lap = FString::Printf(TEXT("%u"), RacingLaps(FlagLaps[Car]));
			R.Car = static_cast<int32>(Car);
			R.bFocus = static_cast<int32>(Car) == FocusCar;
			Prev = Car;
		}
		for (const TArray<uint32>* List : {&Running, &Out})
		{
			for (uint32 Car : *List)
			{
				if (Row >= FHudModel::MaxRows) { break; }
				const SimCarStatus* S = FindStatus(F, Car);
				FTowerRow& R = M.Rows[Row++];
				R.Pos = FString::Printf(TEXT("%d"), ++Pos);
				R.Num = FString::Printf(TEXT("#%u"), Car + 1);
				R.Gap = FString();
				R.Interval = FString();
				R.State = List == &Out ? FString(TEXT("DNF")) : FString();
				R.Lap = FString::Printf(TEXT("%u"), S ? RacingLaps(S->laps) : 0u);
				R.Car = static_cast<int32>(Car);
			R.bFocus = static_cast<int32>(Car) == FocusCar;
			}
		}
	}
	return Row;
}

void ARaceSpectatorGameMode::UpdateVenueScreens(double PictureSeconds)
{
	const AActor* ViewActor = Run.bUseDirector && AppCam ? static_cast<AActor*>(AppCam.Get()) : static_cast<AActor*>(Camera.Get());
	const int64 Published = Recording ? Recording->NumPublished() : 0;
	if (!ViewActor || Published == 0) { return; }
	// One picture a second, from the first recorded frame of the shown second.
	const int64 Second = FMath::Max<int64>(0, FMath::FloorToInt64(PictureSeconds + 1.0e-6));
	double HalfAngle = UE_PI / 4.0;
	if (const auto* Lens = AppCam && ViewActor == AppCam.Get() ? AppCam->GetCineCameraComponent() : nullptr)
	{
		HalfAngle = 1.2 * FMath::Atan2(0.5 * Lens->Filmback.SensorWidth, FMath::Max(1.f, Lens->CurrentFocalLength));
	}
	if (!VenueScreens.WantsPicture(Second, ViewActor->GetActorLocation(), ViewActor->GetActorForwardVector(), HalfAngle)) { return; }
	const int64 FrameIdx = FMath::Clamp<int64>(Second * SimFrameHz, 0, Published - 1);
	const FSimFrame& F = Recording->Get(FrameIdx);
	FHudModel Tower;
	const int32 Rows = FillTower(FrameIdx, Tower);
	const bool bGreen = F.GreenTick != TNumericLimits<uint64>::Max() && F.SimTick >= F.GreenTick;
	FVenueScreenModel Picture;
	Picture.Header = bGreen ? Tower.Header : FString(TEXT("STARTING GRID"));
	for (int32 I = 0; I < Rows && I < FVenueScreenModel::MaxRows; ++I)
	{
		const FTowerRow& R = Tower.Rows[I];
		FVenueScreenRow& Line = Picture.Rows.AddDefaulted_GetRef();
		Line.Position = I + 1;
		Line.Car = R.Car;
		Line.Number = R.Num;
		Line.Name = RaceRoster::Surname(R.Car);
		Line.Gap = R.Gap;
		Line.State = R.State;
		Line.Colour = FLinearColor(RaceRoster::LiveryOf(R.Car).Body);
	}
	VenueScreens.Draw(Second, Picture);
	static const FString TracePath = []
	{
		FString Path;
		FSimAppOptions::Get().VenueScreenTrace.Read(Path);
		return Path;
	}();
	if (TracePath.IsEmpty()) { return; }
	// Beside what was drawn, the raw recorded state of all cars, so a separate tool can work the picture out again.
	FString Out;
	for (const FVenueScreenRow& Line : Picture.Rows)
	{
		Out += FString::Printf(TEXT("shown,%lld,%lld,%s,%d,%d,%s,%s,%s\n"), Second, FrameIdx, *Picture.Header, Line.Position, Line.Car,
			*Line.Name, *Line.Gap, *Line.State);
	}
	for (uint32 I = 0; I < F.CarCount; ++I)
	{
		const SimCarStatus& C = F.Status[I];
		Out += FString::Printf(TEXT("raw,%lld,%lld,%u,%u,%u,%.4f,%.4f,%d,%d,%d\n"), Second, FrameIdx, C.car, C.position, C.laps, C.s, C.speed_mps,
			int32(C.run_state), int32(C.pit_phase), bGreen ? 1 : 0);
	}
	static bool bFresh = true;
	FFileHelper::SaveStringToFile(Out, *TracePath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(),
		bFresh ? FILEWRITE_None : FILEWRITE_Append);
	bFresh = false;
}

void ARaceSpectatorGameMode::UpdateHud()
{
	FHudModel& M = *Screen.HudModel;
	FillControls(M);
	const int64 FrameIdx = ShownFrame();
	if (FrameIdx < 0)
	{
		M.NumRows = 0;
		M.Header = TEXT("RACE");
		M.Banner.Reset();
		M.bPanelVisible = false;
		M.TickerText.Reset();
		M.bMapVisible = false;
		M.Yellow.Reset();
		return;
	}
	const FSimFrame& F = Recording->Get(FrameIdx);
	M.Banner = F.SimTick <= BannerUntilTick ? BannerText : FString();
	if (InstantReplay.OnAir().IsSet()) M.Banner = ReplayBanner();
	const bool bFinal = LeaderFinishFrame >= 0 && FrameIdx >= LeaderFinishFrame;
    UpdateBroadcastHud(M,FrameIdx,F,bFinal);
    M.Yellow = bFinal ? FString() : YellowFlags.HudText(*Recording, FrameIdx, LeaderFinishFrame);
	if (GridShow < 0.0)
	{
		M.RedLights = 0;
		M.bAtLive = false;
		if (!bPaused) { M.StateText = TEXT("GRID"); }
		if (GridShow < -GridShowLength() + 6.0) { M.Banner = TEXT("ANY KEY: START THE RACE"); }
	}
    const bool bTimingAvailable = F.GreenTick != TNumericLimits<uint64>::Max()
        && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick >= SimFrameHz * 3 / 2;
	UpdateSeriesHud(M);
	const int32 Row = FillTower(FrameIdx, M);
	if (bFinal && M.Banner.IsEmpty() && FrameIdx < LeaderFinishFrame + 5 * SimFrameHz)
	{
		M.Banner = TEXT("CHEQUERED FLAG");
	}
	FillRowTimes(M, F, FrameIdx, Row);
	M.NumRows = Row;
	FillRowMoves(M, F, FrameIdx, Row, bFinal || !bTimingAvailable);

	// Focus-car panel, incident ticker and track map: facts of the shown frame only,
	// so seeking back shows the same values (scan histories are absolute-frame marks).
	M.bPanelVisible = false;
	M.TickerText.Reset();
	FillMap(M, F);
	FillTicker(M);
	FillPanel(M, F, FrameIdx);
	M.ShownRow = INDEX_NONE;
	for (int32 I = 0; I < M.NumRows; ++I)
	{
		if (M.Rows[I].Car == M.MapFocusCar) { M.ShownRow = I; break; }
	}
}

/** The state of the app itself: what is switched on, the clock, the seek bar. */
void ARaceSpectatorGameMode::FillControls(FHudModel& M) const
{
    M.bShowRaceHud = Screen.bShowRaceHud;
    M.Subtitle = bPaused ? FRaceSubtitleText{} : RaceAudio.CurrentSubtitle();
    M.bShowBoard = (Screen.bShowRaceHud ? Screen.bShowRaceInfo : bShowRaceInfoDuringCleanView);
    M.bShowControls = ControlsShown();
    M.bFreeCam = bFreeCam;
    M.bLightRain = Run.bRaceRain;
    M.RacePhase.Reset();
    M.RedLights = 0;
    M.StoryLabel.Reset();
    M.StoryDrivers.Reset();
    M.StoryMetric.Reset();
    M.bRaceMuted=RaceAudio.IsMuted();
    M.bRadioEnabled=RaceAudio.IsRadioEnabled();
    M.bCommentaryEnabled=RaceAudio.IsCommentaryEnabled();
    if(GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport)
        M.DisplaySize=GEngine->GameViewport->Viewport->GetSizeXY();
    if(M.bShowHelp)
        if(const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr)
        {
            M.DisplayMode=Settings->GetFullscreenMode();
            M.DisplayPreset=DisplayPreset;
            M.DisplayRenderSize=DisplayRenderSize;
            M.bUpscaled4K=bDisplayUpscaled;
        }
	const double Edge = LiveEdgeSeconds();
	M.Speed = Speed;
	M.bPaused = bPaused;
	M.bAtLive = Phase == ERacePhase::Playing && PlaySeconds >= Edge - 0.5;
	M.SeekFraction = Edge > 0.0 ? static_cast<float>(PlaySeconds / Edge) : 0.f;
	M.TimeText = FString::Printf(TEXT("%s / %s"), *Clock(PlaySeconds), *Clock(Edge));
	M.StateText = Phase == ERacePhase::Preroll ? FString(TEXT("LOADING"))
		: bPaused ? FString(TEXT("PAUSED"))
		: bWaiting ? FString(TEXT("WAITING"))
		: M.bAtLive ? FString(TEXT("LIVE"))
		: FString::Printf(TEXT("x%g"), Speed);
}

FString ARaceSpectatorGameMode::ReplayBanner() const
{
	const auto& C = *InstantReplay.OnAir();
	if (C.Kind != FReplayIncident::Pass)
	{
		const FString Name = RaceRoster::Label(C.Pass.Car);
		const FString What = C.Kind == FReplayIncident::Contact ? FString::Printf(TEXT("%s and %s touch"), *Name, *RaceRoster::Label(C.Pass.Opp))
			: Name + (C.Kind == FReplayIncident::Spin ? TEXT(" spins") : TEXT(" goes off"));
		return FString::Printf(TEXT("REPLAY  |  %s  |  LIVE %s"), *What, *Clock(PlaySeconds));
	}
	return FString::Printf(TEXT("%s  |  %s passes %s  |  %s %s"),
		bFinishReviewClip ? TEXT("RACE RECAP") : TEXT("REPLAY"), *RaceRoster::Label(C.Pass.Car), *RaceRoster::Label(C.Pass.Opp),
		bFinishReviewClip ? TEXT("RACE CLOCK") : TEXT("LIVE"), *Clock(PlaySeconds));
}

void ARaceSpectatorGameMode::FillRowTimes(FHudModel& M, const FSimFrame& F, int64 FrameIdx, int32 Row) const
{
	// Use the shown recording frame, not the live worker or the car being filmed.
	// This also supplies the speed for finished cars still on their cooling lap.
	for (int32 I = 0; I < Row; ++I)
	{
		FTowerRow& R = M.Rows[I];
		const SimCarStatus* S = FindStatus(F, static_cast<uint32>(R.Car));
		R.SpeedKmh = S && S->run_state != SIM_RUN_WITHDRAWN && FMath::IsFinite(S->speed_mps)
			? FString::Printf(TEXT("%.0f"), 3.6 * FMath::Max(0.0, S->speed_mps))
			: FString(TEXT("-"));
		R.LapTime = LapClock(LastLapAt(R.Car, FrameIdx));
	}
}

/** Places won or lost and close intervals, from the shown frame and the one five seconds before. */
void ARaceSpectatorGameMode::FillRowMoves(FHudModel& M, const FSimFrame& F, int64 FrameIdx, int32 Row, bool bNoTiming) const
{
	const FSimFrame& Earlier = Recording->Get(FMath::Max<int64>(0, FrameIdx - 5 * SimFrameHz));
	for (int32 I = 0; I < Row; ++I)
	{
		FTowerRow& R = M.Rows[I];
		R.PosDelta = 0;
		R.bClose = false;
		const SimCarStatus* S = FindStatus(F, static_cast<uint32>(R.Car));
		if (bNoTiming || !S || S->run_state != SIM_RUN_RUNNING) { continue; }
		for (uint32 J = 0; J < Earlier.ClassCount; ++J)
		{
			if (Earlier.Classification[J] == static_cast<uint32>(R.Car)) { R.PosDelta = static_cast<int32>(J) - I; break; }
		}
		const SimCarStatus* Ahead = I > 0 ? FindStatus(F, static_cast<uint32>(M.Rows[I - 1].Car)) : nullptr;
		R.bClose = Ahead && LapsDown(*Ahead, *S) == 0
			&& TimeBehind(FrameIdx, static_cast<uint32>(M.Rows[I - 1].Car), *S) < 1.0;
	}
}

void ARaceSpectatorGameMode::FillMap(FHudModel& M, const FSimFrame& F) const
{
	M.bMapVisible = bMapReady;
	M.MapFocusCar = INDEX_NONE;
	if (M.bMapVisible)
	{
		if (M.MapLine.Num() != MapLinePts.Num()) { M.MapLine = MapLinePts; }
		if (M.MapCars.Num() != SimMaxCars) { M.MapCars.SetNum(SimMaxCars); }
		for (int32 C = 0; C < SimMaxCars; ++C) { M.MapCars[C] = FVector2D(-1.f, -1.f); }
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			const SimCarStatus& S = F.Status[I];
			if (S.car >= static_cast<uint32>(SimMaxCars) || S.run_state == SIM_RUN_WITHDRAWN) { continue; }
			const double X = F.Body[I].position[0], Z = F.Body[I].position[2];
			if (!FMath::IsFinite(X) || !FMath::IsFinite(Z)) { continue; }
			M.MapCars[S.car] = FVector2D((X - MapMinX) * MapInvX, (Z - MapMinZ) * MapInvZ);
		}
	}
}

/** The two newest incidents of the last ten seconds. */
void ARaceSpectatorGameMode::FillTicker(FHudModel& M) const
{
	FString Parts[2];
	int32 Found = 0;
	for (int32 I = Incidents.Num() - 1; I >= 0 && Found < 2; --I)
	{
		const FDirectorIncident& E = Incidents[I];
		if (E.StartT > PlaySeconds || PlaySeconds - E.StartT > 10.0) { continue; }
		if (E.Kind == 0 && E.bMinor) { continue; }
		const TCHAR* What = E.Kind == 1 ? TEXT("SPIN") : E.Kind == 2 ? TEXT("SLOW") : E.Kind == 3 ? TEXT("DNF") : TEXT("OFF TRACK");
		Parts[Found++] = FString::Printf(TEXT("#%d %s"), E.Car + 1, What);
	}
	if (Found == 2) { M.TickerText = Parts[1] + TEXT("   |   ") + Parts[0]; }
	else if (Found == 1) { M.TickerText = Parts[0]; }
}

void ARaceSpectatorGameMode::FillPanel(FHudModel& M, const FSimFrame& F, int64 FrameIdx) const
{
	int32 PanelCar = FocusCar;
	if (PanelCar < 0 || FindCarIndex(F, static_cast<uint32>(PanelCar)) < 0)
	{
		PanelCar = bHasAppliedShot ? AppliedShot.Car : INDEX_NONE;
	}
	if ((PanelCar < 0 || FindCarIndex(F, static_cast<uint32>(PanelCar)) < 0) && F.ClassCount > 0)
	{
		PanelCar = static_cast<int32>(F.Classification[0]);
	}
	const int32 Idx = PanelCar >= 0 ? FindCarIndex(F, static_cast<uint32>(PanelCar)) : INDEX_NONE;
	if (Idx < 0) return;
	const SimCarStatus& S = F.Status[Idx];
	M.bPanelVisible = true;
	M.MapFocusCar = PanelCar;
	const uint32 CurLap = RacingLaps(S.laps) + 1;
	M.PanelTitle = Run.TotalLaps > 0
		? FString::Printf(TEXT("#%d  P%u  LAP %u/%u"), PanelCar + 1, S.position, FMath::Min(CurLap, Run.TotalLaps), Run.TotalLaps)
		: FString::Printf(TEXT("#%d  P%u  LAP %u"), PanelCar + 1, S.position, CurLap);
	M.PanelLapText = FString::Printf(TEXT("LAST %s  BEST %s  CUR %s"),
		*LapClock(LastLapAt(PanelCar, FrameIdx)), *LapClock(BestLapAt(PanelCar, FrameIdx)), *LapClock(CurrentLapAt(PanelCar, FrameIdx)));
	const FString Compound = S.compound_id == 1 ? TEXT("MEDIUM") : S.compound_id == 2 ? TEXT("RAIN")
		: S.compound_id == 3 ? TEXT("ROAD") : FString::Printf(TEXT("C%u"), S.compound_id);
	auto TempText = [](double T) { return FMath::IsFinite(T) ? FString::Printf(TEXT("%.0fC"), T) : FString(TEXT("--C")); };
	M.PanelTyreText = FString::Printf(TEXT("TYRE %s  STINT %u  F %s  R %s"),
		*Compound, S.stint_laps, *TempText(S.tyre_temp_c[0]), *TempText(S.tyre_temp_c[1]));
	M.PanelFuelText = FMath::IsFinite(S.fuel_kg)
		? FString::Printf(TEXT("FUEL %.1f KG  STOPS %u"), S.fuel_kg, S.stops)
		: FString::Printf(TEXT("FUEL --  STOPS %u"), S.stops);
	const int32 Gear = F.Gear[Idx];
	const FString GearText = Gear > 0 ? FString::Printf(TEXT("%d"), Gear) : Gear == 0 ? TEXT("N") : TEXT("R");
	const double Kmh = FMath::IsFinite(S.speed_mps) ? 3.6 * FMath::Max(0.0, S.speed_mps) : 0.0;
	M.PanelTeleText = FString::Printf(TEXT("%.0f KM/H  G%s  %.0f RPM"), Kmh, *GearText,
		FMath::IsFinite(F.EngineRpm[Idx]) ? F.EngineRpm[Idx] : 0.0);
	M.PanelThrottle = FMath::IsFinite(F.Pedals[Idx].throttle) ? FMath::Clamp(static_cast<float>(F.Pedals[Idx].throttle), 0.f, 1.f) : 0.f;
	M.PanelBrake = FMath::IsFinite(F.Pedals[Idx].brake) ? FMath::Clamp(static_cast<float>(F.Pedals[Idx].brake), 0.f, 1.f) : 0.f;
	M.PanelSectorText = BestSectorsText(PanelCar, FrameIdx);
}

/** Seconds since this car last crossed the line, or NaN. */
double ARaceSpectatorGameMode::CurrentLapAt(int32 PanelCar, int64 FrameIdx) const
{
	double CurLapS = NAN;
	if (LapSectorCount > 0 && LapSectorSfIdx != INDEX_NONE)
	{
		const int32 LastSector = (LapSectorSfIdx + LapSectorCount - 1) % LapSectorCount;
		for (int32 I = SectorEvents[PanelCar].Num() - 1; I >= 0; --I)
		{
			const FRaceSectorEvent& E = SectorEvents[PanelCar][I];
			if (E.Frame > FrameIdx || E.Completed != LastSector) { continue; }
			CurLapS = static_cast<double>(FrameIdx - E.Frame) / SimFrameHz;
			break;
		}
	}
	return CurLapS;
}

FString ARaceSpectatorGameMode::BestSectorsText(int32 PanelCar, int64 FrameIdx) const
{
	if (LapSectorCount <= 0) return TEXT("SECTORS --");
	FString Sec;
	for (int32 I = 0; I < LapSectorCount; ++I)
	{
		Sec += FString::Printf(TEXT("%sS%d %s"), I > 0 ? TEXT("  ") : TEXT(""), I + 1,
			*LapClock(BestSectorAt(PanelCar, FrameIdx, I)));
	}
	return Sec;
}

void ARaceSpectatorGameMode::UpdateBroadcastHud(FHudModel& M, int64 Frame, const FSimFrame& F, bool bFinal)
{
    if (Phase != ERacePhase::Playing) { return; }
    const bool bGreenKnown = F.GreenTick != TNumericLimits<uint64>::Max();
    if ((!bGreenKnown || F.SimTick < F.GreenTick) && F.CarCount > 0)
    {
        M.RacePhase = FString::Printf(TEXT("STARTING GRID  |  %u CARS"), F.CarCount);
        M.RedLights = FVenueFacilities::RedCount(F.SimTick, F.GreenTick);
        return;
    }
    if (bGreenKnown && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick < SimFrameHz * 3 / 2)
    {
        M.RacePhase = TEXT("GREEN FLAG");
        return;
    }
    if (bFinal)
    {
        int32 Flagged = 0, Racing = 0;
        for (uint32 I=0; I<F.CarCount; ++I)
        {
            const SimCarStatus& S = F.Status[I];
            if (!FlagFrame.IsValidIndex(static_cast<int32>(S.car))) { continue; }
            if (FlagFrame[S.car] >= 0 && FlagFrame[S.car] <= Frame) { ++Flagged; }
            else if (S.run_state == SIM_RUN_RUNNING) { ++Racing; }
        }
        const int32 Subject = bHasAppliedShot ? AppliedShot.Car : FocusCar;
        const bool bSubjectChecked = FlagFrame.IsValidIndex(Subject)
            && FlagFrame[Subject] >= 0 && FlagFrame[Subject] <= Frame;
        const auto* S = bSubjectChecked ? FindStatus(F, static_cast<uint32>(Subject)) : nullptr;
        const bool bCooldown = S && S->run_state == SIM_RUN_RUNNING && S->speed_mps > 1.0;
        if (FinishReviewTime > 0. && !bJumpedSinceDirector && Racing == 0)
        {
            M.StoryLabel = bFinishReviewClip ? TEXT("RACE RECAP  |  KEY PASS") : TEXT("RACE RECAP  |  FINAL CLASSIFICATION");
            M.StoryDrivers = FinishReviewWinner;
            M.StoryMetric = bFinishReviewClip ? FinishReviewMove : FinishReviewMover;
        }
        if (bFinishReviewClip) M.RacePhase = TEXT("FINAL RESULT");
        else if (bCooldown && Racing > 0)
            M.RacePhase = FString::Printf(TEXT("%s COOLDOWN  |  %d STILL RACING"), *RaceRoster::Label(Subject), Racing);
        else if (Racing > 0)
            M.RacePhase = FString::Printf(TEXT("CHEQUERED  |  %d FINISHED  |  %d STILL RACING"), Flagged, Racing);
        else if (bCooldown)
            M.RacePhase = FString::Printf(TEXT("%s COOLDOWN  |  FINAL RESULT"), *RaceRoster::Label(Subject));
        else
            M.RacePhase = TEXT("FINAL RESULT");
        return;
    }

    if (!IsLiveBroadcastView() || bJumpedSinceDirector || !bHasAppliedShot || Track.Length <= 0.0) { return; }
    const FShot& Shot = AppliedShot;
    const EBroadcastFocus Focus = Shot.BroadcastFocus;
    const bool bBattle = Focus == EBroadcastFocus::Closing || Focus == EBroadcastFocus::SideBySide
        || Focus == EBroadcastFocus::Settling;
    const bool bPit = Focus == EBroadcastFocus::PitRejoin;
    const auto& PC=PitCompareView;
    if(!InstantReplay.OnAir().IsSet() && PC.Stage!=FPitComparison::EStage::Off && Focus!=EBroadcastFocus::SideBySide
        && (Shot.Car==PC.A || Shot.Car==PC.B))
    {
        const auto LeadText=[](int32 A,int32 B,double Gap,const TCHAR* Unit)
        {
            if(FMath::Abs(Gap)<.049) { return FString(TEXT("level")); }
            return FString::Printf(TEXT("#%d +%.1f%s"),(Gap>0.?A:B)+1,FMath::Abs(Gap),Unit);
        };
        M.StoryDrivers=FString::Printf(TEXT("%s FIRST IN   /   %s RIVAL"),*RaceRoster::Label(PC.A),*RaceRoster::Label(PC.B));
        const FString Before=LeadText(PC.A,PC.B,PC.Before,TEXT("s"));
        if(PC.Stage==FPitComparison::EStage::Entry)
        {
            M.StoryLabel=TEXT("PIT STRATEGY | FIRST IN");
            M.StoryMetric=TEXT("BEFORE: ")+Before+TEXT("   /   RIVAL YET TO STOP");
        }
        else if(PC.Stage==FPitComparison::EStage::Rejoin)
        {
            M.StoryLabel=TEXT("PIT STRATEGY | ON REJOIN");
            const FString Road=LeadText(PC.A,PC.B,PC.Rejoin,TEXT("m"));
            M.StoryMetric=TEXT("BEFORE: ")+Before+TEXT("   /   ON ROAD: ")+Road;
        }
        else
        {
            M.StoryLabel=TEXT("PIT STRATEGY | BOTH STOPS COMPLETE");
            M.StoryMetric=TEXT("BEFORE: ")+Before+TEXT("   /   AFTER: ")+LeadText(PC.A,PC.B,PC.After,TEXT("s"));
        }
        return;
    }
    if ((!bBattle && !bPit) || Shot.FocusCar < 0 || Shot.FocusRival < 0
        || Shot.FocusCar == Shot.FocusRival) { return; }
    const auto* A = FindStatus(F, static_cast<uint32>(Shot.FocusCar));
    const auto* B = FindStatus(F, static_cast<uint32>(Shot.FocusRival));
    if (!A || !B || A->run_state != SIM_RUN_RUNNING || B->run_state != SIM_RUN_RUNNING) { return; }
    if (!FMath::IsFinite(A->s) || !FMath::IsFinite(B->s) || !A->position || !B->position) { return; }
    double D = (static_cast<double>(A->laps) - static_cast<double>(B->laps)) * Track.Length + A->s - B->s;
    if (bPit)
    {
        if (A->pit_phase != SIM_PIT_RELEASED && A->pit_phase != SIM_PIT_RACING) { return; }
        if (B->pit_phase != SIM_PIT_RACING) { return; }
        // Pit geometry can cross the start/finish coordinate ahead of the race surface.
        D = FMath::Fmod(D, Track.Length);
        if (D > Track.Length * 0.5) { D -= Track.Length; }
        if (D < -Track.Length * 0.5) { D += Track.Length; }
        if (FMath::Abs(D) > 75.0) { return; }
        M.StoryLabel = TEXT("PIT REJOIN");
    }
    else
    {
        if (A->pit_phase != SIM_PIT_RACING || B->pit_phase != SIM_PIT_RACING
            || FMath::Abs(D) > 65.0 || A->speed_mps < 5.0 || B->speed_mps < 5.0) { return; }
        const double Across = FMath::Abs(A->t - B->t);
        const bool bAlongside = Focus == EBroadcastFocus::SideBySide && FMath::Abs(D) <= 6.0
            && Across >= 1.4 && Across <= 6.5;
        M.StoryLabel = bAlongside ? TEXT("SIDE BY SIDE") : TEXT("ON-TRACK BATTLE");
    }
    M.StoryDrivers = FString::Printf(TEXT("P%u  %s   /   P%u  %s"), A->position, *RaceRoster::Label(int32(A->car)), B->position, *RaceRoster::Label(int32(B->car)));
    const double Metres = FMath::Abs(D);
    // A pit-lane arc separation is not a timing-loop gap. Close, overlapping cars need no false tenth.
    const auto* Ahead = D >= 0.0 ? A : B;
    const auto* Behind = D >= 0.0 ? B : A;
    const auto* GridAhead = !bPit && Metres >= 5.0 ? FindStatus(Recording->Get(0), Ahead->car) : nullptr;
    // Exclude TimeBehind's legacy estimate when the leading car started past this point.
    const double Gap = GridAhead && !AtOrPast(*GridAhead, *Behind)
        ? TimeBehind(Frame, Ahead->car, *Behind) : -1.0;
    M.StoryMetric = FMath::IsFinite(Gap) && Gap >= 0.0
        ? FString::Printf(TEXT("%.1f s TIMING GAP  |  %.0f m ALONG TRACK"), Gap, Metres)
        : FString::Printf(TEXT("%.0f m ALONG TRACK"), Metres);
}

double ARaceSpectatorGameMode::TimeBehind(int64 FrameIdx, uint32 AheadCar, const SimCarStatus& Car) const
{
	// Timing-loop gap from the recording: how long ago the car ahead was where this car is now
	// (first recorded frame in which its (laps, s) reached this car's). Display only.
	auto Reached = [this, AheadCar, &Car](int64 I)
	{
		const SimCarStatus* A = FindStatus(Recording->Get(I), AheadCar);
		return A && AtOrPast(*A, Car);
	};
	if (!Reached(FrameIdx))
	{
		return std::numeric_limits<double>::quiet_NaN();
	}
	if (Reached(0))
	{
		// From the grid the car ahead started past this point: no crossing to time yet, so use
		// the distance between them over this car's speed (first lap only).
		const SimCarStatus* A = FindStatus(Recording->Get(FrameIdx), AheadCar);
		if (!A || Track.Length <= 0.0)
		{
			return std::numeric_limits<double>::quiet_NaN();
		}
		const double D = (static_cast<double>(A->laps) - static_cast<double>(Car.laps)) * Track.Length + (A->s - Car.s);
		return D / FMath::Max(Car.speed_mps, 5.0);
	}
	int64 Lo = 0, Hi = FrameIdx; // Reached(Lo) false, Reached(Hi) true
	while (Hi - Lo > 1)
	{
		const int64 Mid = Lo + (Hi - Lo) / 2;
		(Reached(Mid) ? Hi : Lo) = Mid;
	}
	return static_cast<double>(FrameIdx - Hi) / SimFrameHz;
}

uint64 ARaceSpectatorGameMode::PoseHash() const
{
	// FNV-1a 64 over the applied car transforms (location then rotation, as doubles).
	uint64 H = 0xcbf29ce484222325ull;
	auto Mix = [&H](double V)
	{
		const uint8* B = reinterpret_cast<const uint8*>(&V);
		for (int32 I = 0; I < 8; ++I) { H ^= B[I]; H *= 0x100000001b3ull; }
	};
	for (const FTransform& T : CarTransforms)
	{
		const FVector L = T.GetLocation();
		const FQuat Q = T.GetRotation();
		Mix(L.X); Mix(L.Y); Mix(L.Z); Mix(Q.X); Mix(Q.Y); Mix(Q.Z); Mix(Q.W);
	}
	return H;
}

void ARaceSpectatorGameMode::ConfigureGaragePhotoLens(UCineCameraComponent& Cine, const FGaragePhotoCamera& Photo) const
{
    Cine.SetConstraintAspectRatio(true);
    Cine.Filmback.SensorWidth = 36.f;
    Cine.Filmback.SensorHeight = 36.f * Photo.Height / Photo.Width;
    Cine.Filmback.SensorHorizontalOffset = 36.f * (0.5 - Photo.PrincipalPx.X / Photo.Width);
    Cine.Filmback.SensorVerticalOffset = Cine.Filmback.SensorHeight *
        (Photo.PrincipalPx.Y / Photo.Height - 0.5);
    Cine.LensSettings.MinFocalLength = 8.f;
    Cine.LensSettings.MaxFocalLength = 1800.f;
    Cine.SetProjectionMode(Photo.bOrtho ? ECameraProjectionMode::Orthographic : ECameraProjectionMode::Perspective);
    if (Photo.bOrtho)
    {
        Cine.SetAutoCalculateOrthoPlanes(false);
        Cine.SetUpdateOrthoPlanes(false);
        Cine.SetOrthoWidth(Photo.OrthoWidthCm);
        Cine.SetOrthoNearClipPlane(1.f);
        Cine.SetOrthoFarClipPlane(6000.f);
    }
}

void ARaceSpectatorGameMode::RunScript(float DeltaSeconds)
{
	// Operations, one per frame, separated by ';':
	//   wait:S (wall seconds)  waitframes:N (until N frames are computed)  pause  play  speed:X
	//   skip:S  seek:S  live  nextpass  shot:NAME  pose:LABEL  key:NAME[+shift]  quit
	const double Now = FPlatformTime::Seconds();
	if (Now < ScriptWaitUntil || Phase != ERacePhase::Playing)
	{
		return;
	}
	if (PendingRelease.IsValid())
	{
		if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
		{
			if (PendingRelease.IsValid()) { PC->InputKey(FInputKeyEventArgs::CreateSimulated(PendingRelease, IE_Released, 0.f)); }
			if (bShiftHeld) { PC->InputKey(FInputKeyEventArgs::CreateSimulated(EKeys::LeftShift, IE_Released, 0.f)); }
		}
		PendingRelease = FKey();
		bShiftHeld = false;
		return;
	}
	if (ScriptPos >= Script.Num())
	{
		Quit();
		return;
	}
	FString Op, Arg;
	if (!Script[ScriptPos].Split(TEXT(":"), &Op, &Arg))
	{
		Op = Script[ScriptPos];
	}
	Op.TrimStartAndEndInline();
	Arg.TrimStartAndEndInline();
	if (Op == TEXT("quit")) { Quit(); return; }
	using FStep = EScriptStep (ARaceSpectatorGameMode::*)(const FString&, const FString&);
	static constexpr FStep Steps[] = {&ARaceSpectatorGameMode::RunPlaybackStep, &ARaceSpectatorGameMode::RunGarageStep,
		&ARaceSpectatorGameMode::RunInputStep, &ARaceSpectatorGameMode::RunDisplayStep, &ARaceSpectatorGameMode::RunStateReportStep,
		&ARaceSpectatorGameMode::RunHudReportStep, &ARaceSpectatorGameMode::RunGt3Step, &ARaceSpectatorGameMode::RunCaptureStep};
	EScriptStep Result = EScriptStep::Unknown;
	for (const FStep Step : Steps)
	{
		Result = (this->*Step)(Op, Arg);
		if (Result != EScriptStep::Unknown) break;
	}
	if (Result == EScriptStep::Repeat) return;
	if (Result == EScriptStep::Unknown)
	{
		UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP script unknown op '%s'"), *Script[ScriptPos]);
	}
	++ScriptPos;
}

/** Moves the race: pause, speed, seek, live, the selected car, the fixed view. */
ARaceSpectatorGameMode::EScriptStep ARaceSpectatorGameMode::RunPlaybackStep(const FString& Op, const FString& Arg)
{
	const double Now = FPlatformTime::Seconds();
	if (Op == TEXT("waitframes"))
	{
		if (Recording->NumPublished() < FCString::Atoi64(*Arg) && !Worker->IsFinished())
		{
			return EScriptStep::Repeat;
		}
	}
	else if (Op == TEXT("waitplay"))
	{
		if (PlaySeconds < FCString::Atod(*Arg) && !(Worker->IsFinished() && PlaySeconds >= LiveEdgeSeconds()))
		{
			return EScriptStep::Repeat;
		}
	}
	else if (Op == TEXT("wait")) { ScriptWaitUntil = Now + FCString::Atod(*Arg); }
	else if (Op == TEXT("pause")) { if (!bPaused) { TogglePause(); } }
	else if (Op == TEXT("play")) { if (bPaused) { TogglePause(); } }
	else if (Op == TEXT("speed")) { SetSpeed(FCString::Atof(*Arg)); }
	else if (Op == TEXT("skip")) { SkipSeconds(FCString::Atod(*Arg)); }
	else if (Op==TEXT("pitseek"))
	{
        int64 Begin=0;
        int32 Car=INDEX_NONE;
        FString Ord, Offset=Arg;
        int32 Ordinal=0;
        if(Arg.Split(TEXT(","),&Ord,&Offset)) Ordinal=FMath::Clamp(FCString::Atoi(*Ord)-1,0,23);
        if(PitCrew.FindService(*Recording,Ordinal,Begin,Car))
        {
            SelectCar(Car);
            Run.VenueOverview=TEXT("pitwork");
            SeekSeconds(Begin/double(SimFrameHz)+FCString::Atod(*Offset));
        }
        else
        {
            // Script-only probe waits for an actual complete stop to be
            // published, not an invented animation or a hard-coded time.
            return EScriptStep::Repeat;
        }
	}
	else if (Op == TEXT("seek")) { SeekSeconds(FCString::Atod(*Arg)); UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op seek play_s=%.3f"), PlaySeconds); }
	else if (Op == TEXT("seekfinish"))
	{
		// Relative to the leader's chequered flag (needs the frames to be computed already).
		if (LeaderFinishFrame >= 0) { SeekSeconds(static_cast<double>(LeaderFinishFrame) / SimFrameHz + FCString::Atod(*Arg)); }
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op seekfinish play_s=%.3f finish_frame=%lld"), PlaySeconds, LeaderFinishFrame);
	}
	else if (Op == TEXT("live")) { GoLive(); }
	else if (Op == TEXT("waitgrid")) { if (GridShow < FCString::Atod(*Arg)) { return EScriptStep::Repeat; } }
	else if (Op == TEXT("seekgrid")) { if (GridShow < 0.0) { SetGridClock(FMath::Clamp(FCString::Atod(*Arg), -GridShowLength(), -0.001)); } }
	else if (Op == TEXT("select")) { SelectCar(FCString::Atoi(*Arg) - 1); }
	else if (Op == TEXT("nextpass")) { NextPass(); }
	else if (Op == TEXT("venueview")) { Run.VenueOverview = Arg; }
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Fixed views in the garage. */
ARaceSpectatorGameMode::EScriptStep ARaceSpectatorGameMode::RunGarageStep(const FString& Op, const FString& Arg)
{
	if (Op == TEXT("garagephoto") && Run.GaragePhotoCamera.bEnabled)
	{
        FGaragePhotoCamera Next;
        if (!Next.Parse(Arg) || Next.Width != Run.GaragePhotoCamera.Width || Next.Height != Run.GaragePhotoCamera.Height)
        {
            Fail(TEXT("Garage photo script requires a valid camera with the same viewport size"), 3);
            return EScriptStep::Repeat;
        }
        UCineCameraComponent* Cine = AppCam ? AppCam->GetCineCameraComponent() : nullptr;
        if (!Cine)
        {
            Fail(TEXT("Garage photo script camera is unavailable"), 3);
            return EScriptStep::Repeat;
        }
        GarageSetStudio(false);
        Run.GaragePhotoCamera = Next;
        ConfigureGaragePhotoLens(*Cine, Run.GaragePhotoCamera);
        GarageSetStudio(true);
	}
	else if (Op == TEXT("garagepose") && Run.bGarage)
	{
		// QA-only: "yaw,pitch,distance,focal[,focus]" so one launch can capture
		// calibrated reference views of a car (exterior view, auto-rotate off).
		TArray<FString> V;
		Arg.ParseIntoArray(V, TEXT(","));
		if (V.Num() >= 4)
		{
			GarageYaw = FCString::Atod(*V[0]);
			GaragePitch = FMath::Clamp(FCString::Atod(*V[1]), -45., 89.);
			GarageDist = FMath::Max(330., FCString::Atod(*V[2]));
			GarageQaFocal = FMath::Clamp(FCString::Atod(*V[3]), 10., 1200.);
			bGarageQaFocal = true;
			if (V.Num() >= 5) { GarageQaFocus = FCString::Atod(*V[4]); bGarageQaFocus = true; }
			bGarageAuto = false;
			GarageView = 0;
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op garagepose %s"), *Arg);
		}
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** What a viewer would press, through the real key bindings. */
ARaceSpectatorGameMode::EScriptStep ARaceSpectatorGameMode::RunInputStep(const FString& Op, const FString& Arg)
{
	const double Now = FPlatformTime::Seconds();
	if (Op == TEXT("key"))
	{
		// Through the player controller's input stack, so the key bindings themselves are exercised.
		const bool bShift = Arg.EndsWith(TEXT("+shift"));
		const FKey Key(*Arg.Replace(TEXT("+shift"), TEXT("")));
		NoteHudActivity(); // a scripted key stands for a real key press (the input watcher only sees Slate input)
		if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
		{
			// Shift goes down a frame before the key and everything is released at the next step,
			// as with a real keyboard (a chord reads the modifier state when the key is processed).
			if (bShift && !bShiftHeld)
			{
				PC->InputKey(FInputKeyEventArgs::CreateSimulated(EKeys::LeftShift, IE_Pressed, 1.f));
				bShiftHeld = true;
				return EScriptStep::Repeat; // same step again next frame
			}
			PC->InputKey(FInputKeyEventArgs::CreateSimulated(Key, IE_Pressed, 1.f));
			PendingRelease = Key;
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op key=%s"), *Arg);
		ScriptWaitUntil = Now + 0.3; // let the player input run before the next operation
	}
	else if (Op==TEXT("settingspanel")) { ToggleSettings(); }
	else if (Op==TEXT("hudsettings"))
	{
        if (Screen.Hud && PlaybackBarVisible() && !bCockpitMouseCaptured && HudActions->ToggleSettings)
            HudActions->ToggleSettings();
	}
	else if (Op==TEXT("hudpoke")) { NoteHudActivity(); }
	else if (Op==TEXT("cabinmouse"))
	{
        // Rehearse relative axes without a mouse button, through PlayerInput's real bindings.
        FString X,Y;
        if(APlayerController* PC=GetWorld()->GetFirstPlayerController(); PC && Arg.Split(TEXT(","),&X,&Y))
        {
            PC->InputKey(FInputKeyEventArgs::CreateSimulated(EKeys::MouseX,IE_Axis,FCString::Atof(*X),1));
            PC->InputKey(FInputKeyEventArgs::CreateSimulated(EKeys::MouseY,IE_Axis,-FCString::Atof(*Y),1));
        }
        ScriptWaitUntil=Now+.2;
	}
	else if (Op==TEXT("cabmotion"))
	{
        SetCabinMotion(FCString::Atof(*Arg));
        RaceAudio.SaveSettings();
	}
	else if (Op == TEXT("f12"))
	{
		KeyScreenshot();
		ScriptWaitUntil = Now + 0.5;
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Resolution and window mode. */
ARaceSpectatorGameMode::EScriptStep ARaceSpectatorGameMode::RunDisplayStep(const FString& Op, const FString& Arg)
{
	if (Op==TEXT("resolution"))
	{
        for(const auto& P : RaceDisplayPresets::Table)
            if(Arg==P.Command) { SetDisplayResolution(P.Output,P.bUpscaled); break; }
	}
	else if (Op==TEXT("displaymode"))
	{
        if(Arg==TEXT("window")) SetDisplayWindowMode(EWindowMode::Windowed);
        else if(Arg==TEXT("borderless")) SetDisplayWindowMode(EWindowMode::WindowedFullscreen);
        else if(Arg==TEXT("full")) SetDisplayWindowMode(EWindowMode::Fullscreen);
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Writes the state of one part for the checks. */
ARaceSpectatorGameMode::EScriptStep ARaceSpectatorGameMode::RunStateReportStep(const FString& Op, const FString& Arg)
{
	const double Now = FPlatformTime::Seconds();
	if (Op==TEXT("pitcrewstate"))
	{
        FString CrewReport;
        if(FSimAppOptions::Get().PitCrewReport.Read(CrewReport))
            PitCrew.WriteReport(CrewReport+TEXT(".")+Arg);
	}
	else if (Op==TEXT("settingsstate"))
	{
        FString Path;
        if(FSimAppOptions::Get().SettingsReport.Read(Path))
            FFileHelper::SaveStringToFile(SettingsReport(),*(Path+TEXT(".")+Arg));
	}
	else if (Op==TEXT("barstate"))
	{
        // Playback bar auto-hide state (and the bar's on-screen rectangle) for verification.
        FString Out;
        if(FSimAppOptions::Get().BarReport.Read(Out))
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("%s\tplay_s=%.2f\t%s\n"),*Arg,PlaySeconds,*BarAutoHideReport()),
                *Out,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
	}
	else if (Op==TEXT("perfreset"))
	{
        Reports.FrameMs.Reset(); Reports.GameMs.Reset(); Reports.RenderMs.Reset(); Reports.GpuMs.Reset(); Reports.PlaybackTiming.Reset();
	}
	else if (Op==TEXT("resstate"))
	{
        const FIntPoint V=GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport
            ? GEngine->GameViewport->Viewport->GetSizeXY() : FIntPoint::ZeroValue;
        const auto* S=GEngine ? GEngine->GetGameUserSettings() : nullptr;
        const FIntPoint P=S ? S->GetScreenResolution() : FIntPoint::ZeroValue;
        FString Out;
        if(FSimAppOptions::Get().ResolutionReport.Read(Out))
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("%s viewport=%dx%d chosen=%dx%d mode=%d scale=%.2f preset=%dx%d render=%dx%d upscale=%d view=%dx%d primary=%.4f secondary=%.4f desktop=%dx%d\n"),
                *Arg,V.X,V.Y,P.X,P.Y,S ? int32(S->GetFullscreenMode()) : -1,IConsoleManager::Get().FindConsoleVariable(TEXT("r.ScreenPercentage"))->GetFloat(),
                DisplayPreset.X,DisplayPreset.Y,DisplayRenderSize.X,DisplayRenderSize.Y,bDisplayUpscaled?1:0,
                DisplayProbe?DisplayProbe->ViewSize.X:0,DisplayProbe?DisplayProbe->ViewSize.Y:0,
                DisplayProbe?DisplayProbe->PrimaryFraction:0.f,DisplayProbe?DisplayProbe->SecondaryFraction:0.f,
                S?GetDisplayExtents(*S).Desktop.X:0,S?GetDisplayExtents(*S).Desktop.Y:0),
                *Out,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
	}
	else if (Op==TEXT("cabinstate"))
	{
        FString Out;
        if(FSimAppOptions::Get().CockpitMouseReport.Read(Out))
        {
            const auto* PC=GetWorld()->GetFirstPlayerController();
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("%s mode=%d capture=%d cursor=%d yaw=%.4f pitch=%.4f\n"),
                *Arg,bCockpit,bCockpitMouseCaptured,PC && PC->bShowMouseCursor,CabinYaw,CabinPitch)+
                FString::Printf(TEXT(" frame=%lld travel=%s angle=%s strength=%.2f "),ShownFrame(),
                    *CabinMotionNow.ToString(),*CabinMotionAngle.ToString(),CabinMotionStrength)+GT3RearView.Report()+TEXT("\n"),
                *Out,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
        }
	}
	else if (Op == TEXT("pose"))
	{
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pose label=%s play_s=%.6f frame=%lld hash=0x%016llx"), *Arg, PlaySeconds, ShownFrame(), PoseHash());
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Writes what the race screen shows. */
ARaceSpectatorGameMode::EScriptStep ARaceSpectatorGameMode::RunHudReportStep(const FString& Op, const FString& Arg)
{
	if (Op == TEXT("broadcaststate"))
	{
        FString Out;
        if (FSimAppOptions::Get().BroadcastHudReport.Read(Out))
        {
            UpdateHud();
            const FHudModel& M = *Screen.HudModel;
            FString Line = FString::Printf(
                TEXT("%s	frame=%lld	hud=%d	board=%d	controls=%d	paused=%d	reds=%d	phase=%s	story=%s	pair=%s	metric=%s\n"),
                *Arg, ShownFrame(), M.bShowRaceHud, M.bShowBoard, M.bShowControls, M.bPaused, M.RedLights,
                *M.RacePhase, *M.StoryLabel, *M.StoryDrivers, *M.StoryMetric);
            const APlayerController* PC = GetWorld()->GetFirstPlayerController();
            Line.RemoveFromEnd(TEXT("\n"));
            Line+=FString::Printf(TEXT("\tsub_en=%s\tsub_ja=%s"),*M.Subtitle.English,*M.Subtitle.Japanese);
            if(Screen.Hud) Line+=TEXT("\t")+Screen.Hud->RightRailReport();
            Line += FString::Printf(TEXT("\tcapture=%d\tcursor=%d\tsettings=%d\n"),
                bCockpitMouseCaptured, PC && PC->bShowMouseCursor, Screen.SettingsPanel.IsValid());
            FFileHelper::SaveStringToFile(Line, *Out, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(), FILEWRITE_Append);
        }
	}
	else if (Op == TEXT("boardstate"))
	{
		FString Out;
		if (FSimAppOptions::Get().BoardReport.Read(Out))
		{
			UpdateHud();
			const int64 I = ShownFrame();
			FString Line = FString::Printf(TEXT("%s shown=%d rows=%d frame=%lld expanded=%d"), *Arg, Screen.HudModel->bShowBoard, Screen.HudModel->NumRows, I, Screen.HudModel->bTowerExpanded);
			for (int32 R = 0; R < Screen.HudModel->NumRows; ++R)
			{
				const FTowerRow& Row = Screen.HudModel->Rows[R];
				Line += FString::Printf(TEXT(" row%d=%d,%d,%d,%s,%d"), R + 1, Row.Car + 1, Screen.HudModel->RowVisible(R), Row.PosDelta, *Row.State, Row.bClose);
			}
			for (int32 R = 0; R < Screen.HudModel->NumRows && I >= 0; ++R)
			{
				const FTowerRow& Row = Screen.HudModel->Rows[R];
				const auto* S = FindStatus(Recording->Get(I), static_cast<uint32>(Row.Car));
				Line += FString::Printf(TEXT(" %d:%s:%.5f"), Row.Car + 1, *Row.SpeedKmh, S ? S->speed_mps : -1.0);
			}
			Line += TEXT("\n");
			FFileHelper::SaveStringToFile(Line, *Out, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(), FILEWRITE_Append);
		}
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Goes to the first recorded exhaust burst or hard braking. */
ARaceSpectatorGameMode::EScriptStep ARaceSpectatorGameMode::RunGt3Step(const FString& Op, const FString& Arg)
{
	if (Op == TEXT("gt3fire"))
	{
        // Inspection only. Seek relative to the first actual recorded burst, never synthesize a flame.
        int32 Car=INDEX_NONE;
        int64 Start=INDEX_NONE;
        int32 Events=0;
        for(int64 I=0; I<Recording->NumPublished(); ++I)
        {
            const FSimFrame& F=Recording->Get(I);
            for(int32 C=0; C<int32(F.CarCount); ++C)
            {
                if(F.AfterfireAge[C]!=1) { continue; }
                ++Events;
                if(Start==INDEX_NONE) { Start=I; Car=C; }
            }
        }
        if(Start!=INDEX_NONE)
        {
            Run.VenueOverview=FString::Printf(TEXT("gt3rear%d"),Car+1);
            const int64 SeekFrame=FMath::Clamp<int64>(Start+FMath::Clamp(FCString::Atoi(*Arg),-60,60),0,Recording->NumPublished()-1);
            SeekSeconds(double(SeekFrame)/SimFrameHz);
            FString ReportPath;
            if(!(ReportPath = Reports.CmdGT3ReportPath).IsEmpty())
            {
                const FSimFrame& On=Recording->Get(Start);
                const FSimFrame& Sample=Recording->Get(SeekFrame);
                TArray<FString> Traces;
                for(int64 I=FMath::Max<int64>(0,Start-24); I<=Start; ++I)
                    Traces.Add(FString::Printf(TEXT("%.2f"),Recording->Get(I).Pedals[Car].throttle));
                FFileHelper::SaveStringToFile(FString::Printf(TEXT(
                    "events=%d car=%d start=%lld frame=%lld age=%d sample_rpm=%.1f trigger_rpm=%.1f trigger_speed=%.2f trigger_brake=%.3f throttle_trace=%s\n"),
                    Events,Car+1,Start,SeekFrame,Sample.AfterfireAge[Car],Sample.EngineRpm[Car],On.EngineRpm[Car],
                    On.Status[Car].speed_mps,On.Pedals[Car].brake,*FString::Join(Traces,TEXT(","))),
                    *(ReportPath+TEXT(".fire")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
            }
        }
	}
	else if (Op == TEXT("gt3brake"))
	{
        // Test-only: jump to the first sustained moving brake application of the selected model.
        const int32 Car=FMath::Clamp(FCString::Atoi(*Arg)-1,0,SimMaxCars-1);
        int64 Target=INDEX_NONE;
        double Peak=0.0;
        for(int64 I=243; I+3<Recording->NumPublished(); ++I)
        {
            const FSimFrame& F=Recording->Get(I);
            if(F.Status[Car].speed_mps<=10.0 || F.Pedals[Car].brake<=Peak) { continue; }
            bool bHeld=true;
            for(int32 Offset=-3; Offset<=3; ++Offset)
                bHeld &= GT3Effects.IsBrake(*Recording,I+Offset,Car);
            if(bHeld) { Target=I; Peak=F.Pedals[Car].brake; }
        }
        if(Target!=INDEX_NONE) { SeekSeconds(double(Target)/SimFrameHz); }
        FString SamplePath;
        if(!(SamplePath = Reports.CmdGT3ReportPath).IsEmpty())
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("frame=%lld\ncar=%d\npedal=%.6f\n"),Target,Car+1,
                Target==INDEX_NONE ? -1.0 : Recording->Get(Target).Pedals[Car].brake),
                *(SamplePath+TEXT(".sample")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Saves the picture; in the photo garage also where fixed points of the car landed. */
ARaceSpectatorGameMode::EScriptStep ARaceSpectatorGameMode::RunCaptureStep(const FString& Op, const FString& Arg)
{
	const double Now = FPlatformTime::Seconds();
	if (Op == TEXT("shot"))
	{
		const FString Path = FPaths::ConvertRelativePathToFull(
			FPaths::Combine(SimOutDir(), FString::Printf(TEXT("m3_%s.png"), *Arg)));
		if (Run.GaragePhotoCamera.bEnabled && !WriteGaragePhotoProjection(Path)) return EScriptStep::Repeat;
		FScreenshotRequest::RequestScreenshot(Path, true, false);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op shot=%s play_s=%.3f frame=%lld"), *Path, PlaySeconds, ShownFrame());
		ScriptWaitUntil = Now + 0.5; // the request is served at the end of a later frame
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

bool ARaceSpectatorGameMode::WriteGaragePhotoProjection(const FString& Path)
{
    const APlayerController* PC = GetWorld()->GetFirstPlayerController();
    const ULocalPlayer* Player = PC ? PC->GetLocalPlayer() : nullptr;
    const UGameViewportClient* ViewportClient = GetWorld()->GetGameViewport();
    const int32 Slot = GarageSlots.IsValidIndex(GarageIndex) ? GarageSlots[GarageIndex] : INDEX_NONE;
    FSceneViewProjectionData Projection;
    if (!Player || !ViewportClient || !ViewportClient->Viewport || !CarTransforms.IsValidIndex(Slot)
        || !Player->GetProjectionData(ViewportClient->Viewport, Projection))
    {
        Fail(TEXT("Road Sport garage photo projection is not available"), 3);
        return false;
    }
    const FIntRect Rect = Projection.GetConstrainedViewRect();
    const FMatrix Matrix = Projection.ComputeViewProjectionMatrix();
    // Vehicle-local witness points verify the actual rendered projection without moving the subject.
    const FVector Witnesses[] = {FVector(0,0,70), FVector(100,-65,40),
        FVector(-120,70,35), FVector(5,-45,125)};
    FString Measured = FString::Printf(TEXT("view_rect=%d,%d,%d,%d\n"),
        Rect.Min.X, Rect.Min.Y, Rect.Max.X, Rect.Max.Y);
    for (const FVector& Point : Witnesses)
    {
        const FVector World = CarTransforms[Slot].TransformPositionNoScale(Point);
        FVector2D Pixel;
        if (!FSceneView::ProjectWorldToScreen(World, Rect, Matrix, Pixel, true))
        {
            Fail(TEXT("Road Sport garage photo witness is behind the camera"), 3);
            return false;
        }
        Measured += FString::Printf(TEXT("%.3f,%.3f,%.3f,%.6f,%.6f\n"),
            Point.X, -Point.Y, Point.Z, Pixel.X, Pixel.Y);
    }
    if (!FFileHelper::SaveStringToFile(Measured, *(Path + TEXT(".projection.txt")),
        FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM))
    {
        Fail(TEXT("Could not write Road Sport garage photo projection report"), 3);
        return false;
    }
	return true;
}

void ARaceSpectatorGameMode::Quit()
{
	if (Phase == ERacePhase::Playing)
	{
		FinishRun();
	}
}

void ARaceSpectatorGameMode::ReleaseWheels()
{
	Wheels.Reset();
}

void ARaceSpectatorGameMode::ApplyPlayback(double Seconds)
{
	const int64 Published = Recording->NumPublished();
	if (Published == 0)
	{
		return;
	}
	const double FramePos = Seconds * SimFrameHz;
	const int64 F0 = FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(FramePos)), 0, Published - 1);
	const int64 F1 = FMath::Min<int64>(F0 + 1, Published - 1);
	const double Alpha = FMath::Clamp(FramePos - static_cast<double>(F0), 0.0, 1.0);
	const FSimFrame& A = Recording->Get(F0);
	const FSimFrame& B = Recording->Get(F1);
	const double VenueSeconds = GridShow < 0.0 ? GridShow : Seconds;
	VenueFacilities.UpdateCrowd(VenueSeconds,FVenueCrowdStimulus::FromRecording(*Recording,FVenueCrowdStimulus::PoseSeconds(Seconds)));
	// The start lights stay dark until the race's own countdown begins.
	if (GridShow < 0.0) { VenueFacilities.UpdateStartLights(0,0); }
	else { VenueFacilities.UpdateStartLights(A.SimTick,A.GreenTick); }
	VenueWind.Update(VenueSeconds);
	const int64 EffectFrame=FMath::Clamp<int64>(FMath::FloorToInt64(FramePos+1.0e-6),0,Published-1);
	if (!Run.bFormulaRace && !Run.bRoadRace) GT3Effects.ApplyLamps(*Recording,EffectFrame);
	else if (CourseLook::ClassTyreMarks()) ClassMarks.Apply(*Recording,EffectFrame);
	FWheelPlayback& W = *Wheels;
	if (F0 == W.LastFrame && F1 == W.LastNext && Alpha == W.LastAlpha) return;
	W.LastFrame = F0;
	W.LastNext = F1;
	W.LastAlpha = Alpha;

    PitCrew.Apply(*Recording,F0,F1,Alpha);
	const int32 Cars = FMath::Min<int32>(static_cast<int32>(A.CarCount), CarActors.Num());
	for (int32 C = 0; C < Cars; ++C)
	{
		const FCarPlacing P = PlaceCar(C, A, B, Alpha);
		if (Run.bRoadRace) RoadGrid.Apply(C,CarTransforms[C],*Recording,F0,F1,Alpha,PitCrew);
		else if (Run.bFormulaRace) FormulaGrid.Apply(C,CarTransforms[C],*Recording,F0,F1,Alpha,PitCrew);
		else
		{
			GT3Cockpit.Apply(C,*Recording,F0,F1,Alpha);
			MoveCarParts(C, P, A, B, Alpha);
		}
	}
}

/** Where the body of one car stands between two recorded frames. */
FCarPlacing ARaceSpectatorGameMode::PlaceCar(int32 C, const FSimFrame& A, const FSimFrame& B, double Alpha)
{
	const FWheelPlayback& W = *Wheels;
	FCarPlacing P;
    P.Model = (W.bModelledGT3 || Run.bRoadRace) ? &W.Style[W.CarStyle[C]] : nullptr;
    FTransform& TA = P.A;
    TA = CarTransform(A.Body[C], P.Model ? P.Model->CgHeight : Run.CgHeightM);
    FTransform& TB = P.B;
    TB = CarTransform(B.Body[C], P.Model ? P.Model->CgHeight : Run.CgHeightM);
    if(P.Model || Run.bFormulaRace)
    {
        // Real hub positions are already CG-relative. Translate body origin to
        // the axle midpoint so the original shell can scale around the right point.
        const double Cm=P.Model ? (P.Model->Distribution-.5)*P.Model->Wheelbase*100. : W.HubOffsetCm;
        TA.AddToTranslation(-TA.GetRotation().GetForwardVector()*Cm);
        TB.AddToTranslation(-TB.GetRotation().GetForwardVector()*Cm);
    }
	P.Loc = FMath::Lerp(TA.GetLocation(), TB.GetLocation(), Alpha)+
        FVector(0,0,PitCrew.BodyLiftCm(C));
    const FQuat PhysicsRot = FQuat::Slerp(TA.GetRotation(), TB.GetRotation(), Alpha);
    // Small visible compression at loaded kerbs only. The solvers' four hub
    // poses remain exact; only the shell settles by at most ~3 mm at a sill.
    const auto KerbRoll=[C](const FSimFrame& F)
    {
        if (!F.bWheelAudio || F.Status[C].speed_mps < 5.) return 0.;
        double Side[2]={0.,0.};
        for (int32 W=0; W<4; ++W)
        {
            const uint16 Q=F.WheelAudio[C][W];
            if ((Q&7)==2) Side[W&1]=FMath::Max(Side[W&1],FMath::Clamp(((Q>>3)&63)/63.-.26,0.,.74));
        }
        return (Side[0]-Side[1])*.25;
    };
    P.Rot=(PhysicsRot * FQuat(FVector::ForwardVector,
        FMath::DegreesToRadians(FMath::Lerp(KerbRoll(A),KerbRoll(B),Alpha)))).GetNormalized();
    CarTransforms[C] = FTransform(P.Rot, P.Loc, FVector(P.Model && !Run.bRoadRace ? P.Model->Wheelbase/2.75 : 1.,1.,1.));
	return P;
}

/** Hub, wheel and caliper pose of one corner. */
FWheelVisualPose ARaceSpectatorGameMode::WheelPoseAt(int32 Car, const FWheelPartBinding& Binding, const FCarPlacing& P,
	const FSimFrame& A, const FSimFrame& B, double Alpha) const
{
		const int32 WheelIndex = Car * WheelsPerCar + Binding.Corner;
		const SimPose& WA = A.Wheel[WheelIndex];
		const SimPose& WB = B.Wheel[WheelIndex];
		const FQuat WheelA = SimCoords::ToUeRotation(WA.orientation);
		const FQuat WheelB = SimCoords::ToUeRotation(WB.orientation);
		const FQuat BodyA = P.A.GetRotation();
		const FQuat BodyB = P.B.GetRotation();
		const FQuat CaliperA = CaliperRotation(BodyA, WheelA);
		const FQuat CaliperB = CaliperRotation(BodyB, WheelB);
		const FQuat Caliper = FQuat::Slerp(CaliperA, CaliperB, Alpha);
		const double SpeedMps = (A.Status[Car].speed_mps + B.Status[Car].speed_mps) * 0.5;
        const double LegacyOffset=P.Model ? 0. : Wheels->HubOffsetCm;
        const FVector HubA = SimCoords::ToUeLocation(WA.position) + BodyA.GetForwardVector() * LegacyOffset;
        const FVector HubB = SimCoords::ToUeLocation(WB.position) + BodyB.GetForwardVector() * LegacyOffset;
		return {
			FMath::Lerp(HubA, HubB, Alpha)+FVector(0,0,PitCrew.HubLiftCm(Car)),
			WheelRotation(Caliper, CaliperA.Inverse() * WheelA, CaliperB.Inverse() * WheelB,
                Alpha, SpeedMps*(1.-FMath::Max(A.BrakeSlip[Car][Binding.Corner],B.BrakeSlip[Car][Binding.Corner])/255.),
                Binding.TyreRadiusCm),
			Caliper};
}

/** Moves the separate meshes of a GT3 car: body, cabin, wheels, calipers. */
void ARaceSpectatorGameMode::MoveCarParts(int32 C, const FCarPlacing& P, const FSimFrame& A, const FSimFrame& B, double Alpha)
{
	const bool bWithdrawn = A.Status[C].run_state == SIM_RUN_WITHDRAWN;
	TOptional<FWheelVisualPose> WheelPoses[WheelsPerCar];
	const FRotator BodyEuler = P.Rot.Rotator();
	for (const FRenderPartBinding& Part : Wheels->RenderParts[C])
	{
		AActor* Actor = Part.Actor.Get();
		if (!Actor) continue;
		const FWheelPartBinding* Binding = Part.Wheel.IsSet() ? &Part.Wheel.GetValue() : nullptr;
		UStaticMeshComponent* Visual = Part.Visual.Get();
		FVector PartLoc = P.Loc;
		FQuat PartRot = P.Rot;
		if (Binding)
		{
			TOptional<FWheelVisualPose>& Pose = WheelPoses[Binding->Corner];
			if (!Pose.IsSet()) Pose = WheelPoseAt(C, *Binding, P, A, B, Alpha);
			PartRot = Binding->Part == EWheelPart::Caliper ? Pose->Caliper : Pose->Wheel;
			PartLoc = Pose->Hub - PartRot.RotateVector(Binding->Pivot * Actor->GetActorScale3D());
		}
		if (Visual)
		{
			const FTransform& Current = Visual->GetComponentTransform();
			if (Current.GetLocation() != PartLoc || !Current.GetRotation().Equals(PartRot, 1.e-6))
			{
				Visual->SetWorldLocationAndRotationNoPhysics(PartLoc, Binding ? PartRot.Rotator() : BodyEuler);
			}
		}
        const bool bWheelOff=Binding && (Binding->Part==EWheelPart::Tyre || Binding->Part==EWheelPart::Rim) &&
            PitCrew.WheelOff(C,Binding->Corner);
        const bool bHidePlaybackPart=bWithdrawn || bWheelOff || (OnlyCar != INDEX_NONE && C != OnlyCar);
		if (Actor->IsHidden() != bHidePlaybackPart) { Actor->SetActorHiddenInGame(bHidePlaybackPart); }
	}
}

void ARaceSpectatorGameMode::SetInspect(bool bOn)
{
	bInspect = bOn;
}

void ARaceSpectatorGameMode::UpdateCamera(float DeltaSeconds)
{
	if (!Camera || CarActors.Num() == 0)
	{
		return;
	}
	// Fixed position, long lens: pan to the nearest car within range, zoom to hold the framing.
	const FVector RigPos = Camera->GetActorLocation();
	int32 Best = INDEX_NONE;
	double BestDist = CameraFollowRangeCm;
	for (int32 C = 0; C < CarActors.Num(); ++C)
	{
		const double D = FVector::Dist(RigPos, CarTransforms[C].GetLocation());
		if (D < BestDist)
		{
			BestDist = D;
			Best = C;
		}
	}
	// No car in range: ease back to the level's framing (the grid / start-finish straight).
	const FRotator Desired = Best == INDEX_NONE
		? CameraHomeRot
		: (CarTransforms[Best].GetLocation() + FVector(0.0, 0.0, 80.0) - RigPos).Rotation();
	CameraRot = FMath::RInterpTo(CameraRot, Desired, DeltaSeconds, 4.0f);
	Camera->SetActorRotation(CameraRot);
	if (UCineCameraComponent* Cine = Camera->GetCineCameraComponent())
	{
		const float Want = Best == INDEX_NONE ? CameraHomeFocal
			: FMath::Clamp(static_cast<float>(Cine->Filmback.SensorWidth * (BestDist / 100.0) / CameraFrameWidthM), 24.f, 600.f);
		Cine->CurrentFocalLength = FMath::FInterpTo(Cine->CurrentFocalLength, Want, DeltaSeconds, 2.0f);
	}
}

void ARaceSpectatorGameMode::LogCoordSample(int64 FrameIndex)
{
	if (FrameIndex >= Recording->NumPublished())
	{
		return;
	}
	const FSimFrame& F = Recording->Get(FrameIndex);
	const SimPose& P = F.Body[0];
	const FVector L = SimCoords::ToUeLocation(P.position);
	const FQuat Q = SimCoords::ToUeRotation(P.orientation);
	const FVector Fw = Q.GetForwardVector(), Rt = Q.GetRightVector(), Up = Q.GetUpVector();
	UE_LOG(LogRaceSpectator, Display,
		TEXT("SIMAPP coord frame=%lld sim_pos=%.9g,%.9g,%.9g sim_quat=%.9g,%.9g,%.9g,%.9g ue_loc=%.9g,%.9g,%.9g ue_fwd=%.9g,%.9g,%.9g ue_right=%.9g,%.9g,%.9g ue_up=%.9g,%.9g,%.9g"),
		FrameIndex, P.position[0], P.position[1], P.position[2],
		P.orientation[0], P.orientation[1], P.orientation[2], P.orientation[3],
		L.X, L.Y, L.Z, Fw.X, Fw.Y, Fw.Z, Rt.X, Rt.Y, Rt.Z, Up.X, Up.Y, Up.Z);
}

void ARaceSpectatorGameMode::SetCabinMotion(float Value)
{
    if(!FMath::IsFinite(Value)) return;
    CabinMotionStrength=FMath::Clamp(Value,0.f,1.f);
    if(GConfig) GConfig->SetFloat(TEXT("RaceSpectator.Cockpit"),TEXT("MotionStrength"),CabinMotionStrength,GGameUserSettingsIni);
}

void ARaceSpectatorGameMode::ToggleTeamRadio()
{
    RaceAudio.ToggleRadio();
}

void ARaceSpectatorGameMode::ToggleCommentary()
{
    RaceAudio.ToggleCommentary();
}

void ARaceSpectatorGameMode::ToggleRaceAudio()
{
    RaceAudio.ToggleMute();
}

void ARaceSpectatorGameMode::FinishRun()
{
    RaceAudio.Stop();
    RaceAudio.Save();
	EndPlayback();
	const double PlayWall = FPlatformTime::Seconds() - Reports.PlayWallStart;
	const FRaceTotals Totals = HashRecording();
	ShutdownWorker(); // joins: worker fields below are final
	const uint64 LastTick = Recording->Get(Totals.HashFrames - 1).SimTick;
	LogTotals(Totals, PlayWall);
	LogPasses(LastTick);
	const int64 FinishFrame = FindFinishFrame();
	WriteCarReports();
	const FString DustLine = CountDust();
	WriteSceneReports();
	WriteRaceReport(Totals, FinishFrame, DustLine);
	WriteCameraReports();
	Reports.WriteTimingReport();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP finish_frame=%lld hud_finish_frame=%lld"), FinishFrame, LeaderFinishFrame);
	if (Run.bUseDirector) LogDirector();
	LogFlagFrames();
	for (int64 Frame : {int64(600), int64(3000), int64(9000)})
	{
		LogCoordSample(Frame);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP done exit=0"));
	FPlatformMisc::RequestExitWithStatus(false, 0);
}

/** Hashes the recorded body poses (the determinism digest) and counts what is not a number. */
FRaceTotals ARaceSpectatorGameMode::HashRecording() const
{
	FRaceTotals T;
	// Determinism evidence: FNV-1a 64 over the recorded body-pose bytes of frames 0..N
	// (same as tools/ue_build/ref_digest.py --mode frames).
	// Without -SimAppSeconds (scripted or interactive runs) every computed frame is hashed.
	T.HashFrames = Run.RunSeconds > 0.0
		? FMath::Min<int64>(static_cast<int64>(FMath::RoundToDouble(Run.RunSeconds * SimFrameHz)) + 1, Recording->NumPublished())
		: Recording->NumPublished();
	uint64 Digest = 0xcbf29ce484222325ull;
	for (int64 I = 0; I < T.HashFrames; ++I)
	{
		const FSimFrame& F = Recording->Get(I);
		T.Cars = F.CarCount;
		const uint8* Bytes = reinterpret_cast<const uint8*>(F.Body);
		const int64 N = static_cast<int64>(F.CarCount) * sizeof(SimPose);
		for (int64 B = 0; B < N; ++B)
		{
			Digest ^= Bytes[B];
			Digest *= 0x100000001b3ull;
		}
		for (uint32 C = 0; C < F.CarCount; ++C)
		{
			for (double V : F.Body[C].position) { T.NonFinite += FMath::IsFinite(V) ? 0 : 1; }
			for (double V : F.Body[C].orientation) { T.NonFinite += FMath::IsFinite(V) ? 0 : 1; }
		}
		for (uint32 W = 0; W < F.CarCount * 4; ++W)
		{
			for (double V : F.Wheel[W].position) { T.NonFinite += FMath::IsFinite(V) ? 0 : 1; }
			for (double V : F.Wheel[W].orientation) { T.NonFinite += FMath::IsFinite(V) ? 0 : 1; }
		}
	}
	T.Digest = Digest;
	return T;
}

void ARaceSpectatorGameMode::LogTotals(const FRaceTotals& T, double PlayWall) const
{
	const FSimFrame& Last = Recording->Get(T.HashFrames - 1);
	const double SimSecondsComputed = static_cast<double>(Recording->NumPublished() - 1) / SimFrameHz;
	const double Compute = Worker ? Worker->GetComputeSeconds() : 0.0;

	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP abi=%u"), Worker ? Worker->GetAbi() : 0u);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP cars=%u"), T.Cars);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP frames_hashed=%lld last_sim_tick=%llu"), T.HashFrames, Last.SimTick);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP nan=%lld"), T.NonFinite);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP digest=0x%016llx"), T.Digest);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP worker sim_s=%.2f compute_s=%.2f realtime_factor=%.2f"),
		SimSecondsComputed, Compute, Compute > 0.0 ? SimSecondsComputed / Compute : 0.0);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP playback race_s=%.2f wall_s=%.2f starved_frames=%d"),
		PlaySeconds, PlayWall, StarvedFrames);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("frame"), Reports.FrameMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("game"), Reports.GameMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("render"), Reports.RenderMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("gpu"), Reports.GpuMs));
	FString Top;
	for (uint32 I = 0; I < FMath::Min<uint32>(5, Last.ClassCount); ++I)
	{
		Top += FString::Printf(TEXT("%s%u"), I ? TEXT(",") : TEXT(""), Last.Classification[I]);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP class=%s"), *Top);
}

void ARaceSpectatorGameMode::LogPasses(uint64 LastTick) const
{
	// Passes completed within the hashed range (the worker may have computed further).
	TArray<SimPassEvent> AllPasses;
	if (Worker)
	{
		Worker->CopyPasses(0, AllPasses);
	}
	int32 Shown = 0;
	for (const SimPassEvent& P : AllPasses)
	{
		if (P.tick <= LastTick)
		{
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pass tick=%llu car=%u opp=%d"), P.tick, P.car, P.opponent);
			++Shown;
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP passes=%d (worker total %d)"), Shown, AllPasses.Num());
}

int64 ARaceSpectatorGameMode::FindFinishFrame() const
{
	// Finish: the first recorded frame in which the leader has completed TotalLaps.
	int64 FinishFrame = -1;
	if (Run.TotalLaps > 0)
	{
		for (int64 I = 0; I < Recording->NumPublished() && FinishFrame < 0; ++I)
		{
			const FSimFrame& F = Recording->Get(I);
			for (uint32 C = 0; C < F.CarCount; ++C)
			{
				if (F.Status[C].laps >= Run.TotalLaps + GridLineCrossings) { FinishFrame = I; break; }
			}
		}
	}
	return FinishFrame;
}

void ARaceSpectatorGameMode::WriteCarReports()
{
    if(!Reports.CmdGT3ReportPath.IsEmpty()) { GT3Effects.WriteReport(Reports.CmdGT3ReportPath); }
    FString WetReport;
    if(FSimAppOptions::Get().WetVisualReport.Read(WetReport)) { WetVisuals.WriteReport(WetReport); }
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP run_dust bound=%d dust_puffs_seen=%d smoke_puffs_seen=%d peak_puffs=%d"), RaceDust.IsBound()?1:0, RaceDust.DustPuffsSeen(), RaceDust.SmokePuffsSeen(), RaceDust.PuffPeak());
    UE_LOG(LogRaceSpectator, Display, TEXT("%s"), *CourseSmoke.Report());
	WriteModelReport();
    FString CockpitReport;
    if(FSimAppOptions::Get().GT3CockpitReport.Read(CockpitReport)) { GT3Cockpit.WriteReport(CockpitReport); }
	WriteBrakeReport();
}

void ARaceSpectatorGameMode::WriteModelReport() const
{
    FString ModelReport;
    if(!FSimAppOptions::Get().ModelReport.Read(ModelReport)) return;
    FString Data=TEXT("car,style,body_xscale,axles_m,limiter,peak_rpm,shift_count\n");
    const auto* Models=Wheels.Get();
    if(Models && Models->bModelledGT3)
        for(int32 C=0;C<SimMaxCars;++C)
        {
            const int32 S=GT3Cockpit.BodyStyle(C);
            double Peak=0.; int32 Shifts=0, PreviousGear=0;
            for(int64 J=0;J<Recording->NumPublished();++J)
            {
                const auto& Frame=Recording->Get(J);
                Peak=FMath::Max(Peak,Frame.EngineRpm[C]);
                const int32 New=Frame.Gear[C];
                Shifts+=PreviousGear>0 && New>0 && New!=PreviousGear; PreviousGear=New;
            }
            const auto& F=Recording->Get(0);
            const double W=FVector::DotProduct(
                SimCoords::ToUeLocation(F.Wheel[C*4].position)-SimCoords::ToUeLocation(F.Wheel[C*4+2].position),
                SimCoords::ToUeRotation(F.Body[C].orientation).GetForwardVector())*.01;
            Data+=FString::Printf(TEXT("%d,%d,%.6f,%.6f,%.0f,%.1f,%d\n"),C+1,S,CarTransforms[C].GetScale3D().X,
                W,Models->Style[S].Limiter,Peak,Shifts);
        }
    FFileHelper::SaveStringToFile(Data,*ModelReport);
}

void ARaceSpectatorGameMode::WriteBrakeReport() const
{
    FString BrakeReport;
    if(!FSimAppOptions::Get().BrakeSmokeReport.Read(BrakeReport)) return;
    int64 First=INDEX_NONE, Count=0, PeakFrame=INDEX_NONE;
    float Peak=0.f;
    for (int64 I=0; I<Recording->NumPublished(); ++I)
    {
        const auto& F=Recording->Get(I);
        if (F.LockCount && First==INDEX_NONE) First=I;
        Count+=F.LockCount;
        for (int32 E=0; E<F.LockCount; ++E)
            if (F.LockSmoke[E].Level>Peak) {Peak=F.LockSmoke[E].Level; PeakFrame=I;}
    }
    FFileHelper::SaveStringToFile(FString::Printf(TEXT("bound=%d events=%lld first=%lld peak=%f peak_frame=%lld"),
        BrakeLockSmoke.IsBound(),Count,First,Peak,PeakFrame),*BrakeReport);
}

FString ARaceSpectatorGameMode::CountDust()
{
	FString DustLine;
	if (RaceDust.IsBound() && Recording->NumPublished()>1)
	{
		// Census over the whole recording (read only): how much dust and smoke the race produces.
		const int64 Total=Recording->NumPublished();
		RaceDust.ResetCounters();
		for (int64 F=0; F<Total; F+=15) { RaceDust.Update(*Recording,F,Track,FVector(0,0,5000)); }
		DustLine=FString::Printf(TEXT("run_dust bound=1 dust_puffs=%d smoke_puffs=%d peak_puffs=%d first_dust_frame=%lld first_smoke_frame=%lld dust_st=%.1f,%.1f smoke_st=%.1f,%.1f dust_logged_gravel_share=%.3f\n"),
			RaceDust.DustPuffsSeen(),RaceDust.SmokePuffsSeen(),RaceDust.PuffPeak(),RaceDust.FirstDustFrame(),RaceDust.FirstSmokeFrame(),
			RaceDust.FirstDustST().X,RaceDust.FirstDustST().Y,RaceDust.FirstSmokeST().X,RaceDust.FirstSmokeST().Y,RaceDust.DustLoggedGravelShare());
	}
	return DustLine;
}

void ARaceSpectatorGameMode::WriteSceneReports()
{
    FString CrewReport;
    if(FSimAppOptions::Get().PitCrewReport.Read(CrewReport)) { PitCrew.WriteReport(CrewReport); }
    FString ImmersionReport;
    if(!FSimAppOptions::Get().ImmersionReport.Read(ImmersionReport)) return;
    // Immersion ideas 6, 8, 12, 15 and 17 (display and sound only). The census reads the recording.
    int64 YellowFrames=0; int32 YellowPeak=0; TSet<int32> YellowCars;
    TArray<FRaceYellowFlags::FHazard> Hazards;
    for(int64 F=0; F<Recording->NumPublished(); F+=30)
    {
        YellowFlags.Scan(*Recording,F,LeaderFinishFrame,Hazards);
        YellowFrames+=Hazards.Num()>0;
        YellowPeak=FMath::Max(YellowPeak,Hazards.Num());
        for(const auto& H:Hazards) YellowCars.Add(H.Car);
    }
    const FString Head=FString::Printf(TEXT("roster_enabled=%d\nyellow_census_samples_30f=%lld\nyellow_census_peak_cars=%d\nyellow_census_cars=%d\n"),
        RaceRoster::Enabled()?1:0,YellowFrames,YellowPeak,YellowCars.Num());
    FFileHelper::SaveStringToFile(Head+FRaceImpactFx::Census(*Recording)+BattlePip.Report()+RaceAudio.SurroundReport(),*ImmersionReport);
    YellowFlags.WriteReport(ImmersionReport);
    ImpactFx.WriteReport(ImmersionReport);
}

void ARaceSpectatorGameMode::WriteRaceReport(const FRaceTotals& T, int64 FinishFrame, const FString& DustLine) const
{
	const double Compute = Worker ? Worker->GetComputeSeconds() : 0.0;
	if (!Reports.CmdRaceReportPath.IsEmpty())
	{
		const FString Report=FString::Printf(TEXT(
			"cars=%u\nframes=%lld\nfinish_frame=%lld\nhud_finish_frame=%lld\nplay_s=%.3f\n"
			"compute_s=%.3f\nstarved_frames=%d\nnon_finite=%lld\n%s\n%s\n%s\n%s\n"),
			T.Cars,Recording->NumPublished(),FinishFrame,LeaderFinishFrame,PlaySeconds,Compute,
			StarvedFrames,T.NonFinite,*Stats(TEXT("frame"),Reports.FrameMs),*Stats(TEXT("game"),Reports.GameMs),
			*Stats(TEXT("render"),Reports.RenderMs),*Stats(TEXT("gpu"),Reports.GpuMs));
		FFileHelper::SaveStringToFile(Report+DustLine,*Reports.CmdRaceReportPath);
	}
}

void ARaceSpectatorGameMode::WriteCameraReports() const
{
	if (!Reports.InstantReplayReportPath.IsEmpty())
	{
		const FString Summary = FString::Printf(TEXT("replays_started=%d completed=%d interrupted=%d deferred=%d live_end=%.3f\n"),
			InstantReplay.Started, InstantReplay.Completed, InstantReplay.Interrupted, InstantReplay.Deferred, PlaySeconds);
		FFileHelper::SaveStringToFile(Summary + TEXT("race_s,picture_s,swap_s,confirmed_s,car,rival\n") + Reports.InstantReplaySamples,
			*Reports.InstantReplayReportPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	if (!Reports.LiveCameraReportPath.IsEmpty())
	{
		const FString Heading = TEXT("race_s,picture_s,dt,view_cut,replay,waiting,pause,kind,rig,car,x,y,z,pitch,yaw,roll,focal\n");
		FFileHelper::SaveStringToFile(Heading + Reports.LiveCameraReportRows, *Reports.LiveCameraReportPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	if (!Reports.BroadcastReportPath.IsEmpty())
	{
		const FString Heading = TEXT("t,car,car2,focus,rival,phase,lens,rig,cut,first_visible,second_visible,x,y,z,yaw,focal\n");
		FFileHelper::SaveStringToFile(Heading + Reports.BroadcastReportRows, *Reports.BroadcastReportPath,
			FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	if (!Reports.SightReportPath.IsEmpty())
	{
		const FString Heading = TEXT("race_s,dt,shot_start,kind,rig_kind,rig,car,car2,x,y,z,need_car,need_car2,sight_cm,lift_cm,pos_err_cm,car_s,car_t,car2_s,car2_t\n");
		FFileHelper::SaveStringToFile(Heading + Reports.SightReportRows, *Reports.SightReportPath,
			FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
		FFileHelper::SaveStringToFile(FString::Printf(TEXT("queries=%d total_ms=%.3f max_ms=%.3f\n"), Reports.SightQueries, Reports.SightMsTotal, Reports.SightMsMax),
			*(Reports.SightReportPath + TEXT(".cost.txt")), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
		FFileHelper::SaveStringToFile(FString(TEXT("t,rig,rig_kind,car,car2,lift_cm,car_s,car_t,speed,env_cm\n")) + Reports.SightQueryRows,
			*(Reports.SightReportPath + TEXT(".queries.csv")), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
}

/** What the director showed: passes seen, air time, cuts. */
void ARaceSpectatorGameMode::LogDirector()
{
	PassSeen.SetNumZeroed(DirPasses.Num());
	IncidentSeen.SetNumZeroed(Incidents.Num());
	int32 SwapPlayed = 0, SwapSeen = 0, DonePlayed = 0, DoneSeen = 0;
	for (int32 I = 0; I < PassSeen.Num(); ++I)
	{
		const uint8 B = PassSeen[I];
		SwapPlayed += (B & 1) ? 1 : 0; SwapSeen += (B & 2) ? 1 : 0;
		DonePlayed += (B & 4) ? 1 : 0; DoneSeen += (B & 8) ? 1 : 0;
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pass_cover car=%d opp=%d swap_t=%.2f done_t=%.2f swap_played=%d swap_seen=%d done_played=%d done_seen=%d"),
			DirPasses[I].Car, DirPasses[I].Opp, DirPasses[I].SwapT, DirPasses[I].DoneT, (B & 1) ? 1 : 0, (B & 2) ? 1 : 0, (B & 4) ? 1 : 0, (B & 8) ? 1 : 0);
	}
	{
		int32 DistinctCars = 0;
		for (double A : AirByCar) { DistinctCars += A >= 3.0 ? 1 : 0; }
		int32 Seen = 0;
		for (uint8 B : IncidentSeen) { Seen += B ? 1 : 0; }
		int32 ByKind[5] = {0, 0, 0, 0, 0};
		for (const FDirectorIncident& E : Incidents) { ++ByKind[E.bMinor ? 4 : FMath::Min<int32>(E.Kind, 3)]; }
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident_kinds off=%d spin=%d slow=%d retired=%d minor_off=%d ref_ready_t=%.1f"),
			ByKind[0], ByKind[1], ByKind[2], ByKind[3], ByKind[4], RefReadyT);
		const double Race = FMath::Max(AirRace, 1e-9);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_air version=%s race_s=%.1f battle_avail=%.3f air_battle=%.3f air_leader=%.3f air_onboard=%.3f distinct_cars=%d pingpong=%d mean_shot_s=%.2f wide_shots=%d wide_early=%d incidents=%d incident_seen=%d"),
			TEXT("v1"), AirRace, AirBattleAvail / Race, AirBattle / Race, AirLeader / Race, AirOnboard / Race,
			DistinctCars, AirPingPong, AirShots > 0 ? AirShotSum / AirShots : 0.0, AirWide, AirWideEarly, Incidents.Num(), Seen);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director cuts=%d short_cuts=%d shortest_cut_shot_s=%.2f longest_shot_s=%.2f pass_swap_seen=%d/%d pass_done_seen=%d/%d"),
		CutsCounted, CutsShort, CutsCounted > 0 ? ShortestCutShot : 0.0, LongestShot, SwapSeen, SwapPlayed, DoneSeen, DonePlayed);
}

void ARaceSpectatorGameMode::LogFlagFrames() const
{
	FString Flags;
	for (int32 C = 0; C < SimMaxCars; ++C)
	{
		Flags += FString::Printf(TEXT("%s%lld"), C ? TEXT(",") : TEXT(""), FlagFrame[C]);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP flag_frames=%s"), *Flags);
}

void ARaceSpectatorGameMode::Fail(const FString& What, int32 ExitCode)
{
	if (Screen.BroadcastIntro) TraceBroadcastIntro(TEXT("failed"));
	RemoveBroadcastIntro();
	EndPlayback();
	UE_LOG(LogRaceSpectator, Error, TEXT("SIMAPP error %s"), *What);
	if (!FApp::IsUnattended())
	{
		// A double-clicked package has no console: say why it is closing and where the log is.
		FMessageDialog::Open(EAppMsgType::Ok, FText::FromString(FString::Printf(
			TEXT("Race Spectator cannot start:\n%s\n\nLog: %s"), *What,
			*FPaths::ConvertRelativePathToFull(FPaths::ProjectLogDir()))));
	}
	ShutdownWorker();
	FPlatformMisc::RequestExitWithStatus(false, static_cast<uint8>(ExitCode));
}

void ARaceSpectatorGameMode::ShutdownWorker()
{
	if (Worker)
	{
		Worker->StopAndJoin();
	}
}

void ARaceSpectatorGameMode::EndPlay(const EEndPlayReason::Type EndPlayReason)
{
	// Saved results first, then what draws or plays, the widgets, and last the worker with its recording.
	LeaveSeries();
	EndStudio();
	GT3RearView.Stop(GetWorld());
	BattlePip.Stop();
	CloseStartMenuPrompt(false);
	if (Screen.SettingsPanel) CloseSettings(false);
	RaceAudio.Stop();
	PitCrew.Stop();
	RemoveGarageOverlay();
	HideLoading(); // the next world draws its own card from its first tick
	ReleaseWheels();
	RemoveStartMenu();
	RemoveBroadcastIntro();
	RemoveHud();
	ReleaseRecording();
	Super::EndPlay(EndPlayReason);
}

bool ARaceSpectatorGameMode::SetupTrackAndRigs()
{
	if (!BuildCircuit()) return false;
	if (Run.bCmdVenueWalls && !FSimAppOptions::Get().bNoVenueScenery)
	{
		FString PitJson;
		if (!BuildVenue(PitJson) || !PreparePitCrew(PitJson) || !BuildRoadDetail()) return false;
	}
	if (!LoadRigs()) return false;
	GiveRigsTo(*Director);
	if (!SpawnAppCamera()) return false;
	FindSectorBounds();
	DrawTrackMap();
	SpawnPip();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP rigs=%d lap_m=%.1f sectors=%d map=%d pip=%d"), RigS.Num(), Track.Length,
		LapSectorCount, bMapReady ? 1 : 0, PipCamActor.IsValid() ? 1 : 0);
	return true;
}

bool ARaceSpectatorGameMode::BuildCircuit()
{
	FString Error;
	if (!Track.Load(SimAssetsDir() / TEXT("tracks/aoyama_ring.frames.json"), Error) || !SpawnTrackMesh(GetWorld(), Track, Error, Run.bRaceRain, Run.bCmdVenueWalls))
	{
		Fail(FString::Printf(TEXT("track: %s"), *Error), 3);
		return false;
	}
	return true;
}

/** -SimAppVenueProbe=: how far the venue's construction got. */
void ARaceSpectatorGameMode::MarkVenue(const TCHAR* Step) const
{
	FString File;
	if (!FSimAppOptions::Get().VenueProbe.Read(File) || File.IsEmpty()) return;
	FFileHelper::SaveStringToFile(FString(Step) + TEXT("\n"), *File, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append);
}

bool ARaceSpectatorGameMode::BuildVenue(FString& PitJson)
{
    MarkVenue(TEXT("terrain-start"));
    const bool bPolish = !FSimAppOptions::Get().bNoVenuePolish;
    if (!VenueScene.Build(GetWorld(), Track,bPolish))
    {
        Fail(TEXT("cannot create Aoyama background terrain"), 3);
        return false;
    }
    MarkVenue(TEXT("terrain-ready"));
    bVenueSight = !FSimAppOptions::Get().bNoVenueSight;
    if (!FFileHelper::LoadFileToString(PitJson, *(SimAssetsDir() / TEXT("tracks/aoyama_ring.pit.json"))) ||
        !VenueFacilities.Build(GetWorld(),Track,VenueScene,PitJson,bPolish,VenueMotion::WindDirection(Run.Seed)))
    {
        MarkVenue(TEXT("facilities-failed"));
        Fail(TEXT("cannot create Aoyama trackside facilities"),3);
        return false;
    }
    MarkVenue(bPolish ? TEXT("facilities-polished") : TEXT("facilities-baseline"));
    MarkVenue(TEXT("facilities-ready"));
    if (bPolish && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1)
        VenueScreens.Build(GetWorld(),Track,VenueScene);
    VenueWind.Begin(GetWorld(),Run.Seed);
	return true;
}

bool ARaceSpectatorGameMode::PreparePitCrew(const FString& PitJson)
{
    if (!Run.bRoadRace || (Run.TotalLaps==8 && !FSimAppOptions::Get().bNoPitCrew))
    {
        const bool bCrewReady=PitCrew.Build(GetWorld(),Track,PitJson,Run.bFormulaRace,Run.TotalLaps==8,Run.bRoadRace,SimAssetsDir());
        if (Run.bRoadRace && !bCrewReady) { Fail(TEXT("cannot prepare Road Sport pit crew"),3); return false; }
    }
	return true;
}

bool ARaceSpectatorGameMode::BuildRoadDetail()
{
    if (!SpawnVenueRoadDetail(GetWorld(),Track,VenueScene))
    {
        MarkVenue(TEXT("road-markings-failed"));
        Fail(TEXT("cannot create Aoyama road markings"),3);
        return false;
    }
    MarkVenue(TEXT("road-markings-ready"));
	return true;
}

bool ARaceSpectatorGameMode::LoadRigs()
{
	FString Text;
	TSharedPtr<FJsonObject> Root;
	const FString RigPath = SimAssetsDir() / TEXT("tracks/aoyama_ring.cameras.json");
	if (!FFileHelper::LoadFileToString(Text, *RigPath)
		|| !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Root) || !Root.IsValid())
	{
		Fail(FString::Printf(TEXT("cannot read %s"), *RigPath), 3);
		return false;
	}
	for (const TSharedPtr<FJsonValue>& V : Root->GetArrayField(TEXT("cameras")))
	{
		const TSharedPtr<FJsonObject>& C = V->AsObject();
		const double S = C->GetNumberField(TEXT("s"));
		RigS.Add(S);
		const double Lateral = C->GetNumberField(TEXT("t"));
		RigLoc.Add(Track.ToUe(S, Lateral, C->GetNumberField(TEXT("height"))));
		LowRigLoc.Add(Track.ToUe(S, Lateral, 2.9));
	}
	return true;
}

/** The director chooses among these rigs, and asks here how high each must stand to see a car. */
void ARaceSpectatorGameMode::GiveRigsTo(IRaceDirector& Chooser)
{
	Chooser.SetRigs(RigS, Track.Length);
	if (bRigSight && bVenueSight)
	{
		// Rig choice and the tripod lift see the same wall/hill model, along the shot's path.
		Chooser.SetRigSight([this](int32 Rig, EBroadcastRig Kind, int32 Car, int32 Car2, double T) -> double
		{
			const TArray<FVector>& Eyes = Kind == EBroadcastRig::LowFixed ? LowRigLoc : RigLoc;
			const double Begin = FPlatformTime::Seconds();
			double Road = 0.0;
			const double Lift = Eyes.IsValidIndex(Rig) ? SightLift(Eyes[Rig], Rig, Car, Car2, T, &Road) : 0.0;
			const double Ms = (FPlatformTime::Seconds() - Begin) * 1000.0;
			Reports.SightMsTotal += Ms;
			Reports.SightMsMax = FMath::Max(Reports.SightMsMax, Ms);
			++Reports.SightQueries;
			if (!Reports.SightReportPath.IsEmpty() && Recording && Recording->NumPublished() > 0)
			{
				const SimCarStatus* S = FindStatus(Recording->Get(FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(T * SimFrameHz)),
					0, Recording->NumPublished() - 1)), static_cast<uint32>(FMath::Max(Car, 0)));
				Reports.SightQueryRows += FString::Printf(TEXT("%.3f,%d,%d,%d,%d,%.0f,%.1f,%.2f,%.1f,%.0f\n"), T, Rig, int32(Kind), Car, Car2, Lift,
					S ? S->s : -1.0, S ? S->t : 0.0, S ? S->speed_mps : 0.0, Road);
			}
			return Lift;
		});
	}
}

bool ARaceSpectatorGameMode::SpawnAppCamera()
{
	FActorSpawnParameters Params;
	Params.Name = TEXT("AppCam");
	AppCam = GetWorld()->SpawnActor<ACineCameraActor>(ACineCameraActor::StaticClass(), FTransform::Identity, Params);
	if (!AppCam)
	{
		Fail(TEXT("cannot spawn the app camera"), 3);
		return false;
	}
	if (UCineCameraComponent* Cine = AppCam->GetCineCameraComponent())
	{
		Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
		Cine->Filmback.SensorWidth = 23.76f;  // 16:9 so the frame is the viewport, no letterbox
		Cine->Filmback.SensorHeight = 13.365f;
		Cine->LensSettings.MinFocalLength = 10.f;
		Cine->LensSettings.MaxFocalLength = 1200.f;
        if (Run.GaragePhotoCamera.bEnabled)
        {
            const auto& Photo = Run.GaragePhotoCamera;
            ConfigureGaragePhotoLens(*Cine, Photo);
            UE_LOG(LogRaceSpectator, Display,
                TEXT("SIMAPP garage photo %s raster=%dx%d eye=%s rot=%s ortho_cm=%.3f focal_px=%.3f principal=(%.3f,%.3f)"),
                Photo.bOrtho ? TEXT("ortho") : TEXT("persp"), Photo.Width, Photo.Height,
                *Photo.Eye.ToString(), *Photo.Rotation.ToString(), Photo.OrthoWidthCm,
                Photo.FocalPx, Photo.PrincipalPx.X, Photo.PrincipalPx.Y);
        }
	}
	return true;
}

void ARaceSpectatorGameMode::FindSectorBounds()
{
	// Sector bounds for the display-only sector scan: the track's splits plus S/F.
	LapSectorBounds.Reset();
	LapSectorSfIdx = INDEX_NONE;
	LapSectorCount = 0;
	if (Track.Length > 0.0 && !Track.SectorSplits.IsEmpty())
	{
		for (const double F : Track.SectorSplits)
		{
			LapSectorBounds.Add(F * Track.Length);
		}
		double Sf = FMath::Fmod(Track.StartFinishS, Track.Length);
		if (Sf < 0.0) { Sf += Track.Length; }
		LapSectorBounds.Add(Sf);
		LapSectorBounds.Sort();
		TArray<double> Unique;
		for (const double B : LapSectorBounds)
		{
			if (Unique.IsEmpty() || FMath::Abs(B - Unique.Last()) > 1e-6) { Unique.Add(B); }
		}
		LapSectorBounds = Unique;
		LapSectorCount = LapSectorBounds.Num();
		for (int32 I = 0; I < LapSectorCount; ++I)
		{
			if (FMath::Abs(LapSectorBounds[I] - Sf) <= 1e-6) { LapSectorSfIdx = I; }
		}
		if (LapSectorSfIdx == INDEX_NONE)
		{
			LapSectorBounds.Reset();
			LapSectorCount = 0;
		}
	}
}

void ARaceSpectatorGameMode::DrawTrackMap()
{
	// Track-map centreline, normalized once (stations are sim x/z on the ground plane).
	MapLinePts.Reset();
	bMapReady = false;
	if (Track.Stations.Num() >= 2 && Track.Length > 0.0)
	{
		double MinX = TNumericLimits<double>::Max(), MaxX = -MinX, MinZ = MinX, MaxZ = -MinX;
		for (const FTrackStation& St : Track.Stations)
		{
			MinX = FMath::Min(MinX, St.Pos.X); MaxX = FMath::Max(MaxX, St.Pos.X);
			MinZ = FMath::Min(MinZ, St.Pos.Z); MaxZ = FMath::Max(MaxZ, St.Pos.Z);
		}
		const double PadX = (MaxX - MinX) * 0.04, PadZ = (MaxZ - MinZ) * 0.04;
		MapMinX = MinX - PadX;
		MapMinZ = MinZ - PadZ;
		MapInvX = 1.0 / FMath::Max(1.0, (MaxX - MinX) + 2.0 * PadX);
		MapInvZ = 1.0 / FMath::Max(1.0, (MaxZ - MinZ) + 2.0 * PadZ);
		const int32 Stride = FMath::Max(1, Track.Stations.Num() / 360);
		for (int32 I = 0; I < Track.Stations.Num(); I += Stride)
		{
			const FTrackStation& St = Track.Stations[I];
			MapLinePts.Add(FVector2D((St.Pos.X - MapMinX) * MapInvX, (St.Pos.Z - MapMinZ) * MapInvZ));
		}
		bMapReady = MapLinePts.Num() >= 2;
	}
}

/** PiP camera + capture target (held at the subject car's onboard pose each frame). */
void ARaceSpectatorGameMode::SpawnPip()
{
	FActorSpawnParameters PipParams;
	PipParams.Name = TEXT("PipCam");
	PipCamActor = GetWorld()->SpawnActor<ACineCameraActor>(ACineCameraActor::StaticClass(), FTransform::Identity, PipParams);
	PipRT = NewObject<UTextureRenderTarget2D>(this);
	if (PipCamActor.IsValid() && PipRT.IsValid())
	{
		PipRT->InitCustomFormat(640, 360, PF_B8G8R8A8, false);
		PipRT->UpdateResource();
		PipCapture = NewObject<USceneCaptureComponent2D>(PipCamActor.Get());
		PipCapture->SetupAttachment(PipCamActor->GetRootComponent());
		PipCapture->RegisterComponent();
		PipCapture->TextureTarget = PipRT.Get();
		PipCapture->CaptureSource = SCS_FinalColorLDR;
		PipCapture->FOVAngle = 55.f;
		PipCapture->bCaptureEveryFrame = false;
		PipCapture->bCaptureOnMovement = false;
		// Same lean setup as FRaceBattlePip: without it every capture is a full second view (shadows, Lumen).
		PipCapture->bAlwaysPersistRenderingState = false;
		PipCapture->MaxViewDistanceOverride = 12000.f;
		PipCapture->LODDistanceFactor = 2.f;
		PipCapture->ShowFlags.SetDynamicShadows(false);
		PipCapture->ShowFlags.SetMotionBlur(false);
		PipCapture->ShowFlags.SetEyeAdaptation(false);
		PipCapture->ShowFlags.SetBloom(false);
		PipCapture->ShowFlags.SetScreenSpaceReflections(false);
		PipCapture->ShowFlags.SetAmbientOcclusion(false);
		PipCapture->ShowFlags.SetVolumetricFog(false);
		PipCapture->PostProcessSettings.bOverride_DynamicGlobalIlluminationMethod = true;
		PipCapture->PostProcessSettings.DynamicGlobalIlluminationMethod = EDynamicGlobalIlluminationMethod::None;
		PipCapture->PostProcessSettings.bOverride_ReflectionMethod = true;
		PipCapture->PostProcessSettings.ReflectionMethod = EReflectionMethod::None;
		PipCapture->PostProcessBlendWeight = 1.f;
	}
	else
	{
		PipCamActor.Reset();
		PipCapture.Reset();
		PipRT.Reset();
		bPipEnabled = false;
	}
}

void ARaceSpectatorGameMode::BuildDirectorInput(int64 FrameIdx, FDirectorInput& Out)
{
	const FSimFrame& F = Recording->Get(FrameIdx);
	Out.T = PlaySeconds;
	Out.CarS.Init(0.0, SimMaxCars);
	Out.Traffic.SetNum(SimMaxCars);
	const int64 PitAgo = FrameIdx - 6 * SimFrameHz;
	const FSimFrame* BeforePit = PitAgo >= 0 ? &Recording->Get(PitAgo) : nullptr;
	for (uint32 I = 0; I < F.CarCount; ++I)
	{
		const auto& S = F.Status[I];
		if (S.car >= static_cast<uint32>(SimMaxCars)) continue;
		Out.CarS[S.car] = S.s;
		{
			auto& C = Out.Traffic[S.car];
			// S may be wrapped or unwrapped depending on the sim's track projection.
			const double Local = FMath::Fmod(FMath::Fmod(S.s, Track.Length) + Track.Length, Track.Length);
			C.ProgressM = static_cast<double>(S.laps) * Track.Length + Local;
			C.LateralM = S.t;
			C.SpeedMps = S.speed_mps;
			C.Position = static_cast<int32>(S.position);
			C.Pit = static_cast<uint8>(S.pit_phase);
			C.bRunning = S.run_state == SIM_RUN_RUNNING;
			if (C.Pit == SIM_PIT_IN_LANE || C.Pit == SIM_PIT_STATIONARY)
			{
				FVector Eye, Aim;
				C.bPitCrewReady = PitCrew.Camera(S.car, Eye, Aim, false);
			}
			const auto* Old = BeforePit ? FindStatus(*BeforePit, S.car) : nullptr;
			C.PitAgo = Old ? static_cast<uint8>(Old->pit_phase) : C.Pit;
		}
	}
	for (uint32 I = 0; I < F.ClassCount; ++I)
	{
		const uint32 Car = F.Classification[I];
		// Order indexes Traffic and CarS (SimMaxCars long) in the director: skip ids outside, as the status loop does.
		if (Car >= static_cast<uint32>(SimMaxCars)) continue;
		const SimCarStatus* S = FindStatus(F, Car);
		Out.Order.Add(static_cast<int32>(Car));
		Out.RunningByPos.Add(S && S->run_state == SIM_RUN_RUNNING);
		Out.IntervalByPos.Add(I > 0 && S ? TimeBehind(FrameIdx, F.Classification[I - 1], *S) : std::numeric_limits<double>::quiet_NaN());
		Out.PitPhaseByPos.Add(S ? static_cast<uint8>(S->pit_phase) : 0);
		Out.RunStateByPos.Add(S ? static_cast<uint8>(S->run_state) : 0);
		{
			// The same pair 5 s earlier (v1 closing rate).
			const int64 Ago = FrameIdx - 5 * SimFrameHz;
			const SimCarStatus* SA = Ago >= 0 ? FindStatus(Recording->Get(Ago), Car) : nullptr;
			Out.IntervalAgoByPos.Add(I > 0 && SA ? TimeBehind(Ago, F.Classification[I - 1], *SA) : std::numeric_limits<double>::quiet_NaN());
		}
	}
    Out.ComparePitA=PitCompareView.A;
    Out.ComparePitB=PitCompareView.B;
    Out.ComparePitStage=static_cast<uint8>(PitCompareView.Stage);
    Out.bComparePitALeads=PitCompareView.After>=0.;
	Out.Passes = DirPasses;
	Out.Incidents = Incidents;
	Out.bPreGreen = F.GreenTick == TNumericLimits<uint64>::Max() || F.SimTick < F.GreenTick;
	Out.GreenT = FMath::Max(GreenT, 0.0);

	// The finish: from the leader's last lap with 12 s or less to the line until 4 s after the flag.
	if (F.ClassCount > 0 && Run.TotalLaps > 0 && Track.Length > 0.0)
	{
		const uint32 Lead = F.Classification[0];
		const SimCarStatus* S = FindStatus(F, Lead);
		bool bFinish = false;
		if (LeaderFinishFrame >= 0 && FrameIdx >= LeaderFinishFrame)
		{
			bFinish = FrameIdx <= LeaderFinishFrame + 4 * SimFrameHz;
		}
		else if (S && S->run_state == SIM_RUN_RUNNING && RacingLaps(S->laps) + 1 == Run.TotalLaps)
		{
			const double Local = FMath::Fmod(FMath::Fmod(S->s, Track.Length) + Track.Length, Track.Length);
			bFinish = (Track.Length - Local) / FMath::Max(1.0, static_cast<double>(S->speed_mps)) <= 12.0;
		}
		if (bFinish)
		{
			Out.FinishCar = static_cast<int32>(Lead);
			if (Out.IntervalByPos.IsValidIndex(1) && FMath::IsFinite(Out.IntervalByPos[1]) && Out.IntervalByPos[1] < 1.5)
			{
				Out.FinishCar2 = static_cast<int32>(F.Classification[1]);
			}
		}
	}
}

void ARaceSpectatorGameMode::ScanIncidents()
{
	// Director v1: incidents found in the recording, frame by frame as it is published (the same
	// for every playback, so seeking shows the same facts). Read-only.
	if (Track.Stations.Num() < 2)
	{
		return;
	}
	if (RefBins.Num() == 0)
	{
		RefBins.SetNum(FMath::Max(1, FMath::CeilToInt32(Track.Length / RefBinM)));
	}
	const int64 Published = Recording->NumPublished();
	for (; IncidentScanned < Published; ++IncidentScanned)
	{
		const FSimFrame& F = Recording->Get(IncidentScanned);
		const double T = static_cast<double>(IncidentScanned) / SimFrameHz;
		const int32 N = FMath::Min<int32>(static_cast<int32>(F.CarCount), SimMaxCars);
		if (GreenT < 0.0)
		{
			for (int32 C = 0; C < N; ++C)
			{
				if (F.Status[C].speed_mps > 1.0) { GreenT = T; break; }
			}
			if (GreenT < 0.0) { continue; }
		}
		for (int32 C = 0; C < N; ++C)
		{
			const SimCarStatus& S = F.Status[C];
			const uint32 Car = S.car;
			if (Car >= static_cast<uint32>(SimMaxCars)) { continue; }
			if (S.run_state != SIM_RUN_RUNNING)
			{
				if (LastRunState[Car] == SIM_RUN_RUNNING)
				{
					Incidents.Add({T, T + 8.0, static_cast<int32>(Car), 3});
					UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident t=%.2f car=%u kind=retired"), T, Car);
					IncidentNotes.Add({IncidentScanned, static_cast<int32>(Car), FRaceIncidentNote::Retired, false, static_cast<uint8>(S.dnf_reason)});
				}
				LastRunState[Car] = S.run_state;
				IncidentOpen[Car] = false;
				continue;
			}
			LastRunState[Car] = S.run_state;
			const FTrackStation St = Track.At(S.s);
			// The normal speed at this place: median of every car's entry speed into this 10 m bin
			// (64-sample ring, forward scan only, so the same recording gives the same answer).
			const int32 Bin = FMath::Clamp(static_cast<int32>(FMath::Fmod(FMath::Fmod(S.s, Track.Length) + Track.Length, Track.Length) / RefBinM), 0, RefBins.Num() - 1);
			const bool bRacing = S.pit_phase == SIM_PIT_RACING;
			if (bRacing && Bin != RefLastBin[Car])
			{
				FRefBin& RB = RefBins[Bin];
				if (RB.Samples.Num() < 64) { RB.Samples.Add(S.speed_mps); }
				else { RB.Samples[RB.Next] = S.speed_mps; }
				RB.Next = (RB.Next + 1) % 64;
				++RB.Count;
				TArray<double> Sorted = RB.Samples;
				Sorted.Sort();
				RB.Median = Sorted[Sorted.Num() / 2];
				if (RB.Count == 24) { ++RefBinsReady; }
				if (RefBinsReady == RefBins.Num() && RefReadyT < 0.0)
				{
					RefReadyT = T;
					UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident_ref ready_t=%.2f bins=%d"), T, RefBins.Num());
				}
			}
			RefLastBin[Car] = Bin;
			const FRefBin& Ref = RefBins[Bin];
			const bool bRef = Ref.Count >= 24 && Ref.Median > 1.0;
			const double Width = S.t > 0.0 ? St.WidthLeft : St.WidthRight;
			OffRun[Car] = FMath::Abs(S.t) > Width + 1.0 ? OffRun[Car] + 1 : 0;
			// The pit road lies outside the track width: a car pitting (or on the pit road) is not off.
			if (!bRacing) { OffRun[Car] = 0; }
			const bool bOff = OffRun[Car] >= SimFrameHz / 2;
			// Heading against the track direction (sim frame: body +X is forward).
			const FVector3d Tan = (Track.At(S.s + 0.5).Pos - Track.At(S.s - 0.5).Pos).GetSafeNormal();
			const SimPose& P = F.Body[C]; // same array index as F.Status[C] (spawn order)
			const FQuat4d Q(P.orientation[0], P.orientation[1], P.orientation[2], P.orientation[3]);
			const FVector3d Fwd = Q.RotateVector(FVector3d(1.0, 0.0, 0.0));
			const double Yaw = FMath::Atan2(FVector3d::DotProduct(Fwd, St.Lateral), FVector3d::DotProduct(Fwd, Tan));
			const bool bSpin = bRacing && FMath::Abs(Yaw) > 0.8;
			const bool bSlowNow = T >= GreenT + 20.0 && bRacing && bRef && S.speed_mps < 0.6 * Ref.Median;
			SlowRun[Car] = bSlowNow ? SlowRun[Car] + 1 : 0;
			const bool bSlow = SlowRun[Car] >= SimFrameHz;
			const bool bOffSlow = bRef && S.speed_mps < 0.8 * Ref.Median;
			const bool bActive = bOff || bSpin || bSlow;
			if (bActive && !IncidentOpen[Car])
			{
				const uint8 Kind = bSpin ? 1 : bSlow ? 2 : 0;
				const bool bMinor = Kind == 0 && !bOffSlow;
				const int32 Last = LastIncident[Car];
				if (Last != INDEX_NONE && Incidents[Last].Kind != 3 && T - Incidents[Last].EndT <= 10.0)
				{
					Incidents[Last].EndT = T; // the same incident continues
					if (!bMinor && Incidents[Last].bMinor)
					{
						Incidents[Last].bMinor = false;
						Incidents[Last].Kind = Kind;
					}
				}
				else
				{
					const double Start = Kind == 0 ? T - 0.5 : Kind == 2 ? T - 1.0 : T;
					FDirectorIncident E{Start, T, static_cast<int32>(Car), Kind};
					E.bMinor = bMinor;
					LastIncident[Car] = Incidents.Add(E);
					static const TCHAR* Kinds[] = {TEXT("off"), TEXT("spin"), TEXT("slow")};
					UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident t=%.2f car=%u kind=%s minor=%d"), Start, Car, Kinds[Kind], bMinor ? 1 : 0);
				}
			}
			if (bActive && LastIncident[Car] != INDEX_NONE)
			{
				Incidents[LastIncident[Car]].EndT = T;
			}
			// Commentary notes: each thing that happens inside one activation, once, when it first shows.
			{
				uint8& Noted = IncidentNoted[Car];
				const auto Note = [&](uint8 Bit, uint8 Kind, bool bMinor)
				{
					Noted |= Bit;
					IncidentNotes.Add({IncidentScanned, static_cast<int32>(Car), Kind, bMinor, 0});
				};
				if (bActive)
				{
					if (bOff && !(Noted & 1)) { Note(1, FRaceIncidentNote::Off, !bOffSlow); }
					if (bSpin && !(Noted & 2)) { Note(2, FRaceIncidentNote::Spin, false); }
					if (bSlow && !(Noted & 4)) { Note(4, FRaceIncidentNote::Slow, false); }
					if (FMath::Abs(Yaw) >= 1.57 && !(Noted & 8)) { Note(8, FRaceIncidentNote::Turned, false); }
				}
				else if (Noted)
				{
					Note(0, FRaceIncidentNote::End, false);
					Noted = 0;
				}
			}
			IncidentOpen[Car] = bActive;
		}
		NoteContactsAndYellows(F, N);
	}
}

void ARaceSpectatorGameMode::NoteContactsAndYellows(const FSimFrame& F, int32 N)
{
	// Common gaps item 3 (docs/commentary-common-gaps.md), for the commentary only. A new car/car touch: the
	// solver keeps the strongest contact so far for each car, so a new one shows as a change in it (the same
	// test as RaceImpactFx). The other car is the nearest running car within 8 m along and 3.5 m across.
	if (IncidentScanned >= 1 && Track.Length > 0.0)
	{
		const FSimFrame& E = Recording->Get(IncidentScanned - 1);
		for (int32 C = 0; C < N; ++C)
		{
			const FSimGrime& G = F.Grime[C];
			const FSimGrime& H = E.Grime[C];
			if (G.Scuff == 0 || (G.Scuff == H.Scuff && G.ContactX == H.ContactX && G.ContactY == H.ContactY && G.ContactZ == H.ContactZ))
			{
				continue;
			}
			const SimCarStatus& S = F.Status[C];
			if (S.run_state != SIM_RUN_RUNNING || S.car >= static_cast<uint32>(SimMaxCars)) { continue; }
			int32 Other = INDEX_NONE;
			double Best = TNumericLimits<double>::Max();
			for (int32 J = 0; J < N; ++J)
			{
				const SimCarStatus& O = F.Status[J];
				if (J == C || O.run_state != SIM_RUN_RUNNING || O.car >= static_cast<uint32>(SimMaxCars)) { continue; }
				double D = FMath::Fmod(O.s - S.s, Track.Length);
				if (D > Track.Length * 0.5) { D -= Track.Length; }
				else if (D < -Track.Length * 0.5) { D += Track.Length; }
				const double Across = FMath::Abs(O.t - S.t);
				if (FMath::Abs(D) < 8.0 && Across < 3.5 && FMath::Abs(D) + Across < Best) { Best = FMath::Abs(D) + Across; Other = J; }
			}
			if (Other == INDEX_NONE) { continue; }
			const int32 Car = static_cast<int32>(S.car), Car2 = static_cast<int32>(F.Status[Other].car);
			const int32 Key = FMath::Min(Car, Car2) * SimMaxCars + FMath::Max(Car, Car2);
			const int64* Last = ContactNoted.Find(Key);
			if (Last && IncidentScanned - *Last < 10 * SimFrameHz) { continue; }
			ContactNoted.Add(Key, IncidentScanned);
			FRaceIncidentNote Note{IncidentScanned, Car, FRaceIncidentNote::Contact, false, 0};
			Note.Car2 = Car2;
			IncidentNotes.Add(Note);
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident frame=%lld car=%d car2=%d kind=contact"), IncidentScanned, Car, Car2);
		}
	}
	// A car the yellow-flag display starts to show as stopped (the same scan as the flags themselves).
	YellowFlags.Scan(*Recording, IncidentScanned, LeaderFinishFrame, YellowScratch);
	uint32 Now = 0;
	for (const FRaceYellowFlags::FHazard& H : YellowScratch)
	{
		if (H.Car >= 0 && H.Car < 32) { Now |= 1u << H.Car; }
	}
	for (int32 Car = 0; Car < 32; ++Car)
	{
		if ((Now & ~YellowNoted) & (1u << Car))
		{
			IncidentNotes.Add({IncidentScanned, Car, FRaceIncidentNote::Yellow, false, 0});
		}
	}
	YellowNoted = Now;
}

void ARaceSpectatorGameMode::ResetAirTime()
{
	AirByCar.Init(0.0, SimMaxCars);
}

void ARaceSpectatorGameMode::AccumulateAir(const FDirectorInput& In, bool bNewShot, bool bCounted)
{
	// Evidence for docs/director-v1.md rows A5-A11, measured independently of the director's own
	// labels, from green to the leader's chequered flag, in race time while playing.
	const FShot& Shot = Director->Shot();
	if (bNewShot && bCounted && !Shot.Story.IsEmpty())
	{
		const double* SE = AirStoryEnd.Find(Shot.Story);
		const double* CE = AirCarEnd.Find(Shot.Car);
		const bool bBack = (SE && In.T - *SE < 10.0) || (CE && In.T - *CE < 10.0);
		AirPingPong += bBack && !Shot.bUrgent && Director->Previous().Story != Shot.Story ? 1 : 0;
	}
	if (bNewShot && bCounted)
	{
		const FShot& P = Director->Previous();
		if (P.Story != Shot.Story)
		{
			AirStoryEnd.Add(P.Story, In.T);
			AirCarEnd.Add(P.Car, In.T);
		}
		AirShotSum += Shot.StartT - P.StartT;
		++AirShots;
	}
	if (bNewShot && Shot.bWide)
	{
		++AirWide;
		AirWideEarly += GreenT >= 0.0 && In.T <= GreenT + 25.0 ? 1 : 0;
	}
	const double Dt = static_cast<double>(GetWorld()->GetDeltaSeconds()) * (bPaused ? 0.0 : Speed);
	const bool bRacing = GreenT >= 0.0 && In.T >= GreenT && (LeaderFinishFrame < 0 || In.T * SimFrameHz < LeaderFinishFrame);
	if (Dt <= 0.0 || !bRacing || Director->IsManual())
	{
		return;
	}
	AirRace += Dt;
	TArray<double> Ahead, Behind;
	Ahead.Init(NAN, SimMaxCars);
	Behind.Init(NAN, SimMaxCars);
	bool bAvail = false;
	for (int32 Pos = 1; Pos < In.Order.Num(); ++Pos)
	{
		const double G = In.IntervalByPos[Pos];
		if (!In.RunningByPos[Pos] || !In.RunningByPos[Pos - 1]) { continue; }
		Ahead[In.Order[Pos]] = G;
		Behind[In.Order[Pos - 1]] = G;
		bAvail |= FMath::IsFinite(G) && G < 1.0;
	}
	auto Close = [&](int32 Car)
	{
		return Car >= 0 && Car < SimMaxCars && ((FMath::IsFinite(Ahead[Car]) && Ahead[Car] < 1.0) || (FMath::IsFinite(Behind[Car]) && Behind[Car] < 1.0));
	};
	bool bPassWin = false;
	for (const FDirectorPass& P : DirPasses)
	{
		const bool bOpen = (In.T >= P.SwapT - 4.0 && In.T <= P.SwapT + 2.0) || FMath::Abs(In.T - P.DoneT) <= 2.0;
		bPassWin |= bOpen && (Shot.Car == P.Car || Shot.Car == P.Opp || Shot.Car2 == P.Car || Shot.Car2 == P.Opp);
	}
	const bool bBattle = Close(Shot.Car) || Close(Shot.Car2) || bPassWin;
	AirBattleAvail += bAvail ? Dt : 0.0;
	AirBattle += bBattle ? Dt : 0.0;
	AirLeader += In.Order.Num() > 0 && Shot.Car == In.Order[0] && !bBattle ? Dt : 0.0;
	AirOnboard += Shot.Kind == ECamKind::Onboard ? Dt : 0.0;
	if (AirByCar.IsValidIndex(Shot.Car)) { AirByCar[Shot.Car] += Dt; }
	IncidentSeen.SetNumZeroed(Incidents.Num());
	for (int32 I = 0; I < Incidents.Num(); ++I)
	{
		IncidentSeen[I] |= Shot.Car == Incidents[I].Car && FMath::Abs(In.T - Incidents[I].StartT) <= 3.0 ? 1 : 0;
	}
}

void ARaceSpectatorGameMode::RecordOnAir(int64 Frame)
{
	const FShot& S = Director->Shot();
	const auto& Before = OnAirRing[NewestOnAir >= 0 ? NewestOnAir % OnAirRingSize : 0];
	if (RaceAudio.HasVoiceReport() && (NewestOnAir < 0 || Before.Car != S.Car || Before.Car2 != S.Car2 || Before.ObjectId != S.ObjectId || Before.StartT != S.StartT))
	{
		RaceAudio.TraceShot(Frame, S.Car, S.Car2, S.ObjectId, int32(S.Kind), S.Story);
	}
	OnAirRing[Frame % OnAirRingSize] = {S.Car, S.Car2, S.ObjectId, S.Story, S.StartT, Frame};
	NewestOnAir = Frame;
}

/** The next picture is a new one, whatever the director does. */
void ARaceSpectatorGameMode::ForgetShot()
{
	bHasAppliedShot = false;
}

void ARaceSpectatorGameMode::NoteDirectorJump()
{
	bJumpedSinceDirector = true;
}

void ARaceSpectatorGameMode::RestDirector()
{
	DirectorStepped = -1;
}

void ARaceSpectatorGameMode::FollowPass(int32 Car, double Seconds)
{
	FocusCar = Car;
	if (Director->IsManual())
	{
		Director->SetManual(FocusCar, Director->Shot().Kind, Seconds);
	}
}

void ARaceSpectatorGameMode::UpdateDirector(float DeltaSeconds, bool bOmitLivePicture)
{
	const int64 FrameIdx = ShownFrame();
	if (FrameIdx < 0 || !AppCam)
	{
		return;
	}
	if (!DigitBuffer.IsEmpty() && FPlatformTime::Seconds() > DigitDeadline)
	{
		const int32 Num = FCString::Atoi(*DigitBuffer);
		DigitBuffer.Reset();
		if (Num >= 1 && Num <= SimMaxCars) { SelectCar(Num - 1); }
	}

	// At 1x the director sees every recording frame once, so its choices do not depend on frame rate.
	const bool bStep = FMath::Abs(Speed - 1.f) < .05f && !bPaused && !bWaiting;
	bool bJumped = bJumpedSinceDirector;
	bJumpedSinceDirector = false;
	int64 First = FrameIdx;
	if (bStep && DirectorStepped >= 0 && !bJumped)
	{
		const int64 Span = FrameIdx - DirectorStepped;
		if (Span < 0 || Span > 30) bJumped = true;
		else
		{
			First = DirectorStepped + 1;
			if (Span >= 15 && RaceAudio.HasVoiceReport()) RaceAudio.TraceHitch(FrameIdx, int32(Span));
		}
	}
	const bool bAnyJump = bJumped;
	FDirectorInput In;
	const FShot Before = Director->Shot();
	bool bCut = false;
	for (int64 Frame = First; Frame <= FrameIdx; ++Frame)
	{
		In = FDirectorInput();
		BuildDirectorInput(Frame, In);
		if (bStep) In.T = static_cast<double>(Frame) / SimFrameHz;
		In.bJumped = bJumped;
		bJumped = false;
		RaceAudio.DirectorAsks(Frame, In.Request, In.Lock);
		bCut |= Director->Update(In);
		RecordOnAir(Frame);
	}
	if (First > FrameIdx)
	{
		BuildDirectorInput(FrameIdx, In);
		In.T = static_cast<double>(FrameIdx) / SimFrameHz;
	}
	In.bJumped = bAnyJump;
	DirectorStepped = bStep ? FrameIdx : -1;
	const FShot& Now = Director->Shot();
	if (bOmitLivePicture)
	{
		// Advance actual live decisions, but do not count an off-air picture as shown.
		FocusCar = Now.Car;
		return;
	}
	if (bCut && Director->LastCutCounted())
	{
		const double Len = Now.StartT - Director->Previous().StartT;
		++CutsCounted;
		CutsShort += Len < FRaceDirector::MinShotS - 1e-9 ? 1 : 0;
		ShortestCutShot = FMath::Min(ShortestCutShot, Len);
		LongestShot = FMath::Max(LongestShot, Len);
	}
	const bool bNewShot = In.bJumped || !bHasAppliedShot || Now.StartT != AppliedShot.StartT || Now.Car != AppliedShot.Car
		|| Now.Kind != AppliedShot.Kind || Now.Cam != AppliedShot.Cam;
	if (bNewShot)
	{
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP cut t=%.2f kind=%s car=%d rig=%d reason=\"%s\" counted=%d prev_len=%.2f story=%s score=%.1f wide=%d car2=%d urgent=%d"),
			PlaySeconds, CamKindName(Now.Kind), Now.Car, Now.Cam, *Now.Reason, bCut && Director->LastCutCounted() ? 1 : 0,
			bHasAppliedShot ? Now.StartT - AppliedShot.StartT : 0.0, *Now.Story, Now.Score, Now.bWide ? 1 : 0, Now.Car2, Now.bUrgent ? 1 : 0);
	}
	if ((Now.BroadcastFocus != Before.BroadcastFocus || Now.FocusRival != Before.FocusRival
		|| Now.FocusCar != Before.FocusCar || bNewShot))
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP broadcast t=%.2f phase=%d lens=%d car=%d rival=%d cut=%d"),
			PlaySeconds, int32(Now.BroadcastFocus), int32(Now.BroadcastRig), Now.FocusCar, Now.FocusRival, bNewShot ? 1 : 0);
	AccumulateAir(In, bNewShot, bCut && Director->LastCutCounted());
	const bool bViewCut = In.bJumped || !bHasAppliedShot || !RaceCameraStabilizer::SameEye(AppliedShot, Now);
	NoteCameraCut(bViewCut);
	AimCamera(DeltaSeconds, bViewCut);
	if (!Reports.BroadcastReportPath.IsEmpty() && (PlaySeconds >= BroadcastReportNext || bNewShot ||
		Now.BroadcastFocus != Before.BroadcastFocus || Now.FocusRival != Before.FocusRival))
	{
		BroadcastReportNext = PlaySeconds + .25;
		Reports.BroadcastReportRows += FString::Printf(TEXT("%.3f,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%.2f,%.2f,%.2f,%.2f,%.2f\n"),
			PlaySeconds, Now.Car, Now.Car2, Now.FocusCar, Now.FocusRival, int32(Now.BroadcastFocus),
			int32(Now.BroadcastRig), Now.Cam, int32(bNewShot), int32(IsOnScreen(Now.Car)),
			int32(Now.Car2 != INDEX_NONE && IsOnScreen(Now.Car2)), CamLoc.X, CamLoc.Y, CamLoc.Z, CamRot.Yaw, CamFocal);
	}
	AppliedShot = Now;
	bHasAppliedShot = true;
	FocusCar = Now.Car;
	TrackPassVisibility();
}

bool ARaceSpectatorGameMode::HasUrgentLiveAction(const FSimFrame& Frame) const
{
	const auto PhaseOnAir = Director->Shot().BroadcastFocus;
	if (PhaseOnAir == EBroadcastFocus::SideBySide || PhaseOnAir == EBroadcastFocus::Closing ||
		PhaseOnAir == EBroadcastFocus::PitBox || PhaseOnAir == EBroadcastFocus::PitRejoin) return true;
	for (int32 I = Incidents.Num() - 1; I >= 0; --I)
	{
		const auto& E = Incidents[I];
		if (!E.bMinor && E.StartT <= PlaySeconds && E.StartT + 4.0 >= PlaySeconds) return true;
	}
	for (int32 I = DirPasses.Num() - 1; I >= 0; --I)
	{
		const auto& P = DirPasses[I];
		if (P.DoneT <= PlaySeconds && P.DoneT + 2.4 >= PlaySeconds) return true;
	}
	// An overlap elsewhere can supersede a potential insert even if the live director
	// is still committed to a different camera. Ignore pit transit and distant traffic.
	for (uint32 I = 1; I < Frame.ClassCount; ++I)
	{
		const auto* A = FindStatus(Frame, Frame.Classification[I - 1]);
		const auto* B = FindStatus(Frame, Frame.Classification[I]);
		if (!A || !B || A->run_state != SIM_RUN_RUNNING || B->run_state != SIM_RUN_RUNNING ||
			A->pit_phase != SIM_PIT_RACING || B->pit_phase != SIM_PIT_RACING ||
			A->speed_mps < 13. || B->speed_mps < 13. || FMath::Abs(A->t) > 10. || FMath::Abs(B->t) > 10.) continue;
		const double Ds = FMath::Abs((double(A->laps) - double(B->laps)) * Track.Length + A->s - B->s);
		const double Dy = FMath::Abs(A->t - B->t);
		if ((Ds < 5.0 && Dy > 1.6 && Dy < 7.) ||
			(Ds >= 5.0 && Ds < 11. && B->speed_mps - A->speed_mps > 3.5)) return true;
	}
	return false;
}

void ARaceSpectatorGameMode::ResetReplayNotes()
{
	ReplayIncidents.Reset();
	ReplayNoteAt = 0;
}

void ARaceSpectatorGameMode::GatherReplayIncidents(int64 Live)
{
	const double Now = static_cast<double>(Live) / SimFrameHz;
	const auto Position = [this](int64 Frame, int32 Car)
	{
		const SimCarStatus* S = FindStatus(Recording->Get(Frame), static_cast<uint32>(Car));
		return S && S->run_state == SIM_RUN_RUNNING && S->position > 0 ? static_cast<int32>(S->position) : 99;
	};
	for (; ReplayNoteAt < IncidentNotes.Num() && IncidentNotes[ReplayNoteAt].Frame <= Live; ++ReplayNoteAt)
	{
		const FRaceIncidentNote& Note = IncidentNotes[ReplayNoteAt];
		const double T = static_cast<double>(Note.Frame) / SimFrameHz;
		const bool bSpin = Note.Kind == FRaceIncidentNote::Spin, bOff = Note.Kind == FRaceIncidentNote::Off && !Note.bMinor;
		const bool bContact = Note.Kind == FRaceIncidentNote::Contact, bSlow = Note.Kind == FRaceIncidentNote::Slow;
		if (!bSpin && !bOff && !bContact && !bSlow) continue;
		// One event within 5 s for the same car is one replay: a contact keeps its moment, and what follows makes it count.
		FReplayIncident* Same = nullptr;
		for (int32 N = ReplayIncidents.Num() - 1; N >= 0 && T - ReplayIncidents[N].T <= 5.; --N)
			if (ReplayIncidents[N].Car == Note.Car || ReplayIncidents[N].Car2 == Note.Car ||
				(bContact && (ReplayIncidents[N].Car == Note.Car2 || ReplayIncidents[N].Car2 == Note.Car2))) { Same = &ReplayIncidents[N]; break; }
		if (Same)
		{
			if (!bContact && Same->Kind == FReplayIncident::Contact && Same->ReadyT == -2.) Same->ReadyT = T;
			else if (bSpin && Same->Kind == FReplayIncident::Off) { Same->Kind = FReplayIncident::Spin; }
			continue;
		}
		if (bSlow) continue;
		// The top ten, or a car that was in the picture when it happened (the live picture, at most a moment ago).
		const bool bLivePicture = !InstantReplay.OnAir().IsSet() && Now - T < .1;
		const int32 P = Position(Note.Frame, Note.Car), P2 = bContact ? Position(Note.Frame, Note.Car2) : 99;
		const bool bWorth = FMath::Min(P, P2) <= 10 || (bLivePicture && (IsOnScreen(Note.Car) || (bContact && IsOnScreen(Note.Car2))));
		// -1: never shown. -2: a contact that still needs a consequence.
		const double Ready = !bWorth ? -1. : bContact && FMath::Max(P, P2) > 5 ? -2. : T;
		ReplayIncidents.Add({T, Ready, Note.Car, bContact ? Note.Car2 : INDEX_NONE,
			static_cast<uint8>(bContact ? FReplayIncident::Contact : bSpin ? FReplayIncident::Spin : FReplayIncident::Off)});
	}
}

int32 ARaceSpectatorGameMode::BreaksReplay(const FSimFrame& Frame) const
{
	// Once on air an insert is dropped only for news that cannot wait: a spin, a car off, a retirement or a new leader.
	// (The leader's finish ends it in UpdateInstantReplay.) docs/commentary/design-contract-2.md 7.
	for (int32 I = Incidents.Num() - 1; I >= 0; --I)
	{
		const auto& E = Incidents[I];
		if (!E.bMinor && E.Kind != 2 && E.StartT > InstantReplayLive && E.StartT <= PlaySeconds) return 1;
	}
	return Frame.ClassCount > 0 && Frame.Classification[0] != InstantReplayLeader ? 2 : 0;
}

TArray<uint32> ARaceSpectatorGameMode::FinishOrderAt(int64 FrameIdx) const
{
	TArray<uint32> Finished;
	const auto& F = Recording->Get(FrameIdx);
	for (uint32 I=0; I<F.ClassCount; ++I)
	{
		const uint32 Car = F.Classification[I];
		if (FlagFrame.IsValidIndex(Car) && FlagFrame[Car] >= 0 && FlagFrame[Car] <= FrameIdx && FindStatus(F, Car))
			Finished.Add(Car);
	}
	Finished.StableSort([this](uint32 A, uint32 B)
	{
		return FlagLaps[A] != FlagLaps[B] ? FlagLaps[A] > FlagLaps[B] : FlagFrame[A] < FlagFrame[B];
	});
	return Finished;
}

void ARaceSpectatorGameMode::TraceFinishReview(const TCHAR* Stage) const
{
	if (Reports.FinishReviewReport.IsEmpty()) return;
	const auto& Clip = InstantReplay.OnAir();
	const FString Line = FString::Printf(TEXT("%s frame=%lld clock=%.3f video=%.3f %s | %s | %s\n"),
		Stage, ShownFrame(), PlaySeconds, Clip ? Clip->Video : -1., *FinishReviewWinner, *FinishReviewMover, *FinishReviewMove);
	FFileHelper::SaveStringToFile(Line, *Reports.FinishReviewReport, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append);
}

bool ARaceSpectatorGameMode::StartFinishReview(int64 FrameIdx)
{
	const auto& Final = Recording->Get(FrameIdx);
	for (uint32 I=0; I<Final.CarCount; ++I)
	{
		const auto& S = Final.Status[I];
		if (S.run_state == SIM_RUN_RUNNING &&
			(!FlagFrame.IsValidIndex(S.car) || FlagFrame[S.car] < 0 || FlagFrame[S.car] > FrameIdx)) return false;
	}
	const auto Order = FinishOrderAt(FrameIdx);
	if (Order.IsEmpty()) return false;

	const auto& GridFrame = Recording->Get(0);
	TMap<uint32,int32> Starts;
	for (uint32 I=0; I<GridFrame.ClassCount; ++I) Starts.Add(GridFrame.Classification[I],int32(I)+1);
	const uint32 Winner = Order[0];
	int32 Mover = INDEX_NONE, Gain = 0, From = 0, To = 0;
	for (int32 I=0; I<Order.Num(); ++I)
	{
		const int32* Start = Starts.Find(Order[I]);
		if (Start && *Start-I-1>Gain)
		{
			Mover = Order[I]; Gain = *Start-I-1; From = *Start; To = I+1;
		}
	}
	FinishReviewWinner = FString::Printf(TEXT("%s WINS  |  %d CLASSIFIED"), *RaceRoster::Label(int32(Winner)), Order.Num());
	FinishReviewMover = Mover == INDEX_NONE ? FString(TEXT("NO CLASSIFIED FINISHER GAINED POSITIONS"))
		: FString::Printf(TEXT("BIGGEST MOVER  %s   P%d TO P%d  (+%d)"), *RaceRoster::Label(Mover), From, To, Gain);
	bFinishReviewShown = true;
	FinishReviewTime = 15.;
	const FDirectorPass* Best = nullptr;
	int32 BestRank = 0, BestScore = 0;
	const double FinishTime = LeaderFinishFrame / double(SimFrameHz);
	for (const auto& Pass : DirPasses)
	{
		if (Pass.Car < 0 || Pass.Opp < 0 || Pass.Car == Pass.Opp || Pass.DoneT > FinishTime ||
			Pass.SwapT < FMath::Max(0.,GreenT) + 4. || Pass.DoneT < Pass.SwapT) continue;
		const int32 FinalRank = Order.IndexOfByKey(uint32(Pass.Car)) + 1;
		if (FinalRank == 0) continue;
		const auto& After = Recording->Get(BroadcastPictureFrame(Pass.DoneT, SimFrameHz, FrameIdx+1));
		const auto* A = FindStatus(After, Pass.Car);
		const auto* B = FindStatus(After, Pass.Opp);
		if (!A || !B || A->pit_phase != SIM_PIT_RACING || B->pit_phase != SIM_PIT_RACING
			|| A->run_state != SIM_RUN_RUNNING || B->run_state != SIM_RUN_RUNNING
			|| A->laps != B->laps || A->position+1 != B->position) continue;
		const int32 Score = Pass.Car==int32(Winner) && A->position==1 ? 100
			: FinalRank<=3 && A->position<=3 ? 70 : Pass.Car==Mover ? 50 : 20;
		if (Score > BestScore || (Score == BestScore && Best && Pass.DoneT > Best->DoneT))
		{
			Best = &Pass; BestRank = A->position; BestScore = Score;
		}
	}
	if (Best && InstantReplay.BeginFinishReview(*Best, FMath::Max(0.,GreenT)))
	{
		bFinishReviewClip = true;
		FinishReviewMove = FString::Printf(TEXT("%s PASSES %s FOR P%d"), *RaceRoster::Label(Best->Car), *RaceRoster::Label(Best->Opp), BestRank);
	}
	TraceFinishReview(bFinishReviewClip ? TEXT("clip_start") : TEXT("summary_only"));
	return true;
}

/** A jump in time ends the replay on air and the recap. */
void ARaceSpectatorGameMode::CancelReplay()
{
	InstantReplay.Step(PlaySeconds, 0., 0., {}, false, false, true);
	bFinishReviewClip = false;
	FinishReviewTime = 0.;
}

void ARaceSpectatorGameMode::UpdateInstantReplay(float DeltaSeconds)
{
	const int64 I = ShownFrame();
	const bool bAutomatic = IsLiveBroadcastView() && AppCam
		&& !bPaused && !bWaiting && FMath::IsNearlyEqual(Speed, 1.f);
	if (I >= 0 && LeaderFinishFrame >= 0 && I >= LeaderFinishFrame)
	{
		const bool bRecapMode = bAutomatic && !bJumpedSinceDirector && Screen.Hud && Screen.HudModel->bShowBoard;
		if (bFinishReviewClip)
		{
			InstantReplay.StepFinishReview(DeltaSeconds, bRecapMode);
			bFinishReviewClip = InstantReplay.OnAir().IsSet();
			if (!bFinishReviewClip) TraceFinishReview(bRecapMode ? TEXT("clip_end") : TEXT("clip_cancel"));
		}
		else
		{
			if (InstantReplay.OnAir().IsSet()) InstantReplayBroke = 3;
			InstantReplay.Step(PlaySeconds, DeltaSeconds, 0., {}, false, false, bJumpedSinceDirector);
			if (bRecapMode && !bFinishReviewShown && I >= LeaderFinishFrame + 3*SimFrameHz && !(bReplayHold && RaceAudio.HoldsReplay(I)))
				StartFinishReview(I);
		}
		FinishReviewTime = bRecapMode ? FMath::Max(0.,FinishReviewTime-double(DeltaSeconds)) : 0.;
		return;
	}
	const bool bNormalTv = bAutomatic && I >= 0;
	if (bIncidentReplay && I >= 0) GatherReplayIncidents(I);
	const auto& Clip = InstantReplay.OnAir();
	const bool bWasOnAir = Clip.IsSet();
	const int32 Breaks = bNormalTv && bWasOnAir && bReplayHold ? BreaksReplay(Recording->Get(I)) : 0;
	const bool bBusy = bNormalTv && InstantReplay.NeedsLiveGate() &&
		(bWasOnAir && bReplayHold ? Breaks != 0 : HasUrgentLiveAction(Recording->Get(I)));
	if (bWasOnAir && bBusy) InstantReplayBroke = Breaks ? Breaks : 4;
	InstantReplay.Step(PlaySeconds, DeltaSeconds, FMath::Max(0., GreenT), DirPasses, bNormalTv, bBusy, bJumpedSinceDirector,
		bReplayHold && RaceAudio.HoldsReplay(I), ReplayIncidents);
	if (Clip.IsSet() && !bWasOnAir)
	{
		InstantReplayLive = PlaySeconds;
		InstantReplayBroke = 0;
		InstantReplayLeader = Recording->Get(I).Classification[0];
	}
	if (!Reports.InstantReplayReportPath.IsEmpty() && Clip.IsSet() && PlaySeconds >= InstantReplayNextSample)
	{
		InstantReplayNextSample = PlaySeconds + .25;
		Reports.InstantReplaySamples += FString::Printf(TEXT("%.3f,%.3f,%.3f,%.3f,%d,%d\n"), PlaySeconds, Clip->Video,
			Clip->Pass.SwapT, Clip->Pass.DoneT, Clip->Pass.Car, Clip->Pass.Opp);
	}
}

/** Whether this frame begins a new picture; a cut also resets the temporal history. */
void ARaceSpectatorGameMode::NoteCameraCut(bool bCut)
{
	bLiveCameraCut = bCut;
	if (bCut) MarkReplayCameraCut();
}

void ARaceSpectatorGameMode::MarkReplayCameraCut() const
{
	if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
	{
		if (APlayerCameraManager* M = PC->PlayerCameraManager) M->SetGameCameraCutThisFrame();
	}
}

void ARaceSpectatorGameMode::AimInstantReplay(float DeltaSeconds, bool bSnap)
{
	const auto& C = *InstantReplay.OnAir();
	const bool bIncident = C.Kind != FReplayIncident::Pass;
	const int32 Other = bIncident && C.Pass.Opp == INDEX_NONE ? C.Pass.Car : C.Pass.Opp;
	if (!CarTransforms.IsValidIndex(C.Pass.Car) || !CarTransforms.IsValidIndex(Other)) return;
	const FTransform& A = CarTransforms[C.Pass.Car];
	const FTransform& B = CarTransforms[Other];
	const FVector ALoc = A.GetLocation(), BLoc = B.GetLocation();
	const FVector Aim = (ALoc + BLoc) * .5 + (bIncident ? FVector::ZeroVector : A.GetRotation().GetForwardVector() * 175.) + FVector(0., 0., 70.); // a spinning nose must not swing the lens
	if (bSnap)
	{
		const int64 Snap = FMath::Clamp<int64>(FMath::FloorToInt64(C.Pass.SwapT * SimFrameHz), 0, Recording->NumPublished() - 1);
		const auto* Status = FindStatus(Recording->Get(Snap), C.Pass.Car);
		const double TrackS = Status ? Status->s : 0.;
		// Fixed eye ahead of the recorded swap, not a pursuit drone. For the whole
		// insert only the pan/tilt and lens change.
		const auto Station = Track.At(TrackS + 70.);
		const bool bLeft = Station.WidthLeft < Station.WidthRight;
		const double Lateral = bLeft ? Station.WidthLeft + 11. : -Station.WidthRight - 11.;
		InstantReplayEye = Track.ToUe(TrackS + 70., Lateral, 6.4);
		if (bVenueSight)
		{
			const double Lift = FMath::Max(VenueScene.RequiredLift(InstantReplayEye, ALoc + FVector(0,0,70.)),
				VenueScene.RequiredLift(InstantReplayEye, BLoc + FVector(0,0,70.)));
			InstantReplayEye.Z += FMath::Clamp(Lift, 0., 1600.);
		}
	}
	const FRotator Target = (Aim - InstantReplayEye).Rotation();
	const double WidthM = FMath::Max(19., FVector::Dist(ALoc, BLoc) * .01 + 13.);
	const float Lens = FMath::Clamp(static_cast<float>(.2376 * FVector::Dist(Aim, InstantReplayEye) / WidthM), 15.f, 300.f);
	InstantReplayRotation = bSnap ? Target : FMath::RInterpTo(InstantReplayRotation, Target, DeltaSeconds, 7.f);
	InstantReplayFocal = bSnap ? Lens : FMath::FInterpTo(InstantReplayFocal, Lens, DeltaSeconds,
		Lens < InstantReplayFocal ? 7.f : 2.4f);
	AppCam->SetActorLocationAndRotation(InstantReplayEye, InstantReplayRotation);
	if (auto* Cine = AppCam->GetCineCameraComponent()) Cine->CurrentFocalLength = InstantReplayFocal;
}

double ARaceSpectatorGameMode::SightLift(const FVector& Eye, int32 Rig, int32 Car, int32 Car2, double T, double* OutRoad) const
{
	// How high the eye must stand to see the car(s) over the walls and hills for the whole look-ahead path
	// of the shot (docs/camera-sightline.md). Deterministic: it reads only the frame shown at T (never frames the
	// sim worker may not have written yet). The walls that hide a car are narrow in track distance and the need
	// swings by hundreds of cm per metre of lateral offset, so the path is sampled by distance (every StepM),
	// not by time, over everything the car can cover in a shot.
	// Two things are measured at each station of the path:
	//  - the lines near the car's own lateral position (+-SpreadM), at the car's own stations;
	//  - the whole road width and the kerb beyond it (EnvelopeAt), because a car brakes and swings across the road into a corner, and a
	//    tripod is cut once: whatever the car does within the road, the eye already stands high enough. Only the
	//    unforeseen (a car off the road) is left to the mast's backstop in AimCamera.
	constexpr double HorizonS = 10.0;      // a shot is at most 12 s and ends when the rig is lost
	constexpr double MinSpeed = 35.0;      // a slow car can still accelerate away
	constexpr double StepM = 10.0;
	constexpr double SpreadM = 3.0;        // lateral allowance either side of where the car is now
	constexpr double RigLostM = 120.0;     // FRaceDirector::RigLost
	constexpr double OvershootM = 60.0;    // a shot outlives RigLost: the cut comes frames late, and the pair's second car runs on
	constexpr double LateralStepM = 2.0;   // spacing of the road-width samples
	// A car's centre runs past the road edge on the kerb: 2.3 % of the frames in four races, 0.24 % by more than 1 m
	// (tools/camera_sight_report.py, docs/camera-sightline.md). The need grows by hundreds of cm per metre there, so
	// the envelope reaches this far beyond each edge.
	constexpr double EdgeMarginM = 1.0;
	constexpr double CapCm = FRaceDirectorV1::RigLiftCapCm; // beyond it the rig is dropped: only "too much" matters
	if (!bVenueSight || !VenueScene.IsReady() || !Recording || Recording->NumPublished() <= 0 || Track.Length <= 0.0)
	{
		return 0.0;
	}
	const int64 Idx = FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(T * SimFrameHz)), 0, Recording->NumPublished() - 1);
	const FSimFrame& F = Recording->Get(Idx);
	double Worst = 0.0;    // lift for the lines the car can take within SpreadM of where it is now
	double Envelope = 0.0; // lift for any lateral position within the road, over the same stretch
	// The envelope depends on the rig's eye and the station only: it is computed once and kept.
	const uint64 EyeKey = (static_cast<uint64>(static_cast<uint32>(FMath::Max(Rig, 0))) << 48)
		| (static_cast<uint64>(static_cast<uint32>(FMath::RoundToInt(Eye.Z) + 100000)) << 20);
	const auto EnvelopeAt = [&](double Along) -> double
	{
		const int64 Station = static_cast<int64>(FMath::FloorToDouble(FMath::Fmod(Along, Track.Length) / StepM));
		const uint64 Key = EyeKey | static_cast<uint64>(Station);
		if (const float* Hit = RoadEnvelopeCache.Find(Key))
		{
			return *Hit;
		}
		const double StationS = FMath::FloorToDouble(Along / StepM) * StepM;
		const FTrackStation St = Track.At(StationS);
		const double Span = St.WidthLeft + St.WidthRight + 2.0 * EdgeMarginM;
		const int32 N = FMath::Max(2, FMath::CeilToInt(Span / LateralStepM) + 1);
		double Need = 0.0;
		for (int32 I = 0; I < N; ++I)
		{
			const double Lateral = -St.WidthRight - EdgeMarginM + Span * I / (N - 1);
			Need = FMath::Max(Need, VenueScene.RequiredLift(Eye, Track.ToUe(StationS, Lateral, 0.62)));
		}
		RoadEnvelopeCache.Add(Key, static_cast<float>(Need));
		return Need;
	};
	for (const int32 Id : {Car, Car2})
	{
		const SimCarStatus* S = Id >= 0 ? FindStatus(F, static_cast<uint32>(Id)) : nullptr;
		if (!S)
		{
			continue;
		}
		double Reach = FMath::Max(MinSpeed, static_cast<double>(S->speed_mps)) * HorizonS;
		if (RigS.IsValidIndex(Rig))
		{
			Reach = FMath::Min(Reach, Track.Delta(S->s, RigS[Rig]) + RigLostM + OvershootM); // beyond this the rig is lost
		}
		for (double Along = S->s; Along <= S->s + FMath::Max(0.0, Reach) + 1.e-9; Along += StepM)
		{
			const FTrackStation St = Track.At(Along);
			for (const double Offset : {0.0, SpreadM, -SpreadM})
			{
				const double Lateral = FMath::Clamp(static_cast<double>(S->t) + Offset, -St.WidthRight, St.WidthLeft);
				Worst = FMath::Max(Worst, VenueScene.RequiredLift(Eye, Track.ToUe(Along, Lateral, 0.62)));
			}
			Envelope = FMath::Max(Envelope, EnvelopeAt(Along));
			if (Worst > CapCm || Envelope > CapCm)
			{
				if (OutRoad) *OutRoad = Envelope;
				return FMath::Max(Worst, Envelope);
			}
		}
	}
	if (OutRoad) *OutRoad = Envelope;
	return FMath::Max(Worst, Envelope);
}

void ARaceSpectatorGameMode::RecordSightSample(const FShot& Shot, const FVector& CarLoc, bool bTwo, double RaceDt)
{
	// -SimAppSightReport: is the car (and the second car) hidden from the camera that is actually on air this frame?
	// need_* = the extra eye height [cm] the wall/hill model says is still missing (0 = the car is in view).
	if (Reports.SightReportPath.IsEmpty() || !VenueScene.IsReady() || RaceDt <= 0.0 || bInspect || bCockpit
		|| Shot.Kind == ECamKind::Onboard || !Run.VenueOverview.IsEmpty())
	{
		return;
	}
	const double Need1 = VenueScene.RequiredLift(CamLoc, CarLoc + FVector(0, 0, 62.0));
	const double Need2 = bTwo ? VenueScene.RequiredLift(CamLoc, CarTransforms[Shot.Car2].GetLocation() + FVector(0, 0, 62.0)) : 0.0;
	// lift_cm: how far above its rig the eye stands. pos_err_cm: the track-coordinate position of the car (what SightLift
	// predicts from) against where the car is drawn; it must be small or the prediction looks at the wrong place.
	const bool bFixedRig = Shot.Kind == ECamKind::Trackside && (Shot.BroadcastRig == EBroadcastRig::LongLens || Shot.BroadcastRig == EBroadcastRig::LowFixed);
	const TArray<FVector>& Eyes = Shot.BroadcastRig == EBroadcastRig::LowFixed ? LowRigLoc : RigLoc;
	const double LiftCm = bFixedRig && Eyes.IsValidIndex(Shot.Cam) ? CamLoc.Z - Eyes[Shot.Cam].Z : VenueCameraLift;
	double PosErr = -1.0;
	double CarS = -1.0, CarT = 0.0, Car2S = -1.0, Car2T = 0.0;
	if (Recording && Recording->NumPublished() > 0)
	{
		const int64 Idx = FMath::Clamp<int64>(ShownFrame(), 0, Recording->NumPublished() - 1);
		if (const SimCarStatus* S = FindStatus(Recording->Get(Idx), static_cast<uint32>(FMath::Max(Shot.Car, 0))))
		{
			PosErr = FVector::Dist(Track.ToUe(S->s, S->t, 0.62), CarLoc + FVector(0, 0, 62.0));
			CarS = S->s; CarT = S->t;
		}
		if (bTwo)
		{
			if (const SimCarStatus* S2 = FindStatus(Recording->Get(Idx), static_cast<uint32>(FMath::Max(Shot.Car2, 0))))
			{
				Car2S = S2->s; Car2T = S2->t;
			}
		}
	}
	Reports.SightReportRows += FString::Printf(TEXT("%.3f,%.4f,%.3f,%s,%d,%d,%d,%d,%.0f,%.0f,%.0f,%.1f,%.1f,%.0f,%.0f,%.0f,%.1f,%.2f,%.1f,%.2f\n"),
		PlaySeconds, RaceDt, Shot.StartT, CamKindName(Shot.Kind), int32(Shot.BroadcastRig), Shot.Cam, Shot.Car, Shot.Car2,
		CamLoc.X, CamLoc.Y, CamLoc.Z, Need1, Need2, Shot.SightLiftCm, LiftCm, PosErr, CarS, CarT, Car2S, Car2T);
}

void ARaceSpectatorGameMode::AimCamera(float DeltaSeconds, bool bSnap)
{
	const FShot& Shot = Director->Shot();
	if (!CarTransforms.IsValidIndex(Shot.Car))
	{
		return;
	}
	const FRaceFraming Framing = FrameSubject(Shot, DeltaSeconds);
	const bool bMirror = ComposeShot(Shot, Framing, DeltaSeconds, bSnap);
	if (Run.bGarage) GarageAim(DeltaSeconds);
	ShowShot(Shot, Framing, bMirror, bSnap);
}

FRaceFraming ARaceSpectatorGameMode::FrameSubject(const FShot& Shot, float DeltaSeconds) const
{
	FRaceFraming Out;
	const FTransform& Car = CarTransforms[Shot.Car];
	Out.CarLoc = Car.GetLocation();
	// v1: a second car in frame (the centre between them, the frame wide enough for both).
	Out.bTwo = Shot.Kind == ECamKind::Trackside && CarTransforms.IsValidIndex(Shot.Car2);
	Out.AimLoc = Out.bTwo ? 0.5 * (Out.CarLoc + CarTransforms[Shot.Car2].GetLocation()) : Out.CarLoc;
	Out.WidthM = TracksideFrameWidthM * (Shot.bWide ? 3.5 : 1.0);
	if (Out.bTwo)
	{
		Out.WidthM = FMath::Max(Out.WidthM, FVector::Dist(Out.CarLoc, CarTransforms[Shot.Car2].GetLocation()) / 100.0 + 20.0);
	}
	const FVector Fwd = Car.GetRotation().GetForwardVector();
	Out.FlatFwd = FVector(Fwd.X, Fwd.Y, 0.0).GetSafeNormal();
	// Smoothing runs on race time so a fast-forward does not drag the camera behind.
	Out.RaceDt = static_cast<float>(DeltaSeconds * (bPaused ? 0.0 : Speed));
	Out.bTripod = Shot.BroadcastRig != EBroadcastRig::Traditional &&
		Shot.Kind == ECamKind::Trackside && !bInspect && !bCockpit;
	return Out;
}

void ARaceSpectatorGameMode::SetCameraPose(const FVector& Loc, const FRotator& Rot, float Focal)
{
	CamLoc = Loc;
	CamRot = Rot;
	CamFocal = Focal;
}

bool ARaceSpectatorGameMode::ComposeShot(const FShot& Shot, const FRaceFraming& In, float DeltaSeconds, bool bSnap)
{
	const FTransform& Car = CarTransforms[Shot.Car];
    if (bVenueSight && bVenueBaseEye)
    {
        CamLoc = VenueBaseEye;
    }
	AimByKind(Shot, In, bSnap);
	if (bInspect)
	{
		// Close-up inspection: orbit the selected car at 10 m so bodywork details can be checked in the real app.
		InspectAngle += DeltaSeconds * 0.4;
		const FVector Target = In.CarLoc + FVector(0.0, 0.0, 60.0);
		CamLoc = Target + FVector(FMath::Cos(InspectAngle) * 1000.0, FMath::Sin(InspectAngle) * 1000.0, 180.0);
		CamRot = (Target - CamLoc).Rotation();
		CamFocal = 50.f;
	}
	if (bVenueSight && !In.bTripod) KeepCarInSight(Shot, In, DeltaSeconds, bSnap);
    if((Run.bScripted && Run.VenueOverview==TEXT("pitwork")) ||
        (!bCockpit && !bInspect && Run.VenueOverview.IsEmpty() && Shot.Kind==ECamKind::Chase))
    {
        FVector CrewEye,CrewTarget;
        if(PitCrew.Camera(Shot.Car,CrewEye,CrewTarget,Run.bScripted && Run.VenueOverview==TEXT("pitwork")))
        {
            CamLoc=CrewEye;
            CamRot=(CrewTarget-CamLoc).Rotation();
            CamFocal=20.f;
        }
    }
	RaceQaViews::FPose Pose{CamLoc, CamRot, CamFocal};
	const RaceQaViews::FScene Scene{Run.VenueOverview, Track, VenueScene.IsReady(), Run.bRoadRace, Run.bFormulaRace, CarTransforms, Shot.Car, GT3Cockpit};
	if (Run.bScripted) RaceQaViews::Venue(Scene, Pose);
	CamLoc = Pose.Loc; CamRot = Pose.Rot; CamFocal = Pose.Focal;
	const bool bMirror = AimFromCabin(Shot, Car);
	Pose = {CamLoc, CamRot, CamFocal};
	if (Run.bScripted) RaceQaViews::Cars(Scene, Pose);
	CamLoc = Pose.Loc; CamRot = Pose.Rot; CamFocal = Pose.Focal;
	return bMirror;
}

void ARaceSpectatorGameMode::AimByKind(const FShot& Shot, const FRaceFraming& In, bool bSnap)
{
	const FTransform& Car = CarTransforms[Shot.Car];
	const FQuat CarRot = Car.GetRotation();
	const FVector& CarLoc = In.CarLoc;
	const FVector& AimLoc = In.AimLoc;
	const FVector& FlatFwd = In.FlatFwd;
	const bool bTwo = In.bTwo;
	const float Dt = In.RaceDt;
	const double FrameW = In.WidthM;
	FVector WantLoc = CamLoc;
	FRotator WantRot = CamRot;
	float WantFocal = CamFocal;
	switch (Shot.Kind)
	{
	case ECamKind::Trackside:
	{
		const int32 Rig = RigLoc.IsValidIndex(Shot.Cam) ? Shot.Cam : 0;
		WantLoc = RigLoc.IsValidIndex(Rig) ? RigLoc[Rig] : CarLoc + FVector(0, 0, 2000);
		if (In.bTripod)
		{
			AimTripod(Shot, In, WantLoc, Rig, bSnap);
			break;
		}
		// Lead room: aim a little ahead of the car so it sits in the trailing part of the frame, as a
		// camera operator frames a moving subject (not for two-car battle shots, which centre the pair).
		const FVector Lead = bTwo ? FVector::ZeroVector : FlatFwd * (FrameW * 100.0 * 0.07);
		const FVector Aim = AimLoc + Lead + FVector(0.0, 0.0, 70.0);
		WantRot = (Aim - WantLoc).Rotation();
		const double DistM = FVector::Dist(Aim, WantLoc) / 100.0;
		WantFocal = FMath::Clamp(static_cast<float>(23.76 * DistM / FrameW), 18.f, 1000.f);
		CamLoc = WantLoc;
		if (bSnap) StableCameraOperator.Reset();
		CamRot = bSnap ? WantRot : StableCameraOperator.Pan(CamRot, WantRot, Dt, 24.);
		CamFocal = bSnap ? WantFocal : StableCameraOperator.Zoom(CamFocal, WantFocal, Dt, WantFocal < CamFocal ? 19. : 8.);
		break;
	}
	case ECamKind::Chase:
	{
		WantLoc = CarLoc - FlatFwd * 950.0 + FVector(0.0, 0.0, 300.0);
		CamLoc = bSnap ? WantLoc : FMath::VInterpTo(CamLoc, WantLoc, Dt, 8.f);
		WantRot = (CarLoc + FlatFwd * 800.0 + FVector(0.0, 0.0, 60.0) - CamLoc).Rotation();
		if (bSnap) StableCameraOperator.Reset();
		CamRot = bSnap ? WantRot : StableCameraOperator.Pan(CamRot, WantRot, Dt, 23.);
		CamFocal = ChaseFocal;
		break;
	}
	case ECamKind::Onboard:
	{
		// Above and just behind the driver, looking down the car's own axis.
		// T-cam: above the roof line, ahead of the cockpit.
		CamLoc = Car.TransformPosition(FVector(30.0, 0.0, 145.0));
		FRotator R = CarRot.Rotator();
		R.Pitch -= 5.0;
		CamRot = R;
		CamFocal = OnboardFocal;
		break;
	}
	case ECamKind::Heli:
	{
		// Tactical aerial: ~60 m up and 55 m behind the car, aiming just ahead of
		// it, framed ~130 m wide so the nearby pack shape reads (not one car).
		// Manual any time (C cycle); the director also opens every fifth new
		// Leader story from here (HeliLeaderEvery, max HeliMaxS).
		HeliPhase += Dt * 0.10;
		const FVector SideVec(-FlatFwd.Y, FlatFwd.X, 0.0);
		const FVector Want = CarLoc - FlatFwd * 5500.0
			+ SideVec * (900.0 + FMath::Sin(HeliPhase) * 600.0) + FVector(0.0, 0.0, 6000.0);
		CamLoc = bSnap ? Want : FMath::VInterpTo(CamLoc, Want, Dt, 3.5f);
		const FVector Aim = CarLoc + FlatFwd * 1200.0 + FVector(0.0, 0.0, 60.0);
		WantRot = (Aim - CamLoc).Rotation();
		if (bSnap) StableCameraOperator.Reset();
		CamRot = bSnap ? WantRot : StableCameraOperator.Pan(CamRot, WantRot, Dt, 10.);
		const double DistM = FVector::Dist(Aim, CamLoc) / 100.0;
		CamFocal = FMath::Clamp(static_cast<float>(23.76 * DistM / 130.0), 13.f, 22.f);
		break;
	}
	}
}

void ARaceSpectatorGameMode::AimTripod(const FShot& Shot, const FRaceFraming& In, FVector WantLoc, int32 Rig, bool bSnap)
{
	const FVector& CarLoc = In.CarLoc;
	const FVector& AimLoc = In.AimLoc;
	const FVector& FlatFwd = In.FlatFwd;
	const bool bTwo = In.bTwo;
	const float Dt = In.RaceDt;
	const bool bGrid = Shot.BroadcastRig == EBroadcastRig::Grid;
	const bool bLow = Shot.BroadcastRig == EBroadcastRig::LowFixed;
	const bool bPitService = Shot.BroadcastRig == EBroadcastRig::PitService;
	const bool bPit = Shot.BroadcastRig == EBroadcastRig::PitObservation || bPitService;
	FVector CrewEye = FVector::ZeroVector, CrewAim = FVector::ZeroVector;
	const bool bFrameCrew = bPitService && PitCrew.Camera(Shot.Car, CrewEye, CrewAim, false);
	if (bSnap)
	{
		if (bLow && LowRigLoc.IsValidIndex(Rig)) WantLoc = LowRigLoc[Rig];
		if (bGrid)
		{
			const int64 Idx = ShownFrame();
			const auto* Status = Idx >= 0 ? FindStatus(Recording->Get(Idx), Shot.Car) : nullptr;
			if (Status) WantLoc = Track.ToUe(Status->s + 11., -23., 15.);
		}
		if (bFrameCrew) WantLoc = CrewEye;
		else if (bPit)
		{
			// Tripod on the garage side of the pit lane (outside the service apron).
			// Position is fixed at the cut, not attached to or following the car.
			const int64 Idx = ShownFrame();
			if (Idx >= 0)
			{
				const auto* Status = FindStatus(Recording->Get(Idx), Shot.Car);
				if (Status && Status->pit_phase != SIM_PIT_RACING)
				{
					const double PitS = FMath::RoundToDouble(Status->s / 55.) * 55. + 28.;
					WantLoc = Track.ToUe(PitS, Status->t >= 0. ? 25.8 : -25.8, 5.1);
				}
			}
		}
		if (bVenueSight)
		{
			double Lift = VenueScene.RequiredLift(WantLoc, CarLoc + FVector(0,0,62.0));
			if (bTwo) Lift = FMath::Max(Lift, VenueScene.RequiredLift(WantLoc,
				CarTransforms[Shot.Car2].GetLocation() + FVector(0,0,62.0)));
			// The tripod stays where it is cut, so it must clear the whole path of the shot, not only this instant.
			if (bRigSight) Lift = FMath::Max(Lift, Shot.SightLiftCm);
			Lift = FMath::Clamp(Lift, 0., 1650.);
			WantLoc.Z += Lift;
			BroadcastSightLift = Lift;
		}
		else BroadcastSightLift = 0.0;
		BroadcastEye = WantLoc;
	}
	else if (bVenueSight && bRigSight && !bFrameCrew && !bPit && !bGrid && VenueScene.IsReady())
	{
		// The shot's path is predicted at the cut (Shot.SightLiftCm), but a car that takes another line than
		// the prediction can still go behind a wall. Raise the mast only as far as that car needs, never lower.
		double Need = VenueScene.RequiredLift(BroadcastEye, CarLoc + FVector(0,0,62.0));
		if (bTwo) Need = FMath::Max(Need, VenueScene.RequiredLift(BroadcastEye,
			CarTransforms[Shot.Car2].GetLocation() + FVector(0,0,62.0)));
		const double Add = FMath::Clamp(Need, 0., FMath::Max(0., 1650. - BroadcastSightLift));
		BroadcastEye.Z += Add;
		BroadcastSightLift += Add;
	}
	CamLoc = BroadcastEye;
	const FVector Lead = FlatFwd * (bPit ? 120. : bTwo ? 175. : bLow ? 570. : 270.);
	const FVector Aim = bFrameCrew ? CrewAim : AimLoc + Lead + FVector(0.,0., bLow ? 76. : 91.);
	const FRotator Target = (Aim - CamLoc).Rotation();
	const double DistM = FVector::Dist(Aim, CamLoc) / 100.;
	const double Span = bTwo ? FVector::Dist(CarLoc, CarTransforms[Shot.Car2].GetLocation()) / 100. : 0.;
	const double Width = FMath::Max(Span + 13.0, bGrid ? 54. : bLow ? 34.0 : bPit ? 23.0 : 16.5);
	const float Lens = bFrameCrew ? 20.f : FMath::Clamp(static_cast<float>(23.76 * DistM / Width), bLow ? 15.f : 16.f,
		bLow ? 145.f : bPit ? 105.f : 400.f);
	if (bSnap)
	{
		StableCameraOperator.Reset();
		BroadcastAim = Target;
		BroadcastStartFocal = Lens;
		CamRot = Target;
		CamFocal = Lens;
	}
	else
	{
		float LensTarget = bGrid ? BroadcastStartFocal : bLow ? FMath::Min(BroadcastStartFocal, Lens) : Lens;
		CamRot = StableCameraOperator.Pan(CamRot, Target, Dt, bGrid ? 14. : bLow ? 19. : bPit ? 18. : 33.);
		if (!bGrid)
		{
			// If the same tripod has just taken a different subject, don't
			// tighten zoom faster than the pan can bring that subject into view.
			const FRotator Off = (Target - CamRot).GetNormalized();
			const double Margin = FMath::Max(FMath::Abs(Off.Yaw), FMath::Abs(Off.Pitch) * 1.5);
			const double LensRoom = 11.88 / FMath::Tan(FMath::DegreesToRadians(FMath::Clamp(Margin+4., 4., 52.)));
			LensTarget = FMath::Min(LensTarget, FMath::Max(15.f, float(LensRoom)));
		}
		CamFocal = StableCameraOperator.Zoom(CamFocal, LensTarget, Dt, LensTarget < CamFocal ? 19. : 7.);
	}
}

void ARaceSpectatorGameMode::KeepCarInSight(const FShot& Shot, const FRaceFraming& In, float DeltaSeconds, bool bSnap)
{
	const FVector& CarLoc = In.CarLoc;
	const FVector& AimLoc = In.AimLoc;
	const FVector& FlatFwd = In.FlatFwd;
	const bool bTwo = In.bTwo;
    VenueBaseEye = CamLoc;
    bVenueBaseEye = true;
    if ((Shot.Kind != ECamKind::Onboard && Shot.Kind != ECamKind::Heli) || bInspect)
    {
        const FVector Primary = CarLoc + FVector(0.0, 0.0, 62.0);
        const FVector Secondary = bTwo ? CarTransforms[Shot.Car2].GetLocation() + FVector(0,0,62.0) : Primary;
        auto LiftAt = [&](const FVector& Eye) {
            return FMath::Max(VenueScene.RequiredLift(Eye, Primary),
                bTwo ? VenueScene.RequiredLift(Eye, Secondary) : 0.0);
        };
        double Need = LiftAt(CamLoc);
        bool bFallback = false;
        if (Need > 1350.0 || (Shot.bInboardEye && Shot.Kind == ECamKind::Trackside))
        {
            // Near a wall at the subject, a tall lift on a distant rig is not
            // useful. Keep the selected car but bring the camera inboard.
            const FVector Side(-FlatFwd.Y, FlatFwd.X, 0.0);
            const FVector Rear = CarLoc - FlatFwd * 1050.0 + FVector(0,0,570.0);
            const FVector Eyes[] = {
                Rear + Side * 600.0, Rear - Side * 600.0,
                CarLoc - FlatFwd * 1200.0 + FVector(0,0,950.0),
            };
            Need = TNumericLimits<double>::Max();
            // A trackside pair must stay in view as well: the second car was hidden for over a second on the inboard
            // eyes that only looked at the first (docs/camera-sightline.md).
            const bool bBoth = bTwo && Shot.Kind == ECamKind::Trackside;
            for (const FVector& Eye : Eyes)
            {
                const double Candidate = bBoth ? LiftAt(Eye) : VenueScene.RequiredLift(Eye, Primary);
                if (Candidate < Need)
                {
                    CamLoc = Eye;
                    Need = Candidate;
                }
            }
            bFallback = true;
        }
        const double Lift = FMath::Min(Need, 1350.0);
        VenueCameraLift = (bSnap || bFallback) ? Lift :
            FMath::Max(Lift, FMath::FInterpTo(VenueCameraLift, 0.0, static_cast<double>(DeltaSeconds), 3.0));
        CamLoc.Z += VenueCameraLift;
        if (VenueCameraLift > 0.05 || bFallback)
        {
            CamRot = ((bFallback || bInspect ? Primary : AimLoc + FVector(0,0,70.0)) - CamLoc).Rotation();
            if (bFallback)
            {
                // Favor a context shot here, not a crop of the selected car.
                const double DistanceM = FVector::Dist(CamLoc, Primary) / 100.0;
                CamFocal = FMath::Clamp(static_cast<float>(23.76 * DistanceM / 20.0), 14.f, 32.f);
            }
        }
    }
    else
    {
        VenueCameraLift = 0.0;
    }
}

bool ARaceSpectatorGameMode::AimFromCabin(const FShot& Shot, const FTransform& Car)
{
    bool bMirror=false;
    RestInCabin();
    if (bCockpit)
    {
        FVector Eye,Target;
        if (Run.bRoadRace ? FRoadCarGrid::View(Shot.Car,true,Eye,Target) :
            Run.bFormulaRace ? FFormulaGrid::View(Eye,Target) : GT3Cockpit.View(Shot.Car,Eye,Target))
        {
            bMirror=!Run.bFormulaRace && !Run.bRoadRace && !bInspect && !Screen.SettingsPanel && Run.VenueOverview.IsEmpty();
            FollowCabinMotion(Shot.Car);
            CamLoc=Car.TransformPosition(Eye+CabinMotionNow);
            FRotator LocalLook=(Target-Eye).Rotation()+CabinMotionAngle;
            LocalLook.Yaw=FMath::UnwindDegrees(LocalLook.Yaw+CabinYaw);
            LocalLook.Pitch=FMath::Clamp(LocalLook.Pitch+CabinPitch,-68.,63.);
            CamRot=Car.TransformRotation(LocalLook.Quaternion()).Rotator();
            CamFocal=15.4f;
        }
    }
    return bMirror;
}

void ARaceSpectatorGameMode::ShowShot(const FShot& Shot, const FRaceFraming& In, bool bMirror, bool bSnap)
{
    const int32 CabinCameraCar=bCockpit && !bInspect && Run.VenueOverview.IsEmpty() ? Shot.Car : INDEX_NONE;
    if(TakeCabinCut(CabinCameraCar))
    {
        if(const APlayerController* PC=GetWorld()->GetFirstPlayerController())
        {
            if(APlayerCameraManager* M=PC->PlayerCameraManager) M->SetGameCameraCutThisFrame();
        }
    }
	RecordSightSample(Shot, In.CarLoc, In.bTwo, In.RaceDt);
	FRotator ApplyRot = CamRot;
	AppCam->SetActorLocationAndRotation(CamLoc, ApplyRot);
	if (UCineCameraComponent* Cine = AppCam->GetCineCameraComponent())
	{
		Cine->CurrentFocalLength = CamFocal;
        // Only the near cabin needs this; preserve the distance-camera projection.
        if(bMirror && Recording)
        {
            const double Horizontal=FMath::RadiansToDegrees(2.*FMath::Atan(Cine->Filmback.SensorWidth/(2.*CamFocal)));
            GT3RearView.Update(GetWorld(),Shot.Car,CarTransforms,CarActors,GT3Cockpit.MirrorAnchor(Shot.Car),CamLoc,ApplyRot,Horizontal,ShownFrame(),bSnap);
        }
        else GT3RearView.Hide();
		UpdateBattlePip(Shot, !bInspect);
		GradePicture(*Cine, In.AimLoc, CabinCameraCar);
	}
}

void ARaceSpectatorGameMode::UpdateBattlePip(const FShot& Shot, bool bAllowed)
{
    // Battle / pit window (display only). Not over menus, settings, inspect or scripted shots.
    FRaceBattlePip::FInput Pip;
    Pip.Recording=Recording.Get();
    Pip.Frame=Recording ? ShownFrame() : INDEX_NONE;
    Pip.Shot=&Shot;
    Pip.Cars=&CarTransforms;
    Pip.Actors=&CarActors;
    Pip.PitCrew=&PitCrew;
    Pip.bRain=Run.bRaceRain;
    Pip.bAllowed=bAllowed && Screen.bShowRaceHud && !Screen.SettingsPanel && !Screen.StartMenu.IsValid() && Run.VenueOverview.IsEmpty()
        && (!Run.bScripted || FSimAppOptions::Get().bPip);
    BattlePip.Update(GetWorld(),Pip);
}

void ARaceSpectatorGameMode::GradePicture(UCineCameraComponent& Cine, const FVector& AimLoc, int32 CabinCameraCar) const
{
    Cine.bOverride_CustomNearClippingPlane=CabinCameraCar!=INDEX_NONE;
    if(Cine.bOverride_CustomNearClippingPlane) Cine.SetCustomNearClippingPlane(3.f);
    // A fixed camera shadow curve preserves definition in black trim without
    // adding a cabin light or pumping exposure when the driver looks outside.
    auto& Grade=Cine.PostProcessSettings;
    // Exposure stays manual/fixed via r.DefaultFeature.AutoExposure=False
    // (DefaultEngine.ini); forcing AEM_Manual here would switch to physical
    // camera exposure and crush the picture. Bias calibrated against
    // highlight clipping in scripted shots, overridable for calibration runs.
    Grade.bOverride_AutoExposureBias=true;
    Grade.AutoExposureBias=Run.GaragePhotoCamera.bEnabled ? .3f : ExposureBias;
    if (Run.GaragePhotoCamera.bEnabled)
    {
        Grade.bOverride_LumenReflectionsScreenTraces=true;
        Grade.LumenReflectionsScreenTraces=false;
    }
    // Broadcast finish: slightly richer contrast and warm highlights, soft
    // highlight bloom, contact occlusion and a fine lens texture. These
    // operate on the rendered image only and never touch the simulation.
    Grade.bOverride_ColorSaturation=true;
    Grade.ColorSaturation=FVector4(1.05,1.05,1.05,1.0);
    Grade.bOverride_ColorContrast=true;
    Grade.ColorContrast=FVector4(1.05,1.05,1.05,1.0);
    Grade.bOverride_ColorGain=true;
    // The warm gain and the deep toe stay with -SimAppLegacyDayLight: together they browned the asphalt
    // and closed the shadows compared with the reference photographs.
    const bool bDayGrade=CourseLook::DayLight() && !Run.bGarage;
    Grade.ColorGain=bDayGrade ? FVector4(1.0,1.0,1.0,1.0) : FVector4(1.01,1.0,.98,1.0);
    Grade.bOverride_FilmSlope=true;
    Grade.FilmSlope=.92f;
    Grade.bOverride_FilmToe=true;
    Grade.FilmToe=bDayGrade ? .46f : .56f;
    Grade.bOverride_FilmShoulder=true;
    Grade.FilmShoulder=.28f;
    Grade.bOverride_BloomIntensity=true;
    Grade.BloomIntensity=Run.GaragePhotoCamera.bEnabled ? 0.f : .85f;
    Grade.bOverride_VignetteIntensity=true;
    Grade.VignetteIntensity=Run.GaragePhotoCamera.bEnabled ? 0.f : .30f;
    Grade.bOverride_FilmGrainIntensity=true;
    Grade.FilmGrainIntensity=.08f;
    Grade.bOverride_Sharpen=true;
    Grade.Sharpen=.25f;
    Grade.bOverride_AmbientOcclusionIntensity=true;
    Grade.AmbientOcclusionIntensity=.65f;
    Grade.bOverride_AmbientOcclusionRadius=true;
    Grade.AmbientOcclusionRadius=80.f;
    // Telephoto lens character: a weak depth of field and a touch of
    // chromatic aberration, as a long broadcast lens shows. Wide and
    // onboard shots stay sharp, and the cockpit keeps its overrides.
    const bool bLens = CabinCameraCar==INDEX_NONE && !bInspect;
    const bool bTeleDof = bLens && CamFocal>=85.f;
    Grade.bOverride_DepthOfFieldFocalDistance=bTeleDof;
    Grade.bOverride_DepthOfFieldFstop=bTeleDof;
    Grade.bOverride_DepthOfFieldSensorWidth=bTeleDof;
    if(bTeleDof)
    {
        Grade.DepthOfFieldFocalDistance=FMath::Max(1500.f,static_cast<float>(FVector::Dist(AimLoc,CamLoc)));
        // Daylight long lens (sunny-16): the pack stays sharp, only the
        // far background falls away.
        Grade.DepthOfFieldFstop=FMath::Clamp(CamFocal/20.f,5.6f,16.f);
        Grade.DepthOfFieldSensorWidth=23.76f;
    }
    Grade.bOverride_SceneFringeIntensity=bLens;
    Grade.SceneFringeIntensity=bLens
        ? FMath::Clamp(.20f+(CamFocal-80.f)*.0016f,0.f,.80f) : 0.f;
    Grade.bOverride_ColorGammaShadows=CabinCameraCar!=INDEX_NONE;
    Grade.bOverride_ColorOffsetShadows=CabinCameraCar!=INDEX_NONE;
    Grade.bOverride_MotionBlurAmount=CabinCameraCar!=INDEX_NONE;
    if(CabinCameraCar!=INDEX_NONE)
    {
        Grade.ColorGammaShadows=FVector4(1.24,1.24,1.24,1.0);
        Grade.ColorOffsetShadows=FVector4(.003,.003,.003,0.);
        Grade.MotionBlurAmount=0.f;
    }
}

bool ARaceSpectatorGameMode::IsLiveBroadcastView() const
{
	return Run.bUseDirector && Director && !Director->IsManual() && !bInspect && !bCockpit && Run.VenueOverview.IsEmpty();
}

bool ARaceSpectatorGameMode::IsOnScreen(int32 Car) const
{
	if (!AppCam || !CarTransforms.IsValidIndex(Car))
	{
		return false;
	}
	const UCineCameraComponent* Cine = AppCam->GetCineCameraComponent();
	if (!Cine)
	{
		return false;
	}
	const FVector Local = CamRot.UnrotateVector(CarTransforms[Car].GetLocation() + FVector(0.0, 0.0, 60.0) - CamLoc);
	if (Local.X <= 100.0 || Local.X > MaxVisibleM * 100.0)
	{
		return false; // behind the lens (the onboard car itself) or too far
	}
	const double HalfW = 0.5 * Cine->Filmback.SensorWidth / CamFocal;  // tan(hfov / 2)
	const double HalfH = 0.5 * Cine->Filmback.SensorHeight / CamFocal;
	const bool bInFrame = FMath::Abs(Local.Y) / Local.X <= HalfW && FMath::Abs(Local.Z) / Local.X <= HalfH;
	const double Share = (470.0 / Local.X) / (2.0 * HalfW);
	return bInFrame && Share >= MinCarScreenShare;
}

void ARaceSpectatorGameMode::TrackPassVisibility()
{
	PassSeen.SetNumZeroed(DirPasses.Num());
	for (int32 I = 0; I < DirPasses.Num(); ++I)
	{
		const FDirectorPass& P = DirPasses[I];
		const bool bInSwap = FMath::Abs(PlaySeconds - P.SwapT) <= 2.0;
		const bool bInDone = FMath::Abs(PlaySeconds - P.DoneT) <= 2.0;
		if (!bInSwap && !bInDone)
		{
			continue;
		}
		const bool bSeen = IsOnScreen(P.Car) || (P.Opp >= 0 && IsOnScreen(P.Opp));
		if (bInSwap) { PassSeen[I] |= 1 | (bSeen ? 2 : 0); }
		if (bInDone) { PassSeen[I] |= 4 | (bSeen ? 8 : 0); }
	}
}

void ARaceSpectatorGameMode::SelectCar(int32 Car)
{
	if (Car < 0 || Car >= SimMaxCars || !Run.bUseDirector || bFreeCam)
	{
		return;
	}
	Director->SetManual(Car, Director->IsManual() ? Director->Shot().Kind : ECamKind::Chase, PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op select car=%d kind=%s"), Car, CamKindName(Director->Shot().Kind));
}

void ARaceSpectatorGameMode::KeyDigit(int32 Digit)
{
	if (bFreeCam) { return; }
	DigitBuffer.AppendInt(Digit);
	DigitDeadline = FPlatformTime::Seconds() + 0.8;
	if (DigitBuffer.Len() >= 2)
	{
		DigitDeadline = 0.0; // two digits: commit on the next frame
	}
}

void ARaceSpectatorGameMode::ResetCockpitLook()
{
    CabinYaw=CabinPitch=0.;
}

void ARaceSpectatorGameMode::LookCockpit(FVector2D Delta)
{
    if(!bCockpitMouseCaptured || Delta.IsNearlyZero() || !FMath::IsFinite(Delta.X) || !FMath::IsFinite(Delta.Y)) return;
    // Mouse delta is in pixels, not degrees per second. Independent of replay speed.
    CabinYaw=FMath::UnwindDegrees(CabinYaw+Delta.X*.22);
    CabinPitch=FMath::Clamp(CabinPitch-Delta.Y*.20,-72.,68.);
}

/** True once each time the picture enters, leaves or changes the cabin. */
bool ARaceSpectatorGameMode::TakeCabinCut(int32 Car)
{
    if(!bCabinCameraCutPending && LastCabinCameraCar==Car) return false;
    bCabinCameraCutPending=false;
    LastCabinCameraCar=Car;
    return true;
}

void ARaceSpectatorGameMode::NoteCabinJump()
{
    bCabinCameraCutPending|=bCockpit;
}

void ARaceSpectatorGameMode::RestInCabin()
{
    CabinMotionNow=FVector::ZeroVector;
    CabinMotionAngle=FRotator::ZeroRotator;
}

/** The head moves with the car (GT3 only). */
void ARaceSpectatorGameMode::FollowCabinMotion(int32 Car)
{
    if(Run.bFormulaRace || Run.bRoadRace || !Recording || CabinMotionStrength<=.001f) return;
    CabinMotionNow=GT3Cockpit.PassengerMotion(*Recording,PlaySeconds,Car,CabinMotionAngle)*CabinMotionStrength;
    CabinMotionAngle=CabinMotionAngle*CabinMotionStrength;
}

void ARaceSpectatorGameMode::SetCockpitLook(bool bEnabled)
{
    bCabinCameraCutPending|=(bCockpit!=bEnabled);
    bCockpit=bEnabled;
    Screen.HudModel->bCockpitLook=bEnabled;
    ResetCockpitLook();
    SetCockpitMouseCapture(bEnabled && !Screen.SettingsPanel && (!Screen.bShowRaceHud || (!Screen.HudModel->bShowHelp && !Screen.bCabinHudReleased)));
}

void ARaceSpectatorGameMode::CabinMouseX(float)
{
    const auto* PC=GetWorld()->GetFirstPlayerController();
    if(!PC || !PC->PlayerInput) return;
    // Free camera right-drag look (no mouse capture; GetMousePosition stays
    // unavailable under this HUD, so use the axis deltas while RMB is held).
    if(bFreeCam && !Screen.SettingsPanel && !Screen.StartMenuPrompt && PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton) > .5f)
    {
        LookFree(FVector2D(PC->PlayerInput->GetRawKeyValue(EKeys::MouseX),0.));
        return;
    }
    if(Run.bGarage)
    {
        if(!Screen.SettingsPanel && (PC->PlayerInput->GetRawKeyValue(EKeys::LeftMouseButton)>.5f || PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton)>.5f))
            GarageLook(FVector2D(PC->PlayerInput->GetRawKeyValue(EKeys::MouseX),0.));
        return;
    }
    if(!bCockpitMouseCaptured) return;
    LookCockpit(FVector2D(PC->PlayerInput->GetRawKeyValue(EKeys::MouseX),0.));
}

void ARaceSpectatorGameMode::CabinMouseY(float)
{
    const auto* PC=GetWorld()->GetFirstPlayerController();
    if(!PC || !PC->PlayerInput) return;
    // Read pre-smoothing deltas and ignore FOV/axis scaling. UE MouseY is upwards.
    if(bFreeCam && !Screen.SettingsPanel && !Screen.StartMenuPrompt && PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton) > .5f)
    {
        LookFree(FVector2D(0.,-PC->PlayerInput->GetRawKeyValue(EKeys::MouseY)));
        return;
    }
    if(Run.bGarage)
    {
        if(!Screen.SettingsPanel && (PC->PlayerInput->GetRawKeyValue(EKeys::LeftMouseButton)>.5f || PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton)>.5f))
            GarageLook(FVector2D(0.,PC->PlayerInput->GetRawKeyValue(EKeys::MouseY)));
        return;
    }
    if(!bCockpitMouseCaptured) return;
    LookCockpit(FVector2D(0.,-PC->PlayerInput->GetRawKeyValue(EKeys::MouseY)));
}

void ARaceSpectatorGameMode::FreeMouseWheel(float Delta)
{
    if(Run.bGarage) { if(!Screen.SettingsPanel) GarageZoom(Delta); return; }
    if(!bFreeCam || Screen.SettingsPanel || Screen.StartMenuPrompt || Delta == 0.f || !FMath::IsFinite(Delta)) return;
    ACineCameraActor* ViewActor = ActiveViewActor();
    UCineCameraComponent* Cine = ViewActor ? ViewActor->GetCineCameraComponent() : nullptr;
    if(!Cine) return;
    // Optical zoom: one notch (Delta=1) multiplies the focal length by ~1.18;
    // fractional/trackpad deltas scale proportionally. Clamp keeps the wide end
    // usable and the long end below the director's telephoto shots.
    Cine->CurrentFocalLength = FMath::Clamp(Cine->CurrentFocalLength * FMath::Pow(1.18f, Delta), 8.f, 300.f);
}

void ARaceSpectatorGameMode::SetCockpitMouseCapture(bool bCapture)
{
    if(bCockpitMouseCaptured==bCapture) return;
    bCockpitMouseCaptured=bCapture;
    Screen.HudModel->bCockpitMouseCaptured=bCapture;
    if(APlayerController* PC=GetWorld()->GetFirstPlayerController())
    {
        PC->bShowMouseCursor=!bCapture;
        if(bCapture)
        {
            // Applies high-precision capture immediately; no button press required.
            PC->SetInputMode(FInputModeGameOnly());
            CaptureStartedAt=FPlatformTime::Seconds();
        }
        else
        {
            FInputModeGameAndUI Mode;
            Mode.SetHideCursorDuringCapture(false);
            Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
            PC->SetInputMode(Mode);
        }
    }
}

bool ARaceSpectatorGameMode::PlaybackBarVisible() const
{
    return Screen.bShowRaceHud && (!bCockpit || bInspect || !Run.VenueOverview.IsEmpty() || !bCockpitMouseCaptured);
}

// The bar is on screen while the mode allows it and auto-hide has not faded it out.
bool ARaceSpectatorGameMode::ControlsShown() const
{
    return PlaybackBarVisible() && Screen.HudModel->ControlsOpacity > 0.f;
}

void ARaceSpectatorGameMode::NoteHudActivity()
{
    HudActivity->Touch();
}

void ARaceSpectatorGameMode::SetControlsAutoHide(bool bOn)
{
    bControlsAutoHide=bOn;
    NoteHudActivity();
    if(GConfig)
    {
        GConfig->SetBool(TEXT("RaceSpectator.Immersion"),TEXT("ControlsAutoHide"),bOn,GGameUserSettingsIni);
        GConfig->Flush(false,GGameUserSettingsIni);
    }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP op bar_autohide=%d"),bOn?1:0);
}

void ARaceSpectatorGameMode::StartControlsBar()
{
	// Playback bar auto-hide. Scripted verification runs keep the bar (their screenshots predate the
	// feature); -SimAppBarAutoHide / -SimAppNoBarAutoHide force it either way, -SimAppBarIdle= sets the time.
	if (Run.bScripted) bControlsAutoHide = false;
	if (FSimAppOptions::Get().bBarAutoHide) bControlsAutoHide = true;
	if (FSimAppOptions::Get().bNoBarAutoHide) bControlsAutoHide = false;
	double IdleOverride = 0.0;
	if (FSimAppOptions::Get().BarIdle.Read(IdleOverride) && FMath::IsFinite(IdleOverride))
		ControlsIdleSeconds = FMath::Clamp(IdleOverride, 0.5, 600.0);
	FSimAppOptions::Get().BarLog.Read(Reports.ControlsLogPath);
	HudActivity->Touch();
	Screen.HudModel->ControlsOpacity = 1.f;
	if (FSlateApplication::IsInitialized() && !HudActivityWatcher.IsValid())
	{
		HudActivityWatcher = MakeShared<FHudActivityWatcher>(HudActivity);
		FSlateApplication::Get().RegisterInputPreProcessor(HudActivityWatcher);
	}
}

void ARaceSpectatorGameMode::RemoveHud()
{
	if (Screen.Hud && GEngine && GEngine->GameViewport)
	{
		GEngine->GameViewport->RemoveViewportWidgetContent(Screen.Hud.ToSharedRef());
	}
	Screen.Hud.Reset();
	if (HudActivityWatcher.IsValid())
	{
		if (FSlateApplication::IsInitialized()) FSlateApplication::Get().UnregisterInputPreProcessor(HudActivityWatcher);
		HudActivityWatcher.Reset();
	}
}

void ARaceSpectatorGameMode::TickControlsAutoHide()
{
    const double Now=FPlatformTime::Seconds();
    const double Dt=ControlsTickAt>0.0 ? Now-ControlsTickAt : 0.0;
    ControlsTickAt=Now;
    HudActivity->bFreeCam=bFreeCam;
    const bool bEligible=PlaybackBarVisible();
    // Coming back from a mode that hid the bar (Tab, leaving the cockpit) starts a fresh countdown.
    if(bEligible && !bControlsEligiblePrev) NoteHudActivity();
    bControlsEligiblePrev=bEligible;
    // State the viewer needs to see, or is using right now, keeps the bar up.
    const bool bPointerBusy=FSlateApplication::IsInitialized() && FSlateApplication::Get().GetPressedMouseButtons().Contains(EKeys::LeftMouseButton);
    const bool bHold=bPaused || bWaiting || Phase!=ERacePhase::Playing || Screen.HudModel->bShowHelp || Screen.SettingsPanel.IsValid()
        || Screen.StartMenu.IsValid() || Screen.StartMenuPrompt.IsValid() || bPointerBusy || (Screen.Hud.IsValid() && Screen.Hud->IsBarHovered());
    if(bHold) NoteHudActivity();
    const bool bShown=RaceHudAutoHide::WantShown(bControlsAutoHide,bHold,Now,HudActivity->LastAt,ControlsIdleSeconds);
    Screen.HudModel->ControlsOpacity=RaceHudAutoHide::StepOpacity(Screen.HudModel->ControlsOpacity,bShown,Dt);
    Screen.HudModel->bShowControls=ControlsShown();
    // Verification log: one line per settled state change (fully hidden / fully shown), wall time and play time.
    if(!Reports.ControlsLogPath.IsEmpty())
    {
        const int32 Settled=Screen.HudModel->ControlsOpacity<=0.f ? 0 : Screen.HudModel->ControlsOpacity>=1.f ? 1 : -2;
        if(Settled>=0 && Settled!=ControlsLoggedState)
        {
            ControlsLoggedState=Settled;
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("wall=%.3f\tplay_s=%.2f\tbar=%s\thold=%d\tidle=%.2f\tpaused=%d\t%s\n"),
                Now,PlaySeconds,Settled?TEXT("shown"):TEXT("hidden"),bHold?1:0,Now-HudActivity->LastAt,bPaused?1:0,
                Screen.Hud.IsValid()?*Screen.Hud->BarReport():TEXT("bar_rect=none")),
                *Reports.ControlsLogPath,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
        }
    }
}

FString ARaceSpectatorGameMode::BarAutoHideReport() const
{
    const double Now=FPlatformTime::Seconds();
    return FString::Printf(TEXT("autohide=%d\tidle_s=%.2f\tsince_activity_s=%.2f\tcontrols=%d\tpaused=%d\twaiting=%d\thelp=%d\tsettings=%d\t%s"),
        bControlsAutoHide?1:0,ControlsIdleSeconds,Now-HudActivity->LastAt,Screen.HudModel->bShowControls?1:0,bPaused?1:0,bWaiting?1:0,
        Screen.HudModel->bShowHelp?1:0,Screen.SettingsPanel.IsValid()?1:0,Screen.Hud.IsValid()?*Screen.Hud->BarReport():TEXT("bar_rect=none"));
}

void ARaceSpectatorGameMode::ToggleRaceHud()
{
    if (Screen.StartMenu || Screen.SettingsPanel) return;
    Screen.bShowRaceHud = !Screen.bShowRaceHud;
    if (!Screen.bShowRaceHud) bShowRaceInfoDuringCleanView = false;
    if (bCockpit && !bInspect && Run.VenueOverview.IsEmpty())
    {
        Screen.bCabinHudReleased = Screen.bShowRaceHud;
        SetCockpitMouseCapture(!Screen.bShowRaceHud);
    }
    Screen.HudModel->bShowRaceHud = Screen.bShowRaceHud;
    Screen.HudModel->bShowBoard = (Screen.bShowRaceHud ? Screen.bShowRaceInfo : bShowRaceInfoDuringCleanView);
    NoteHudActivity();
    Screen.HudModel->bShowControls = ControlsShown();
}

void ARaceSpectatorGameMode::AskReturnToStart()
{
    bReturnToStartPending=true;
}

void ARaceSpectatorGameMode::OpenStartMenuPrompt()
{
    if(Screen.StartMenu || Screen.SettingsPanel || Screen.StartMenuPrompt || bReturnToStartPending || !Worker || Phase==ERacePhase::Done) return;
    auto* World=GetWorld();
    auto* Viewport=World?World->GetGameViewport():nullptr;
    auto* PC=World?World->GetFirstPlayerController():nullptr;
    if(!Viewport || !PC) return;
    bReturnPromptPriorPaused=bPaused;
    bReturnPromptPriorCapture=bCockpitMouseCaptured;
    bReturnPromptPriorCursor=PC->bShowMouseCursor;
    if(bReturnPromptPriorCapture) SetCockpitMouseCapture(false);
    SetPaused(true);
    SAssignNew(Screen.StartMenuPrompt,SRaceMenuReturnPrompt,TFunction<void(bool)>(
        [this](bool bReturn) { ChooseStartMenuReturn(bReturn); }));
    Viewport->AddViewportWidgetContent(Screen.StartMenuPrompt.ToSharedRef(),95);
    PC->bShowMouseCursor=true;
    FInputModeUIOnly Mode;
    Mode.SetWidgetToFocus(Screen.StartMenuPrompt);
    Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
    PC->SetInputMode(Mode);
    if(FSlateApplication::IsInitialized())
        FSlateApplication::Get().SetKeyboardFocus(Screen.StartMenuPrompt,EFocusCause::SetDirectly);
}

void ARaceSpectatorGameMode::CloseStartMenuPrompt(bool bRestore)
{
    if(!Screen.StartMenuPrompt) return;
    if(GetWorld() && GetWorld()->GetGameViewport())
        GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(Screen.StartMenuPrompt.ToSharedRef());
    Screen.StartMenuPrompt.Reset();
    if(!bRestore || !GetWorld()) return;
    SetPaused(bReturnPromptPriorPaused);
    if(bCockpit && bReturnPromptPriorCapture) { SetCockpitMouseCapture(true); return; }
    if(auto* PC=GetWorld()->GetFirstPlayerController())
    {
        PC->bShowMouseCursor=bReturnPromptPriorCursor;
        FInputModeGameAndUI Mode;
        Mode.SetHideCursorDuringCapture(false);
        Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
        PC->SetInputMode(Mode);
        if(FSlateApplication::IsInitialized())
            FSlateApplication::Get().SetAllUserFocusToGameViewport(EFocusCause::SetDirectly);
    }
}

void ARaceSpectatorGameMode::ChooseStartMenuReturn(bool bReturn)
{
    if(!Screen.StartMenuPrompt || bReturnToStartPending) return;
    if(bReturn) bReturnToStartPending=true;
    else CloseStartMenuPrompt(true);
}

void ARaceSpectatorGameMode::HandleEscape()
{
    if(Screen.SettingsPanel) { CloseSettings(); return; }
    if(Screen.StartMenuPrompt) { ChooseStartMenuReturn(false); return; }
    // The garage holds no race worth confirming: Esc goes straight back to the menu.
    if(Run.bGarage && Run.bTestDrive) { GarageReload(false); return; }
    if(Run.bGarage) { AskReturnToStart(); return; }
    // Free camera holds no mouse capture, so Esc leaves it in one press.
    if(bFreeCam) { ExitFreeCam(); return; }
    // In the cockpit, give mouse control back before opening a menu.
    if(bCockpit && bCockpitMouseCaptured)
    {
        SetCockpitMouseCapture(false);
        return;
    }
    OpenStartMenuPrompt();
}

void ARaceSpectatorGameMode::KeyCockpit()
{
    if(!Run.bUseDirector || !Director || bFreeCam) {return;}
    SetCockpitLook(!bCockpit);
    SetInspect(false);
    if(bCockpit)
    {
        Director->SetManual(Director->Shot().Car,ECamKind::Onboard,PlaySeconds);
    }
}

void ARaceSpectatorGameMode::KeyInspect()
{
    if (bFreeCam) { return; }
    SetCockpitLook(false);
	SetInspect(!bInspect);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op inspect=%d"), bInspect ? 1 : 0);
}

void ARaceSpectatorGameMode::KeyCamera()
{
	if (!Run.bUseDirector || bFreeCam)
	{
		return;
	}
	SetCockpitLook(false);
	const ECamKind K = Director->Shot().Kind;
	const ECamKind Next = K == ECamKind::Trackside ? ECamKind::Chase
		: K == ECamKind::Chase ? ECamKind::Onboard
		: K == ECamKind::Onboard ? ECamKind::Heli : ECamKind::Trackside;
	Director->SetManual(INDEX_NONE, Next, PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op camera kind=%s car=%d"), CamKindName(Next), Director->Shot().Car);
}

void ARaceSpectatorGameMode::ReadDisplayPreset()
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings) return;
    DisplayPreset=Settings->GetScreenResolution();
    if(DisplayPreset.X<640 || DisplayPreset.Y<360) DisplayPreset=RaceDisplayPresets::Table[RaceDisplayPresets::Default].Output;
    bDisplayUpscaled=DisplayPreset.X>=3840 && Settings->ScalabilityQuality.ResolutionQuality<85.f;
    if(GConfig)
    {
        int32 X=0,Y=0;
        if(GConfig->GetInt(DisplayPresetSection,TEXT("PresetX"),X,GGameUserSettingsIni)
            && GConfig->GetInt(DisplayPresetSection,TEXT("PresetY"),Y,GGameUserSettingsIni)
            && X>=640 && Y>=360 && X<=7680 && Y<=4320)
        {
            DisplayPreset={X,Y};
            GConfig->GetBool(DisplayPresetSection,TEXT("Upscale4K"),bDisplayUpscaled,GGameUserSettingsIni);
            bDisplayUpscaled=DisplayPreset.X==3840 && DisplayPreset.Y==2160 && bDisplayUpscaled;
        }
    }
}

void ARaceSpectatorGameMode::RefreshDisplayRenderScale()
{
    if(!GEngine || !GEngine->GameViewport || !GEngine->GameViewport->Viewport || DisplayPreset.Y<=0) return;
    const FIntPoint Viewport=GEngine->GameViewport->Viewport->GetSizeXY();
    if(Viewport==LastDisplayViewport || Viewport.X<=0 || Viewport.Y<=0) return;
    LastDisplayViewport=Viewport;
    const FIntPoint Desired=RaceDisplayPresets::RenderFor(DisplayPreset,bDisplayUpscaled);
    // Presets describe the 3D raster, independent of monitor output. Use height
    // to retain the camera aspect ratio on ultrawide displays, with a safety cap
    // on the largest internal dimension and UE's supported 4x primary fraction.
    const float Fraction=FMath::Clamp(FMath::Min(float(Desired.Y)/Viewport.Y,
        7680.f/FMath::Max(Viewport.X,Viewport.Y)),.25f,4.f);
    if(auto* P=IConsoleManager::Get().FindConsoleVariable(TEXT("r.ScreenPercentage")))
        P->Set(100.f*Fraction,ECVF_SetByGameOverride);
    if(auto* P=IConsoleManager::Get().FindConsoleVariable(TEXT("r.SecondaryScreenPercentage.GameViewport")))
        P->Set(100.f,ECVF_SetByGameOverride);
    DisplayRenderSize={FMath::RoundToInt(Viewport.X*Fraction),FMath::RoundToInt(Viewport.Y*Fraction)};
}

void ARaceSpectatorGameMode::ApplyDisplaySettings(EWindowMode::Type Mode)
{
    auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings || IsRunningDedicatedServer() || FSimAppOptions::Get().bNullRhi) return;
    if(DisplayPreset.X<=0 || DisplayPreset.Y<=0) ReadDisplayPreset();
    const FIntPoint Size=SelectOutputMode(DisplayPreset,Mode,GetDisplayExtents(*Settings));
    Settings->SetFullscreenMode(Mode);
    Settings->SetScreenResolution(Size);
    if(FSimAppOptions::Get().bRenderOffscreen && (Run.bScripted || !Run.SettingsTest.IsEmpty()) && GEngine->GameViewport && GEngine->GameViewport->GetGameViewport())
        GEngine->GameViewport->GetGameViewport()->SetViewportSize(Size.X,Size.Y);
    else
        Settings->ApplyResolutionSettings(false);

    Settings->SetDynamicResolutionEnabled(false);
    // Preserve the old scalability value for migration by other builds. The
    // actual renderer gets an independent fraction (including >100%) below.
    Settings->SetResolutionScaleValueEx(bDisplayUpscaled?66.67f:100.f);
    Settings->ApplyNonResolutionSettings();
    Settings->ConfirmVideoMode();
    Settings->SaveSettings();
    if(GConfig)
    {
        GConfig->SetInt(DisplayPresetSection,TEXT("PresetX"),DisplayPreset.X,GGameUserSettingsIni);
        GConfig->SetInt(DisplayPresetSection,TEXT("PresetY"),DisplayPreset.Y,GGameUserSettingsIni);
        GConfig->SetBool(DisplayPresetSection,TEXT("Upscale4K"),bDisplayUpscaled,GGameUserSettingsIni);
        GConfig->Flush(false,GGameUserSettingsIni);
    }
    LastDisplayViewport=FIntPoint::ZeroValue;
    RefreshDisplayRenderScale();
}

void ARaceSpectatorGameMode::SetDisplayResolution(FIntPoint Size, bool bUpscale4K)
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings || Size.X<=0 || Size.Y<=0) return;
    DisplayPreset=Size;
    bDisplayUpscaled=bUpscale4K && RaceDisplayPresets::Find(Size,true)!=INDEX_NONE;
    ApplyDisplaySettings(Settings->GetFullscreenMode());
}

void ARaceSpectatorGameMode::SetDisplayWindowMode(EWindowMode::Type Mode)
{
    ApplyDisplaySettings(Mode);
}

void ARaceSpectatorGameMode::ToggleDisplayFullscreen()
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings) return;
    const EWindowMode::Type Mode=Settings->GetFullscreenMode();
    SetDisplayWindowMode(Mode==EWindowMode::Windowed ? EWindowMode::WindowedFullscreen
        : Mode==EWindowMode::WindowedFullscreen ? EWindowMode::Fullscreen : EWindowMode::Windowed);
}

void ARaceSpectatorGameMode::CycleDisplayResolution()
{
    const auto& P=RaceDisplayPresets::Table[RaceDisplayPresets::Next(DisplayPreset,bDisplayUpscaled)];
    SetDisplayResolution(P.Output,P.bUpscaled);
}

bool ARaceSpectatorGameMode::IsHdrAvailable() const
{
    return IsHDRAllowed() && GRHISupportsHDROutput;
}

bool ARaceSpectatorGameMode::IsHdrEnabled() const
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    return Settings && Settings->IsHDREnabled();
}

int32 ARaceSpectatorGameMode::HdrPeakNits() const
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    return Settings ? Settings->GetMaximumHDRDisplayNits() : 0;
}

int32 ARaceSpectatorGameMode::HdrPaperWhiteIndex() const
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    const float Nits=Settings ? Settings->GetHDRPaperWhiteNits() : RaceHdrOutput::DefaultPaperWhiteNits;
    return RaceHdrOutput::PaperWhiteIndex(Nits);
}

void ARaceSpectatorGameMode::ToggleHdr()
{
    auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings) return;
    const bool bTarget=!Settings->IsHDREnabled();
    if(bTarget && !IsHdrAvailable())
    {
        UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP hdr enable rejected: display does not report HDR support (or r.AllowHDR=0)"));
        return;
    }
    const float OsMax=HdrOsMaxLuminance();
    const int32 TargetNits=bTarget ? RaceHdrOutput::SelectNits(OsMax) : FMath::Max(1000,Settings->GetMaximumHDRDisplayNits());
    Settings->EnableHDRDisplayOutput(bTarget,TargetNits);
    Settings->SetHDRUILuminanceSeparate(false);
    // Push the HDR state into the renderer (HDR cvars, ACES tonemap parameters, paper white).
    // The viewport notices the bHDRStale mismatch on the next paint and recreates the
    // swapchain with the HDR color space by itself (FSceneViewport::UpdateViewportRHI ->
    // FD3D12Viewport::Resize -> EnableHDR/ShutdownHDR), so no explicit resize is needed here.
    Settings->ApplyNonResolutionSettings();
    Settings->SaveSettings();
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP hdr enabled=%d nits=%d paper_white=%.0f os_max=%.0f"),
        bTarget?1:0,bTarget?TargetNits:0,Settings->GetHDRPaperWhiteNits(),OsMax);
}

void ARaceSpectatorGameMode::SetHdrPaperWhite(int32 Index)
{
    auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings) return;
    const float Nits=RaceHdrOutput::PaperWhiteValue(Index);
    Settings->SetHDRPaperWhiteNits(Nits);
    Settings->SetHDRUILuminanceSeparate(false);
    Settings->ApplyNonResolutionSettings();
    Settings->SaveSettings();
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP hdr paper_white=%.0f enabled=%d"),Nits,Settings->IsHDREnabled()?1:0);
}

void ARaceSpectatorGameMode::ToggleBoard()
{
    if (Screen.bShowRaceHud) Screen.bShowRaceInfo = !Screen.bShowRaceInfo;
    else
    {
        bShowRaceInfoDuringCleanView = !bShowRaceInfoDuringCleanView;
        Screen.bShowRaceInfo = bShowRaceInfoDuringCleanView;
    }
    Screen.HudModel->bShowBoard = (Screen.bShowRaceHud ? Screen.bShowRaceInfo : bShowRaceInfoDuringCleanView);
}

void ARaceSpectatorGameMode::ToggleTower()
{
    Screen.HudModel->bTowerExpanded = !Screen.HudModel->bTowerExpanded;
}

void ARaceSpectatorGameMode::ToggleHelp()
{
	Screen.HudModel->bShowHelp = !Screen.HudModel->bShowHelp;
    if(Screen.HudModel->bShowHelp) SetCockpitMouseCapture(false);
    else if (bCockpit && !bInspect && Run.VenueOverview.IsEmpty() && !Screen.SettingsPanel
        && !Screen.bCabinHudReleased)
        SetCockpitMouseCapture(true);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op help=%d"), Screen.HudModel->bShowHelp ? 1 : 0);
}

void ARaceSpectatorGameMode::KeyAuto()
{
	if (!Run.bUseDirector || bFreeCam)
	{
		return;
	}
	SetCockpitLook(false);
	Director->ClearManual(PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op auto"));
}

ACineCameraActor* ARaceSpectatorGameMode::ActiveViewActor() const
{
	return Run.bUseDirector && AppCam ? AppCam.Get() : Camera.Get();
}

void ARaceSpectatorGameMode::KeyFreeCam()
{
	if (Phase != ERacePhase::Playing)
	{
		return;
	}
	if (bFreeCam)
	{
		ExitFreeCam();
		return;
	}
	ACineCameraActor* ViewActor = ActiveViewActor();
	if (!ViewActor)
	{
		return;
	}
	SetCockpitLook(false);
	SetInspect(false);
	StartFreeCamera(ViewActor->GetActorLocation(), ViewActor->GetActorRotation());
	if (UCineCameraComponent* Cine = ViewActor->GetCineCameraComponent())
	{
		Cine->CurrentFocalLength = 35.f;
		Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
	}
	// No mouse capture on entry: WASD flies, holding the right button and dragging turns.
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op freecam on loc=%s"), *FreeLoc.ToString());
}

void ARaceSpectatorGameMode::ExitFreeCam()
{
	if (!bFreeCam)
	{
		return;
	}
	StopFreeCamera();
	// Resume the broadcast picture with a cut, exactly like a seek.
	NoteDirectorJump();
	ForgetShot();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op freecam off"));
}

void ARaceSpectatorGameMode::StartFreeCamera(const FVector& Loc, const FRotator& Rot)
{
	FreeLoc = Loc;
	FreeRot = Rot;
	bFreeCam = true;
}

void ARaceSpectatorGameMode::StopFreeCamera()
{
	bFreeCam = false;
}

void ARaceSpectatorGameMode::LookFree(FVector2D Delta)
{
	if (!bFreeCam || Delta.IsNearlyZero() || !FMath::IsFinite(Delta.X) || !FMath::IsFinite(Delta.Y))
	{
		return;
	}
	// Uncaptured axis deltas arrive scaled well above screen pixels (≈3.4x at 150% DPI
	// scaling in verification), so the per-pixel sensitivity is lower than the old
	// captured look's .22/.20 (which targeted ≈0.22 deg per screen pixel here).
	FreeRot.Yaw = FMath::UnwindDegrees(FreeRot.Yaw + Delta.X * .065);
	FreeRot.Pitch = FMath::Clamp(FreeRot.Pitch - Delta.Y * .06, -89., 89.);
	FreeRot.Roll = 0.;
}

void ARaceSpectatorGameMode::UpdateFreeCamera(float DeltaSeconds)
{
	ACineCameraActor* ViewActor = ActiveViewActor();
	if (!ViewActor)
	{
		return;
	}
	if (!Screen.SettingsPanel && !Screen.StartMenuPrompt)
	{
		const APlayerController* PC = GetWorld() ? GetWorld()->GetFirstPlayerController() : nullptr;
		if (PC && PC->PlayerInput)
		{
			auto Key = [PC](const FKey& K) { return PC->PlayerInput->GetRawKeyValue(K); };
			const FQuat Q = FreeRot.Quaternion();
			const FVector Move = Q.GetForwardVector() * (Key(EKeys::W) - Key(EKeys::S))
				+ Q.GetRightVector() * (Key(EKeys::D) - Key(EKeys::A))
				+ FVector::UpVector * (Key(EKeys::E) - Key(EKeys::Q));
			if (!Move.IsNearlyZero())
			{
				const float SpeedCm = (Key(EKeys::LeftShift) > .5f || Key(EKeys::RightShift) > .5f) ? 10000.f : 2500.f;
				FreeLoc += Move.GetSafeNormal() * SpeedCm * DeltaSeconds;
				FreeLoc.Z = FMath::Max(FreeLoc.Z, 30.f);
			}
			// Right-drag look is applied from the MouseX/MouseY axis callbacks
			// (CabinMouseX/CabinMouseY) while the right button is held; see there.
		}
	}
	ViewActor->SetActorLocationAndRotation(FreeLoc, FreeRot);
}

void ARaceSpectatorGameMode::TogglePip()
{
	bPipEnabled = !bPipEnabled && PipCamActor.IsValid();
	PipLastFrame = -1;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op pip=%d"), bPipEnabled ? 1 : 0);
}

/** The car whose cabin the small window may show beside this shot, or none. */
int32 ARaceSpectatorGameMode::OnboardWindowCar() const
{
	if (bFreeCam || bCockpit || bInspect || !Run.VenueOverview.IsEmpty()) return INDEX_NONE;
	if (Run.bUseDirector && Director && bHasAppliedShot && Director->Shot().Kind == ECamKind::Onboard) return INDEX_NONE;
	return CarTransforms.IsValidIndex(FocusCar) ? FocusCar : bHasAppliedShot ? AppliedShot.Car : INDEX_NONE;
}

void ARaceSpectatorGameMode::UpdatePipPicture(int32 Subject)
{
	if (auto* Target = Screen.bShowRaceHud ? BattlePip.VisibleTarget() : nullptr)
	{
		Screen.HudModel->bPipVisible = true;
		Screen.HudModel->PipTarget = Target;
		Screen.HudModel->PipLabel = BattlePip.Label();
		return;
	}
	const bool bShow = Screen.bShowRaceHud && bPipEnabled && !Screen.SettingsPanel && PipCamActor.IsValid() && PipCapture.IsValid()
		&& Phase == ERacePhase::Playing && CarTransforms.IsValidIndex(Subject);
	Screen.HudModel->bPipVisible = bShow;
	Screen.HudModel->PipLabel = bShow ? FString::Printf(TEXT("ONBOARD  #%d"), Subject + 1) : FString();
	if (bShow)
	{
		Screen.HudModel->PipTarget = PipRT;
	}
	else
	{
		Screen.HudModel->PipTarget.Reset();
		PipLastFrame = -1;
		PipLastCar = INDEX_NONE;
		return;
	}
	const FTransform& Car = CarTransforms[Subject];
	PipCamActor->SetActorLocationAndRotation(Car.TransformPosition(FVector(30.0, 0.0, 145.0)),
		Car.GetRotation().Rotator() + FRotator(-5.0, 0.0, 0.0));
	const int64 Frame = ShownFrame();
	// At most 20 captures a second, as in FRaceBattlePip; a new car is captured at once.
	const double PipWall = FPlatformTime::Seconds();
	if (Subject != PipLastCar || (Frame != PipLastFrame && PipWall - PipLastCapture >= 0.05))
	{
		PipLastCapture = PipWall;
		// Wet race: same grade-down as the battle window (FRaceBattlePip::WetGain); a dry race leaves the capture's own grade.
		auto& PipGrade = PipCapture->PostProcessSettings;
		PipGrade.bOverride_ColorGain = Run.bRaceRain;
		PipGrade.ColorGain = Run.bRaceRain ? FVector4(FRaceBattlePip::WetGain, FRaceBattlePip::WetGain, FRaceBattlePip::WetGain, 1.0) : FVector4(1.0, 1.0, 1.0, 1.0);
		PipCapture->CaptureScene();
		PipLastFrame = Frame;
		PipLastCar = Subject;
	}
}

void ARaceSpectatorGameMode::ScanLaps()
{
	if (!Recording)
	{
		return;
	}
	const int64 Published = Recording->NumPublished();
	const double L = Track.Length;
	const bool bSectors = LapSectorCount > 0 && L > 0.0;
	for (; LapScanFrame < Published; ++LapScanFrame)
	{
		const FSimFrame& F = Recording->Get(LapScanFrame);
		const int32 N = FMath::Min<int32>(static_cast<int32>(F.CarCount), SimMaxCars);
		for (int32 I = 0; I < N; ++I)
		{
			const SimCarStatus& S = F.Status[I];
			if (S.car >= static_cast<uint32>(SimMaxCars))
			{
				continue;
			}
			const int32 Car = static_cast<int32>(S.car);
			// Completed lap: the sim's own last_lap_s, recorded when it changes.
			if (FMath::IsFinite(S.last_lap_s) && S.last_lap_s > 0.0)
			{
				const float V = static_cast<float>(S.last_lap_s);
				if (!bPrevLapInit[Car] || FMath::Abs(V - PrevLastLap[Car]) > 1e-4f)
				{
					LapHist[Car].Add({LapScanFrame, V});
					PrevLastLap[Car] = V;
					bPrevLapInit[Car] = true;
				}
			}
			if (!bSectors)
			{
				continue;
			}
			if (S.run_state != SIM_RUN_RUNNING || !FMath::IsFinite(S.s))
			{
				SecInit[Car] = false;
				continue;
			}
			double Raw = FMath::Fmod(S.s, L);
			if (Raw < 0.0) { Raw += L; }
			if (!SecInit[Car])
			{
				SecU[Car] = Raw;
				SecPrevRaw[Car] = Raw;
				int32 Cur = LapSectorCount - 1;
				for (int32 B = 0; B < LapSectorCount; ++B)
				{
					if (LapSectorBounds[B] <= Raw) { Cur = B; }
				}
				SecCur[Car] = Cur;
				SecNextIdx[Car] = (Cur + 1) % LapSectorCount;
				double Delta = LapSectorBounds[SecNextIdx[Car]] - Raw;
				if (Delta <= 0.0) { Delta += L; }
				SecNextBoundU[Car] = Raw + Delta;
				SecBoundFrame[Car] = LapScanFrame;
				SecHonest[Car] = false;
				SecInit[Car] = true;
				continue;
			}
			double D = Raw - SecPrevRaw[Car];
			if (D > L * 0.5) { D -= L; }
			else if (D < -L * 0.5) { D += L; }
			SecPrevRaw[Car] = Raw;
			SecU[Car] += D;
			while (SecNextBoundU[Car] <= SecU[Car] + 1e-9)
			{
				const double Dur = static_cast<double>(LapScanFrame - SecBoundFrame[Car]) / SimFrameHz;
				if (SecHonest[Car] && Dur > 1.0)
				{
					SectorEvents[Car].Add({LapScanFrame, SecCur[Car], static_cast<float>(Dur)});
				}
				const int32 Crossed = SecNextIdx[Car];
				SecCur[Car] = Crossed;
				const int32 Next = (Crossed + 1) % LapSectorCount;
				double Gap = LapSectorBounds[Next] - LapSectorBounds[Crossed];
				if (Gap <= 0.0) { Gap += L; }
				SecNextIdx[Car] = Next;
				SecNextBoundU[Car] += Gap;
				SecBoundFrame[Car] = LapScanFrame;
				SecHonest[Car] = true;
			}
		}
	}
}

float ARaceSpectatorGameMode::LastLapAt(int32 Car, int64 Frame) const
{
	if (Car < 0 || Car >= SimMaxCars || Frame < 0)
	{
		return NAN;
	}
	for (int32 I = LapHist[Car].Num() - 1; I >= 0; --I)
	{
		if (LapHist[Car][I].Frame <= Frame)
		{
			return LapHist[Car][I].Seconds;
		}
	}
	return NAN;
}

float ARaceSpectatorGameMode::BestLapAt(int32 Car, int64 Frame) const
{
	float Best = NAN;
	if (Car < 0 || Car >= SimMaxCars || Frame < 0)
	{
		return Best;
	}
	for (const FRaceLapMark& M : LapHist[Car])
	{
		if (M.Frame <= Frame && (!FMath::IsFinite(Best) || M.Seconds < Best))
		{
			Best = M.Seconds;
		}
	}
	return Best;
}

float ARaceSpectatorGameMode::BestSectorAt(int32 Car, int64 Frame, int32 Sector) const
{
	float Best = NAN;
	if (Car < 0 || Car >= SimMaxCars || Frame < 0)
	{
		return Best;
	}
	for (const FRaceSectorEvent& E : SectorEvents[Car])
	{
		if (E.Frame <= Frame && E.Completed == Sector && (!FMath::IsFinite(Best) || E.Seconds < Best))
		{
			Best = E.Seconds;
		}
	}
	return Best;
}
