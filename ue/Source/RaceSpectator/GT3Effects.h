#pragma once
#include "CoreMinimal.h"
#include "SimRecording.h"
#include "RaceSurfaceEffects.h"

class UMaterialInstanceDynamic;
class UProceduralMeshComponent;
class UStaticMeshComponent;
class UWorld;
struct FTrackGeometry;

// Spectator-only effects. Playback reads the actual published pedal inputs;
// never writes back to the solver or changes the recorded frame ABI.
struct FGT3Effects
{
    void Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors,const FTrackGeometry* Track);
    void ApplyLamps(const FSimRecording& Recording,int64 Frame);
    void UpdateHeat(const FSimRecording& Recording,int64 Frame,double PlaySeconds,const TArray<FTransform>& Cars,const FVector& Eye);
    void WriteReport(const FString& Path) const;
    static bool IsBrake(const FSimRecording& Recording,int64 Frame,int32 Car);
    static bool RunSelfTest();

private:
    struct FOutlet
    {
        FVector Local, Flow;
        TWeakObjectPtr<UProceduralMeshComponent> Card;
        TWeakObjectPtr<UMaterialInstanceDynamic> Material;
        TWeakObjectPtr<UProceduralMeshComponent> FlameCard;
        TWeakObjectPtr<UMaterialInstanceDynamic> FlameMaterial;
    };
    struct FCar
    {
        TArray<TWeakObjectPtr<UMaterialInstanceDynamic>> Lenses;
        TArray<FOutlet> Outlets;
        bool bLit=false;
        bool bHidden=false;
    };
    TArray<FCar> Bindings;
    FRaceSurfaceEffects SurfaceWear;
    int32 CarsWithLights=0, CarsWithHaze=0, NumOutlets=0;
    int32 BrakeFlips=0, MovingBrakeFrames=0, HeatVisibleFrames=0, HeatVisiblePeak=0;
    int32 FlameCars=0, FlameCards=0, FlameVisiblePeak=0, FlameVisibleFrames=0;
    int64 LastFrame=INDEX_NONE;
};
