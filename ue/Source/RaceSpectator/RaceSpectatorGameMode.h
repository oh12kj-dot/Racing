#pragma once

#include "CoreMinimal.h"
#include "BrakeLockSmoke.h"
#include "GenericPlatform/GenericWindow.h"
#include "GameFramework/GameModeBase.h"
#include "InputCoreTypes.h"
#include "SimRecording.h"
#include "SimWorker.h"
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
#include "RaceWheels.h"
#include "PitComparison.h"
#include "SeriesStore.h"
#include "RaceRunConfig.h"
#include "RaceReports.h"
#include "RaceScreen.h"
#include "RacePlayback.h"
#include "RaceVenueStage.h"
#include "RaceField.h"
#include "RaceFacts.h"
#include "RaceIncidentLog.h"
#include "RaceCabinView.h"
#include "RaceFreeCamera.h"
#include "RacePipWindow.h"
#include "RaceTestDrive.h"
#include "RaceCameraRig.h"
#include "RaceGarageRoom.h"
#include "RaceDirectorDesk.h"
#include "RaceReplayDesk.h"
#include "RaceGridShow.h"
#include "RaceDisplayControl.h"
#include "RaceSeriesDesk.h"
#include "RaceHudDesk.h"
#include "RaceMenuFlow.h"
#include "RaceControls.h"
#include "RaceRunSummary.h"
#include "RaceSpectatorQa.h"
#include "RaceStartup.h"
#include "RaceSpectatorGameMode.generated.h"

class ACineCameraActor;
class UCineCameraComponent;
class SRaceHud;
class SRaceStartMenu;
class SRaceBroadcastIntro;
class SRaceMenuReturnPrompt;
class SRaceGarageOverlay;
class SRaceLoadingOverlay;
class SRaceSettings;
struct FRaceStartActions;

/**
 * APP1 M1/M2: real-time drive of the app's race setup. A dedicated worker thread (FSimWorker) owns the race and records
 * 60 Hz frames ahead of time; this game mode plays the recording back with interpolation and
 * moves the L_Spike car actors (`SimCar_NN` tags). It never writes into the sim.
 *
 * Command line: docs/simapp-options.md (written by tools/list_simapp_options.py).
 *
 * Keys (M3): Space pause/play, Left -10 s, Shift+Left -60 s, Right +10 s, Up/Down speed,
 *   Home start, L live, N next pass, Esc quit (logs the SIMAPP summary).
 * Keys (M4): 1-24 (digits, typed within 0.8 s) watch a car, C next camera (trackside / chase /
 *   onboard), A back to the automatic director. Clicking a tower row also picks the car.
 * Select with `?game=/Script/RaceSpectator.RaceSpectatorGameMode`.
 */
UCLASS()
class ARaceSpectatorGameMode : public AGameModeBase
{
	GENERATED_BODY()

public:
	ARaceSpectatorGameMode();

	virtual void BeginPlay() override;
	/** The one place that decides the order of a frame (docs/ue-architecture.md has the table). */
	virtual void Tick(float DeltaSeconds) override;
	virtual void EndPlay(const EEndPlayReason::Type EndPlayReason) override;

	// The parts, lowest layer first. A part may use the ones above it in this list.
	FRaceRunConfig Run{*this};
	FRaceReports Reports{*this};
	FRaceScreen Screen{*this};
	FRacePlayback Playback{*this};
	FRaceVenueStage Venue{*this};
	FRaceField Field{*this};
	FRaceFacts Facts{*this};
	FRaceIncidentLog IncidentLog{*this};
	FRaceCabinView Cabin{*this};
	FRaceFreeCamera FreeCam{*this};
	FRacePipWindow Pip{*this};
	FRaceTestDrive Drive{*this};
	FRaceCameraRig View{*this};
	FRaceGarageRoom Garage{*this};
	FRaceDirectorDesk Desk{*this};
	FRaceReplayDesk Replay{*this};
	FRaceGridShow Grid{*this};
	FRaceDisplayControl Display{*this};
	FRaceSeriesDesk SeriesDesk{*this};
	FRaceHudDesk HudDesk{*this};
	FRaceMenuFlow Menu{*this};
	FRaceControls Controls{*this};
	FRaceRunSummary Summary{*this};
	FRaceSpectatorQa Qa{*this};
	FRaceStartup Startup{*this};

	void TickPreroll();
	void BeginPlayback(int64 Published, int64 Target);
	void AdvanceClock(float DeltaSeconds);
	void TickReplay(float DeltaSeconds, bool bWasReplay);
	void MoveCamera(float DeltaSeconds, bool bReplay, bool bWasReplay);
	FPictureMoment DescribePicture(double PictureSeconds, double MotionSeconds) const;
	void UpdateSound(const FPictureMoment& P, float DeltaSeconds);

    FRaceAudio RaceAudio;
	void Fail(const FString& What, int32 ExitCode);

	UPROPERTY()
	TObjectPtr<ACineCameraActor> Camera;

	UPROPERTY()
	TObjectPtr<ACineCameraActor> AppCam;

};
