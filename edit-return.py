from pathlib import Path
p=Path('build/immersion3-root/ue/Source/RaceSpectator')
def edit(name, changes):
 q=p/name
 s=q.read_text(encoding='utf-8')
 for a,b in changes:
  if s.count(a)!=1: raise SystemExit(f'{name}: expected 1, got {s.count(a)} for {a[:90]}')
  s=s.replace(a,b)
 q.write_text(s,encoding='utf-8',newline='')
edit('RaceStartMenu.h',[('class SRaceStartMenu :', '''class SRaceMenuReturnPrompt : public SCompoundWidget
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

class SRaceStartMenu :''')])
edit('RaceStartMenu.cpp',[('void SRaceStartMenu::Construct', '''void SRaceMenuReturnPrompt::Construct(const FArguments&, TFunction<void(bool)> InChoice)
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

void SRaceStartMenu::Construct''')])
edit('RaceHud.h',[('    TFunction<void()> ToggleSettings;','    TFunction<void()> ToggleSettings;\n    TFunction<void()> OpenStartMenu;')])
edit('RaceHud.cpp',[('\tAdd(MakeButton(TEXT("HELP"),', '''    Add(SNew(SButton)
        .IsFocusable(false)
        .ButtonColorAndOpacity(Plain)
        .ContentPadding(FMargin(10.f,3.f))
        .OnClicked_Lambda([A]() { if(A->OpenStartMenu) A->OpenStartMenu(); return FReply::Handled(); })
        [SNew(STextBlock).Font(Font(11,true)).Text(FText::FromString(TEXT("MENU")))]);
\tAdd(MakeButton(TEXT("HELP"),'''),
('TEXT("F8: Settings    J: Team radio %s    K: Commentary %s")','TEXT("Esc: Menu    F8: Settings    J: Team radio %s    K: Commentary %s")')])
edit('RaceSpectatorGameMode.h',[
('class SRaceStartMenu;','class SRaceStartMenu;\nclass SRaceMenuReturnPrompt;'),
('    void HandleEscape();','''    void HandleEscape();
    void OpenStartMenuPrompt();
    void CloseStartMenuPrompt(bool bRestore);
    void ChooseStartMenuReturn(bool bReturn);
    TSharedPtr<SRaceMenuReturnPrompt> StartMenuPrompt;
    bool bReturnToStartPending=false;
    bool bReturnPromptPriorPaused=false;
    bool bReturnPromptPriorCapture=false;
    bool bReturnPromptPriorCursor=false;
    bool bMenuRoundTripFirst=false;''')])
edit('RaceSpectatorGameMode.cpp',[
('#include "Engine/GameViewportClient.h"','#include "Engine/GameViewportClient.h"\n#include "Kismet/GameplayStatics.h"'),
('\tFParse::Value(Cmd, TEXT("SimAppRaceMenuCapture="), StartMenuCapturePath);','''    if(FParse::Value(Cmd,TEXT("SimAppMenuRoundTrip="),StartMenuReportPath))
    {
        bMenuRoundTripFirst=!UGameplayStatics::HasOption(OptionsString,TEXT("SpectatorMenuReturned"));
        StartMenuTestLaps=bMenuRoundTripFirst?8:5;
        bStartMenuTestRain=bMenuRoundTripFirst;
        bStartMenuTestDamage=false;
        bStartMenuTestMouse=bMenuRoundTripFirst;
    }
\tFParse::Value(Cmd, TEXT("SimAppRaceMenuCapture="), StartMenuCapturePath);'''),
('\tconst bool bWritten = StartMenuReportPath.IsEmpty() || FFileHelper::SaveStringToFile(Message, *StartMenuReportPath);','''    if(bMenuRoundTripFirst)
    {
        if(!bPass || !HudActions->OpenStartMenu)
        {
            Fail(TEXT("First leg of menu round trip did not start correctly"),4);
            return;
        }
        const FString First=StartMenuReportPath+TEXT(".first");
        if(!FFileHelper::SaveStringToFile(Message,*First))
        {
            Fail(TEXT("Could not write first leg of menu round trip"),4);
            return;
        }
        const bool bWasPaused=bPaused;
        HandleEscape();
        if(!StartMenuPrompt || !bPaused)
        {
            Fail(TEXT("Escape did not show and pause the return prompt"),4);
            return;
        }
        FKeyEvent Cancel(EKeys::Escape,FModifierKeysState(),0,false,0,0);
        StartMenuPrompt->OnKeyDown(StartMenuPrompt->GetCachedGeometry(),Cancel);
        if(StartMenuPrompt || bPaused!=bWasPaused || bReturnToStartPending)
        {
            Fail(TEXT("Cancel did not restore playback"),4);
            return;
        }
        HudActions->OpenStartMenu();
        if(!StartMenuPrompt)
        {
            Fail(TEXT("Bottom menu action did not show the prompt"),4);
            return;
        }
        FKeyEvent Confirm(EKeys::Enter,FModifierKeysState(),0,false,0,0);
        StartMenuPrompt->OnKeyDown(StartMenuPrompt->GetCachedGeometry(),Confirm);
        if(!bReturnToStartPending)
        {
            Fail(TEXT("Confirm did not queue a return to the start menu"),4);
            return;
        }
        StartMenuTestLaps=0;
        return;
    }
\tconst bool bWritten = StartMenuReportPath.IsEmpty() || FFileHelper::SaveStringToFile(Message, *StartMenuReportPath);'''),
('\tSuper::Tick(DeltaSeconds);\n\tRefreshDisplayRenderScale();','''\tSuper::Tick(DeltaSeconds);
    if(bReturnToStartPending)
    {
        bReturnToStartPending=false;
        const FString Map=UGameplayStatics::GetCurrentLevelName(this,true);
        if(Map.IsEmpty())
        {
            CloseStartMenuPrompt(true);
            return;
        }
        RaceAudio.SaveSettings();
        // Non-seamless travel gives the next race a new world, worker, replay and widget tree.
        // EndPlay releases the current recording, render actors and input before the new menu.
        UGameplayStatics::OpenLevel(this,FName(*Map),true,
            bMenuRoundTripFirst?TEXT("SpectatorMenuReturned=1"):TEXT(""));
        return;
    }
\tRefreshDisplayRenderScale();'''),
('    HudActions->ToggleSettings = [this]() { ToggleSettings(); };','    HudActions->ToggleSettings = [this]() { ToggleSettings(); };\n    HudActions->OpenStartMenu = [this]() { OpenStartMenuPrompt(); };'),
('    GT3RearView.Stop(GetWorld());\n    if(SettingsPanel) CloseSettings(false);','    GT3RearView.Stop(GetWorld());\n    CloseStartMenuPrompt(false);\n    if(SettingsPanel) CloseSettings(false);'),
('void ARaceSpectatorGameMode::HandleEscape()\n{','''void ARaceSpectatorGameMode::OpenStartMenuPrompt()
{
    if(StartMenu || SettingsPanel || StartMenuPrompt || bReturnToStartPending || !Worker || Phase==EPhase::Done) return;
    auto* World=GetWorld();
    auto* Viewport=World?World->GetGameViewport():nullptr;
    auto* PC=World?World->GetFirstPlayerController():nullptr;
    if(!Viewport || !PC) return;
    bReturnPromptPriorPaused=bPaused;
    bReturnPromptPriorCapture=bCockpitMouseCaptured;
    bReturnPromptPriorCursor=PC->bShowMouseCursor;
    if(bReturnPromptPriorCapture) SetCockpitMouseCapture(false);
    bPaused=true;
    SAssignNew(StartMenuPrompt,SRaceMenuReturnPrompt,TFunction<void(bool)>(
        [this](bool bReturn) { ChooseStartMenuReturn(bReturn); }));
    Viewport->AddViewportWidgetContent(StartMenuPrompt.ToSharedRef(),95);
    PC->bShowMouseCursor=true;
    FInputModeUIOnly Mode;
    Mode.SetWidgetToFocus(StartMenuPrompt);
    Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
    PC->SetInputMode(Mode);
    if(FSlateApplication::IsInitialized())
        FSlateApplication::Get().SetKeyboardFocus(StartMenuPrompt,EFocusCause::SetDirectly);
}

void ARaceSpectatorGameMode::CloseStartMenuPrompt(bool bRestore)
{
    if(!StartMenuPrompt) return;
    if(GetWorld() && GetWorld()->GetGameViewport())
        GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(StartMenuPrompt.ToSharedRef());
    StartMenuPrompt.Reset();
    if(!bRestore || !GetWorld()) return;
    bPaused=bReturnPromptPriorPaused;
    if(bCockpit && bReturnPromptPriorCapture) { SetCockpitMouseCapture(true); return; }
    if(auto* PC=GetWorld()->GetFirstPlayerController())
    {
        PC->bShowMouseCursor=bReturnPromptPriorCursor;
        FInputModeGameAndUI Mode;
        Mode.SetHideCursorDuringCapture(false);
        Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
        PC->SetInputMode(Mode);
        if(FSlateApplication::IsInitialized())
            FSlateApplication::Get().SetAllUserFocusToGameViewport(EFocusCause::SetDirectly);
    }
}

void ARaceSpectatorGameMode::ChooseStartMenuReturn(bool bReturn)
{
    if(!StartMenuPrompt || bReturnToStartPending) return;
    if(bReturn) bReturnToStartPending=true;
    else CloseStartMenuPrompt(true);
}

void ARaceSpectatorGameMode::HandleEscape()
{'''),
('''    if(SettingsPanel) { CloseSettings(); return; }
    // Never quit from inside the cockpit while the user is recovering the cursor.''','''    if(SettingsPanel) { CloseSettings(); return; }
    if(StartMenuPrompt) { ChooseStartMenuReturn(false); return; }
    // In the cockpit, give mouse control back before opening a menu.'''),
('''    if(bCockpit)
    {
        if(bCockpitMouseCaptured) SetCockpitMouseCapture(false);
        else SetCockpitLook(false);
        return;
    }
    Quit();
}''','''    if(bCockpit && bCockpitMouseCaptured)
    {
        SetCockpitMouseCapture(false);
        return;
    }
    OpenStartMenuPrompt();
}''')])

