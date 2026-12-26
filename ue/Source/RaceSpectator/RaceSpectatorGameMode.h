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

/** What the recording adds up to at the end of a run. */
struct FRaceTotals
{
	int64 HashFrames = 0, NonFinite = 0;
	uint64 Digest = 0;
	uint32 Cars = 0;
};

/** The race to run, as decided before the simulation is loaded. */
struct FRacePlan
{
	uint32 Preset = 0, Mixed = 0, FollowGap = 0, Laps = 0;
	bool bWetOrDamage = false; // rain and contact damage exist for this race
};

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

	/** Prepares the race and starts its worker: the steps below, in this order. */
	void StartRace(uint32 MenuLaps = 0);
	bool DecideRace(uint32 MenuLaps, FRacePlan& Plan);
	bool ReadScript();
	bool ReadReportOptions();
	bool LoadSimulation();
	bool FillRaceInputs(FRacePlan& Plan, FSimRaceInputs& Inputs);
	bool ReadRaceFiles(FSimRaceInputs& Inputs);
	bool PrepareCars(const std::string& SpecJson, uint32 Mixed);
	void ResetViews();
	bool RunSelfTests();
	void StartRaceAudio(uint32 MenuLaps);
	bool StartWorker(FSimRaceInputs&& Inputs);
	void SaveLastRaceSetup(const FRacePlan& Plan) const;
	bool TickMenuTestReport();
	void TickPreroll();
	void BeginPlayback(int64 Published, int64 Target);
	void BeginMenuTestReport();
	void AdvanceClock(float DeltaSeconds);
	void TickReplay(float DeltaSeconds, bool bWasReplay);
	void MoveCamera(float DeltaSeconds, bool bReplay, bool bWasReplay);
	FPictureMoment DescribePicture(double PictureSeconds, double MotionSeconds) const;
	void UpdateSound(const FPictureMoment& P, float DeltaSeconds);
	void TickMenuTests();
	void ReadSavedSettings();
	void ReadCommandLine();
	bool RunSettingsSelfTests();
	bool ReadMenuTests();
	void ReadGarageTravel();
	bool WantsStartMenu() const;
    void TickSettingsTest(double MenuAge);
    FString SettingsReport() const;
	FString SettingsTestReport, SettingsTestCapture;
    double SettingsTestOpenedAt=0., SettingsTestFinishedAt=0.;
    int32 SettingsTestExit=0;
	void ReportStartMenuTest();
    bool bStartMenuTestMouse = false;
    bool bStartMenuTestRain = false;
    bool bStartMenuTestDamage = false;
	FString StartMenuReportPath;
	FString StartMenuCapturePath;
	FString StartMenuHudCapturePath;
	double StartMenuHudCaptureAt = 0.;

    bool bStartMenuTestFormula = false, bStartMenuTestRoad = false;
    FRaceAudio RaceAudio;
    void ToggleRaceAudio();
    void ToggleTeamRadio();
    void ToggleCommentary();
	void FinishRun();
	FRaceTotals HashRecording() const;
	void LogTotals(const FRaceTotals& Totals, double PlayWall) const;
	void LogPasses(uint64 LastTick) const;
	void WriteSceneReports();
	void WriteRaceReport(const FRaceTotals& Totals, int64 FinishFrame, const FString& DustLine) const;
	void WriteCameraReports() const;
	void Fail(const FString& What, int32 ExitCode);

	void SkipSeconds(double Delta);
	void SeekSeconds(double Seconds);
	void GoLive();
	void NextPass();
	void BindKeys();
	void CreateHud();
	void RunScript(float DeltaSeconds);
	/** Repeat: the same step runs again next frame (it waits, or the app is ending). */
	enum class EScriptStep : uint8 { Unknown, Done, Repeat };
	EScriptStep RunPlaybackStep(const FString& Op, const FString& Arg);
	EScriptStep RunGarageStep(const FString& Op, const FString& Arg);
	EScriptStep RunInputStep(const FString& Op, const FString& Arg);
	EScriptStep RunDisplayStep(const FString& Op, const FString& Arg);
	EScriptStep RunStateReportStep(const FString& Op, const FString& Arg);
	EScriptStep RunHudReportStep(const FString& Op, const FString& Arg);
	EScriptStep RunGt3Step(const FString& Op, const FString& Arg);
	EScriptStep RunCaptureStep(const FString& Op, const FString& Arg);
	bool WriteGaragePhotoProjection(const FString& Path);
	void Quit();

	// Cameras and director (M4).
	/** Circuit, venue, pit crew, rigs, cameras and map, in this order. False: Fail() has been called. */
	bool SetupTrackAndRigs();
	void KeyCamera();
	void KeyInspect();
	void KeyCockpit();
    void HandleEscape();
    bool bMenuRoundTripFirst=false;
    void CabinMouseX(float Delta);
    void CabinMouseY(float Delta);
	void KeyAuto();

	// Free camera (X): WASD/QE moves, right-drag looks, wheel zooms (focal length).
	// PiP (P), lap/sector scan and picture updates.
	void KeyFreeCam();
	void ExitFreeCam();
	void FreeMouseWheel(float Delta);

	bool bCmdRaceReport = false;
	bool bCmdSeconds = false;
	double CmdSecondsValue = 0.0;
	// Read per frame by TickStartMenu, TickDrive and Tick; cached here with the others.
	bool bCmdGarageMenuTest = false;

	UPROPERTY()
	TObjectPtr<ACineCameraActor> Camera;

	// Verification script (M3).
	TArray<FString> Script;
	int32 ScriptPos = 0;
	double ScriptWaitUntil = 0.0;
	FKey PendingRelease;
	bool bShiftHeld = false;

    void KeyScreenshot();
	UPROPERTY()
	TObjectPtr<ACineCameraActor> AppCam;

};
