#pragma once
#include "CoreMinimal.h"
#if !UE_BUILD_SHIPPING
class UPoseableMeshComponent;
class USkeletalMesh;
class USceneComponent;
class UProceduralMeshComponent;
// Explicit development-only AX26 specimen. Never enables the product figure.
class FFormulaHumanV2
{
public:
    bool Bind(USceneComponent* Root,USkeletalMesh* Asset,bool bDynamicTurn=false);
    bool IsTurn() const {return bTurn;}
    bool Apply(double Degrees);
    bool IsBound() const {return Figure.IsValid();}
    void SetVisible(bool bVisible);
    void ReportOnce(int32 Slot,int64 Frame,double Degrees,double Input,double Brake,double Throttle,UProceduralMeshComponent* Cabin,UProceduralMeshComponent* Wheel,UProceduralMeshComponent* Shoulder=nullptr);
private:
    TWeakObjectPtr<UPoseableMeshComponent> Figure;
    TArray<FTransform> Ref,Local,Pose,Result;
    TArray<int32> Parents,SampleBones;
    bool bReported=false,bTurn=false;
    uint8 TurnReported=0;
};
#endif
