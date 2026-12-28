#pragma once
#include "CoreMinimal.h"
#include "SimRecording.h"
#include "RaceSurfaceEffects.h"
#include "GT3Afterfire.h"

class UMaterialInstanceDynamic;
class UProceduralMeshComponent;
class UStaticMeshComponent;
class USceneComponent;
class UWorld;
struct FTrackGeometry;

// Spectator-only effects. Playback reads the actual published pedal inputs;
// never writes back to the solver or changes the recorded frame ABI.
struct FGT3Effects
{
    void Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors,const FTrackGeometry* Track,
        const FTyreMarkStyle& Marks=FTyreMarkStyle());
    // Formula and Road Sport: where the pipes are, in the car's centimetres. A slot of 0 or more in Pops gives the
    // car the lift-off flame of that profile; the picture only, the sound keeps to RaceAfterfire::State::Enabled.
    struct FPipe { USceneComponent* On=nullptr; int32 Car=INDEX_NONE; FVector Port=FVector::ZeroVector; int32 Pops=INDEX_NONE; };
    void BindPipes(TConstArrayView<FPipe> Pipes);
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
    struct FPops
    {
        int32 Slot=INDEX_NONE;
        RaceAfterfire::State State;
        TArray<int64> Start; // recorded frames
        TArray<float> Power;
    };
    TArray<FPops> Pops;      // by car; no slot for GT3, whose recording carries them
    int64 PopsRead=0;
    void ReadPops(const FSimRecording& Recording);
    FRaceSurfaceEffects SurfaceWear;
    int32 CarsWithLights=0, CarsWithHaze=0, NumOutlets=0;
    int32 BrakeFlips=0, MovingBrakeFrames=0, HeatVisibleFrames=0, HeatVisiblePeak=0;
    int32 FlameCars=0, FlameCards=0, FlameVisiblePeak=0, FlameVisibleFrames=0;
    int64 LastFrame=INDEX_NONE;
};
