#pragma once
#include "CoreMinimal.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"

namespace OfficialDriverRuntime
{
    // Explicit product beta. The legacy default is unchanged.
    inline bool Enabled(){static const bool B=FParse::Param(FCommandLine::Get(),TEXT("SimAppOfficialAdult"));return B;}
    inline FString DataRoot()
    {
        const FString Staged=FPaths::ConvertRelativePathToFull(FPaths::ProjectContentDir()/TEXT("OfficialDriverData"));
        if(Enabled()&&IFileManager::Get().DirectoryExists(*Staged))return Staged;
#if WITH_EDITOR
        return FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target"));
#else
        return Staged;
#endif
    }
}
