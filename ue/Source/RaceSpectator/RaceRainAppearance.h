#pragma once

#include "CourseLook.h"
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
#include "HAL/IConsoleManager.h"
#include "Materials/MaterialInstanceDynamic.h"

namespace RaceRain
{
    inline constexpr uint32 SlickTyreId = 1;
    inline constexpr uint32 WetTyreId = 2;

    /** In the rain nearly all light is indirect, and Lumen drew every car again and again on the road behind it. Its
     *  screen history lags the light by some frames, while road a car has just uncovered starts from the present one:
     *  each frame left another car-shaped step in brightness, whatever the test for accepting history. So the pixels
     *  keep no history at all; the probes behind them do the smoothing (their own short history, more filter passes and
     *  a limit on single bright rays), which has no outline to leave behind.
     *  The short-range occlusion took anything up to 30 % of the distance nearer as touching: a dark grain round a car
     *  seen through a long lens.
     *  Without any history the light of posts, spectators and wet road flickered. Now (not with -SimAppLegacyGroundSeams) the pixels keep
     *  theirs, except where a moving car changes the light: there it is dropped and held to the brightness around it, so no
     *  car-shaped step is left either (docs/course-ground/2026-12-29).
     *  Console variables outlive a race, so a dry one puts them back. */
    inline void SetTrailFix(bool bRain)
    {
        static const TPair<const TCHAR*,float> Tight[]={{TEXT("r.Lumen.ScreenProbeGather.Temporal"),0.f},
            {TEXT("r.Lumen.ScreenProbeGather.TemporalFilterProbes"),1.f},
            {TEXT("r.Lumen.ScreenProbeGather.TemporalFilterProbes.HistoryWeight"),.8f},
            {TEXT("r.Lumen.ScreenProbeGather.SpatialFilterNumPasses"),8.f},
            {TEXT("r.Lumen.ScreenProbeGather.MaxRayIntensity"),4.f},
            {TEXT("r.Lumen.ScreenProbeGather.ShortRangeAO.HorizonSearch.ForegroundSampleRejectDistanceFraction"),.015f}};
        static const TPair<const TCHAR*,float> Steady[]={{TEXT("r.Lumen.ScreenProbeGather.Temporal"),1.f},
            {TEXT("r.Lumen.ScreenProbeGather.Temporal.FastUpdateModeUseNeighborhoodClamp"),1.f},
            {TEXT("r.Lumen.ScreenProbeGather.Temporal.FractionOfLightingMovingForFastUpdateMode"),.03f},
            {TEXT("r.Lumen.ScreenProbeGather.Temporal.MaxFastUpdateModeAmount"),1.f}};
        static float Dry[UE_ARRAY_COUNT(Tight)], DrySteady[UE_ARRAY_COUNT(Steady)];
        static bool bNow=false;
        const bool bOn=bRain && CourseLook::RainTrailFix();
        if(bNow==bOn) return;
        bNow=bOn;
        const auto Put=[bOn](TConstArrayView<TPair<const TCHAR*,float>> Set,float* Former)
        {
            for(int32 I=0;I<Set.Num();++I)
                if(IConsoleVariable* C=IConsoleManager::Get().FindConsoleVariable(Set[I].Key))
                {
                    if(bOn) Former[I]=C->GetFloat();
                    C->Set(bOn ? Set[I].Value : Former[I],ECVF_SetByCode);
                    UE_LOG(LogTemp,Display,TEXT("SIMAPP course_vfx rain_trail %s=%g"),Set[I].Key,C->GetFloat());
                }
        };
        // Both name the history itself: the second goes on last and comes off first.
        if(!bOn && CourseLook::GroundSeams()) Put(Steady,DrySteady);
        Put(Tight,Dry);
        if(bOn && CourseLook::GroundSeams()) Put(Steady,DrySteady);
    }

    inline ULineBatchComponent* Configure(AActor* Owner)
    {
        UWorld* World = Owner ? Owner->GetWorld() : nullptr;
        if (!World) return nullptr;
        // Overcast: little direct sun, a bright even sky, grey haze that swallows the hills (-SimAppLegacyRainSky: before).
        const bool bOvercast = CourseLook::RainSky();
        CourseLook::bWetGround = CourseLook::WetRoad();
        UE_LOG(LogTemp, Display, TEXT("SIMAPP course_vfx rain_sky=%d wet_road=%d"), bOvercast ? 2 : 1, CourseLook::WetRoad() ? 2 : 1);
        // Retain fixed broadcast exposure. A neutral lower hemisphere gives
        // recessed surfaces light reflected by the track and pit apron.
        for (TActorIterator<ASkyLight> It(World); It; ++It)
            if (auto* Fill=It->FindComponentByClass<USkyLightComponent>())
            {
                Fill->SetIntensity(bOvercast ? 4.60f : 2.60f);
                Fill->SetLowerHemisphereColor(FLinearColor(.088f,.085f,.079f));
            }
        for (TActorIterator<ASkyAtmosphere> It(World); It; ++It)
            if (auto* Sky = It->FindComponentByClass<USkyAtmosphereComponent>())
            {
                Sky->SetSkyLuminanceFactor(bOvercast ? FLinearColor(.93f,.96f,1.0f,1.0f) : FLinearColor(.82f,.90f,1.0f,1.0f));
                Sky->SetMieScatteringScale(.012f);
            }
        for (TActorIterator<ADirectionalLight> It(World); It; ++It)
            if (auto* Sun = It->FindComponentByClass<UDirectionalLightComponent>())
            {
                Sun->SetIntensity(Sun->Intensity * (bOvercast ? .62f : .82f));
                if (bOvercast) { Sun->SetLightSourceAngle(6.f); }
            }
        for (TActorIterator<AExponentialHeightFog> It(World); It; ++It)
            if (auto* Fog = It->FindComponentByClass<UExponentialHeightFogComponent>())
            {
                Fog->SetFogDensity(bOvercast ? .048f : .027f);
                Fog->SetFogMaxOpacity(bOvercast ? .80f : .34f);
                if (bOvercast)
                {
                    Fog->SetSkyAtmosphereAmbientContributionColorScale(FLinearColor(.45f, .42f, .38f));
                    Fog->SetFogInscatteringColor(FLinearColor(.200f, .212f, .226f));
                    Fog->SetDirectionalInscatteringColor(FLinearColor(.10f, .10f, .10f));
                }
            }
        for (TActorIterator<AVolumetricCloud> It(World); It; ++It)
            if (auto* Cloud = It->FindComponentByClass<UVolumetricCloudComponent>())
                if (auto* Parent = Cloud->GetMaterial())
                    if (auto* Material = Cast<UMaterialInstanceDynamic>(Parent) ? Cast<UMaterialInstanceDynamic>(Parent)
                        : UMaterialInstanceDynamic::Create(Parent,Cloud))
                    {
                        Material->SetScalarParameterValue(TEXT("Cloud_GlobalCoverage"),bOvercast ? .42f : .29f);
                        Material->SetScalarParameterValue(TEXT("Cloud_GlobalDensity"),bOvercast ? .015f : .014f);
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
