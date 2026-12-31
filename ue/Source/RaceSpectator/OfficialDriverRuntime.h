#pragma once
#include "CoreMinimal.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"

namespace OfficialDriverRuntime
{
    // Accepted official adult is the product default. Explicit legacy/v2
    // options remain for rollback and old diagnostic workflows.
    inline bool Enabled()
    {
        static const bool B=[](){
            const TCHAR* Cmd=FCommandLine::Get();
            if(FParse::Param(Cmd,TEXT("SimAppOfficialAdult")))return true;
            FString Figure;
            return !FParse::Value(Cmd,TEXT("SimAppDriverFigure="),Figure)||Figure.Equals(TEXT("official"),ESearchCase::IgnoreCase);
        }();
        return B;
    }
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
