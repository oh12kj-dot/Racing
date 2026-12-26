#pragma once

#include "CoreMinimal.h"
#include "GenericPlatform/GenericWindow.h"
#include "Widgets/DeclarativeSyntaxSupport.h"
#include "Widgets/SCompoundWidget.h"

class SButton;

struct FRaceStartActions
{
	TFunction<void(uint32)> Start;
	TFunction<void(uint32)> Formula;
	TFunction<void(uint32)> Road;
	TFunction<void(int32)> Garage; // 0 GT3, 1 Formula AX-26, 2 Road Sport: free 360-degree car viewer
	TFunction<void(bool)> Weather;
	TFunction<void(bool)> ContactDamage;
	TFunction<void()> Exit;
	TFunction<void()> Settings;
	TFunction<void()> CycleResolution;
	TFunction<void()> CycleWindowMode;
	TFunction<void(FIntPoint, bool)> SelectResolution;
	TFunction<void(EWindowMode::Type)> SelectWindowMode;
	TFunction<FText()> DisplayStatus;
	TFunction<void(bool)> Series;                 // races on their own, or a series of five
	TFunction<void()> NewSeries;                  // forget the saved results
	TFunction<int32(FString&)> SeriesProgress;    // races done, and a line about them
	bool bSeries = false;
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

	// Offscreen Shipping smoke: exercise the same input handlers and button callbacks as a user.
	bool RunInputCheck(uint32 Laps, bool bMouse, bool bRain, bool bDamage, bool bFormula = false, bool bRoad = false);

private:
    enum class ERaceClass : uint8 { GT3, Formula, Road };
    FRaceStartActions Actions;
    ERaceClass SelectedClass = ERaceClass::GT3;
    uint32 SelectedLaps = 5;
    bool bRainSelected = false;
    bool bDamageSelected = false;

    TSharedPtr<SButton> GT3Choice, FormulaChoice, RoadChoice;
    TSharedPtr<SButton> SprintChoice, FeatureChoice, RainChoice, DamageChoice, StartChoice, GarageChoice;
    FReply SetClass(ERaceClass RaceClass);
    FReply SetLaps(uint32 Laps);
    FReply SetWeather(bool bRain);
    FReply ToggleDamage();
    bool bSeriesSelected = false, bConfirmNewSeries = false;
    int32 SeriesRaces = 0;
    FString SeriesText;
    FReply SetSeries(bool bOn);
    FReply StartNewSeries();
    void ReadSeries();
    FReply StartSelected();
    FReply OpenGarage();
};
