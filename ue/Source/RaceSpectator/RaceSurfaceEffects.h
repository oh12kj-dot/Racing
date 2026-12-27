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

// How a class of car marks the road.
struct FTyreMarkStyle
{
    float FrontM=.30f, RearM=.31f; // tread width
    bool bMarbles=true;            // slicks shed marbles, road tyres hardly do
};

// Grime and genuine tyre-deposited road marks. Visual history is driven
// exclusively by published recording indices, never by wall-clock delta.
class FRaceSurfaceEffects
{
public:
    void Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors,const FTrackGeometry* InTrack,
        const FTyreMarkStyle& InStyle=FTyreMarkStyle());
    // Material coverage for a recorded grime byte: 0 nose, 1 brake dust, 2 soil, 3 scuff.
    static float CoverageParam(uint8 Amount,int32 Layer);
    static bool DecalInRange(double DistanceSquaredCm) { return DistanceSquaredCm<30000.*30000.; }
    // Length (m) of the streak one recorded mark stands for: the way to the next sample, a tenth of a second on.
    static double StreakLength(uint8 SpeedMps) { return FMath::Clamp(SpeedMps*.1*1.45,1.4,8.); }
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
    FTyreMarkStyle Style;
    bool bSoftStreaks=false;
    const FTrackGeometry* Track=nullptr;
    FMarbleLog Marbles;
};
