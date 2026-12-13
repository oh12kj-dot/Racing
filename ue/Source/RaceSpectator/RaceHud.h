#pragma once

#include "CoreMinimal.h"
#include "RaceAudio.h"
#include "GenericPlatform/GenericWindow.h"
#include "Widgets/DeclarativeSyntaxSupport.h"
#include "Widgets/SCompoundWidget.h"

/** One timing-tower line, already formatted (the game mode fills it from the recorded frame). */
struct FTowerRow
{
	FString Pos;
	FString Num;
	FString Gap;
	FString Interval;
	FString State; // "", "PIT", "DNF", "FIN"
	FString Lap;
	FString SpeedKmh;
	int32 Car = INDEX_NONE;
	bool bFocus = false;
};

/** Everything the HUD shows. Owned by the game mode, rewritten every frame on the game thread. */
struct FHudModel
{
	static constexpr int32 MaxRows = 24;

	FString Header;        // "LAP 3 / 5", "FINAL RESULT"
	FString Banner;        // centre-top replay notice, empty = hidden
    FString RacePhase;     // recorded grid/green/finish context, empty = hidden
    int32 RedLights = 0;
    FString Yellow;        // local yellow flags shown by the marshals, e.g. "YELLOW   POST 4", empty = none
    FString StoryLabel;    // a current auto-director battle or pit-rejoin
    FString StoryDrivers;
    FString StoryMetric;
    FRaceSubtitleText Subtitle;
	TArray<FTowerRow> Rows; // sized MaxRows; NumRows are shown
	int32 NumRows = 0;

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
	bool bShowHelp = false; // controls panel, toggled by the HELP button or H
	TArray<FLinearColor> CarColors; // per car id: livery body colour (tower swatch); empty = none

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
    TFunction<void()> ToggleSettings;
    TFunction<void()> OpenStartMenu;
	TFunction<void(FIntPoint, bool)> DisplayResolution;
	TFunction<void(EWindowMode::Type)> DisplayWindowMode;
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


private:
	TSharedRef<SWidget> MakeTower();
	TSharedRef<SWidget> MakeBar();
	TSharedRef<SWidget> MakeHelp();
	TSharedRef<SWidget> MakeButton(const FString& Label, TFunction<void()> OnClick, TAttribute<FSlateColor> Color);

	TSharedPtr<FHudModel> Model;
	TSharedPtr<FHudActions> Actions;
};
