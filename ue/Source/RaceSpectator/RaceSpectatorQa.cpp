#include "RaceSpectatorQa.h"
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
#include "RaceSetupScreen.h"
#include "RaceSetupSelfTest.h"
#include "RaceSettings.h"
#include "VenueRoadDetail.h"
#include "RaceRoster.h"
#include "RaceGarageStudio.h"
#include "RaceQaSurfaceId.h"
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

using namespace RaceDisplayModes;
using namespace RaceFiles;
using namespace RaceStatus;
using namespace RaceText;
using namespace RaceWheels;

/** The checks that need no race. True: one was asked for and the app is ending. */
bool FRaceSpectatorQa::RunSettingsSelfTests()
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
bool FRaceSpectatorQa::ReadMenuTests()
{
    FSimAppOptions::Get().SettingsTest.Read(Host.Run.SettingsTest);
    FSimAppOptions::Get().RaceSetupTest.Read(RaceSetupReport);
    FSimAppOptions::Get().QualifyingCapture.Read(Host.Qualifying.CapturePath);
    FSimAppOptions::Get().QualifyingEnter.Read(Host.Qualifying.AsIfEnter);
    if (bCmdGarageMenuTest) FSimAppOptions::Get().RaceMenuReport.Read(GarageCatalogReport);
    FSimAppOptions::Get().SettingsReport.Read(SettingsTestReport);
    FSimAppOptions::Get().SettingsCapture.Read(SettingsTestCapture);
	FString TestChoice;
	if (FSimAppOptions::Get().RaceMenuTest.Read(TestChoice))
	{
		if (TestChoice == TEXT("5-key") || TestChoice == TEXT("5-click")) Host.Run.StartMenuTestLaps = 5;
		if (TestChoice == TEXT("8-key") || TestChoice == TEXT("8-click")) Host.Run.StartMenuTestLaps = 8;
		if (TestChoice == TEXT("12-key") || TestChoice == TEXT("12-click")) Host.Run.StartMenuTestLaps = 12;
		if (TestChoice == TEXT("formula8-click") || TestChoice == TEXT("formula8-key"))
        {
            Host.Run.StartMenuTestLaps = 8;
            bStartMenuTestFormula = true;
        }
        if (TestChoice == TEXT("formula-click") || TestChoice == TEXT("formula-key"))
        {
            Host.Run.StartMenuTestLaps = 5;
            bStartMenuTestFormula = true;
        }
        if (TestChoice == TEXT("road-click") || TestChoice == TEXT("road-key") ||
            TestChoice == TEXT("road8-click") || TestChoice == TEXT("road8-key"))
        {
            Host.Run.StartMenuTestLaps = TestChoice.StartsWith(TEXT("road8-")) ? 8 : 5;
            bStartMenuTestRoad = true;
        }
        if (!Host.Run.StartMenuTestLaps)
        {
			Host.Fail(TEXT("Race menu test expects 5, 8, 12, formula, formula8, road or road8 followed by -key or -click"), 4);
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
        bMenuRoundTripFirst=!UGameplayStatics::HasOption(Host.OptionsString,TEXT("SpectatorMenuReturned"));
        Host.Run.StartMenuTestLaps=bMenuRoundTripFirst?8:5;
        bStartMenuTestRain=bMenuRoundTripFirst;
        bStartMenuTestDamage=false;
        bStartMenuTestMouse=bMenuRoundTripFirst;
    }
	FSimAppOptions::Get().RaceMenuCapture.Read(StartMenuCapturePath);
	return true;
}

FString FRaceSpectatorQa::SettingsReport() const
{
    const auto* GS=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    return FString::Printf(TEXT("open=%d\npause=%d\ncapture=%d\nresolution=%dx%d\nupscaled=%d\nwindow=%d\nmaster=%d\nradio=%d\ncommentary=%d\nsubtitles_en=%d\nsubtitles_ja=%d\nvolumes=%.2f,%.2f,%.2f,%.2f\nhdr_available=%d\nhdr=%d\nhdr_nits=%d\nhdr_paper_white=%.0f\n"),
        Host.Screen.SettingsPanel.IsValid(),Host.Playback.bPaused,Host.Cabin.bCockpitMouseCaptured,Host.Display.DisplayPreset.X,Host.Display.DisplayPreset.Y,Host.Display.bDisplayUpscaled,
        GS?int32(GS->GetFullscreenMode()):-1,!Host.RaceAudio.IsMuted(),Host.RaceAudio.IsRadioEnabled(),Host.RaceAudio.IsCommentaryEnabled(),
        Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::English),Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese),
        Host.RaceAudio.GetVolume(ERaceAudioBus::Radio),Host.RaceAudio.GetVolume(ERaceAudioBus::Commentary),
        Host.RaceAudio.GetVolume(ERaceAudioBus::Cabin),Host.RaceAudio.GetVolume(ERaceAudioBus::Live),
        Host.Display.IsHdrAvailable()?1:0,Host.Display.IsHdrEnabled()?1:0,Host.Display.HdrPeakNits(),GS?GS->GetHDRPaperWhiteNits():0.f);
}

void FRaceSpectatorQa::TickSettingsTest(double MenuAge)
{
    if(SettingsTestFinishedAt>0.)
    {
        if(MenuAge>SettingsTestFinishedAt+.55) FPlatformMisc::RequestExitWithStatus(false,uint8(SettingsTestExit));
        return;
    }
    if(!Host.Screen.SettingsPanel && MenuAge>.30)
    {
        const FKeyEvent Event(EKeys::F8,FModifierKeysState(),0,false,0,0);
        Host.Screen.StartMenu->OnKeyDown(Host.Screen.StartMenu->GetCachedGeometry(),Event);
        SettingsTestOpenedAt=MenuAge;
    }
    if(!Host.Screen.SettingsPanel || MenuAge<SettingsTestOpenedAt+.90) return;
    const bool bWrite=Host.Run.SettingsTest==TEXT("write");
    const bool bWritten=!bWrite || Host.Screen.SettingsPanel->RunWriteCheck();
    const auto* GS=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    bool bPass=bWritten && GS && GS->GetFullscreenMode()==EWindowMode::Windowed &&
        RaceDisplayPresets::Find(Host.Display.DisplayPreset,Host.Display.bDisplayUpscaled)==RaceDisplayPresets::Wqhd &&
        Host.RaceAudio.IsMuted() && !Host.RaceAudio.IsRadioEnabled() && !Host.RaceAudio.IsCommentaryEnabled() &&
        Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::English) && Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese);
    for(int32 I=0;I<4;++I)
    {
        const float Expected=I==3?FRaceAudio::MaxUserVolume:FRaceAudio::MaxUserVolume*(.45f+float(I)*.15f);
        bPass &= FMath::IsNearlyEqual(Host.RaceAudio.GetVolume(static_cast<ERaceAudioBus>(I)),Expected,.075f);
    }
    const FString Report=FString::Printf(TEXT("settings=%s\n"),bPass?TEXT("pass"):TEXT("fail"))+SettingsReport();
    if(!SettingsTestReport.IsEmpty()) FFileHelper::SaveStringToFile(Report,*SettingsTestReport);
    if(!SettingsTestCapture.IsEmpty()) FScreenshotRequest::RequestScreenshot(SettingsTestCapture,true,false);
    SettingsTestExit=bPass?0:7;
    SettingsTestFinishedAt=MenuAge;
}

void FRaceSpectatorQa::TickRaceSetupTest(double MenuAge)
{
	if (MenuAge < RaceSetupStepAt + .9) return;
	RaceSetupStepAt = MenuAge;
	const FString& Report = RaceSetupReport;
	const auto Picture = [&Report](const TCHAR* Name) { FScreenshotRequest::RequestScreenshot(FString::Printf(TEXT("%s.%s.png"), *Report, Name), true, false); };
	const auto Wrong = [this](const FString& What) { if (!What.IsEmpty()) RaceSetupWrong += What + TEXT("\n"); };
	const auto Press = [this](const FKey& Key)
	{
		Host.Screen.StartMenu->OnKeyDown(Host.Screen.StartMenu->GetCachedGeometry(), FKeyEvent(Key, FModifierKeysState(), 0, false, 0, 0));
	};
	FRaceSetup& Setup = Host.Setup.Chosen;
	switch (RaceSetupStep++)
	{
	case 0:
		Wrong(RunRaceSetupSelfTest(FPaths::GetPath(Report)));
		Setup = FRaceSetup();
		break;
	case 1: Picture(TEXT("menu")); break;
	case 2:
	{
		const double Before = FPlatformTime::Seconds();
		Press(EKeys::C);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP setup screen open_ms=%.1f"), (FPlatformTime::Seconds() - Before) * 1000.);
		if (!Host.Screen.SetupScreen) Wrong(TEXT("C does not open the setup screen"));
		break;
	}
	case 3:
		if (!Host.Screen.SetupScreen || !Host.Screen.SetupScreen->RunFeatureInputCheck()) Wrong(TEXT("independent feature controls"));
		{
			FRaceSetupFile Saved;
			if (Saved.Read(Report+TEXT(".json"),false)!=FRaceSetupFile::ERead::Whole
				|| Saved.Last.DriverPersonality!=Setup.DriverPersonality || Saved.Last.Penalties!=Setup.Penalties
				|| !Saved.Last.DriverPersonality.IsSet() || !Saved.Last.Penalties.IsSet()
				|| Saved.Last.PersonaRequested(true) || !Saved.Last.PenaltiesRequested(false)) Wrong(TEXT("feature choices persist immediately"));
		}
		Picture(TEXT("setup")); break;
    case 4:
        if (!Host.Screen.SetupScreen || !Host.Screen.SetupScreen->RunShowRulesCheck()) Wrong(TEXT("find simulation rules"));
        break;
    case 5: Picture(TEXT("rules")); break;
	case 6:
		if (Host.Screen.SetupScreen) Wrong(Host.Screen.SetupScreen->RunCheck());
		Setup = FRaceSetup();
		Setup.Class = FRaceSetup::Road;
		Setup.LineUp = FRaceSetup::ByModel;
		Setup.Laps = 12;
		Setup.Time = 3;
		RaceSetupRules::FillCounts(Setup);
        if (Host.Screen.SetupScreen) Host.Screen.SetupScreen->OnKeyDown(Host.Screen.SetupScreen->GetCachedGeometry(),
            FKeyEvent(EKeys::Home,FModifierKeysState(),0,false,0,0));
		break;
	case 7: Picture(TEXT("models")); break;
	case 8: Setup.RoadCounts[0] += 2; Setup.Seed = 12345; break;
	case 9: Picture(TEXT("wrong_total")); break;
	case 10:
        if (Host.Screen.SetupScreen)
        {
            if (!Host.Screen.SetupScreen->RunInvalidStartCheck() || Host.Menu.PendingMenuLaps)
                Wrong(TEXT("invalid setup start must be blocked by button and Enter"));
        }
        else Wrong(TEXT("setup screen absent for invalid start check"));
        Host.Menu.CloseSetupScreen(true);
		break;
	case 11: Picture(TEXT("menu_dark")); break;
	case 12:
		// The two rows of qualifying, on the setup they can be chosen for.
		Setup = FRaceSetup();
		Setup.Class = FRaceSetup::Mixed;
		Setup.Mix = FRaceSetup::FormulaGT3Road;
		Setup.Qualifying = 1;
		Press(EKeys::C);
		if (!Host.Screen.SetupScreen) Wrong(TEXT("setup screen for the qualifying rows"));
		break;
	case 13: Picture(TEXT("qualifying")); break;
	case 14: Host.Menu.CloseSetupScreen(true); break;
	default:
		FFileHelper::SaveStringToFile(RaceSetupWrong.IsEmpty() ? FString(TEXT("race_setup=pass\n")) : TEXT("race_setup=fail\n") + RaceSetupWrong, *Report);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP setup test %s"), RaceSetupWrong.IsEmpty() ? TEXT("pass") : *RaceSetupWrong);
		FPlatformMisc::RequestExitWithStatus(false, RaceSetupWrong.IsEmpty() ? 0 : 4);
	}
}

bool FRaceSpectatorQa::AppendGarageCatalogReport(const FString& Text)
{
    FString Existing;
    FFileHelper::LoadFileToString(Existing,*GarageCatalogReport);
    return FFileHelper::SaveStringToFile(Existing+Text+TEXT("\n"),*GarageCatalogReport);
}

/** Report-backed state survives ordinary garage level travel during this opt-in QA. */
void FRaceSpectatorQa::TickGarageCatalogMenuTest(double MenuAge)
{
    if (MenuAge<1. || Host.Menu.bStartMenuTestInputSent) return;
    Host.Menu.bStartMenuTestInputSent=true;
    FString Prior;
    FFileHelper::LoadFileToString(Prior,*GarageCatalogReport);
    if (!Prior.IsEmpty())
    {
        // The old race setup's last explicit feature choices must not have been overwritten by the garage.
        FRaceSetupFile Saved;
        const bool bPass=Prior.Contains(TEXT("back=pass")) && Prior.Contains(TEXT("drive=pass"))
            && Saved.Read(GarageCatalogReport+TEXT(".json"),false)==FRaceSetupFile::ERead::Whole
            && Saved.Last.DriverPersonality.IsSet() && !Saved.Last.PersonaRequested(true)
            && Saved.Last.Penalties.IsSet() && Saved.Last.PenaltiesRequested(false)
            && AppendGarageCatalogReport(TEXT("menu_return=pass garage_catalog=pass"));
        if (!bPass) { Host.Fail(TEXT("Garage did not return to the menu with race settings saved"),4); return; }
        FPlatformMisc::RequestExitWithStatus(false,0);
        return;
    }
    // Set a different next-race class and toggle choices in Race Setup, then enter the independent catalog.
    if (!Host.Screen.StartMenu->RunOpenSetupCheck(true) || !Host.Screen.SetupScreen ||
        !Host.Screen.SetupScreen->RunFeatureInputCheck())
    { Host.Fail(TEXT("Cannot set race choices before garage test"),4); return; }
    Host.Setup.Chosen.Class=FRaceSetup::Road;
    Host.Setup.Chosen.Laps=12;
    Host.Menu.CloseSetupScreen(true);
    if (!Host.Screen.StartMenu->RunOpenGarageCheck() || !Host.Run.bGarage || Host.Run.bRoadRace ||
        Host.Run.bFormulaRace || !Host.Menu.PendingMenuLaps || !AppendGarageCatalogReport(TEXT("entry=pass independent_from_road=pass")))
    { Host.Fail(TEXT("Garage did not open as an independent class"),4); }
}

void FRaceSpectatorQa::TickGarageCatalogTest()
{
    const double Now=FPlatformTime::Seconds();
    if (GarageCatalogAt==0.) { GarageCatalogAt=Now; return; }
    if (Now-GarageCatalogAt<.85) return;
    GarageCatalogAt=Now;
    FString Prior;
    FFileHelper::LoadFileToString(Prior,*GarageCatalogReport);
    const uint32 Class=Host.Run.bRoadRace ? FRaceSetup::Road : Host.Run.bFormulaRace ? FRaceSetup::Formula : FRaceSetup::GT3;
    const TCHAR* Name=Class==FRaceSetup::Road ? TEXT("road") : Class==FRaceSetup::Formula ? TEXT("formula") : TEXT("gt3");
    const int32 Count=Host.Garage.GarageSlots.Num();
    const int32 Expected=Class==FRaceSetup::Road ? RoadSportRoster::FamilyCount : SimMaxCars;
    const int32 Pick=Class==FRaceSetup::Road ? Expected-1 : Class==FRaceSetup::Formula ? 8 : 3;
    if (Count!=Expected) { Host.Fail(TEXT("Garage catalog incomplete"),4); return; }
    if (Host.Run.bTestDrive)
    {
        if (Class!=FRaceSetup::Road || Host.Garage.GarageIndex!=Pick || Host.Run.DriveSlot!=Host.Garage.GarageSlots[Pick] ||
            !AppendGarageCatalogReport(TEXT("drive=pass")))
        { Host.Fail(TEXT("Garage selection not retained in test drive"),4); return; }
        Host.Controls.HandleEscape();
        if (Host.Garage.GarageReloadOptions.IsEmpty()) Host.Fail(TEXT("Test drive must return to garage"),4);
        return;
    }
    if (Class==FRaceSetup::Road && Prior.Contains(TEXT("drive=pass")))
    {
        if (Host.Garage.GarageIndex!=Pick || !Host.Screen.GarageOverlay->RunBackCheck() ||
            !Host.Menu.bReturnToStartPending || !AppendGarageCatalogReport(TEXT("back=pass")))
        { Host.Fail(TEXT("Back did not return from the garage"),4); }
        return;
    }
    if (GarageCatalogStep==0)
    {
        ++GarageCatalogStep;
        if (!Host.Screen.GarageOverlay->RunSelectCheck(Pick) || Host.Garage.GarageTitle().IsEmpty())
            Host.Fail(TEXT("Vehicle catalog selection failed"),4);
        return;
    }
    if (GarageCatalogStep==1)
    {
        ++GarageCatalogStep;
        FScreenshotRequest::RequestScreenshot(FString::Printf(TEXT("%s.%s.png"),*GarageCatalogReport,Name),true,false);
        return;
    }
    if (!AppendGarageCatalogReport(FString::Printf(TEXT("%s=pass count=%d selected=%d"),Name,Count,Pick)))
    { Host.Fail(TEXT("Cannot save garage test report"),4); return; }
    const bool bNext=Class==FRaceSetup::Road ? Host.Screen.GarageOverlay->RunDriveCheck() : Host.Screen.GarageOverlay->RunClassCheck(Class+1);
    if (!bNext || Host.Garage.GarageReloadOptions.IsEmpty()) Host.Fail(TEXT("Garage navigation did not schedule class/drive reload"),4);
}

/** Verification: presses what a user would press, once the menu has been open for a moment. */
void FRaceSpectatorQa::TickMenuTests()
{
	const double MenuAge = FPlatformTime::Seconds() - Host.Menu.StartMenuShownAt;
    if(!Host.Run.SettingsTest.IsEmpty()) { TickSettingsTest(MenuAge); return; }
	if (!RaceSetupReport.IsEmpty()) { TickRaceSetupTest(MenuAge); return; }
	if (!GarageCatalogReport.IsEmpty()) { TickGarageCatalogMenuTest(MenuAge); return; }
	if (!Host.Menu.bStartMenuCaptureRequested && !StartMenuCapturePath.IsEmpty() && MenuAge >= .25)
	{
		FScreenshotRequest::RequestScreenshot(StartMenuCapturePath, true, false);
		Host.Menu.bStartMenuCaptureRequested = true;
	}
	// Verification: press the menu's own Garage key (V), as a user would.
	if (bCmdGarageMenuTest && !Host.Menu.bStartMenuTestInputSent && MenuAge >= 1.)
	{
		Host.Menu.bStartMenuTestInputSent = true;
		const FKeyEvent Event(EKeys::V, FModifierKeysState(), 0, false, 0, 0);
		Host.Screen.StartMenu->OnKeyDown(Host.Screen.StartMenu->GetCachedGeometry(), Event);
	}
	if (Host.Run.StartMenuTestLaps && !Host.Menu.bStartMenuTestInputSent && MenuAge >= 1.)
	{
		Host.Menu.bStartMenuTestInputSent = true;
		if (Host.Playback.Worker || Host.Playback.Recording || Host.Menu.PendingMenuLaps ||
			!Host.Screen.StartMenu->RunOpenSetupCheck(bStartMenuTestMouse) || Host.Menu.PendingMenuLaps || !Host.Screen.SetupScreen ||
			!Host.Screen.SetupScreen->RunStartInputCheck(Host.Run.StartMenuTestLaps, bStartMenuTestMouse, bStartMenuTestRain, bStartMenuTestDamage,
                bStartMenuTestRoad ? FRaceSetup::Road : bStartMenuTestFormula ? FRaceSetup::Formula : FRaceSetup::GT3)
            || Host.Run.bRoadRace != bStartMenuTestRoad || Host.Run.bFormulaRace != bStartMenuTestFormula || Host.Menu.PendingMenuLaps != Host.Run.StartMenuTestLaps || Host.Run.bRaceRain != bStartMenuTestRain || Host.Run.bRaceContactDamage != bStartMenuTestDamage)
		{
			Host.Fail(TEXT("Race menu input did not select the expected format before the worker started"), 4);
		}
	}
}

void FRaceSpectatorQa::ReportStartMenuTest()
{
	const FString Expected = FString::Printf(TEXT("LAP 1 / %u"), Host.Run.StartMenuTestLaps);
    uint32 CompoundCount = 0;
    if (Host.Playback.Recording && Host.Playback.Recording->NumPublished() > 0)
    {
        const FSimFrame& Frame = Host.Playback.Recording->Get(0);
        const uint32 ExpectedTyre = Host.Run.bRoadRace ? 3u : bStartMenuTestRain ? RaceRain::WetTyreId : RaceRain::SlickTyreId;
        for (const SimCarStatus& C : Frame.Status) CompoundCount += (C.compound_id == ExpectedTyre);
    }
    uint32 RoadMask=0;
    int32 Zr1Count=0;
    FString RoadOrder;
    if(Host.Run.bRoadRace)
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
    const bool bPass = Host.Run.TotalLaps == Host.Run.StartMenuTestLaps && Host.Screen.Hud && !Host.Screen.StartMenu && !Host.Screen.SetupScreen && Host.Playback.Worker && Host.Playback.Recording
        && Host.Run.bFormulaRace == bStartMenuTestFormula && (!Host.Run.bFormulaRace || Host.Field.FormulaGrid.Num() == SimMaxCars)
        && Host.Run.bRoadRace == bStartMenuTestRoad && (!Host.Run.bRoadRace || (Host.Field.RoadGrid.Num() == SimMaxCars && RoadMask==((1u<<RoadSportRoster::FamilyCount)-1)
            && Zr1Count==1 && RoadSportRoster::FamilyBySlot(SimMaxCars-1)==RoadSportRoster::Zr1))
        && Host.Screen.HudModel->Header == Expected && Host.Playback.Recording->NumPublished() > 0
        && Host.Run.bRaceRain == bStartMenuTestRain && Host.Run.bRaceContactDamage == bStartMenuTestDamage && CompoundCount == SimMaxCars;
	FString Message = FString::Printf(TEXT("menu=%s input=%s requested=%u setup_laps=%u hud=%s weather=%s matching_tyres=%u damage=%s"),
		bPass ? TEXT("pass") : TEXT("fail"), bStartMenuTestMouse ? TEXT("click") : TEXT("key"),
		Host.Run.StartMenuTestLaps, Host.Run.TotalLaps, *Host.Screen.HudModel->Header, Host.Run.bRaceRain ? TEXT("wet") : TEXT("dry"), CompoundCount, Host.Run.bRaceContactDamage ? TEXT("on") : TEXT("off"));
    if (Host.Run.bRoadRace) Message += FString::Printf(TEXT(" road=ROAD-SPORT models=%d grid=%d family_order=%s"),RoadSportRoster::FamilyCount,Host.Field.RoadGrid.Num(),*RoadOrder);
    if (Host.Run.bFormulaRace) Message += FString::Printf(TEXT(" formula=AX-26 grid=%d"),Host.Field.FormulaGrid.Num());
    if(bMenuRoundTripFirst)
    {
        if(!bPass || !Host.HudDesk.HudActions->OpenStartMenu)
        {
            Host.Fail(TEXT("First leg of menu round trip did not start correctly"),4);
            return;
        }
        const FString First=StartMenuReportPath+TEXT(".first");
        if(!FFileHelper::SaveStringToFile(Message,*First))
        {
            Host.Fail(TEXT("Could not write first leg of menu round trip"),4);
            return;
        }
        const bool bWasPaused=Host.Playback.bPaused;
        Host.Controls.HandleEscape();
        if(!Host.Screen.StartMenuPrompt || !Host.Playback.bPaused)
        {
            Host.Fail(TEXT("Escape did not show and pause the return prompt"),4);
            return;
        }
        FKeyEvent Cancel(EKeys::Escape,FModifierKeysState(),0,false,0,0);
        Host.Screen.StartMenuPrompt->OnKeyDown(Host.Screen.StartMenuPrompt->GetCachedGeometry(),Cancel);
        if(Host.Screen.StartMenuPrompt || Host.Playback.bPaused!=bWasPaused || Host.Menu.bReturnToStartPending)
        {
            Host.Fail(TEXT("Cancel did not restore playback"),4);
            return;
        }
        Host.HudDesk.HudActions->OpenStartMenu();
        if(!Host.Screen.StartMenuPrompt)
        {
            Host.Fail(TEXT("Bottom menu action did not show the prompt"),4);
            return;
        }
        FKeyEvent Confirm(EKeys::Enter,FModifierKeysState(),0,false,0,0);
        Host.Screen.StartMenuPrompt->OnKeyDown(Host.Screen.StartMenuPrompt->GetCachedGeometry(),Confirm);
        if(!Host.Menu.bReturnToStartPending)
        {
            Host.Fail(TEXT("Confirm did not queue a return to the start menu"),4);
            return;
        }
        Host.Run.StartMenuTestLaps=0;
        return;
    }
	const bool bWritten = StartMenuReportPath.IsEmpty() || FFileHelper::SaveStringToFile(Message, *StartMenuReportPath);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Message);
	Host.RaceAudio.Save();
	Host.Run.StartMenuTestLaps = 0;
	Host.Playback.Phase = ERacePhase::Done;
	Host.Playback.ShutdownWorker();
	FPlatformMisc::RequestExitWithStatus(false, bPass && bWritten ? 0 : 4);
}

/** The checks that need a prepared race. True: one was asked for and the app is ending. */
bool FRaceSpectatorQa::RunSelfTests()
{
	if (FSimAppOptions::Get().bDirectorTest)
	{
		int32 Failed = 0;
		FString Result;
		for (const TPair<FString, bool>& T : RunDirectorSelfTest())
		{
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_test name=%s pass=%d"), *T.Key, T.Value ? 1 : 0);
			Failed += T.Value ? 0 : 1;
			if (!Host.Reports.BroadcastReportPath.IsEmpty()) Result += FString::Printf(TEXT("%s=%d\n"), *T.Key, int32(T.Value));
		}
		if (!Host.Reports.BroadcastReportPath.IsEmpty()) FFileHelper::SaveStringToFile(Result, *Host.Reports.BroadcastReportPath);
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
		if (!(Report = Host.Reports.CmdRaceReportPath).IsEmpty())
		{
			FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Report);
		}
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return true;
	}
	return false;
}

bool FRaceSpectatorQa::TickMenuTestReport()
{
    if (!GarageCatalogReport.IsEmpty() && Host.Run.bGarage && Host.Screen.GarageOverlay && !Host.Screen.LoadingOverlay && Host.Garage.GarageReloadOptions.IsEmpty())
    {
        TickGarageCatalogTest();
    }
	if (!(Host.Run.StartMenuTestLaps && StartMenuHudCaptureAt > 0. && FPlatformTime::Seconds() - StartMenuHudCaptureAt > .5)) return false;
	ReportStartMenuTest();
	return true;
}

void FRaceSpectatorQa::BeginMenuTestReport()
{
	if (Host.Run.bFormulaRace && Host.Run.bUseDirector && Host.Desk.Director && Host.AppCam) Host.Desk.UpdateDirector(0.f);
	Host.HudDesk.UpdateHud();
	if (StartMenuHudCapturePath.IsEmpty()) ReportStartMenuTest();
	else
	{
		FScreenshotRequest::RequestScreenshot(StartMenuHudCapturePath, true, false);
		StartMenuHudCaptureAt = FPlatformTime::Seconds();
	}
}

void FRaceSpectatorQa::RunScript(float DeltaSeconds)
{
	// Operations, one per frame, separated by ';':
	//   wait:S (wall seconds)  waitframes:N (until N frames are computed)  pause  play  speed:X
	//   skip:S  seek:S  live  nextpass  shot:NAME  pose:LABEL  key:NAME[+shift]  quit
	const double Now = FPlatformTime::Seconds();
	if (Now < ScriptWaitUntil || Host.Playback.Phase != ERacePhase::Playing)
	{
		return;
	}
	if (FSimAppOptions::Get().bSurfaceIdView) { RaceQaSurfaceId::Paint(GetWorld()); }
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
		Host.Summary.Quit();
		return;
	}
	FString Op, Arg;
	if (!Script[ScriptPos].Split(TEXT(":"), &Op, &Arg))
	{
		Op = Script[ScriptPos];
	}
	Op.TrimStartAndEndInline();
	Arg.TrimStartAndEndInline();
	if (Op == TEXT("quit")) { Host.Summary.Quit(); return; }
	using FStep = EScriptStep (FRaceSpectatorQa::*)(const FString&, const FString&);
	static constexpr FStep Steps[] = {&FRaceSpectatorQa::RunPlaybackStep, &FRaceSpectatorQa::RunGarageStep,
		&FRaceSpectatorQa::RunInputStep, &FRaceSpectatorQa::RunDisplayStep, &FRaceSpectatorQa::RunStateReportStep,
		&FRaceSpectatorQa::RunHudReportStep, &FRaceSpectatorQa::RunGt3Step, &FRaceSpectatorQa::RunCaptureStep};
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
FRaceSpectatorQa::EScriptStep FRaceSpectatorQa::RunPlaybackStep(const FString& Op, const FString& Arg)
{
	const double Now = FPlatformTime::Seconds();
	if (Op == TEXT("waitframes"))
	{
		if (Host.Playback.Recording->NumPublished() < FCString::Atoi64(*Arg) && !Host.Playback.Worker->IsFinished())
		{
			return EScriptStep::Repeat;
		}
	}
	else if (Op == TEXT("waitplay"))
	{
		if (Host.Playback.PlaySeconds < FCString::Atod(*Arg) && !(Host.Playback.Worker->IsFinished() && Host.Playback.PlaySeconds >= Host.Playback.LiveEdgeSeconds()))
		{
			return EScriptStep::Repeat;
		}
	}
	else if (Op == TEXT("wait")) { ScriptWaitUntil = Now + FCString::Atod(*Arg); }
	else if (Op == TEXT("pause")) { if (!Host.Playback.bPaused) { Host.Playback.TogglePause(); } }
	else if (Op == TEXT("play")) { if (Host.Playback.bPaused) { Host.Playback.TogglePause(); } }
	else if (Op == TEXT("speed")) { Host.Playback.SetSpeed(FCString::Atof(*Arg)); }
	else if (Op == TEXT("skip")) { Host.Controls.SkipSeconds(FCString::Atod(*Arg)); }
	else if (Op==TEXT("pitseek"))
	{
        int64 Begin=0;
        int32 Car=INDEX_NONE;
        FString Ord, Offset=Arg;
        int32 Ordinal=0;
        if(Arg.Split(TEXT(","),&Ord,&Offset)) Ordinal=FMath::Clamp(FCString::Atoi(*Ord)-1,0,23);
        if(Host.Field.PitCrew.FindService(*Host.Playback.Recording,Ordinal,Begin,Car))
        {
            Host.Desk.SelectCar(Car);
            Host.Run.VenueOverview=TEXT("pitwork");
            Host.Controls.SeekSeconds(Begin/double(SimFrameHz)+FCString::Atod(*Offset));
        }
        else
        {
            // Script-only probe waits for an actual complete stop to be
            // published, not an invented animation or a hard-coded time.
            return EScriptStep::Repeat;
        }
	}
	else if (Op == TEXT("seek")) { Host.Controls.SeekSeconds(FCString::Atod(*Arg)); UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op seek play_s=%.3f"), Host.Playback.PlaySeconds); }
	else if (Op == TEXT("seekfinish"))
	{
		// Relative to the leader's chequered flag (needs the frames to be computed already).
		if (Host.Facts.LeaderFinishFrame >= 0) { Host.Controls.SeekSeconds(static_cast<double>(Host.Facts.LeaderFinishFrame) / SimFrameHz + FCString::Atod(*Arg)); }
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op seekfinish play_s=%.3f finish_frame=%lld"), Host.Playback.PlaySeconds, Host.Facts.LeaderFinishFrame);
	}
	else if (Op == TEXT("live")) { Host.Controls.GoLive(); }
	else if (Op == TEXT("waitgrid")) { if (Host.Playback.GridShow < FCString::Atod(*Arg)) { return EScriptStep::Repeat; } }
	else if (Op == TEXT("seekgrid")) { if (Host.Playback.GridShow < 0.0) { Host.Playback.SetGridClock(FMath::Clamp(FCString::Atod(*Arg), -Host.Grid.GridShowLength(), -0.001)); } }
	else if (Op == TEXT("select")) { Host.Desk.SelectCar(FCString::Atoi(*Arg) - 1); }
	else if (Op == TEXT("nextpass")) { Host.Controls.NextPass(); }
	else if (Op == TEXT("venueview")) { Host.Run.VenueOverview = Arg; }
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Fixed views in the garage. */
FRaceSpectatorQa::EScriptStep FRaceSpectatorQa::RunGarageStep(const FString& Op, const FString& Arg)
{
	if (Op == TEXT("garagephoto") && Host.Run.GaragePhotoCamera.bEnabled)
	{
        FGaragePhotoCamera Next;
        if (!Next.Parse(Arg) || Next.Width != Host.Run.GaragePhotoCamera.Width || Next.Height != Host.Run.GaragePhotoCamera.Height)
        {
            Host.Fail(TEXT("Garage photo script requires a valid camera with the same viewport size"), 3);
            return EScriptStep::Repeat;
        }
        UCineCameraComponent* Cine = Host.AppCam ? Host.AppCam->GetCineCameraComponent() : nullptr;
        if (!Cine)
        {
            Host.Fail(TEXT("Garage photo script camera is unavailable"), 3);
            return EScriptStep::Repeat;
        }
        Host.Garage.GarageSetStudio(false);
        Host.Run.GaragePhotoCamera = Next;
        Host.View.ConfigureGaragePhotoLens(*Cine, Host.Run.GaragePhotoCamera);
        Host.Garage.GarageSetStudio(true);
	}
	else if (Op == TEXT("garagepose") && Host.Run.bGarage)
	{
		// QA-only: "yaw,pitch,distance,focal[,focus]" so one launch can capture
		// calibrated reference views of a car (exterior view, auto-rotate off).
		TArray<FString> V;
		Arg.ParseIntoArray(V, TEXT(","));
		if (V.Num() >= 4)
		{
			Host.Garage.GarageYaw = FCString::Atod(*V[0]);
			Host.Garage.GaragePitch = FMath::Clamp(FCString::Atod(*V[1]), -45., 89.);
			Host.Garage.GarageDist = FMath::Max(330., FCString::Atod(*V[2]));
			Host.Garage.GarageQaFocal = FMath::Clamp(FCString::Atod(*V[3]), 10., 1200.);
			Host.Garage.bGarageQaFocal = true;
			if (V.Num() >= 5) { Host.Garage.GarageQaFocus = FCString::Atod(*V[4]); Host.Garage.bGarageQaFocus = true; }
			Host.Garage.bGarageAuto = false;
			Host.Garage.GarageView = 0;
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op garagepose %s"), *Arg);
		}
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** What a viewer would press, through the real key bindings. */
FRaceSpectatorQa::EScriptStep FRaceSpectatorQa::RunInputStep(const FString& Op, const FString& Arg)
{
	const double Now = FPlatformTime::Seconds();
	if (Op == TEXT("key"))
	{
		// Through the player controller's input stack, so the key bindings themselves are exercised.
		const bool bShift = Arg.EndsWith(TEXT("+shift"));
		const FKey Key(*Arg.Replace(TEXT("+shift"), TEXT("")));
		Host.HudDesk.NoteHudActivity(); // a scripted key stands for a real key press (the input watcher only sees Slate input)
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
	else if (Op==TEXT("settingspanel")) { Host.Menu.ToggleSettings(); }
	else if (Op==TEXT("hudsettings"))
	{
        if (Host.Screen.Hud && Host.HudDesk.PlaybackBarVisible() && !Host.Cabin.bCockpitMouseCaptured && Host.HudDesk.HudActions->ToggleSettings)
            Host.HudDesk.HudActions->ToggleSettings();
	}
	else if (Op==TEXT("hudpoke")) { Host.HudDesk.NoteHudActivity(); }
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
        Host.Cabin.SetCabinMotion(FCString::Atof(*Arg));
        Host.RaceAudio.SaveSettings();
	}
	else if (Op == TEXT("f12"))
	{
		Host.Controls.KeyScreenshot();
		ScriptWaitUntil = Now + 0.5;
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Resolution and window mode. */
FRaceSpectatorQa::EScriptStep FRaceSpectatorQa::RunDisplayStep(const FString& Op, const FString& Arg)
{
	if (Op==TEXT("resolution"))
	{
        for(const auto& P : RaceDisplayPresets::Table)
            if(Arg==P.Command) { Host.Display.SetDisplayResolution(P.Output,P.bUpscaled); break; }
	}
	else if (Op==TEXT("displaymode"))
	{
        if(Arg==TEXT("window")) Host.Display.SetDisplayWindowMode(EWindowMode::Windowed);
        else if(Arg==TEXT("borderless")) Host.Display.SetDisplayWindowMode(EWindowMode::WindowedFullscreen);
        else if(Arg==TEXT("full")) Host.Display.SetDisplayWindowMode(EWindowMode::Fullscreen);
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Writes the state of one part for the checks. */
FRaceSpectatorQa::EScriptStep FRaceSpectatorQa::RunStateReportStep(const FString& Op, const FString& Arg)
{
	const double Now = FPlatformTime::Seconds();
	if (Op==TEXT("pitcrewstate"))
	{
        FString CrewReport;
        if(FSimAppOptions::Get().PitCrewReport.Read(CrewReport))
            Host.Field.PitCrew.WriteReport(CrewReport+TEXT(".")+Arg);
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
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("%s\tplay_s=%.2f\t%s\n"),*Arg,Host.Playback.PlaySeconds,*Host.HudDesk.BarAutoHideReport()),
                *Out,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
	}
	else if (Op==TEXT("perfreset"))
	{
        Host.Reports.FrameMs.Reset(); Host.Reports.GameMs.Reset(); Host.Reports.RenderMs.Reset(); Host.Reports.GpuMs.Reset(); Host.Reports.PlaybackTiming.Reset();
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
                Host.Display.DisplayPreset.X,Host.Display.DisplayPreset.Y,Host.Display.DisplayRenderSize.X,Host.Display.DisplayRenderSize.Y,Host.Display.bDisplayUpscaled?1:0,
                Host.Display.DisplayProbe?Host.Display.DisplayProbe->ViewSize.X:0,Host.Display.DisplayProbe?Host.Display.DisplayProbe->ViewSize.Y:0,
                Host.Display.DisplayProbe?Host.Display.DisplayProbe->PrimaryFraction:0.f,Host.Display.DisplayProbe?Host.Display.DisplayProbe->SecondaryFraction:0.f,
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
                *Arg,Host.Cabin.bCockpit,Host.Cabin.bCockpitMouseCaptured,PC && PC->bShowMouseCursor,Host.Cabin.CabinYaw,Host.Cabin.CabinPitch)+
                FString::Printf(TEXT(" frame=%lld travel=%s angle=%s strength=%.2f "),Host.Playback.ShownFrame(),
                    *Host.Cabin.CabinMotionNow.ToString(),*Host.Cabin.CabinMotionAngle.ToString(),Host.Cabin.CabinMotionStrength)+Host.Field.GT3RearView.Report()+TEXT("\n"),
                *Out,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
        }
	}
	else if (Op == TEXT("pose"))
	{
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pose label=%s play_s=%.6f frame=%lld hash=0x%016llx"), *Arg, Host.Playback.PlaySeconds, Host.Playback.ShownFrame(), Host.Field.PoseHash());
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Writes what the race screen shows. */
FRaceSpectatorQa::EScriptStep FRaceSpectatorQa::RunHudReportStep(const FString& Op, const FString& Arg)
{
	if (Op == TEXT("broadcaststate"))
	{
        FString Out;
        if (FSimAppOptions::Get().BroadcastHudReport.Read(Out))
        {
            Host.HudDesk.UpdateHud();
            const FHudModel& M = *Host.Screen.HudModel;
            FString Line = FString::Printf(
                TEXT("%s	frame=%lld	hud=%d	board=%d	controls=%d	paused=%d	reds=%d	phase=%s	story=%s	pair=%s	metric=%s\n"),
                *Arg, Host.Playback.ShownFrame(), M.bShowRaceHud, M.bShowBoard, M.bShowControls, M.bPaused, M.RedLights,
                *M.RacePhase, *M.StoryLabel, *M.StoryDrivers, *M.StoryMetric);
            const APlayerController* PC = GetWorld()->GetFirstPlayerController();
            Line.RemoveFromEnd(TEXT("\n"));
            Line+=FString::Printf(TEXT("\tsub_en=%s\tsub_ja=%s"),*M.Subtitle.English,*M.Subtitle.Japanese);
            if(Host.Screen.Hud) Line+=TEXT("\t")+Host.Screen.Hud->RightRailReport();
            Line += FString::Printf(TEXT("\tcapture=%d\tcursor=%d\tsettings=%d\n"),
                Host.Cabin.bCockpitMouseCaptured, PC && PC->bShowMouseCursor, Host.Screen.SettingsPanel.IsValid());
            FFileHelper::SaveStringToFile(Line, *Out, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(), FILEWRITE_Append);
        }
	}
	else if (Op == TEXT("boardstate"))
	{
		FString Out;
		if (FSimAppOptions::Get().BoardReport.Read(Out))
		{
			Host.HudDesk.UpdateHud();
			const int64 I = Host.Playback.ShownFrame();
			FString Line = FString::Printf(TEXT("%s shown=%d rows=%d frame=%lld expanded=%d"), *Arg, Host.Screen.HudModel->bShowBoard, Host.Screen.HudModel->NumRows, I, Host.Screen.HudModel->bTowerExpanded);
			for (int32 R = 0; R < Host.Screen.HudModel->NumRows; ++R)
			{
				const FTowerRow& Row = Host.Screen.HudModel->Rows[R];
				Line += FString::Printf(TEXT(" row%d=%d,%d,%d,%s,%d"), R + 1, Row.Car + 1, Host.Screen.HudModel->RowVisible(R), Row.PosDelta, *Row.State, Row.bClose);
			}
			for (int32 R = 0; R < Host.Screen.HudModel->NumRows && I >= 0; ++R)
			{
				const FTowerRow& Row = Host.Screen.HudModel->Rows[R];
				const auto* S = FindStatus(Host.Playback.Recording->Get(I), static_cast<uint32>(Row.Car));
				Line += FString::Printf(TEXT(" %d:%s:%.5f"), Row.Car + 1, *Row.SpeedKmh, S ? S->speed_mps : -1.0);
			}
			Line += TEXT("\n");
			FFileHelper::SaveStringToFile(Line, *Out, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(), FILEWRITE_Append);
		}
	}
	else if (Op == TEXT("carpanel"))
	{
		// The panel's words beside the recorded values they were made from, for one comparison.
		FString Out;
		const int64 I = Host.Playback.ShownFrame();
		if (FSimAppOptions::Get().BoardReport.Read(Out) && I >= 0)
		{
			Host.HudDesk.UpdateHud();
			const FHudModel& M = *Host.Screen.HudModel;
			const FCarPanelData& P = M.Car;
			const FSimFrame& F = Host.Playback.Recording->Get(I);
			const FSimFrame& Step = Host.Playback.Recording->Get(I - I % (SimFrameHz / 10));
			const int32 Index = FindCarIndex(F, static_cast<uint32>(M.MapFocusCar));
			if (Index >= 0)
			{
				FString Line = FString::Printf(TEXT("%s frame=%lld car=%d shown=[%s|%s|%s|gap %s|int %s|kmh %s|gear %s|rpm %s|last %s|best %s|cur %s|%s|%s]"),
					*Arg, I, M.MapFocusCar + 1, *P.Position.Text.ToString(), *P.Model.Text.ToString(), *P.Driver.Text.ToString(),
					*P.Gap.Text.ToString(), *P.Interval.Text.ToString(), *P.Speed.Text.ToString(), *P.Gear.Text.ToString(), *P.Rpm.Text.ToString(),
					*P.Last.Text.ToString(), *P.Best.Text.ToString(), *P.Current.Text.ToString(),
					*P.Compound.Text.ToString().Replace(TEXT("\n"), TEXT(" ")), *P.Fuel.Text.ToString());
				Line += FString::Printf(TEXT(" record=[kmh %.3f|gear %d|rpm %.3f|stops %u|stint_laps %u|fuel %.3f] tyres="),
					3.6 * Step.Status[Index].speed_mps, F.Gear[Index], Step.EngineRpm[Index], Step.Status[Index].stops,
					Step.Status[Index].stint_laps, Step.Status[Index].fuel_kg);
				for (int32 W = 0; W < 4; ++W)
				{
					Line += FString::Printf(TEXT(" %s/%d/%d/%d"), *P.Tyres[W].Both.Text.ToString(), Step.TyreTempC[Index][W],
						Step.TyreRemainPct[Index][W], static_cast<int32>(P.Tyres[W].Band));
				}
				const SimTyreWindow& Window = Host.Playback.Recording->TyreWindow[Index];
				Line += FString::Printf(TEXT(" window=%.1f-%.1f/+%.1f\n"), Window.t_opt_c, Window.d_t_cold_c, Window.d_t_hot_c);
				FFileHelper::SaveStringToFile(Line, *Out, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(), FILEWRITE_Append);
			}
		}
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Goes to the first recorded exhaust burst or hard braking. */
FRaceSpectatorQa::EScriptStep FRaceSpectatorQa::RunGt3Step(const FString& Op, const FString& Arg)
{
#if !UE_BUILD_SHIPPING
    if(Op==TEXT("gt3motionmode"))
    {
        Host.Field.GT3Cockpit.SetHumanMotionBaseline(Arg==TEXT("baseline"));
        return EScriptStep::Done;
    }
    if(Op==TEXT("gt3motionseek")||Op==TEXT("roadmotionseek"))
    {
        TArray<FString> Fields;Arg.ParseIntoArray(Fields,TEXT(","),false);
        if(Fields.Num()!=3)return EScriptStep::Done;
        const auto& R=*Host.Playback.Recording;
        const int32 Car=FMath::Clamp(FCString::Atoi(*Fields[0])-1,0,SimMaxCars-1);
        const FString& Kind=Fields[1];const int32 Offset=FMath::Clamp(FCString::Atoi(*Fields[2]),-30,30);
        int64 Target=INDEX_NONE;double Peak=0.;
        const bool bNearPaddle=Kind==TEXT("paddleupnear")||Kind==TEXT("paddledownnear");
        int32 BestNearPrefix=0,BestNearTotal=0;
        for(int64 I=1;I<R.NumPublished();++I)
        {
            const auto& F=R.Get(I);if(Car>=int32(F.CarCount) || F.SimTick<F.GreenTick || F.Status[Car].speed_mps<8.)continue;
            if(bNearPaddle)
            {
                const int32 GearBefore=R.Get(I-1).Gear[Car],GearAfter=F.Gear[Car];
                if(GearBefore<1||GearBefore>9||GearAfter<1||GearAfter>9||GearBefore==GearAfter)continue;
                if((GearAfter>GearBefore)!=(Kind==TEXT("paddleupnear")))continue;
                // QA selection only: longest actual confirmed gear-event prefix
                // with the near-neutral wheel in the proved domain. Check both
                // neighbouring recorded endpoints to include interpolation.
                int32 NearPrefix=0,NearTotal=0;double EventMaxAngle=0.;bool bPrefix=true;
                for(int32 J=0;J<10&&I+J+1<R.NumPublished();++J)
                {
                    const auto& P0=R.Get(I+J);const auto& P1=R.Get(I+J+1);
                    const double D0=FMath::Abs(double(P0.Steering[Car])*.5*415.),D1=FMath::Abs(double(P1.Steering[Car])*.5*415.);
                    const bool bValid=P0.bSteeringValid&&P1.bSteeringValid&&FMath::IsFinite(D0)&&FMath::IsFinite(D1)&&D0<=.2&&D1<=.2;
                    EventMaxAngle=FMath::Max(EventMaxAngle,FMath::Max(D0,D1));
                    if(bValid){++NearTotal;if(bPrefix)++NearPrefix;}else bPrefix=false;
                }
                if(NearPrefix>BestNearPrefix||(NearPrefix==BestNearPrefix&&NearPrefix>0&&NearTotal>BestNearTotal))
                {BestNearPrefix=NearPrefix;BestNearTotal=NearTotal;Target=I;Peak=EventMaxAngle;}
                continue;
            }
            if(Kind==TEXT("up") || Kind==TEXT("down"))
            {
                const int32 From=R.Get(I-1).Gear[Car],To=F.Gear[Car];
                if(From>=1 && To>=1 && (((To>From) && Kind==TEXT("up")) || ((To<From) && Kind==TEXT("down")))){Target=I;break;}
            }
            double Value=0.;
            if(Kind==TEXT("brake"))Value=F.Pedals[Car].brake;
            else if(Kind==TEXT("turn") && F.bSteeringValid)Value=FMath::Abs(F.Steering[Car]);
            else if(Kind==TEXT("turnpos") && F.bSteeringValid)Value=F.Steering[Car];
            else if(Kind==TEXT("turnneg") && F.bSteeringValid)Value=-F.Steering[Car];
            else if(Kind==TEXT("gas"))Value=F.Pedals[Car].throttle;
            else if(Kind==TEXT("kerb") && F.bWheelAudio)
                for(int32 W=0;W<4;++W){const uint16 Code=F.WheelAudio[Car][W];if((Code&7u)==2u)Value+=double((Code>>3)&63u);}
            if(Value>Peak){Peak=Value;Target=I;}
        }
        if(bNearPaddle)UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP paddle near-domain car=%d kind=%s event=%lld prefix=%d/10 total=%d/10 max_abs_deg=%.6f"),Car+1,*Kind,Target,BestNearPrefix,BestNearTotal,Peak);
        if(Target==INDEX_NONE)
        {
            UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP driver motion event absent car=%d kind=%s"),Car+1,*Kind);
            return EScriptStep::Done;
        }
        const int64 Frame=FMath::Clamp<int64>(Target+Offset,0,R.NumPublished()-1);
        Host.Desk.SelectCar(Car);Host.Controls.SeekSeconds(double(Frame)/SimFrameHz);
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP driver motion event car=%d kind=%s event=%lld frame=%lld peak=%.5f"),Car+1,*Kind,Target,Frame,Peak);
        return EScriptStep::Done;
    }
    if(Op==TEXT("roaddriveraudit"))
    {
        // Explicit isolated diagnostic. Immutable worker-complete recording
        // only, no simulation advance, no render or per-frame disk files.
        if(Arg!=TEXT("all")||!GUsingNullRHI||!Host.Run.bRoadRace||RaceLineup::IsMixed()||!Host.Run.bDriverFigureV2||
            !Host.Playback.bPaused||!Host.Playback.Recording||!Host.Playback.Worker||!Host.Playback.Worker->IsFinished()||Host.Playback.Worker->HasFailed()||
            !Host.Field.Wheels||Host.Field.OnlyCar!=INDEX_NONE||!Host.Run.VenueOverview.IsEmpty())
        {Host.Fail(TEXT("RoadDriverAudit refused: require paused completed pure Road v2 NullRHI recording"),3);return EScriptStep::Done;}
        const auto& R=*Host.Playback.Recording;
        const int64 N=R.NumPublished();
        if(N<1||N>2400){Host.Fail(TEXT("RoadDriverAudit refused: recording outside 1..2400 frames"),3);return EScriptStep::Done;}
        const int32 Count=int32(R.Get(0).CarCount);
        if(Count<1||Count>SimMaxCars||Host.Field.RoadGrid.Num()!=Count||Host.Field.CarTransforms.Num()<Count)
        {Host.Fail(TEXT("RoadDriverAudit refused: inconsistent car count"),3);return EScriptStep::Done;}
        for(int64 I=0;I<N;++I)if(R.Get(I).CarCount!=Count)
        {Host.Fail(TEXT("RoadDriverAudit refused: inconsistent recording car count"),3);return EScriptStep::Done;}
        const double Before=Host.Playback.PlaySeconds*SimFrameHz;
        const int64 OldA=FMath::Clamp<int64>(FMath::FloorToInt64(Before),0,N-1),OldB=FMath::Min<int64>(OldA+1,N-1);
        const double OldAlpha=FMath::Clamp(Before-double(OldA),0.,1.);
        const auto Apply=[&](int64 Frame,int64 Next,double Alpha,bool Sample)
        {
            const auto& A=R.Get(Frame);const auto& B=R.Get(Next);
            Host.Field.PitCrew.Apply(R,Frame,Next,Alpha);
            for(int32 C=0;C<Count;++C)
            {
                Host.Field.PlaceCar(C,A,B,Alpha);
                Host.Field.RoadGrid.Apply(C,Host.Field.CarTransforms[C],R,Frame,Next,Alpha,Host.Field.PitCrew);
                if(Sample)Host.Field.RoadGrid.WriteDriverReport(TEXT("driver-audit-sample"),C,Frame,(A.bSteeringValid&&B.bSteeringValid)?double(A.Steering[C]):TNumericLimits<double>::Max());
            }
        };
        const double Start=FPlatformTime::Seconds();
        for(int32 C=0;C<Count;++C)Host.Field.RoadGrid.WriteDriverReport(TEXT("driver-audit-reset"),C,0,0.);
        int64 Done=0;
        for(;Done<N;++Done)
        {
            if(FPlatformTime::Seconds()-Start>480.)break;
            Apply(Done,FMath::Min<int64>(Done+1,N-1),0.,true);
        }
        for(int32 C=0;C<Count;++C)Host.Field.RoadGrid.WriteDriverReport(TEXT("driver-audit-final"),C,N,0.);
        Apply(OldA,OldB,OldAlpha,false); // restore shown pose; script quits next
        const bool Complete=Done==N&&R.NumPublished()==N;
        UE_LOG(LogTemp,Display,TEXT("RoadDriverAuditEnd frames=%lld expected=%lld cars=%d samples=%lld elapsed_s=%.3f coverage_complete=%d geometry_scan=0"),
            Done,N,Count,Done*Count,FPlatformTime::Seconds()-Start,Complete?1:0);
        if(!Complete)Host.Fail(TEXT("RoadDriverAudit incomplete: frame or wall limit"),3);
        return EScriptStep::Done;
    }
    if(Op==TEXT("roadmotionreport"))
    {
        TArray<FString> Fields;Arg.ParseIntoArray(Fields,TEXT(","),false);
        FString Base;FSimAppOptions::Get().GT3CockpitReport.Read(Base);
        if(Fields.Num()==2&&!Base.IsEmpty()&&Fields[0].IsNumeric())
        {
            bool Safe=!Fields[1].IsEmpty()&&Fields[1].Len()<=30;for(TCHAR C:Fields[1])Safe &= FChar::IsAlnum(C)||C==TEXT('-')||C==TEXT('_');
            if(Safe)Host.Field.RoadGrid.WriteDriverReport(Base+TEXT(".")+Fields[1],FCString::Atoi(*Fields[0])-1,Host.Playback.ShownFrame(),0.);
        }
        return EScriptStep::Done;
    }
    if(Op==TEXT("gt3motionreport"))
    {
        FString Path; FSimAppOptions::Get().GT3CockpitReport.Read(Path);
        bool bSafe=!Arg.IsEmpty() && Arg.Len()<=30;for(TCHAR C:Arg)bSafe &= FChar::IsAlnum(C) || C==TEXT('-') || C==TEXT('_');
        if(!Path.IsEmpty() && bSafe)
        {
            const FString Output=Path+TEXT(".")+Arg;
            FString Groups;FFileHelper::LoadFileToString(Groups,*(Path+TEXT(".cabin-groups.csv")));
            FFileHelper::SaveStringToFile(Groups,*(Output+TEXT(".cabin-groups.csv")));
            Host.Field.GT3Cockpit.WriteReport(Output);
        }
        return EScriptStep::Done;
    }
#endif
	if (Op == TEXT("gt3fire"))
	{
        // Inspection only. Seek relative to the first actual recorded burst, never synthesize a flame.
        int32 Car=INDEX_NONE;
        int64 Start=INDEX_NONE;
        int32 Events=0;
        for(int64 I=0; I<Host.Playback.Recording->NumPublished(); ++I)
        {
            const FSimFrame& F=Host.Playback.Recording->Get(I);
            for(int32 C=0; C<int32(F.CarCount); ++C)
            {
                if(F.AfterfireAge[C]!=1) { continue; }
                ++Events;
                if(Start==INDEX_NONE) { Start=I; Car=C; }
            }
        }
        if(Start!=INDEX_NONE)
        {
            Host.Run.VenueOverview=FString::Printf(TEXT("gt3rear%d"),Car+1);
            const int64 SeekFrame=FMath::Clamp<int64>(Start+FMath::Clamp(FCString::Atoi(*Arg),-60,60),0,Host.Playback.Recording->NumPublished()-1);
            Host.Controls.SeekSeconds(double(SeekFrame)/SimFrameHz);
            FString ReportPath;
            if(!(ReportPath = Host.Reports.CmdGT3ReportPath).IsEmpty())
            {
                const FSimFrame& On=Host.Playback.Recording->Get(Start);
                const FSimFrame& Sample=Host.Playback.Recording->Get(SeekFrame);
                TArray<FString> Traces;
                for(int64 I=FMath::Max<int64>(0,Start-24); I<=Start; ++I)
                    Traces.Add(FString::Printf(TEXT("%.2f"),Host.Playback.Recording->Get(I).Pedals[Car].throttle));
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
        for(int64 I=243; I+3<Host.Playback.Recording->NumPublished(); ++I)
        {
            const FSimFrame& F=Host.Playback.Recording->Get(I);
            if(F.Status[Car].speed_mps<=10.0 || F.Pedals[Car].brake<=Peak) { continue; }
            bool bHeld=true;
            for(int32 Offset=-3; Offset<=3; ++Offset)
                bHeld &= Host.Field.GT3Effects.IsBrake(*Host.Playback.Recording,I+Offset,Car);
            if(bHeld) { Target=I; Peak=F.Pedals[Car].brake; }
        }
        if(Target!=INDEX_NONE) { Host.Controls.SeekSeconds(double(Target)/SimFrameHz); }
        FString SamplePath;
        if(!(SamplePath = Host.Reports.CmdGT3ReportPath).IsEmpty())
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("frame=%lld\ncar=%d\npedal=%.6f\n"),Target,Car+1,
                Target==INDEX_NONE ? -1.0 : Host.Playback.Recording->Get(Target).Pedals[Car].brake),
                *(SamplePath+TEXT(".sample")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

/** Saves the picture; in the photo garage also where fixed points of the car landed. */
FRaceSpectatorQa::EScriptStep FRaceSpectatorQa::RunCaptureStep(const FString& Op, const FString& Arg)
{
	const double Now = FPlatformTime::Seconds();
	if (Op == TEXT("shot"))
	{
		const FString Path = FPaths::ConvertRelativePathToFull(
			FPaths::Combine(SimOutDir(), FString::Printf(TEXT("m3_%s.png"), *Arg)));
		if (Host.Run.GaragePhotoCamera.bEnabled && !WriteGaragePhotoProjection(Path)) return EScriptStep::Repeat;
		FScreenshotRequest::RequestScreenshot(Path, true, false);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op shot=%s play_s=%.3f frame=%lld"), *Path, Host.Playback.PlaySeconds, Host.Playback.ShownFrame());
		ScriptWaitUntil = Now + 0.5; // the request is served at the end of a later frame
	}
	else if (Op == TEXT("burst"))
	{
		// burst:NAME,N - every one of the next N frames. With -benchmark -fps=30 they are 1/30 s apart.
		FString Name, Count;
		if (!Arg.Split(TEXT(","), &Name, &Count)) { return EScriptStep::Done; }
		if (BurstLeft == 0) { BurstLeft = BurstOf = FMath::Clamp(FCString::Atoi(*Count), 1, 600); }
		const FString Path = FPaths::ConvertRelativePathToFull(
			FPaths::Combine(SimOutDir(), FString::Printf(TEXT("b_%s_%03d.png"), *Name, BurstOf - BurstLeft)));
		FScreenshotRequest::RequestScreenshot(Path, true, false);
		if (BurstLeft == BurstOf) { UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op burst=%s play_s=%.3f"), *Name, Host.Playback.PlaySeconds); }
		if (--BurstLeft > 0) { return EScriptStep::Repeat; }
	}
	else return EScriptStep::Unknown;
	return EScriptStep::Done;
}

bool FRaceSpectatorQa::WriteGaragePhotoProjection(const FString& Path)
{
    const APlayerController* PC = GetWorld()->GetFirstPlayerController();
    const ULocalPlayer* Player = PC ? PC->GetLocalPlayer() : nullptr;
    const UGameViewportClient* ViewportClient = GetWorld()->GetGameViewport();
    const int32 Slot = Host.Garage.GarageSlots.IsValidIndex(Host.Garage.GarageIndex) ? Host.Garage.GarageSlots[Host.Garage.GarageIndex] : INDEX_NONE;
    FSceneViewProjectionData Projection;
    if (!Player || !ViewportClient || !ViewportClient->Viewport || !Host.Field.CarTransforms.IsValidIndex(Slot)
        || !Player->GetProjectionData(ViewportClient->Viewport, Projection))
    {
        Host.Fail(TEXT("Road Sport garage photo projection is not available"), 3);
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
        const FVector World = Host.Field.CarTransforms[Slot].TransformPositionNoScale(Point);
        FVector2D Pixel;
        if (!FSceneView::ProjectWorldToScreen(World, Rect, Matrix, Pixel, true))
        {
            Host.Fail(TEXT("Road Sport garage photo witness is behind the camera"), 3);
            return false;
        }
        Measured += FString::Printf(TEXT("%.3f,%.3f,%.3f,%.6f,%.6f\n"),
            Point.X, -Point.Y, Point.Z, Pixel.X, Pixel.Y);
    }
    if (!FFileHelper::SaveStringToFile(Measured, *(Path + TEXT(".projection.txt")),
        FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM))
    {
        Host.Fail(TEXT("Could not write Road Sport garage photo projection report"), 3);
        return false;
    }
	return true;
}
