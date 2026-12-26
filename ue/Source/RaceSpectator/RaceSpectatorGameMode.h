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

enum class ERacePhase : uint8 { Preroll, Playing, Done };

struct FRaceFrameRow
{
	double RaceT = 0.0;
	int32 Frame = -1, Published = 0;
	int32 Camera = -1, Rig = -1, Car = -1;
	bool bCut = false, bWaiting = false, bPaused = false;
	float Wall = 0.f, Game = 0.f, Render = 0.f, GPU = 0.f;
	float Scan = 0.f, Parts = 0.f, Director = 0.f, Effects = 0.f, Audio = 0.f, HUD = 0.f;
};

/** Writes how long each stage of a frame took into its row. */
struct FRaceFrameTimer
{
	explicit FRaceFrameTimer(FRaceFrameRow* InRow) : Row(InRow), Start(FPlatformTime::Seconds()) {}
	void Mark(float& Into)
	{
		const double T = FPlatformTime::Seconds();
		Into = static_cast<float>((T - Start) * 1000.0);
		Start = T;
	}
	FRaceFrameRow* Row;
	double Start;
};

/** The shot on air before the cameras moved, to notice a cut. */
struct FRaceShotMark { bool bShot; double StartT; int32 Rig, Car; ECamKind Kind; };

struct FRaceLapMark { int64 Frame = -1; float Seconds = 0.f; };

struct FRaceSectorEvent { int64 Frame = -1; int32 Completed = INDEX_NONE; float Seconds = 0.f; };

enum class ERaceMenuStep : uint8 { Busy, Open, StartRace };

/** What the recording adds up to at the end of a run. */
struct FRaceTotals
{
	int64 HashFrames = 0, NonFinite = 0;
	uint64 Digest = 0;
	uint32 Cars = 0;
};

/** The shown moment and what the shot is like: the effects read this instead of the camera's state. */
struct FPictureMoment
{
	double Seconds = 0.0, Motion = 0.0;      // the picture's race time; the clock of what moves by itself
	int64 Frame = -1, FinishFrame = -1;
	const ACameraActor* View = nullptr;
	float Focal = 0.f;
	int32 Rig = INDEX_NONE, Cabin = INDEX_NONE; // trackside rig; car whose cabin the picture is in
	bool bCloseUp = false, bTrackside = false;
};

/** The race to run, as decided before the simulation is loaded. */
struct FRacePlan
{
	uint32 Preset = 0, Mixed = 0, FollowGap = 0, Laps = 0;
	bool bWetOrDamage = false; // rain and contact damage exist for this race
};

/** The subject of one shot: where to aim and how wide. */
struct FRaceFraming
{
	FVector CarLoc = FVector::ZeroVector, AimLoc = FVector::ZeroVector, FlatFwd = FVector::ForwardVector;
	double WidthM = 0.;
	float RaceDt = 0.f;       // race time since the last picture, for the smoothing
	bool bTwo = false;        // the second car is in the picture too
	bool bTripod = false;     // a fixed broadcast position (EBroadcastRig), not the traditional trackside eye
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

private:

	/** Prepares the race and starts its worker: the steps below, in this order. */
	void StartRace(uint32 MenuLaps = 0);
	bool DecideRace(uint32 MenuLaps, FRacePlan& Plan);
	bool ReadScript();
	bool ReadReportOptions();
	bool LoadSimulation();
	bool FillRaceInputs(FRacePlan& Plan, FSimRaceInputs& Inputs);
	bool ReadRaceFiles(FSimRaceInputs& Inputs);
	bool PrepareCars(const std::string& SpecJson, uint32 Mixed);
	void ReadCarHeights(const std::string& SpecJson);
	bool BindCarModels();
	void BindCarEffects();
	bool ReadModelProfiles(uint32 Mixed);
	void BindRenderParts();
	void ResetFacts();
	void ResetViews();
	bool RunSelfTests();
	void ResetIncidents();
	void StartRaceAudio(uint32 MenuLaps);
	bool StartWorker(FSimRaceInputs&& Inputs);
	void SaveLastRaceSetup(const FRacePlan& Plan) const;
	void SetPaused(bool bPause);
	void ShowAt(double Seconds);
	void SetGridClock(double Seconds);
	void ShowBanner(const FString& Text, uint64 UntilTick);
	void StartPlayback();
	void EndPlayback();
	void ReleaseRecording();
	void AdvancePicture(double RaceSeconds);
	void HoldAtLiveEdge(bool bDrive);
	void ClearWaiting();
	void StartFrameClock();
	void ResetReplayNotes();
	void ResetAirTime();
	bool TakeCabinCut(int32 Car);
	void NoteCabinJump();
	void RestInCabin();
	void FollowCabinMotion(int32 Car);
	void SetCameraPose(const FVector& Loc, const FRotator& Rot, float Focal);
	FString TakeGarageReload();
	void RemoveGarageOverlay();
	void NoteCameraCut(bool bCut);
	void ForgetShot();
	void NoteDirectorJump();
	void RestDirector();
	void FollowPass(int32 Car, double Seconds);
	void AskReturnToStart();
	void SetWaitingForChoice(bool bWait);
	void ReadIntroOptions();
	void CancelReplay();
	void StartFreeCamera(const FVector& Loc, const FRotator& Rot);
	void StopFreeCamera();
	void SetInspect(bool bOn);
	void ShiftUp();
	void ShiftDown();
	void ToggleAutoShift();
	void StartControlsBar();
	void RemoveHud();
	void EndStudio();
	void ReleaseWheels();
	void UpdatePitCompare();
	void TickGarageLoading();
	bool TickGarageReload();
	bool TickReturnToStart();
	uint32 TakeIntroLaps();
	void TakeViewTarget();
	void CheckCockpitMouse();
	bool TickMenuTestReport();
	void TickPreroll();
	void ShowPreroll(int64 Published, int64 Target);
	void BeginPlayback(int64 Published, int64 Target);
	void BeginMenuTestReport();
	FRaceFrameRow* AddFrameStats();
	void NoteScan(FRaceFrameTimer& Timer);
	void AdvanceClock(float DeltaSeconds);
	void TickReplay(float DeltaSeconds, bool bWasReplay);
	void MoveCamera(float DeltaSeconds, bool bReplay, bool bWasReplay);
	FRaceShotMark ShotMark() const;
	void NoteShot(FRaceFrameTimer& Timer, const FRaceShotMark& Before);
	void ReportLiveCamera(double MotionSeconds, float DeltaSeconds, bool bReplay);
	FPictureMoment DescribePicture(double PictureSeconds, double MotionSeconds) const;
	void UpdateEffects(const FPictureMoment& P);
	void UpdateSound(const FPictureMoment& P, float DeltaSeconds);
	void ReportPitCompare();
	void SpeakPitCompare(bool bReplay);
	/** Shows and steps the start menu. StartRace: the choice is made and RaceLaps holds its laps. */
	ERaceMenuStep TickStartMenu(uint32& RaceLaps);
	FRaceStartActions StartMenuActions();
	void TickMenuTests();
	void ReadSavedSettings();
	void ReadCommandLine();
	bool RunSettingsSelfTests();
	bool ReadMenuTests();
	void ReadGarageTravel();
	bool WantsStartMenu() const;
	void RemoveStartMenu();
	bool QueueBroadcastIntro(uint32 Laps);
	void RemoveBroadcastIntro();
	void TraceBroadcastIntro(const TCHAR* Stage, int64 Published=0, int64 Target=0);
	TSharedPtr<SRaceBroadcastIntro> BroadcastIntro;
	uint32 BroadcastIntroPendingLaps = 0;
	uint64 BroadcastIntroQueuedFrame = 0;
	bool bGridPreviewShown = false;
	bool bForceBroadcastIntro = false;
	FString BroadcastIntroCapturePath;
	FString BroadcastIntroReportPath;
	void FocusStartMenu();
    void ToggleSettings();
    void CloseSettings(bool bRestore=true);
    void FocusSettings();
    void TickSettingsTest(double MenuAge);
    FString SettingsReport() const;
    TSharedPtr<SRaceSettings> SettingsPanel;
    bool bSettingsPriorPaused=false, bSettingsPriorCapture=false, bSettingsPriorCursor=true;
    FString SettingsTest, SettingsTestReport, SettingsTestCapture;
    double SettingsTestOpenedAt=0., SettingsTestFinishedAt=0.;
    int32 SettingsTestExit=0;
	void ReportStartMenuTest();
	TSharedPtr<SRaceStartMenu> StartMenu;
	bool bWaitingForRaceChoice = false;
	bool bRefocusStartMenu = false;
	bool bStartMenuCaptureRequested = false;
	bool bStartMenuTestInputSent = false;
	uint32 PendingMenuLaps = 0;
	uint32 StartMenuTestLaps = 0;
    bool bStartMenuTestMouse = false;
    bool bStartMenuTestRain = false;
    bool bStartMenuTestDamage = false;
    bool bRaceContactDamage = false;
    bool bRaceRain = false;
    FBrakeLockSmoke BrakeLockSmoke;
    TWeakObjectPtr<class ULineBatchComponent> RainStreaks;
    FRaceWetVisuals WetVisuals;
	double StartMenuShownAt = 0.;
	FString StartMenuReportPath;
	FString StartMenuCapturePath;
	FString StartMenuHudCapturePath;
	double StartMenuHudCaptureAt = 0.;

	void FindCarActors();
	void ApplyLiveries();
	FGT3Effects GT3Effects;
	// Tyre marks of the classes without GT3Effects (Formula, Road Sport).
	FRaceSurfaceEffects ClassMarks;
	FRaceDust RaceDust;
	FCourseSmoke CourseSmoke; // docs/course-vfx, stage 3
	FCourseHeatShimmer HeatShimmer;
	FCourseLensDrops LensDrops;
	FRaceYellowFlags YellowFlags; // immersion idea 8: local yellow, display only
	FRaceImpactFx ImpactFx; // immersion idea 12: brake glow, sparks, debris, display only
	FGT3Cockpit GT3Cockpit;
    FFormulaGrid FormulaGrid;
    FRoadCarGrid RoadGrid;
    bool bFormulaRace = false, bRoadRace = false;
    bool bStartMenuTestFormula = false, bStartMenuTestRoad = false;
    FGT3RearView GT3RearView;
	FRaceBattlePip BattlePip; // immersion idea 15: onboard / pit window during battles
	FPitCrewPlayback PitCrew;
    FRaceAudio RaceAudio;
    void ToggleRaceAudio();
    void ToggleTeamRadio();
    void ToggleCommentary();
	void ApplyPlayback(double PlaySeconds);
	RaceWheels::FCarPlacing PlaceCar(int32 C, const FSimFrame& A, const FSimFrame& B, double Alpha);
	RaceWheels::FWheelVisualPose WheelPoseAt(int32 Car, const RaceWheels::FWheelPartBinding& Binding, const RaceWheels::FCarPlacing& P,
		const FSimFrame& A, const FSimFrame& B, double Alpha) const;
	void MoveCarParts(int32 C, const RaceWheels::FCarPlacing& P, const FSimFrame& A, const FSimFrame& B, double Alpha);
	void UpdateCamera(float DeltaSeconds);
	void LogCoordSample(int64 FrameIndex);
	void FinishRun();
	FRaceTotals HashRecording() const;
	void LogTotals(const FRaceTotals& Totals, double PlayWall) const;
	void LogPasses(uint64 LastTick) const;
	int64 FindFinishFrame() const;
	void WriteCarReports();
	void WriteModelReport() const;
	void WriteBrakeReport() const;
	FString CountDust();
	void WriteSceneReports();
	void WriteRaceReport(const FRaceTotals& Totals, int64 FinishFrame, const FString& DustLine) const;
	void WriteCameraReports() const;
	void WriteTimingReport() const;
	void LogDirector();
	void LogFlagFrames() const;
	void Fail(const FString& What, int32 ExitCode);
	void ShutdownWorker();

	// Playback control (M3). Only the read position moves; nothing is recomputed or written back.
	double LiveEdgeSeconds() const;
	void TogglePause();
	void SetSpeed(float NewSpeed);
	void StepSpeed(int32 Dir);
	void SkipSeconds(double Delta);
	void SeekSeconds(double Seconds);
	void GoLive();
	void NextPass();
	void BindKeys();
	void CreateHud();
	void UpdateHud();
	void FillControls(FHudModel& M) const;
	FString ReplayBanner() const;
	void FillRowTimes(FHudModel& M, const FSimFrame& F, int64 FrameIdx, int32 Row) const;
	void FillRowMoves(FHudModel& M, const FSimFrame& F, int64 FrameIdx, int32 Row, bool bNoTiming) const;
	void FillMap(FHudModel& M, const FSimFrame& F) const;
	void FillTicker(FHudModel& M) const;
	void FillPanel(FHudModel& M, const FSimFrame& F, int64 FrameIdx) const;
	double CurrentLapAt(int32 PanelCar, int64 FrameIdx) const;
	FString BestSectorsText(int32 PanelCar, int64 FrameIdx) const;
	int32 FillTower(int64 FrameIdx, FHudModel& M) const;
	void UpdateVenueScreens(double PictureSeconds);
	// The time before the race (RaceSpectatorGameModeGrid.cpp): -25 s up to 0 while the recording's first frame is
	// shown; 0 at every other time.
	double GridShow = 0.0;
	int32 GridShot = INDEX_NONE;
	bool bGridOpening = false;
	float GridLensFocal = 0.f;
	FCameraFocusSettings GridLensFocus;
	static double GridShowLength() { return 25.0; }
	bool WantsGridShow() const;
	void BeginGridShow();
	double AdvanceGridShow(double DeltaSeconds);
	void EndGridShow();
	// The car the grid camera shows as its subject, since when and for how much longer (seconds).
	int32 GridShownCar(double& Since, double& Left) const;
	// The series (RaceSpectatorGameModeSeries.cpp). Series is empty when the race stands on its own.
	struct FSeriesRace
	{
		RaceSeries::FStore Before, After;   // the results without and, once bSaved, with this race
		RaceSeries::FRace Now;              // the order at the shown frame, from the leader's finish on
		bool bFinished = false, bTopTen = false, bAll = false, bSaved = false;
	};
	TUniquePtr<FSeriesRace> Series;
	bool SeriesChosen() const;
	void ChooseSeries(bool bOn);
	void RestartSeries();
	int32 SeriesProgress(FString& Text) const; // races done in the saved series
	uint64 BeginSeriesRace(bool bFromMenu);
	void ReadSeriesOrder(int64 Frame, RaceSeries::FRace& Out, bool& bTopTen, bool& bAll) const;
	void UpdateSeries();
	void LeaveSeries();
	void SaveSeries(int64 Frame);
	void UpdateSeriesHud(FHudModel& M) const;
	void OpenRacePicture();
	void UpdateGridCamera();
    FPitComparison PitComparison;
    FPitComparison::FView PitCompareView;
    int64 LastPitCompareKey=-1;
    int64 LastPitSpokenKey=-1;
    FString PitCompareReport;
    void UpdateBroadcastHud(FHudModel& Model, int64 Frame, const FSimFrame& F, bool bFinal);
	void RefreshPasses();
	int64 OvertakeFrame(const SimPassEvent& P) const;
	void ScanFlags();
	int64 ShownFrame() const;
	uint64 PoseHash() const;
	double TimeBehind(int64 FrameIdx, uint32 AheadCar, const SimCarStatus& Car) const;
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
	bool BuildCircuit();
	void MarkVenue(const TCHAR* Step) const;
	bool BuildVenue(FString& PitJson);
	bool PreparePitCrew(const FString& PitJson);
	bool BuildRoadDetail();
	bool LoadRigs();
	void GiveRigsTo(IRaceDirector& Chooser);
	bool SpawnAppCamera();
	void ConfigureGaragePhotoLens(UCineCameraComponent& Cine, const FGaragePhotoCamera& Photo) const;
	void FindSectorBounds();
	void DrawTrackMap();
	void SpawnPip();
	void BuildDirectorInput(int64 FrameIdx, FDirectorInput& Out);
	void UpdateDirector(float DeltaSeconds, bool bOmitLivePicture = false);
	void UpdateInstantReplay(float DeltaSeconds);
	TArray<uint32> FinishOrderAt(int64 FrameIdx) const;
	bool StartFinishReview(int64 FrameIdx);
	void TraceFinishReview(const TCHAR* Stage) const;
	FString FinishReviewReport;
	FString FinishReviewWinner, FinishReviewMover, FinishReviewMove;
	double FinishReviewTime = 0.;
	bool bFinishReviewShown = false, bFinishReviewClip = false;
	bool HasUrgentLiveAction(const FSimFrame& Frame) const;
	void AimInstantReplay(float DeltaSeconds, bool bSnap);
	void MarkReplayCameraCut() const;
	FBroadcastReplay InstantReplay;
	bool bInstantReplayEnabled = false;
	bool bReplayHold = true;              // -SimAppNoReplayHold: inserts neither wait for a line nor hold against small news
	double InstantReplayLive = 0.;        // live clock and leader when the insert now on air began
	uint32 InstantReplayLeader = 0;
	int32 InstantReplayBroke = 0; // why the last insert ended early: 0 it did not, 1 an incident, 2 a new leader, 3 the finish, 4 any live action (only with -SimAppNoReplayHold)
	int32 BreaksReplay(const FSimFrame& Frame) const;
	// Incidents worth a replay, gathered from the commentary notes as the live clock passes them (-SimAppNoIncidentReplay).
	bool bIncidentReplay = true;
	TArray<FReplayIncident> ReplayIncidents;
	int32 ReplayNoteAt = 0;               // next note to look at
	void GatherReplayIncidents(int64 Live);
	FString InstantReplayReportPath;
	FString InstantReplaySamples;
	FVector InstantReplayEye = FVector::ZeroVector;
	FRotator InstantReplayRotation = FRotator::ZeroRotator;
	float InstantReplayFocal = 45.f;
	double InstantReplayNextSample = 0.;
	void AimCamera(float DeltaSeconds, bool bSnap);
	/** Who is in the picture and how wide it must be. */
	FRaceFraming FrameSubject(const FShot& Shot, float DeltaSeconds) const;
	/** Sets CamLoc, CamRot and CamFocal for the shot. True: seen from a cabin with a mirror. */
	bool ComposeShot(const FShot& Shot, const FRaceFraming& In, float DeltaSeconds, bool bSnap);
	void AimByKind(const FShot& Shot, const FRaceFraming& In, bool bSnap);
	void AimTripod(const FShot& Shot, const FRaceFraming& In, FVector WantLoc, int32 Rig, bool bSnap);
	void KeepCarInSight(const FShot& Shot, const FRaceFraming& In, float DeltaSeconds, bool bSnap);
	bool AimFromCabin(const FShot& Shot, const FTransform& Car);
	/** Puts the composed pose on the app camera, with its mirror, lens and grade. */
	void ShowShot(const FShot& Shot, const FRaceFraming& In, bool bMirror, bool bSnap);
	void UpdateBattlePip(const FShot& Shot, bool bAllowed);
	void GradePicture(UCineCameraComponent& Cine, const FVector& AimLoc, int32 CabinCameraCar) const;
	/** Lift [cm] a fixed rig eye needs to see Car (and Car2) over the look-ahead path of a shot (docs/camera-sightline.md). */
	double SightLift(const FVector& Eye, int32 Rig, int32 Car, int32 Car2, double T, double* OutRoad = nullptr) const;
	void RecordSightSample(const FShot& Shot, const FVector& CarLoc, bool bTwo, double RaceDt);
	bool IsOnScreen(int32 Car) const;
	// The automatic broadcast picture is on: a director drives the camera, and the viewer
	// has not taken it over (manual car, free camera, cockpit) nor opened the venue overview.
	bool IsLiveBroadcastView() const;
	void TrackPassVisibility();
	void ScanIncidents();
	void NoteContactsAndYellows(const FSimFrame& F, int32 N); // common gaps item 3
	void AccumulateAir(const FDirectorInput& In, bool bNewShot, bool bCounted);
	void SelectCar(int32 Car);
	void KeyDigit(int32 Digit);
	void KeyCamera();
	void KeyInspect();
	void KeyCockpit();
    bool bCockpit = false;
    bool bCabinCameraCutPending = false;
    int32 LastCabinCameraCar=INDEX_NONE;
    double CabinYaw=0.,CabinPitch=0.;
    float CabinMotionStrength=.65f;
    float ExposureBias=-0.5f; // EV stops on the fixed manual exposure; -SimAppExposureBias= overrides for calibration. -0.5 chosen from scripted-shot clipping/crush measurements (bias 0 / -0.7 / -1.4)
    FVector CabinMotionNow=FVector::ZeroVector;
    FRotator CabinMotionAngle=FRotator::ZeroRotator;
    void SetCabinMotion(float Value);
    void LookCockpit(FVector2D Delta);
    void ResetCockpitLook();
    void SetCockpitLook(bool bEnabled);
    void SetCockpitMouseCapture(bool bCapture);
    void ToggleRaceHud();
    bool PlaybackBarVisible() const;
    void HandleEscape();
    void OpenStartMenuPrompt();
    void CloseStartMenuPrompt(bool bRestore);
    void ChooseStartMenuReturn(bool bReturn);
    TSharedPtr<SRaceMenuReturnPrompt> StartMenuPrompt;
    bool bReturnToStartPending=false;
    bool bReturnPromptPriorPaused=false;
    bool bReturnPromptPriorCapture=false;
    bool bReturnPromptPriorCursor=false;
    bool bMenuRoundTripFirst=false;
    void CabinMouseX(float Delta);
    void CabinMouseY(float Delta);
    bool bCockpitMouseCaptured = false;
    double CaptureStartedAt = 0.;
	bool bInspect = false;
	double InspectAngle = 0.0;
	void KeyAuto();

	// Free camera (X): WASD/QE moves, right-drag looks, wheel zooms (focal length).
	// PiP (P), lap/sector scan and picture updates.
	void KeyFreeCam();
	void ExitFreeCam();
	void LookFree(FVector2D Delta);
	void FreeMouseWheel(float Delta);
	void UpdateFreeCamera(float DeltaSeconds);
	ACineCameraActor* ActiveViewActor() const;
	void TogglePip();
	int32 OnboardWindowCar() const;
	void UpdatePipPicture(int32 Subject);
	void ScanLaps();
	float LastLapAt(int32 Car, int64 Frame) const;
	float BestLapAt(int32 Car, int64 Frame) const;
	float BestSectorAt(int32 Car, int64 Frame, int32 Sector) const;
	void ToggleHelp();
	void ToggleBoard();
	void ToggleTower();
	void SetDisplayResolution(FIntPoint Size, bool bUpscale4K = false);
	void SetDisplayWindowMode(EWindowMode::Type Mode);
	void ReadDisplayPreset();
	void RefreshDisplayRenderScale();
	FIntPoint DisplayPreset=FIntPoint::ZeroValue;
	FIntPoint LastDisplayViewport=FIntPoint::ZeroValue;
	FIntPoint DisplayRenderSize=FIntPoint::ZeroValue;
	bool bDisplayUpscaled=false;
	TSharedPtr<class FRaceDisplayProbe,ESPMode::ThreadSafe> DisplayProbe;
	void ToggleDisplayFullscreen();
	void ApplyDisplaySettings(EWindowMode::Type Mode);
	void CycleDisplayResolution();
	// HDR output. Off by default; toggled from the settings panel.
	// Policy (nit selection, paper-white steps) lives in RaceHdrOutput.h;
	// the HDR on/off state itself is persisted by UGameUserSettings.
	bool IsHdrAvailable() const;
	bool IsHdrEnabled() const;
	int32 HdrPeakNits() const;
	int32 HdrPaperWhiteIndex() const;
	void ToggleHdr();
	void SetHdrPaperWhite(int32 Index);
	
	
	

	TUniquePtr<FSimRecording> Recording;
	TUniquePtr<FSimWorker> Worker;
	void* FfiDllHandle = nullptr;

	ERacePhase Phase = ERacePhase::Preroll;
	double PlaySeconds = 0.0;   // race time being shown, seconds since frame 0
	double RunSeconds = 0.0;    // -SimAppSeconds (0 = no auto exit)
	// Command-line values parsed once in BeginPlay (the command line is immutable
	// for the process; re-parsing at every consumer was the old pattern).
	bool bCmdVenueWalls = true; // off only with -SimAppNoVenueWalls (decided once in BeginPlay)
	bool bCmdRaceReport = false;
	bool bCmdSeconds = false;
	double CmdSecondsValue = 0.0;
	FString CmdRaceReportPath;
	FString CmdGT3ReportPath;
	// Read per frame by TickStartMenu, TickDrive and Tick; cached here with the others.
	bool bCmdGarageMenuTest = false;
	bool bCmdDriveInput = false;
	FString CmdDriveInput;
	bool bCmdDriveLog = false;
	bool bCmdRenderOffscreen = false;
	double PrerollSeconds = 10.0;
	// Race seed. Unless -SimAppSeed=N is given (reproducible runs, the scripted checks), BeginPlay
	// picks a new random seed so every launch is a different race (user 2026-12-09).
	uint64 Seed = 0;
	uint32 TotalLaps = 0;
	// Screen match: at 1x the director steps once per recording frame and keeps what was on air at each.
	static constexpr int32 OnAirRingSize = 128;
	FRaceAudioOnAir OnAirRing[OnAirRingSize];
	int64 DirectorStepped = -1, NewestOnAir = -1;
	void RecordOnAir(int64 Frame);
	double CgHeightM = 0.42;    // read from the vehicle spec; body pose is the CG, the mesh origin is on the ground

	TArray<TArray<TWeakObjectPtr<AActor>>> CarActors; // level actors, owned by the level
	TArray<FTransform> CarTransforms; // last applied, per car
	TUniquePtr<RaceWheels::FWheelPlayback> Wheels; // made when a race is prepared
	int32 NumCarGroups = 0;
	UPROPERTY()
	TObjectPtr<ACineCameraActor> Camera;
	FRotator CameraRot;
	FRotator CameraHomeRot;
	float CameraHomeFocal = 50.f;
	bool bViewTargetSet = false;

	// Metrics over the playback phase.
	FString TimingReportPath;
	TArray<FRaceFrameRow> PlaybackTiming;
	bool bCollectFrameStats = false;
	TArray<float> FrameMs, GameMs, RenderMs, GpuMs;
	double LastFrameWall = 0.0;
	double PlayWallStart = 0.0;
	int32 StarvedFrames = 0;
	int32 NextCoordSample = 0;

	// Playback state (M3).
	bool bPaused = false;
	float Speed = 1.f;
	bool bWaiting = false;      // clamped at the computed edge while the worker is still running
	int32 FocusCar = INDEX_NONE; // car followed after "next pass"
	uint64 BannerUntilTick = 0;
	FString BannerText;
	TArray<SimPassEvent> PassCache; // copy of the worker's list, oldest first

	// Free camera (X): the picture poses AppCam directly, the director is only resumed on exit.
	// No mouse capture: WASD/QE flies, and the view turns from MouseX/MouseY axis deltas
	// only while the right button is held (right-drag; see CabinMouseX/CabinMouseY).
	bool bFreeCam = false;
	FVector FreeLoc = FVector::ZeroVector;
	FRotator FreeRot = FRotator::ZeroRotator;

	// Picture-in-picture: a second camera held at the subject car's onboard pose.
	// Off by default (the extra scene capture costs ~8 ms/frame at 1080p in measured
	// Editor runs); key P or -SimAppPip enables it.
	bool bPipEnabled = false;
	TWeakObjectPtr<ACineCameraActor> PipCamActor;
	TWeakObjectPtr<class USceneCaptureComponent2D> PipCapture;
	TWeakObjectPtr<class UTextureRenderTarget2D> PipRT;
	int64 PipLastFrame = -1;
	double PipLastCapture = 0.0; // wall time of the last capture
	int32 PipLastCar = INDEX_NONE;
	double HeliPhase = 0.0;

	// Lap/sector facts derived from the recording (seek-safe absolute frame marks,
	// the same shape as FlagFrame): completed-lap values and sector boundary events.
	TArray<FRaceLapMark> LapHist[SimMaxCars];
	TArray<FRaceSectorEvent> SectorEvents[SimMaxCars];
	int64 LapScanFrame = 0;
	float PrevLastLap[SimMaxCars] = {};
	bool bPrevLapInit[SimMaxCars] = {};
	TArray<double> LapSectorBounds; // absolute s of every bound incl. S/F, ascending
	int32 LapSectorSfIdx = INDEX_NONE;
	int32 LapSectorCount = 0;
	double SecU[SimMaxCars] = {};
	double SecPrevRaw[SimMaxCars] = {};
	double SecNextBoundU[SimMaxCars] = {};
	int32 SecNextIdx[SimMaxCars] = {};
	int32 SecCur[SimMaxCars] = {};
	int64 SecBoundFrame[SimMaxCars] = {};
	bool SecInit[SimMaxCars] = {};
	bool SecHonest[SimMaxCars] = {};

	// Track map: centreline normalized to [0,1]^2 once the track is loaded.
	TArray<FVector2D> MapLinePts;
	double MapMinX = 0.0, MapMinZ = 0.0, MapInvX = 0.0, MapInvZ = 0.0;
	bool bMapReady = false;

	// Chequered flag, derived from the recording only (so rewinding shows the same result).
	int64 LeaderFinishFrame = -1;
	TArray<int64> FlagFrame;       // per car: frame in which it took the flag, -1 = not yet
	TArray<uint32> FlagLaps;       // per car: laps completed when flagged
	TArray<uint32> LapsAtFinish;   // per car: laps at the leader's finish frame
	int64 ScannedFrames = 0;

	TSharedRef<FHudModel> HudModel = MakeShared<FHudModel>();
	TSharedRef<FHudActions> HudActions = MakeShared<FHudActions>();
	TSharedPtr<SRaceHud> Hud;
	bool bNoHud = false;
    bool bShowRaceInfo = true; // B: timing tower and right-hand commentary card only
    bool bShowRaceInfoDuringCleanView = false;
    bool bShowRaceHud = true;  // Tab: all race overlays, without changing the B preference
    bool bCabinHudReleased = false; // Tab can reveal controls and release the cockpit cursor

	// Playback bar auto-hide (live comparison item 7): fades after ControlsIdleSeconds without
	// pointer/key use; never while paused, waiting, a panel is open or the pointer is on the bar.
	bool bControlsAutoHide = true;      // effective switch (settings; scripted runs default to off)
	double ControlsIdleSeconds = 4.0;   // -SimAppBarIdle= overrides (verification)
	double ControlsTickAt = 0.0;
	bool bControlsEligiblePrev = true;
	int32 ControlsLoggedState = -1;      // -SimAppBarLog=: last logged state (0 hidden, 1 shown)
	FString ControlsLogPath;
	TSharedRef<FHudActivity> HudActivity = MakeShared<FHudActivity>();
	TSharedPtr<FHudActivityWatcher> HudActivityWatcher;
	void TickControlsAutoHide();
	bool ControlsShown() const;
	void NoteHudActivity();
	void SetControlsAutoHide(bool bOn);
	FString BarAutoHideReport() const;

	// Verification script (M3).
	TArray<FString> Script;
	int32 ScriptPos = 0;
	double ScriptWaitUntil = 0.0;
	bool bScripted = false;
	FKey PendingRelease;
	bool bShiftHeld = false;

	// Cameras and director (M4).
	bool bUseDirector = true;
	FTrackGeometry Track;
	FVenueScene VenueScene;
	FVenueFacilities VenueFacilities;
	VenueMotion::FDriver VenueWind;
	FVenueScreens VenueScreens;
	FString VenueOverview;
    bool bRoadPhotoIsolate = false;

    // Garage: a paused grid with one car shown at a time and an orbit camera (360 degrees).
    // Display only; the race session behind it is never advanced.
    bool bGarage = false;
    TArray<int32> GarageSlots;       // one slot per entry (road: first slot of each model)
    int32 OnlyCar = INDEX_NONE; // the garage shows one car
    int32 GarageIndex = 0;
    int32 GarageStartIndex = 0;      // -SimAppGarageCar=
    FGaragePhotoCamera GaragePhotoCamera;
    double GarageYaw = 35., GaragePitch = 12., GarageDist = 820.;
    double GarageQaFocus = 62., GarageQaFocal = 35.;
    bool bGarageQaFocus = false, bGarageQaFocal = false;
    bool bGarageQaPitch = false, bGarageQaDistance = false;
    double GarageIdleUntil = 0.;     // wall time until which auto-rotate stays off after a drag
    bool bGarageAuto = true;
    TSharedPtr<SRaceGarageOverlay> GarageOverlay;
    TSharedPtr<SRaceLoadingOverlay> LoadingOverlay;
    int32 LoadingHoldFrames = 0;     // frames the card must be drawn before a blocking load starts
    int32 LoadingShownFrames = 0;    // frames since the garage / drive became playable
    void ShowLoading(const TCHAR* Subtitle);
    void HideLoading();
    void GarageBegin();
    double GarageRestSeconds(int64 Published) const;
    void GarageStep(int32 Delta);
    void GarageCyclePaint();
    TMap<int32, int32> GaragePaintChoices;
    TMap<TWeakObjectPtr<UMaterialInstanceDynamic>, FLinearColor> GarageOriginalPaint;
    void GarageSubject();
    void ShowOnlyCar(int32 Slot);
    void IsolatePhotoCar();
    void GarageResetView();
    void GarageToggleAuto();
    void GarageLook(FVector2D Delta);
    void GarageZoom(float Notches);
    FText GarageTitle() const;
    FText GarageDetail() const;
    
    void GarageAim(float DeltaSeconds);
    // Enter: drive the shown car yourself (a fresh solo session in real time, see docs/test-drive.md).
    bool bTestDrive = false;
    int32 DriveSlot = 0;
    SimPlayerInput DriveInput{};
    bool bDriveAuto = true;
    FVector ChaseFlat = FVector::ForwardVector;
    bool bChaseInit = false;
    FString GarageReloadOptions;
    void BuildGarageSlots();
    void GarageReload(bool bDrive);
    void TickDrive(float DeltaSeconds);
    
    
    
    
    // I: orbit -> driver's seat -> passenger's seat (Road Sport only) -> orbit.
    int32 GarageView = 0;
    double GarageSeatYaw = 0., GarageSeatPitch = 0.;
    void GarageCycleView();
    // L: lit studio room built around the shown car (sun, sky and fog switched off meanwhile).
    bool bGarageStudio = false;
    TWeakObjectPtr<AActor> StudioRoom;
    TArray<TWeakObjectPtr<USceneComponent>> StudioMuted;
    TArray<TWeakObjectPtr<AActor>> StudioHiddenScenery;
    void GarageSetStudio(bool bOn);
    void HideCircuit(UWorld* World);
    void GaragePlaceStudio();
    void KeyScreenshot();
	FVector VenueBaseEye = FVector::ZeroVector;
	double VenueCameraLift = 0.0;
	bool bVenueBaseEye = false;
	bool bVenueSight = false;
	bool bRigSight = true;         // rig choice and tripod lift look along the shot's path (-SimAppNoRigSight = old behaviour)
	FString SightReportPath;       // -SimAppSightReport=: per-frame line of sight of the shot on air
	FString SightReportRows;
	FString SightQueryRows;
	double SightMsTotal = 0.0, SightMsMax = 0.0; // cost of the sight queries at the cuts (-SimAppSightReport)
	int32 SightQueries = 0;
	TArray<FVector> RigLoc;        // UE cm
	TArray<FVector> LowRigLoc;
	FVector BroadcastEye = FVector::ZeroVector;
	mutable TMap<uint64, float> RoadEnvelopeCache; // SightLift: need over the whole road width per rig eye and 10 m station
	double BroadcastSightLift = 0.0; // cm the fixed rig's eye stands above its rig (cut-time lift plus the mast's later rise)
	FRotator BroadcastAim = FRotator::ZeroRotator;
	float BroadcastStartFocal = 35.f;
	RaceCameraStabilizer::FOperator StableCameraOperator;
	FString LiveCameraReportPath;
	FString LiveCameraReportRows;
	int32 LiveCameraSamples = 0;
	bool bLiveCameraCut = false;
	FString BroadcastReportPath;
	FString BroadcastReportRows;
	double BroadcastReportNext = 0.;
	TArray<double> RigS;
	UPROPERTY()
	TObjectPtr<ACineCameraActor> AppCam;
	TUniquePtr<IRaceDirector> Director; // director v1 (v0 was retired 2026-12-13; FRaceDirector remains for rig picking)
	// Director v1 inputs and evidence (docs/director-v1.md).
	TArray<FDirectorIncident> Incidents;
	int64 IncidentScanned = 0;
	double GreenT = -1.0;
	TArray<int32> OffRun;
	TArray<int32> LastIncident; // per car: index into Incidents, INDEX_NONE
	TArray<bool> IncidentOpen;
	TArray<FRaceIncidentNote> IncidentNotes; // for the commentary; append-only, frame order
	TArray<uint8> IncidentNoted;             // per car: what the open incident has already noted
	TMap<int32, int64> ContactNoted;         // common gaps item 3: car pair -> frame of the last touch noted
	uint32 YellowNoted = 0;                  // cars the yellow-flag scan showed as stopped on the frame before
	TArray<FRaceYellowFlags::FHazard> YellowScratch;
	TArray<uint32> LastRunState;
	TArray<int32> SlowRun;
	TArray<int32> RefLastBin;
	struct FRefBin { TArray<double> Samples; int32 Next = 0; int32 Count = 0; double Median = 0.0; };
	static constexpr double RefBinM = 10.0;
	TArray<FRefBin> RefBins;
	int32 RefBinsReady = 0;
	double RefReadyT = -1.0;
	double AirRace = 0.0, AirBattleAvail = 0.0, AirBattle = 0.0, AirLeader = 0.0, AirOnboard = 0.0, AirShotSum = 0.0;
	int32 AirShots = 0, AirPingPong = 0, AirWide = 0, AirWideEarly = 0;
	TArray<double> AirByCar;
	TMap<FString, double> AirStoryEnd;
	TMap<int32, double> AirCarEnd;
	TArray<uint8> IncidentSeen;
	FShot AppliedShot;             // last shot the camera was set up for
	bool bHasAppliedShot = false;
	bool bJumpedSinceDirector = false;
	TArray<FDirectorPass> DirPasses; // parallel to PassCache
	FVector CamLoc = FVector::ZeroVector;
	FRotator CamRot = FRotator::ZeroRotator;
	float CamFocal = 35.f;
	FString DigitBuffer;
	double DigitDeadline = 0.0;
	// Evidence for the acceptance rows: cuts and pass coverage.
	int32 CutsCounted = 0;
	int32 CutsShort = 0;
	double ShortestCutShot = 1e9;
	double LongestShot = 0.0;
	TArray<uint8> PassSeen;        // bit 0 swap window played, 1 seen in it, 2 done window played, 3 seen in it
};
