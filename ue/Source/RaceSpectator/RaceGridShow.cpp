#include "RaceGridShow.h"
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

namespace
{
    // The table below plus this makes the show's length (GridShowLength).
    constexpr double OpeningSeconds = 2.0;
    struct FGridPose { double S, T, H; };
    // Eye and target move evenly from the first pose to the second. PoleCar: metres ahead of, right of and above
    // the car on pole instead of track coordinates.
    struct FGridShot { double Seconds; FGridPose Eye0, Eye1, At0, At1; float Focal; bool bPoleCar; };
    const FGridShot GridShots[] = {
        // The whole venue: the grid, the stands and the pits.
        {6.0, {3800.0,-6.0,27.0}, {3812.0,-6.0,24.0}, {4010.0,-4.0,3.0}, {4016.0,-4.0,3.0}, 24.f, false},
        // The main stands and their flags.
        {5.0, {3994.0,-13.0,4.4}, {3988.0,-13.0,4.4}, {3960.0,-32.0,5.4}, {3951.0,-32.0,5.4}, 40.f, false},
        // Along the grid from the back to the front.
        {5.5, {3936.0,-6.6,2.4}, {3984.0,-6.6,2.1}, {3990.0,0.0,0.9}, {4038.0,0.0,0.9}, 32.f, false},
        // The car on pole.
        {4.0, {9.5,-3.6,1.25}, {8.0,-3.9,1.15}, {0.4,0.0,0.65}, {0.4,0.0,0.65}, 38.f, true},
        // The start lights, still dark.
        {2.5, {4104.0,-1.5,1.7}, {4106.0,-1.5,1.7}, {4139.0,0.0,6.0}, {4139.0,0.0,6.0}, 40.f, false},
    };
    FVector Along(const FTrackGeometry& Track, const FTransform& Pole, const FGridShot& Shot, const FGridPose& A, const FGridPose& B, double Share)
    {
        const double S = FMath::Lerp(A.S, B.S, Share), T = FMath::Lerp(A.T, B.T, Share), H = FMath::Lerp(A.H, B.H, Share);
        return Shot.bPoleCar ? Pole.TransformPosition(FVector(100.0 * S, 100.0 * T, 100.0 * H)) : Track.ToUe(S, T, H);
    }
}

bool FRaceGridShow::WantsGridShow() const
{
    if (Host.Run.bGarage || Host.Run.bTestDrive || !Host.Run.bUseDirector || !Host.Desk.Director || !Host.AppCam || FSimAppOptions::Get().bNoGridShow
        || FMath::Abs(Host.Venue.Track.Length - 4139.087) > 1.0 || FMath::Abs(Host.Venue.Track.StartFinishS) > 0.1) { return false; }
    if (FSimAppOptions::Get().bEnableGridShow) { return true; }
    // As the opening card: a race chosen on the start menu gets it, measurements and tests do not.
    return Host.Screen.BroadcastIntro.IsValid() && !Host.Run.StartMenuTestLaps && !FApp::IsUnattended()
        && !FSimAppOptions::Get().bRenderOffscreen && !FSimAppOptions::Get().bNullRhi;
}

void FRaceGridShow::BeginGridShow()
{
    Host.Playback.SetGridClock(-GridShowLength());
    GridShot = INDEX_NONE;
    bGridOpening = false;
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP grid show seconds=%.0f shots=%d"), GridShowLength(), int32(UE_ARRAY_COUNT(GridShots)));
}

// Moves the show's clock; returns the race seconds left over once it has passed 0.
double FRaceGridShow::AdvanceGridShow(double DeltaSeconds)
{
    if (const APlayerController* PC = GetWorld()->GetFirstPlayerController(); PC && !Host.Screen.SettingsPanel && !Host.Screen.StartMenuPrompt)
    {
        // Any key starts the race, except the ones that mean something while waiting.
        static const FKey Keep[] = { EKeys::SpaceBar, EKeys::Escape, EKeys::Tab, EKeys::M, EKeys::J, EKeys::K, EKeys::H, EKeys::B,
            EKeys::T, EKeys::P, EKeys::Up, EKeys::Down, EKeys::F8, EKeys::F9, EKeys::F10, EKeys::F12,
            EKeys::LeftMouseButton, EKeys::RightMouseButton, EKeys::MiddleMouseButton, EKeys::MouseScrollUp, EKeys::MouseScrollDown,
            EKeys::LeftAlt, EKeys::RightAlt, EKeys::LeftControl, EKeys::RightControl, EKeys::LeftShift, EKeys::RightShift,
            EKeys::LeftCommand, EKeys::RightCommand };
        bool bKept = false;
        for (const FKey& Key : Keep) { bKept |= PC->WasInputKeyJustPressed(Key); }
        if (!bKept && PC->WasInputKeyJustPressed(EKeys::AnyKey)) { EndGridShow(); return 0.0; }
    }
    Host.Playback.SetGridClock(Host.Playback.GridShow + DeltaSeconds);
    if (Host.Playback.GridShow < 0.0) { return 0.0; }
    const double Left = Host.Playback.GridShow;
    EndGridShow();
    return Left;
}

void FRaceGridShow::EndGridShow()
{
    if (Host.Playback.GridShow >= 0.0 && bGridOpening) { Host.Playback.SetGridClock(0.0); return; }
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP grid show skipped at=%.3f"), Host.Playback.GridShow);
    Host.Playback.SetGridClock(0.0);
    if (!bGridOpening) { OpenRacePicture(); }
}

// The director's first shot of the standing grid, as at the start of a race without the show.
void FRaceGridShow::OpenRacePicture()
{
    bGridOpening = true;
    if (GridShot != INDEX_NONE)
    {
        if (UCineCameraComponent* Lens = Host.AppCam->GetCineCameraComponent())
        {
            Lens->CurrentFocalLength = GridLensFocal;
            Lens->FocusSettings = GridLensFocus;
        }
    }
    Host.Desk.UpdateDirector(0.f);
    Host.View.MarkReplayCameraCut();
}

int32 FRaceGridShow::GridShownCar(double& Since, double& Left) const
{
    Since = Left = 0.0;
    if (Host.Playback.GridShow >= -OpeningSeconds || !Host.Playback.Recording) { return INDEX_NONE; }
    double In = Host.Playback.GridShow + GridShowLength();
    for (const FGridShot& Shot : GridShots)
    {
        if (In < Shot.Seconds)
        {
            const FSimFrame& GridFrame = Host.Playback.Recording->Get(0);
            if (!Shot.bPoleCar || GridFrame.ClassCount == 0) { return INDEX_NONE; }
            Since = In; Left = Shot.Seconds - In;
            return int32(GridFrame.Classification[0]);
        }
        In -= Shot.Seconds;
    }
    return INDEX_NONE;
}

void FRaceGridShow::UpdateGridCamera()
{
    if (Host.Playback.GridShow >= -OpeningSeconds)
    {
        if (!bGridOpening) { OpenRacePicture(); }
        return;
    }
    UCineCameraComponent* Lens = Host.AppCam->GetCineCameraComponent();
    const FSimFrame& GridFrame = Host.Playback.Recording->Get(0);
    const int32 Pole = GridFrame.ClassCount > 0 ? int32(GridFrame.Classification[0]) : 0;
    if (!Lens || !Host.Field.CarTransforms.IsValidIndex(Pole)) { return; }
    double In = Host.Playback.GridShow + GridShowLength();
    int32 Shot = 0;
    while (Shot + 1 < int32(UE_ARRAY_COUNT(GridShots)) && In >= GridShots[Shot].Seconds) { In -= GridShots[Shot].Seconds; ++Shot; }
    const FGridShot& Now = GridShots[Shot];
    if (Shot != GridShot)
    {
        if (GridShot == INDEX_NONE) { GridLensFocal = Lens->CurrentFocalLength; GridLensFocus = Lens->FocusSettings; }
        GridShot = Shot;
        Lens->CurrentFocalLength = Now.Focal;
        Lens->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
        Host.View.MarkReplayCameraCut();
    }
    const double Share = FMath::Clamp(In / Now.Seconds, 0.0, 1.0);
    const FVector Eye = Along(Host.Venue.Track, Host.Field.CarTransforms[Pole], Now, Now.Eye0, Now.Eye1, Share);
    const FVector At = Along(Host.Venue.Track, Host.Field.CarTransforms[Pole], Now, Now.At0, Now.At1, Share);
    Host.AppCam->SetActorLocationAndRotation(Eye, (At - Eye).Rotation());
}
