#pragma once
#include "CoreMinimal.h"
#include "RoadShiftV2.h"
class UPoseableMeshComponent;
class USkeletalMesh;
class UProceduralMeshComponent;
class USceneComponent;
namespace RoadFitV2 { struct FCarFit; }

// V15 measured adult shared mesh, retargeted against individual Road controls.
// No scaled limbs, physical inputs, external animation state or future frames.
class FRoadHumanV2
{
public:
    static bool ValidAsset(USkeletalMesh* Asset);
    static bool HasCalibratedGrip(int32 Family);
    bool Bind(USceneComponent* Root,USkeletalMesh* Asset,const RoadFitV2::FCarFit& Fit,int32 Family,const TArray<FVector>& WheelVertices);
    bool IsBound() const {return Figure.IsValid();}
    bool Apply(const RoadFitV2::FCarFit& Fit,const FTransform& Wheel,const FVector& Knob,const FQuat& KnobQ,
        const RoadShiftV2::FPose& Shift,const FRotator& Gaze,const FVector& Load,
        const FVector& BrakePad,const FVector& ThrottlePad,const FVector& ClutchPad,double Brake,double Gas,double FootBlend);
    void SetVisible(bool Visible);
#if !UE_BUILD_SHIPPING
    void UpdateLODCamera(const FVector& Eye,bool bCabin,bool bCloseUp);
    void ReportLOD(int32 Slot,int64 Frame) const;
    void Report(const FString& Path,int32 Family,int32 Slot,int64 Frame,double Alpha,const FTransform& Wheel,const FVector& Knob,
        const RoadShiftV2::FPose& Shift,const TArray<UProceduralMeshComponent*>& Cabin) const;
#endif
private:
    TWeakObjectPtr<UPoseableMeshComponent> Figure;
#if !UE_BUILD_SHIPPING
    double LODCameraDistance=-1.;bool bLODCameraCabin=false;
#endif
    TArray<FTransform> Local,Reference,Pose,Result;
    TArray<int32> Parent;
    TArray<uint8> Override;
    int32 Pelvis=-1,Spine=-1,Neck=-1,Head=-1;
    int32 Arm[2][3]{},Leg[2][3]{},Clavicle[2]{};
    int32 Fingers[2][4][3]{},Thumb[2][3]{};
    FVector H=FVector::ZeroVector;double ReclineDeg=0.;
    bool bOfficialAdult=false;
    FVector JointGoal[2]{};
    double LastReach=0.,LastClutch=0.,LastElbow[2]{},LastWrist[2]{},LastKnee[2]{},LastGripError[2]{};
    uint32 Failures=0;
    struct FRimSample { double Angle=0.,Axial=0.,Radial=0.;FVector Centre{},Tangent{},Ax{},Rad{}; };
    TArray<FRimSample> RimSamples;
    bool ReadRim(int32 Family,const TArray<FVector>& Points);
    FRimSample RimAt(const FVector& LocalPoint) const;
    bool ReadRig(USkeletalMesh* Asset);
};
