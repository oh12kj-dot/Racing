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
    bool Bind(USceneComponent* Root,USkeletalMesh* Asset,bool bDynamicTurn=false,bool bSixPoint=false);
    bool IsTurn() const {return bTurn;}
    bool IsSix() const {return bSix;}
    bool Apply(double Degrees,int32 PaddleSide=-1,double PaddleAge=0.,double* PaddlePull=nullptr,int32* PaddleSample=nullptr);
    bool IsBound() const {return Figure.IsValid();}
    void SetVisible(bool bVisible);
    void ReportOnce(int32 Slot,int64 Frame,double Degrees,double Input,double Brake,double Throttle,UProceduralMeshComponent* Cabin,UProceduralMeshComponent* Wheel,UProceduralMeshComponent* Shoulder=nullptr);
    void ReportPaddleOnce(int32 Slot,int64 Frame,double Degrees,int32 Side,double Age,double Pull,int32 Sample,UProceduralMeshComponent* Cabin,UProceduralMeshComponent* Wheel,UProceduralMeshComponent* Shoulder,UProceduralMeshComponent* const* Plate,UProceduralMeshComponent* const* Link,UProceduralMeshComponent* const* Bracket);
private:
    TWeakObjectPtr<UPoseableMeshComponent> Figure;
    TArray<FTransform> Ref,Local,Pose,Result;
    TArray<int32> Parents,SampleBones;
    bool bReported=false,bTurn=false,bSix=false;
    uint8 TurnReported=0,PaddleReported[2]{};
};
#endif
