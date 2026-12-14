#include "RaceStartMenu.h"
#include "RoadSportRoster.h"
#include "RaceDisplayPresets.h"

#include "Brushes/SlateColorBrush.h"
#include "InputCoreTypes.h"
#include "Input/Events.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScaleBox.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/SOverlay.h"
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

void SRaceStartMenu::Construct(const FArguments&, FRaceStartActions InActions)
{
	Actions = MoveTemp(InActions);
	const auto ResolutionRow = SNew(SHorizontalBox);
	for (int32 I = 0; I < RaceDisplayPresets::Count; ++I)
	{
		const auto& P = RaceDisplayPresets::Table[I];
		ResolutionRow->AddSlot().AutoWidth().Padding(0.f, 0.f, I+1 < RaceDisplayPresets::Count ? 5.f : 0.f, 0.f)
			[Control(P.Label, [this, Size=P.Output, bUpscaled=P.bUpscaled]() { Actions.SelectResolution(Size, bUpscaled); })];
	}
	ShortRace = MakeRaceCard(5, TEXT("5 LAPS"), TEXT("NO PIT STOPS"), TEXT("Press 5 or click to start"), Lime);
	FeatureRace = MakeRaceCard(8, TEXT("8 LAPS"), TEXT("1 MANDATORY PIT STOP"),
		TEXT("Pit on laps 3-5  |  Press 8 or click"), Gold);

	ChildSlot
	[
		SNew(SBorder).BorderImage(&Background()).Padding(FMargin(24.f))
		[
			SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
			[
				SNew(SBox).WidthOverride(734.f)
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 5.f)
					[Text(TEXT("AOYAMA RING  /  GT3 + FORMULA + ROAD"), 20, Lime, true)]
					+ SVerticalBox::Slot().AutoHeight()
					[Text(TEXT("RACE SPECTATOR"), 50, Paper, true)]
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 24.f)
                    [Text(TEXT("GT3  /  Choose the weather and race format."), 20, Muted)]
                    + SVerticalBox::Slot().AutoHeight().Padding(0.f,0.f,0.f,8.f)
                    [
                        SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().AutoWidth().Padding(0,0,8,0).VAlign(VAlign_Center)
                        [Text(TEXT("WEATHER"), 14, Muted, true)]
                        + SHorizontalBox::Slot().AutoWidth().Padding(0,0,6,0)
                        [
                            SNew(SButton).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
                            .ButtonColorAndOpacity_Lambda([this](){return bRainSelected ? FLinearColor(.25f,.28f,.32f) : Lime;})
                            .OnClicked_Lambda([this](){return SetWeather(false);})
                            [Text(TEXT("晴れ / CLEAR"), 16, Paper, true)]
                        ]
                        + SHorizontalBox::Slot().AutoWidth()
                        [
                            SAssignNew(RainChoice,SButton).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
                            .ButtonColorAndOpacity_Lambda([this](){return bRainSelected ? FLinearColor(.18f,.53f,.78f) : FLinearColor(.25f,.28f,.32f);})
                            .OnClicked_Lambda([this](){return SetWeather(true);})
                            [Text(TEXT("小雨 / LIGHT RAIN"), 16, Paper, true)]
                        ]
                        + SHorizontalBox::Slot().FillWidth(1.f).Padding(10,0,0,0).VAlign(VAlign_Center)
                        [
                            SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Muted)
                            .Text_Lambda([this](){return FText::FromString(bRainSelected ?
                                TEXT("Wet tyres  |  Conditions fixed") : TEXT("Slick tyres  |  Conditions fixed"));})
                        ]
                    ]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,15)
                    [
                        SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().AutoWidth().Padding(0,0,8,0)
                        [
                            SAssignNew(DamageChoice,SButton).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
                            .OnClicked_Lambda([this](){return ToggleDamage();})
                            [
                                SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Paper)
                                .Text_Lambda([this](){return FText::FromString(bDamageSelected ?
                                    TEXT("接触ダメージ：ON") : TEXT("接触ダメージ：OFF"));})
                            ]
                        ]
                        + SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
                        [Text(TEXT("Optional  |  Severe impacts can cost power"), 13, Muted)]
                    ]
                    + SVerticalBox::Slot().AutoHeight()
                    [
                        SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 6.f, 0.f)[ShortRace.ToSharedRef()]
						+ SHorizontalBox::Slot().FillWidth(1.f).Padding(6.f, 0.f, 0.f, 0.f)[FeatureRace.ToSharedRef()]
					]
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 9.f, 0.f, 0.f)
                    [
                        SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f,0.f,6.f,0.f)
                        [
                            SAssignNew(FormulaRace,SButton).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
                            .ContentPadding(FMargin(14,9)).ButtonColorAndOpacity(FLinearColor(.045f,.15f,.23f))
                            .OnClicked_Lambda([this]() { Actions.Formula(5); return FReply::Handled(); })
                            [
                                SNew(SVerticalBox)
                                + SVerticalBox::Slot().AutoHeight()
                                [Text(TEXT("F   /   FORMULA   ·   5 LAPS"), 18, Lime, true)]
                                + SVerticalBox::Slot().AutoHeight().Padding(0,3,0,0)
                                [Text(TEXT("AX-26  /  DRY  /  NO STOPS"), 14, Paper, true)]
                            ]
                        ]
                        + SHorizontalBox::Slot().FillWidth(1.f).Padding(6.f,0.f,0.f,0.f)
                        [
                            SAssignNew(FormulaFeature,SButton).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
                            .ContentPadding(FMargin(14,9)).ButtonColorAndOpacity(FLinearColor(.045f,.15f,.23f))
                            .OnClicked_Lambda([this]() { Actions.Formula(8); return FReply::Handled(); })
                            [
                                SNew(SVerticalBox)
                                + SVerticalBox::Slot().AutoHeight()
                                [Text(TEXT("G   /   FORMULA   ·   8 LAPS"), 18, Lime, true)]
                                + SVerticalBox::Slot().AutoHeight().Padding(0,3,0,0)
                                [Text(TEXT("AX-26  /  DRY  /  1 STOP L3-5"), 14, Paper, true)]
                            ]
                        ]
                    ]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,9,0,0)
                    [
                        SAssignNew(RoadRace,SButton).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
                        .ContentPadding(FMargin(14,9)).ButtonColorAndOpacity(FLinearColor(.14f,.115f,.045f))
                        .OnClicked_Lambda([this]() { Actions.Road(); return FReply::Handled(); })
                        [
                            SNew(SVerticalBox)
                            + SVerticalBox::Slot().AutoHeight()
                            [Text(TEXT("T   /   ROAD SPORT   ·   5 LAPS"),18,Gold,true)]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,3,0,0)
                            [Text(*FString::Printf(TEXT("%d MODELS  /  NO PITS  /  FASTEST AT THE BACK"),RoadSportRoster::FamilyCount),14,Paper,true)]
                        ]
                    ]
                    + SVerticalBox::Slot().AutoHeight().Padding(0.f, 13.f, 0.f, 8.f)
					[
						SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold", 14))
							.ColorAndOpacity(Muted).Text_Lambda([this]() { return Actions.DisplayStatus(); })
					]
					+ SVerticalBox::Slot().AutoHeight()
					[
						ResolutionRow
					]
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 5.f, 0.f, 0.f)
					[
						SNew(SHorizontalBox)
						+ SHorizontalBox::Slot().AutoWidth().Padding(0.f, 0.f, 5.f, 0.f)
						[Control(TEXT("Windowed"), [this]() { Actions.SelectWindowMode(EWindowMode::Windowed); })]
						+ SHorizontalBox::Slot().AutoWidth().Padding(0.f, 0.f, 5.f, 0.f)
						[Control(TEXT("Borderless"), [this]() { Actions.SelectWindowMode(EWindowMode::WindowedFullscreen); })]
						+ SHorizontalBox::Slot().AutoWidth()
						[Control(TEXT("Fullscreen"), [this]() { Actions.SelectWindowMode(EWindowMode::Fullscreen); })]
					]
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 12.f, 0.f, 0.f)
					[
                        SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().AutoWidth()[Control(TEXT("設定  F8"),[this](){Actions.Settings();})]
                        + SHorizontalBox::Slot().AutoWidth().Padding(12,0,0,0).VAlign(VAlign_Center)
                            [Text(TEXT("F9  Resolution    F10  Window mode    Esc  Exit"),13,Muted)]
                    ]
				]
			]
		]
	];
}

TSharedRef<SButton> SRaceStartMenu::MakeRaceCard(uint32 Laps, const TCHAR* Title, const TCHAR* Rule,
	const TCHAR* Extra, const FLinearColor& Accent)
{
	return SNew(SButton)
		.ClickMethod(EButtonClickMethod::MouseDown)
		.ContentPadding(FMargin(22.f, 15.f))
		.ButtonColorAndOpacity(FLinearColor(0.20f, 0.24f, 0.29f))
		.OnClicked_Lambda([this, Laps]()
		{
			Actions.Start(Laps);
			return FReply::Handled();
		})
		[
			SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight()[Text(Title, 39, Accent, true)]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 4.f, 0.f, 0.f)[Text(Rule, 17, Paper, true)]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 12.f, 0.f, 0.f)[Text(Extra, 14, Muted)]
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
