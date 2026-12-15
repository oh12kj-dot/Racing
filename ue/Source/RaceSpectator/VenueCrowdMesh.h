#pragma once

#include "Components/MeshComponent.h"
#include "VenueCrowdMesh.generated.h"

struct FVenueCrowdSectionPose
{
    int32 Index;
    TArray<FVector> Positions, Normals;
};

using FVenueCrowdPose = TArray<FVenueCrowdSectionPose>;

UCLASS()
class UVenueCrowdMesh : public UMeshComponent
{
    GENERATED_BODY()
public:
    void AddSection(int32 Index, const TArray<int32>& Indices, const TArray<FVector>& Positions, const TArray<FVector>& Normals);
    void SetMotionBounds(const FBox& InBounds) { MotionBounds = InBounds; }
    void SetPose(TSharedRef<const FVenueCrowdPose, ESPMode::ThreadSafe> Pose);
    const FVenueCrowdPose& GetPose() const { return *LatestPose; }
    int32 GetNumMaterials() const override { return IndicesBySection.Num(); }

private:
    FPrimitiveSceneProxy* CreateSceneProxy() override;
    FBoxSphereBounds CalcBounds(const FTransform& LocalToWorld) const override;
    void SendRenderDynamicData_Concurrent() override;

    TArray<TArray<int32>> IndicesBySection;
    FVenueCrowdPose RestPose;
    FBox MotionBounds = FBox(ForceInit);
    TSharedRef<const FVenueCrowdPose, ESPMode::ThreadSafe> LatestPose = MakeShared<FVenueCrowdPose, ESPMode::ThreadSafe>();
};
