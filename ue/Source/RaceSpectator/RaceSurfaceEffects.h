#pragma once
#include "CoreMinimal.h"
#include "SimRecording.h"

class AActor;
class UWorld;
class UDecalComponent;
class UMaterialInstanceDynamic;
class UInstancedStaticMeshComponent;

// Grime and genuine tyre-deposited road marks. Visual history is driven
// exclusively by published recording indices, never by wall-clock delta.
class FRaceSurfaceEffects
{
public:
    void Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors);
    void Apply(const FSimRecording& Recording,int64 Frame);
    void UpdateEye(const FVector& Eye);
    void WriteReport(const FString& Path) const;
private:
    struct FLayer
    {
        TWeakObjectPtr<UDecalComponent> Component;
        TWeakObjectPtr<UMaterialInstanceDynamic> Material;
        uint8 Last=0;
    };
    struct FCarBinding
    {
        TWeakObjectPtr<AActor> Body;
        FBox Box=FBox(ForceInit);
        FLayer Nose, Soil[2], Dust[2], Scuff;
        FIntVector ScuffPoint=FIntVector::ZeroValue;
    };
    TArray<FCarBinding> Cars;
    TWeakObjectPtr<AActor> RoadActor;
    TWeakObjectPtr<UInstancedStaticMeshComponent> Road[2];
    int64 LastFrame=INDEX_NONE;
    TArray<int64> MarkFrames[2];
    int32 Seeks=0;
};
