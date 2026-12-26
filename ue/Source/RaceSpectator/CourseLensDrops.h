#pragma once

#include "CoreMinimal.h"
#include "CourseLook.h"
#include "CineCameraComponent.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "UObject/StrongObjectPtr.h"

/**
 * Rain on the glass of the trackside broadcast cameras (docs/course-vfx/design-contract.md, D4).
 * Every drop follows from the camera's own number and the picture time, so a seek or a replay shows the same
 * glass. Cockpit, onboard, chase, helicopter and inspection views draw nothing at all.
 */
class FCourseLensDrops
{
public:
    void Bind(UObject* Owner,bool bRain)
    {
        *this=FCourseLensDrops();
        if(bRain && Owner && CourseLook::LensDrops())
            if(auto* Glass=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_CourseLensDrops.M_CourseLensDrops")))
                // Not owned by the game mode: this strong reference would keep the old world alive when the level is
                // opened again (wet race, back to the start menu), and the engine stops on that.
                Look.Reset(UMaterialInstanceDynamic::Create(Glass,GetTransientPackage()));
        if(bRain) UE_LOG(LogTemp,Display,TEXT("SIMAPP course_vfx lens_drops=%d"),Look.IsValid()?1:0);
    }
    // Rig is the fixed camera's number; another camera has other drops.
    void Update(UCineCameraComponent* Camera,double Seconds,int32 Rig,bool bTrackside)
    {
        if(!Look.IsValid() || !Camera) return;
        if(bTrackside)
        {
            Look->SetScalarParameterValue(TEXT("Rig"),float(Rig%64));
            Look->SetScalarParameterValue(TEXT("RainTime"),float(FMath::Fmod(Seconds+3600.,3600.)));
        }
        if(bTrackside==bShown && Lens.Get()==Camera) return;
        Camera->AddOrUpdateBlendable(Look.Get(),bTrackside?1.f:0.f);
        Lens=Camera; bShown=bTrackside;
    }
private:
    TStrongObjectPtr<UMaterialInstanceDynamic> Look;
    TWeakObjectPtr<UCineCameraComponent> Lens;
    bool bShown=false;
};
