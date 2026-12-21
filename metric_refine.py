from pathlib import Path
p=Path('ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp')
s=p.read_text(encoding='utf-8').replace('''        if (bSubjectChecked && Racing > 0)
            M.RacePhase = FString::Printf(TEXT("#%d COOLDOWN  |  %d STILL RACING"), Subject + 1, Racing);
        else if (Racing > 0)''','''        const auto* S = bSubjectChecked ? FindStatus(F, static_cast<uint32>(Subject)) : nullptr;
        const bool bCooldown = S && S->run_state == SIM_RUN_RUNNING && S->speed_mps > 1.0;
        if (bCooldown && Racing > 0)
            M.RacePhase = FString::Printf(TEXT("#%d COOLDOWN  |  %d STILL RACING"), Subject + 1, Racing);
        else if (Racing > 0)''').replace('''        else if (bSubjectChecked)
            M.RacePhase = FString::Printf(TEXT("#%d COOLDOWN  |  FINAL RESULT"), Subject + 1);''','''        else if (bCooldown)
            M.RacePhase = FString::Printf(TEXT("#%d COOLDOWN  |  FINAL RESULT"), Subject + 1);''').replace('const bool bPit = Focus == EBroadcastFocus::PitRejoin || Focus == EBroadcastFocus::PitRival;', 'const bool bPit = Focus == EBroadcastFocus::PitRejoin;').replace('''        M.StoryLabel = Focus == EBroadcastFocus::SideBySide ? TEXT("SIDE BY SIDE") : TEXT("ON-TRACK BATTLE");''','''        const double Across = FMath::Abs(A->t - B->t);
        const bool bAlongside = Focus == EBroadcastFocus::SideBySide && FMath::Abs(D) <= 6.0
            && Across >= 1.4 && Across <= 6.5;
        M.StoryLabel = bAlongside ? TEXT("SIDE BY SIDE") : TEXT("ON-TRACK BATTLE");''')
p.write_text(s,encoding='utf-8')
