#include "RaceDisplayControl.h"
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
#include "RaceText.h"

using namespace RaceDisplayModes;
using namespace RaceFiles;
using namespace RaceText;

namespace
{
    constexpr TCHAR DisplayPresetSection[]=TEXT("RaceSpectator.Display");
}

void FRaceDisplayControl::ReadDisplayPreset()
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

void FRaceDisplayControl::RefreshDisplayRenderScale()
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

void FRaceDisplayControl::ApplyDisplaySettings(EWindowMode::Type Mode)
{
    auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings || IsRunningDedicatedServer() || FSimAppOptions::Get().bNullRhi) return;
    if(DisplayPreset.X<=0 || DisplayPreset.Y<=0) ReadDisplayPreset();
    const FIntPoint Size=SelectOutputMode(DisplayPreset,Mode,GetDisplayExtents(*Settings));
    Settings->SetFullscreenMode(Mode);
    Settings->SetScreenResolution(Size);
    if(FSimAppOptions::Get().bRenderOffscreen && (Host.Run.bScripted || !Host.Run.SettingsTest.IsEmpty()) && GEngine->GameViewport && GEngine->GameViewport->GetGameViewport())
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

void FRaceDisplayControl::SetDisplayResolution(FIntPoint Size, bool bUpscale4K)
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings || Size.X<=0 || Size.Y<=0) return;
    DisplayPreset=Size;
    bDisplayUpscaled=bUpscale4K && RaceDisplayPresets::Find(Size,true)!=INDEX_NONE;
    ApplyDisplaySettings(Settings->GetFullscreenMode());
}

void FRaceDisplayControl::SetDisplayWindowMode(EWindowMode::Type Mode)
{
    ApplyDisplaySettings(Mode);
}

void FRaceDisplayControl::ToggleDisplayFullscreen()
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings) return;
    const EWindowMode::Type Mode=Settings->GetFullscreenMode();
    SetDisplayWindowMode(Mode==EWindowMode::Windowed ? EWindowMode::WindowedFullscreen
        : Mode==EWindowMode::WindowedFullscreen ? EWindowMode::Fullscreen : EWindowMode::Windowed);
}

void FRaceDisplayControl::CycleDisplayResolution()
{
    const auto& P=RaceDisplayPresets::Table[RaceDisplayPresets::Next(DisplayPreset,bDisplayUpscaled)];
    SetDisplayResolution(P.Output,P.bUpscaled);
}

bool FRaceDisplayControl::IsHdrAvailable() const
{
    return IsHDRAllowed() && GRHISupportsHDROutput;
}

bool FRaceDisplayControl::IsHdrEnabled() const
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    return Settings && Settings->IsHDREnabled();
}

int32 FRaceDisplayControl::HdrPeakNits() const
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    return Settings ? Settings->GetMaximumHDRDisplayNits() : 0;
}

int32 FRaceDisplayControl::HdrPaperWhiteIndex() const
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    const float Nits=Settings ? Settings->GetHDRPaperWhiteNits() : RaceHdrOutput::DefaultPaperWhiteNits;
    return RaceHdrOutput::PaperWhiteIndex(Nits);
}

void FRaceDisplayControl::ToggleHdr()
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

void FRaceDisplayControl::SetHdrPaperWhite(int32 Index)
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
