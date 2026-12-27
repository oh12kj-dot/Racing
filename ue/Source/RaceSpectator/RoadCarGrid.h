#pragma once
#include "CoreMinimal.h"
#include "DriverWear.h"

class UProceduralMeshComponent;
class FSimRecording;
class FPitCrewPlayback;

class FRoadCarGrid
{
public:
    bool Bind(UWorld* World,const TArray<FLinearColor>& Paint,bool bRain=false);
    int32 Num() const { return Cars.Num(); }
    void Apply(int32 Index,const FTransform& Body,const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha,const FPitCrewPlayback& PitCrew);
    void SetPhotoSubject(int32 Index);
    void SetGaragePaint(int32 Index, const FLinearColor* Color);
    static bool View(int32 Index,bool bPassenger,FVector& Eye,FVector& Target);
    UProceduralMeshComponent* Glass(int32 Index) const { return Cars.IsValidIndex(Index) ? Cars[Index].Glass.Get() : nullptr; }
    UProceduralMeshComponent* Wheel(int32 Index,int32 K) const { return Cars.IsValidIndex(Index) ? Cars[Index].Wheel[K].Get() : nullptr; }
    UProceduralMeshComponent* Caliper(int32 Index,int32 K) const { return Cars.IsValidIndex(Index) ? Cars[Index].Caliper[K].Get() : nullptr; }
    UProceduralMeshComponent* Shell(int32 Index) const { return Cars.IsValidIndex(Index) ? Cars[Index].Shell.Get() : nullptr; }
private:
    struct FCar
    {
        TWeakObjectPtr<UProceduralMeshComponent> Shell, Helm, Controls, Wheel[4], Caliper[4], Stop, Cluster, Glass;
        RaceDriver::FArm Arms[2];
        TWeakObjectPtr<UProceduralMeshComponent> Selector;
        TWeakObjectPtr<UProceduralMeshComponent> Flaps, FlapLevers, FlapRods; // Charger blower
        FLinearColor OriginalPaint;
        int32 LastReadout = -1;
        bool bWithdrawn = false;
    };
    TArray<FCar> Cars;
    int32 PhotoSubject = INDEX_NONE;
};
