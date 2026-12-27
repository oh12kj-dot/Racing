#pragma once

#include "CoreMinimal.h"
#include "Widgets/SCompoundWidget.h"

class SButton;
class SSlider;
class SHorizontalBox;

/** One entry per SIMAPP_PANEL_ row of SimAppOptionTable.inl, in the order of the screen. */
enum class ERaceSetting : uint8
{
#define SIMAPP_PANEL_CHOICE(Id, Group, Gap, Label, bMark, Saved) Id,
#define SIMAPP_PANEL_TOGGLE(Id, Group, Gap, Name, Key, Hint, Saved) Id,
#define SIMAPP_PANEL_SLIDER(Id, Group, Gap, Name, Max, Standard, Saved) Id,
#define SIMAPP_PANEL_SWITCH(Member, Group, Gap, Name) Option_##Member,
#define SIMAPP_PANEL_FEATURE(Member, Group, Gap, Name) Option_##Member,
#define SIMAPP_PANEL_NUMBER(Member, Group, Gap, Name, Min, Max, Step) Option_##Member,
#include "SimAppOptionTable.inl"
	Count
};

/** The passenger view's sway until the viewer changes it, and what the reset button puts back. */
constexpr float StandardCabinMotion = .65f;

/** What the screen shows and changes. The owner answers for every row except the marked start options. */
struct FRaceSettingsActions
{
	TFunction<int32(ERaceSetting)> Choice;         // which button of a CHOICE row is on
	TFunction<void(ERaceSetting, int32)> Choose;
	TFunction<bool(ERaceSetting)> Enabled;         // a TOGGLE row is on
	TFunction<void(ERaceSetting)> Toggle;
	TFunction<float(ERaceSetting)> Level;          // the value of a SLIDER row
	TFunction<void(ERaceSetting, float)> SetLevel;
	TFunction<bool()> HdrAvailable;
	TFunction<FText()> DisplayStatus;
	TFunction<void()> Flush;
	TFunction<void()> Close;
};

/** The settings screen (F8). Its rows come from SimAppOptionTable.inl: to add a row, add it there. */
class SRaceSettings : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SRaceSettings) {}
	SLATE_END_ARGS()

	void Construct(const FArguments&, FRaceSettingsActions InActions);
	bool SupportsKeyboardFocus() const override { return true; }
	FReply OnKeyDown(const FGeometry&, const FKeyEvent&) override;
	/** Automation only: clicks through the rows as a player would and leaves a known profile behind. */
	bool RunWriteCheck();

private:
	struct FRow;
	static const TArray<FRow>& Rows();
	TSharedRef<SWidget> MakeRows();
	TSharedRef<SWidget> MakeFooter();
	void AddChoice(const FRow& Row, SHorizontalBox& Line);
	void AddToggle(const FRow& Row, SHorizontalBox& Line);
	void AddSlider(const FRow& Row, SHorizontalBox& Line);

	FRaceSettingsActions Actions;
	TMap<ERaceSetting, TArray<TSharedPtr<SButton>>> Buttons;
	TMap<ERaceSetting, TSharedPtr<SSlider>> Sliders;
};
