from pathlib import Path
def rewrite(name,f):
 p=Path('ue/Source/RaceSpectator')/name
 p.write_text(f(p.read_text(encoding='utf-8')),encoding='utf-8')
def hud(s):
 return s.replace('FString Banner;        // centre-top message, empty = hidden','''FString Banner;        // centre-top replay notice, empty = hidden
    FString RacePhase;     // recorded grid/green/finish context, empty = hidden
    int32 RedLights = 0;
    FString StoryLabel;    // a current auto-director battle or pit-rejoin
    FString StoryDrivers;
    FString StoryMetric;''').replace('bool bShowBoard = true; // timing tower only','''bool bShowBoard = true; // actual effective timing tower visibility
    bool bShowControls = true; // defer to the physical instruments while looking around''')
rewrite('RaceHud.h',hud)
def widgets(s):
 s=s.replace('''		+ SOverlay::Slot().HAlign(HAlign_Fill).VAlign(VAlign_Bottom).Padding(24.f, 0.f, 24.f, 20.f)
		[
			MakeBar()
		]''','''        + SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Top).Padding(0.f, 83.f, 0.f, 0.f)
        [
            SNew(SBorder).BorderImage(&PanelBrush()).Padding(FMargin(12.f,6.f))
            .Visibility_Lambda([M=Model]() { return M->RacePhase.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; })
            [
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)
                [
                    SNew(STextBlock).Font(Font(12,true)).ColorAndOpacity(TextColor)
                    .Text_Lambda([M=Model]() { return FText::FromString(M->RacePhase); })
                ]
                + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center).Padding(0.f, 4.f, 0.f, 0.f)
                [
                    SNew(STextBlock).Font(Font(13,true)).ColorAndOpacity(FLinearColor(.95f,.11f,.075f))
                    .Visibility_Lambda([M=Model]() { return M->RedLights>0 ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
                    .Text_Lambda([M=Model]()
                    {
                        FString S;
                        for (int32 I=0; I<5; ++I) { S += I<M->RedLights ? TEXT("● ") : TEXT("○ "); }
                        return FText::FromString(S);
                    })
                ]
            ]
        ]
        + SOverlay::Slot().HAlign(HAlign_Right).VAlign(VAlign_Bottom).Padding(0.f,0.f,28.f,119.f)
        [
            SNew(SBorder).BorderImage(&PanelBrush()).Padding(FMargin(14.f,8.f))
            .Visibility_Lambda([M=Model]() { return M->StoryLabel.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; })
            [
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight()
                [
                    SNew(STextBlock).Font(Font(11,true)).ColorAndOpacity(FocusColor)
                    .Text_Lambda([M=Model]() { return FText::FromString(M->StoryLabel); })
                ]
                + SVerticalBox::Slot().AutoHeight().Padding(0.f,3.f)
                [
                    SNew(STextBlock).Font(Font(17,true)).ColorAndOpacity(TextColor)
                    .Text_Lambda([M=Model]() { return FText::FromString(M->StoryDrivers); })
                ]
                + SVerticalBox::Slot().AutoHeight()
                [
                    SNew(STextBlock).Font(Font(11)).ColorAndOpacity(TextColor)
                    .Text_Lambda([M=Model]() { return FText::FromString(M->StoryMetric); })
                ]
            ]
        ]
		+ SOverlay::Slot().HAlign(HAlign_Fill).VAlign(VAlign_Bottom).Padding(24.f, 0.f, 24.f, 20.f)
		[
            SNew(SBox)
            .Visibility_Lambda([M=Model]() { return M->bShowControls ? EVisibility::SelfHitTestInvisible : EVisibility::Collapsed; })
			[MakeBar()]
		]''')
 assert 'StoryLabel.IsEmpty' in s
 return s
rewrite('RaceHud.cpp',widgets)
def header(s):
 return s.replace('bool bNoHud = false;','''bool bNoHud = false;
    bool bBoardOutside = true;
    bool bBoardCockpit = false;''').replace('void UpdateHud();','''void UpdateHud();
    void UpdateBroadcastHud(FHudModel& Model, int64 Frame, const FSimFrame& F, bool bFinal);''')
rewrite('RaceSpectatorGameMode.h',header)
def gm(s):
 s=s.replace('''	FHudModel& M = *HudModel;
    M.bRaceMuted''','''	FHudModel& M = *HudModel;
    const bool bInCabin = bCockpit && !bInspect && VenueOverview.IsEmpty();
    M.bShowBoard = bInCabin ? bBoardCockpit : bBoardOutside;
    M.bShowControls = !bInCabin || !bCockpitMouseCaptured || bPaused || M.bShowHelp;
    M.RacePhase.Reset();
    M.RedLights = 0;
    M.StoryLabel.Reset();
    M.StoryDrivers.Reset();
    M.StoryMetric.Reset();
    M.bRaceMuted''')
 s=s.replace('''	const bool bFinal = LeaderFinishFrame >= 0 && FrameIdx >= LeaderFinishFrame;
	int32 Row = 0;''','''	const bool bFinal = LeaderFinishFrame >= 0 && FrameIdx >= LeaderFinishFrame;
    UpdateBroadcastHud(M,FrameIdx,F,bFinal);
	int32 Row = 0;''')
 s=s.replace('''	HudModel->bShowBoard = !HudModel->bShowBoard;''','''    bool& Preference = bCockpit && !bInspect && VenueOverview.IsEmpty() ? bBoardCockpit : bBoardOutside;
    Preference = !Preference;
    HudModel->bShowBoard = Preference;''')
 i=s.index('double ARaceSpectatorGameMode::TimeBehind')
 s=s[:i]+'''void ARaceSpectatorGameMode::UpdateBroadcastHud(FHudModel& M, int64 Frame, const FSimFrame& F, bool bFinal)
{
    if (Phase != EPhase::Playing) { return; }
    const bool bGreenKnown = F.GreenTick != TNumericLimits<uint64>::Max();
    if ((!bGreenKnown || F.SimTick < F.GreenTick) && F.CarCount > 0)
    {
        M.RacePhase = FString::Printf(TEXT("STARTING GRID  |  %u CARS"), F.CarCount);
        M.RedLights = FVenueFacilities::RedCount(F.SimTick, F.GreenTick);
        return;
    }
    if (bGreenKnown && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick < SimFrameHz * 3 / 2)
    {
        M.RacePhase = TEXT("GREEN FLAG");
        return;
    }
    if (bFinal)
    {
        int32 Flagged = 0, Racing = 0;
        for (uint32 I=0; I<F.CarCount; ++I)
        {
            const SimCarStatus& S = F.Status[I];
            if (!FlagFrame.IsValidIndex(static_cast<int32>(S.car))) { continue; }
            if (FlagFrame[S.car] >= 0 && FlagFrame[S.car] <= Frame) { ++Flagged; }
            else if (S.run_state == SIM_RUN_RUNNING) { ++Racing; }
        }
        const int32 Subject = bHasAppliedShot ? AppliedShot.Car : FocusCar;
        const bool bSubjectChecked = FlagFrame.IsValidIndex(Subject)
            && FlagFrame[Subject] >= 0 && FlagFrame[Subject] <= Frame;
        if (bSubjectChecked && Racing > 0)
            M.RacePhase = FString::Printf(TEXT("#%d COOLDOWN  |  %d STILL RACING"), Subject + 1, Racing);
        else if (Racing > 0)
            M.RacePhase = FString::Printf(TEXT("CHEQUERED  |  %d FINISHED  |  %d STILL RACING"), Flagged, Racing);
        else if (bSubjectChecked)
            M.RacePhase = FString::Printf(TEXT("#%d COOLDOWN  |  FINAL RESULT"), Subject + 1);
        else
            M.RacePhase = TEXT("FINAL RESULT");
        return;
    }

    if (!bUseDirector || !Director || Director->IsManual() || bInspect || bCockpit
        || !VenueOverview.IsEmpty() || !bHasAppliedShot || Track.Length <= 0.0) { return; }
    const FShot& Shot = AppliedShot;
    const EBroadcastFocus Focus = Shot.BroadcastFocus;
    const bool bBattle = Focus == EBroadcastFocus::Closing || Focus == EBroadcastFocus::SideBySide
        || Focus == EBroadcastFocus::Settling;
    const bool bPit = Focus == EBroadcastFocus::PitRejoin || Focus == EBroadcastFocus::PitRival;
    if ((!bBattle && !bPit) || Shot.FocusCar < 0 || Shot.FocusRival < 0
        || Shot.FocusCar == Shot.FocusRival) { return; }
    const auto* A = FindStatus(F, static_cast<uint32>(Shot.FocusCar));
    const auto* B = FindStatus(F, static_cast<uint32>(Shot.FocusRival));
    if (!A || !B || A->run_state != SIM_RUN_RUNNING || B->run_state != SIM_RUN_RUNNING) { return; }
    if (!FMath::IsFinite(A->s) || !FMath::IsFinite(B->s) || !A->position || !B->position) { return; }
    double D = (static_cast<double>(A->laps) - static_cast<double>(B->laps)) * Track.Length + A->s - B->s;
    if (bPit)
    {
        if (A->pit_phase != SIM_PIT_RELEASED && A->pit_phase != SIM_PIT_RACING) { return; }
        if (B->pit_phase != SIM_PIT_RACING) { return; }
        // Pit geometry can cross the start/finish coordinate ahead of the race surface.
        D = FMath::Fmod(D, Track.Length);
        if (D > Track.Length * 0.5) { D -= Track.Length; }
        if (D < -Track.Length * 0.5) { D += Track.Length; }
        if (FMath::Abs(D) > 75.0) { return; }
        M.StoryLabel = TEXT("PIT REJOIN");
    }
    else
    {
        if (A->pit_phase != SIM_PIT_RACING || B->pit_phase != SIM_PIT_RACING
            || FMath::Abs(D) > 65.0 || A->speed_mps < 5.0 || B->speed_mps < 5.0) { return; }
        M.StoryLabel = Focus == EBroadcastFocus::SideBySide ? TEXT("SIDE BY SIDE") : TEXT("ON-TRACK BATTLE");
    }
    M.StoryDrivers = FString::Printf(TEXT("P%u  #%u   /   P%u  #%u"), A->position, A->car + 1, B->position, B->car + 1);
    const double Metres = FMath::Abs(D);
    // A pit-lane arc separation is not a timing-loop gap. Close, overlapping cars need no false tenth.
    const auto* Ahead = D >= 0.0 ? A : B;
    const auto* Behind = D >= 0.0 ? B : A;
    const double Gap = !bPit && Metres >= 5.0
        && static_cast<double>(Frame) / SimFrameHz >= 8.0
        ? TimeBehind(Frame, Ahead->car, *Behind) : -1.0;
    M.StoryMetric = FMath::IsFinite(Gap) && Gap >= 0.0
        ? FString::Printf(TEXT("%.1f s TIMING GAP  |  %.0f m ALONG TRACK"), Gap, Metres)
        : FString::Printf(TEXT("%.0f m ALONG TRACK"), Metres);
}

'''+s[i:]
 return s
rewrite('RaceSpectatorGameMode.cpp',gm)
