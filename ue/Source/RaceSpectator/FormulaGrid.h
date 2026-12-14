#pragma once
#include "CoreMinimal.h"

class UProceduralMeshComponent;
struct FSimFrame;
class FPitCrewPlayback;

// One visual assembly per slot. Nothing is looked up by GT3 name or scaled from a road car.
// Positions below the pose boundary are in centimetres relative to the axle midpoint.
class FFormulaGrid
{
public:
    bool Bind(UWorld* World, const TArray<FLinearColor>& Paint);
    int32 Num() const { return Cars.Num(); }
    void Apply(int32 Index,const FTransform& Body,const FSimFrame& A,const FSimFrame& B,double Alpha,const FPitCrewPlayback& PitCrew);
    static UProceduralMeshComponent* CreatePitWheel(AActor* Owner,bool bFront);
    static bool View(FVector& Eye,FVector& Target);

private:
    struct FCar
    {
        TWeakObjectPtr<UProceduralMeshComponent> Tub, Helm, Controls, Panel, Arm[2], Wheel[4];
        int32 LastPanel = -1;
    };
    TArray<FCar> Cars;
};
