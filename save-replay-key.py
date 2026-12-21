from pathlib import Path
p=Path("ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp")
s=p.read_text(encoding="utf-8")
s=s.replace('#include "HAL/IConsoleManager.h"','#include "HAL/IConsoleManager.h"\n#include "HAL/FileManager.h"',1)
marker='\tUE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP start preset='
idx=s.index(marker)
s=s[:idx]+'''    // Shipping discards the ordinary UE log. Keep only the latest normal race's
    // local replay key so a problem report can reconstruct the same random grid.
    // Test and scripted playback launches never replace the user's last run.
    if (!bScripted && !StartMenuTestLaps)
    {
        const FString SaveDir = FPaths::ProjectSavedDir();
        IFileManager& Files = IFileManager::Get();
        Files.MakeDirectory(*SaveDir, true);
        const FString Record = FPaths::Combine(SaveDir, TEXT("LastRaceSetup.txt"));
        const FString Draft = FString::Printf(TEXT("%s.%u.tmp"), *Record, FPlatformProcess::GetCurrentProcessId());
        const FString Reproduction = FString::Printf(
            TEXT("seed=%llu\\nlaps=%u\\npreset=%u\\nmixed=%u\\nfollow_gap=%u\\narm=%u\\nvenue_walls=%u\\n"),
            Seed, Laps, Preset, Mixed, FollowGap, RaceArm,
            FParse::Param(FCommandLine::Get(), TEXT("SimAppVenueWalls")) ? 1u : 0u);
        if (FFileHelper::SaveStringToFile(Reproduction, *Draft, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM))
        {
            if (!Files.Move(*Record, *Draft, true, true)) Files.Delete(*Draft, false, false, true);
        }
    }
'''+s[idx:]
p.write_bytes(s.encode())

