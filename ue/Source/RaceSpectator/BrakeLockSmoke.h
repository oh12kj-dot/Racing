#pragma once

#include "CoreMinimal.h"
class AActor;
class UProceduralMeshComponent;
class FSimRecording;

/** Small, deterministic, dry tyre-smoke layer based only on recorded longitudinal wheel lock. */
class FBrakeLockSmoke
{
public:
    static float Strength(float Speed, float Pedal, float NormalLoad, float NegativeSlip);
    void Bind(AActor* Owner);
    void Update(const FSimRecording& Recording, int64 PictureFrame, const FVector& ViewPosition);
    int32 VisiblePuffs() const { return Puffs; }
    bool IsBound() const { return Component.IsValid(); }

private:
    TWeakObjectPtr<UProceduralMeshComponent> Component;
    int64 LastPicture = INDEX_NONE;
    FVector LastEye = FVector::ZeroVector;
    int32 Puffs = 0;
};
