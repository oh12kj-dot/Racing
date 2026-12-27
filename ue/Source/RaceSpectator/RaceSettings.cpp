#include "RaceSettings.h"
#include "SimAppOptions.h"
#include "RaceAudio.h"
#include "RaceDisplayPresets.h"
#include "RaceHdrOutput.h"

#include "Brushes/SlateColorBrush.h"
#include "Framework/Application/SlateApplication.h"
#include "Input/Events.h"
#include "InputCoreTypes.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Input/SSlider.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScaleBox.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/Text/STextBlock.h"

namespace
{
	const FLinearColor Paper(.94f, .96f, .98f), Muted(.65f, .73f, .80f), Lime(.68f, .97f, .43f);
	const FLinearColor Idle(.125f, .17f, .22f), Active(.22f, .38f, .19f);
	const FSlateColorBrush Shade(FLinearColor(.014f, .022f, .035f, .92f));
	const FSlateColorBrush Card(FLinearColor(.045f, .067f, .09f));

	enum class EGroup : uint8
	{
#define SIMAPP_PANEL_GROUP(Id, Name, Above, Below) Id,
#include "SimAppOptionTable.inl"
	};

	struct FGroup
	{
		const TCHAR* Name;
		float Above, Below;
	};
	const FGroup Groups[] = {
#define SIMAPP_PANEL_GROUP(Id, Name, Above, Below) {TEXT(Name), Above, Below},
#include "SimAppOptionTable.inl"
	};

	enum class EKind : uint8 { Choice, Toggle, Slider, OptionSwitch, OptionFeature, OptionNumber };

	TSharedRef<STextBlock> Label(const TCHAR* Text, int32 Size, FLinearColor Color, bool bBold = false)
	{
		return SNew(STextBlock).Text(FText::FromString(Text)).ColorAndOpacity(Color)
			.Font(FCoreStyle::GetDefaultFontStyle(bBold ? "Bold" : "Regular", Size));
	}

	TSharedRef<SButton> TextButton(float PadX, TFunction<FString()> Text, TFunction<bool()> On, TFunction<bool()> Usable, TFunction<void()> Click)
	{
		return SNew(SButton)
			.ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(PadX, 7))
			.IsEnabled_Lambda([Usable = MoveTemp(Usable)]() { return Usable(); })
			.ButtonColorAndOpacity_Lambda([On = MoveTemp(On)]() { return FSlateColor(On() ? Active : Idle); })
			.OnClicked_Lambda([Click = MoveTemp(Click)]() { Click(); return FReply::Handled(); })
			[
				SNew(STextBlock).Text_Lambda([Text = MoveTemp(Text)]() { return FText::FromString(Text()); })
				.Font(FCoreStyle::GetDefaultFontStyle("Bold", 13)).ColorAndOpacity(Paper)
			];
	}

	TArray<FString> ChoiceNames(ERaceSetting Id)
	{
		TArray<FString> Out;
		switch (Id)
		{
		case ERaceSetting::Resolution:
			for (const auto& P : RaceDisplayPresets::Table) { Out.Add(P.SettingsLabel); }
			break;
		case ERaceSetting::Window:
			Out = {TEXT("ウィンドウ"), TEXT("ボーダーレス"), TEXT("フルスクリーン")};
			break;
		case ERaceSetting::HdrPaperWhite:
			for (int32 I = 0; I < 3; ++I) { Out.Add(FString::Printf(TEXT("%d nit"), FMath::RoundToInt(RaceHdrOutput::PaperWhiteValue(I)))); }
			break;
		default: break;
		}
		return Out;
	}

	bool NeedsHdr(ERaceSetting Id) { return Id == ERaceSetting::Hdr || Id == ERaceSetting::HdrPaperWhite; }
}

struct SRaceSettings::FRow
{
	ERaceSetting Id;
	EKind Kind;
	EGroup Group;
	float Gap; // above the line this row starts; below 0 the row shares the line of the row before it
	const TCHAR* Name;
	const TCHAR* Key;
	const TCHAR* Hint;
	const TCHAR* Saved; // "Section/Key" in GameUserSettings.ini; for a marked start option its member name
	float Min, Max, Step;
	bool bFlag;         // Choice: mark the chosen button with a dot
	float Standard = 0.f; // Slider: where the reset button puts it
};

const TArray<SRaceSettings::FRow>& SRaceSettings::Rows()
{
	static const TArray<FRow> Table = {
#define SIMAPP_PANEL_CHOICE(Id, Group, Gap, Label, bMark, Saved) {ERaceSetting::Id, EKind::Choice, EGroup::Group, Gap, TEXT(Label), TEXT(""), TEXT(""), TEXT(Saved), 0.f, 0.f, 0.f, bMark},
#define SIMAPP_PANEL_TOGGLE(Id, Group, Gap, Name, Key, Hint, Saved) {ERaceSetting::Id, EKind::Toggle, EGroup::Group, Gap, TEXT(Name), TEXT(Key), TEXT(Hint), TEXT(Saved), 0.f, 0.f, 0.f, false},
#define SIMAPP_PANEL_SLIDER(Id, Group, Gap, Name, Max, Standard, Saved) {ERaceSetting::Id, EKind::Slider, EGroup::Group, Gap, TEXT(Name), TEXT(""), TEXT(""), TEXT(Saved), 0.f, Max, .01f, false, Standard},
#define SIMAPP_PANEL_SWITCH(Member, Group, Gap, Name) {ERaceSetting::Option_##Member, EKind::OptionSwitch, EGroup::Group, Gap, TEXT(Name), TEXT(""), TEXT("次の起動から"), TEXT(#Member), 0.f, 0.f, 0.f, false},
#define SIMAPP_PANEL_FEATURE(Member, Group, Gap, Name) {ERaceSetting::Option_##Member, EKind::OptionFeature, EGroup::Group, Gap, TEXT(Name), TEXT(""), TEXT("次の起動から"), TEXT(#Member), 0.f, 0.f, 0.f, false},
#define SIMAPP_PANEL_NUMBER(Member, Group, Gap, Name, Min, Max, Step) {ERaceSetting::Option_##Member, EKind::OptionNumber, EGroup::Group, Gap, TEXT(Name), TEXT(""), TEXT("次の起動から"), TEXT(#Member), Min, Max, Step, false},
#include "SimAppOptionTable.inl"
	};
	return Table;
}

void SRaceSettings::AddChoice(const FRow& Row, SHorizontalBox& Line)
{
	if (*Row.Name) { Line.AddSlot().AutoWidth().VAlign(VAlign_Center).Padding(0, 0, 12, 0)[Label(Row.Name, 13, Paper)]; }
	const TArray<FString> Names = ChoiceNames(Row.Id);
	for (int32 I = 0; I < Names.Num(); ++I)
	{
		const auto On = [this, Id = Row.Id, I]() { return Actions.Choice(Id) == I; };
		TSharedRef<SButton> B = TextButton(Row.bFlag ? 12.f : 10.f,
			[Name = Names[I], On, bDot = Row.bFlag]() { return bDot && On() ? FString(TEXT("● ")) + Name : Name; }, On,
			[this, Id = Row.Id]() { return !NeedsHdr(Id) || Actions.HdrAvailable(); },
			[this, Id = Row.Id, I]() { Actions.Choose(Id, I); });
		Buttons.FindOrAdd(Row.Id).Add(B);
		Line.AddSlot().FillWidth(1.f).Padding(0, 0, 6, 0)[B];
	}
}

void SRaceSettings::AddToggle(const FRow& Row, SHorizontalBox& Line)
{
	const ERaceSetting Id = Row.Id;
	TFunction<bool()> On = [this, Id]() { return Actions.Enabled(Id); };
	TFunction<void()> Click = [this, Id]() { Actions.Toggle(Id); };
	if (Row.Kind == EKind::OptionSwitch || Row.Kind == EKind::OptionFeature)
	{
		// A feature row shows its bNo... option the other way round: ON is "not switched off".
		const bool bFeature = Row.Kind == EKind::OptionFeature;
		On = [bFeature, Key = Row.Saved]() { return (FSimAppOptions::SavedNumber(Key, 0.) > 0.) != bFeature; };
		Click = [Key = Row.Saved]() { FSimAppOptions::SaveNumber(Key, FSimAppOptions::SavedNumber(Key, 0.) > 0. ? 0. : 1.); };
	}
	const FString Name = *Row.Key ? FString(Row.Name) + TEXT("  ") + Row.Key : FString(Row.Name);
	const bool bHdr = NeedsHdr(Id);
	TSharedRef<SButton> B = TextButton(bHdr ? 12.f : 10.f,
		[this, On, Name, bHdr]() { return bHdr && !Actions.HdrAvailable() ? FString(TEXT("HDR 非対応")) : Name + (On() ? TEXT("   ON") : TEXT("   OFF")); },
		On, [this, bHdr]() { return !bHdr || Actions.HdrAvailable(); }, Click);
	Buttons.FindOrAdd(Id).Add(B);
	if (bHdr)
	{
		// Greyed out with the reason when the display cannot do HDR (or r.AllowHDR=0).
		Line.AddSlot().AutoWidth().Padding(0, 0, 12, 0)[B];
		Line.AddSlot().FillWidth(1).VAlign(VAlign_Center)[
			SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular", 12)).ColorAndOpacity(Muted)
			.Text_Lambda([this, Hint = Row.Hint]() { return FText::FromString(Actions.HdrAvailable() ? Hint : TEXT("このディスプレイではHDRを利用できません")); })];
		return;
	}
	Line.AddSlot().FillWidth(1).Padding(0, 0, 6, 0)[B];
	if (*Row.Hint) { Line.AddSlot().FillWidth(1).VAlign(VAlign_Center)[Label(Row.Hint, 12, Muted)]; }
}

void SRaceSettings::AddSlider(const FRow& Row, SHorizontalBox& Line)
{
	const ERaceSetting Id = Row.Id;
	const float Min = Row.Min, Span = Row.Max - Row.Min, Step = Row.Step;
	const bool bOption = Row.Kind == EKind::OptionNumber;
	const TFunction<float()> Read = [this, Id, bOption, Min, Key = Row.Saved]()
	{
		return bOption ? static_cast<float>(FSimAppOptions::SavedNumber(Key, Min)) : Actions.Level(Id);
	};
	TSharedPtr<SSlider>& Slider = Sliders.Add(Id);
	SAssignNew(Slider, SSlider).StepSize(Step / Span).MouseUsesStep(true)
		.SliderBarColor(FLinearColor(.42f, .51f, .60f))
		.SliderHandleColor(Lime).Value_Lambda([Read, Min, Span]() { return (Read() - Min) / Span; })
		.OnValueChanged_Lambda([this, Id, bOption, Min, Span, Step, Key = Row.Saved](float V)
		{
			const float Value = Min + FMath::RoundToFloat(V * Span / Step) * Step;
			if (bOption) { FSimAppOptions::SaveNumber(Key, Value); }
			else { Actions.SetLevel(Id, FMath::RoundToFloat(V * Span * 100.f) / 100.f); }
		})
		.OnMouseCaptureEnd_Lambda([this]() { Actions.Flush(); })
		.OnControllerCaptureEnd_Lambda([this]() { Actions.Flush(); });
	Line.AddSlot().AutoWidth().VAlign(VAlign_Center)[SNew(SBox).WidthOverride(155)[Label(Row.Name, 15, Paper)]];
	Line.AddSlot().FillWidth(1).VAlign(VAlign_Center)[Slider.ToSharedRef()];
	Line.AddSlot().AutoWidth().Padding(16, 0, 8, 0).VAlign(VAlign_Center)[SNew(SBox).WidthOverride(49)[
		SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold", 14)).ColorAndOpacity(Lime)
		.Text_Lambda([Read, bOption]()
		{
			return FText::FromString(bOption ? FString::Printf(TEXT("%.2f"), Read()) : FString::Printf(TEXT("%d%%"), FMath::RoundToInt(Read() * 100.f)));
		})]];
}

TSharedRef<SWidget> SRaceSettings::MakeRows()
{
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	TSharedPtr<SHorizontalBox> Line;
	int32 LastGroup = INDEX_NONE;
	for (const FRow& Row : Rows())
	{
		if (static_cast<int32>(Row.Group) != LastGroup)
		{
			LastGroup = static_cast<int32>(Row.Group);
			const FGroup& G = Groups[LastGroup];
			Box->AddSlot().AutoHeight().Padding(0, G.Above, 0, G.Below)[Label(G.Name, 17, Lime, true)];
			if (LastGroup == 0) // the display group says what is being drawn now
			{
				Box->AddSlot().AutoHeight().Padding(0, 0, 0, 7)[
					SNew(STextBlock).ColorAndOpacity(Muted).Font(FCoreStyle::GetDefaultFontStyle("Regular", 12))
					.Text_Lambda([this]() { return Actions.DisplayStatus(); })];
			}
		}
		const bool bSlider = Row.Kind == EKind::Slider || Row.Kind == EKind::OptionNumber;
		if (Row.Gap >= 0.f || !Line)
		{
			Line = SNew(SHorizontalBox);
			Box->AddSlot().AutoHeight().Padding(0, FMath::Max(0.f, Row.Gap), 0, bSlider ? 4 : 0)[Line.ToSharedRef()];
		}
		if (Row.Kind == EKind::Choice) { AddChoice(Row, *Line); }
		else if (bSlider) { AddSlider(Row, *Line); }
		else { AddToggle(Row, *Line); }
	}
	return Box;
}

TSharedRef<SWidget> SRaceSettings::MakeFooter()
{
	const auto Plain = [](const TCHAR* Name, TFunction<void()> Click)
	{
		return TextButton(12.f, [Name]() { return FString(Name); }, []() { return false; }, []() { return true; }, MoveTemp(Click));
	};
	return SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1).VAlign(VAlign_Center)[Label(TEXT("0% = 無音    100% = 標準"), 12, Muted)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(0, 0, 8, 0)[Plain(TEXT("音量と揺れを初期値に戻す"), [this]()
		{
			for (const FRow& Row : Rows()) { if (Row.Kind == EKind::Slider) { Actions.SetLevel(Row.Id, Row.Standard); } }
			Actions.Flush();
		})]
		+ SHorizontalBox::Slot().AutoWidth()[Plain(TEXT("閉じる  Esc"), [this]() { Actions.Close(); })];
}

void SRaceSettings::Construct(const FArguments&, FRaceSettingsActions InActions)
{
	Actions = MoveTemp(InActions);
	ChildSlot
	[
		SNew(SBorder).BorderImage(&Shade).Padding(20).HAlign(HAlign_Center).VAlign(VAlign_Center)
		[
			SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
			[
				SNew(SBox).WidthOverride(665)
				[
					SNew(SBorder).BorderImage(&Card).Padding(FMargin(22, 17))
					[
						SNew(SVerticalBox)
						+ SVerticalBox::Slot().AutoHeight()[Label(TEXT("RACE SPECTATOR  /  SETTINGS"), 12, Lime, true)]
						+ SVerticalBox::Slot().AutoHeight().Padding(0, 3, 0, 3)[Label(TEXT("設定"), 32, Paper, true)]
						+ SVerticalBox::Slot().AutoHeight()[Label(TEXT("変更はすぐ適用され、次回の起動時も保持されます。"), 13, Muted)]
						+ SVerticalBox::Slot().AutoHeight()[MakeRows()]
						+ SVerticalBox::Slot().AutoHeight().Padding(0, 9, 0, 0)[MakeFooter()]
					]
				]
			]
		]
	];
}

FReply SRaceSettings::OnKeyDown(const FGeometry&, const FKeyEvent& Event)
{
	const FKey Key = Event.GetKey();
	if (Event.IsRepeat()) { return FReply::Unhandled(); }
	if (Key == EKeys::Escape || Key == EKeys::F8)
	{
		auto Hold = SharedThis(this);
		Actions.Close();
		return FReply::Handled();
	}
	for (const FRow& Row : Rows())
	{
		if (*Row.Key && Key == FKey(Row.Key))
		{
			Actions.Toggle(Row.Id);
			return FReply::Handled();
		}
	}
	return FReply::Unhandled();
}

bool SRaceSettings::RunWriteCheck()
{
	auto Click = [](const TSharedRef<SWidget>& W, float X)
	{
		const FGeometry& G = W->GetCachedGeometry();
		const FVector2D Sz = G.GetLocalSize();
		if (Sz.X < 2 || Sz.Y < 2) { return false; }
		const FVector2D XY = G.LocalToAbsolute(FVector2D(Sz.X * X, Sz.Y * .5));
		const TSet<FKey> Held{EKeys::LeftMouseButton};
		const FPointerEvent Down(0, XY, XY, Held, EKeys::LeftMouseButton, 0.f, FModifierKeysState());
		const FPointerEvent Up(0, XY, XY, TSet<FKey>{}, EKeys::LeftMouseButton, 0.f, FModifierKeysState());
		const bool bHandled = W->OnMouseButtonDown(G, Down).IsEventHandled();
		W->OnMouseButtonUp(G, Up);
		return bHandled;
	};
	auto Press = [this, &Click](ERaceSetting Id, int32 I = 0) { return Click(Buttons[Id][I].ToSharedRef(), .5f); };
	auto Pick = [this, &Press](ERaceSetting Id, int32 I) { return Press(Id, I) && Actions.Choice(Id) == I; };
	const ERaceSetting English = ERaceSetting::SubtitleEnglish, Japanese = ERaceSetting::SubtitleJapanese;
	auto Subtitles = [this, English, Japanese](bool bEnglish, bool bJapanese)
	{
		return Actions.Enabled(English) == bEnglish && Actions.Enabled(Japanese) == bJapanese;
	};

	bool bOK = Pick(ERaceSetting::Resolution, 2);
	bOK = Pick(ERaceSetting::Resolution, 3) && bOK;
	bOK = Pick(ERaceSetting::Resolution, 1) && Pick(ERaceSetting::Window, 0) && bOK;
	for (const ERaceSetting Id : {ERaceSetting::MasterSound, ERaceSetting::TeamRadio, ERaceSetting::Commentary})
	{
		if (Actions.Enabled(Id)) { bOK = Press(Id) && bOK; }
	}
	const ERaceSetting Volumes[] = {ERaceSetting::RadioVolume, ERaceSetting::CommentaryVolume, ERaceSetting::CabinVolume, ERaceSetting::LiveVolume};
	for (int32 I = 0; I < 4; ++I) { bOK = Click(Sliders[Volumes[I]].ToSharedRef(), I == 3 ? 1.f : .45f + float(I) * .15f) && bOK; }
	// Exercise both independently, then leave the persisted profile in bilingual mode.
	for (const ERaceSetting Id : {English, Japanese}) { if (Actions.Enabled(Id)) { bOK = Press(Id) && bOK; } }
	bOK = Subtitles(false, false) && bOK;
	bOK = Press(English) && Subtitles(true, false) && bOK;
	bOK = Press(Japanese) && Subtitles(true, true) && bOK;
	bOK = Press(English) && Subtitles(false, true) && bOK;
	bOK = Press(English) && Subtitles(true, true) && bOK;
	// Two presses each: the choice is saved, and the profile ends as it was.
	for (const auto& [Id, Key] : {TPair<ERaceSetting, const TCHAR*>{ERaceSetting::Option_bNoRoster, TEXT("bNoRoster")}, {ERaceSetting::Option_bNoInstantReplay, TEXT("bNoInstantReplay")}})
	{
		const double Before = FSimAppOptions::SavedNumber(Key, 0.);
		bOK = Press(Id) && FSimAppOptions::SavedNumber(Key, 0.) != Before && bOK;
		bOK = Press(Id) && FSimAppOptions::SavedNumber(Key, 0.) == Before && bOK;
	}
	Actions.Flush();
	return bOK;
}
