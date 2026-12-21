from pathlib import Path
def edit(name,fun):
 p=Path('ue/Source/RaceSpectator')/name
 p.write_text(fun(p.read_text(encoding='utf-8')),encoding='utf-8')
def must(s,a,b):
 assert a in s,a
 return s.replace(a,b,1)
edit('RaceHud.h',lambda s:must(s,'TFunction<void()> ToggleBoard;','TFunction<void()> ToggleBoard;\n    TFunction<void()> ToggleSettings;'))
def hud(s):
 s=must(s,'''? TEXT("マウス：見回す  Tab/Esc：カーソル  R：視点リセット") : TEXT("Tab：見回す   R：視点リセット")''','''? TEXT("マウス：見回す  Tab：下部バー  Esc：カーソル  R：視点リセット") : TEXT("Tab：下部バー／マウス操作  R：視点リセット")''')
 s=must(s,'''        {TEXT("Tab"), TEXT("助手席視点でマウス操作とカーソルを切り替え")},''','''        {TEXT("Tab"), TEXT("下部バーを表示 / 非表示。車内ではカーソルも切り替え")}, 
        {TEXT("F8"), TEXT("設定を開く / 閉じる")},'''.replace('}, \n','},\n'))
 key='\tAdd(MakeButton(TEXT("HELP"),'
 assert key in s
 s=s.replace(key,'''    // The modal takes Slate keyboard focus. Do not call ReturnFocus() after opening it.
    Add(SNew(SButton)
        .IsFocusable(false)
        .ButtonColorAndOpacity(Plain)
        .ContentPadding(FMargin(10.f, 3.f))
        .OnClicked_Lambda([A]() { if (A->ToggleSettings) { A->ToggleSettings(); } return FReply::Handled(); })
        [
            SNew(STextBlock).Font(Font(11, true)).Text(FText::FromString(TEXT("設定")))
        ]);
'''+key,1)
 return s
edit('RaceHud.cpp',hud)
def header(s):
 s=must(s,'void ToggleCockpitMouseCapture();','''void TogglePlaybackBar();
    bool PlaybackBarVisible() const;''')
 return must(s,'bool bBoardCockpit = false;','''bool bBoardCockpit = false;
    bool bShowPlayback = true;
    TOptional<bool> CabinPlaybackOverride; // otherwise the cockpit auto-hides while captured and playing''')
edit('RaceSpectatorGameMode.h',header)
def gm(s):
 s=must(s,'HudActions->ToggleBoard = [this]() { ToggleBoard(); };','''HudActions->ToggleBoard = [this]() { ToggleBoard(); };
    HudActions->ToggleSettings = [this]() { ToggleSettings(); };''')
 s=must(s,'&ARaceSpectatorGameMode::ToggleCockpitMouseCapture','&ARaceSpectatorGameMode::TogglePlaybackBar')
 s=must(s,'M.bShowControls = !bInCabin || !bCockpitMouseCaptured || bPaused || M.bShowHelp;','M.bShowControls = PlaybackBarVisible();')
 s=must(s,'    SetCockpitMouseCapture(bEnabled && !HudModel->bShowHelp);','    SetCockpitMouseCapture(bEnabled && !HudModel->bShowHelp && !SettingsPanel && !CabinPlaybackOverride.Get(false));')
 s=must(s,'''void ARaceSpectatorGameMode::ToggleCockpitMouseCapture()
{
    if(bCockpit && !HudModel->bShowHelp) SetCockpitMouseCapture(!bCockpitMouseCaptured);
}''','''bool ARaceSpectatorGameMode::PlaybackBarVisible() const
{
    if (!bCockpit || bInspect || !VenueOverview.IsEmpty()) { return bShowPlayback; }
    return CabinPlaybackOverride.Get(!bCockpitMouseCaptured || bPaused || HudModel->bShowHelp);
}

void ARaceSpectatorGameMode::TogglePlaybackBar()
{
    if (StartMenu || SettingsPanel) { return; }
    const bool bShow = !PlaybackBarVisible();
    if (bCockpit && !bInspect && VenueOverview.IsEmpty())
    {
        CabinPlaybackOverride = bShow;
        SetCockpitMouseCapture(!bShow && !HudModel->bShowHelp);
    }
    else
    {
        bShowPlayback = bShow;
    }
    HudModel->bShowControls = bShow;
}''')
 s=must(s,'''    if(HudModel->bShowHelp) SetCockpitMouseCapture(false);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op help=%d"), HudModel->bShowHelp ? 1 : 0);''','''    if(HudModel->bShowHelp) SetCockpitMouseCapture(false);
    else if (bCockpit && !bInspect && VenueOverview.IsEmpty() && !SettingsPanel
        && CabinPlaybackOverride.IsSet() && !CabinPlaybackOverride.GetValue())
        SetCockpitMouseCapture(true);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op help=%d"), HudModel->bShowHelp ? 1 : 0);''')
 s=must(s,'''    else if(Op==TEXT("settingspanel")) { ToggleSettings(); }''','''    else if(Op==TEXT("settingspanel")) { ToggleSettings(); }
    else if(Op==TEXT("hudsettings"))
    {
        if (Hud && PlaybackBarVisible() && !bCockpitMouseCaptured && HudActions->ToggleSettings)
            HudActions->ToggleSettings();
    }''')
 s=must(s,'''*M.RacePhase, *M.StoryLabel, *M.StoryDrivers, *M.StoryMetric);
            FFileHelper::SaveStringToFile(Line,''','''*M.RacePhase, *M.StoryLabel, *M.StoryDrivers, *M.StoryMetric);
            const APlayerController* PC = GetWorld()->GetFirstPlayerController();
            Line.RemoveFromEnd(TEXT("\\n"));
            Line += FString::Printf(TEXT("\\tcapture=%d\\tcursor=%d\\tsettings=%d\\n"),
                bCockpitMouseCaptured, PC && PC->bShowMouseCursor, SettingsPanel.IsValid());
            FFileHelper::SaveStringToFile(Line,''')
 s=must(s,'const FString Line = FString::Printf(\n                TEXT("%s','FString Line = FString::Printf(\n                TEXT("%s')
 return s
edit('RaceSpectatorGameMode.cpp',gm)
