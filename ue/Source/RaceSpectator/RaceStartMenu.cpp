#include "RaceStartMenu.h"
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
    TSharedRef<SButton> Command(const TCHAR* Label, TFunction<FReply()> Press)
    {
        return SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
            .ContentPadding(FMargin(18,12)).OnClicked_Lambda([Press=MoveTemp(Press)](){ return Press(); })
            [Text(Label,17,Paper,true)];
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

namespace
{
    TSharedRef<SButton> FeatureToggle(const TCHAR* Label, TFunction<bool()> On, TFunction<void()> Toggle)
    {
        return SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
            .ContentPadding(FMargin(14,9)).OnClicked_Lambda([Toggle=MoveTemp(Toggle)](){ Toggle(); return FReply::Handled(); })
            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",15))
                .ColorAndOpacity_Lambda([On]() -> FSlateColor { return On() ? Lime : Muted; })
                .Text_Lambda([Label, On](){ return FText::FromString(FString::Printf(TEXT("%s: %s"),Label,On()?TEXT("ON"):TEXT("OFF"))); })];
    }
}

TSharedRef<SWidget> SRaceStartMenu::MakeFeaturePanel()
{
    PersonaChoice = FeatureToggle(TEXT("Driver Personality"), [this](){ return Actions.FeatureRequested(true); },
        [this](){ Actions.SetFeature(true,!Actions.FeatureRequested(true)); });
    PenaltyChoice = FeatureToggle(TEXT("Penalties"), [this](){ return Actions.FeatureRequested(false); },
        [this](){ Actions.SetFeature(false,!Actions.FeatureRequested(false)); });
    PersonaChoice->SetToolTipText(FText::FromString(TEXT("Individual driving styles, ability and risk preferences. Spectator mode only.")));
    PenaltyChoice->SetToolTipText(FText::FromString(TEXT("Incident reviews, penalties and official race results. Spectator mode only.")));
    return Panel(SNew(SVerticalBox)
        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,7)[Text(TEXT("03  /  SIMULATION FEATURES"),12,Muted,true)]
        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,7)
        [SNew(SHorizontalBox)
            + SHorizontalBox::Slot().FillWidth(1.f).Padding(0,0,6,0)[PersonaChoice.ToSharedRef()]
            + SHorizontalBox::Slot().FillWidth(1.f)[PenaltyChoice.ToSharedRef()]]
        + SVerticalBox::Slot().AutoHeight()
        [Text(TEXT("Saved for next time  /  garage and test drive use neither feature"),12,Muted)], FMargin(16.f));
}

void SRaceStartMenu::Construct(const FArguments&, FRaceStartActions InActions)
{
    Actions = MoveTemp(InActions);
    Refresh();
    const auto ClearChoice = Option(TEXT("Clear"),Lime,[this](){ return !Setup().Weather; },[this](){ return SetWeather(false); });
    RainChoice = Option(TEXT("Light rain"),Ice,[this](){ return Setup().Weather!=0; },[this](){ return SetWeather(true); });
    DamageChoice = SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
        .ContentPadding(FMargin(14,9)).OnClicked_Lambda([this](){ return ToggleDamage(); })
        [
            SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13))
            .ColorAndOpacity_Lambda([this]() -> FSlateColor { return Setup().Damage ? Red : Muted; })
            .Text_Lambda([this](){ return FText::FromString(Setup().Damage ? TEXT("Damage on  [D]") : TEXT("Damage off  [D]")); })
        ];
    DamageChoice->SetToolTipText(FText::FromString(TEXT("Strong car-to-car impacts can reduce power when enabled. Contact forces are always active.")));
    GarageChoice = Command(TEXT("GARAGE  [V]"),[this](){ return OpenGarage(); });
    GarageChoice->SetToolTipText(FText::FromString(TEXT("View each car in 360 degrees. Press Enter in the garage to test drive.")));
    SetupChoice = SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
        .ContentPadding(FMargin(24,16)).OnClicked_Lambda([this](){ return OpenSetup(); })
        [Text(TEXT("RACE SETUP  [ENTER / C]"),18,Lime,true)];
    SetupChoice->SetToolTipText(FText::FromString(TEXT("Choose the class, laps, cars and other race settings, then start the race.")));

    const auto SingleChoice = Option(TEXT("Single race"),Lime,[this](){ return !Setup().Series; },[this](){ return SetSeries(false); });
    const auto SeriesChoice = Option(TEXT("Series"),Gold,[this](){ return Setup().Series!=0; },[this](){ return SetSeries(true); });
    const auto NewSeriesChoice = SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
        .ContentPadding(FMargin(14,9)).OnClicked_Lambda([this](){ return StartNewSeries(); })
        .Visibility_Lambda([this](){ return Setup().Series && SeriesRaces>0 ? EVisibility::Visible : EVisibility::Hidden; })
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
                SNew(SBox).WidthOverride(1000.f)
                [
                    SNew(SVerticalBox)
                    + SVerticalBox::Slot().AutoHeight()[Text(TEXT("LIVE RACE BROADCAST  /  AOYAMA RING"),13,Red,true)]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,1,0,19)[Text(TEXT("Race Spectator"),48,Paper,true)]
                    + SVerticalBox::Slot().AutoHeight()
                    [Panel(SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
                        [
                            SNew(SVerticalBox)
                            + SVerticalBox::Slot().AutoHeight()[Text(TEXT("01  /  NEXT RACE"),12,Muted,true)]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,7,0,0)
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",21)).ColorAndOpacity(Paper).AutoWrapText(true)
                                .Text_Lambda([this](){ return FText::FromString(SummaryText); })]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,4,0,0)
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Muted)
                                .Text_Lambda([this](){ return FText::FromString(RaceSetupRules::CarsTitle(Setup().Cars)+TEXT("  /  ")+PitText); })]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,5,0,0)
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Gold).AutoWrapText(true)
                                .Visibility_Lambda([this](){ return WarningText().IsEmpty() ? EVisibility::Collapsed : EVisibility::Visible; })
                                .Text_Lambda([this](){ return FText::FromString(WarningText()); })]
                        ]
                        + SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(20,0,0,0)[SetupChoice.ToSharedRef()], FMargin(20.f))]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,9,0,0)
                    [Panel(SNew(SVerticalBox)
                        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,7)[Text(TEXT("02  /  WEATHER & DAMAGE  [R / D]"),12,Muted,true)]
                        + SVerticalBox::Slot().AutoHeight()
                        [SNew(SHorizontalBox)
                            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,6,0)[ClearChoice]
                            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,9,0)[RainChoice.ToSharedRef()]
                            + SHorizontalBox::Slot().AutoWidth()[DamageChoice.ToSharedRef()]
                            + SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center).Padding(14,0,0,0)
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Muted)
                                .Text_Lambda([this](){ return FText::FromString(IsClass(FRaceSetup::Mixed)
                                    ? (Setup().Weather ? TEXT("Wet surface  /  the tyres of each class") : TEXT("Dry surface  /  the tyres of each class"))
                                    : IsClass(FRaceSetup::Road)
                                    ? (Setup().Weather ? TEXT("Wet surface  /  treaded road tyres") : TEXT("Dry surface  /  treaded road tyres"))
                                    : (Setup().Weather ? TEXT("Wet surface  /  rain tyres") : TEXT("Dry surface  /  slick tyres"))); })]], FMargin(16.f))]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,9,0,0)
                    [MakeFeaturePanel()]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,9,0,0)
                    [Panel(SNew(SVerticalBox)
                        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,7)[Text(TEXT("04  /  RACE MODE  [S]"),12,Muted,true)]
                        + SVerticalBox::Slot().AutoHeight()
                        [SNew(SHorizontalBox)
                            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,6,0)[SingleChoice]
                            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,14,0)[SeriesChoice]
                            + SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Muted)
                                .Text_Lambda([this](){ return FText::FromString(Setup().Series ? SeriesText : FString(TEXT("One race on its own, new drivers every time"))); })]
                            + SHorizontalBox::Slot().AutoWidth()[NewSeriesChoice]], FMargin(16.f))]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,9,0,0)
                    [Panel(SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
                        [SNew(SVerticalBox)
                            + SVerticalBox::Slot().AutoHeight()[Text(TEXT("05  /  GARAGE"),12,Muted,true)]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,5,0,0)
                            [Text(TEXT("Explore the selected class and take a car for a test drive."),13,Paper)]]
                        + SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[GarageChoice.ToSharedRef()], FMargin(16,10))]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,11,0,0)
                    [SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f)
                        [SNew(SVerticalBox)
                            + SVerticalBox::Slot().AutoHeight()
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",12)).ColorAndOpacity(Muted)
                                .Text_Lambda([this](){ return Actions.DisplayStatus(); })]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,5,0,0)
                            [Text(TEXT("Select the class and distance in Race Setup, then Start Race."),12,Muted)]]
                        + SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0,0,14,0)
                        [Text(TEXT("F9  Resolution     F10  Window mode     Esc  Exit"),12,Muted)]
                        + SHorizontalBox::Slot().AutoWidth()[Control(TEXT("Settings  [F8]"),[this](){ Actions.Settings(); })]]
                ]
            ]
        ]
    ];
}

FString SRaceStartMenu::WarningText() const
{
    if (Reason) return ReasonText;
    return Actions.Notice ? Actions.Notice() : FString();
}

void SRaceStartMenu::Refresh()
{
    Shown = Setup();
    Reason = RaceSetupRules::Reason(Shown);
    ReasonText = Reason ? RaceSetupRules::Words(Reason) : FString();
    PitText = RaceSetupRules::PitWords(Shown);
    SummaryText = RaceSetupRules::Summary(Shown);
    SeriesRaces = Shown.Series && Actions.SeriesProgress ? Actions.SeriesProgress(SeriesText) : 0;
}

void SRaceStartMenu::Tick(const FGeometry& Geometry, double Now, float Delta)
{
    SCompoundWidget::Tick(Geometry, Now, Delta);
    if (Shown == Setup()) return;
    bConfirmNewSeries = false;
    Refresh();
}

FReply SRaceStartMenu::SetSeries(bool bOn)
{
    Setup().Series = bOn;
    return FReply::Handled();
}

FReply SRaceStartMenu::StartNewSeries()
{
    // The points of a series under way are lost, so it takes a second press.
    if (!Setup().Series || SeriesRaces==0) return FReply::Handled();
    if (!bConfirmNewSeries) { bConfirmNewSeries = true; return FReply::Handled(); }
    bConfirmNewSeries = false;
    if (Actions.NewSeries) Actions.NewSeries();
    Refresh();
    return FReply::Handled();
}

FReply SRaceStartMenu::OpenGarage()
{
    if (Actions.Garage) Actions.Garage();
    return FReply::Handled();
}

FReply SRaceStartMenu::OpenSetup()
{
    if (Actions.EditSetup) Actions.EditSetup();
    return FReply::Handled();
}

FReply SRaceStartMenu::SetWeather(bool bRain)
{
    Setup().Weather = bRain;
    return FReply::Handled();
}

FReply SRaceStartMenu::ToggleDamage()
{
    Setup().Damage = !Setup().Damage;
    return FReply::Handled();
}

FReply SRaceStartMenu::OnKeyDown(const FGeometry&, const FKeyEvent& Event)
{
	if (Event.IsRepeat()) return FReply::Unhandled();
	const FKey Key = Event.GetKey();
    if (Key==EKeys::Enter || Key==EKeys::C) return OpenSetup();
    if (Key==EKeys::V) return OpenGarage();
    if (Key==EKeys::S) return SetSeries(!Setup().Series);
    if (Key==EKeys::N) return StartNewSeries();
    if (Key==EKeys::R) return SetWeather(!Setup().Weather);
	else if (Key == EKeys::D) return ToggleDamage();
	else if (Key == EKeys::Escape) Actions.Exit();
	else if (Key == EKeys::F8) Actions.Settings();
    else if (Key == EKeys::F9) Actions.CycleResolution();
	else if (Key == EKeys::F10) Actions.CycleWindowMode();
	else return FReply::Unhandled();
	return FReply::Handled();
}

bool SRaceStartMenu::RunFeatureInputCheck()
{
    const auto Click = [](const TSharedPtr<SButton>& Button)
    {
        const FGeometry& G=Button->GetCachedGeometry();
        const FVector2D Point=G.LocalToAbsolute(G.GetLocalSize()*.5f);
        const TSet<FKey> Buttons{EKeys::LeftMouseButton};
        return Button->OnMouseButtonDown(G,FPointerEvent(0,Point,Point,Buttons,EKeys::LeftMouseButton,0.f,FModifierKeysState())).IsEventHandled();
    };
    const bool Persona=Actions.FeatureRequested(true), Penalty=Actions.FeatureRequested(false);
    const bool bEveryCombination=Click(PersonaChoice) && Actions.FeatureRequested(true)!=Persona && Actions.FeatureRequested(false)==Penalty
        && Click(PenaltyChoice) && Actions.FeatureRequested(true)!=Persona && Actions.FeatureRequested(false)!=Penalty
        && Click(PersonaChoice) && Actions.FeatureRequested(true)==Persona && Actions.FeatureRequested(false)!=Penalty
        && Click(PenaltyChoice) && Actions.FeatureRequested(true)==Persona && Actions.FeatureRequested(false)==Penalty;
    // Leave a deliberately mixed selection in the isolated QA file, including
    // explicit OFF despite a true CLI default on the next open.
    return bEveryCombination
        && (!Actions.FeatureRequested(true) || Click(PersonaChoice))
        && (Actions.FeatureRequested(false) || Click(PenaltyChoice))
        && !Actions.FeatureRequested(true) && Actions.FeatureRequested(false);
}

bool SRaceStartMenu::RunOpenSetupCheck(bool bMouse)
{
    const auto Press = [this](const FKey& Key)
    {
        return OnKeyDown(GetCachedGeometry(), FKeyEvent(Key,FModifierKeysState(),0,false,0,0)).IsEventHandled();
    };
    const FRaceSetup Before = Setup();
    // Retired shortcuts must neither choose a different race nor launch one.
    for (const FKey& Key : {EKeys::Five, EKeys::Eight, EKeys::NumPadFive, EKeys::NumPadEight, EKeys::F, EKeys::G, EKeys::T, EKeys::Y})
        if (Press(Key) || !(Setup() == Before)) return false;
    if (!bMouse) return Press(EKeys::Enter);
    if (!SetupChoice.IsValid() || !SetupChoice->IsEnabled()) return false;
    const FGeometry& G = SetupChoice->GetCachedGeometry();
    const FVector2D Point = G.LocalToAbsolute(G.GetLocalSize()*.5f);
    return SetupChoice->OnMouseButtonDown(G,FPointerEvent(0,Point,Point,TSet<FKey>{EKeys::LeftMouseButton},
        EKeys::LeftMouseButton,0.f,FModifierKeysState())).IsEventHandled();
}
