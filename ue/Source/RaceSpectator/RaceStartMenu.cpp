#include "RaceStartMenu.h"
#include "RoadSportRoster.h"
#include "Styling/SlateTypes.h"

#include "Brushes/SlateColorBrush.h"
#include "InputCoreTypes.h"
#include "Input/Events.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScaleBox.h"
#include "Widgets/SBoxPanel.h"
#include "Brushes/SlateRoundedBoxBrush.h"
#include "Widgets/Text/STextBlock.h"

namespace
{
	const FLinearColor Paper(0.92f, 0.94f, 0.95f);
	const FLinearColor Muted(0.63f, 0.71f, 0.76f);
	const FLinearColor Lime(0.67f, 0.97f, 0.42f);
	const FLinearColor Gold(1.f, 0.66f, 0.29f);

	const FSlateColorBrush& Background()
	{
		static const FSlateColorBrush Brush(FLinearColor(0.025f, 0.035f, 0.048f));
		return Brush;
	}

	TSharedRef<STextBlock> Text(const TCHAR* Value, int32 Size, FLinearColor Color, bool bBold = false)
	{
		return SNew(STextBlock)
			.Text(FText::FromString(Value))
			.Font(FCoreStyle::GetDefaultFontStyle(bBold ? "Bold" : "Regular", Size))
			.ColorAndOpacity(Color);
	}

	TSharedRef<SButton> Control(const TCHAR* Label, TFunction<void()> Click)
	{
		return SNew(SButton)
			.ContentPadding(FMargin(9.f, 5.f))
			.OnClicked_Lambda([Click = MoveTemp(Click)]() { Click(); return FReply::Handled(); })
			[Text(Label, 13, Paper, true)];
	}
}

void SRaceMenuReturnPrompt::Construct(const FArguments&, TFunction<void(bool)> InChoice)
{
    Choice=MoveTemp(InChoice);
    static const FSlateColorBrush Shade(FLinearColor(0.01f,0.015f,0.022f,.82f));
    ChildSlot
    [
        SNew(SBorder).BorderImage(&Shade).HAlign(HAlign_Center).VAlign(VAlign_Center)
        [
            SNew(SBorder).BorderImage(&Background()).Padding(24.f)
            [
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,10)
                [Text(TEXT("Return to start menu?"),24,Paper,true)]
                + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,18)
                [Text(TEXT("The current race and its replay will end."),14,Muted)]
                + SVerticalBox::Slot().AutoHeight()
                [
                    SNew(SHorizontalBox)
                    + SHorizontalBox::Slot().AutoWidth().Padding(0,0,9,0)
                    [Control(TEXT("CANCEL  /  ESC"),[this]() { Choose(false); })]
                    + SHorizontalBox::Slot().AutoWidth()
                    [Control(TEXT("RETURN  /  ENTER"),[this]() { Choose(true); })]
                ]
            ]
        ]
    ];
}

void SRaceMenuReturnPrompt::Choose(bool bReturn)
{
    auto Hold=SharedThis(this);
    if(Choice) Choice(bReturn);
}

FReply SRaceMenuReturnPrompt::OnKeyDown(const FGeometry&, const FKeyEvent& Event)
{
    if(Event.IsRepeat()) return FReply::Handled();
    if(Event.GetKey()==EKeys::Escape) { Choose(false); return FReply::Handled(); }
    if(Event.GetKey()==EKeys::Enter) { Choose(true); return FReply::Handled(); }
    return FReply::Unhandled();
}

namespace
{
    const FLinearColor Red(.99f,.22f,.15f);
    const FLinearColor Ice(.42f,.77f,1.f);
    const FButtonStyle& Tile()
    {
        static const FButtonStyle Style = FButtonStyle()
            .SetNormal(FSlateRoundedBoxBrush(FLinearColor(.058f,.078f,.108f),6.f))
            .SetHovered(FSlateRoundedBoxBrush(FLinearColor(.095f,.134f,.18f),6.f))
            .SetPressed(FSlateRoundedBoxBrush(FLinearColor(.12f,.17f,.23f),6.f))
            .SetNormalPadding(FMargin(0.f)).SetPressedPadding(FMargin(0.f));
        return Style;
    }
    TSharedRef<SBorder> Panel(TSharedRef<SWidget> W, FMargin Pad)
    {
        static const FSlateRoundedBoxBrush Brush(FLinearColor(.034f,.048f,.071f),9.f);
        return SNew(SBorder).BorderImage(&Brush).Padding(Pad)[W];
    }
    TSharedRef<SWidget> Header(const TCHAR* Label, const TCHAR* Title, const TCHAR* Note, FLinearColor Accent)
    {
        static const FSlateColorBrush Bar(FLinearColor::White);
        return SNew(SVerticalBox)
            + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,11)
                [SNew(SBox).HeightOverride(3.f)[SNew(SBorder).Padding(0.f).BorderImage(&Bar).BorderBackgroundColor(Accent)]]
            + SVerticalBox::Slot().AutoHeight()[Text(Label,12,Accent,true)]
            + SVerticalBox::Slot().AutoHeight()[Text(Title,30,Paper,true)]
            + SVerticalBox::Slot().AutoHeight().Padding(0,2,0,0)[Text(Note,14,Muted)];
    }
}

void SRaceStartMenu::Construct(const FArguments&, FRaceStartActions InActions)
{
    Actions = MoveTemp(InActions);
    ShortRace = MakeRaceCard(TEXT("5"),false,Red,[this](){ Actions.Start(5); });
    FeatureRace = MakeRaceCard(TEXT("8"),true,Red,[this](){ Actions.Start(8); });
    FormulaRace = MakeRaceCard(TEXT("F"),false,Ice,[this](){ Actions.Formula(5); });
    FormulaFeature = MakeRaceCard(TEXT("G"),true,Ice,[this](){ Actions.Formula(8); });
    RoadRace = MakeRaceCard(TEXT("T"),false,Gold,[this](){ Actions.Road(); });

    FString RoadLineup(TEXT("Road Sport grid:\n"));
    for(int32 Family=0;Family<RoadSportRoster::FamilyCount;++Family)
    {
        if(Family>0) RoadLineup+=(Family%3==0 ? TEXT("\n") : TEXT("  /  "));
        RoadLineup+=RoadSportRoster::DisplayNames[Family];
    }
    RoadRace->SetToolTipText(FText::FromString(RoadLineup));

    const auto Weather = [this](const TCHAR* Label,bool bRain)
    {
        return SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
            .ContentPadding(FMargin(9,5)).OnClicked_Lambda([this,bRain](){ return SetWeather(bRain); })
            [SNew(STextBlock).Text(FText::FromString(Label)).Font(FCoreStyle::GetDefaultFontStyle("Bold",13))
            .ColorAndOpacity_Lambda([this,bRain]() -> FSlateColor { return bRainSelected==bRain ? (bRain ? Ice : Lime) : Muted; })];
    };
    RainChoice = Weather(TEXT("Light rain"),true);
    DamageChoice = SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
        .ContentPadding(FMargin(9,5)).OnClicked_Lambda([this](){return ToggleDamage();})
        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13))
        .ColorAndOpacity_Lambda([this]() -> FSlateColor { return bDamageSelected ? Red : Muted; })
        .Text_Lambda([this](){ return FText::FromString(bDamageSelected ? TEXT("Damage on") : TEXT("Damage off")); })];

    const auto GT3 = Panel(SNew(SVerticalBox)
        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,15)[Header(TEXT("01   /   GRAND TOURING"),TEXT("GT3"),TEXT("Purpose-built GT race cars"),Red)]
        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,6)[ShortRace.ToSharedRef()]
        + SVerticalBox::Slot().AutoHeight()[FeatureRace.ToSharedRef()]
        + SVerticalBox::Slot().AutoHeight().Padding(0,13,0,5)[Text(TEXT("GT3 WEATHER & DAMAGE"),11,Red,true)]
        + SVerticalBox::Slot().AutoHeight()
        [SNew(SHorizontalBox)
          + SHorizontalBox::Slot().AutoWidth().Padding(0,0,5,0)[Weather(TEXT("Clear"),false)]
          + SHorizontalBox::Slot().AutoWidth().Padding(0,0,5,0)[RainChoice.ToSharedRef()]
          + SHorizontalBox::Slot().AutoWidth()[DamageChoice.ToSharedRef()]]
        + SVerticalBox::Slot().AutoHeight().Padding(0,7,0,0)
        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",12)).ColorAndOpacity(Muted)
        .Text_Lambda([this](){return FText::FromString(bRainSelected ? TEXT("Wet tyres  /  fixed for the race") : TEXT("Slick tyres  /  fixed for the race"));})],
        FMargin(16.f));
    const auto Formula = Panel(SNew(SVerticalBox)
        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,15)[Header(TEXT("02   /   SINGLE-SEATER"),TEXT("Formula AX-26"),TEXT("Open-wheel cars  /  dry track"),Ice)]
        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,6)[FormulaRace.ToSharedRef()]
        + SVerticalBox::Slot().AutoHeight()[FormulaFeature.ToSharedRef()],
        FMargin(16.f));
    const FString RoadNote = FString::Printf(TEXT("%d street models  /  dry track"),RoadSportRoster::FamilyCount);
    const auto Road = Panel(SNew(SVerticalBox)
        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,15)[Header(TEXT("03   /   PRODUCTION"),TEXT("Road Sport"),*RoadNote,Gold)]
        + SVerticalBox::Slot().AutoHeight()[RoadRace.ToSharedRef()]
        + SVerticalBox::Slot().AutoHeight().Padding(0,14,0,4)[Text(TEXT("REVERSED PERFORMANCE GRID"),11,Gold,true)]
        + SVerticalBox::Slot().AutoHeight()[Text(TEXT("Fastest cars start at the back."),13,Muted)],
        FMargin(16.f));

    ChildSlot
    [
        SNew(SBorder).BorderImage(&Background()).Padding(24.f)
        [
            SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
            [
                SNew(SBox).WidthOverride(1080.f)
                [
                    SNew(SVerticalBox)
                    + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,25)
                    [
                        SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f)
                        [
                            SNew(SVerticalBox)
                            + SVerticalBox::Slot().AutoHeight()[Text(TEXT("RS  /  LIVE RACE SERIES"),13,Red,true)]
                            + SVerticalBox::Slot().AutoHeight()[Text(TEXT("Race Spectator"),50,Paper,true)]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,2,0,0)[Text(TEXT("Pick a class and race format to start."),17,Muted)]
                        ]
                        + SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Bottom)
                        [Panel(SNew(SVerticalBox)
                            + SVerticalBox::Slot().AutoHeight()[Text(TEXT("TRACK  /  01"),11,Muted,true)]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,2,0,0)[Text(TEXT("AOYAMA RING"),20,Paper,true)],FMargin(16,11))]
                    ]
                    + SVerticalBox::Slot().AutoHeight()
                    [
                        SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f).Padding(0,0,8,0)[GT3]
                        + SHorizontalBox::Slot().FillWidth(1.f).Padding(4,0,4,0)[Formula]
                        + SHorizontalBox::Slot().FillWidth(1.f).Padding(8,0,0,0)[Road]
                    ]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,14,0,0)
                    [Panel(SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)
                        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",12)).ColorAndOpacity(Muted)
                        .Text_Lambda([this](){return Actions.DisplayStatus();})]
                        + SHorizontalBox::Slot().FillWidth(1.f).HAlign(HAlign_Right).VAlign(VAlign_Center).Padding(16,0,14,0)
                        [Text(TEXT("F9  Resolution     F10  Window mode     Esc  Exit"),12,Muted)]
                        + SHorizontalBox::Slot().AutoWidth()[Control(TEXT("Settings  [F8]"),[this](){Actions.Settings();})],
                        FMargin(16,9))]
                ]
            ]
        ]
    ];
}

TSharedRef<SButton> SRaceStartMenu::MakeRaceCard(const TCHAR* Key, bool bFeature,
    const FLinearColor& Accent, TFunction<void()> Click)
{
    return SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false)
        .ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(12,9))
        .OnClicked_Lambda([Click = MoveTemp(Click)](){Click(); return FReply::Handled();})
        [
            SNew(SHorizontalBox)
            + SHorizontalBox::Slot().FillWidth(1.f)
            [
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight()[Text(bFeature ? TEXT("8-lap feature") : TEXT("5-lap sprint"),18,Paper,true)]
                + SVerticalBox::Slot().AutoHeight().Padding(0,1,0,0)
                [Text(bFeature ? TEXT("1 required stop  /  laps 3-5") : TEXT("No pit stop"),13,Muted)]
            ]
            + SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)
            [Panel(Text(Key,16,Accent,true),FMargin(9,4))]
        ];
}

FReply SRaceStartMenu::SetWeather(bool bRain)
{
    bRainSelected = bRain;
    if (Actions.Weather) Actions.Weather(bRain);
    return FReply::Handled();
}

FReply SRaceStartMenu::ToggleDamage()
{
    bDamageSelected = !bDamageSelected;
    if (Actions.ContactDamage) Actions.ContactDamage(bDamageSelected);
    return FReply::Handled();
}

FReply SRaceStartMenu::OnKeyDown(const FGeometry&, const FKeyEvent& Event)
{
	if (Event.IsRepeat()) return FReply::Unhandled();
	const FKey Key = Event.GetKey();
	if (Key == EKeys::Five || Key == EKeys::NumPadFive) Actions.Start(5);
	else if (Key == EKeys::Eight || Key == EKeys::NumPadEight) Actions.Start(8);
	else if (Key == EKeys::F) Actions.Formula(5);
	else if (Key == EKeys::G) Actions.Formula(8);
	else if (Key == EKeys::T) Actions.Road();
	else if (Key == EKeys::R) return SetWeather(!bRainSelected);
	else if (Key == EKeys::D) return ToggleDamage();
	else if (Key == EKeys::Escape) Actions.Exit();
	else if (Key == EKeys::F8) Actions.Settings();
    else if (Key == EKeys::F9) Actions.CycleResolution();
	else if (Key == EKeys::F10) Actions.CycleWindowMode();
	else return FReply::Unhandled();
	return FReply::Handled();
}

bool SRaceStartMenu::RunInputCheck(uint32 Laps, bool bMouse, bool bRain, bool bDamage, bool bFormula, bool bRoad)
{
    if ((Laps != 5 && Laps != 8) || (bRoad && (bFormula || Laps != 5 || bRain || bDamage))) return false;
    if (bRain)
    {
        if (!bMouse)
        {
            const FKeyEvent WeatherEvent(EKeys::R, FModifierKeysState(), 0, false, 0, 0);
            if (!OnKeyDown(GetCachedGeometry(),WeatherEvent).IsEventHandled()) return false;
        }
        else
        {
            const FGeometry& G=RainChoice->GetCachedGeometry();
            const FVector2D Point=G.LocalToAbsolute(G.GetLocalSize()*.5f);
            const TSet<FKey> Buttons { EKeys::LeftMouseButton };
            const FPointerEvent Event(0,Point,Point,Buttons,EKeys::LeftMouseButton,0.f,FModifierKeysState());
            if (!RainChoice->OnMouseButtonDown(G,Event).IsEventHandled()) return false;
        }
    }
    if (bDamage)
    {
        if (bMouse)
        {
            const FGeometry& G=DamageChoice->GetCachedGeometry();
            const FVector2D Point=G.LocalToAbsolute(G.GetLocalSize()*.5f);
            const TSet<FKey> Buttons { EKeys::LeftMouseButton };
            const FPointerEvent Event(0,Point,Point,Buttons,EKeys::LeftMouseButton,0.f,FModifierKeysState());
            if (!DamageChoice->OnMouseButtonDown(G,Event).IsEventHandled()) return false;
        }
        else
        {
            const FKeyEvent Event(EKeys::D,FModifierKeysState(),0,false,0,0);
            if (!OnKeyDown(GetCachedGeometry(),Event).IsEventHandled()) return false;
        }
    }
    if (bRainSelected != bRain || bDamageSelected != bDamage) return false;
	if (!bMouse)
	{
		const FKeyEvent Event(bRoad ? EKeys::T : bFormula ? (Laps == 5 ? EKeys::F : EKeys::G) : Laps == 5 ? EKeys::Five : EKeys::Eight, FModifierKeysState(), 0, false, 0, 0);
		return OnKeyDown(GetCachedGeometry(), Event).IsEventHandled();
	}
	const TSharedPtr<SButton>& Button = bRoad ? RoadRace : bFormula ? (Laps == 5 ? FormulaRace : FormulaFeature) : Laps == 5 ? ShortRace : FeatureRace;
	const FGeometry& Geometry = Button->GetCachedGeometry();
	const FVector2D Point = Geometry.LocalToAbsolute(Geometry.GetLocalSize() * 0.5f);
	const TSet<FKey> Buttons { EKeys::LeftMouseButton };
	const FPointerEvent Event(0, Point, Point, Buttons, EKeys::LeftMouseButton, 0.f, FModifierKeysState());
	return Button->OnMouseButtonDown(Geometry, Event).IsEventHandled();
}
