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

ARaceSpectatorGameMode::ARaceSpectatorGameMode()
{
	PrimaryActorTick.bCanEverTick = true;
	PrimaryActorTick.bStartWithTickEnabled = true;
	DefaultPawnClass = ASpectatorPawn::StaticClass();
}

void ARaceSpectatorGameMode::BeginPlay()
{
	Super::BeginPlay();
	RaceClearSky::Light(GetWorld(), FString(), true);
	RaceClearSky::FreezeCloudWind(GetWorld());
	Startup.ReadSavedSettings();
	Startup.ReadCommandLine();
	if (Qa.RunSettingsSelfTests()) return;
	Menu.ReadIntroOptions();
	if (!Qa.ReadMenuTests()) return;
	Startup.ReadGarageTravel();
	if (!Startup.OpenSetup()) return;
	if (!Menu.bWaitingForRaceChoice) Startup.StartRace();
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
		if (Step == ERaceMenuStep::StartRace) Startup.StartRace(Laps);
		else if (Step == ERaceMenuStep::Open) Qa.TickMenuTests();
		return;
	}
	if (Menu.BroadcastIntroPendingLaps)
	{
		const uint32 Laps = Menu.TakeIntroLaps();
		if (!Laps) return;
		Startup.StartRace(Laps);
		if (Screen.BroadcastIntro && Playback.Worker) Menu.TraceBroadcastIntro(TEXT("worker"));
	}
	if (Startup.TickQualifying()) return;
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
	if (Qualifying.HoldsStart()) return;
	const int64 Published = Playback.Recording->NumPublished();
	const int64 Needed = static_cast<int64>(Run.PrerollSeconds * SimFrameHz) + 1;
	const int64 Target = FMath::Min(Needed, Playback.Recording->MaxFrames());
	if (Screen.BroadcastIntro) Menu.ShowPreroll(Published, Target);
	if (Screen.BroadcastIntro && !Menu.GridWasRead() && !Qualifying.Skipped()) return;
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
	if (Run.bGarage) Garage.GarageBegin([this](){ Menu.AskReturnToStart(); },[this](){ Menu.ToggleSettings(); });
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
	Qualifying.Stop();
	SeriesDesk.LeaveSeries();
	Garage.EndStudio();
	Field.GT3RearView.Stop(GetWorld());
	Pip.BattlePip.Stop();
	Menu.CloseStartMenuPrompt(false);
	if (Screen.SettingsPanel) Menu.CloseSettings(false);
	Menu.CloseSetupScreen(false);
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

