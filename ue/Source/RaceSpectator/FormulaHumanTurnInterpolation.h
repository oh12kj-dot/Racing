#pragma once
#include "CoreMinimal.h"

#if !UE_BUILD_SHIPPING
// Candidate-only interpolation math; intentionally unreachable until the
// exact native source-local shell and complete restraint proof are ready.
namespace FormulaHumanTurn
{
    struct FJointSample {FVector Position;FQuat Delta;};
    struct FTurnSample {const TCHAR* Name;FVector Reference;bool bWheelLocal;FJointSample Pose[15];};
#include "FormulaHumanTurnPose.inl"

    inline FQuat Wheel(double Degrees)
    {
        return FQuat(FRotator(9.,0.,0.))*FQuat(FVector::ForwardVector,FMath::DegreesToRadians(Degrees));
    }
    inline bool Interval(double Degrees,int32& A,int32& B,double& T)
    {
        if(!FMath::IsFinite(Degrees)||Degrees<-33.||Degrees>33.)return false;
        A=0;
        while(A<13&&Degrees>TurnAngles[A+1])++A;
        B=A+1;T=(Degrees-TurnAngles[A])/(TurnAngles[B]-TurnAngles[A]);
        return true;
    }
    inline FJointSample Evaluate(const FTurnSample& Row,int32 A,int32 B,double T,double Degrees)
    {
        const auto& P=Row.Pose[A];const auto& Q=Row.Pose[B];
        if(!Row.bWheelLocal)
            return {FMath::Lerp(P.Position,Q.Position,T),FQuat::Slerp(P.Delta,Q.Delta,T).GetNormalized()};
        const FVector W(44.,0.,56.8);
        const FQuat QA=Wheel(TurnAngles[A]),QB=Wheel(TurnAngles[B]),Actual=Wheel(Degrees);
        const FVector LocalP=QA.UnrotateVector(P.Position-W),LocalQ=QB.UnrotateVector(Q.Position-W);
        const FQuat LocalD=FQuat::Slerp(QA.Inverse()*P.Delta,QB.Inverse()*Q.Delta,T).GetNormalized();
        return {W+Actual.RotateVector(FMath::Lerp(LocalP,LocalQ,T)),(Actual*LocalD).GetNormalized()};
    }
}
#endif
