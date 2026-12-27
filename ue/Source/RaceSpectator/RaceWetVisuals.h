#pragma once
#include "CoreMinimal.h"

class FSimRecording;
class UProceduralMeshComponent;
class UPrimitiveComponent;
class FRoadCarGrid;

class FRaceWetVisuals
{
public:
    void Bind(AActor* Owner,const TArray<TArray<TWeakObjectPtr<AActor>>>& Cars,bool bUseWindscreens,const FRoadCarGrid* Road=nullptr);
    bool HasCabinGlass(int32 CabinCar) const;
    void Draw(const FSimRecording& Recording,int64 Frame,double Seconds,const FTransform& Camera,int32 CabinCar);
    inline bool HasAirRain() const { return Air.IsValid(); }
    void WriteReport(const FString& Path) const;
private:
    struct FCards;
    struct FGlass
    {
        static constexpr int32 NY=29,NZ=19;
        FBox Bounds{ForceInit};
        TArray<float> Depth;
        // Height of the pane along the glass, against its width. GT3 keeps its tuned value.
        double Aspect=.61;
        int32 Wipers=1; // 1: one arm in the middle (GT3); 2: a pair in tandem (road cars)
        bool bRightHand=false;
        void Trace(const TArray<FVector>& Points,const TArray<int32>& Triangles,double FromX);
        bool Project(double U,double V,FVector& Position) const;
    };
    TArray<TWeakObjectPtr<UPrimitiveComponent>> GlassComponents;
    void DrawPane(const FSimRecording& Recording,int64 Frame,double Seconds,int32 Car,bool bOutside,FCards& Drops,FCards& Arm);
    void DrawCabinPane(const FSimRecording& Recording,int64 Frame,double Seconds,int32 Car,const FVector& Cam,FCards& Drops,FCards& Arm);
    bool ShowScreenWater(double Seconds,double Speed,int32 Car); // false: draw the cards
    TArray<int32> GlassIndex;
    TArray<FGlass> Glass;
    TWeakObjectPtr<UProceduralMeshComponent> Spray, Air, Beads, Blade, Water;
    TWeakObjectPtr<class UMaterialInstanceDynamic> WaterLook;
    int32 WaterPane=INDEX_NONE;
    int32 AirPeak=0, SprayPeak=0, BeadPeak=0, ClearedPeak=0, BladePeak=0, Frames=0, Parked=0;
};
