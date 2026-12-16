#pragma once

#include "CoreMinimal.h"
#include "Components/ActorComponent.h"
#include "VenueCrowdMesh.h"
#include "VenueCrowdAnimation.generated.h"

UCLASS()
class UVenueCrowdAnimation : public UActorComponent
{
    GENERATED_BODY()
public:
    UVenueCrowdAnimation();
    struct FMotion { FVector Hip, Shoulder, Along, Across; float Phase; int8 Arm; };
    void AddSection(int32 Section, const TArray<FVector>& Vertices, const TArray<FVector>& Normals, const TArray<FMotion>& Motions);
    void SetMesh(UVenueCrowdMesh* InMesh) { Mesh = InMesh; }
    void ApplyPictureTime(double Seconds);
    // Encloses all poses, including arm rotation followed by body rotation.
    FBox GetConservativeLocalBounds() const;
private:
    struct FMotionRange { int32 Begin, End; FMotion Motion; };
    struct FSection { int32 Index; TArray<FVector> Base, Normals; TArray<FMotionRange> Ranges; };
    TArray<FSection> Sections;
    UPROPERTY() TObjectPtr<UVenueCrowdMesh> Mesh;
    double LastPictureTime = 0.0;
    bool bHasPictureTime = false;
};
