#include "FormulaHumanV2.h"
#if !UE_BUILD_SHIPPING
#include "Components/PoseableMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "GameFramework/Actor.h"
#include "HumanDriverV2QA.h"
#include "FormulaHumanTurnInterpolation.h"
#include "Rendering/SkeletalMeshRenderData.h"
#include "SkeletalRenderPublic.h"
#include "Misc/App.h"
namespace
{
    struct FJointSample {FVector Position;FQuat Delta;};
    struct FSample {const TCHAR* Name;FVector Reference;FJointSample Pose[3];};
#include "FormulaHumanPose.inl"
}
bool FFormulaHumanV2::Bind(USceneComponent* Root,USkeletalMesh* Asset,bool bDynamicTurn)
{
    if(!Root||!Asset)return false;
    const auto& S=Asset->GetRefSkeleton();const int32 N=S.GetNum();
    if(N!=50&&N!=51)return false;
    Local=S.GetRefBonePose();Ref.SetNum(N);Pose.SetNum(N);Result.SetNum(N);Parents.SetNum(N);
    for(int32 I=0;I<N;++I)
    {
        Parents[I]=S.GetParentIndex(I);
        if(Parents[I]>=I||(I>0&&Parents[I]<0)||Local[I].ContainsNaN()||!Local[I].GetScale3D().Equals(FVector::OneVector,.01))return false;
        Ref[I]=Parents[I]<0?Local[I]:Local[I]*Ref[Parents[I]];
    }
    bTurn=bDynamicTurn;
    const auto AddRow=[&](const auto& Row)
    {
        const int32 Id=S.FindBoneIndex(FName(Row.Name));
        if(Id<0||!Ref[Id].GetLocation().Equals(Row.Reference,.30))return false;
        SampleBones.Add(Id);return true;
    };
    if(bTurn){for(const auto& Row:FormulaHumanTurn::TurnTable)if(!AddRow(Row))return false;}
    else{for(const auto& Row:SampleTable)if(!AddRow(Row))return false;}
    auto* Owner=Root->GetOwner();auto* C=NewObject<UPoseableMeshComponent>(Owner);Owner->AddInstanceComponent(C);
    C->SetupAttachment(Root);C->SetRelativeTransform(FTransform::Identity);C->SetSkinnedAssetAndUpdate(Asset);
    C->SetCollisionEnabled(ECollisionEnabled::NoCollision);C->SetGenerateOverlapEvents(false);C->SetCastShadow(false);C->RegisterComponent();
    if(C->BoneSpaceTransforms.Num()!=N){C->DestroyComponent();return false;}
    Figure=C;SetVisible(false);return true;
}
bool FFormulaHumanV2::Apply(double Degrees)
{
    // Explicit Development-only specimens: original near-neutral or sampled
    // +/-33 turn diagnostic. Never clamp the human while the recorded wheel
    // actually continues turning, and never activate ordinary v2.
    auto* C=Figure.Get();if(!C||!FMath::IsFinite(Degrees)||FMath::Abs(Degrees)>(bTurn?33.:1.))return false;
    int32 A=Degrees<0.?0:1,B=A+1;double Blend=Degrees<0.?Degrees+1.:Degrees;
    if(bTurn&&!FormulaHumanTurn::Interval(Degrees,A,B,Blend))return false;
    Pose=Ref;TArray<uint8> Set;Set.Init(0,Ref.Num());
    for(int32 J=0;J<SampleBones.Num();++J)
    {
        const int32 Id=SampleBones[J];
        FQuat D;FVector X;
        if(bTurn)
        {
            const auto P=FormulaHumanTurn::Evaluate(FormulaHumanTurn::TurnTable[J],A,B,Blend,Degrees);
            D=P.Delta;X=P.Position;
        }
        else
        {
            const auto& Row=SampleTable[J];const auto& P=Row.Pose[A];const auto& Q=Row.Pose[B];
            D=FQuat::Slerp(P.Delta,Q.Delta,Blend).GetNormalized();X=FMath::Lerp(P.Position,Q.Position,Blend);
        }
        Pose[Id]=FTransform(D*Ref[Id].GetRotation(),X,FVector::OneVector);Set[Id]=1;
    }
    for(int32 I=0;I<Ref.Num();++I)
    {
        if(!Set[I]&&Parents[I]>=0)Pose[I]=Local[I]*Pose[Parents[I]];
        Result[I]=Parents[I]<0?Pose[I]:Pose[I].GetRelativeTransform(Pose[Parents[I]]);
        if(Result[I].ContainsNaN())return false;
    }
    C->BoneSpaceTransforms=Result;C->MarkRefreshTransformDirty();C->RefreshBoneTransforms();return true;
}
void FFormulaHumanV2::SetVisible(bool bVisible){if(auto* C=Figure.Get())C->SetVisibility(bVisible,true);}
void FFormulaHumanV2::ReportOnce(int32 Slot,int64 Frame,double Degrees,double Input,double Brake,double Throttle,UProceduralMeshComponent* Cabin,UProceduralMeshComponent* Wheel,UProceduralMeshComponent* Shoulder)
{
    const uint8 Bin=Degrees>=25.?8:Degrees<=-25.?16:Degrees>=10.?2:Degrees<=-10.?4:1;
    if((bTurn?(TurnReported&Bin)!=0:bReported)||!Cabin||!Wheel||!FApp::CanEverRender()||(bTurn&&!Shoulder))return;
    auto* C=Figure.Get();const auto* Asset=C?Cast<USkeletalMesh>(C->GetSkinnedAsset()):nullptr;const auto* D=Asset?Asset->GetResourceForRendering():nullptr;
    if(!D||D->LODRenderData.IsEmpty())return;
    TArray<FFinalSkinVertex> V;C->GetCPUSkinnedVertices(V,0);TArray<uint32> I;D->LODRenderData[0].MultiSizeIndexContainer.GetIndexBuffer(I);
    TArray<HumanRuntimeQA::FTri> Body;const FTransform RefFrame=Cabin->GetComponentTransform(),T=C->GetComponentTransform();
    const auto At=[&](uint32 J){return RefFrame.InverseTransformPosition(T.TransformPosition(FVector(V[J].Position)));};
    for(int32 K=0;K+2<I.Num();K+=3)if(I[K]<uint32(V.Num())&&I[K+1]<uint32(V.Num())&&I[K+2]<uint32(V.Num()))Body.Emplace(At(I[K]),At(I[K+1]),At(I[K+2]));
    const auto Hard=HumanRuntimeQA::Compare(Body,HumanRuntimeQA::ReadProc(Cabin,RefFrame));const auto Rim=HumanRuntimeQA::Compare(Body,HumanRuntimeQA::ReadProc(Wheel,RefFrame));
    double Error=0.;for(int32 Id:SampleBones)Error=FMath::Max(Error,FVector::Dist(C->GetBoneTransform(Id,FTransform::Identity).GetLocation(),Pose[Id].GetLocation()));
    if(bTurn)
    {
        const auto Belts=HumanRuntimeQA::Compare(Body,HumanRuntimeQA::ReadProc(Shoulder,RefFrame));
        UE_LOG(LogTemp,Display,TEXT("FormulaHumanTurnDiagnostic slot=%d tick=%lld signed_bin=%u steering_input=%.8f wheel_deg=%.6f brake=%.4f throttle=%.4f skin_tri=%d hard_tri=%d hard_pairs=%d wheel_tri=%d wheel_pairs=%d shoulder_tri=%d shoulder_pairs=%d bone_error_cm=%.6f visual_four_point_only=1"),Slot,Frame,uint32(Bin),Input,Degrees,Brake,Throttle,Body.Num(),Hard.OtherTriangles,Hard.Crossings,Rim.OtherTriangles,Rim.Crossings,Belts.OtherTriangles,Belts.Crossings,Error);
        if(Body.Num()>0&&Hard.OtherTriangles>0&&Rim.OtherTriangles>0&&Belts.OtherTriangles>0)TurnReported|=Bin;
    }
    else
    {
        UE_LOG(LogTemp,Display,TEXT("FormulaHumanDiagnostic slot=%d tick=%lld steering_input=%.8f wheel_deg=%.6f brake=%.4f throttle=%.4f skin_tri=%d hard_tri=%d hard_pairs=%d wheel_tri=%d wheel_pairs=%d bone_error_cm=%.6f static_only=1"),Slot,Frame,Input,Degrees,Brake,Throttle,Body.Num(),Hard.OtherTriangles,Hard.Crossings,Rim.OtherTriangles,Rim.Crossings,Error);
        bReported=Body.Num()>0&&Hard.OtherTriangles>0&&Rim.OtherTriangles>0;
    }
}
#endif
