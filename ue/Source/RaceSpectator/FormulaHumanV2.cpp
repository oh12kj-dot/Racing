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
    struct FPaddleSample {double Age,Pull;FJointSample Index[3];};
#include "FormulaPaddleSamples.inl"
}
bool FFormulaHumanV2::Bind(USceneComponent* Root,USkeletalMesh* Asset,bool bDynamicTurn,bool bSixPoint)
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
    bTurn=bDynamicTurn;bSix=bTurn&&bSixPoint;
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
bool FFormulaHumanV2::Apply(double Degrees,int32 PaddleSide,double PaddleAge,double* PaddlePull,int32* PaddleSample)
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
    if(PaddlePull)*PaddlePull=0.;if(PaddleSample)*PaddleSample=-1;
    if(PaddleSide>=0)
    {
        if(!bTurn||PaddleSide>1||!FMath::IsFinite(PaddleAge)||PaddleAge<0.||FMath::Abs(Degrees)>.2)return false;
        // Fixed sampled trajectory, with the return replaying the same tested
        // configurations in reverse. Select a proven point rather than inventing
        // intermediate finger skin. 2 degree short-stroke is a visual model.
        double Forward=PaddleAge;
        if(PaddleAge>2.25&&PaddleAge<=2.65)Forward=2.25;
        else if(PaddleAge>2.65&&PaddleAge<=7.15)Forward=FMath::Lerp(2.25,1.25,(PaddleAge-2.65)/4.5);
        else if(PaddleAge>7.15&&PaddleAge<=8.15)Forward=FMath::Lerp(1.25,.75,PaddleAge-7.15);
        else if(PaddleAge>8.15)Forward=FMath::Lerp(.75,0.,FMath::Clamp((PaddleAge-8.15)/1.15,0.,1.));
        const FPaddleSample* Table=PaddleSide?PaddleL:PaddleR;int32 Chosen=0;
        for(int32 J=1;J<25;++J)if(FMath::Abs(Table[J].Age-Forward)<FMath::Abs(Table[Chosen].Age-Forward))Chosen=J;
        const auto& Point=Table[Chosen];const FQuat Actual=FormulaHumanTurn::Wheel(Degrees);const FVector W(44.,0.,56.8);
        const auto* Asset=Cast<USkeletalMesh>(C->GetSkinnedAsset());if(!Asset)return false;
        const auto& Bones=Asset->GetRefSkeleton();
        for(int32 J=0;J<3;++J)
        {
            const FName Name(*FString::Printf(TEXT("finger_3_%d_%s"),J+1,PaddleSide?TEXT("L"):TEXT("R")));
            const int32 Id=Bones.FindBoneIndex(Name);if(!Ref.IsValidIndex(Id))return false;
            Pose[Id]=FTransform((Actual*Point.Index[J].Delta).GetNormalized()*Ref[Id].GetRotation(),W+Actual.RotateVector(Point.Index[J].Position),FVector::OneVector);Set[Id]=1;
        }
        if(PaddlePull)*PaddlePull=Point.Pull;if(PaddleSample)*PaddleSample=Chosen;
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
        UE_LOG(LogTemp,Display,TEXT("FormulaHumanTurnDiagnostic slot=%d tick=%lld signed_bin=%u steering_input=%.8f wheel_deg=%.6f brake=%.4f throttle=%.4f skin_tri=%d hard_tri=%d hard_pairs=%d wheel_tri=%d wheel_pairs=%d shoulder_tri=%d shoulder_pairs=%d bone_error_cm=%.6f visual_restraint_points=%d"),Slot,Frame,uint32(Bin),Input,Degrees,Brake,Throttle,Body.Num(),Hard.OtherTriangles,Hard.Crossings,Rim.OtherTriangles,Rim.Crossings,Belts.OtherTriangles,Belts.Crossings,Error,bSix?6:4);
        if(Body.Num()>0&&Hard.OtherTriangles>0&&Rim.OtherTriangles>0&&Belts.OtherTriangles>0)TurnReported|=Bin;
    }
    else
    {
        UE_LOG(LogTemp,Display,TEXT("FormulaHumanDiagnostic slot=%d tick=%lld steering_input=%.8f wheel_deg=%.6f brake=%.4f throttle=%.4f skin_tri=%d hard_tri=%d hard_pairs=%d wheel_tri=%d wheel_pairs=%d bone_error_cm=%.6f static_only=1"),Slot,Frame,Input,Degrees,Brake,Throttle,Body.Num(),Hard.OtherTriangles,Hard.Crossings,Rim.OtherTriangles,Rim.Crossings,Error);
        bReported=Body.Num()>0&&Hard.OtherTriangles>0&&Rim.OtherTriangles>0;
    }
}
void FFormulaHumanV2::ReportPaddleOnce(int32 Slot,int64 Frame,double Degrees,int32 Side,double Age,double Pull,int32 Sample,UProceduralMeshComponent* Cabin,UProceduralMeshComponent* Wheel,UProceduralMeshComponent* Shoulder,UProceduralMeshComponent* const* Plate,UProceduralMeshComponent* const* Link,UProceduralMeshComponent* const* Bracket)
{
    if(Side<0||Side>1||!Cabin||!Wheel||!Shoulder||!FApp::CanEverRender())return;
    const uint8 Phase=Age>2.65?8:Pull>.9?4:Pull>0.?2:1;
    if(PaddleReported[Side]&Phase)return;
    for(int32 K=0;K<2;++K)if(!Plate[K]||!Link[K]||!Bracket[K])return;
    auto* C=Figure.Get();const auto* Asset=C?Cast<USkeletalMesh>(C->GetSkinnedAsset()):nullptr;const auto* D=Asset?Asset->GetResourceForRendering():nullptr;
    if(!D||D->LODRenderData.IsEmpty())return;
    TArray<FFinalSkinVertex> V;C->GetCPUSkinnedVertices(V,0);TArray<uint32> I;const auto& LOD=D->LODRenderData[0];LOD.MultiSizeIndexContainer.GetIndexBuffer(I);
    const auto* Skin=LOD.GetSkinWeightVertexBuffer();if(!Skin||V.IsEmpty())return;
    TArray<uint8> IsIndex;IsIndex.Init(0,V.Num());TSet<int32> ActiveBones;
    for(int32 B0=1;B0<=3;++B0)ActiveBones.Add(Asset->GetRefSkeleton().FindBoneIndex(FName(*FString::Printf(TEXT("finger_3_%d_%s"),B0,Side?TEXT("L"):TEXT("R")))));
    if(ActiveBones.Contains(INDEX_NONE))return;
    for(const auto& Section:LOD.RenderSections)for(uint32 VI=Section.BaseVertexIndex;VI<Section.BaseVertexIndex+Section.NumVertices&&VI<uint32(V.Num());++VI)
    {
        uint32 Mass=0,Total=0;
        for(uint32 W=0;W<Skin->GetMaxBoneInfluences();++W)
        {
            const uint32 Value=Skin->GetBoneWeight(VI,W),Bone=Skin->GetBoneIndex(VI,W);Total+=Value;
            if(Section.BoneMap.IsValidIndex(int32(Bone))&&ActiveBones.Contains(Section.BoneMap[Bone]))Mass+=Value;
        }
        IsIndex[VI]=Total&&Mass*2>=Total?1:0;
    }
    TArray<HumanRuntimeQA::FTri> Body,IndexSkin;const FTransform FrameRef=Cabin->GetComponentTransform(),T=C->GetComponentTransform();
    const auto Pos=[&](uint32 J){return FrameRef.InverseTransformPosition(T.TransformPosition(FVector(V[J].Position)));};
    for(int32 K=0;K+2<I.Num();K+=3)if(I[K]<uint32(V.Num())&&I[K+1]<uint32(V.Num())&&I[K+2]<uint32(V.Num()))
    {
        Body.Emplace(Pos(I[K]),Pos(I[K+1]),Pos(I[K+2]));
        if(IsIndex[I[K]]+IsIndex[I[K+1]]+IsIndex[I[K+2]]>=2)IndexSkin.Add(Body.Last());
    }
    const auto Hard=HumanRuntimeQA::ReadProc(Cabin,FrameRef),WheelTris=HumanRuntimeQA::ReadProc(Wheel,FrameRef),ShoulderTris=HumanRuntimeQA::ReadProc(Shoulder,FrameRef);
    int32 ControlSkin=0,ControlHard=0,MovingWheel=0;TArray<HumanRuntimeQA::FTri> ActuatedPlate;
    for(int32 K=0;K<2;++K)
    {
        const auto PlateTris=HumanRuntimeQA::ReadProc(Plate[K],FrameRef),LinkTris=HumanRuntimeQA::ReadProc(Link[K],FrameRef),BracketTris=HumanRuntimeQA::ReadProc(Bracket[K],FrameRef);
        for(const auto* Q:{&PlateTris,&LinkTris,&BracketTris}){ControlSkin+=HumanRuntimeQA::Compare(Body,*Q).Crossings;ControlHard+=HumanRuntimeQA::Compare(Hard,*Q).Crossings;}
        MovingWheel+=HumanRuntimeQA::Compare(WheelTris,PlateTris).Crossings+HumanRuntimeQA::Compare(WheelTris,LinkTris).Crossings;
        if(K==Side)ActuatedPlate=PlateTris;
    }
    const double Gap=HumanRuntimeQA::NearestGap(IndexSkin,ActuatedPlate,0,ActuatedPlate.Num());
    double BoneError=0.;for(int32 Id:SampleBones)BoneError=FMath::Max(BoneError,FVector::Dist(C->GetBoneTransform(Id,FTransform::Identity).GetLocation(),Pose[Id].GetLocation()));
    UE_LOG(LogTemp,Display,TEXT("FormulaHumanPaddleDiagnostic slot=%d tick=%lld wheel_deg=%.6f side=%d age=%.4f pull=%.4f sample=%d body_tri=%d index_tri=%d plate_tri=%d hard_pairs=%d wheel_pairs=%d shoulder_pairs=%d blade_skin_pairs=%d blade_hard_pairs=%d moving_wheel_pairs=%d index_gap_cm=%.6f bone_error_cm=%.6f visual_restraint_points=%d"),Slot,Frame,Degrees,Side,Age,Pull,Sample,Body.Num(),IndexSkin.Num(),ActuatedPlate.Num(),HumanRuntimeQA::Compare(Body,Hard).Crossings,HumanRuntimeQA::Compare(Body,WheelTris).Crossings,HumanRuntimeQA::Compare(Body,ShoulderTris).Crossings,ControlSkin,ControlHard,MovingWheel,Gap,BoneError,bSix?6:4);
    if(Body.Num()>0&&IndexSkin.Num()>0&&ActuatedPlate.Num()>0&&Hard.Num()>0&&WheelTris.Num()>0)PaddleReported[Side]|=Phase;
}
#endif
