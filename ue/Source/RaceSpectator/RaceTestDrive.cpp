#include "RaceTestDrive.h"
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

void FRaceTestDrive::ShiftUp()
{
    ++DriveInput.shift_up_count;
}

void FRaceTestDrive::ShiftDown()
{
    ++DriveInput.shift_down_count;
}

void FRaceTestDrive::ToggleAutoShift()
{
    bDriveAuto = !bDriveAuto;
}

void FRaceTestDrive::TickDrive(float DeltaSeconds)
{
    auto* PC = GetWorld() ? GetWorld()->GetFirstPlayerController() : nullptr;
    if (!Host.Playback.Worker || !PC || !PC->PlayerInput) return;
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
    Host.Playback.Worker->SetPlayerInput(DriveInput);
    static double LastLog = 0.;
    const double Now = FPlatformTime::Seconds();
    if (bCmdDriveLog && Now - LastLog > 1.0 && Host.Playback.Recording && Host.Playback.Recording->NumPublished() > 0)
    {
        LastLog = Now;
        const FSimFrame& F = Host.Playback.Recording->Get(Host.Playback.Recording->NumPublished()-1);
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP drive tick=%llu v=%.1f gear=%d rpm=%.0f in=%.2f/%.2f/%.2f published=%lld"),
            F.SimTick, F.Status[Host.Run.DriveSlot].speed_mps, F.Gear[Host.Run.DriveSlot], F.EngineRpm[Host.Run.DriveSlot], Throttle, Brake, Steer, Host.Playback.Recording->NumPublished());
    }
}
