#pragma once

#include "CoreMinimal.h"
#include "GenericPlatform/GenericWindow.h"
#include "Widgets/DeclarativeSyntaxSupport.h"
#include "Widgets/SCompoundWidget.h"
#include "RaceSetup.h"

class SButton;
class SScrollBox;

struct FRaceStartActions
{
	FRaceSetup* Setup = nullptr;                  // the race the menu shows and changes; it outlives the menu
	TFunction<void()> Garage;                     // independent 360-degree vehicle catalogue
	TFunction<void()> EditSetup;                  // the screen with every choice
	TFunction<FString()> Notice;                  // something about the saved setup the viewer has to know
	TFunction<void()> Exit;
	TFunction<void()> Settings;
	TFunction<void()> CycleResolution;
	TFunction<void()> CycleWindowMode;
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

/** The garage owns this state and actions; the widget only presents it. */
struct FRaceGarageActions
{
    bool bBrowse = false; // test drive retains the read-only driving HUD
    uint32 Class = FRaceSetup::GT3;
    TArray<FText> Entries;
    TFunction<int32()> Selected;
    TFunction<void(int32)> Select;
    TFunction<void(uint32)> ChooseClass;
    TFunction<void()> Back, TestDrive, Paint, View, Studio, Auto, Reset, Settings;
};

// Garage catalog and 360-degree controls. Only the actual panels intercept mouse input.
class SRaceGarageOverlay : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SRaceGarageOverlay) {}
	SLATE_END_ARGS()
	void Construct(const FArguments&, TFunction<FText()> InTitle, TFunction<FText()> InDetail, FString InHint, FRaceGarageActions InActions);
	void Tick(const FGeometry&, double Now, float Delta) override;
	bool RunSelectCheck(int32 Index);
	bool RunClassCheck(uint32 Class);
	bool RunBackCheck();
	bool RunDriveCheck();
private:
	TSharedRef<SWidget> MakeCatalog();
	TSharedRef<SWidget> MakeGarageControls();
	static bool Click(const TSharedPtr<SButton>& Button);
	FRaceGarageActions Actions;
	TSharedPtr<SScrollBox> VehicleList;
	TArray<TSharedPtr<SButton>> VehicleChoices;
	TSharedPtr<SButton> ClassChoices[3], BackChoice, DriveChoice;
	int32 LastSelected = INDEX_NONE;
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
	bool RunOpenSetupCheck(bool bMouse);
	bool RunOpenGarageCheck();

private:
    FRaceStartActions Actions;
    FRaceSetup& Setup() const { return *Actions.Setup; }

    // What follows from the setup, worked out when it changes.
    FRaceSetup Shown;
    uint32 Reason = 0;
    FString ReasonText, PitText, SummaryText;
    void Refresh();
    FString WarningText() const;

    TSharedPtr<SButton> GarageChoice, SetupChoice;
    FReply OpenGarage();
    FReply OpenSetup();
};
