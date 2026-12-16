#pragma once

#include "Components/SkyAtmosphereComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/VolumetricCloudComponent.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Engine/SkyLight.h"
#include "EngineUtils.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

namespace RaceClearSky
{
    // The engine cloud material scrolls on engine time, which keeps running while the race is
    // paused: clouds (and their shadows in rain) moved in a frozen picture and differed after a
    // seek. With every wind parameter at zero the sky is still.
    inline void FreezeCloudWind(UWorld* World)
    {
        if (!World) return;
        for (TActorIterator<AVolumetricCloud> It(World); It; ++It)
        {
            auto* Cloud = It->FindComponentByClass<UVolumetricCloudComponent>();
            if (!Cloud || !Cloud->GetMaterial()) continue;
            auto* Material = Cast<UMaterialInstanceDynamic>(Cloud->GetMaterial());
            if (!Material)
            {
                Material = UMaterialInstanceDynamic::Create(Cloud->GetMaterial(), Cloud);
                if (!Material) continue;
                Cloud->SetMaterial(Material);
            }
            int32 Frozen = 0;
            TArray<FMaterialParameterInfo> Infos;
            TArray<FGuid> Ids;
            Material->GetAllScalarParameterInfo(Infos, Ids);
            for (const auto& Info : Infos)
                if (Info.Name.ToString().Contains(TEXT("Wind")))
                {
                    Material->SetScalarParameterValueByInfo(Info, 0.f);
                    UE_LOG(LogTemp, Display, TEXT("CLOUD_WIND scalar=%s"), *Info.Name.ToString());
                    ++Frozen;
                }
            Material->GetAllVectorParameterInfo(Infos, Ids);
            for (const auto& Info : Infos)
                if (Info.Name.ToString().Contains(TEXT("Wind")))
                {
                    Material->SetVectorParameterValueByInfo(Info, FLinearColor(0.f, 0.f, 0.f, 0.f));
                    UE_LOG(LogTemp, Display, TEXT("CLOUD_WIND vector=%s"), *Info.Name.ToString());
                    ++Frozen;
                }
            if (!Frozen) UE_LOG(LogTemp, Warning, TEXT("CLOUD_WIND none found on %s"), *Material->GetName());
        }
    }

    inline void Apply(UWorld* World)
    {
        if (!World || FParse::Param(FCommandLine::Get(), TEXT("SimAppLegacyClearSky")))
        {
            return;
        }
        // Retain fixed broadcast exposure. A neutral lower hemisphere gives
        // recessed surfaces light reflected by the track and pit apron.
        for (TActorIterator<ASkyLight> It(World); It; ++It)
            if (auto* Fill=It->FindComponentByClass<USkyLightComponent>())
            {
                Fill->SetIntensity(1.31f);
                Fill->SetLowerHemisphereColor(FLinearColor(.088f,.085f,.079f));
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
