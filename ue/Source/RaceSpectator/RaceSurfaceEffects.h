#pragma once
#include "CoreMinimal.h"
#include "SimRecording.h"

class AActor;
class UWorld;
class UDecalComponent;
class UMaterialInstanceDynamic;
class UInstancedStaticMeshComponent;
struct FTrackGeometry;
struct FTrackStation;

// Marbles already laid down, one per road cell, in recording order.
struct FMarbleLog
{
    TArray<int64> Frames;
    TArray<uint64> Order;
    TSet<uint64> Keys;
    static uint64 Key(double S,double T);
    bool Add(uint64 InKey,int64 Frame);
    // Forgets everything laid down after Frame and returns how many were removed.
    int32 Rewind(int64 Frame);
    void Reset() { Frames.Reset(); Order.Reset(); Keys.Reset(); }
    int32 Num() const { return Frames.Num(); }
};

// Grime and genuine tyre-deposited road marks. Visual history is driven
// exclusively by published recording indices, never by wall-clock delta.
class FRaceSurfaceEffects
{
public:
    void Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors,const FTrackGeometry* InTrack);
    // Material coverage for a recorded grime byte: 0 nose, 1 brake dust, 2 soil, 3 scuff.
    static float CoverageParam(uint8 Amount,int32 Layer);
    static bool DecalInRange(double DistanceSquaredCm) { return DistanceSquaredCm<30000.*30000.; }
    // Whether a car's tyres shed a marble at this sample, and where across the road it lands.
    static bool PlaceMarble(const SimCarStatus& Status,const FTrackStation& Station,uint32 Hash,double& OutT);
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
    const FTrackGeometry* Track=nullptr;
    FMarbleLog Marbles;
};
