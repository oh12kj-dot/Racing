#pragma once
#include "CoreMinimal.h"

class FSimRecording;
class UProceduralMeshComponent;
class UStaticMeshComponent;

class FRaceWetVisuals
{
public:
    void Bind(AActor* Owner,const TArray<TArray<TWeakObjectPtr<AActor>>>& Cars,bool bUseWindscreens);
    bool HasCabinGlass(int32 CabinCar) const;
    void Draw(const FSimRecording& Recording,int64 Frame,double Seconds,const FTransform& Camera,int32 CabinCar);
    inline bool HasAirRain() const { return Air.IsValid(); }
    void WriteReport(const FString& Path) const;
private:
    struct FGlass
    {
        static constexpr int32 NY=29,NZ=19;
        FBox Bounds{ForceInit};
        TArray<float> Depth;
        bool Project(double U,double V,FVector& Position) const;
    };
    TArray<TWeakObjectPtr<UStaticMeshComponent>> GlassComponents;
    TArray<int32> GlassIndex;
    TArray<FGlass> Glass;
    TWeakObjectPtr<UProceduralMeshComponent> Spray, Air, Beads, Blade;
    int32 AirPeak=0, SprayPeak=0, BeadPeak=0, ClearedPeak=0, BladePeak=0, Frames=0, Parked=0;
};
