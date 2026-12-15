#pragma once

#include "CoreMinimal.h"
#include "Components/ActorComponent.h"
#include "VenueCrowdAnimation.generated.h"

class UProceduralMeshComponent;

UCLASS()
class UVenueCrowdAnimation : public UActorComponent
{
    GENERATED_BODY()
public:
    UVenueCrowdAnimation();
    struct FMotion { FVector Hip, Shoulder, Along, Across; float Phase; int8 Arm; };
    void AddSection(int32 Section, const TArray<FVector>& Vertices, const TArray<FVector>& Normals, const TArray<FMotion>& Motions);
    void SetMesh(UProceduralMeshComponent* InMesh) { Mesh = InMesh; }
    void ApplyPictureTime(double Seconds);
private:
    struct FMotionRange { int32 Begin, End; FMotion Motion; };
    struct FSection { int32 Index; TArray<FVector> Base, Normals; TArray<FMotionRange> Ranges; };
    TArray<FSection> Sections;
    UPROPERTY() TObjectPtr<UProceduralMeshComponent> Mesh;
    double LastPictureTime = 0.0;
    bool bHasPictureTime = false;
};
