#pragma once

#include "CoreMinimal.h"

class AActor;
class UMaterialInterface;
class UMaterialInstanceDynamic;
class UProceduralMeshComponent;
class USceneComponent;

namespace RacePitCrew
{
    /** World-space joint centers, in Unreal centimeters. Foot marks the ankle,
        Hand marks the wrist, Chest marks the shoulder line. Forward is horizontal. */
    struct FPose
    {
        FVector Pelvis, Chest, Head;
        FVector Shoulder[2], Elbow[2], Hand[2], Hip[2], Knee[2], Foot[2];
        // Sagittal boot articulation in degrees; zero while planted.
        double ToeLift[2] = {};
        FVector Forward = FVector::ForwardVector;
        FVector HeadForward = FVector::ZeroVector; // optional line of sight to arriving driver, tool or hub
        // Optional hand direction for tyre contact / gun pointing, otherwise use forearm.
        FVector HandForward[2] = {FVector::ZeroVector, FVector::ZeroVector};
    };

    /** Lightweight segmented human with organically shaped opaque surfaces.
        Shapes are built once; Pose only changes rigid part transforms. */
    class FRig
    {
    public:
        void Build(AActor* Owner, USceneComponent* Parent, UMaterialInterface* Master, int32 Team, int32 Role);
        void Pose(const FPose& World);
        void SetVisible(bool bVisible);
        void SetTeam(int32 Team);
        void Destroy();

    private:
        void Attach(int32 Slot, const FVector& Center, const FQuat& Rotation, const FVector& Scale=FVector::OneVector);
        UProceduralMeshComponent* Parts[16] = {};
        UMaterialInstanceDynamic* SuitMaterial = nullptr;
        UMaterialInstanceDynamic* TeamPanel = nullptr;
        UMaterialInstanceDynamic* HelmetMaterial = nullptr;
        int32 CurrentTeam = INDEX_NONE;
        int32 BuildRole = 0;
        bool bVisible = false;
    };
}
