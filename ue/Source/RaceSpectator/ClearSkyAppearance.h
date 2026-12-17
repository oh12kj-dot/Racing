#pragma once

#include "Components/ExponentialHeightFogComponent.h"
#include "Components/SkyAtmosphereComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/VolumetricCloudComponent.h"
#include "Engine/ExponentialHeightFog.h"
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
                Fill->SetIntensity(1.24f);
                Fill->SetLowerHemisphereColor(FLinearColor(.082f,.080f,.075f));
            }
        for (TActorIterator<ASkyAtmosphere> It(World); It; ++It)
        {
            if (auto* Sky = It->FindComponentByClass<USkyAtmosphereComponent>())
            {
                // Match the map generator's fair-weather preset. This colors the sky itself,
                // without grading the cars or changing sunlight, fog, clouds or exposure.
                Sky->SetSkyLuminanceFactor(FLinearColor(.27f, .49f, 1.01f, 1.0f));
            }
        }
        for (TActorIterator<AExponentialHeightFog> It(World); It; ++It)
            if (auto* Fog = It->FindComponentByClass<UExponentialHeightFogComponent>())
            {
                // Light, cool distance haze gives depth without hiding the venue.
                Fog->SetFogDensity(.016f);
                Fog->SetFogHeightFalloff(.22f);
                Fog->SetFogMaxOpacity(.80f);
                Fog->SetStartDistance(1200.f);
                Fog->SetDirectionalInscatteringExponent(6.f);
                Fog->SetDirectionalInscatteringStartDistance(8000.f);
                Fog->SetDirectionalInscatteringColor(FLinearColor(.55f, .42f, .27f));
                Fog->SetSkyAtmosphereAmbientContributionColorScale(FLinearColor(.86f, .94f, 1.08f));
            }
        for (TActorIterator<AVolumetricCloud> It(World); It; ++It)
            if (auto* Cloud = It->FindComponentByClass<UVolumetricCloudComponent>())
                if (auto* Parent = Cloud->GetMaterial())
                {
                    auto* Material = Cast<UMaterialInstanceDynamic>(Parent);
                    if (!Material)
                    {
                        Material = UMaterialInstanceDynamic::Create(Parent, Cloud);
                        if (Material) Cloud->SetMaterial(Material);
                    }
                    if (Material)
                    {
                        Material->SetScalarParameterValue(TEXT("Cloud_GlobalCoverage"), -.22f);
                        Material->SetScalarParameterValue(TEXT("Cloud_GlobalDensity"), .008f);
                    }
                }
    }
}
