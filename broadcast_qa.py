from pathlib import Path
p=Path('ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp');s=p.read_text(encoding='utf-8')
s=s.replace('|| !VenueOverview.IsEmpty() || !bHasAppliedShot || Track.Length <= 0.0) { return; }','|| !VenueOverview.IsEmpty() || bJumpedSinceDirector || !bHasAppliedShot || Track.Length <= 0.0) { return; }')
key='\telse if (Op == TEXT("boardstate"))'
assert key in s
s=s.replace(key,'''    else if (Op == TEXT("broadcaststate"))
    {
        FString Out;
        if (FParse::Value(FCommandLine::Get(), TEXT("SimAppBroadcastReport="), Out))
        {
            UpdateHud();
            const FHudModel& M = *HudModel;
            const FString Line = FString::Printf(
                TEXT("%s\tframe=%lld\tboard=%d\tcontrols=%d\tpaused=%d\treds=%d\tphase=%s\tstory=%s\tpair=%s\tmetric=%s\n"),
                *Arg, ShownFrame(), M.bShowBoard, M.bShowControls, M.bPaused, M.RedLights,
                *M.RacePhase, *M.StoryLabel, *M.StoryDrivers, *M.StoryMetric);
            FFileHelper::SaveStringToFile(Line, *Out, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(), FILEWRITE_Append);
        }
    }
'''.replace('\n"),','\\n"),')+key)
p.write_text(s,encoding='utf-8')
