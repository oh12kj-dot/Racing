#pragma once

#include "CoreMinimal.h"
#include "RaceCarPanel.h"
#include "Styling/SlateBrush.h"
#include "RaceAudio.h"
#include "GenericPlatform/GenericWindow.h"
#include "Framework/Application/IInputProcessor.h"
#include "Widgets/DeclarativeSyntaxSupport.h"
#include "Widgets/SCompoundWidget.h"

class UTextureRenderTarget2D;

/** One timing-tower line, already formatted (the game mode fills it from the recorded frame). */
struct FTowerRow
{
	FString Pos;
	FString Num;
	FString Gap;
	FString Interval;
	FString State; // "", "PIT", "DNF", "FIN"
	FString Lap;
	FString LapTime; // last completed lap ("1:23.4") or "-"
	FString SpeedKmh;
	FString CompoundMark, StopCount; // strategy-only, from shown frame
	FLinearColor CompoundColor = FLinearColor::White;
    FString Penalty; // localized marks; independent of PIT/DNF/FIN
    FString OriginalResult; // original finish place and seconds, official result only
	int32 Car = INDEX_NONE;
	bool bFocus = false;
	int32 PosDelta = 0;  // places gained (+) or lost (-) in the last five seconds
	bool bClose = false; // within a second of the car ahead on the same lap
	int32 Ahead = INDEX_NONE;      // the car that Interval is measured to
	int32 Class = INDEX_NONE;      // with two classes: ERaceClass
	int32 ClassPos = 0;            // and the place in it
};

/** One line of the series standings. */
struct FSeriesRow { FString Pos, Name, Points, Won; };

namespace RaceTower
{
	/** The class filter after `Now`: all of them (INDEX_NONE), then each of `Present`, then all again. */
	inline int32 NextClass(TConstArrayView<int32> Present, int32 Now)
	{
		const int32 Next = Present.IndexOfByKey(Now) + 1;
		return Present.IsValidIndex(Next) ? Present[Next] : INDEX_NONE;
	}
}

/** Everything the HUD shows. Owned by the game mode, rewritten every frame on the game thread. */
struct FHudModel
{
	static constexpr int32 MaxRows = 24;

	FString Header;        // "LAP 3 / 5", "FINAL RESULT"
	bool bShowStrategy = false;
	FString PitWindows[3]; // one per class, shown class leader's published window state
	FString Banner;        // centre-top replay notice, empty = hidden
    FString RacePhase;     // recorded grid/green/finish context, empty = hidden
    int32 RedLights = 0;
    FString Yellow;        // local yellow flags shown by the marshals, e.g. "YELLOW   POST 4", empty = none
    FString StoryLabel;    // a current auto-director battle or pit-rejoin
    FString StoryDrivers;
    FString StoryMetric;
    FRaceSubtitleText Subtitle;
    FRaceSubtitleText PenaltyBanner, PenaltyReplaySubtitle;
    bool bShowPenaltyColumn=false;
    FString PenaltyColumnTitle;
	TArray<FTowerRow> Rows; // sized MaxRows; NumRows are shown
	int32 NumRows = 0;
	// The compact tower shows the top ten and the cars around the one on screen.
	bool bTowerExpanded = false;
	int32 ShownRow = INDEX_NONE;
	static constexpr int32 TopRows = 10;
	// Mixed classes in the race: every row carries its class, and the tower can show one of them alone.
	bool bTwoClasses = false;
	int32 NumClasses = 0; // of a mixed race
	int32 OnlyClass = INDEX_NONE;
	bool RowListed(int32 I) const { return I >= 0 && I < NumRows && (OnlyClass == INDEX_NONE || Rows[I].Class == OnlyClass); }
	// The row's place among the listed ones, from 0.
	int32 RowRank(int32 I) const { return OnlyClass == INDEX_NONE ? I : Rows[I].ClassPos - 1; }
	bool RankVisible(int32 Rank) const
	{
		return bTowerExpanded || Rank < TopRows || (RowListed(ShownRow) && FMath::Abs(Rank - RowRank(ShownRow)) <= 1);
	}
	bool RowVisible(int32 I) const { return RowListed(I) && RankVisible(RowRank(I)); }
	// True on the first row of the window below the top ten when cars are left out above it.
	bool GapAbove(int32 I) const
	{
		return !bTowerExpanded && RowVisible(I) && RowRank(I) > TopRows && !RankVisible(RowRank(I) - 1);
	}
	int32 NumListed() const
	{
		int32 N = 0;
		for (int32 I = 0; I < NumRows; ++I) { N += RowListed(I); }
		return N;
	}

	// The series standings, before and after a race; an empty title hides them.
	FString SeriesTitle;
	TArray<FSeriesRow> SeriesRows;

	FString TimeText;      // "03:12.4 / 05:40.0"
	FString StateText;     // "LIVE", "PAUSED", "WAITING", "x2"
	float SeekFraction = 0.f; // play time / computed edge
	float Speed = 1.f;
	bool bPaused = false;
	bool bAtLive = false;
    bool bLightRain = false;
    bool bRaceMuted = false;
    bool bRadioEnabled = true;
    bool bCommentaryEnabled = true;
	bool bCockpitLook = false;
	bool bCockpitMouseCaptured = false;
	FIntPoint DisplaySize=FIntPoint::ZeroValue;
	FIntPoint DisplayPreset=FIntPoint::ZeroValue;
	FIntPoint DisplayRenderSize=FIntPoint::ZeroValue;
	EWindowMode::Type DisplayMode=EWindowMode::Windowed;
	bool bUpscaled4K = false;
	bool bShowRaceHud = true;
	bool bShowBoard = true; // actual effective timing tower visibility
    bool bShowControls = true; // defer to the physical instruments while looking around
	float ControlsOpacity = 1.f; // playback bar fade (auto-hide); the bar is collapsed at 0
	bool bShowHelp = false; // controls panel, toggled by the HELP button or H
	TArray<FLinearColor> CarColors; // per car id: livery body colour (tower swatch); empty = none

	// Incident ticker (latest facts at the shown time, race-time based so seeks stay consistent).
	FString TickerText;

	// Focus-car panel: lap/sector times, consumables and telemetry (filled per frame).
	bool bPanelVisible = false;

	// The car panel under the tower.
	FCarPanelData Car;

	// Track map: normalized [0,1] centreline and per-car dots (index = car id, negative = hidden).
	bool bMapVisible = false;
	TArray<FVector2D> MapLine;
	TArray<FVector2D> MapCars;
	int32 MapFocusCar = INDEX_NONE;

	// Picture-in-picture onboard capture.
	bool bPipVisible = false;
	FString PipLabel;
	TWeakObjectPtr<UTextureRenderTarget2D> PipTarget;

	// Free camera (key X): hint line only (right-drag look needs no capture state).
	bool bFreeCam = false;

	FHudModel() { Rows.SetNum(MaxRows); }
};

/** What the HUD buttons call. Bound by the game mode to the same functions the keys use. */
struct FHudActions
{
	TFunction<void()> TogglePause;
	TFunction<void(float)> SetSpeed;
	TFunction<void(double)> Skip;      // seconds, negative = back
	TFunction<void(float)> SeekFraction;
	TFunction<void()> GoLive;
	TFunction<void()> NextPass;
	TFunction<void(int32)> SelectCar; // car id, from a click on a tower row
	TFunction<void()> ToggleHelp;
	TFunction<void()> ToggleBoard;
	TFunction<void()> ToggleTower; // compact / all cars
	TFunction<void()> NextClass;   // both classes / one / the other
    TFunction<void()> ToggleSettings;
    TFunction<void()> OpenStartMenu;
	TFunction<void(FIntPoint, bool)> DisplayResolution;
	TFunction<void(EWindowMode::Type)> DisplayWindowMode;
};

/** Shared between the Slate input watcher and the game mode's auto-hide timer (game thread only). */
struct FHudActivity
{
	double LastAt = 0.0;   // FPlatformTime::Seconds() of the last pointer or key use
	bool bFreeCam = false; // free-camera keys and the wheel steer the camera, not the controls
	void Touch();
};

/**
 * Records real pointer and key activity so the playback bar can come back. It sees
 * input before the widgets do and never consumes any of it.
 */
class FHudActivityWatcher : public IInputProcessor
{
public:
	explicit FHudActivityWatcher(TSharedRef<FHudActivity> InState) : State(InState) {}
	virtual void Tick(const float, FSlateApplication&, TSharedRef<ICursor>) override {}
	virtual bool HandleKeyDownEvent(FSlateApplication&, const FKeyEvent& Event) override;
	virtual bool HandleMouseMoveEvent(FSlateApplication&, const FPointerEvent& Event) override;
	virtual bool HandleMouseButtonDownEvent(FSlateApplication&, const FPointerEvent& Event) override;
	virtual bool HandleMouseWheelOrGestureEvent(FSlateApplication&, const FPointerEvent& Event, const FPointerEvent*) override;
	virtual const TCHAR* GetDebugName() const override { return TEXT("RaceHudActivity"); }
private:
	TSharedRef<FHudActivity> State;
};

/**
 * APP1 M3 overlay: timing tower (top left), banner (top centre) and playback bar (bottom).
 * It only reads FHudModel and forwards clicks to FHudActions; it never touches the recording.
 */
class SRaceHud : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SRaceHud) {}
	SLATE_END_ARGS()

	void Construct(const FArguments& InArgs, TSharedRef<FHudModel> InModel, TSharedRef<FHudActions> InActions);

	FString RightRailReport() const;

	/** True while the pointer is over the playback bar (auto-hide keeps the bar up then). */
	bool IsBarHovered() const;
	FString BarReport() const;

private:
	TSharedRef<SWidget> MakeTower();
	TSharedRef<SWidget> MakeRightRail();
	void AddTowerHeading(TSharedRef<class SVerticalBox> Box);
	TAttribute<EVisibility> TwoClasses() const;
	TSharedRef<SWidget> MakeClassChip(int32 Row);
	TSharedRef<SWidget> MakeClassBar();
	TSharedRef<SWidget> MakeBar();
	TSharedRef<SWidget> MakeHelp();
	TSharedRef<SWidget> MakeStandings();
	TSharedRef<SWidget> MakeButton(const FString& Label, TFunction<void()> OnClick, TAttribute<FSlateColor> Color);

	TSharedPtr<FHudModel> Model;
	TSharedPtr<FHudActions> Actions;

	// PiP image brush, re-pointed at the capture target when the model changes it.
	TSharedPtr<class SBorder> MapCard, PipCard, BarCard;
	FSlateBrush PipBrush;
	TWeakObjectPtr<UTextureRenderTarget2D> PipBrushTarget;
};
