#pragma once

#include "RaceSpectator.h"
#include "SimAppOptions.h"
#include "CourseLook.h"
#include "Components/DirectionalLightComponent.h"
#include "Components/ExponentialHeightFogComponent.h"
#include "Components/SkyAtmosphereComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/VolumetricCloudComponent.h"
#include "Engine/ExponentialHeightFog.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Engine/SkyLight.h"
#include "Engine/DirectionalLight.h"
#include "EngineUtils.h"

namespace RaceClearSky
{
    // Time-of-day sun presets for broadcast photography
    // Based on Fuji 500mm+ telephoto lens standards
    struct FSunPreset
    {
        FVector Rotation;  // (roll, pitch, yaw) in degrees
        float Intensity;
        float Temperature; // Kelvin
    };

    inline const TMap<FString, FSunPreset> SunPresets = {
        {TEXT("morning"), {FVector(0.0f, -15.0f, 111.0f), 12.5f, 5200.0f}},
        {TEXT("noon"),    {FVector(0.0f, -40.0f, 111.0f), 15.0f, 5800.0f}},
        {TEXT("sunset"),  {FVector(0.0f, -33.0f, 111.0f), 13.9f, 5500.0f}},
        {TEXT("default"), {FVector(0.0f, -33.0f, 111.0f), 13.9f, 5500.0f}},
    };

    // Linear colour of the sun at a colour temperature, from the engine's own black-body fit.
    inline FLinearColor KelvinToColor(float TempK)
    {
        return FLinearColor::MakeFromColorTemperature(TempK);
    }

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

    // Apply sun position from a preset (called before general sky settings)
    inline void ApplySunPreset(UWorld* World, const FString& PresetName)
    {
        const auto* Preset = SunPresets.Find(PresetName);
        if (!Preset) return;

        for (TActorIterator<ADirectionalLight> It(World); It; ++It)
            if (auto* Sun = It->FindComponentByClass<UDirectionalLightComponent>())
            {
                Sun->SetIntensity(Preset->Intensity);
                Sun->SetLightColor(KelvinToColor(Preset->Temperature));
                // FRotator(Pitch, Yaw, Roll) - Python's (roll, pitch, yaw) maps accordingly
                Sun->SetRelativeRotation(FRotator(Preset->Rotation.Y, Preset->Rotation.Z, Preset->Rotation.X));
            }

        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP sun_path=%s intensity=%.1f temperature=%.0fK rotation=(%.0f,%.0f,%.0f)"),
            *PresetName, Preset->Intensity, Preset->Temperature, Preset->Rotation.X, Preset->Rotation.Y, Preset->Rotation.Z);
    }

    inline void Apply(UWorld* World)
    {
        if (!World)
        {
            return;
        }

        if (!CourseLook::Sun.IsEmpty()) { ApplySunPreset(World, CourseLook::Sun); }

        // Daylight as a camera balanced for daylight records it. The map's sun carries a colour temperature
        // of its own, and the noon preset multiplied a second one into it, which turned grey asphalt brown.
        // Morning and sunset keep their warm light.
        const bool bDay = CourseLook::DayLight();
        if (bDay)
            for (TActorIterator<ADirectionalLight> It(World); It; ++It)
                if (auto* Sun = It->FindComponentByClass<UDirectionalLightComponent>())
                {
                    Sun->SetUseTemperature(false);
                    Sun->SetLightColor(FLinearColor(1.05f, 1.f, 1.f));
                    // Thin fair-weather cloud: the ground under it dims, it does not go dark.
                    Sun->CloudShadowStrength = .72f; Sun->MarkRenderStateDirty();
                }
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP course_vfx day_light=%d"), bDay ? 1 : 0);

        // The cloud shadow map covers a 150 km radius by default and is drawn again for every view
        // (~1.6 ms each, small windows included). Nothing on the map is farther than the 25 km ridge
        // silhouettes, so cover less ground at the same metres per texel: same picture, fewer texels.
        float ShadowKm = 37.5f;
        FSimAppOptions::Get().CloudShadowKm.Read(ShadowKm);
        ShadowKm = FMath::Clamp(ShadowKm, 37.5f, 150.0f);
        for (TActorIterator<ADirectionalLight> It(World); It; ++It)
            if (auto* Sun = It->FindComponentByClass<UDirectionalLightComponent>())
            {
                Sun->CloudShadowMapResolutionScale *= ShadowKm / Sun->CloudShadowExtent;
                Sun->CloudShadowExtent = ShadowKm;
                Sun->MarkRenderStateDirty();
            }

        // Retain fixed broadcast exposure. A neutral lower hemisphere gives
        // recessed surfaces light reflected by the track and pit apron.
        for (TActorIterator<ASkyLight> It(World); It; ++It)
            if (auto* Fill=It->FindComponentByClass<USkyLightComponent>())
            {
                Fill->SetIntensity(bDay ? 1.8f : 1.24f);
                Fill->SetLowerHemisphereColor(FLinearColor(.082f,.080f,.075f));
            }
        for (TActorIterator<ASkyAtmosphere> It(World); It; ++It)
        {
            if (auto* Sky = It->FindComponentByClass<USkyAtmosphereComponent>())
            {
                // Match the map generator's fair-weather preset. This colors the sky itself,
                // without grading the cars or changing sunlight, fog, clouds or exposure.
                Sky->SetSkyLuminanceFactor(bDay ? FLinearColor(.725f, .762f, 1.13f, 1.0f)
                    : FLinearColor(.27f, .49f, 1.01f, 1.0f));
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
                // Fog stops past 5 km: the venue terrain (<= ~2 km from the track) keeps its haze, but the
                // 11-25 km ridge silhouettes and the sky dome are not washed to the fog's deep ambient blue.
                Fog->SetFogCutoffDistance(500000.f);
                Fog->SetDirectionalInscatteringExponent(6.f);
                Fog->SetDirectionalInscatteringStartDistance(8000.f);
                Fog->SetDirectionalInscatteringColor(FLinearColor(.55f, .42f, .27f));
                Fog->SetSkyAtmosphereAmbientContributionColorScale(FLinearColor(.86f, .94f, 1.08f));
                // Distant hills in the photographs are paler than the near ground, not a dark blue cut-out.
                if (bDay && CourseLook::Haze())
                {
                    Fog->SetSkyAtmosphereAmbientContributionColorScale(FLinearColor(1.62f, 1.72f, 1.98f));
                    Fog->SetFogMaxOpacity(.72f);
                }
            }
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP course_vfx haze=%d"), bDay && CourseLook::Haze() ? 1 : 0);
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
                        Material->SetScalarParameterValue(TEXT("Cloud_GlobalDensity"), bDay ? .011f : .008f);
                    }
                }
    }

    // The map's own sun. Everything else Apply sets outright, so only the sun has to be put back before other light.
    struct FMapSun
    {
        TWeakObjectPtr<UDirectionalLightComponent> Light;
        FRotator Rotation;
        FLinearColor Color;
        float Intensity=0.f, CloudShadow=0.f;
        bool bTemperature=false;
    };
    inline TArray<FMapSun> MapSuns;

    // The light of a time of day: -SimAppSunPath= if it was given, otherwise Name (empty: the usual light).
    // bNewWorld: the map has just been loaded.
    inline void Light(UWorld* World, FString Name, bool bNewWorld)
    {
        if (!World) return;
        FSimAppOptions::Get().SunPath.Read(Name);
        if (bNewWorld)
        {
            MapSuns.Reset();
            for (TActorIterator<ADirectionalLight> It(World); It; ++It)
                if (auto* Sun = It->FindComponentByClass<UDirectionalLightComponent>())
                    MapSuns.Add({Sun, Sun->GetRelativeRotation(), Sun->GetLightColor(), Sun->Intensity, Sun->CloudShadowStrength, bool(Sun->bUseTemperature)});
        }
        else if (Name == CourseLook::Sun) return;
        else
            for (const FMapSun& Was : MapSuns)
                if (auto* Sun = Was.Light.Get())
                {
                    Sun->SetRelativeRotation(Was.Rotation);
                    Sun->SetLightColor(Was.Color);
                    Sun->SetIntensity(Was.Intensity);
                    Sun->SetUseTemperature(Was.bTemperature);
                    Sun->CloudShadowStrength = Was.CloudShadow;
                    Sun->MarkRenderStateDirty();
                }
        CourseLook::SetSun(Name);
        Apply(World);
    }
}
