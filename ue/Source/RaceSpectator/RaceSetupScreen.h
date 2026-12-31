#pragma once
#include "CoreMinimal.h"
#include "RaceSetup.h"
#include "Widgets/SCompoundWidget.h"

class SBox;
class SButton;
class SEditableTextBox;
class SHorizontalBox;
class SVerticalBox;
class SScrollBox;

/** What the screen changes, and who keeps the saved setups. */
struct FRaceSetupActions
{
	FRaceSetup* Setup = nullptr; // changed in place; it outlives the screen
	TFunction<const TOptional<FRaceSetupFile::FSlot>&(int32)> Kept;
	TFunction<void(int32, const FString&)> Keep, Rename;
	TFunction<void(int32)> Take, Forget;
	TFunction<FString()> Notice;
	TFunction<void()> Start, Close, NewSeries;
	TFunction<bool(bool)> FeatureRequested;
	TFunction<void(bool, bool)> SetFeature;
	TFunction<int32(FString&)> SeriesProgress;
	TFunction<bool()> SeriesNeedsRestart; // the points of an incompatible series must be kept aside
};

/** Every choice about the next race. Its rows come from RaceSetupTable.inl. */
class SRaceSetupScreen : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SRaceSetupScreen) {}
	SLATE_END_ARGS()

	void Construct(const FArguments&, FRaceSetupActions InActions);
	virtual bool SupportsKeyboardFocus() const override { return true; }
	virtual FReply OnKeyDown(const FGeometry&, const FKeyEvent& Event) override;
	virtual void Tick(const FGeometry& Geometry, double Now, float Delta) override;

	/** Automation only: presses keys and buttons as a viewer would. Empty: everything did what it should. */
	FString RunCheck();
	bool RunFeatureInputCheck();
	bool RunShowRulesCheck();
	bool RunStartInputCheck(uint32 Laps, bool bMouse, bool bRain, bool bDamage, uint32 Class);
	bool RunInvalidStartCheck();

private:
	enum class EKind : uint8 { Choice, Stepper, Counts, Toggle, Feature, SeriesAction, Text, Slot, Reset, Back, Start };
	struct FRow;
	static TConstArrayView<FRow> Rows();
	/** A place the keyboard can stand on. Item: the model of a count, or the slot. */
	struct FStop { EKind Kind; int32 Row; int32 Item; };
	/** What follows from the setup for a row, worked out when the setup changes. */
	struct FState { TArray<uint32> Reasons; FString Note; bool bWarning = false; };
	enum ESlotAction : int32 { Load, Save, Rename, Delete, SlotActions };

	FRaceSetup& Setup() const { return *Actions.Setup; }
	void Change(TFunctionRef<void(FRaceSetup&)> Edit);
	void Refresh();
	bool IsDark(int32 Row, int32 Value) const { return States[Row].Reasons.IsValidIndex(Value) && States[Row].Reasons[Value] != 0; }
	uint32 WhyNot(const FRaceSetup& Next) const;
	bool IsShown(const FRow& Row) const;
	bool IsOffered(const FRow& Row, int32 Value) const;
	int32 RowSet() const { return (int32(Setup().Class) * 3 + (Setup().Class == FRaceSetup::Mixed ? int32(Setup().Mix) : 0)) * 2 + (Setup().LineUp == FRaceSetup::ByModel ? 1 : 0); }

	void Choose(int32 Row, uint32 Value);
	void Step(int32 Row, int32 By);
	/** 0 for a row of the class before, which stands until the next Tick. */
	int32 CarsOf(int32 Model) const { return Model < Setup().NumModels() ? Setup().Count(Model) : 0; }
	void StepCount(int32 Model, int32 By);
	void SetSeedFixed(bool bFixed);
	void ActOnSlot(int32 Slot, int32 Action);
	bool CanActOnSlot(int32 Slot, int32 Action) const;
	void StepStop(const FStop& Stop, int32 By);
	void PressStop(const FStop& Stop);
	void ResetAll();
	void StartSelected();
	void ChooseFeature(const FRow& Row, bool bOn);
	void StartNewSeries();
	void ScrollSelected();
	void ShowSavedSetups();
	bool IsTyping() const;
	void StopTyping(bool bKeepText);

	TSharedRef<SWidget> MakeRows();
	TSharedRef<SWidget> MakeCounts(int32 Row);
	TSharedRef<SWidget> MakeSlot(int32 Slot);
	TSharedRef<SWidget> MakeFooter();
	void AddControls(int32 Row, SHorizontalBox& Line);
	/** Content with the mark of the row the keyboard is on. */
	TSharedRef<SWidget> MakeStop(EKind Kind, int32 Row, int32 Item, TSharedRef<SWidget> Content);
	bool IsOn(EKind Kind, int32 Row, int32 Item) const;
	TSharedRef<SButton> Button(const FString& Id, TFunction<FString()> Text, TFunction<bool()> On, TFunction<bool()> Usable, TFunction<void()> Click);

	FRaceSetupActions Actions;
	FRaceSetup Shown;
	uint32 Reason = 0;
	FString SummaryText, WarningText, PassingNote, SeriesText;
	int32 SeriesRaces = 0;
	TArray<FState> States;
	TArray<FStop> Stops;
	TArray<TSharedPtr<SWidget>> StopWidgets;
	TSharedPtr<SScrollBox> ScrollArea;
	int32 Stop = 0, Built = INDEX_NONE;
	int32 SlotAction = Load, AskedSlot = INDEX_NONE, AskedAction = INDEX_NONE, RenamedSlot = INDEX_NONE;
	TSharedPtr<SBox> RowBox;
	TSharedPtr<SEditableTextBox> SeedBox, NameBoxes[FRaceSetupFile::SlotCount];
	struct FButton { TSharedPtr<SButton> Widget; TFunction<bool()> Usable; };
	TMap<FString, FButton> Buttons; // by what they are, for RunCheck
	bool bDropText = false, bConfirmRestart = false, bConfirmNewSeries = false;
};
