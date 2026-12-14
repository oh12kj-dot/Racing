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
	TFunction<void()> Road;
	TFunction<void(bool)> Weather;
	TFunction<void(bool)> ContactDamage;
	TFunction<void()> Exit;
	TFunction<void()> Settings;
	TFunction<void()> CycleResolution;
	TFunction<void()> CycleWindowMode;
	TFunction<void(FIntPoint, bool)> SelectResolution;
	TFunction<void(EWindowMode::Type)> SelectWindowMode;
	TFunction<FText()> DisplayStatus;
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
	TSharedRef<SButton> MakeRaceCard(uint32 Laps, const TCHAR* Title, const TCHAR* Rule,
		const TCHAR* Extra, const FLinearColor& Accent);
	FRaceStartActions Actions;
	TSharedPtr<SButton> FormulaRace, FormulaFeature, RoadRace;
	TSharedPtr<SButton> ShortRace;
	TSharedPtr<SButton> FeatureRace;
	TSharedPtr<SButton> RainChoice;
    TSharedPtr<SButton> DamageChoice;
    bool bDamageSelected = false;
    FReply ToggleDamage();
    bool bRainSelected = false;
	FReply SetWeather(bool bRain);
};
