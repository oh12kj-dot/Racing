#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "RaceHud.h"
#include "SimRecording.h"

/** Fills the race screen every frame; the control bar that hides itself. */
class FRaceHudDesk : public FRacePart
{
public:
	explicit FRaceHudDesk(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void StartControlsBar();
	void RemoveHud();
	void UpdateHud();
	void FillControls(FHudModel& M) const;
	FString ReplayBanner() const;
	void FillRowTimes(FHudModel& M, const FSimFrame& F, int64 FrameIdx, int32 Row) const;
	void FillRowMoves(FHudModel& M, const FSimFrame& F, int64 FrameIdx, int32 Row, bool bNoTiming) const;
	void FillMap(FHudModel& M, const FSimFrame& F) const;
	void FillTicker(FHudModel& M) const;
	void FillPanel(FHudModel& M, const FSimFrame& F, int64 FrameIdx) const;
	void FillCarPanel(FHudModel& M, int64 FrameIdx, int32 Car, int32 Index) const;
	float LimiterRpm(int32 Car) const;
	int32 FillTower(int64 FrameIdx, FHudModel& M) const;
	/** Two classes: every row's class and its place there. After the flag the rows are put in race order first. */
	void PlaceClasses(int64 FrameIdx, bool bFinal, TArrayView<FTowerRow> Rows) const;
	void UpdateVenueScreens(double PictureSeconds);
	void UpdateBroadcastHud(FHudModel& Model, int64 Frame, const FSimFrame& F, bool bFinal);
	void DrawTrackMap();
	void ToggleRaceHud();
	bool PlaybackBarVisible() const;
	void ToggleHelp();
	void ToggleBoard();
	void ToggleTower();
	void NextClass();
	void TickControlsAutoHide();
	bool ControlsShown() const;
	void NoteHudActivity();
	void SetControlsAutoHide(bool bOn);
	FString BarAutoHideReport() const;

	// Track map: centreline normalized to [0,1]^2 once the track is loaded.
	TArray<FVector2D> MapLinePts;
	double MapMinX = 0.0, MapMinZ = 0.0, MapInvX = 0.0, MapInvZ = 0.0;
	bool bMapReady = false;
	TSharedRef<FHudActions> HudActions = MakeShared<FHudActions>();
	bool bShowRaceInfoDuringCleanView = false;
	// Playback bar auto-hide (live comparison item 7): fades after ControlsIdleSeconds without
	// pointer/key use; never while paused, waiting, a panel is open or the pointer is on the bar.
	bool bControlsAutoHide = true;      // effective switch (settings; scripted runs default to off)
	double ControlsIdleSeconds = 4.0;   // -SimAppBarIdle= overrides (verification)
	double ControlsTickAt = 0.0;
	bool bControlsEligiblePrev = true;
	int32 ControlsLoggedState = -1;      // -SimAppBarLog=: last logged state (0 hidden, 1 shown)
	TSharedRef<FHudActivity> HudActivity = MakeShared<FHudActivity>();
	TSharedPtr<FHudActivityWatcher> HudActivityWatcher;
};
