#pragma once
#include "CoreMinimal.h"
#include "DriverWear.h"
#include "RoadHumanV2.h"

class UProceduralMeshComponent;
class FSimRecording;
class FPitCrewPlayback;

class FRoadCarGrid
{
public:
    bool Bind(UWorld* World,const TArray<FLinearColor>& Paint,bool bRain=false,bool bDriverFigureV2=false);
    int32 Num() const { return Cars.Num(); }
    void Apply(int32 Index,const FTransform& Body,const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha,const FPitCrewPlayback& PitCrew);
    void SetPhotoSubject(int32 Index);
    void SetGaragePaint(int32 Index, const FLinearColor* Color);
    static bool View(int32 Index,bool bPassenger,FVector& Eye,FVector& Target);
    UProceduralMeshComponent* Glass(int32 Index) const { return Cars.IsValidIndex(Index) ? Cars[Index].Glass.Get() : nullptr; }
    UProceduralMeshComponent* Wheel(int32 Index,int32 K) const { return Cars.IsValidIndex(Index) ? Cars[Index].Wheel[K].Get() : nullptr; }
    UProceduralMeshComponent* Caliper(int32 Index,int32 K) const { return Cars.IsValidIndex(Index) ? Cars[Index].Caliper[K].Get() : nullptr; }
    UProceduralMeshComponent* Shell(int32 Index) const { return Cars.IsValidIndex(Index) ? Cars[Index].Shell.Get() : nullptr; }
    void UpdateDriverLODCamera(const FVector& Eye,int32 Cabin,bool bCloseUp);
#if !UE_BUILD_SHIPPING
    void WriteDriverReport(const FString& Path,int32 Index,int64 Frame,double Alpha) const;
#endif
private:
    struct FBindContext;
    struct FCar
    {
        TWeakObjectPtr<UProceduralMeshComponent> Shell, Helm, Controls, Wheel[4], Caliper[4], Stop, Cluster, Glass;
        RaceDriver::FArm Arms[2];
        TWeakObjectPtr<UProceduralMeshComponent> Selector,LegacyBody,CabinTrim,Pedals[3];
        FRoadHumanV2 Human;
        FVector PedalCentre[3]{},PedalPivot[3]{},PedalHalf[3]{};
        bool bRoadV2=false;
        FTransform HumanWheel;
        FVector HumanKnob=FVector::ZeroVector;
        RoadShiftV2::FPose HumanShift;
        // Immutable observed M2 shifts; no future frame reads, and no rolling
        // history truncation can change a grasp while the hand is in contact.
        struct FManualEventState {int64 Tick;int32 To;RoadShiftV2::FPose Start;};
        TArray<FManualEventState> ManualEvents;
        const FSimRecording* ManualRecording=nullptr;
        int64 ManualScannedThrough=0;
        bool bHumanVisible=false;
        TWeakObjectPtr<UProceduralMeshComponent> Flaps, FlapLevers, FlapRods; // Charger blower
        FLinearColor OriginalPaint;
        int32 LastReadout = -1;
        bool bWithdrawn = false;
    };
    TArray<FCar> Cars;
    int32 PhotoSubject = INDEX_NONE;
};
