#pragma once
#include "CoreMinimal.h"

class UProceduralMeshComponent;
struct FSimFrame;

class FRoadCarGrid
{
public:
    bool Bind(UWorld* World,const TArray<FLinearColor>& Paint);
    int32 Num() const { return Cars.Num(); }
    void Apply(int32 Index,const FTransform& Body,const FSimFrame& A,const FSimFrame& B,double Alpha);
    static bool View(int32 Index,bool bPassenger,FVector& Eye,FVector& Target);
    void ProbeTick(UWorld* World,int32 Slot,const TArray<FTransform>& Bodies,FVector Eye,FRotator Look,int64 Frame);
    void ProbeStop();
    FString ProbeReport() const;
private:
    TSharedPtr<struct FRoadMirrorProbe> Probe;
    struct FCar
    {
        TWeakObjectPtr<UProceduralMeshComponent> Shell, Helm, Controls, Arm[2], Wheel[4], Caliper[4], Stop, Cluster;
        int32 LastReadout = -1;
    };
    TArray<FCar> Cars;
};
