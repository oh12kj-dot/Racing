#pragma once
#include "CoreMinimal.h"

#if !UE_BUILD_SHIPPING && WITH_EDITOR
class USceneComponent;
class UPoseableMeshComponent;
class USkeletalMesh;

// Source-ready Development-only data loader. No product binding, no car
// physics, no independent avatar. Shell source admission remains separate.
namespace CC0FormulaProof
{
    struct FInteriorSection
    {
        FName Name;
        TArray<FVector> Vertices;
        TArray<int32> Indices;
        FName MaterialRole;
        FVector RelativePivot=FVector::ZeroVector; // only two moving members per side
    };
    bool LoadNeutralInterior(TArray<FInteriorSection>& Sections);

    // A profile binds a single approved shared skeletal asset; the caller pins
    // final import metadata and exact replay file identity once all morphs are
    // assembled. Each pose is an exact measured sample, not an interpolator.
    struct FReplayIdentity
    {
        FString AssetObjectPath;
        FString ReplayRelativePath; // relative to private project target
        uint64 ReplayFileFNV=0;
        FString ReplayAssetSHA; // exact JSON asset_sha256 field (final pinned source)
        FString ReplayPoseSHA;
        TArray<FName> CompleteMorphNames; // exact shared asset inventory
        FName Sample;
        TMap<FName,double> ActiveMorphWeights; // unspecified known targets zero
        bool bAngleDrive=false; // private recorded steering preview only
    };
    // Pinned final sampled-only 33-pose asset, exact sample name, fixed
    // signed wheel angle and explicit morph activation. No interpolation.
    bool LoadSignedExactIdentity(const FString& Sample,FReplayIdentity& Identity,double& Degrees);
    struct FExactReplay
    {
        bool BindHidden(USceneComponent* AxleParent,USkeletalMesh* SharedAsset,const FReplayIdentity& Identity);
        void Remove();
        UPoseableMeshComponent* Get() const;
        void SetVisible(bool bVisible);
        bool IsAngleDriven() const { return AngleSamples.Num()>1; }
        bool ApplyRecordedAngle(double Degrees,int32 ShiftSide=-1,double Curl=0.,double HeadYaw=0.);
        bool WriteNativeSkin(const FString& Path) const;
        double MaxRefErrorCm=0.,MaxBoneReadbackCm=0.,ImportY=1.;
    private:
        struct FAngleSample { double Degrees=0.; TArray<FTransform> Component; };
        TArray<FAngleSample> AngleSamples;
        TArray<int32> PaddleIndices[2];
        TArray<FTransform> PaddleLocal[2];
        TWeakObjectPtr<UPoseableMeshComponent> Mesh;
    };
}
#endif
