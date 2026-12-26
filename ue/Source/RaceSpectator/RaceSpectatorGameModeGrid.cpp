// The time before the race (docs/venue/design-contract-2.md 7). The recording starts with the cars standing on the
// grid two seconds before the green, and that is the race's own clock: nothing here touches it. For 25 s the picture
// stays on the recording's first frame while the venue (trees, clouds, flags, spectators, announcer) runs on its own
// clock from -25 s to 0, so everything that moves passes 0 without a step. The cameras are a fixed table of their own;
// the broadcast director takes its opening shot 2 s before the end and then goes on exactly as without the show.
#include "RaceSpectatorGameMode.h"
#include "SimAppOptions.h"
#include "RaceSpectator.h"
#include "SimRecording.h"
#include "CineCameraActor.h"
#include "CineCameraComponent.h"
#include "GameFramework/PlayerController.h"
#include "GameFramework/PlayerInput.h"
#include "Misc/App.h"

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

bool ARaceSpectatorGameMode::WantsGridShow() const
{
    if (Run.bGarage || Run.bTestDrive || !Run.bUseDirector || !Desk.Director || !AppCam || FSimAppOptions::Get().bNoGridShow
        || FMath::Abs(Venue.Track.Length - 4139.087) > 1.0 || FMath::Abs(Venue.Track.StartFinishS) > 0.1) { return false; }
    if (FSimAppOptions::Get().bEnableGridShow) { return true; }
    // As the opening card: a race chosen on the start menu gets it, measurements and tests do not.
    return Screen.BroadcastIntro.IsValid() && !Run.StartMenuTestLaps && !FApp::IsUnattended()
        && !FSimAppOptions::Get().bRenderOffscreen && !FSimAppOptions::Get().bNullRhi;
}

void ARaceSpectatorGameMode::BeginGridShow()
{
    Playback.SetGridClock(-GridShowLength());
    GridShot = INDEX_NONE;
    bGridOpening = false;
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP grid show seconds=%.0f shots=%d"), GridShowLength(), int32(UE_ARRAY_COUNT(GridShots)));
}

// Moves the show's clock; returns the race seconds left over once it has passed 0.
double ARaceSpectatorGameMode::AdvanceGridShow(double DeltaSeconds)
{
    if (const APlayerController* PC = GetWorld()->GetFirstPlayerController(); PC && !Screen.SettingsPanel && !Screen.StartMenuPrompt)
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
    Playback.SetGridClock(Playback.GridShow + DeltaSeconds);
    if (Playback.GridShow < 0.0) { return 0.0; }
    const double Left = Playback.GridShow;
    EndGridShow();
    return Left;
}

void ARaceSpectatorGameMode::EndGridShow()
{
    if (Playback.GridShow >= 0.0 && bGridOpening) { Playback.SetGridClock(0.0); return; }
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP grid show skipped at=%.3f"), Playback.GridShow);
    Playback.SetGridClock(0.0);
    if (!bGridOpening) { OpenRacePicture(); }
}

// The director's first shot of the standing grid, as at the start of a race without the show.
void ARaceSpectatorGameMode::OpenRacePicture()
{
    bGridOpening = true;
    if (GridShot != INDEX_NONE)
    {
        if (UCineCameraComponent* Lens = AppCam->GetCineCameraComponent())
        {
            Lens->CurrentFocalLength = GridLensFocal;
            Lens->FocusSettings = GridLensFocus;
        }
    }
    Desk.UpdateDirector(0.f);
    View.MarkReplayCameraCut();
}

int32 ARaceSpectatorGameMode::GridShownCar(double& Since, double& Left) const
{
    Since = Left = 0.0;
    if (Playback.GridShow >= -OpeningSeconds || !Playback.Recording) { return INDEX_NONE; }
    double In = Playback.GridShow + GridShowLength();
    for (const FGridShot& Shot : GridShots)
    {
        if (In < Shot.Seconds)
        {
            const FSimFrame& GridFrame = Playback.Recording->Get(0);
            if (!Shot.bPoleCar || GridFrame.ClassCount == 0) { return INDEX_NONE; }
            Since = In; Left = Shot.Seconds - In;
            return int32(GridFrame.Classification[0]);
        }
        In -= Shot.Seconds;
    }
    return INDEX_NONE;
}

void ARaceSpectatorGameMode::UpdateGridCamera()
{
    if (Playback.GridShow >= -OpeningSeconds)
    {
        if (!bGridOpening) { OpenRacePicture(); }
        return;
    }
    UCineCameraComponent* Lens = AppCam->GetCineCameraComponent();
    const FSimFrame& GridFrame = Playback.Recording->Get(0);
    const int32 Pole = GridFrame.ClassCount > 0 ? int32(GridFrame.Classification[0]) : 0;
    if (!Lens || !Field.CarTransforms.IsValidIndex(Pole)) { return; }
    double In = Playback.GridShow + GridShowLength();
    int32 Shot = 0;
    while (Shot + 1 < int32(UE_ARRAY_COUNT(GridShots)) && In >= GridShots[Shot].Seconds) { In -= GridShots[Shot].Seconds; ++Shot; }
    const FGridShot& Now = GridShots[Shot];
    if (Shot != GridShot)
    {
        if (GridShot == INDEX_NONE) { GridLensFocal = Lens->CurrentFocalLength; GridLensFocus = Lens->FocusSettings; }
        GridShot = Shot;
        Lens->CurrentFocalLength = Now.Focal;
        Lens->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
        View.MarkReplayCameraCut();
    }
    const double Share = FMath::Clamp(In / Now.Seconds, 0.0, 1.0);
    const FVector Eye = Along(Venue.Track, Field.CarTransforms[Pole], Now, Now.Eye0, Now.Eye1, Share);
    const FVector At = Along(Venue.Track, Field.CarTransforms[Pole], Now, Now.At0, Now.At1, Share);
    AppCam->SetActorLocationAndRotation(Eye, (At - Eye).Rotation());
}
