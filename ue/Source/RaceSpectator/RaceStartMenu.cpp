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

void SRaceGarageOverlay::Construct(const FArguments&, TFunction<FText()> InTitle, TFunction<FText()> InDetail, FString InHint)
{
    static const FSlateColorBrush Shade(FLinearColor(0.01f,0.015f,0.022f,.62f));
    SetVisibility(EVisibility::HitTestInvisible);
    ChildSlot
    [
        SNew(SVerticalBox)
        + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Left).Padding(28,22,0,0)
        [
            SNew(SBorder).BorderImage(&Shade).Padding(FMargin(16,10))
            [
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight()
                [Text(TEXT("GARAGE"),12,Lime,true)]
                + SVerticalBox::Slot().AutoHeight().Padding(0,2,0,0)
                [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",30)).ColorAndOpacity(Paper)
                    .Text_Lambda([InTitle]() { return InTitle(); })]
                + SVerticalBox::Slot().AutoHeight().Padding(0,4,0,0)
                [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",14)).ColorAndOpacity(Muted)
                    .Text_Lambda([InDetail]() { return InDetail(); })]
            ]
        ]
        + SVerticalBox::Slot().FillHeight(1.f)
        + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center).Padding(0,0,0,22)
        [
            SNew(SBorder).BorderImage(&Shade).Padding(FMargin(16,8))
            [Text(*InHint,13,Muted)]
        ]
    ];
}

void SRaceLoadingOverlay::Construct(const FArguments&, FString InSubtitle)
{
    static const FSlateColorBrush Back(FLinearColor(0.012f,0.016f,0.022f,1.f));
    static const FSlateColorBrush Track(FLinearColor(0.12f,0.14f,0.17f,1.f));
    static const FSlateColorBrush Fill(FLinearColor(0.67f,0.97f,0.42f,1.f));
    // Visible but never takes input: the load must not swallow the Esc / Enter that follows.
    SetVisibility(EVisibility::HitTestInvisible);
    const double Start = FPlatformTime::Seconds();
    ChildSlot
    [
        SNew(SBorder).BorderImage(&Back).Padding(0)
        [
            SNew(SVerticalBox)
            + SVerticalBox::Slot().FillHeight(1.f)
            + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)
            [Text(TEXT("LOADING"),34,Paper,true)]
            + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center).Padding(0,8,0,0)
            [Text(*InSubtitle,15,Muted)]
            + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center).Padding(0,26,0,0)
            [
                SNew(SBox).WidthOverride(360.f).HeightOverride(4.f).Clipping(EWidgetClipping::ClipToBounds)
                [
                    SNew(SBorder).BorderImage(&Track).Padding(0)
                    [
                        // A looping sweep: the real load is one blocking call, so progress is not measurable.
                        SNew(SBox).HAlign(HAlign_Left).WidthOverride(360.f)
                        [
                            SNew(SBorder).BorderImage(&Fill).Padding(0)
                            .RenderTransform_Lambda([Start]()
                            {
                                const double T = FMath::Fmod(FPlatformTime::Seconds() - Start, 1.4) / 1.4;
                                return FSlateRenderTransform(FVector2D(-360. + 720. * T, 0.));
                            })
                            [SNew(SBox).WidthOverride(120.f).HeightOverride(4.f)]
                        ]
                    ]
                ]
            ]
            + SVerticalBox::Slot().FillHeight(1.f)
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
    TSharedRef<SButton> Option(const TCHAR* Label, FLinearColor Accent, TFunction<bool()> Selected,
        TFunction<FReply()> Choose)
    {
        return SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false)
            .ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(14,9))
            .OnClicked_Lambda([Choose=MoveTemp(Choose)](){ return Choose(); })
            [
                SNew(STextBlock).Text(FText::FromString(Label))
                .Font(FCoreStyle::GetDefaultFontStyle("Bold",15))
                .ColorAndOpacity_Lambda([Accent,Selected=MoveTemp(Selected)]() -> FSlateColor
                {
                    return Selected() ? Accent : Muted;
                })
            ];
    }
}

void SRaceStartMenu::Construct(const FArguments&, FRaceStartActions InActions)
{
    Actions = MoveTemp(InActions);
    bSeriesSelected = Actions.bSeries;
    ReadSeries();
    GT3Choice = Option(TEXT("GT3"),Red,[this](){ return SelectedClass==ERaceClass::GT3; },
        [this](){ return SetClass(ERaceClass::GT3); });
    FormulaChoice = Option(TEXT("Formula AX-26"),Ice,[this](){ return SelectedClass==ERaceClass::Formula; },
        [this](){ return SetClass(ERaceClass::Formula); });
    RoadChoice = Option(TEXT("Road Sport"),Gold,[this](){ return SelectedClass==ERaceClass::Road; },
        [this](){ return SetClass(ERaceClass::Road); });

    FString RoadLineup(TEXT("Road Sport grid:\n"));
    for (int32 Family=0; Family<RoadSportRoster::FamilyCount; ++Family)
    {
        if (Family>0) RoadLineup+=(Family%3==0 ? TEXT("\n") : TEXT("  /  "));
        RoadLineup+=RoadSportRoster::DisplayNames[Family];
    }
    RoadChoice->SetToolTipText(FText::FromString(RoadLineup));

    SprintChoice = Option(TEXT("5 laps"),Lime,[this](){ return SelectedLaps==5; },[this](){ return SetLaps(5); });
    FeatureChoice = Option(TEXT("8 laps"),Lime,[this](){ return SelectedLaps==8; },[this](){ return SetLaps(8); });
    FeatureChoice->SetEnabled(TAttribute<bool>::CreateLambda([this](){ return SelectedClass!=ERaceClass::Road; }));
    FeatureChoice->SetToolTipText(FText::FromString(TEXT("GT3 and Formula only; one required stop in laps 3-5.")));

    const auto ClearChoice = Option(TEXT("Clear"),Lime,[this](){ return !bRainSelected; },[this](){ return SetWeather(false); });
    RainChoice = Option(TEXT("Light rain"),Ice,[this](){ return bRainSelected; },[this](){ return SetWeather(true); });
    DamageChoice = SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
        .ContentPadding(FMargin(14,9)).OnClicked_Lambda([this](){ return ToggleDamage(); })
        [
            SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13))
            .ColorAndOpacity_Lambda([this]() -> FSlateColor { return bDamageSelected ? Red : Muted; })
            .Text_Lambda([this](){ return FText::FromString(bDamageSelected ? TEXT("Damage on  [D]") : TEXT("Damage off  [D]")); })
        ];
    DamageChoice->SetToolTipText(FText::FromString(TEXT("Strong car-to-car impacts can reduce power when enabled. Contact forces are always active.")));
    GarageChoice = SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
        .ContentPadding(FMargin(18,12)).OnClicked_Lambda([this](){ return OpenGarage(); })
        [Text(TEXT("GARAGE  [V]"),17,Paper,true)];
    GarageChoice->SetToolTipText(FText::FromString(TEXT("View each car of the selected class in 360 degrees.")));
    StartChoice = SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
        .ContentPadding(FMargin(18,12)).OnClicked_Lambda([this](){ return StartSelected(); })
        [Text(TEXT("START RACE  [ENTER]"),17,Lime,true)];

    const auto SingleChoice = Option(TEXT("Single race"),Lime,[this](){ return !bSeriesSelected; },[this](){ return SetSeries(false); });
    const auto SeriesChoice = Option(TEXT("Series"),Gold,[this](){ return bSeriesSelected; },[this](){ return SetSeries(true); });
    const auto NewSeriesChoice = SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
        .ContentPadding(FMargin(14,9)).OnClicked_Lambda([this](){ return StartNewSeries(); })
        .Visibility_Lambda([this](){ return bSeriesSelected && SeriesRaces>0 ? EVisibility::Visible : EVisibility::Hidden; })
        [
            SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13))
            .ColorAndOpacity_Lambda([this]() -> FSlateColor { return bConfirmNewSeries ? Red : Muted; })
            .Text_Lambda([this](){ return FText::FromString(bConfirmNewSeries ? TEXT("Press again to erase the points") : TEXT("New series  [N]")); })
        ];

    ChildSlot
    [
        SNew(SBorder).BorderImage(&Background()).Padding(24.f).HAlign(HAlign_Center).VAlign(VAlign_Center)
        [
            SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
            [
                SNew(SBox).WidthOverride(920.f)
                [
                    SNew(SVerticalBox)
                    + SVerticalBox::Slot().AutoHeight()[Text(TEXT("LIVE RACE SERIES  /  AOYAMA RING"),13,Red,true)]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,1,0,19)[Text(TEXT("Race Spectator"),48,Paper,true)]
                    + SVerticalBox::Slot().AutoHeight()
                    [Panel(SNew(SVerticalBox)
                        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,7)[Text(TEXT("01  /  CLASS"),12,Muted,true)]
                        + SVerticalBox::Slot().AutoHeight()
                        [SNew(SHorizontalBox)
                            + SHorizontalBox::Slot().FillWidth(1.f).Padding(0,0,6,0)[GT3Choice.ToSharedRef()]
                            + SHorizontalBox::Slot().FillWidth(1.f).Padding(0,0,6,0)[FormulaChoice.ToSharedRef()]
                            + SHorizontalBox::Slot().FillWidth(1.f)[RoadChoice.ToSharedRef()]]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,8,0,0)
                        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Muted)
                            .Text_Lambda([this](){ return FText::FromString(
                                SelectedClass==ERaceClass::Road
                                ? FString::Printf(TEXT("%d street models  /  fastest cars start at the back"),RoadSportRoster::FamilyCount)
                                : FString(SelectedClass==ERaceClass::Formula ? TEXT("Open-wheel single-seaters") : TEXT("Purpose-built GT race cars")));
                            })], FMargin(16.f))]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,9,0,0)
                    [
                        SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f).Padding(0,0,5,0)
                        [Panel(SNew(SVerticalBox)
                            + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,7)[Text(TEXT("02  /  DISTANCE"),12,Muted,true)]
                            + SVerticalBox::Slot().AutoHeight()
                            [SNew(SHorizontalBox)
                                + SHorizontalBox::Slot().AutoWidth().Padding(0,0,6,0)[SprintChoice.ToSharedRef()]
                                + SHorizontalBox::Slot().AutoWidth()[FeatureChoice.ToSharedRef()]]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,8,0,0)
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Muted)
                                .Text_Lambda([this](){ return FText::FromString(SelectedLaps==8
                                    ? TEXT("One required stop  /  laps 3-5") : TEXT("Sprint  /  no pit stops")); })], FMargin(16.f))]
                        + SHorizontalBox::Slot().FillWidth(1.f).Padding(5,0,0,0)
                        [Panel(SNew(SVerticalBox)
                            + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,7)[Text(TEXT("03  /  WEATHER  [R]"),12,Muted,true)]
                            + SVerticalBox::Slot().AutoHeight()
                            [SNew(SHorizontalBox)
                                + SHorizontalBox::Slot().AutoWidth().Padding(0,0,6,0)[ClearChoice]
                                + SHorizontalBox::Slot().AutoWidth().Padding(0,0,9,0)[RainChoice.ToSharedRef()]
                                + SHorizontalBox::Slot().AutoWidth()[DamageChoice.ToSharedRef()]]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,8,0,0)
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Muted)
                                .Text_Lambda([this](){ return FText::FromString(SelectedClass==ERaceClass::Road
                                    ? (bRainSelected ? TEXT("Wet surface  /  treaded road tyres") : TEXT("Dry surface  /  treaded road tyres"))
                                    : (bRainSelected ? TEXT("Wet surface  /  rain tyres") : TEXT("Dry surface  /  slick tyres"))); })], FMargin(16.f))]
                    ]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,9,0,0)
                    [Panel(SNew(SVerticalBox)
                        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,7)[Text(TEXT("04  /  SERIES  [S]"),12,Muted,true)]
                        + SVerticalBox::Slot().AutoHeight()
                        [SNew(SHorizontalBox)
                            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,6,0)[SingleChoice]
                            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,14,0)[SeriesChoice]
                            + SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Muted)
                                .Text_Lambda([this](){ return FText::FromString(bSeriesSelected ? SeriesText : FString(TEXT("One race on its own, new drivers every time"))); })]
                            + SHorizontalBox::Slot().AutoWidth()[NewSeriesChoice]], FMargin(16.f))]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,9,0,0)
                    [Panel(SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
                        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",15)).ColorAndOpacity(Paper)
                            .Text_Lambda([this](){ return FText::FromString(FString::Printf(TEXT("%s  /  %u LAPS  /  %s"),
                                SelectedClass==ERaceClass::Road ? TEXT("ROAD SPORT") :
                                    SelectedClass==ERaceClass::Formula ? TEXT("FORMULA AX-26") : TEXT("GT3"),
                                SelectedLaps,bRainSelected ? TEXT("LIGHT RAIN") : TEXT("CLEAR"))); })]
                        + SHorizontalBox::Slot().AutoWidth().Padding(0,0,8,0)[GarageChoice.ToSharedRef()]
                        + SHorizontalBox::Slot().AutoWidth()[StartChoice.ToSharedRef()], FMargin(16,10))]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,11,0,0)
                    [SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f)
                        [SNew(SVerticalBox)
                            + SVerticalBox::Slot().AutoHeight()
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",12)).ColorAndOpacity(Muted)
                                .Text_Lambda([this](){ return Actions.DisplayStatus(); })]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,5,0,0)
                            [Text(TEXT("Quick start: 5/8 GT3  /  F/G Formula  /  T Road Sport"),12,Muted)]]
                        + SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0,0,14,0)
                        [Text(TEXT("F9  Resolution     F10  Window mode     Esc  Exit"),12,Muted)]
                        + SHorizontalBox::Slot().AutoWidth()[Control(TEXT("Settings  [F8]"),[this](){ Actions.Settings(); })]]
                ]
            ]
        ]
    ];
}

void SRaceStartMenu::ReadSeries()
{
    SeriesRaces = Actions.SeriesProgress ? Actions.SeriesProgress(SeriesText) : 0;
}

FReply SRaceStartMenu::SetSeries(bool bOn)
{
    bSeriesSelected = bOn;
    bConfirmNewSeries = false;
    if (Actions.Series) Actions.Series(bOn);
    return FReply::Handled();
}

FReply SRaceStartMenu::StartNewSeries()
{
    // The points of a series under way are lost, so it takes a second press.
    if (!bSeriesSelected || SeriesRaces==0) return FReply::Handled();
    if (!bConfirmNewSeries) { bConfirmNewSeries = true; return FReply::Handled(); }
    bConfirmNewSeries = false;
    if (Actions.NewSeries) Actions.NewSeries();
    ReadSeries();
    return FReply::Handled();
}

FReply SRaceStartMenu::OpenGarage()
{
    if (Actions.Garage)
        Actions.Garage(SelectedClass==ERaceClass::Road ? 2 : SelectedClass==ERaceClass::Formula ? 1 : 0);
    return FReply::Handled();
}

FReply SRaceStartMenu::SetClass(ERaceClass RaceClass)
{
    SelectedClass = RaceClass;
    if (SelectedClass==ERaceClass::Road) SelectedLaps = 5;
    return FReply::Handled();
}

FReply SRaceStartMenu::SetLaps(uint32 Laps)
{
    if (Laps==5 || (Laps==8 && SelectedClass!=ERaceClass::Road)) SelectedLaps = Laps;
    return FReply::Handled();
}

FReply SRaceStartMenu::StartSelected()
{
    if (SelectedClass==ERaceClass::Road) Actions.Road();
    else if (SelectedClass==ERaceClass::Formula) Actions.Formula(SelectedLaps);
    else Actions.Start(SelectedLaps);
    return FReply::Handled();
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
    if (Key==EKeys::Enter) return StartSelected();
    if (Key==EKeys::Five || Key==EKeys::NumPadFive || Key==EKeys::Eight || Key==EKeys::NumPadEight)
    {
        SetClass(ERaceClass::GT3);
        SetLaps((Key==EKeys::Five || Key==EKeys::NumPadFive) ? 5 : 8);
        return StartSelected();
    }
    if (Key==EKeys::F || Key==EKeys::G)
    {
        SetClass(ERaceClass::Formula);
        SetLaps(Key==EKeys::F ? 5 : 8);
        return StartSelected();
    }
    if (Key==EKeys::T)
    {
        SetClass(ERaceClass::Road);
        return StartSelected();
    }
    if (Key==EKeys::V) return OpenGarage();
    if (Key==EKeys::S) return SetSeries(!bSeriesSelected);
    if (Key==EKeys::N) return StartNewSeries();
    if (Key==EKeys::R) return SetWeather(!bRainSelected);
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
    if ((Laps!=5 && Laps!=8) || (bFormula && bRoad) || (bRoad && Laps!=5)) return false;

    const auto Click = [](const TSharedPtr<SButton>& Button)
    {
        const FGeometry& G = Button->GetCachedGeometry();
        const FVector2D Point = G.LocalToAbsolute(G.GetLocalSize()*.5f);
        const TSet<FKey> Buttons { EKeys::LeftMouseButton };
        const FPointerEvent Event(0,Point,Point,Buttons,EKeys::LeftMouseButton,0.f,FModifierKeysState());
        return Button->OnMouseButtonDown(G,Event).IsEventHandled();
    };
    const auto Press = [this](const FKey& Key)
    {
        const FKeyEvent Event(Key,FModifierKeysState(),0,false,0,0);
        return OnKeyDown(GetCachedGeometry(),Event).IsEventHandled();
    };
    // A fresh menu starts OFF. Exercise ON and, when requested, return to OFF.
    // Keyboard quick-start must carry the selection through its class switch.
    const auto ChangeDamage = [&]() { return bMouse ? Click(DamageChoice) : Press(EKeys::D); };
    if (bDamageSelected || (!bMouse && (!ChangeDamage() || !bDamageSelected))) return false;
    if (bMouse)
    {
        // Exercise a stale 8-lap GT3 selection before switching to Road.
        if (bRoad && (!Click(FeatureChoice) || SelectedLaps!=8)) return false;
        if (!Click(bRoad ? RoadChoice : bFormula ? FormulaChoice : GT3Choice)) return false;
        if (bRoad && SelectedLaps!=5) return false;
        if (!Click(Laps==5 ? SprintChoice : FeatureChoice)) return false;
    }
    if (bRain && !(bMouse ? Click(RainChoice) : Press(EKeys::R))) return false;
    if (bMouse && (!ChangeDamage() || !bDamageSelected)) return false;
    if (!bDamage && (!ChangeDamage() || bDamageSelected)) return false;
    if (bRainSelected!=bRain || bDamageSelected!=bDamage) return false;
    if (bMouse) return Click(StartChoice);
    return Press(bRoad ? EKeys::T : bFormula ? (Laps==5 ? EKeys::F : EKeys::G)
        : Laps==5 ? EKeys::Five : EKeys::Eight) && bDamageSelected==bDamage;
}
