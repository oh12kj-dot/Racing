#include "RaceCabinView.h"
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
#include "RaceFiles.h"
#include "RaceText.h"

using namespace RaceFiles;
using namespace RaceText;

/** Gives the mouse back when the window lost the capture. */
void FRaceCabinView::CheckCockpitMouse()
{
    if(bCockpitMouseCaptured && !Host.Run.bCmdRenderOffscreen &&
        FPlatformTime::Seconds()-CaptureStartedAt>.25)
    {
        const auto* VP=GetWorld()->GetGameViewport();
        if(!VP || !VP->Viewport || !VP->Viewport->HasMouseCapture() ||
            !FSlateApplication::Get().IsActive())
            SetCockpitMouseCapture(false);
    }
}

void FRaceCabinView::SetCabinMotion(float Value)
{
    if(!FMath::IsFinite(Value)) return;
    CabinMotionStrength=FMath::Clamp(Value,0.f,1.f);
    if(GConfig) GConfig->SetFloat(TEXT("RaceSpectator.Cockpit"),TEXT("MotionStrength"),CabinMotionStrength,GGameUserSettingsIni);
}

void FRaceCabinView::ResetCockpitLook()
{
    CabinYaw=CabinPitch=0.;
}

void FRaceCabinView::LookCockpit(FVector2D Delta)
{
    if(!bCockpitMouseCaptured || Delta.IsNearlyZero() || !FMath::IsFinite(Delta.X) || !FMath::IsFinite(Delta.Y)) return;
    // Mouse delta is in pixels, not degrees per second. Independent of replay speed.
    CabinYaw=FMath::UnwindDegrees(CabinYaw+Delta.X*.22);
    CabinPitch=FMath::Clamp(CabinPitch-Delta.Y*.20,-72.,68.);
}

/** True once each time the picture enters, leaves or changes the cabin. */
bool FRaceCabinView::TakeCabinCut(int32 Car)
{
    if(!bCabinCameraCutPending && LastCabinCameraCar==Car) return false;
    bCabinCameraCutPending=false;
    LastCabinCameraCar=Car;
    return true;
}

void FRaceCabinView::NoteCabinJump()
{
    bCabinCameraCutPending|=bCockpit;
}

void FRaceCabinView::RestInCabin()
{
    CabinMotionNow=FVector::ZeroVector;
    CabinMotionAngle=FRotator::ZeroRotator;
}

/** The head moves with the car (GT3 only). */
void FRaceCabinView::FollowCabinMotion(int32 Car)
{
    if(Host.Run.bFormulaRace || Host.Run.bRoadRace || !Host.Playback.Recording || CabinMotionStrength<=.001f) return;
    CabinMotionNow=Host.Field.GT3Cockpit.PassengerMotion(*Host.Playback.Recording,Host.Playback.PlaySeconds,Car,CabinMotionAngle)*CabinMotionStrength;
    CabinMotionAngle=CabinMotionAngle*CabinMotionStrength;
}

void FRaceCabinView::SetCockpitLook(bool bEnabled)
{
    bCabinCameraCutPending|=(bCockpit!=bEnabled);
    bCockpit=bEnabled;
    Host.Screen.HudModel->bCockpitLook=bEnabled;
    ResetCockpitLook();
    SetCockpitMouseCapture(bEnabled && !Host.Screen.SettingsPanel && (!Host.Screen.bShowRaceHud || (!Host.Screen.HudModel->bShowHelp && !Host.Screen.bCabinHudReleased)));
}

void FRaceCabinView::SetCockpitMouseCapture(bool bCapture)
{
    if(bCockpitMouseCaptured==bCapture) return;
    bCockpitMouseCaptured=bCapture;
    Host.Screen.HudModel->bCockpitMouseCaptured=bCapture;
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
