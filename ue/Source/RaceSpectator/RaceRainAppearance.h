#pragma once

#include "Components/DirectionalLightComponent.h"
#include "Components/ExponentialHeightFogComponent.h"
#include "Components/LineBatchComponent.h"
#include "Components/SkyAtmosphereComponent.h"
#include "Components/SkyLightComponent.h"
#include "Engine/SkyLight.h"
#include "Components/VolumetricCloudComponent.h"
#include "Engine/DirectionalLight.h"
#include "Engine/ExponentialHeightFog.h"
#include "EngineUtils.h"
#include "Materials/MaterialInstanceDynamic.h"

namespace RaceRain
{
    inline constexpr uint32 SlickTyreId = 1;
    inline constexpr uint32 WetTyreId = 2;

    inline ULineBatchComponent* Configure(AActor* Owner)
    {
        UWorld* World = Owner ? Owner->GetWorld() : nullptr;
        if (!World) return nullptr;
        // Retain fixed broadcast exposure. A neutral lower hemisphere gives
        // recessed surfaces light reflected by the track and pit apron.
        for (TActorIterator<ASkyLight> It(World); It; ++It)
            if (auto* Fill=It->FindComponentByClass<USkyLightComponent>())
            {
                Fill->SetIntensity(2.60f);
                Fill->SetLowerHemisphereColor(FLinearColor(.088f,.085f,.079f));
            }
        for (TActorIterator<ASkyAtmosphere> It(World); It; ++It)
            if (auto* Sky = It->FindComponentByClass<USkyAtmosphereComponent>())
            {
                Sky->SetSkyLuminanceFactor(FLinearColor(.82f,.90f,1.0f,1.0f));
                Sky->SetMieScatteringScale(.012f);
            }
        for (TActorIterator<ADirectionalLight> It(World); It; ++It)
            if (auto* Sun = It->FindComponentByClass<UDirectionalLightComponent>())
                Sun->SetIntensity(Sun->Intensity * .82f);
        for (TActorIterator<AExponentialHeightFog> It(World); It; ++It)
            if (auto* Fog = It->FindComponentByClass<UExponentialHeightFogComponent>())
            {
                Fog->SetFogDensity(.027f);
                Fog->SetFogMaxOpacity(.34f);
            }
        for (TActorIterator<AVolumetricCloud> It(World); It; ++It)
            if (auto* Cloud = It->FindComponentByClass<UVolumetricCloudComponent>())
                if (auto* Parent = Cloud->GetMaterial())
                    if (auto* Material = Cast<UMaterialInstanceDynamic>(Parent) ? Cast<UMaterialInstanceDynamic>(Parent)
                        : UMaterialInstanceDynamic::Create(Parent,Cloud))
                    {
                        Material->SetScalarParameterValue(TEXT("Cloud_GlobalCoverage"),.29f);
                        Material->SetScalarParameterValue(TEXT("Cloud_GlobalDensity"),.014f);
                        Cloud->SetMaterial(Material);
                    }

        auto* Batch = NewObject<ULineBatchComponent>(Owner,TEXT("LightRainStreaks"));
        Owner->AddInstanceComponent(Batch);
        Batch->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        Batch->SetCastShadow(false);
        Batch->bCalculateAccurateBounds = true;
        Batch->RegisterComponent();
        return Batch;
    }

    inline void Draw(ULineBatchComponent& Batch, const FTransform& View, double PictureSeconds)
    {
        // Small depth-tested streaks, not a full-screen grey overlay. Reconstruct the same
        // drop phases from picture time on pause and replay; no old emitter tails after a seek.
        TArray<FBatchedLine,TInlineAllocator<210>> Lines;
        const FVector Forward = View.GetUnitAxis(EAxis::X);
        const FVector Right = View.GetUnitAxis(EAxis::Y);
        const FVector Base = View.GetTranslation();
        FRandomStream Seed(61213);
        for (int32 I = 0; I != 200; ++I)
        {
            const float Depth = Seed.FRandRange(450.f,3050.f);
            const double Cycle = Seed.FRand() - PictureSeconds * Seed.FRandRange(.32f,.50f);
            const float H = static_cast<float>(Cycle - FMath::FloorToDouble(Cycle));
            const FVector P = Base + Forward*Depth + Right*Seed.FRandRange(-.99f,.99f)*Depth
                + FVector::UpVector*((H - .48f)*Depth*.94f);
            const FVector Tail = FVector(5.f,-4.f,-Seed.FRandRange(12.f,26.f));
            const float Alpha = FMath::GetMappedRangeValueClamped(FVector2D(450.,3050.),FVector2D(.28,.08),Depth);
            Lines.Emplace(P,P+Tail,FLinearColor(.40f,.46f,.51f,Alpha),-1.f,0.f,SDPG_World);
        }
        Batch.Flush();
        Batch.DrawLines(MakeArrayView(Lines.GetData(),Lines.Num()));
    }
}
