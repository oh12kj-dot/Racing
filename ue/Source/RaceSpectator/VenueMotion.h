#pragma once

#include "CoreMinimal.h"
#include "RaceSpectator.h"
#include "Components/VolumetricCloudComponent.h"
#include "Engine/World.h"
#include "EngineUtils.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialParameterCollection.h"
#include "Materials/MaterialParameterCollectionInstance.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

// Wind of the venue (docs/venue/design-contract-2.md, G and H). Presentation only. Everything here is a pure
// function of the race seed and the picture time: pause stops it, and a seek or a replay shows the same picture.
// Engine time is never used. -SimAppNoTreeSway keeps the still canopy material, -SimAppNoCloudDrift the still sky.
namespace VenueMotion
{
    inline bool TreeSwayWanted() { return !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoTreeSway")); }

    // Horizontal direction the wind blows towards: one per race, shared by the flags, the trees and the clouds.
    inline FVector WindDirection(uint64 Seed)
    {
        uint64 X=Seed^0x57494e44ull;
        X^=X>>33; X*=0xff51afd7ed558ccdull;
        X^=X>>33; X*=0xc4ceb9fe1a85ec53ull;
        X^=X>>33;
        const double Angle=2.0*UE_DOUBLE_PI*double(X%36000ull)/36000.0;
        return FVector(FMath::Cos(Angle),FMath::Sin(Angle),0.0);
    }

    struct FDriver
    {
        void Begin(UWorld* World,uint64 Seed)
        {
            Wind=WindDirection(Seed);
            Last=-1.0;
            Collection.Reset(); Cloud.Reset();
            if (!World) { return; }
            if (TreeSwayWanted())
            {
                if (auto* Asset=LoadObject<UMaterialParameterCollection>(nullptr,
                    TEXT("/Game/Spike/Materials/MPC_VenueMotion.MPC_VenueMotion")))
                {
                    Collection=World->GetParameterCollectionInstance(Asset);
                    if (auto* C=Collection.Get())
                        C->SetVectorParameterValue(TEXT("Wind"),FLinearColor(float(Wind.X),float(Wind.Y),0.f,1.f));
                }
            }
            // The legacy sky keeps its own still look.
            if (!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoCloudDrift"))
                && !FParse::Param(FCommandLine::Get(),TEXT("SimAppLegacyClearSky")))
            {
                for (TActorIterator<AVolumetricCloud> It(World); It; ++It)
                {
                    auto* Component=It->FindComponentByClass<UVolumetricCloudComponent>();
                    auto* Material=Component ? Cast<UMaterialInstanceDynamic>(Component->GetMaterial()) : nullptr;
                    if (Material && Material->GetVectorParameterValue(FHashedMaterialParameterInfo(PlacementName()),Placement))
                    {
                        Cloud=Material;
                        break;
                    }
                }
            }
            UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue motion wind_deg=%.1f tree_clock=%d cloud_drift=%d cloud_placement=(%.4f,%.4f,%.4f,%.4f)"),
                FMath::RadiansToDegrees(FMath::Atan2(Wind.Y,Wind.X)),Collection.IsValid() ? 1 : 0,Cloud.IsValid() ? 1 : 0,
                Placement.R,Placement.G,Placement.B,Placement.A);
        }

        void Update(double PictureSeconds)
        {
            if (!FMath::IsFinite(PictureSeconds)) { return; }
            if (auto* C=Collection.Get())
            {
                // The previous picture's time gives the trees true motion vectors; a cut or a seek has none.
                const double Step=PictureSeconds-Last;
                const double Before=Step>=0.0 && Step<0.1 ? Last : PictureSeconds;
                C->SetScalarParameterValue(TEXT("Seconds"),float(PictureSeconds));
                C->SetScalarParameterValue(TEXT("PreviousSeconds"),float(Before));
            }
            if (auto* M=Cloud.Get(); M && PictureSeconds!=Last)
            {
                // Measured on captures: the clouds travel the way the placement moves.
                FLinearColor P=Placement;
                P.R+=float(Wind.X*CloudRate*PictureSeconds);
                P.G+=float(Wind.Y*CloudRate*PictureSeconds);
                M->SetVectorParameterValue(PlacementName(),P);
            }
            Last=PictureSeconds;
        }

        FVector Wind=FVector::ForwardVector;

    private:
        static FName PlacementName() { return TEXT("Layout_GlobalTexturePlacement"); }
        // Placement units per second. 0.0004 measured about 65 m/s at the 2.6 km cloud base; this is about 20 m/s.
        static constexpr double CloudRate=0.00012;
        TWeakObjectPtr<UMaterialParameterCollectionInstance> Collection;
        TWeakObjectPtr<UMaterialInstanceDynamic> Cloud;
        FLinearColor Placement=FLinearColor(0.f,0.f,0.f,0.f);
        double Last=-1.0;
    };
}
