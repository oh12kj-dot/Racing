#pragma once

#include "CoreMinimal.h"
#include "GenericPlatform/GenericWindow.h"
#include "Widgets/DeclarativeSyntaxSupport.h"
#include "Widgets/SCompoundWidget.h"
#include "RaceSetup.h"

class SButton;

struct FRaceStartActions
{
	FRaceSetup* Setup = nullptr;                  // the race the menu shows and changes; it outlives the menu
	TFunction<void()> Start;
	TFunction<void()> Garage;                     // free 360-degree viewer for the cars of the chosen class
	TFunction<bool(bool)> FeatureRequested;
	TFunction<void(bool, bool)> SetFeature;
	TFunction<void()> EditSetup;                  // the screen with every choice
	TFunction<FString()> Notice;                  // something about the saved setup the viewer has to know
	TFunction<void()> Exit;
	TFunction<void()> Settings;
	TFunction<void()> CycleResolution;
	TFunction<void()> CycleWindowMode;
	TFunction<FText()> DisplayStatus;
	TFunction<void()> NewSeries;                  // forget the saved results
	TFunction<int32(FString&)> SeriesProgress;    // races done, and a line about them
	TFunction<bool()> SeriesNeedsRestart;         // the series under way has other cars
};

class SRaceMenuReturnPrompt : public SCompoundWidget
{
public:
    SLATE_BEGIN_ARGS(SRaceMenuReturnPrompt) {}
    SLATE_END_ARGS()
    void Construct(const FArguments&, TFunction<void(bool)> InChoice);
    bool SupportsKeyboardFocus() const override { return true; }
    FReply OnKeyDown(const FGeometry&, const FKeyEvent& Event) override;
private:
    void Choose(bool bReturn);
    TFunction<void(bool)> Choice;
};

// Garage HUD: the selected car's name and the controls. Never takes input.
class SRaceGarageOverlay : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SRaceGarageOverlay) {}
	SLATE_END_ARGS()
	void Construct(const FArguments&, TFunction<FText()> InTitle, TFunction<FText()> InDetail, FString InHint);
};

// Opaque full-screen loading card shown while the garage / test drive loads.
class SRaceLoadingOverlay : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SRaceLoadingOverlay) {}
	SLATE_END_ARGS()
	void Construct(const FArguments&, FString InSubtitle);
};

class SRaceStartMenu : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SRaceStartMenu) {}
	SLATE_END_ARGS()

	void Construct(const FArguments&, FRaceStartActions InActions);
	virtual bool SupportsKeyboardFocus() const override { return true; }
	virtual FReply OnKeyDown(const FGeometry&, const FKeyEvent& Event) override;
	virtual void Tick(const FGeometry& Geometry, double Now, float Delta) override;

	// Offscreen Shipping smoke: exercise the same input handlers and button callbacks as a user.
	bool RunFeatureInputCheck();
	bool RunInputCheck(uint32 Laps, bool bMouse, bool bRain, bool bDamage, bool bFormula = false, bool bRoad = false);

private:
    FRaceStartActions Actions;
    FRaceSetup& Setup() const { return *Actions.Setup; }
    bool IsClass(uint32 Class) const { return Setup().Class==Class; }

    // What follows from the setup, worked out when it changes.
    FRaceSetup Shown;
    uint32 Reason = 0;
    FString ReasonText, PitText, SummaryText;
    void Refresh();
    TSharedRef<SWidget> MakeFeaturePanel();
    FString WarningText() const;

    TSharedPtr<SButton> GT3Choice, FormulaChoice, RoadChoice, PersonaChoice, PenaltyChoice;
    TSharedPtr<SButton> SprintChoice, FeatureChoice, RainChoice, DamageChoice, StartChoice, GarageChoice, SetupChoice;
    FReply SetClass(uint32 Class);
    FReply SetLaps(uint32 Laps);
    FReply SetWeather(bool bRain);
    FReply ToggleDamage();
    bool bConfirmNewSeries = false, bSeriesNeedsRestart = false, bConfirmRestart = false;
    int32 SeriesRaces = 0;
    FString SeriesText;
    FReply SetSeries(bool bOn);
    FReply StartNewSeries();
    FReply StartSelected();
    FReply OpenGarage();
    FReply OpenSetup();
};
