#include "RaceSpectator.h"
#include "Modules/ModuleManager.h"
#if WITH_EDITOR
#include "Misc/Paths.h"
#include "ShaderCore.h"
#endif

DEFINE_LOG_CATEGORY(LogRaceSpectator);

class FRaceSpectatorModule : public FDefaultGameModuleImpl
{
    void StartupModule() override
    {
#if WITH_EDITOR
        AddShaderSourceDirectoryMapping(TEXT("/RaceSpectator"), FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT("Shaders")));
#endif
    }
};
IMPLEMENT_PRIMARY_GAME_MODULE(FRaceSpectatorModule, RaceSpectator, "RaceSpectator");
