#pragma once

#include "CourseLook.h"
#include "SimAppOptions.h"
#include "TrackMesh.h"
#include "ProceduralMeshComponent.h"
#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInstanceDynamic.h"

// Hot air just above the long straights: a refraction-only sheet, seen by a long lens from far away.
// The air moves on the picture's race time alone, so a pause holds it and a seek reproduces it.
class FCourseHeatShimmer
{
public:
    void Bind(UWorld* World,const FTrackGeometry& Track,bool bWet)
    {
        const bool bOn=CourseLook::HeatShimmer() && !bWet && CourseLook::DayLight();
        auto* Air=bOn ? LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_CourseHeatShimmer.M_CourseHeatShimmer")) : nullptr;
        FSimAppOptions::Get().HeatShimmerGain.Read(Strength);
        Strength=FMath::Clamp(Strength,0.f,20.f);
        int32 Straights=0; double Metres=0.;
        if(World && Air && Track.Length>100.)
        {
            constexpr double Step=10.;
            const int32 Num=FMath::FloorToInt(Track.Length/Step);
            const auto Dir=[&](int32 I){ const double S=double((I%Num+Num)%Num)*Step; return (Track.ToUe(S+4.,0.)-Track.ToUe(S-4.,0.)).GetSafeNormal2D(); };
            // Straight: less than a 1.4 km radius over the 40 m around the station.
            const auto Straight=[&](int32 I){ return FVector::DotProduct(Dir(I-2),Dir(I+2))>FMath::Cos(40./1400.); };
            int32 First=0;
            while(First<Num && Straight(First)) ++First;
            TArray<FVector> V,N; TArray<FVector2D> UV; TArray<int32> Tri;
            int32 Run=0;
            for(int32 K=1;K<=Num;++K)
            {
                const int32 I=First+K;
                if(K<Num && Straight(I)) { ++Run; continue; }
                if(Run*Step>=300.)
                {
                    const int32 From=I-Run,Base=V.Num();
                    for(int32 R=0;R<Run;++R) for(int32 C=0;C<=4;++C)
                    {
                        const double T=C/4.,Along=R*Step;
                        V.Add(Track.ToUe(FMath::Fmod((From+R)*Step,Num*Step),FMath::Lerp(-8.,8.,T),.55));
                        N.Add(FVector::UpVector);
                        UV.Add({Along,16.*T});
                        if(R && C) { const int32 Q=Base+R*5+C; Tri.Append({Q,Q-1,Q-6,Q,Q-6,Q-5}); }
                    }
                    ++Straights; Metres+=Run*Step;
                }
                Run=0;
            }
            if(Tri.Num())
            {
                FActorSpawnParameters Params;
                Params.Name=TEXT("AoyamaHeatShimmer");
                auto* Actor=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform::Identity,Params);
                auto* Mesh=NewObject<UProceduralMeshComponent>(Actor,TEXT("Air"));
                Actor->SetRootComponent(Mesh);
                Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
                Mesh->SetCastShadow(false);
                Mesh->SetVisibility(false);
                Mesh->RegisterComponent();
                Mesh->CreateMeshSection_LinearColor(0,V,Tri,N,UV,{}, {},false);
                Look=UMaterialInstanceDynamic::Create(Air,Mesh);
                Mesh->SetMaterial(0,Look.Get());
                Sheet=Mesh;
            }
        }
        UE_LOG(LogTemp,Display,TEXT("SIMAPP course_vfx heat_shimmer=%d straights=%d metres=%.0f"),Sheet.IsValid()?1:0,Straights,Metres);
    }
    // bNear: cockpit, onboard, chase and inspection cameras draw nothing at all.
    void Update(double Seconds,float FocalMm,bool bNear)
    {
        auto* Mesh=Sheet.Get();
        if(!Mesh || !Look.IsValid()) return;
        const float Gain=bNear ? 0.f : FMath::SmoothStep(55.f,120.f,FocalMm);
        const bool bShow=Gain>.01f;
        if(Mesh->IsVisible()!=bShow)
        {
            Mesh->SetVisibility(bShow);
            UE_LOG(LogTemp,Display,TEXT("SIMAPP course_vfx heat_shimmer_shown=%d focal=%.0f"),bShow?1:0,FocalMm);
        }
        if(!bShow) return;
        // Wrapped at a whole number of turns of every wave in the material.
        Look->SetScalarParameterValue(TEXT("ReplayTime"),float(FMath::Fmod(Seconds,628.3185307)));
        Look->SetScalarParameterValue(TEXT("HeatAmount"),Gain*Strength);
    }
private:
    float Strength=1.f;   // -SimAppHeatShimmerGain=, to judge the effect by eye
    TWeakObjectPtr<UProceduralMeshComponent> Sheet;
    TWeakObjectPtr<UMaterialInstanceDynamic> Look;
};
