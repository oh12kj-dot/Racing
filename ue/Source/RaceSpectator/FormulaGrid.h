#pragma once
#include "CoreMinimal.h"
#include "DriverWear.h"
#if !UE_BUILD_SHIPPING
#include "FormulaHumanV2.h"
#if WITH_EDITOR
#include "CC0FormulaProofData.h"
#endif
#endif

class UProceduralMeshComponent;
class FSimRecording;
class FPitCrewPlayback;

// One visual assembly per slot: a real team's body (FormulaRoster.h) or the fictional AX-26. Nothing is looked up by GT3 name or scaled from a road car.
// Positions below the pose boundary are in centimetres relative to the axle midpoint.
class FFormulaGrid
{
public:
    bool Bind(UWorld* World, const TArray<FLinearColor>& Paint);
    int32 Num() const { return Cars.Num(); }
    void Apply(int32 Index,const FTransform& Body,const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha,const FPitCrewPlayback& PitCrew);
    static UProceduralMeshComponent* CreatePitWheel(AActor* Owner,bool bFront);
    static bool View(int32 Index,FVector& Eye,FVector& Target);
    static FVector Exhaust(int32 Index); // the end of the tail pipe on that slot's body
    UProceduralMeshComponent* Wheel(int32 Index,int32 K) const { return Cars.IsValidIndex(Index) ? Cars[Index].Wheel[K].Get() : nullptr; }
    UProceduralMeshComponent* Tub(int32 Index) const { return Cars.IsValidIndex(Index) ? Cars[Index].Tub.Get() : nullptr; }
    // Garage: show only this slot (INDEX_NONE = all). Applied at once and kept by Apply.
    void SetSubject(int32 Index);
    void SetGaragePaint(int32 Index, const FLinearColor* Color);

private:
    struct FCar
    {
        TWeakObjectPtr<UProceduralMeshComponent> Tub, Helm, Controls, Panel, Wheel[4];
        RaceDriver::FArm Arms[2];
#if !UE_BUILD_SHIPPING
        TWeakObjectPtr<UProceduralMeshComponent> CandidateTub,TurnShoulder,PaddleControls,PaddlePlate[2],PaddleLink[2],PaddleBracket[2];
        FFormulaHumanV2 Human;
#if WITH_EDITOR
        CC0FormulaProof::FExactReplay CC0;
        TWeakObjectPtr<UProceduralMeshComponent> CC0Cabin,CC0Rocker;
        int64 CC0LastShiftFrame=-1;
        TArray<TWeakObjectPtr<UProceduralMeshComponent>> CC0Pieces;
        FString CC0Sample;
        double CC0Degrees=0.;
        bool bCC0Reported=false;
#endif
#endif
        FColor OriginalPaint;
        int32 LastPanel = -1;
    };
    TArray<FCar> Cars;
    int32 Subject=INDEX_NONE;
};
