#include "RaceStartMenu.h"
#include "RaceFiles.h"
#include "Styling/SlateTypes.h"

#include "Brushes/SlateColorBrush.h"
#include "InputCoreTypes.h"
#include "Input/Events.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScaleBox.h"
#include "Widgets/Layout/SScrollBox.h"
#include "RaceSettingsWidgets.h"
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

void SRaceGarageOverlay::Construct(const FArguments&, TFunction<FText()> InTitle, TFunction<FText()> InDetail, FString InHint, FRaceGarageActions InActions)
{
    Actions=MoveTemp(InActions);
    static const FSlateColorBrush BrowseShade(FLinearColor(.012f,.018f,.03f,.92f));
    if (Actions.bBrowse)
    {
        SetVisibility(EVisibility::SelfHitTestInvisible);
        const TSharedRef<bool> CatalogShown=MakeShared<bool>(true);
        ChildSlot
        [
            SNew(SVerticalBox).Visibility(EVisibility::SelfHitTestInvisible)
            + SVerticalBox::Slot().FillHeight(1.f).Padding(18,14,18,0)
            [SNew(SHorizontalBox).Visibility(EVisibility::SelfHitTestInvisible)
                + SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Top)
                [SNew(SVerticalBox)
                    + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Left).Padding(0,0,0,4)
                    [SNew(SButton).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(9,6))
                        .OnClicked_Lambda([CatalogShown](){ *CatalogShown=!*CatalogShown; return FReply::Handled(); })
                        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Paper)
                            .Text_Lambda([CatalogShown](){ return FText::FromString(*CatalogShown ? TEXT("Hide catalog") : TEXT("Show catalog")); })]]
                    + SVerticalBox::Slot().AutoHeight()
                    [SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
                        .Visibility_Lambda([CatalogShown](){ return *CatalogShown ? EVisibility::Visible : EVisibility::Collapsed; })
                        [SNew(SBox).WidthOverride(480.f).HeightOverride(880.f)
                            [SNew(SBorder).BorderImage(&BrowseShade).Padding(FMargin(14,12))[MakeCatalog()]]]]]
                + SHorizontalBox::Slot().FillWidth(1.f)
                [SNew(SBox).Visibility(EVisibility::HitTestInvisible).HAlign(HAlign_Right).VAlign(VAlign_Top)
                    [SNew(SBorder).BorderImage(&BrowseShade).Padding(FMargin(16,10))
                        [SNew(SVerticalBox)
                            + SVerticalBox::Slot().AutoHeight()[Text(TEXT("SHOWROOM   /   SELECT A VEHICLE"),12,Lime,true)]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,4,0,0)
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",22)).ColorAndOpacity(Paper)
                                .Text_Lambda([InTitle](){ return InTitle(); })]
                            + SVerticalBox::Slot().AutoHeight().Padding(0,5,0,0)
                            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",12)).ColorAndOpacity(Muted)
                                .Text_Lambda([InDetail](){ return InDetail(); })]]]]]
            + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center).Padding(16,8,16,20)
            [SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
                [SNew(SBorder).BorderImage(&BrowseShade).Padding(FMargin(14,9))[MakeGarageControls()]]]
        ];
        return;
    }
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

TSharedRef<SWidget> SRaceGarageOverlay::MakeCatalog()
{
    using RaceSettingsWidgets::TextButton;
    static const TCHAR* Labels[]={TEXT("GT3 [1]"),TEXT("F1 [2]"),TEXT("Road Sport [3]")};
    const auto Always=[](){return true;};
    const auto Never=[](){return false;};
    auto Classes=SNew(SHorizontalBox);
    for (uint32 C=0; C<3; ++C)
    {
        auto Button=TextButton(8.f,[C](){ return FString(Labels[C]); },[this,C](){ return Actions.Class==C; },Always,
            [this,C](){ if(Actions.ChooseClass) Actions.ChooseClass(C); },false,Lime);
        ClassChoices[C]=Button;
        Classes->AddSlot().FillWidth(1.f).Padding(0,0,C==2 ? 0.f : 4.f,0)[Button];
    }
    auto Rows=SNew(SVerticalBox);
    for (int32 I=0; I<Actions.Entries.Num(); ++I)
    {
        const auto Selected=[this,I](){ return Actions.Selected && Actions.Selected()==I; };
        const auto Button=SNew(SButton).IsFocusable(false).HAlign(HAlign_Left).ClickMethod(EButtonClickMethod::MouseDown)
            .ContentPadding(FMargin(10,8)).ToolTipText(Actions.Entries[I])
            .ButtonColorAndOpacity_Lambda([Selected](){ return FSlateColor(Selected() ? RaceSettingsWidgets::Active : RaceSettingsWidgets::Idle); })
            .OnClicked_Lambda([this,I](){ if(Actions.Select) Actions.Select(I); return FReply::Handled(); })
            [SNew(STextBlock).Text(Actions.Entries[I]).AutoWrapText(true)
                .Font(FCoreStyle::GetDefaultFontStyle("Bold",14))
                .ColorAndOpacity_Lambda([Selected](){ return FSlateColor(Selected() ? Lime : Paper); })];
        VehicleChoices.Add(Button);
        Rows->AddSlot().AutoHeight().Padding(0,0,0,4)[Button];
    }
    BackChoice=TextButton(12.f,[](){return FString(TEXT("<  MENU [ESC]"));},Never,Always,[this](){if(Actions.Back) Actions.Back();},false);
    DriveChoice=TextButton(14.f,[](){return FString(TEXT("TEST DRIVE [ENTER]"));},Always,
        [this](){ return Actions.Selected && Actions.Entries.IsValidIndex(Actions.Selected()); },
        [this](){if(Actions.TestDrive) Actions.TestDrive();},false,Lime);
    return SNew(SVerticalBox)
        + SVerticalBox::Slot().AutoHeight()[Text(TEXT("GARAGE"),26,Paper,true)]
        + SVerticalBox::Slot().AutoHeight().Padding(0,4,0,14)
        [Text(TEXT("VEHICLE CATALOG"),12,Muted,true)]
        + SVerticalBox::Slot().AutoHeight()[Classes]
        + SVerticalBox::Slot().AutoHeight().Padding(0,12,0,5)
        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Muted)
            .Text_Lambda([this](){ return FText::FromString(FString::Printf(TEXT("%d / %d  vehicles"),Actions.Selected ? Actions.Selected()+1 : 0,Actions.Entries.Num())); })]
        + SVerticalBox::Slot().FillHeight(1.f)
        [SAssignNew(VehicleList,SScrollBox).ScrollBarAlwaysVisible(true).ConsumeMouseWheel(EConsumeMouseWheel::Always)
            + SScrollBox::Slot()[Rows]]
        + SVerticalBox::Slot().AutoHeight().Padding(0,10,0,0)[DriveChoice.ToSharedRef()]
        + SVerticalBox::Slot().AutoHeight().Padding(0,6,0,0)[BackChoice.ToSharedRef()];
}

TSharedRef<SWidget> SRaceGarageOverlay::MakeGarageControls()
{
    using RaceSettingsWidgets::TextButton;
    const auto Always=[](){return true;};
    const auto Never=[](){return false;};
    const auto Button=[&](const TCHAR* Label,TFunction<void()> Press)
    {
        return TextButton(9.f,[Label](){return FString(Label);},Never,Always,MoveTemp(Press),false);
    };
    return SNew(SVerticalBox)
        + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center).Padding(0,0,0,5)
        [Text(TEXT("Drag on the car: orbit   /   Wheel: zoom   /   Left Right: vehicle   /   F12: photo"),13,Muted)]
        + SVerticalBox::Slot().AutoHeight()
        [SNew(SHorizontalBox)
            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,5,0)[Button(TEXT("Paint [C]"),Actions.Paint)]
            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,5,0)[Button(TEXT("Seat [I]"),Actions.View)]
            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,5,0)[Button(TEXT("Studio [L]"),Actions.Studio)]
            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,5,0)[Button(TEXT("Auto [SPACE]"),Actions.Auto)]
            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,5,0)[Button(TEXT("Reset view [R]"),Actions.Reset)]
            + SHorizontalBox::Slot().AutoWidth()[Button(TEXT("Settings [F8]"),Actions.Settings)]];
}

void SRaceGarageOverlay::Tick(const FGeometry& Geometry,double Now,float Delta)
{
    SCompoundWidget::Tick(Geometry,Now,Delta);
    if (!Actions.bBrowse || !Actions.Selected || !VehicleList) return;
    const int32 Selected=Actions.Selected();
    if (Selected!=LastSelected && VehicleChoices.IsValidIndex(Selected))
    {
        LastSelected=Selected;
        VehicleList->ScrollDescendantIntoView(VehicleChoices[Selected],true);
    }
}

bool SRaceGarageOverlay::Click(const TSharedPtr<SButton>& Button)
{
    if (!Button.IsValid() || !Button->IsEnabled()) return false;
    const FGeometry& G=Button->GetCachedGeometry();
    const FVector2D Point=G.LocalToAbsolute(G.GetLocalSize()*.5f);
    return Button->OnMouseButtonDown(G,FPointerEvent(0,Point,Point,TSet<FKey>{EKeys::LeftMouseButton},
        EKeys::LeftMouseButton,0.f,FModifierKeysState())).IsEventHandled();
}
bool SRaceGarageOverlay::RunSelectCheck(int32 Index)
{
    return VehicleChoices.IsValidIndex(Index) && Click(VehicleChoices[Index]) && Actions.Selected && Actions.Selected()==Index;
}
bool SRaceGarageOverlay::RunClassCheck(uint32 Class) { return Class<3 && Click(ClassChoices[Class]); }
bool SRaceGarageOverlay::RunBackCheck() { return Click(BackChoice); }
bool SRaceGarageOverlay::RunDriveCheck() { return Click(DriveChoice); }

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
}

namespace
{
    TSharedRef<SButton> NavigationTile(const TCHAR* Title, const TCHAR* Caption, FLinearColor Accent, TFunction<FReply()> Press)
    {
        return SNew(SButton).ButtonStyle(&Tile()).IsFocusable(false).ClickMethod(EButtonClickMethod::MouseDown)
            .ContentPadding(FMargin(22,18)).OnClicked_Lambda([Press=MoveTemp(Press)](){ return Press(); })
            [SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight()[Text(Title,24,Accent,true)]
                + SVerticalBox::Slot().AutoHeight().Padding(0,6,0,0)[Text(Caption,14,Muted)]];
    }
}

void SRaceStartMenu::Construct(const FArguments&, FRaceStartActions InActions)
{
    Actions = MoveTemp(InActions);
    Refresh();
    SetupChoice = NavigationTile(TEXT("RACE SETUP  [ENTER / C]"),
        TEXT("Choose your race, rules and grid, then start the broadcast."),Lime,[this](){ return OpenSetup(); });
    GarageChoice = NavigationTile(TEXT("GARAGE  [V]"),
        TEXT("Browse every class and car, inspect the model or test drive."),Ice,[this](){ return OpenGarage(); });
    const auto Settings = NavigationTile(TEXT("SETTINGS  [F8]"),
        TEXT("Display, sound, subtitles and camera controls."),Paper,[this](){ Actions.Settings(); return FReply::Handled(); });
    ChildSlot
    [
        SNew(SBorder).BorderImage(&Background()).Padding(30.f).HAlign(HAlign_Center).VAlign(VAlign_Center)
        [
            SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
            [
                SNew(SBox).WidthOverride(1020.f)
                [
                    SNew(SVerticalBox)
                    + SVerticalBox::Slot().AutoHeight()[SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Red)
                        .Text_Lambda([this](){ return FText::FromString(TEXT("LIVE RACE BROADCAST  /  ")+FString(RaceFiles::Tracks[Setup().Track].Name).ToUpper()); })]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,1,0,22)[Text(TEXT("Race Spectator"),52,Paper,true)]
                    + SVerticalBox::Slot().AutoHeight()
                    [Panel(SNew(SVerticalBox)
                        + SVerticalBox::Slot().AutoHeight()[SetupChoice.ToSharedRef()]
                        + SVerticalBox::Slot().AutoHeight().Padding(12,12,12,1)
                        [Text(TEXT("NEXT RACE"),12,Muted,true)]
                        + SVerticalBox::Slot().AutoHeight().Padding(12,4,12,1)
                        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",17)).ColorAndOpacity(Paper).AutoWrapText(true)
                            .Text_Lambda([this](){ return FText::FromString(SummaryText); })]
                        + SVerticalBox::Slot().AutoHeight().Padding(12,2,12,4)
                        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Muted)
                            .Text_Lambda([this](){ return FText::FromString(RaceSetupRules::CarsTitle(Setup().Cars)+TEXT("  /  ")+PitText); })]
                        + SVerticalBox::Slot().AutoHeight().Padding(12,3,12,3)
                        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",13)).ColorAndOpacity(Gold).AutoWrapText(true)
                            .Visibility_Lambda([this](){ return WarningText().IsEmpty() ? EVisibility::Collapsed : EVisibility::Visible; })
                            .Text_Lambda([this](){ return FText::FromString(WarningText()); })], FMargin(12.f))]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,10,0,0)
                    [Panel(GarageChoice.ToSharedRef(), FMargin(12.f))]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,10,0,0)
                    [Panel(Settings, FMargin(12.f))]
                    + SVerticalBox::Slot().AutoHeight().Padding(0,14,0,0)
                    [SNew(SHorizontalBox)
                        + SHorizontalBox::Slot().FillWidth(1.f)
                        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",12)).ColorAndOpacity(Muted)
                            .Text_Lambda([this](){ return Actions.DisplayStatus(); })]
                        + SHorizontalBox::Slot().AutoWidth().Padding(0,0,12,0).VAlign(VAlign_Center)
                        [Text(TEXT("F9  Resolution     F10  Window mode"),12,Muted)]
                        + SHorizontalBox::Slot().AutoWidth()[Control(TEXT("Exit  [ESC]"),[this](){ Actions.Exit(); })]]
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
}

void SRaceStartMenu::Tick(const FGeometry& Geometry, double Now, float Delta)
{
    SCompoundWidget::Tick(Geometry, Now, Delta);
    if (Shown == Setup()) return;
    Refresh();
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

FReply SRaceStartMenu::OnKeyDown(const FGeometry&, const FKeyEvent& Event)
{
	if (Event.IsRepeat()) return FReply::Unhandled();
	const FKey Key = Event.GetKey();
    if (Key==EKeys::Enter || Key==EKeys::C) return OpenSetup();
    if (Key==EKeys::V) return OpenGarage();
    if (Key == EKeys::Escape) Actions.Exit();
	else if (Key == EKeys::F8) Actions.Settings();
    else if (Key == EKeys::F9) Actions.CycleResolution();
	else if (Key == EKeys::F10) Actions.CycleWindowMode();
	else return FReply::Unhandled();
	return FReply::Handled();
}

bool SRaceStartMenu::RunOpenSetupCheck(bool bMouse)
{
    const auto Press = [this](const FKey& Key)
    {
        return OnKeyDown(GetCachedGeometry(), FKeyEvent(Key,FModifierKeysState(),0,false,0,0)).IsEventHandled();
    };
    const FRaceSetup Before = Setup();
    // Retired shortcuts must neither choose a different race nor launch one.
    for (const FKey& Key : {EKeys::Five, EKeys::Eight, EKeys::NumPadFive, EKeys::NumPadEight, EKeys::F, EKeys::G, EKeys::T, EKeys::Y, EKeys::R, EKeys::D, EKeys::S, EKeys::N})
        if (Press(Key) || !(Setup() == Before)) return false;
    if (!bMouse) return Press(EKeys::Enter);
    if (!SetupChoice.IsValid() || !SetupChoice->IsEnabled()) return false;
    const FGeometry& G = SetupChoice->GetCachedGeometry();
    const FVector2D Point = G.LocalToAbsolute(G.GetLocalSize()*.5f);
    return SetupChoice->OnMouseButtonDown(G,FPointerEvent(0,Point,Point,TSet<FKey>{EKeys::LeftMouseButton},
        EKeys::LeftMouseButton,0.f,FModifierKeysState())).IsEventHandled();
}

bool SRaceStartMenu::RunOpenGarageCheck()
{
    if (!GarageChoice.IsValid() || !GarageChoice->IsEnabled()) return false;
    const FGeometry& G = GarageChoice->GetCachedGeometry();
    const FVector2D Point = G.LocalToAbsolute(G.GetLocalSize()*.5f);
    return GarageChoice->OnMouseButtonDown(G,FPointerEvent(0,Point,Point,TSet<FKey>{EKeys::LeftMouseButton},
        EKeys::LeftMouseButton,0.f,FModifierKeysState())).IsEventHandled();
}
