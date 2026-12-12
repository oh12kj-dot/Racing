#pragma once

#include "Components/SkyAtmosphereComponent.h"
#include "EngineUtils.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

namespace RaceClearSky
{
    inline void Apply(UWorld* World)
    {
        if (!World || FParse::Param(FCommandLine::Get(), TEXT("SimAppLegacyClearSky")))
        {
            return;
        }
        for (TActorIterator<ASkyAtmosphere> It(World); It; ++It)
        {
            if (auto* Sky = It->FindComponentByClass<USkyAtmosphereComponent>())
            {
                // Match the map generator's fair-weather preset. This colors the sky itself,
                // without grading the cars or changing sunlight, fog, clouds or exposure.
                Sky->SetSkyLuminanceFactor(FLinearColor(.25f, .48f, 1.03f, 1.0f));
            }
        }
    }
}
