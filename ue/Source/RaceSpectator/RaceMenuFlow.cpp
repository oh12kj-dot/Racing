#include "RaceMenuFlow.h"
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
#include "FormulaRoster.h"
#include "CoreGlobals.h"
#include "RaceBroadcastIntro.h"
#include "RaceFiles.h"
#include "RaceDisplayPresets.h"
#include "ClearSkyAppearance.h"
#include "RoadHotParts.h"
#include "CourseLook.h"
#include "RaceRainAppearance.h"
#include "RaceStartMenu.h"
#include "RaceSetupScreen.h"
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
#include "RaceText.h"

using namespace RaceDisplayModes;
using namespace RaceFiles;
using namespace RaceText;

void FRaceMenuFlow::FocusStartMenu()
{
	APlayerController* PC = GetWorld()->GetFirstPlayerController();
	if (!PC || !Host.Screen.StartMenu) return;
	PC->bShowMouseCursor = true;
	FInputModeGameAndUI Mode;
	Mode.SetWidgetToFocus(Host.Screen.StartMenu);
	Mode.SetHideCursorDuringCapture(false);
	Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
	PC->SetInputMode(Mode);
	if (FSlateApplication::IsInitialized())
	{
		FSlateApplication::Get().SetKeyboardFocus(Host.Screen.StartMenu, EFocusCause::SetDirectly);
	}
}

void FRaceMenuFlow::FocusOn(const TSharedPtr<SWidget>& Screen)
{
    auto* PC=GetWorld() ? GetWorld()->GetFirstPlayerController() : nullptr;
    if(!Screen || !PC) return;
    PC->bShowMouseCursor=true;
    FInputModeUIOnly Mode;
    Mode.SetWidgetToFocus(Screen);
    Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
    PC->SetInputMode(Mode);
    if(FSlateApplication::IsInitialized()) FSlateApplication::Get().SetKeyboardFocus(Screen,EFocusCause::SetDirectly);
}

void FRaceMenuFlow::FocusSettings()
{
    FocusOn(Host.Screen.SettingsPanel);
}

void FRaceMenuFlow::ToggleSettings()
{
    if(Host.Screen.SettingsPanel) { CloseSettings(); return; }
    auto* World=GetWorld();
    auto* Viewport=World ? World->GetGameViewport() : nullptr;
    auto* PC=World ? World->GetFirstPlayerController() : nullptr;
    if(!PC || !Viewport) return;
    bSettingsPriorPaused=Host.Playback.bPaused;
    bSettingsPriorCapture=Host.Cabin.bCockpitMouseCaptured;
    bSettingsPriorCursor=PC->bShowMouseCursor;
    if(bSettingsPriorCapture) Host.Cabin.SetCockpitMouseCapture(false);
    Host.Playback.SetPaused(true);

    FRaceSettingsActions Actions;
    Actions.Choice=[this](ERaceSetting Id)
    {
        const auto* GS=GEngine ? GEngine->GetGameUserSettings() : nullptr;
        switch(Id)
        {
        case ERaceSetting::Resolution: return RaceDisplayPresets::Find(Host.Display.DisplayPreset,Host.Display.bDisplayUpscaled);
        case ERaceSetting::Window:
        {
            const auto Mode=GS ? GS->GetFullscreenMode() : EWindowMode::Windowed;
            return Mode==EWindowMode::Windowed?0:Mode==EWindowMode::WindowedFullscreen?1:2;
        }
        case ERaceSetting::HdrPaperWhite: return Host.Display.HdrPaperWhiteIndex();
        default: return int32(INDEX_NONE);
        }
    };
    Actions.Choose=[this](ERaceSetting Id,int32 I)
    {
        static const EWindowMode::Type Modes[]={EWindowMode::Windowed,EWindowMode::WindowedFullscreen,EWindowMode::Fullscreen};
        if(Id==ERaceSetting::Resolution && I>=0 && I<RaceDisplayPresets::Count)
            Host.Display.SetDisplayResolution(RaceDisplayPresets::Table[I].Output,RaceDisplayPresets::Table[I].bUpscaled);
        if(Id==ERaceSetting::Window && I>=0 && I<UE_ARRAY_COUNT(Modes)) Host.Display.SetDisplayWindowMode(Modes[I]);
        if(Id==ERaceSetting::HdrPaperWhite) Host.Display.SetHdrPaperWhite(I);
        FocusSettings(); // a changed window takes the focus away
    };
    Actions.Enabled=[this](ERaceSetting Id)
    {
        switch(Id)
        {
        case ERaceSetting::Hdr: return Host.Display.IsHdrEnabled();
        case ERaceSetting::MasterSound: return !Host.RaceAudio.IsMuted();
        case ERaceSetting::TeamRadio: return Host.RaceAudio.IsRadioEnabled();
        case ERaceSetting::Commentary: return Host.RaceAudio.IsCommentaryEnabled();
        case ERaceSetting::SubtitleEnglish: return Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::English);
        case ERaceSetting::SubtitleJapanese: return Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese);
        case ERaceSetting::BattlePip: return Host.Pip.BattlePip.IsEnabled();
        case ERaceSetting::Surround: return Host.RaceAudio.IsSurround();
        case ERaceSetting::ControlsAutoHide: return Host.HudDesk.bControlsAutoHide;
        default: return false;
        }
    };
    Actions.Toggle=[this](ERaceSetting Id)
    {
        switch(Id)
        {
        case ERaceSetting::Hdr: Host.Display.ToggleHdr(); FocusSettings(); break;
        case ERaceSetting::MasterSound: Host.RaceAudio.ToggleMute(); break;
        case ERaceSetting::TeamRadio: Host.RaceAudio.ToggleRadio(); break;
        case ERaceSetting::Commentary: Host.RaceAudio.ToggleCommentary(); break;
        case ERaceSetting::SubtitleEnglish: Host.RaceAudio.ToggleSubtitle(ERaceSubtitle::English); break;
        case ERaceSetting::SubtitleJapanese: Host.RaceAudio.ToggleSubtitle(ERaceSubtitle::Japanese); break;
        case ERaceSetting::BattlePip:
            Host.Pip.BattlePip.SetEnabled(!Host.Pip.BattlePip.IsEnabled());
            if(GConfig) GConfig->SetBool(TEXT("RaceSpectator.Immersion"),TEXT("BattlePip"),Host.Pip.BattlePip.IsEnabled(),GGameUserSettingsIni);
            break;
        case ERaceSetting::Surround: Host.RaceAudio.SetSurround(!Host.RaceAudio.IsSurround()); break;
        case ERaceSetting::ControlsAutoHide: Host.HudDesk.SetControlsAutoHide(!Host.HudDesk.bControlsAutoHide); break;
        default: break;
        }
    };
    // The four volume rows are in the order of ERaceAudioBus.
    static const auto Bus=[](ERaceSetting Id) { return static_cast<ERaceAudioBus>(int32(Id)-int32(ERaceSetting::RadioVolume)); };
    static_assert(int32(ERaceSetting::LiveVolume)-int32(ERaceSetting::RadioVolume)==int32(ERaceAudioBus::Live));
    Actions.Level=[this](ERaceSetting Id) { return Id==ERaceSetting::CabinMotion ? Host.Cabin.CabinMotionStrength : Host.RaceAudio.GetVolume(Bus(Id)); };
    Actions.SetLevel=[this](ERaceSetting Id,float V) { if(Id==ERaceSetting::CabinMotion) Host.Cabin.SetCabinMotion(V); else Host.RaceAudio.SetVolume(Bus(Id),V); };
    Actions.HdrAvailable=[this]() { return Host.Display.IsHdrAvailable(); };
    Actions.DisplayStatus=[this]()
    {
        const auto* ViewportClient=GetWorld() ? GetWorld()->GetGameViewport() : nullptr;
        const FIntPoint ViewSize=ViewportClient && ViewportClient->Viewport ? ViewportClient->Viewport->GetSizeXY() : FIntPoint::ZeroValue;
        return FText::FromString(FString::Printf(TEXT("出力 %d × %d  /  3D 描画 %d × %d"),
            ViewSize.X,ViewSize.Y,Host.Display.DisplayRenderSize.X,Host.Display.DisplayRenderSize.Y));
    };
    Actions.Flush=[this](){Host.RaceAudio.SaveSettings();};
    Actions.Close=[this](){CloseSettings();};
    SAssignNew(Host.Screen.SettingsPanel,SRaceSettings,MoveTemp(Actions));
    Viewport->AddViewportWidgetContent(Host.Screen.SettingsPanel.ToSharedRef(),90);
    FocusSettings();
}

void FRaceMenuFlow::CloseSettings(bool bRestore)
{
    if(!Host.Screen.SettingsPanel) return;
    Host.RaceAudio.SaveSettings();
    if(GetWorld() && GetWorld()->GetGameViewport())
        GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(Host.Screen.SettingsPanel.ToSharedRef());
    Host.Screen.SettingsPanel.Reset();
    if(!bRestore || !GetWorld()) return;
    Host.Playback.SetPaused(bSettingsPriorPaused);
    if(Host.Screen.StartMenu) { FocusStartMenu(); return; }
    if(Host.Cabin.bCockpit && bSettingsPriorCapture) { Host.Cabin.SetCockpitMouseCapture(true); return; }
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

void FRaceMenuFlow::SetWaitingForChoice(bool bWait)
{
	bWaitingForRaceChoice = bWait;
}

void FRaceMenuFlow::ReadIntroOptions()
{
	bForceBroadcastIntro = FSimAppOptions::Get().bEnableBroadcastIntro;
	FSimAppOptions::Get().BroadcastIntroCapture.Read(Host.Reports.BroadcastIntroCapturePath);
	FSimAppOptions::Get().BroadcastIntroReport.Read(Host.Reports.BroadcastIntroReportPath);
}

ERaceMenuStep FRaceMenuFlow::TickStartMenu(uint32& RaceLaps)
{
	if (PendingMenuLaps)
	{
		const uint32 Laps = PendingMenuLaps;
		if (Host.Run.bGarage)
		{
			// The race build below blocks for seconds: put the loading card on screen first.
			if (!Host.Screen.LoadingOverlay.IsValid()) { ShowLoading(Host.Run.bTestDrive ? TEXT("Test drive") : TEXT("Garage")); LoadingHoldFrames = 3; return ERaceMenuStep::Busy; }
			if (LoadingHoldFrames > 0) { --LoadingHoldFrames; return ERaceMenuStep::Busy; }
		}
		bWaitingForRaceChoice = false;
		RemoveStartMenu();
		if (FSlateApplication::IsInitialized()) FSlateApplication::Get().SetAllUserFocusToGameViewport();
		if (!Host.Run.bGarage && QueueBroadcastIntro(Laps)) return ERaceMenuStep::Busy;
		RaceLaps = Laps;
		return ERaceMenuStep::StartRace;
	}
	if (!Host.Screen.StartMenu)
	{
		UGameViewportClient* Viewport = GetWorld()->GetGameViewport();
		if (!Viewport || !GetWorld()->GetFirstPlayerController()) return ERaceMenuStep::Busy;
		SAssignNew(Host.Screen.StartMenu, SRaceStartMenu, StartMenuActions());
		Viewport->AddViewportWidgetContent(Host.Screen.StartMenu.ToSharedRef(), 20);
		StartMenuShownAt = FPlatformTime::Seconds();
		bRefocusStartMenu = true;
	}
	if (bRefocusStartMenu)
	{
		if(!Host.Screen.SettingsPanel && !Host.Screen.SetupScreen) FocusStartMenu();
		bRefocusStartMenu = false;
	}
	return ERaceMenuStep::Open;
}

void FRaceMenuFlow::TakeChosen()
{
	const FRaceSetup& Chosen = Host.Setup.Chosen;
	Host.Run.bFormulaRace = Chosen.FirstClass() == ERaceClass::Formula;
	Host.Run.bRoadRace = Chosen.FirstClass() == ERaceClass::Road;
	Host.Run.bRaceRain = Chosen.Weather != 0;
	Host.Run.bRaceContactDamage = Chosen.Damage != 0;
}

void FRaceMenuFlow::StartChosen()
{
	if (PendingMenuLaps) return;
	TakeChosen();
	Host.Setup.Use(true);
	Host.Setup.Remember();
	PendingMenuLaps = Host.Setup.Chosen.Laps;
}

void FRaceMenuFlow::OpenSetupScreen()
{
	UGameViewportClient* Viewport = GetWorld() ? GetWorld()->GetGameViewport() : nullptr;
	if (!Viewport || PendingMenuLaps || Host.Screen.SetupScreen) return;
	FRaceSetupActions Actions;
	Actions.Setup = &Host.Setup.Chosen;
	Actions.Kept = [this](int32 Slot) -> const TOptional<FRaceSetupFile::FSlot>& { return Host.Setup.Kept(Slot); };
	Actions.Keep = [this](int32 Slot, const FString& Name) { Host.Setup.KeepAs(Slot, Name); };
	Actions.Take = [this](int32 Slot) { Host.Setup.TakeFrom(Slot); };
	Actions.Rename = [this](int32 Slot, const FString& Name) { Host.Setup.Rename(Slot, Name); };
	Actions.Forget = [this](int32 Slot) { Host.Setup.Forget(Slot); };
	Actions.Notice = [this]() { return Host.Setup.Notice(); };
	Actions.FeatureRequested = [this](bool bPersonality) { return Host.Setup.FeatureRequested(bPersonality); };
	Actions.SetFeature = [this](bool bPersonality, bool bOn) { if (!PendingMenuLaps) Host.Setup.SetFeature(bPersonality,bOn); };
	Actions.NewSeries = [this]() { if (!PendingMenuLaps) Host.SeriesDesk.RestartSeries(); };
	Actions.SeriesProgress = [this](FString& Text) { return Host.SeriesDesk.SeriesProgress(Text); };
	Actions.Start = [this]() { StartChosen(); };
	Actions.SeriesNeedsRestart = [this]() { return Host.SeriesDesk.NeedsRestart(Host.Setup.Chosen); };
	Actions.Close = [this]() { CloseSetupScreen(true); };
	SAssignNew(Host.Screen.SetupScreen, SRaceSetupScreen, MoveTemp(Actions));
	Viewport->AddViewportWidgetContent(Host.Screen.SetupScreen.ToSharedRef(), 60);
	FocusOn(Host.Screen.SetupScreen);
}

void FRaceMenuFlow::CloseSetupScreen(bool bRestore)
{
	if (!Host.Screen.SetupScreen) return;
	if (GetWorld() && GetWorld()->GetGameViewport()) GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(Host.Screen.SetupScreen.ToSharedRef());
	Host.Screen.SetupScreen.Reset();
	if (bRestore) FocusStartMenu();
}

/** What the buttons and keys of the start menu do. */
FRaceStartActions FRaceMenuFlow::StartMenuActions()
{
	FRaceStartActions Actions;
	Actions.Setup = &Host.Setup.Chosen;
	Actions.Garage = [this]()
	{
		if (PendingMenuLaps) return;
		Host.Run.bGarage = true;
		// Garage is a separate mode; it must not consume or modify the race setup.
		Host.Run.bFormulaRace = Host.Run.bRoadRace = false;
		Host.Run.bRaceRain = Host.Run.bRaceContactDamage = false;
		Host.Setup.Use(false);
		PendingMenuLaps = 5;
	};
	Actions.EditSetup = [this]() { OpenSetupScreen(); };
	Actions.Notice = [this]() { return Host.Setup.Notice(); };
	Actions.Exit = []() { FPlatformMisc::RequestExitWithStatus(false, 0); };
	Actions.Settings = [this]() { ToggleSettings(); };
	Actions.CycleResolution = [this]() { Host.Display.CycleDisplayResolution(); bRefocusStartMenu = true; };
	Actions.CycleWindowMode = [this]() { Host.Display.ToggleDisplayFullscreen(); bRefocusStartMenu = true; };
	Actions.DisplayStatus = [this]()
	{
		const auto* Settings = GEngine ? GEngine->GetGameUserSettings() : nullptr;
		const EWindowMode::Type Mode = Settings ? Settings->GetFullscreenMode() : EWindowMode::Windowed;
		const TCHAR* ModeText = Mode == EWindowMode::Fullscreen ? TEXT("Fullscreen") :
			Mode == EWindowMode::WindowedFullscreen ? TEXT("Borderless") : TEXT("Windowed");
		return FText::FromString(FString::Printf(TEXT("DISPLAY   /   %d x %d%s   /   %s"),
			Host.Display.DisplayPreset.X, Host.Display.DisplayPreset.Y, Host.Display.bDisplayUpscaled ? TEXT(" upscaled") : TEXT(""), ModeText));
	};
	return Actions;
}

void FRaceMenuFlow::ShowLoading(const TCHAR* Subtitle)
{
    if (Host.Screen.LoadingOverlay.IsValid()) return;
    auto* World = GetWorld();
    if (!World || !World->GetGameViewport()) return;
    SAssignNew(Host.Screen.LoadingOverlay, SRaceLoadingOverlay, FString(Subtitle));
    World->GetGameViewport()->AddViewportWidgetContent(Host.Screen.LoadingOverlay.ToSharedRef(), 100);
    LoadingShownFrames = 0;
}

void FRaceMenuFlow::HideLoading()
{
    if (!Host.Screen.LoadingOverlay.IsValid()) return;
    if (GEngine && GEngine->GameViewport) GEngine->GameViewport->RemoveViewportWidgetContent(Host.Screen.LoadingOverlay.ToSharedRef());
    Host.Screen.LoadingOverlay.Reset();
}

void FRaceMenuFlow::RemoveStartMenu()
{
	CloseSetupScreen(false);
	if (Host.Screen.StartMenu && GetWorld() && GetWorld()->GetGameViewport())
	{
		GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(Host.Screen.StartMenu.ToSharedRef());
	}
	Host.Screen.StartMenu.Reset();
}

bool FRaceMenuFlow::QueueBroadcastIntro(uint32 Laps)
{
	// Normal menu starts get the card. Existing unattended menu regressions stay
	// fast and unchanged unless explicitly probing this presentation.
	if (!bForceBroadcastIntro && (Host.Run.StartMenuTestLaps || FApp::IsUnattended() ||
		FSimAppOptions::Get().bRenderOffscreen || FSimAppOptions::Get().bNullRhi)) return false;
	auto* Viewport = GetWorld() ? GetWorld()->GetGameViewport() : nullptr;
	if (!Viewport || !FSlateApplication::IsInitialized()) return false;

	FString Cars = TEXT("24 CARS"), Rules = Laps == 8 ? TEXT("MANDATORY STOP   /   LAPS 3–5") : TEXT("NO PIT STOPS");
	if (Host.Setup.InUse())
	{
		Cars = RaceSetupRules::CarsTitle(Host.Setup.Chosen.Cars);
		Rules = RaceSetupRules::PitTitle(Host.Setup.Chosen);
	}
	static const TCHAR* const Pairs[] = {TEXT("GT3   +   ROAD SPORT"), TEXT("F1   +   GT3"), TEXT("F1   +   ROAD SPORT"), TEXT("F1   +   GT3   +   ROAD SPORT")};
	const bool bPair = Host.Setup.InUse() && Host.Setup.Chosen.Class == FRaceSetup::Mixed;
	const FString Title = bPair ? Pairs[Host.Setup.Chosen.Mix] : Host.Run.bRoadRace ? TEXT("ROAD SPORT") : Host.Run.bFormulaRace ? TEXT("F1") : TEXT("GT3 SPRINT");
	const FString Tyres = bPair ? (Host.Setup.Chosen.Mix == FRaceSetup::FormulaGT3Road ? TEXT("THREE CLASSES") : TEXT("TWO CLASSES")) : Host.Run.bRoadRace ? TEXT("ROAD TYRES") : Host.Run.bRaceRain ? TEXT("RAIN TYRES") : TEXT("SLICK TYRES");
	// The card names the circuit before the race itself is decided.
	RaceFiles::SelectedTrack() = Host.Setup.InUse() ? Host.Setup.Chosen.Track : 0;
	SAssignNew(Host.Screen.BroadcastIntro, SRaceBroadcastIntro, FString::Printf(TEXT("%u LAPS  /  %s"), Laps, *Cars), Rules, Host.Run.bRaceRain, Title, Tyres)
		.Visibility(EVisibility::HitTestInvisible);
	Viewport->AddViewportWidgetContent(Host.Screen.BroadcastIntro.ToSharedRef(), 30);
	BroadcastIntroPendingLaps = Laps;
	BroadcastIntroQueuedFrame = GFrameCounter;
	TraceBroadcastIntro(TEXT("card"));
	return true;
}

void FRaceMenuFlow::TraceBroadcastIntro(const TCHAR* Stage, int64 Published, int64 Target)
{
	if (Host.Reports.BroadcastIntroReportPath.IsEmpty()) return;
	const FRaceSubtitleText IntroSubtitle = Host.RaceAudio.CurrentSubtitle();
	FFileHelper::SaveStringToFile(FString::Printf(TEXT("%s frame=%llu painted=%d published=%lld target=%lld live_s=%.3f subtitle=%d\n"),
		Stage, static_cast<unsigned long long>(GFrameCounter), Host.Screen.BroadcastIntro && Host.Screen.BroadcastIntro->HasPainted(),
		static_cast<long long>(Published), static_cast<long long>(Target), Host.Playback.PlaySeconds,
			!IntroSubtitle.English.IsEmpty() || !IntroSubtitle.Japanese.IsEmpty()),
		*Host.Reports.BroadcastIntroReportPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append);
}

void FRaceMenuFlow::RemoveBroadcastIntro()
{
	BroadcastIntroPendingLaps = 0;
	if (Host.Screen.BroadcastIntro && GetWorld() && GetWorld()->GetGameViewport())
		GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(Host.Screen.BroadcastIntro.ToSharedRef());
	Host.Screen.BroadcastIntro.Reset();
}

void FRaceMenuFlow::TickGarageLoading()
{
    if (Host.Run.bGarage && !Host.Run.GaragePhotoCamera.bEnabled)
    {
        if (!Host.Screen.LoadingOverlay.IsValid() && LoadingShownFrames == 0 && !Host.Screen.GarageOverlay.IsValid()) { ShowLoading(Host.Run.bTestDrive ? TEXT("Test drive") : TEXT("Garage")); LoadingHoldFrames = 3; }
        if (Host.Screen.LoadingOverlay.IsValid() && Host.Screen.GarageOverlay.IsValid() && Host.Garage.GarageReloadOptions.IsEmpty()
            && Host.Playback.Recording && Host.Playback.Recording->NumPublished() > 0 && ++LoadingShownFrames > 20)
        {
            HideLoading();
            LoadingShownFrames = -1; // done: never show again in this world
        }
    }
}

/** Another garage class or the test drive was asked for. True: this world is about to be replaced. */
bool FRaceMenuFlow::TickGarageReload()
{
	if (Host.Garage.GarageReloadOptions.IsEmpty()) return false;
    // Draw the loading card first: the level load below blocks, and the last drawn frame stays up.
    if (!Host.Screen.LoadingOverlay.IsValid())
    {
        ShowLoading(Host.Run.bTestDrive || Host.Garage.GarageReloadOptions.Contains(TEXT("TestDrive=1")) ? TEXT("Test drive") : TEXT("Garage"));
        LoadingHoldFrames = 3;
        return true;
    }
    if (LoadingHoldFrames > 0) { --LoadingHoldFrames; return true; }
    const FString Options=Host.Garage.TakeGarageReload();
    const FString Map=UGameplayStatics::GetCurrentLevelName(&Host,true);
    if(!Map.IsEmpty())
    {
        Host.RaceAudio.SaveSettings();
        UGameplayStatics::OpenLevel(&Host,FName(*Map),true,Options);
    }
    return true;
}

/** True: the viewer goes back to the start menu and this world is about to be replaced. */
bool FRaceMenuFlow::TickReturnToStart()
{
	if (!bReturnToStartPending) return false;
    bReturnToStartPending=false;
    const FString Map=UGameplayStatics::GetCurrentLevelName(&Host,true);
    if(Map.IsEmpty())
    {
        CloseStartMenuPrompt(true);
        return true;
    }
    Host.RaceAudio.SaveSettings();
    // Non-seamless travel gives the next race a new world, worker, replay and widget tree.
    // EndPlay releases the current recording, render actors and input before the new menu.
    UGameplayStatics::OpenLevel(&Host,FName(*Map),true,TEXT("SpectatorMenuReturned=1"));
    return true;
}

/** The laps of the race waiting behind the opening card, or 0 while the card is not on screen yet. */
uint32 FRaceMenuFlow::TakeIntroLaps()
{
	// Give Slate a render opportunity before synchronous map preparation. A
	// minimized or unattached window must not wait indefinitely for a paint.
	if (!Host.Screen.BroadcastIntro->HasPainted() && GFrameCounter <= BroadcastIntroQueuedFrame) return 0;
	const uint32 Laps = BroadcastIntroPendingLaps;
	BroadcastIntroPendingLaps = 0;
	TraceBroadcastIntro(TEXT("setup"));
	return Laps;
}

void FRaceMenuFlow::ShowPreroll(int64 Published, int64 Target)
{
	// Loading only prepares the card. The first Playing tick owns the grid call.
	Host.Screen.BroadcastIntro->SetPrerollProgress(Published, Target);
	if (Published > 0)
	{
		const auto& GridFrame = Host.Playback.Recording->Get(0);
		if (!bGridPreviewShown && GridFrame.ClassCount > 0)
		{
			FString Line = FString::Printf(TEXT("%s   #%u"), GridFrame.ClassCount > 1 ? TEXT("FRONT ROW") : TEXT("ON THE GRID"), GridFrame.Classification[0]+1);
			if (GridFrame.ClassCount > 1) { Line += FString::Printf(TEXT(" / #%u"), GridFrame.Classification[1]+1); }
			if (GridFrame.ClassCount >= 5) { Line += FString::Printf(TEXT("      WATCH   #%u  (P5)"), GridFrame.Classification[4]+1); }
			if (RaceRoster::Enabled())
			{
				// Grid introduction (immersion idea 6): the first five on the grid by name, team and nation.
				for (int32 P = 0; P < FMath::Min<int32>(5, GridFrame.ClassCount); ++P)
				{
					const int32 Car = int32(GridFrame.Classification[P]);
					const FormulaRoster::FTeam* Team = Host.Run.ClassOf(Car)==ERaceClass::Formula ? FormulaRoster::Find(Car) : nullptr;
					Line += FString::Printf(TEXT("\nP%d   %s"), P + 1, *RaceRoster::Introduce(Car, Team ? Team->Name : nullptr,
						Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese) && !Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::English)));
				}
			}
			if (Host.Qualifying.Ran())
			{
				Line = FString::Printf(TEXT("GRID SET BY QUALIFYING   /   POLE  %s\n"), *RaceRoster::Label(int32(GridFrame.Classification[0]))) + Line;
			}
			int32 Strong = -1, Weak = -1;
			Host.Screen.BroadcastIntro->SetGridLine(MoveTemp(Line), RaceRoster::Abilities(int32(GridFrame.Classification[0]), Strong, Weak));
			bGridPreviewShown = true;
			GridShownAt = FPlatformTime::Seconds();
			GridShownFrame = GFrameCounter;
			TraceBroadcastIntro(TEXT("grid_preview"), Published, Target);
			if (!Host.Reports.BroadcastIntroCapturePath.IsEmpty())
				FScreenshotRequest::RequestScreenshot(Host.Reports.BroadcastIntroCapturePath, true, false);
		}
	}
}

bool FRaceMenuFlow::GridWasRead() const
{
	return !bGridPreviewShown || Host.Run.bGarage || (FPlatformTime::Seconds() - GridShownAt >= 2.7 && GFrameCounter > GridShownFrame + 1);
}

void FRaceMenuFlow::AskReturnToStart()
{
    bReturnToStartPending=true;
}

void FRaceMenuFlow::OpenStartMenuPrompt()
{
    if(Host.Screen.StartMenu || Host.Screen.SettingsPanel || Host.Screen.StartMenuPrompt || bReturnToStartPending || !Host.Playback.Worker || Host.Playback.Phase==ERacePhase::Done) return;
    auto* World=GetWorld();
    auto* Viewport=World?World->GetGameViewport():nullptr;
    auto* PC=World?World->GetFirstPlayerController():nullptr;
    if(!Viewport || !PC) return;
    bReturnPromptPriorPaused=Host.Playback.bPaused;
    bReturnPromptPriorCapture=Host.Cabin.bCockpitMouseCaptured;
    bReturnPromptPriorCursor=PC->bShowMouseCursor;
    if(bReturnPromptPriorCapture) Host.Cabin.SetCockpitMouseCapture(false);
    Host.Playback.SetPaused(true);
    SAssignNew(Host.Screen.StartMenuPrompt,SRaceMenuReturnPrompt,TFunction<void(bool)>(
        [this](bool bReturn) { ChooseStartMenuReturn(bReturn); }));
    Viewport->AddViewportWidgetContent(Host.Screen.StartMenuPrompt.ToSharedRef(),95);
    PC->bShowMouseCursor=true;
    FInputModeUIOnly Mode;
    Mode.SetWidgetToFocus(Host.Screen.StartMenuPrompt);
    Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
    PC->SetInputMode(Mode);
    if(FSlateApplication::IsInitialized())
        FSlateApplication::Get().SetKeyboardFocus(Host.Screen.StartMenuPrompt,EFocusCause::SetDirectly);
}

void FRaceMenuFlow::CloseStartMenuPrompt(bool bRestore)
{
    if(!Host.Screen.StartMenuPrompt) return;
    if(GetWorld() && GetWorld()->GetGameViewport())
        GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(Host.Screen.StartMenuPrompt.ToSharedRef());
    Host.Screen.StartMenuPrompt.Reset();
    if(!bRestore || !GetWorld()) return;
    Host.Playback.SetPaused(bReturnPromptPriorPaused);
    if(Host.Cabin.bCockpit && bReturnPromptPriorCapture) { Host.Cabin.SetCockpitMouseCapture(true); return; }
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

void FRaceMenuFlow::ChooseStartMenuReturn(bool bReturn)
{
    if(!Host.Screen.StartMenuPrompt || bReturnToStartPending) return;
    if(bReturn) bReturnToStartPending=true;
    else CloseStartMenuPrompt(true);
}
