#include "RoadHumanV2.h"
#include "DriverQaOptions.h"
#include "RoadDriverFitV2.h"
#include "RoadZApproxArt.h"
#include "RoadCamaroApproxArt.h"
#include "RoadCivicApproxArt.h"
#include "RoadMidEngineApproxArt.h"
#include "RoadCaymanApproxArt.h"
#include "AthleteKinematics.h"
#include "Engine/SkeletalMesh.h"
#include "Components/PoseableMeshComponent.h"
#include "GameFramework/Actor.h"
#if !UE_BUILD_SHIPPING
#include "HumanDriverV2QA.h"
#include "Rendering/SkeletalMeshRenderData.h"
#include "SkeletalRenderPublic.h"
#include "Misc/FileHelper.h"
#include "Misc/App.h"
#include "Misc/Paths.h"
#include "Serialization/BufferArchive.h"
#include "SimAppOptions.h"
#endif

namespace
{
    const FVector RefWheel(37.,0.,54.2281923);
    const FQuat RefWheelQ(FVector::RightVector,FMath::Atan(.32));
    struct FGripJoint { FVector Position;FQuat Delta; };
    struct FGripPose { int32 Family,Side; FGripJoint Joint[16]; };
#include "RoadCalibratedGrip.inl"
#include "RoadOfficialAdultGripReference.inl"
#include "RoadRevueltoRegrasp.inl"
#include "RoadCalibratedKnob.inl"
#include "RoadOfficialCivicKnob.inl"
#include "RoadOfficialCivicWheel.inl"
#include "RoadOfficialRoundWheel.inl"
#include "RoadSupraPedalCalibration.inl"
#include "RoadM2PedalCalibration.inl"
#include "RoadMustangPedalCalibration.inl"
#include "RoadMustangClutchReady.inl"
#include "RoadZR1CompactMountedControls.inl"
#include "RoadGR86UprightTravel.inl"
#include "RoadGR86UprightTransfer.inl"
    const FGripPose* FindCalibratedGrip(int32 Family,int32 Side)
    {
        for(const auto& G:CalibratedGripPoses)if(G.Family==Family&&G.Side==Side)return &G;
        return nullptr;
    }

    const FGripPose* FindCalibratedKnob(int32 Family,int32 Side,bool RearColumnGrip)
    {if(Family==RoadSportRoster::M2&&Side==1&&RearColumnGrip)return &M2RearColumnKnobPose;for(const auto& G:CalibratedKnobPoses)if(G.Family==Family&&G.Side==Side)return &G;return nullptr;}

    double Angle(const FVector& A,const FVector& B)
    {return FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(A.GetSafeNormal().Dot(B.GetSafeNormal()),-1.,1.)));}
    FTransform Aim(const FTransform& T,const FVector& RefEnd,const FVector& A,const FVector& B)
    {return FTransform(FQuat::FindBetweenVectors(RefEnd-T.GetLocation(),B-A)*T.GetRotation(),A,FVector::OneVector);}
#if !UE_BUILD_SHIPPING
    struct FDebugPose {FString Failure;int32 ValidArmCandidates[2]{};double SelectedPro[2]{},SelectedPole[2]{},ReachError[2]{},Flex[2]{},Deviation[2]{},Twist[2]{};FVector Load{};double LoadPitch=0.,Brake=0.,Gas=0.,FootBlend=0.;};
    TMap<const FRoadHumanV2*,FDebugPose> DebugPose;
    struct FRoadPoseAudit
    {
        int64 Active=0,Unbound=0,Bound=0,Visible=0,Fallback=0,Transitions=0,NoSample=0,NonFinite=0,ROM=0,GripOver=0,FirstBad=-1;
        double MaxGrip=0.,MinElbow=180.,MaxElbow=0.,MaxWrist=0.,MinKnee=180.,MaxKnee=0.,FirstRoll=0.,FirstReach=0.,MaxRejectedElbow=0.;
        int64 WorstRejectedElbowFrame=-1;int32 Prior=-1;FString Reason;
        int64 SettledBrakeFrame=-1,SettledBrakeSamples=0;double SettledBrakeMax=0.;
    };
    TMap<const FRoadHumanV2*,FRoadPoseAudit> RoadPoseAudit;
#endif
    double GripStation(const RoadFitV2::FCarFit& F)
    {return &F==RoadFitV2::Find(RoadSportRoster::Civic)?28.:&F==RoadFitV2::Find(RoadSportRoster::Supra)?25.:0.;}
    // Actual V15 source GLB boot cross-section convex hull relative to ankle
    // (cm), identical both sides. Rotation support extrema preserve the mesh.
    static constexpr double BootHull[][2]={{-5.37842,3.19133},{-5.24605,-2.27960},{-5.16581,-3.77746},{-5.15473,-3.98427},{-5.13906,-4.27674},{-2.23090,-5.09017},{4.83874,-6.20264},{21.82228,-2.83238},{21.85906,-.51900},{21.85382,-.42107},{21.72653,1.95508},{21.67851,2.85137},{18.82410,3.79200},{4.14838,6.68410},{-2.76194,4.82270}};
    bool FootPose(const FVector& Target,double Floor,double HalfHeight,FVector& Ankle,FQuat& Rotation)
    {
        double Best=1.e9;bool Found=false;
        for(double Pitch=-22.5;Pitch<=22.5;Pitch+=2.5)
        {
            const FQuat Q(FVector::RightVector,-FMath::DegreesToRadians(Pitch));
            double MinZ=1.e9,Heel=1.e9,Front=-1.e9;
            for(const auto& Point:BootHull){const FVector V=Q.RotateVector(FVector(Point[0],0.,Point[1]));MinZ=FMath::Min(MinZ,V.Z);if(Point[0]<=10.)Heel=FMath::Min(Heel,V.Z);Front=FMath::Max(Front,V.X);}
            const double Z=Floor+.15-MinZ;const double HeelGap=Z+Heel-Floor;
            if(HeelGap>.8)continue;
            double ToeLo=1.e9,ToeHi=-1.e9;
            for(const auto& Point:BootHull){const FVector V=Q.RotateVector(FVector(Point[0],0.,Point[1]));if(V.X>=Front-.25){ToeLo=FMath::Min(ToeLo,V.Z+Z);ToeHi=FMath::Max(ToeHi,V.Z+Z);}}
            const double TargetGap=FMath::Max(0.,FMath::Max(ToeLo-Target.Z,Target.Z-ToeHi));
            const double Score=TargetGap+FMath::Abs(Pitch)*.025+HeelGap*.25;
            if(TargetGap>FMath::Max(HalfHeight,.5)+.3 || Score>=Best)continue;
            Best=Score;Found=true;Rotation=Q;Ankle=FVector(Target.X-Front,Target.Y,Z);
        }
        return Found;
    }
    bool NearLength(const TArray<FTransform>& R,int32 A,int32 B,double Size)
    {return R.IsValidIndex(A)&&R.IsValidIndex(B)&&FMath::Abs(FVector::Dist(R[A].GetLocation(),R[B].GetLocation())-Size)<.30;}
}

bool FRoadHumanV2::ReadRig(USkeletalMesh* Asset)
{
    if(!Asset)return false;
    const bool bConnected=Asset->GetPathName()==TEXT("/Game/DriverRedesign20261229/OfficialCC0FormulaGripV2LODProof/DriverAdultOfficialLODProof.DriverAdultOfficialLODProof");
    bOfficialAdult=bConnected||Asset->GetPathName()==TEXT("/Game/DriverRedesign20261229/OfficialCC0FinalLODProof/DriverAdultOfficialLODProof.DriverAdultOfficialLODProof");
    const auto& S=Asset->GetRefSkeleton();const int32 N=S.GetNum();
    if(N!=50 && N!=51)return false;
    Local=S.GetRefBonePose();Reference.SetNum(N);Parent.SetNum(N);Pose.SetNum(N);Result.SetNum(N);Override.SetNum(N);
    for(int32 I=0;I<N;++I)
    {
        Parent[I]=S.GetParentIndex(I);
        if(Parent[I]>=I || (I>0 && Parent[I]<0) || !Local[I].GetScale3D().Equals(FVector::OneVector,.01) || Local[I].ContainsNaN())return false;
        Reference[I]=Parent[I]<0?Local[I]:Local[I]*Reference[Parent[I]];
    }
    const auto Id=[&](const TCHAR* Name){return S.FindBoneIndex(FName(Name));};
    Pelvis=Id(TEXT("pelvis"));Spine=Id(TEXT("spine_lower"));Neck=Id(TEXT("neck"));Head=Id(TEXT("head"));
    if(Pelvis<0||Spine<0||Neck<0||Head<0||!Reference[Pelvis].GetLocation().IsNearlyZero(.30))return false;
    for(int32 Side=0;Side<2;++Side)
    {
        const int32 Right=Id(TEXT("thigh_R"));const bool bSwap=bOfficialAdult&&Right>=0&&Reference[Right].GetLocation().Y>0.;
        const TCHAR* Suffix=(bool(Side)^bSwap)?TEXT("L"):TEXT("R");
        const auto Bone=[&](const TCHAR* Name){return Id(*FString::Printf(TEXT("%s_%s"),Name,Suffix));};
        Arm[Side][0]=Bone(TEXT("upperarm"));Arm[Side][1]=Bone(TEXT("forearm"));Arm[Side][2]=Bone(TEXT("hand"));
        Leg[Side][0]=Bone(TEXT("thigh"));Leg[Side][1]=Bone(TEXT("shin"));Leg[Side][2]=Bone(TEXT("foot"));Clavicle[Side]=Bone(TEXT("clavicle"));
        if(Clavicle[Side]<0||!NearLength(Reference,Arm[Side][0],Arm[Side][1],bOfficialAdult?28.895:33.9)||!NearLength(Reference,Arm[Side][1],Arm[Side][2],bOfficialAdult?28.95:27.2)||
           !NearLength(Reference,Leg[Side][0],Leg[Side][1],bOfficialAdult?40.754638768:43.5)||!NearLength(Reference,Leg[Side][1],Leg[Side][2],bOfficialAdult?43.639459025:43.0))return false;
        if(Parent[Arm[Side][0]]!=Clavicle[Side]||Parent[Arm[Side][1]]!=Arm[Side][0]||Parent[Arm[Side][2]]!=Arm[Side][1]||
           Parent[Leg[Side][1]]!=Leg[Side][0]||Parent[Leg[Side][2]]!=Leg[Side][1])return false;
        for(int32 F=0;F<4;++F)for(int32 J=0;J<3;++J)
        {
            Fingers[Side][F][J]=Id(*FString::Printf(TEXT("finger_%d_%d_%s"),F,J+1,Suffix));
            if(Fingers[Side][F][J]<0||Parent[Fingers[Side][F][J]]!=(J?Fingers[Side][F][J-1]:Arm[Side][2]))return false;
        }
        for(int32 J=0;J<3;++J)
        {
            Thumb[Side][J]=Id(*FString::Printf(TEXT("thumb_%d_%s"),J+1,Suffix));
            if(Thumb[Side][J]<0||Parent[Thumb[Side][J]]!=(J?Thumb[Side][J-1]:Arm[Side][2]))return false;
        }
        if(!NearLength(Reference,Arm[Side][2],Fingers[Side][2][0],bConnected?9.828565346:bOfficialAdult?11.505:11.7))return false;
    }
    return true;
}

bool FRoadHumanV2::ValidAsset(USkeletalMesh* Asset){FRoadHumanV2 Test;return Test.ReadRig(Asset);}
bool FRoadHumanV2::HasCalibratedGrip(int32 Family)
{return FindCalibratedGrip(Family,0)&&FindCalibratedGrip(Family,1);}


// Read the actual authored rim vertex rows, not a replacement ring. The
// first source mesh component is always the ring; known row topology is from
// FamilySteering dispatch and FMesh::Skin/Rod. Other trim/spokes are unchanged
// and remain in the exact CPU-triangle QA. Partial/invalid data fails closed.
bool FRoadHumanV2::ReadRim(int32 Family,const TArray<FVector>& Points)
{
    int32 Rows=0,Sides=0;bool bRod=false,bDuplicate=false;
    if(Family<5){Rows=65;Sides=12;bDuplicate=true;}
    else if(Family==RoadSportRoster::R8||Family==RoadSportRoster::Gtr){Rows=76;Sides=17;bDuplicate=true;}
    else if(Family==RoadSportRoster::Civic||Family==RoadSportRoster::Gr86){Rows=57;Sides=13;bDuplicate=true;}
    else if(Family==RoadSportRoster::Zr1||Family==RoadSportRoster::Camaro){Rows=67;Sides=16;bDuplicate=true;}
    else if(Family==RoadSportRoster::Db11){Rows=96;Sides=18;}
    else
    {
        bRod=true;Sides=10;Rows=Family==RoadSportRoster::Mc20?52:Family==RoadSportRoster::Charger?72:60;
    }
    const int32 Stride=bRod?4*Sides+2:Sides,Count=Rows-(bDuplicate?1:0);
    if(Points.Num()<Rows*Stride||Count<3)return false;
    const auto CentreAt=[&](int32 Row,int32 Offset=0)
    {
        FVector P=FVector::ZeroVector;
        for(int32 K=0;K<Sides;++K)P+=Points[Row*Stride+Offset+K];
        return P/double(Sides);
    };
    RimSamples.Reset(Count);
    for(int32 Row=0;Row<Count;++Row)
    {
        FRimSample S;S.Centre=CentreAt(Row);
        S.Tangent=(bRod?CentreAt(Row,Sides)-S.Centre:CentreAt((Row+1)%Count)-CentreAt((Row+Count-1)%Count)).GetSafeNormal();
        S.Ax=(FVector::ForwardVector-S.Tangent*S.Tangent.X).GetSafeNormal();
        S.Rad=S.Tangent.Cross(S.Ax).GetSafeNormal();
        if(S.Rad.Dot(FVector(0.,S.Centre.Y,S.Centre.Z))<0.)S.Rad=-S.Rad;
        if(S.Tangent.IsNearlyZero()||S.Ax.IsNearlyZero()||S.Rad.IsNearlyZero())return false;
        for(int32 K=0;K<Sides;++K)
        {
            const FVector D=Points[Row*Stride+K]-S.Centre;
            S.Axial=FMath::Max(S.Axial,FMath::Abs(D.Dot(S.Ax)));
            S.Radial=FMath::Max(S.Radial,FMath::Abs(D.Dot(S.Rad)));
        }
        S.Angle=FMath::Atan2(S.Centre.Z,S.Centre.Y);
        if(!FMath::IsFinite(S.Angle)||S.Axial<.1||S.Radial<.1||S.Axial>4.||S.Radial>4.)return false;
        RimSamples.Add(S);
    }
    RimSamples.Sort([](const FRimSample& A,const FRimSample& B){return A.Angle<B.Angle;});
    return true;
}

FRoadHumanV2::FRimSample FRoadHumanV2::RimAt(const FVector& LocalPoint) const
{
    double Angle0=FMath::Atan2(LocalPoint.Z,LocalPoint.Y);
    const int32 N=RimSamples.Num();int32 Lo=0,Hi=N;
    while(Lo<Hi){const int32 M=(Lo+Hi)/2;if(RimSamples[M].Angle<=Angle0)Lo=M+1;else Hi=M;}
    const int32 J=Lo%N,I=(J+N-1)%N;const auto& A=RimSamples[I];const auto& B=RimSamples[J];
    const double End=B.Angle+(J?0.:2.*UE_DOUBLE_PI);if(Angle0<A.Angle)Angle0+=2.*UE_DOUBLE_PI;
    const double T=FMath::Clamp((Angle0-A.Angle)/FMath::Max(.000001,End-A.Angle),0.,1.);
    FRimSample S;S.Centre=FMath::Lerp(A.Centre,B.Centre,T);S.Tangent=FMath::Lerp(A.Tangent,B.Tangent,T).GetSafeNormal();
    S.Ax=FMath::Lerp(A.Ax,B.Ax,T).GetSafeNormal();S.Rad=FMath::Lerp(A.Rad,B.Rad,T).GetSafeNormal();
    S.Axial=FMath::Lerp(A.Axial,B.Axial,T);S.Radial=FMath::Lerp(A.Radial,B.Radial,T);return S;
}

bool FRoadHumanV2::Bind(USceneComponent* Root,USkeletalMesh* Asset,const RoadFitV2::FCarFit& Fit,int32 Family,const TArray<FVector>& WheelVertices)
{
    const auto* Seat=RoadFitV2::FindSeat(Family);
    if(!Root||!Seat||!ReadRig(Asset)||!ReadRim(Family,WheelVertices))return false;
    H=Seat->H;ReclineDeg=Seat->Recline;
    // Official FL5 adult: match the existing backrest centreline (~18 deg),
    // rather than the legacy upright body. Keep pelvis and pedal package fixed.
    if(bOfficialAdult&&Family==RoadSportRoster::Civic)ReclineDeg=18.;
    // Mild rearward rake for the upright road candidates; bound by the
    // individual actual shoulder-to-wheel reach, not a universal FL5 angle.
    if(bOfficialAdult&&Seat->Recline==0.)
    {
        if(Family==RoadSportRoster::Mustang)ReclineDeg=12.;
        else if(Family==RoadSportRoster::M2)ReclineDeg=6.; // full shift reach audit: 12 deg exceeded 150 deg elbow
        else if(Family==RoadSportRoster::Gtr||Family==RoadSportRoster::Camaro)ReclineDeg=8.;
        else if(Family==RoadSportRoster::Db11)ReclineDeg=10.;
    }
    // Move the adjustable seat, not the adult's legs or the actual pedal contact.
    // Derive the smallest forward adjustment from the mounted travel endpoints.
    if(bOfficialAdult&&(Family==RoadSportRoster::M2||Family==RoadSportRoster::Gr86||Family==RoadSportRoster::Cayman))
    {
        double Advance=0.;
        const auto Admit=[&](int32 Side,const FVector& Ankle)
        {
            const auto& L=Leg[Side];const FVector Hip=H+Reference[L[0]].GetLocation();
            const double A=FVector::Dist(Reference[L[0]].GetLocation(),Reference[L[1]].GetLocation()),B=FVector::Dist(Reference[L[1]].GetLocation(),Reference[L[2]].GetLocation());
            const double Reach2=A*A+B*B-2.*A*B*FMath::Cos(FMath::DegreesToRadians(157.));
            const FVector D=Ankle-Hip;const double X2=Reach2-D.Y*D.Y-D.Z*D.Z;
            if(X2>0.)Advance=FMath::Max(Advance,D.X-FMath::Sqrt(X2));
        };
        if(Family==RoadSportRoster::M2)
        {
            Admit(0,M2ParkAnkle);for(const auto& P:M2ClutchAnkle)Admit(0,P);
            for(const auto& G:M2GasAnkle)for(const auto& B:M2BrakeAnkle){Admit(1,G);Admit(1,B);Admit(1,FVector(M2TransferSafeX,G.Y,G.Z));Admit(1,FVector(M2TransferSafeX,B.Y,B.Z));}
        }
        else if(Family==RoadSportRoster::Gr86)
        {
            for(const auto& P:GR86UprightAnkle0)Admit(0,P);
            for(int32 I=0;I<=100;++I){const double T=I/100.;Admit(0,GR86ClutchReadyToReleased(T));const FVector P=GR86ReleasedGasToBrake(T);Admit(1,P+(GR86UprightAnkle2[20]-GR86UprightAnkle2[0])*(1.-GR86TransferEase(T*4.))+(GR86UprightAnkle1[20]-GR86UprightAnkle1[0])*GR86TransferEase((T-.75)*4.));}
        }
        else
        {
            for(int32 I=0;I<=100;++I){const double T=I/100.;double Pitch=0.,Knee=0.;Admit(0,RoadArt::ApproxCaymanTransferAnkle(true,T,Pitch,Knee));Admit(0,RoadArt::ApproxCaymanFootPose(0,T));const FVector P=RoadArt::ApproxCaymanTransferAnkle(false,T,Pitch,Knee);for(double Pressure:{0.,1.})Admit(1,P+(RoadArt::ApproxCaymanFootPose(2,Pressure)-RoadArt::ApproxCaymanFootPose(2,0.))*(1.-GR86TransferEase(T*4.))+(RoadArt::ApproxCaymanFootPose(1,Pressure)-RoadArt::ApproxCaymanFootPose(1,0.))*GR86TransferEase((T-.75)*4.));}
        }
        if(Advance>0.&&Advance<=5.){Advance=FMath::CeilToDouble((Advance+.15)*10.)/10.;H.X+=Advance;}
        else Advance=0.;
        UE_LOG(LogTemp,Display,TEXT("RoadOfficialSeat family=%d adjustable_forward_cm=%.3f"),Family,Advance);
    }
    if(H.ContainsNaN()||FMath::Abs(H.Y-Fit.Wheel.Y-(Family==RoadSportRoster::Gr86?-.85:0.))>.1||ReclineDeg<0.||ReclineDeg>35.)return false;
    auto* Owner=Root->GetOwner();auto* C=NewObject<UPoseableMeshComponent>(Owner);Owner->AddInstanceComponent(C);
    C->SetupAttachment(Root);C->SetRelativeLocation(H);C->SetSkinnedAssetAndUpdate(Asset);C->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    C->SetGenerateOverlapEvents(false);C->SetCastShadow(false);C->RegisterComponent();
    if(C->BoneSpaceTransforms.Num()!=Reference.Num()){C->DestroyComponent();return false;}
    Figure=C;return true;
}

void FRoadHumanV2::SetVisible(bool Visible){if(auto* C=Figure.Get())C->SetVisibility(Visible,true);}
void FRoadHumanV2::UpdateLODCamera(const FVector& Eye,bool bCabin,bool bCloseUp)
{
    auto* C=Figure.Get();if(!C)return;
    const double Distance=FVector::DistSquared(Eye,C->Bounds.Origin);
#if !UE_BUILD_SHIPPING
    LODCameraDistance=FMath::Sqrt(Distance);bLODCameraCabin=bCabin;
#endif
    // Actual camera choice, not a synthetic pose; also cover nearby exterior shots.
    const int32 Forced=(bCabin||Distance<=300.*300.||(bCloseUp&&Distance<=800.*800.))?1:0;
    if(C->GetForcedLOD()!=Forced)C->SetForcedLOD(Forced);
}
#if !UE_BUILD_SHIPPING
void FRoadHumanV2::ReportLOD(int32 Slot,int64 Frame) const
{
    auto* C=Figure.Get();if(!C){UE_LOG(LogTemp,Error,TEXT("DriverLODCameraQA slot=%d frame=%lld unbound"),Slot+1,(long long)Frame);return;}
    // Public last-frame renderer cache: SkeletalRenderPublic.h explicitly
    // documents MinDesiredLODLevel and MaxDistanceFactor as game-thread reads.
    // Do not inspect render-thread Working* state or call render GetLOD().
    const auto* Object=C->GetMeshObject();
    const auto* Asset=C->GetSkinnedAsset();
    const int32 Count=C->GetNumLODs();
    const auto* Info=Asset&&Count>1?Asset->GetLODInfo(1):nullptr;
    // GetScreenSize is not exported from UE Engine; retain unknown marker.
    const float ObjectScreen=-1.f;
    const float DistanceFactor=Object?Object->MaxDistanceFactor:-1.f;
    const double LastScreen=FMath::IsFinite(DistanceFactor)&&DistanceFactor>=0.f?2.*FMath::Sqrt(DistanceFactor):-1.;
    const FVector Extent=C->Bounds.BoxExtent;
    UE_LOG(LogTemp,Display,TEXT("DriverLODCameraQA slot=%d frame=%lld camera_cm=%.3f cabin=%d forced=%d predicted=%d recently_rendered=%d visible=%d lod_count=%d tick=%d radius_cm=%.3f box_cm=%.3f/%.3f/%.3f asset_screen=%.6f object_screen=%.6f last_desired=%d last_dist_factor=%.8f last_screen=%.6f"),
        Slot+1,(long long)Frame,LODCameraDistance,bLODCameraCabin?1:0,C->GetForcedLOD(),C->GetPredictedLODLevel(),C->WasRecentlyRendered(.1f)?1:0,C->IsVisible()?1:0,
        Count,C->IsComponentTickEnabled()?1:0,C->Bounds.SphereRadius,Extent.X,Extent.Y,Extent.Z,Info?Info->ScreenSize.Default:-1.f,ObjectScreen,
        Object?Object->MinDesiredLODLevel:-1,DistanceFactor,LastScreen);
}
#endif

bool FRoadHumanV2::Apply(const RoadFitV2::FCarFit& Fit,const FTransform& Wheel,const FVector& Knob,const FQuat& KnobQ,
    const RoadShiftV2::FPose& Shift,const FRotator& Gaze,const FVector& Load,
    const FVector& BrakePad,const FVector& ThrottlePad,const FVector& ClutchPad,double Brake,double Gas,double FootBlend)
{
    auto* C=Figure.Get();if(!C)return false;
    Pose=Reference;FMemory::Memzero(Override.GetData(),Override.Num());
    const auto At=[&](int32 Id){return Reference[Id].GetLocation();};
    const auto Set=[&](int32 Id,const FTransform& T){Pose[Id]=T;Override[Id]=true;};
#if !UE_BUILD_SHIPPING
    auto& Debug=DebugPose.FindOrAdd(this);Debug=FDebugPose{};
#endif
    const auto Reject=[&](const TCHAR* Reason){++Failures;
#if !UE_BUILD_SHIPPING
        Debug.Failure=Reason;
#endif
        return false;};
    // A supported pelvis and fixed-length torso: rotate above the lumbar
    // joint. Keep the head upright relative to the car, independently of seat.
    const FQuat Seat(FVector::RightVector,-FMath::DegreesToRadians(ReclineDeg));
    // The FL5 test geometry admits a forward lumbar lean during the long
    // manual reach without extra hard-cabin crossings or moving the chair.
    // Neutral posture is unchanged. Other manual car reach remains unvalidated.
    // Actual failed held-shift endpoints reproduced with the real knob and
    // body load: modest extra lumbar flex restores legal arm reach (same
    // fixed adult lengths and elbow limits). Road-only visual cue; full
    // coupled cabin/held-wheel geometry is independently verified.
    const int32 LeanFamily=int32(&Fit-RoadFitV2::Fits);
    double CaymanLean=0.,UnusedPro=0.,UnusedPole=0.;
    if(LeanFamily==RoadSportRoster::Cayman)RoadArt::ApproxCaymanShiftArmPreference(1,Shift.Gate.X,Shift.Gate.Y,CaymanLean,UnusedPro,UnusedPole);
    const double ManualLean=LeanFamily==RoadSportRoster::Cayman?CaymanLean:LeanFamily==RoadSportRoster::Camaro?9.:LeanFamily==RoadSportRoster::Mustang?0.:
        (LeanFamily==RoadSportRoster::Civic&&bOfficialAdult)?0.:
        (LeanFamily==RoadSportRoster::Civic||LeanFamily==RoadSportRoster::Z)?7.:
        (LeanFamily==RoadSportRoster::M2||LeanFamily==RoadSportRoster::Charger||LeanFamily==RoadSportRoster::Cayman)?5.:3.;
    // Acceleration is measured in car-local forward +X. UE positive pitch
    // moves the torso rearward; braking must flex forward, acceleration is
    // restrained by the backrest (one fifth of free response).
    const double LoadPitch=FMath::Clamp(Load.X*(Load.X>=0.?.024:.12),-1.8,.36);
    // Exact actual rejected 765LT/Revuelto positive steer poses: a modest
    // forward lumbar response around their supported pelvis clears physical
    // arm extension without moving wheel/controls or widening joint limits.
    const double PhysicalRoll=-Wheel.GetRotation().Rotator().Roll;
    const double PositiveSteerFlex=LeanFamily==RoadSportRoster::McLaren?GR86TransferEase((PhysicalRoll-25.)/7.727955):
        LeanFamily==RoadSportRoster::Lamborghini?GR86TransferEase((PhysicalRoll-30.)/6.083312):0.;
    // Revuelto actual high opposite steer: early one-hand release/regrasp
    // follows the observed signed steering, with the other hand retained.
    // The nine exact FK nodes and their eight half-node checks preserve the
    // hand lengths, contact endpoints, and clearance. Reversing the wheel
    // traverses the same pose path; no future steering or hidden actuator.
    const double RevPhase=LeanFamily==RoadSportRoster::Lamborghini?FMath::Clamp((-PhysicalRoll-25.)/13.,0.,1.):0.;
    const double SteerFlex=PositiveSteerFlex+3.*RevPhase;
#if !UE_BUILD_SHIPPING
    Debug.Load=Load;Debug.LoadPitch=LoadPitch;Debug.Brake=Brake;Debug.Gas=Gas;Debug.FootBlend=FootBlend;
#endif
    const double CamaroYaw=LeanFamily==RoadSportRoster::Camaro?5.*FMath::Clamp(Wheel.GetRotation().Rotator().Roll/26.956512,-1.,1.)*(1.-Shift.Reach):LeanFamily==RoadSportRoster::Cayman?5.*FMath::Clamp(Wheel.GetRotation().Rotator().Roll/30.,-1.,1.)*(1.-Shift.Reach):0.;
    const FQuat Lean=FRotator(LoadPitch-SteerFlex-(Fit.IsManual()?ManualLean*Shift.Reach:0.),CamaroYaw,FMath::Clamp(-Load.Y*.12,-1.8,1.8)).Quaternion();
    const FQuat Body=(Lean*Seat).GetNormalized();const FVector Pivot=Seat.RotateVector(At(Spine));
    const auto Upper=[&](const FVector& P){return Pivot+Body.RotateVector(P-At(Spine));};
    Set(Pelvis,Reference[Pelvis]);Set(Spine,FTransform(Body*Reference[Spine].GetRotation(),Pivot));
    // ZR1 actual helmet/headliner: native brake gaze pitch -4.79664deg
    // raised the rear crown through the liner. The measured -3deg limit
    // preserves near roof clearance with the same real neck pivot and gaze.
    const double MinGazePitch=&Fit==RoadFitV2::Find(RoadSportRoster::Zr1)?-3.:-10.;
    const FQuat BaseLook=FRotator(FMath::Clamp(Gaze.Pitch,MinGazePitch,10.),FMath::Clamp(Gaze.Yaw,-30.,30.),FMath::Clamp(Gaze.Roll,-8.,8.)).Quaternion();
    // GR86 actual hold helmets contact only rear headliner. Exact rigid motion
    // from logged hit vertices reproduces 51/47 and -3deg neck pitch removes both.
    const double Nod=RoadArt::IsApproxMidEngineFamily(LeanFamily)?(RoadArt::ApproxMidEngineHeadNodDegrees(LeanFamily)-(LeanFamily==RoadSportRoster::McLaren?1.:0.)):&Fit==RoadFitV2::Find(RoadSportRoster::Gr86)?-3.*Shift.Reach:LeanFamily==RoadSportRoster::Camaro?-10.*Shift.Reach:0.;
    const FQuat Look=(FQuat(FVector::RightVector,FMath::DegreesToRadians(Nod))*BaseLook).GetNormalized();
    const FVector NeckAt=Upper(At(Neck));Set(Neck,FTransform(Look*Reference[Neck].GetRotation(),NeckAt));
    Set(Head,FTransform(Look*Reference[Head].GetRotation(),NeckAt+Look.RotateVector(At(Head)-At(Neck))));
    const bool bManual=Fit.Gearbox!=RoadFitV2::EGearbox::PaddleCapableAutomatic;
    const int32 ReachSide=Fit.Wheel.Y>0.?0:1;
    const FQuat WheelQ=Wheel.GetRotation();
    for(int32 Side=0;Side<2;++Side)
    {
        const double Sign=Side?1.:-1.;const int32 U=Arm[Side][0],L=Arm[Side][1],Hand=Arm[Side][2];
        const double Reach=bManual&&Side==ReachSide?Shift.Reach:0.;
        // V17 anatomical CMC is physically at radial palm base, unlike
        // the earlier fitted GT3 reference. Never mix those rest bones.
        const bool bAnatomicalHand=FVector::Dist(At(Thumb[Side][0]),At(Hand))<5.;
        const int32 Family=int32(&Fit-RoadFitV2::Fits);
        const FGripPose* FixedGrip=bAnatomicalHand&&!bOfficialAdult?FindCalibratedGrip(Family,Side):nullptr;
        if(bOfficialAdult&&Family==RoadSportRoster::Civic)FixedGrip=&CivicOfficialWheelPoses[Side];
        else if(bOfficialAdult)for(const auto& G:OfficialRoadWheelPoses)if(G.Family==Family&&G.Side==Side){FixedGrip=&G;break;}
        FGripPose RegraspPose{};
        if(!bOfficialAdult&&FixedGrip&&Family==RoadSportRoster::Lamborghini&&Side&&RevPhase>0.)
        {
            FVector RefGripJoints[16];RefGripJoints[0]=At(Hand);
            for(int32 Digit=0;Digit<4;++Digit)for(int32 J=0;J<3;++J)RefGripJoints[1+Digit*3+J]=At(Fingers[Side][Digit][J]);
            for(int32 J=0;J<3;++J)RefGripJoints[13+J]=At(Thumb[Side][J]);
            RegraspPose=EvaluateRevueltoRegrasp(RevPhase,RefGripJoints);FixedGrip=&RegraspPose;
        }
        const FGripPose* FixedKnob=bAnatomicalHand&&!bOfficialAdult&&bManual&&Side==ReachSide?FindCalibratedKnob(Family,Side,Shift.RearColumnGrip):nullptr;
        if(bOfficialAdult&&bManual&&Family==RoadSportRoster::Civic&&Side==ReachSide&&Side==CivicOfficialKnobPose.Side)FixedKnob=&CivicOfficialKnobPose;
        const FVector RefGrip=RefWheel+FVector(0.,Sign*12.18,0.);
        const FVector RefV=(At(Fingers[Side][3][0])-At(Fingers[Side][0][0])).GetSafeNormal();
        const FVector RefU=(At(Fingers[Side][2][0])-At(Hand)).GetSafeNormal();
        const FVector RefN=RefU.Cross(RefV)*(Side?-1.:1.);
        const FQuat Station(FVector::ForwardVector,Sign*FMath::DegreesToRadians(GripStation(Fit)));
        const FQuat StationDelta=[&](){
            if(!bOfficialAdult)return (WheelQ*Station*RefWheelQ.Inverse()).GetNormalized();
            // Actual approved F1 grip palm basis in neutral axle coordinates;
            // transport to the round rim station, then solve each control contact.
            const FQuat SourceNeutral(FVector::RightVector,FMath::DegreesToRadians(-9.));
            const FVector ToU=SourceNeutral.Inverse().RotateVector(FVector(.864,-Sign*.149,.481));
            const FVector ToV=SourceNeutral.Inverse().RotateVector(FVector(-.486,Sign*.001,.874));
            const FQuat From=FRotationMatrix::MakeFromXY(RefU,RefV).ToQuat();
            const FQuat To=FRotationMatrix::MakeFromXY(ToU,ToV).ToQuat();
            return (WheelQ*Station*To*From.Inverse()).GetNormalized();}();
        const FVector Rim=Wheel.TransformPosition(Station.RotateVector(FVector(0.,Sign*Fit.WheelRadiusCm,0.)))-H;
        const FVector ShoulderSeed=Upper(At(U));
        // At a Road wheel the palm can roll around the rim's local tangent;
        // align the wrist-to-contact vector toward the control without moving
        // the true rim centre. This removes the GT3 grip-plane mismatch while
        // the rigid hand keeps its grasp cross section and anatomical size.
        const FVector GripAxis=WheelQ.RotateVector(Station.RotateVector(FVector::UpVector)).GetSafeNormal();
        const FVector GripDirection=bOfficialAdult?RefU:(RefGrip-At(Hand)).GetSafeNormal();
        const auto ProjectAxis=[&](const FVector& P){return (P-GripAxis*P.Dot(GripAxis)).GetSafeNormal();};
        const FVector OldDirection=ProjectAxis(StationDelta.RotateVector(GripDirection));
        const FVector DesiredDirection=ProjectAxis((Rim-ShoulderSeed).GetSafeNormal());
        const double GripRoll=FMath::Clamp(FMath::Atan2(GripAxis.Dot(OldDirection.Cross(DesiredDirection)),OldDirection.Dot(DesiredDirection)),-FMath::DegreesToRadians(35.),FMath::DegreesToRadians(35.));
        // Physically measured neutral support calibration: the named source
        // wheel/pelvis configurations are trial settings, not altered anatomy.
        // The on-rim palm pad remains constrained as the contact rotates.
        const double SupportRoll=bOfficialAdult?0.:&Fit==RoadFitV2::Find(RoadSportRoster::Supra)?30.:&Fit==RoadFitV2::Find(RoadSportRoster::Civic)?20.:0.;
        const FQuat WheelGrip=FixedGrip?(WheelQ*FixedGrip->Joint[0].Delta).GetNormalized():
            (FQuat(GripAxis,GripRoll+Sign*FMath::DegreesToRadians(SupportRoll))*StationDelta).GetNormalized();
        // A shifter is approached from the shoulder, not with the orientation
        // of a hand wrapped around a steering wheel. Align the fixed-length
        // wrist-to-grip vector to that hand approach to avoid over-reaching
        // across a right- or left-hand-drive cabin. The target remains the
        // actual selector/shaft, not a moved vehicle control.
        const FVector KnobLocal=Knob-H;
        const FVector BaseApproach=(KnobLocal-ShoulderSeed).GetSafeNormal();
        const FVector BaseDorsal=(FVector::UpVector-BaseApproach*FVector::UpVector.Dot(BaseApproach)).GetSafeNormal();
        // Palm support rotates toward the approaching shoulder rather than
        // forcing contact on the far top of the knob at full elbow extension.
        const double KnobSideAngle=FMath::DegreesToRadians(&Fit==RoadFitV2::Find(RoadSportRoster::Civic)?38.:33.);
        const FVector BaseAxis=BaseApproach*FMath::Cos(KnobSideAngle)+BaseDorsal*FMath::Sin(KnobSideAngle);
        const FVector BaseSupport=BaseDorsal*FMath::Cos(KnobSideAngle)-BaseApproach*FMath::Sin(KnobSideAngle);
        // Manual selector palm cups the upper/near side and guides opposite
        // the actual observed H-gate direction. Bounded slight support-normal
        // change preserves contact whilst returning smoothly in neutral.
        const FVector GateMotion(Shift.Guide.X,Shift.Guide.Y,0.);
        const FVector Guide=GateMotion/FMath::Max(1.,GateMotion.Size());
        const FVector Dorsal=(BaseSupport-.20*Guide).GetSafeNormal();
        const FVector Approach=(BaseAxis-Dorsal*BaseAxis.Dot(Dorsal)).GetSafeNormal();
        const FQuat Orient=FQuat::FindBetweenVectors(RefU,Approach);
        const FVector N0=Orient.RotateVector(RefN);
        const FQuat KnobDelta=FixedKnob?(KnobQ*FixedKnob->Joint[0].Delta).GetNormalized():(FQuat(Approach,FMath::Atan2(Approach.Dot(N0.Cross(Dorsal)),N0.Dot(Dorsal)))*Orient).GetNormalized();
        const auto KnobRadius=[&](const FVector& Dir)
        {
            const FVector D=KnobQ.UnrotateVector(Dir.GetSafeNormal());if(D.IsNearlyZero())return 0.;
            const double BodyRadius=1./FMath::Sqrt(FMath::Square(D.X/3.01)+FMath::Square(D.Y/3.16)+FMath::Square(D.Z/3.36));
            const FVector Q(D.X/1.85,D.Y/2.10,D.Z/.52),P(.37/1.85,0.,-2.91/.52);
            const double A=Q.SizeSquared(),B=P.Dot(Q),C0=P.SizeSquared()-1.,Disc=B*B-A*C0;
            return Disc>=0.?FMath::Max(BodyRadius,(-B+FMath::Sqrt(Disc))/A):BodyRadius;
        };
        // Measured V15 central palmar surface, from actual hand-weighted
        // GLB vertices in the UE reference frame: at 5.265cm along the
        // wrist-middle ray, palmar half-depth 2.184cm. Anchor this surface
        // rather than the GT3 ring centre or knuckle row. No hand rescale.
        const FVector RefPad=At(Hand)+RefU*5.265-RefN*(bAnatomicalHand?1.815:2.184);
        const bool bSupraGrip=&Fit==RoadFitV2::Find(RoadSportRoster::Supra),bCivicGrip=&Fit==RoadFitV2::Find(RoadSportRoster::Civic);
        const bool bCoachGrip=bSupraGrip||&Fit==RoadFitV2::Find(RoadSportRoster::Z)||&Fit==RoadFitV2::Find(RoadSportRoster::Mustang)||
            &Fit==RoadFitV2::Find(RoadSportRoster::M2)||&Fit==RoadFitV2::Find(RoadSportRoster::Cayman);
        const bool bGr86Grip=bCivicGrip||&Fit==RoadFitV2::Find(RoadSportRoster::Gr86);
        const double CoachThick=&Fit==RoadFitV2::Find(RoadSportRoster::M2)?1.94:&Fit==RoadFitV2::Find(RoadSportRoster::Cayman)?1.64:1.77;
        // Section centre and semiaxes from the authored rim (RoadCarGrid
        // Steering / CivicGr86Steering). Other families need their actual
        // distinct rim section; use legacy reference only until validated.
        const auto Section=[&](const FVector& P,FVector& Centreline,double& Axial,double& Radial)
        {
            const FVector LocalP=Wheel.InverseTransformPosition(P+H);
            if(!bCoachGrip&&!bGr86Grip)
            {
                const auto Actual=RimAt(LocalP);Centreline=Wheel.TransformPosition(Actual.Centre)-H;Axial=Actual.Axial;Radial=Actual.Radial;return;
            }
            const double R=FMath::Sqrt(FMath::Square(LocalP.Y)+FMath::Square(LocalP.Z));
            const double U=R>1.e-5?LocalP.Y/R:Sign,V=R>1.e-5?LocalP.Z/R:0.;
            const double ThumbB=bCoachGrip?FMath::Exp(-FMath::Square((FMath::Abs(V)-.264)/.167)):0.;
            const double R0=bGr86Grip?16.92+.38*U*U:Fit.WheelRadiusCm;
            Axial=bGr86Grip?1.48:bCoachGrip?CoachThick+.28*ThumbB:1.35;
            Radial=bGr86Grip?(bCivicGrip?1.47:1.56):Axial;
            Centreline=Wheel.TransformPosition(FVector(-.327*ThumbB,R0*U,R0*V))-H;
        };
        const auto WheelNearest=[&](const FVector& P){FVector Centreline;double A,B;Section(P,Centreline,A,B);return Centreline;};
        const auto WheelSurface=[&](const FVector& P,const FVector& Direction,double Extra)
        {
            FVector Centreline;double A,B;Section(P,Centreline,A,B);
            const FVector LocalC=Wheel.InverseTransformPosition(Centreline+H);
            FVector Radial=WheelQ.RotateVector(FVector(0.,LocalC.Y,LocalC.Z).GetSafeNormal()),Ax=WheelQ.RotateVector(FVector::ForwardVector);
            if(!bCoachGrip&&!bGr86Grip){const auto Actual=RimAt(LocalC);Radial=WheelQ.RotateVector(Actual.Rad);Ax=WheelQ.RotateVector(Actual.Ax);}
            const FVector Axis=Radial.Cross(Ax).GetSafeNormal();
            FVector N=(Direction-Direction.Dot(Axis)*Axis).GetSafeNormal();if(N.IsNearlyZero())N=Radial;
            const double Radius=1./FMath::Sqrt(FMath::Square(N.Dot(Ax)/A)+FMath::Square(N.Dot(Radial)/B));
            return Centreline+N*(Radius+Extra);
        };
        const auto WheelClear=[&](const FVector& P)
        {
            const FVector Centreline=WheelNearest(P),D=P-Centreline;return D.Size()-FVector::Dist(Centreline,WheelSurface(P,D,0.));
        };
        const bool bMeasuredRim=RimSamples.Num()>2;
        // Exact reference wrist on the actual wheel surface; fixed FK
        // follows actual steering angle. The palm must not roll away from
        // its independently verified mesh contact after the arm solve.
        const FVector WheelPad=FixedGrip?Wheel.TransformPosition(FixedGrip->Joint[0].Position)-H+WheelGrip.RotateVector(RefPad-At(Hand)):
            WheelSurface(Rim+(bOfficialAdult?FVector::ZeroVector:GripAxis*WheelGrip.RotateVector(RefPad-RefGrip).Dot(GripAxis)),WheelGrip.RotateVector(RefN),.08);
        const FVector KnobPad=FixedKnob?KnobLocal+KnobQ.RotateVector(FixedKnob->Joint[0].Position)+KnobDelta.RotateVector(RefPad-At(Hand)):KnobLocal+Dorsal*(KnobRadius(Dorsal)+.08);
        const FVector Arc=FVector(-6.5,Sign*4.,4.1)*(4.*Reach*(1.-Reach));
        const FQuat Delta=FQuat::Slerp(WheelGrip,KnobDelta,Reach).GetNormalized();
        const FVector Support=FMath::Lerp((FixedGrip||bMeasuredRim)?WheelPad:Rim+WheelGrip.RotateVector(RefPad-RefGrip),KnobPad,Reach)+Arc;
        const auto HandAt=[&](int32 Id){return Support+Delta.RotateVector(At(Id)-RefPad);};
        FVector Shoulder=Upper(At(U));
        const int32 Cl=Clavicle[Side];const FVector ClRoot=Upper(At(Cl));
        const FVector Across=Delta.RotateVector(RefV),U0=Delta.RotateVector(RefU);
        const auto Flex=[&](const FVector& F,const FVector& P){return FMath::RadiansToDegrees(FMath::Atan2(F.Dot(P.Cross(Across)),F.Dot(P)));};
        // Select a bounded anatomical elbow plane and shoulder protraction,
        // rather than pinning a single forearm angle across all cabin shapes.
        // The palm rolls about the measured contact pad; that surface stays supported.
        double Best=1.e9,BestPole=0.,BestPro=0.,BestPalm=0.;bool BestValid=false;FVector BestWrist=HandAt(Hand);
        // Unchanged physiological hard limits; rank legal candidates before
        // cost. Otherwise a lower wrist cost can select an illegal elbow
        // despite another already evaluated feasible shoulder/elbow plane.
        const double Hold=FixedKnob&&Family==RoadSportRoster::Gr86?FMath::Clamp((Reach-.85)/.15,0.,1.):0.;
        const double ElbowLimit=150.+5.*Hold*Hold*(3.-2.*Hold);
        const FVector NeutralShoulder=Shoulder;
        double ProChoices[]={0.,5.,8.,0.},PoleChoices[]={-.45,-.20,.12};int32 ProCount=3,PoleCount=3,RescueProIndex=INDEX_NONE;
        if(Family==RoadSportRoster::Supra)
        {
            // Exact signed measured source package endpoints. Interpolate the
            // operator's shoulder/elbow plane, never stretch or move the grip.
            const double SupraSignedTurnWeight=FMath::Clamp(-Wheel.GetRotation().Rotator().Roll/29.0295,0.,1.);
            const double SupraSignedTurnBlend=SupraSignedTurnWeight*SupraSignedTurnWeight*(3.-2.*SupraSignedTurnWeight);
            ProChoices[0]=Side?5.*SupraSignedTurnBlend:0.;
            PoleChoices[0]=Side?FMath::Lerp(-.45,.30,SupraSignedTurnBlend):FMath::Lerp(-.20,-.45,SupraSignedTurnBlend);
            ProCount=PoleCount=1;
        }
        if(Family==RoadSportRoster::Mustang)
        {
            // Measured static signed endpoints and held lever; keep the grip
            // fixed while the adult elbow and shoulders follow the source pose.
            const double Roll=Wheel.GetRotation().Rotator().Roll;
            const double MustangRollWeight=FMath::Clamp(FMath::Abs(Roll)/30.5464620688,0.,1.);
            const double Blend=MustangRollWeight*MustangRollWeight*(3.-2.*MustangRollWeight);
            const double PoleNeutral=Side?-.45:-.20;
            const double PoleEnd=Roll<0.? (Side?.12:-.45):(Side?-.45:.12);
            const double ToShift=FMath::Clamp(Shift.Reach,0.,1.);
            ProChoices[0]=(Side?5.*(1.-Blend):0.)*(1.-ToShift);
            PoleChoices[0]=FMath::Lerp(FMath::Lerp(PoleNeutral,PoleEnd,Blend),-.20,ToShift);
            ProCount=PoleCount=1;
        }
        if(Family==RoadSportRoster::Z && Reach<=.01 && Shift.Reach<=.01)
        {
            const double A=-Wheel.GetRotation().Rotator().Roll;
            const double T=FMath::Clamp(FMath::Abs(A)/50.696579,0.,1.);
            const double Blend=T*T*(3.-2.*T);
            const double Neutral=Side?-.45:-.20;
            const double End=A<0.?(Side?.12:-.45):(Side?-.45:.12);
            ProChoices[0]=0.;PoleChoices[0]=FMath::Lerp(Neutral,End,Blend);ProCount=PoleCount=1;
        }
        if(Family==RoadSportRoster::Civic)
        {
            const double HoldGate=GR86TransferEase((Shift.Reach-.85)/.15);
            const double Outer=GR86TransferEase(Shift.Gate.X/2.7)*GR86TransferEase(Shift.Gate.Y/4.1);
            // Actual opposite-hand held shift (Civic frames 432/449): tuck the elbow
            // up to 1.65 cm while retaining its fixed wheel contact and wrist limit.
            ProChoices[0]=0.;PoleChoices[0]=Side?-.45-.10*GR86TransferEase((Shift.Reach-.75)/.25):FMath::Lerp(-.45,FMath::Lerp(-.20,-.45,Outer),HoldGate);ProCount=PoleCount=1;
        }
        if(Family==RoadSportRoster::Camaro)
        {
            const double Held=GR86TransferEase((Shift.Reach-.85)/.15);
            ProChoices[0]=Side?5.:5.*(1.-Held);PoleChoices[0]=Side?FMath::Lerp(-.45,-.20,Held):-.45;ProCount=PoleCount=1;
        }
        if(RoadArt::IsApproxMidEngineFamily(Family))
        {
            RoadArt::MidEngineApproxArmPreference(Family,Side,PhysicalRoll,ProChoices[0],PoleChoices[0]);
            if(Family==RoadSportRoster::McLaren&&!Side)PoleChoices[0]=FMath::Lerp(PoleChoices[0],.04,PositiveSteerFlex);
            if(Family==RoadSportRoster::Lamborghini)
            {
                ProChoices[0]=FMath::Lerp(ProChoices[0],Side?5.:0.,PositiveSteerFlex);
                PoleChoices[0]=FMath::Lerp(PoleChoices[0],Side?-.45:0.,PositiveSteerFlex);
                const double Early=GR86TransferEase((-PhysicalRoll-20.)/5.);
                ProChoices[0]=FMath::Lerp(ProChoices[0],Side?0.:5.,Early);
                PoleChoices[0]=FMath::Lerp(PoleChoices[0],Side?.12:-.45,Early);
            }
            ProCount=PoleCount=1;
        }
        if(Family==RoadSportRoster::Cayman&&Shift.Reach<=.01)
        {
            const double Roll=Wheel.GetRotation().Rotator().Roll;
            const bool Outer=Side?Roll<0.:Roll>0.;
            ProChoices[0]=Outer?5.*GR86TransferEase(FMath::Abs(Roll)/30.):0.;PoleChoices[0]=-.45;ProCount=PoleCount=1;
            // Actual outer-arm endpoint frame600 needs .2 degrees more protraction.
            // Retain every legal ordinary winner; rescue is independently bounded at 2 cm.
            if(Outer&&Reach<=.01){ProChoices[1]=5.2;ProCount=2;RescueProIndex=1;}
        }
        if(Family==RoadSportRoster::Cayman&&Shift.Reach>=.999)
        {
            double Lean0=0.;RoadArt::ApproxCaymanShiftArmPreference(Side,Shift.Gate.X,Shift.Gate.Y,Lean0,ProChoices[0],PoleChoices[0]);ProCount=PoleCount=1;
        }
        // If conventional steering poses cannot reach, try the exact
        // physically bounded 2 cm scapular excursion (never change a legal
        // current winner). Original wheel/hand and joint limits are unchanged.
        if(Reach<=.01&&ProCount==3)
        {
            const FVector ShoulderAxis=Body.RotateVector(FVector::UpVector).GetSafeNormal(),ShoulderSpan=NeutralShoulder-ClRoot;
            const double ShoulderRadius=(ShoulderSpan-ShoulderAxis*ShoulderSpan.Dot(ShoulderAxis)).Size();
            if(ShoulderRadius>1.e-4)
            {
                const double ExactPro=FMath::Min(8.,FMath::RadiansToDegrees(2.*FMath::Asin(FMath::Clamp(1./ShoulderRadius,0.,1.))))-1.e-6;
                if(ExactPro>5.0001){RescueProIndex=ProCount;ProChoices[ProCount++]=ExactPro;}
            }
        }
        const bool bGR86Shift=Family==RoadSportRoster::Gr86&&!Side&&FixedKnob;
        const double BackGate=bGR86Shift?GR86TransferEase(-Shift.Gate.X/2.7)*GR86TransferEase(Reach):0.;
        const double CrossGate=bGR86Shift?GR86TransferEase((4.1-Shift.Gate.Y)/8.2):0.;
        const double GR86GripBlend=bGR86Shift?GR86TransferEase((Reach-.85)/.15):0.;
        // Exact held-shift source arm planes. Keep the opposite hand in its
        // measured pole; the selected H-gate arm has a continuously blended
        // centre-versus-outer/rear gate shoulder choice, same 2 cm limit.
        if(Family==RoadSportRoster::Z&&Shift.Reach>=.999)
        {
            ProChoices[0]=0.;ProCount=PoleCount=1;
            if(!Side)PoleChoices[0]=-.45;
            else if(FixedKnob)
            {
                const double X=Shift.Gate.X,Y=Shift.Gate.Y;
                const double Front=GR86TransferEase(X/1.35),Far=GR86TransferEase((X-1.35)/1.35);
                const double Centre=1.-GR86TransferEase(FMath::Abs(Y)/4.1);
                const double LowCol=GR86TransferEase(-Y/4.1);
                PoleChoices[0]=-.20-.25*FMath::Max(Front*Centre,Far*LowCol);
            }
        }
        const double ZShiftWeight=Family==RoadSportRoster::Z&&Side&&FixedKnob
            ?GR86TransferEase((2.7-Shift.Gate.X)/2.7)*GR86TransferEase((Reach-.85)/.15):0.;
        const double BackLift=FMath::Max(BackGate,ZShiftWeight);
        const auto ShoulderRotation=[&](double Pro)
        {
            const FQuat SQ(Body.RotateVector(FVector::UpVector),-Sign*FMath::DegreesToRadians(Pro));
            if(BackLift<=0.)return SQ;
            const FVector V=SQ.RotateVector(NeutralShoulder-ClRoot);
            const FVector Axis=V.Cross(FVector::UpVector).GetSafeNormal();
            if(Axis.IsNearlyZero())return SQ;
            return FQuat(Axis,2.*FMath::Asin(FMath::Clamp(2.*BackLift/(2.*V.Size()),0.,1.)))*SQ;
        };
        bool bUseRescue=false;
        for(int32 PI0=0;PI0<ProCount;++PI0)for(int32 PO=0;PO<PoleCount;++PO)
        {
            const bool bRescue=PI0==RescueProIndex;
            if(bRescue&&PO==0)bUseRescue=!BestValid;
            if(bRescue&&!bUseRescue)continue;
            const double Pro=FMath::Lerp(ProChoices[PI0],0.,FMath::Max(GR86GripBlend,ZShiftWeight));
            const double Pole=FMath::Lerp(FMath::Lerp(PoleChoices[PO],-.45+.57*BackGate*CrossGate,GR86GripBlend),-.45,ZShiftWeight);
            const FQuat SQ=ShoulderRotation(Pro);
            const FVector S=ClRoot+SQ.RotateVector(NeutralShoulder-ClRoot);
            if(Pro>5.&&((Reach<.8&&!bRescue)||FVector::Dist(S,NeutralShoulder)>2.))continue;
            const double PoleX=Family==RoadSportRoster::Lamborghini&&Side?FMath::Lerp(-.42,-.75,RevPhase):-.42;
            auto Solve=[&](const FVector& J){return RaceAnatomy::Arm(S,J,FVector(PoleX,Sign*Pole,-1.),bOfficialAdult?FVector::Dist(At(U),At(L)):33.9,bOfficialAdult?FVector::Dist(At(L),At(Hand)):27.2);};
            const FVector W0=HandAt(Hand);const auto A0=Solve(W0);
            const double Raw=Flex((W0-A0.Joint).GetSafeNormal(),U0);
            double Pal=FMath::Clamp(-.80*Raw,-20.,20.);
            if(FixedGrip)Pal*=FMath::Clamp(Reach/.15,0.,1.);
            if(FixedKnob)Pal*=FMath::Clamp((1.-Reach)/.15,0.,1.);
            const double RawPal=Pal;
            const int32 T0=Thumb[Side][0],T1=Thumb[Side][1],T2=Thumb[Side][2];
            const double ThumbReach=FVector::Dist(At(T0),At(T1))+FVector::Dist(At(T1),At(T2))-.03;
            for(int32 Try=0;Try<5;++Try){const FVector TR=Support+FQuat(Across,FMath::DegreesToRadians(Pal)).RotateVector(HandAt(T0)-Support);if(FVector::Dist(TR,HandAt(T2))<=ThumbReach)break;Pal*=.5;}
            // GR86 actual approach: the fixed-thumb pre-anchor bound is
            // excessively conservative once both contact wraps are released.
            // The free thumb later rotates its root AND tip together. Relax
            // only the middle free-hand palm estimate; both true grips unchanged.
            if(Family==RoadSportRoster::Civic&&!Side&&FixedKnob&&FixedGrip)
                Pal=FMath::Lerp(Pal,RawPal,.35*GR86TransferEase((Reach-.10)/.055)*GR86TransferEase((.85-Reach)/.15));
            if(Family==RoadSportRoster::Gr86&&!Side&&FixedKnob&&FixedGrip)
                Pal=FMath::Lerp(Pal,RawPal,.35*GR86TransferEase((Reach-.15)/.15)*GR86TransferEase((.85-Reach)/.15));
            const FQuat PQ(Across,FMath::DegreesToRadians(Pal));
            const FVector W=Support+PQ.RotateVector(W0-Support);
            const auto A=Solve(W);const FVector D=(W-A.Joint).GetSafeNormal();
            const double Err=FVector::Dist(A.Root,S),Elbow=Angle(A.Root-A.Joint,W-A.Joint),WristAngle=Angle(D,PQ.RotateVector(U0));
            const double Score=WristAngle+100.*Err+FMath::Max(0.,Elbow-145.)*3.+FMath::Max(0.,20.-Elbow)*3.+FMath::Abs(Pole+.25)*4.+Pro*.6;
            const bool Legal=FMath::IsFinite(Err)&&FMath::IsFinite(Elbow)&&FMath::IsFinite(WristAngle)&&Err<=2.&&Elbow>=15.&&Elbow<=ElbowLimit&&WristAngle<=60.;
#if !UE_BUILD_SHIPPING
            if(Legal)++Debug.ValidArmCandidates[Side];
#endif
            if((Legal&&!BestValid)||(Legal==BestValid&&Score<Best))
            {BestValid=Legal;Best=Score;BestPole=Pole;BestPro=Pro;BestPalm=Pal;BestWrist=W;Shoulder=S;}
        }
        if(bOfficialAdult&&!BestValid)
        {
            // Preserve the measured palm support while resolving a small wrist
            // orientation miss using the same true lengths, not relaxed limits.
            for(double Offset:{-4.,-2.,2.,4.})
            {
                const double P=BestPalm+Offset;const FQuat PQ(Across,FMath::DegreesToRadians(P));
                const FVector W=Support+PQ.RotateVector(HandAt(Hand)-Support);
                const auto A=RaceAnatomy::Arm(Shoulder,W,FVector(-.42,Sign*BestPole,-1.),FVector::Dist(At(U),At(L)),FVector::Dist(At(L),At(Hand)));
                if(FVector::Dist(A.Root,Shoulder)>.1)continue;
                const double E=Angle(A.Root-A.Joint,W-A.Joint),R=Angle((W-A.Joint).GetSafeNormal(),PQ.RotateVector(U0));
                if(E>=15.&&E<=ElbowLimit&&R<=60.){BestValid=true;BestPalm=P;BestWrist=W;break;}
            }
        }
        if(bOfficialAdult&&!BestValid&&Family==RoadSportRoster::Civic&&!Side&&Reach>.15&&Reach<.85)
        {
            // The actual two failing samples are between the released wheel
            // and knob, not a contact pose. Find a small free transfer wrist
            // rotation and elbow plane without relaxing anatomical limits.
            double Cost=1.e9;const double P0=BestPalm, Pole0=BestPole;
            for(double DP:{0.,-2.,2.,-4.,4.,-6.,6.,-8.,8.})for(double DE:{0.,-.05,.05,-.1,.1,-.2,.2})
            {
                const double P=P0+DP, Pole=Pole0+DE;const FQuat PQ(Across,FMath::DegreesToRadians(P));
                const FVector W=Support+PQ.RotateVector(HandAt(Hand)-Support);
                const auto A=RaceAnatomy::Arm(Shoulder,W,FVector(-.42,Sign*Pole,-1.),FVector::Dist(At(U),At(L)),FVector::Dist(At(L),At(Hand)));
                if(FVector::Dist(A.Root,Shoulder)>.1)continue;
                const double E=Angle(A.Root-A.Joint,W-A.Joint),R=Angle((W-A.Joint).GetSafeNormal(),PQ.RotateVector(U0));
                const double CandidateCost=FMath::Abs(DP)+20.*FMath::Abs(DE);
                if(E>=15.&&E<=ElbowLimit&&R<=59.9&&CandidateCost<Cost){Cost=CandidateCost;BestValid=true;BestPalm=P;BestPole=Pole;BestWrist=W;}
            }
        }
        const FQuat SQ=ShoulderRotation(BestPro);
        Set(Cl,FTransform(SQ*Body*Reference[Cl].GetRotation(),ClRoot));
        const FQuat Palm(Across,FMath::DegreesToRadians(BestPalm));
        FQuat HandDelta=(Palm*Delta).GetNormalized();

        const FVector Wrist=BestWrist;
        const auto Solve=RaceAnatomy::Arm(Shoulder,Wrist,FVector(-.42,Sign*BestPole,-1.),bOfficialAdult?FVector::Dist(At(U),At(L)):33.9,bOfficialAdult?FVector::Dist(At(L),At(Hand)):27.2);
        const FVector Along=(Wrist-Solve.Joint).GetSafeNormal();
        // The released hand carries the forearm direction, not an interpolation
        // of two constrained grasp rotations. Keep both actual contact endpoints.
        // This changes orientation only; the arm/wrist target and bone lengths
        // remain unchanged. Fade into/out of the free interval continuously.
        if(bOfficialAdult&&bManual&&Side==ReachSide)
        {
            const double Free=GR86TransferEase((Reach-.15)/.12)*GR86TransferEase((.85-Reach)/.14);
            const FQuat Align=FQuat::FindBetweenNormals(HandDelta.RotateVector(RefU),Along);
            HandDelta=(FQuat::Slerp(FQuat::Identity,Align,.85*Free)*HandDelta).GetNormalized();
        }
        const auto PalmAt=[&](int32 Id){return Wrist+HandDelta.RotateVector(At(Id)-At(Hand));};
        const FVector PalmAxis=HandDelta.RotateVector(RefU),ActualAcross=HandDelta.RotateVector(RefV);
        const double RootError=FVector::Dist(Solve.Root,Shoulder);
        LastElbow[Side]=Angle(Solve.Root-Solve.Joint,Wrist-Solve.Joint);LastWrist[Side]=Angle(Along,PalmAxis);
#if !UE_BUILD_SHIPPING
        Debug.ReachError[Side]=RootError;Debug.SelectedPro[Side]=BestPro;Debug.SelectedPole[Side]=BestPole;Debug.Flex[Side]=Flex(Along,PalmAxis);
        Debug.Deviation[Side]=FMath::RadiansToDegrees(FMath::Atan2(Along.Dot(Across),Along.Dot(PalmAxis)));
#endif
        if(RootError>2.)return Reject(Side?TEXT("arm_reach_positive"):TEXT("arm_reach_negative"));
        // Same ordinary 150deg / previously verified brief GR86 hold limit.
        if(LastElbow[Side]<15.||LastElbow[Side]>ElbowLimit)return Reject(Side?TEXT("elbow_positive"):TEXT("elbow_negative"));
        if(LastWrist[Side]>60.)return Reject(Side?TEXT("wrist_positive"):TEXT("wrist_negative"));
        FTransform UP=Aim(Reference[U],At(L),Solve.Root,Solve.Joint),LP=Aim(Reference[L],At(Hand),Solve.Joint,Wrist);
        const FQuat LD=(LP.GetRotation()*Reference[L].GetRotation().Inverse()).GetNormalized();
        const auto Project=[&](const FVector& P){return (P-Along*P.Dot(Along)).GetSafeNormal();};
        const FVector V0=Project(LD.RotateVector(RefV)),V1=Project(ActualAcross);
        const double Twist=FMath::Clamp(FMath::Atan2(Along.Dot(V0.Cross(V1)),V0.Dot(V1)),-FMath::DegreesToRadians(70.),FMath::DegreesToRadians(70.));
        LP.SetRotation((FQuat(Along,Twist)*LP.GetRotation()).GetNormalized());
        const FVector HAxis=(Solve.Joint-Solve.Root).GetSafeNormal();
        const FVector EN=FVector::CrossProduct(Solve.Joint-Solve.Root,Wrist-Solve.Joint).GetSafeNormal();
        const FQuat UD=(UP.GetRotation()*Reference[U].GetRotation().Inverse()).GetNormalized();
        const FVector RN=UD.RotateVector(FVector::CrossProduct(At(L)-At(U),At(Hand)-At(L)).GetSafeNormal());
        const double Roll=FMath::Clamp(FMath::Atan2(HAxis.Dot(RN.Cross(EN)),RN.Dot(EN))-.45*Twist,-FMath::DegreesToRadians(45.),FMath::DegreesToRadians(45.));
        UP.SetRotation((FQuat(HAxis,Roll)*UP.GetRotation()).GetNormalized());Set(U,UP);Set(L,LP);
#if !UE_BUILD_SHIPPING
        Debug.Twist[Side]=FMath::RadiansToDegrees(Twist);
#endif
        Set(Hand,FTransform(HandDelta*Reference[Hand].GetRotation(),Wrist));
        // Knob fingers are a separate grasp from the narrow steering rim.
        // Contact targets are outside the actual knob ellipsoid by the authored
        // V15 thin-glove digit radii; joints retain their real segment lengths.
        const double Wrap=FMath::Clamp((Reach-.85)/.15,0.,1.);
        const double GripBlend=Wrap*Wrap*(3.-2.*Wrap);
        // Connected glove: carry palm twist through proximal and distal
        // joints. Global minimal rotation from rest loses twist when the palm
        // turns over, creating visible pinched seam/finger deformation.
        const auto SetConnectedDigit=[&](int32 A,int32 B,int32 E,const FVector& P0,const FVector& P1,const FVector& P2)
        {
            const FQuat Q0=(FQuat::FindBetweenNormals(HandDelta.RotateVector((At(B)-At(A)).GetSafeNormal()),(P1-P0).GetSafeNormal())*HandDelta).GetNormalized();
            const FQuat Q1=(FQuat::FindBetweenNormals(Q0.RotateVector((At(E)-At(B)).GetSafeNormal()),(P2-P1).GetSafeNormal())*Q0).GetNormalized();
            Set(A,FTransform(Q0*Reference[A].GetRotation(),P0));Set(B,FTransform(Q1*Reference[B].GetRotation(),P1));Set(E,FTransform(Q1*Reference[E].GetRotation(),P2));
        };
        const auto WrapDigit=[&](int32 A,int32 B,int32 E,const FVector& Root,const FVector& Direction,const FVector& Rads,bool IsThumb,bool Relaxed)
        {
            const double ALength=FVector::Dist(At(A),At(B)),BLength=FVector::Dist(At(B),At(E)),Rad=Rads.Z;
            const FVector StartRadial=(Root-KnobLocal).GetSafeNormal();
            const FVector AlongSurface=(Direction-StartRadial*Direction.Dot(StartRadial)).GetSafeNormal();
            double BestCost=1.e9;FVector BestJoint=PalmAt(B),BestEnd=PalmAt(E);bool bFound=false;
            const auto Clearance=[&](const FVector& P){const FVector R=P-KnobLocal;return R.Size()-KnobRadius(R.GetSafeNormal());};
            for(double AngleStep:{.45,.65,.85,1.05,1.25,1.45})
            {
                const FVector ER=(StartRadial*FMath::Cos(AngleStep)+AlongSurface*FMath::Sin(AngleStep)).GetSafeNormal();
                const FVector End=KnobLocal+ER*(KnobRadius(ER)+Rad+(Relaxed?.65:.10));
                const auto Digit=RaceAnatomy::Arm(Root,End,StartRadial,ALength,BLength);
                if(FVector::Dist(Digit.Root,Root)>.2)continue;
                double Min=1.e9;
                for(double T:{0.,.25,.5,.75,1.}){Min=FMath::Min(Min,Clearance(FMath::Lerp(Root,Digit.Joint,T))-FMath::Lerp(Rads.X,Rads.Y,T));Min=FMath::Min(Min,Clearance(FMath::Lerp(Digit.Joint,End,T))-FMath::Lerp(Rads.Y,Rads.Z,T));}
                const double Bend=Angle(Digit.Joint-Digit.Root,End-Digit.Joint);
                const double Cost=FMath::Max(0.,.04-Min)*100.+FMath::Abs(AngleStep-(IsThumb?.70:Relaxed?.50:1.0))*2.+FMath::Max(0.,Bend-(IsThumb?70.:105.))*.5;
                if(Cost<BestCost){BestCost=Cost;BestJoint=Digit.Joint;BestEnd=End;bFound=true;}
            }
            if(!bFound)return false;
            const FVector End=FMath::Lerp(PalmAt(E),BestEnd,GripBlend);
            // Solve the interpolated endpoint rather than interpolate segment
            // lengths. The free approach may have no physical contact.
            const auto Chain=RaceAnatomy::Arm(Root,End,FMath::Lerp(HandDelta.RotateVector(At(B)-At(A)),BestJoint-Root,GripBlend),ALength,BLength);
            if(FVector::Dist(Chain.Root,Root)>.3)return false;
            if(bOfficialAdult){SetConnectedDigit(A,B,E,Chain.Root,Chain.Joint,End);return true;}
            Set(A,Aim(Reference[A],At(B),Chain.Root,Chain.Joint));Set(B,Aim(Reference[B],At(E),Chain.Joint,End));
            const FVector ER=(End-KnobLocal).GetSafeNormal();const FVector Tangent=(Direction-ER*Direction.Dot(ER)).GetSafeNormal();
            const FQuat TipQ=FQuat::FindBetweenVectors(HandDelta.RotateVector((At(E)-At(B)).GetSafeNormal()),Tangent)*HandDelta*Reference[E].GetRotation();
            Set(E,FTransform(FQuat::Slerp(HandDelta*Reference[E].GetRotation(),TipQ,GripBlend).GetNormalized(),End));return true;
        };
        const double WheelWrap=FMath::Clamp(1.-Reach/.15,0.,1.);
        const auto WrapWheelDigit=[&](int32 J0,int32 J1,int32 J2,const FVector& Root,const FVector& Rads)
        {
            const double Rad=Rads.Z,AL=FVector::Dist(At(J0),At(J1)),BL=FVector::Dist(At(J1),At(J2));
            const FVector EndRest=PalmAt(J2),CentreRest=WheelNearest(bOfficialAdult?Root:EndRest);
            // Transport the authored finger's wrap direction, not its displaced
            // GT3 position. Fingertips must curl around the rim from the pad.
            const double Zref=At(J2).Z-RefWheel.Z,Eref=FMath::Pow(FMath::Abs(Zref+.25)/5.87,4.);
            const FVector RefCentre=RefWheel+FVector(.32*Zref,Sign*(12.18-1.55*Eref),Zref);
            const FVector Normal=bOfficialAdult?(Root-CentreRest).GetSafeNormal():HandDelta.RotateVector((At(J2)-RefCentre).GetSafeNormal());
            const FVector Out=(Root-WheelNearest(Root)).GetSafeNormal();
            double BestCost=1.e9;FVector BestJ=PalmAt(J1),BestE=EndRest;bool Found=false;
            const double OfficialRolls[]={-120.,-90.,-60.,-30.,0.,30.,60.,90.,120.};
            const double LegacyRolls[]={-48.,-24.,0.,24.,48.};
            const double OfficialSlides[]={-1.5,-.75,0.,.75,1.5};
            const double LegacySlides[]={-.5,0.,.5};
            const TArrayView<const double> Rolls=bOfficialAdult?MakeArrayView(OfficialRolls):MakeArrayView(LegacyRolls);
            const TArrayView<const double> Slides=bOfficialAdult?MakeArrayView(OfficialSlides):MakeArrayView(LegacySlides);
            for(double Roll:Rolls)for(double Slide:Slides)
            {
                const FVector E=WheelSurface(CentreRest+GripAxis*Slide,FQuat(GripAxis,FMath::DegreesToRadians(Roll)).RotateVector(Normal),Rad+.08);
                const auto D=RaceAnatomy::Arm(Root,E,Out,AL,BL);if(FVector::Dist(D.Root,Root)>.25)continue;
                double Clear=1.e9;for(double T:{0.,.25,.5,.75,1.}){const FVector P0=FMath::Lerp(Root,D.Joint,T),P1=FMath::Lerp(D.Joint,E,T);Clear=FMath::Min(Clear,WheelClear(P0)-FMath::Lerp(Rads.X,Rads.Y,T));Clear=FMath::Min(Clear,WheelClear(P1)-FMath::Lerp(Rads.Y,Rads.Z,T));}
                const double Bend=Angle(D.Root-D.Joint,E-D.Joint);
                const double Score=FMath::Max(0.,-.05-Clear)*100.+FMath::Abs(Roll)*.015+FMath::Abs(Slide)*.5+(bOfficialAdult?FMath::Abs(Bend-105.)*.04:0.);
                if(Score<BestCost){BestCost=Score;BestJ=D.Joint;BestE=E;Found=true;}
            }
            if(!Found)return false;
            const FVector End=FMath::Lerp(EndRest,BestE,WheelWrap);
            const auto Chain=RaceAnatomy::Arm(Root,End,FMath::Lerp(HandDelta.RotateVector(At(J1)-At(J0)),BestJ-Root,WheelWrap),AL,BL);
            if(FVector::Dist(Chain.Root,Root)>.3)return false;
            if(bOfficialAdult){SetConnectedDigit(J0,J1,J2,Chain.Root,Chain.Joint,End);return true;}
            Set(J0,Aim(Reference[J0],At(J1),Chain.Root,Chain.Joint));Set(J1,Aim(Reference[J1],At(J2),Chain.Joint,End));
            const FVector EndDir=(End-WheelNearest(End)).GetSafeNormal();FVector Tangent=EndDir.Cross(GripAxis);if(Tangent.Dot(HandDelta.RotateVector(At(J2)-At(J1)))<0.)Tangent=-Tangent;
            const FQuat Tip=FQuat::FindBetweenVectors(HandDelta.RotateVector((At(J2)-At(J1)).GetSafeNormal()),Tangent)*HandDelta*Reference[J2].GetRotation();
            Set(J2,FTransform(FQuat::Slerp(HandDelta*Reference[J2].GetRotation(),Tip,WheelWrap).GetNormalized(),End));return true;
        };
        // Actual V15 glove radii (MCP, PIP, DIP in cm; source build_driver.py).
        // Per-segment tapered clearance avoids using distal radius at the root.
        const FVector DigitRadius[]={FVector(.70,.64,.55),FVector(.83,.76,.68),FVector(.88,.79,.70),FVector(.84,.77,.68)};
        const FVector ThumbRadius(1.,.90,.76);
        const auto FixedPhalanges=[&](const int32* Chain,int32 Offset,const FGripPose* Cal,const FTransform& Operator,double Blend)
        {
            // Exact mesh-calibrated operator pose at hold; during release
            // blend PARENT-RELATIVE delta rotations only and rebuild child
            // positions from the fixed reference segment lengths.
            if(!Cal)return;
            if(Blend>=.999999)
            {
                for(int32 J=0;J<3;++J)
                {
                    const auto& Joint=Cal->Joint[Offset+J];
                    Set(Chain[J],FTransform(Operator.GetRotation()*Joint.Delta*Reference[Chain[J]].GetRotation(),Operator.TransformPosition(Joint.Position)-H));
                }
                return;
            }
            FVector P= PalmAt(Chain[0]);FQuat Running=HandDelta,Old=Cal->Joint[0].Delta;
            for(int32 J=0;J<3;++J)
            {
                const auto& Joint=Cal->Joint[Offset+J];const FQuat Relative=(Old.Inverse()*Joint.Delta).GetNormalized();
                Running=(Running*FQuat::Slerp(FQuat::Identity,Relative,Blend)).GetNormalized();
                Set(Chain[J],FTransform(Running*Reference[Chain[J]].GetRotation(),P));
                if(J<2)P+=Running.RotateVector(At(Chain[J+1])-At(Chain[J]));
                Old=Joint.Delta;
            }
        };
        const auto CurlFromPhoto=[&](int32 F,double Amount=1.)
        {
            const int32 J0=Fingers[Side][F][0],J1=Fingers[Side][F][1],J2=Fingers[Side][F][2];
            const FVector U=HandDelta.RotateVector(RefU).GetSafeNormal();
            const FVector V0=HandDelta.RotateVector(RefV),V=(V0-U*V0.Dot(U)).GetSafeNormal(),N=U.Cross(V);
            const int32 Chain[]={J0,J1,J2};
            const auto Dir=[&](int32 J){const FVector D=OfficialDigitDirections[Side][F][J];const FVector Target=(U*D.X+V*D.Y+N*D.Z).GetSafeNormal(),Neutral=HandDelta.RotateVector(At(Chain[J+1])-At(Chain[J])).GetSafeNormal();return FMath::Lerp(Neutral,Target,Amount).GetSafeNormal();};
            const FVector P0=PalmAt(J0),P1=P0+Dir(0)*FVector::Dist(At(J0),At(J1)),P2=P1+Dir(1)*FVector::Dist(At(J1),At(J2));
            if(bOfficialAdult){SetConnectedDigit(J0,J1,J2,P0,P1,P2);return;}
            Set(J0,Aim(Reference[J0],At(J1),P0,P1));Set(J1,Aim(Reference[J1],At(J2),P1,P2));
            const FQuat Tip=(FQuat::FindBetweenNormals((At(J2)-At(J1)).GetSafeNormal(),Dir(1))*Reference[J2].GetRotation()).GetNormalized();
            Set(J2,FTransform(Tip,P2));
        };
        for(int32 F=0;F<4;++F)
        {
            const int32 First=Fingers[Side][F][0];const FVector B=PalmAt(First);
            const FQuat Open(Across,FMath::DegreesToRadians(-Sign*Reach*(1.-GripBlend)*12.));
            if(FixedKnob&&GripBlend>.001)FixedPhalanges(Fingers[Side][F],1+F*3,FixedKnob,FTransform(KnobQ,Knob),GripBlend);
            else if(FixedGrip&&WheelWrap>.001&&GripBlend<=.001)FixedPhalanges(Fingers[Side][F],1+F*3,FixedGrip,Wheel,WheelWrap);
            else if(GripBlend>.001)
            {
                if(!WrapDigit(First,Fingers[Side][F][1],Fingers[Side][F][2],B,Approach,DigitRadius[F],false,F<2))
                {if(Reach>=.999 && F>=2)return Reject(TEXT("knob_finger_reach"));if(bOfficialAdult)CurlFromPhoto(F,.65);else Set(First,FTransform(Open*HandDelta*Reference[First].GetRotation(),B));}
            }
            else if(WheelWrap>.001&&bMeasuredRim)
            {
                if(!WrapWheelDigit(First,Fingers[Side][F][1],Fingers[Side][F][2],B,DigitRadius[F]))
                {
                    if(bOfficialAdult)CurlFromPhoto(F);
                    else Set(First,FTransform(Open*HandDelta*Reference[First].GetRotation(),B));
                }
            }
            else if(bOfficialAdult)CurlFromPhoto(F,.55);
            else Set(First,FTransform(Open*HandDelta*Reference[First].GetRotation(),B));
        }
        const int32 T0=Thumb[Side][0],T1=Thumb[Side][1],T2=Thumb[Side][2];
        const FVector TRoot=PalmAt(T0),TEnd=PalmAt(T2);
        if(FixedKnob&&GripBlend>.001)FixedPhalanges(Thumb[Side],13,FixedKnob,FTransform(KnobQ,Knob),GripBlend);
        else if(FixedGrip&&WheelWrap>.001&&GripBlend<=.001)FixedPhalanges(Thumb[Side],13,FixedGrip,Wheel,WheelWrap);
        else if(GripBlend>.001)
        {
            if(!WrapDigit(T0,T1,T2,TRoot,-Across,ThumbRadius,true,false))
            {if(Reach>=.999)return Reject(TEXT("knob_thumb_reach"));Set(T0,FTransform(HandDelta*Reference[T0].GetRotation(),TRoot));}
        }
        else if(WheelWrap>.001&&bMeasuredRim&&WrapWheelDigit(T0,T1,T2,TRoot,ThumbRadius)){}
        else
        {
            const auto T=RaceAnatomy::Arm(TRoot,TEnd,HandDelta.RotateVector(At(T1)-At(T0)),FVector::Dist(At(T0),At(T1)),FVector::Dist(At(T1),At(T2)));
            if(FVector::Dist(T.Root,TRoot)>.3)return Reject(Side?TEXT("thumb_positive"):TEXT("thumb_negative"));
            if(bOfficialAdult)SetConnectedDigit(T0,T1,T2,T.Root,T.Joint,TEnd);
            else {Set(T0,Aim(Reference[T0],At(T1),T.Root,T.Joint));Set(T1,Aim(Reference[T1],At(T2),T.Joint,TEnd));Set(T2,FTransform(HandDelta*Reference[T2].GetRotation(),TEnd));}
        }
        JointGoal[Side]=Wrist;
        const int32 Hip=Leg[Side][0],Knee=Leg[Side][1],Foot=Leg[Side][2];
        // A conventional Road driver brakes with the right foot; automatic
        // left foot is parked. Toe target is the pad surface only if present.
        const double BrakeWeight=FMath::Clamp(Brake/(Brake+Gas+.08),0.,1.);
        FVector Target=Side?FMath::Lerp(ThrottlePad,BrakePad,BrakeWeight):ClutchPad;
        if(!Side && (!bManual || Shift.Clutch<.001))Target=ClutchPad-FVector(2.5,0.,3.);
        FQuat BootQ;FVector AnkleCar;FVector ApproxKneePole=FVector::ZeroVector;
        const bool bApproxZ=&Fit==RoadFitV2::Find(RoadSportRoster::Z);
        const bool bApproxCamaro=&Fit==RoadFitV2::Find(RoadSportRoster::Camaro);
        const bool bApproxCivic=&Fit==RoadFitV2::Find(RoadSportRoster::Civic);
        const bool bApproxMid=RoadArt::IsApproxMidEngineFamily(LeanFamily);
        const bool bApproxCayman=LeanFamily==RoadSportRoster::Cayman;double CaymanKneeDeg=0.;
        const double Half=Side?FMath::Max(Fit.Pedals[1].HalfSize.Z,Fit.Pedals[2].HalfSize.Z):Fit.Pedals[0].HalfSize.Z;
        const bool bR8Active=Side==1 && &Fit==RoadFitV2::Find(RoadSportRoster::R8);
        const bool bMC20=&Fit==RoadFitV2::Find(RoadSportRoster::Mc20);
        const bool bDB11=&Fit==RoadFitV2::Find(RoadSportRoster::Db11);
        const bool bEuroPedals=bMC20||bDB11;
        double PedalLateral=0.;
        if(bApproxZ)RoadArt::ZApproxFootPose(Side,Shift.Clutch,Brake,Gas,FootBlend,AnkleCar,BootQ,ApproxKneePole);
        else if(bApproxMid)RoadArt::MidEngineApproxFootPose(LeanFamily,Side,Brake,Gas,FootBlend,AnkleCar,BootQ,ApproxKneePole);
        else if(bApproxCivic)RoadArt::CivicApproxFootPose(Side,Shift.Clutch,Brake,Gas,FootBlend,AnkleCar,BootQ,ApproxKneePole);
        else if(bApproxCayman)
        {
            double Pitch=2.5;
            if(!Side)
            {
                const double Cue=FMath::Clamp(Shift.Clutch,0.,1.);
                if(Cue<=.2)AnkleCar=RoadArt::ApproxCaymanTransferAnkle(true,Cue/.2,Pitch,CaymanKneeDeg);
                else AnkleCar=RoadArt::ApproxCaymanFootPose(0,GR86TransferEase((Cue-.2)/.8));
            }
            else
            {
                const double T=FMath::Clamp(FootBlend,0.,1.);AnkleCar=RoadArt::ApproxCaymanTransferAnkle(false,T,Pitch,CaymanKneeDeg);
                AnkleCar+=(RoadArt::ApproxCaymanFootPose(2,Gas)-RoadArt::ApproxCaymanFootPose(2,0.))*(1.-GR86TransferEase(T*4.));
                AnkleCar+=(RoadArt::ApproxCaymanFootPose(1,Brake)-RoadArt::ApproxCaymanFootPose(1,0.))*GR86TransferEase((T-.75)*4.);
            }
            BootQ=FQuat(FVector::RightVector,-FMath::DegreesToRadians(Pitch));
        }
        else if(bApproxCamaro)
        {
            if(!Side){const double Cue=FMath::Clamp(Shift.Clutch,0.,1.);AnkleCar=Cue<=.2?RoadArt::ApproxCamaroClutchReadyToReleased(Cue/.2):RoadArt::ApproxCamaroFootPose(0,GR86TransferEase((Cue-.2)/.8));}
            else
            {
                const double T=FMath::Clamp(FootBlend,0.,1.);AnkleCar=RoadArt::ApproxCamaroReleasedGasToBrake(T);
                AnkleCar+=(RoadArt::ApproxCamaroFootPose(2,Gas)-RoadArt::ApproxCamaroFootPose(2,0.))*(1.-GR86TransferEase(T*4.));
                AnkleCar+=(RoadArt::ApproxCamaroFootPose(1,Brake)-RoadArt::ApproxCamaroFootPose(1,0.))*GR86TransferEase((T-.75)*4.);
            }
            BootQ=FQuat::Identity;
        }
        else if(bMC20 && Side==0){AnkleCar=FVector(40.64094,-56.,30.36056465);BootQ=FQuat::Identity;}
        else if(bDB11&&Side==0){AnkleCar=FVector(43.,-56.,30.41999802);BootQ=FQuat::Identity;}
        else if(&Fit==RoadFitV2::Find(RoadSportRoster::Supra))
        {
            BootQ=FQuat::Identity;
            if(!Side)AnkleCar=SupraParkAnkle;
            else
            {
                const auto Smooth=[](double T){T=FMath::Clamp(T,0.,1.);return T*T*(3.-2.*T);};
                const auto AtPressure=[](const FVector* P,double T){T=FMath::Clamp(T,0.,1.)*20.;const int32 I=FMath::Min(19,FMath::FloorToInt(T));return FMath::Lerp(P[I],P[I+1],T-I);};
                const double Transfer=FMath::Clamp(FootBlend,0.,1.);
                const FVector G=AtPressure(SupraGasAnkle,Gas),B=AtPressure(SupraBrakeAnkle,Brake);
                PedalLateral=Smooth((Transfer-.25)/.5);
                const double X=Transfer<.25?FMath::Lerp(G.X,SupraTransferSafeX,Smooth(Transfer/.25)):Transfer>.75?FMath::Lerp(SupraTransferSafeX,B.X,Smooth((Transfer-.75)/.25)):SupraTransferSafeX;
                AnkleCar=FVector(X,-26.-11.*PedalLateral,26.3526342183);
            }
        }
        else if(&Fit==RoadFitV2::Find(RoadSportRoster::M2))
        {
            // Mounted source pedal faces and full mixed lower envelope.
            const auto Smooth=[](double Value){Value=FMath::Clamp(Value,0.,1.);return Value*Value*(3.-2.*Value);};
            const auto AtPressure=[](const FVector* Points,double Value){Value=FMath::Clamp(Value,0.,1.)*20.;const int32 J=FMath::Min(19,FMath::FloorToInt(Value));return FMath::Lerp(Points[J],Points[J+1],Value-J);};
            if(!Side)
            {
                const double Cue=Shift.Clutch;
                AnkleCar=Cue<=.2?FMath::Lerp(M2ParkAnkle,M2ClutchAnkle[0],Smooth(Cue/.2)):AtPressure(M2ClutchAnkle,Smooth((Cue-.2)/.8));
                BootQ=FQuat(FVector::RightVector,-FMath::DegreesToRadians(M2ClutchPitch));
            }
            else
            {
                const double Transfer=FMath::Clamp(FootBlend,0.,1.);
                const FVector G0=AtPressure(M2GasAnkle,Gas),B0=AtPressure(M2BrakeAnkle,Brake);
                PedalLateral=Smooth((Transfer-.25)/.5);
                const double X0=Transfer<.25?FMath::Lerp(G0.X,M2TransferSafeX,Smooth(Transfer/.25)):Transfer>.75?FMath::Lerp(M2TransferSafeX,B0.X,Smooth((Transfer-.75)/.25)):M2TransferSafeX;
                AnkleCar=FVector(X0,FMath::Lerp(G0.Y,B0.Y,PedalLateral),FMath::Lerp(G0.Z,B0.Z,PedalLateral));
                BootQ=FQuat(FVector::RightVector,-FMath::DegreesToRadians(FMath::Lerp(M2GasPitch,M2BrakePitch,PedalLateral)));
            }
        }
        else if(&Fit==RoadFitV2::Find(RoadSportRoster::Mustang))
        {
            // Real supported poised left boot; no clutch channel in the FFI.
            // Right foot follows measured released-toe/heel-pivot samples.
            const auto Smooth=[](double T){T=FMath::Clamp(T,0.,1.);return T*T*(3.-2.*T);};
            const auto PressureAnkle=[](const FVector* P,double T){T=FMath::Clamp(T,0.,1.)*20.;const int32 I=FMath::Min(19,FMath::FloorToInt(T));return FMath::Lerp(P[I],P[I+1],T-I);};
            if(!Side)
            {
                const double Cue=Shift.Clutch;
                AnkleCar=Cue<=MustangClutchApproachFraction?FMath::Lerp(MustangClutchParkAnkle,MustangPedal0Ankle[0],Smooth(Cue/MustangClutchApproachFraction)):
                    PressureAnkle(MustangPedal0Ankle,Smooth((Cue-MustangClutchApproachFraction)/(1.-MustangClutchApproachFraction)));
                BootQ=FQuat::Identity;
            }
            else
            {
                const double Transfer=FMath::Clamp(FootBlend,0.,1.);
                const double Cursor=Transfer*20.;const int32 J=FMath::Min(19,FMath::FloorToInt(Cursor));const double T=Cursor-J;
                const double Pressure=FMath::Lerp(Gas,Brake,Transfer);
                const auto& MustangNeutral0=MustangTransferNeutral[J];const auto& MustangNeutral1=MustangTransferNeutral[J+1];
                const auto& MustangFull0=MustangTransferFull[J];const auto& MustangFull1=MustangTransferFull[J+1];
                AnkleCar=FMath::Lerp(FMath::Lerp(MustangNeutral0.Ankle,MustangNeutral1.Ankle,T),FMath::Lerp(MustangFull0.Ankle,MustangFull1.Ankle,T),Pressure);
                const double Yaw=FMath::Lerp(FMath::Lerp(MustangNeutral0.YawDeg,MustangNeutral1.YawDeg,T),FMath::Lerp(MustangFull0.YawDeg,MustangFull1.YawDeg,T),Pressure);
                const double Pitch=FMath::Lerp(FMath::Lerp(MustangNeutral0.PitchDeg,MustangNeutral1.PitchDeg,T),FMath::Lerp(MustangFull0.PitchDeg,MustangFull1.PitchDeg,T),Pressure);
                BootQ=FQuat(FVector::UpVector,FMath::DegreesToRadians(Yaw))*FQuat(FVector::RightVector,-FMath::DegreesToRadians(Pitch));
                if(Transfer<=0.)AnkleCar=PressureAnkle(MustangPedal2Ankle,Gas);
                else if(Transfer>=1.)AnkleCar=PressureAnkle(MustangPedal1Ankle,Brake);
            }
        }
        else if(&Fit==RoadFitV2::Find(RoadSportRoster::Gr86))
        {
            const auto AtPressure=[](const FVector* P,double T){T=FMath::Clamp(T,0.,1.)*20.;const int32 J=FMath::Min(19,FMath::FloorToInt(T));return FMath::Lerp(P[J],P[J+1],T-J);};
            if(!Side)
            {
                const double Cue=Shift.Clutch;
                AnkleCar=Cue<=.2?GR86ClutchReadyToReleased(Cue/.2):AtPressure(GR86UprightAnkle0,GR86TransferEase((Cue-.2)/.8));
            }
            else
            {
                const double Transfer=FMath::Clamp(FootBlend,0.,1.);
                AnkleCar=GR86ReleasedGasToBrake(Transfer);
                // At actual pressure endpoints the foot remains coupled to the
                // moving plate. Withdrawal removes this offset before crossing.
                AnkleCar+=(AtPressure(GR86UprightAnkle2,Gas)-GR86UprightAnkle2[0])*(1.-GR86TransferEase(Transfer*4.));
                AnkleCar+=(AtPressure(GR86UprightAnkle1,Brake)-GR86UprightAnkle1[0])*GR86TransferEase((Transfer-.75)*4.);
                PedalLateral=GR86TransferEase((Transfer-.25)*2.);
            }
            BootQ=FQuat(FVector::RightVector,-FMath::DegreesToRadians(GR86UprightBootPitch));
        }
        else if(&Fit==RoadFitV2::Find(RoadSportRoster::Zr1))
        {
            // Actual source carpet, compact cowl-mounted module (not OEM CAD).
            const auto Smooth=[](double T){T=FMath::Clamp(T,0.,1.);return T*T*(3.-2.*T);};
            const auto AtPressure=[](const FVector* P,double T){T=FMath::Clamp(T,0.,1.)*20.;const int32 J=FMath::Min(19,FMath::FloorToInt(T));return FMath::Lerp(P[J],P[J+1],T-J);};
            if(!Side){AnkleCar=ZR1CompactParkAnkle;BootQ=FQuat(FVector::RightVector,-FMath::DegreesToRadians(ZR1CompactParkPitch));}
            else
            {
                const double Transfer=FMath::Clamp(FootBlend,0.,1.);
                const FVector GasAnkle=AtPressure(ZR1CompactPedal2Ankles,Gas),BrakeAnkle=AtPressure(ZR1CompactPedal1Ankles,Brake);
                PedalLateral=Smooth((Transfer-.25)/.5);
                const double X=Transfer<.25?FMath::Lerp(GasAnkle.X,ZR1CompactTransferSafeX,Smooth(Transfer/.25)):Transfer>.75?FMath::Lerp(ZR1CompactTransferSafeX,BrakeAnkle.X,Smooth((Transfer-.75)/.25)):ZR1CompactTransferSafeX;
                const double Cursor=Transfer*8.;const int32 Phase=FMath::Min(7,FMath::FloorToInt(Cursor));const double ZR1PhaseBlend=Cursor-Phase;
                const auto ZAt=[&](int32 Pb,int32 Pg){return FMath::Lerp(ZR1CompactTransferAnkles[Pb][Pg][Phase].Z,ZR1CompactTransferAnkles[Pb][Pg][Phase+1].Z,ZR1PhaseBlend);};
                const double CarpetZ=FMath::Lerp(FMath::Lerp(ZAt(0,0),ZAt(0,1),Gas),FMath::Lerp(ZAt(1,0),ZAt(1,1),Gas),Brake);
                AnkleCar=FVector(X,FMath::Lerp(GasAnkle.Y,BrakeAnkle.Y,PedalLateral),CarpetZ);
                if(Transfer<=0.)AnkleCar=GasAnkle;else if(Transfer>=1.)AnkleCar=BrakeAnkle;
                BootQ=FQuat::Identity;
            }
        }
        else if(!Side && &Fit==RoadFitV2::Find(RoadSportRoster::Charger))
        {
            // Actual carpet and clutch face proof: approach before pedal moves,
            // then grounded toe-up press; observed gear event, not clutch input.
            const auto Smooth=[](double T){T=FMath::Clamp(T,0.,1.);return T*T*(3.-2.*T);};
            const double A=Smooth(Shift.Clutch/.2),P=Smooth((Shift.Clutch-.2)/.8);
            const FVector Park(35.941,-46.,32.2118500924), Neutral(38.8895245044,-46.,32.4025442929), Full(41.9656476643,-46.,32.6014908662);
            AnkleCar=Park+(Neutral-Park)*A+(Full-Neutral)*P;
            BootQ=FQuat(FVector::RightVector,-FMath::DegreesToRadians(10.));
        }
        else if(Side && &Fit==RoadFitV2::Find(RoadSportRoster::Charger))
        {
            // Source RFIT pedal face, original -12 degree hinge, floor-supported 10 degree toe-up boot.
            // 82 active pressure interpolation + 68 transfer samples, exact adjacent pedal zero.
            static const FVector BrakeAnchors[21]={
                FVector(38.851797872,-35.000000000,32.618240725),
                FVector(38.985283850,-35.000000000,32.627276935),
                FVector(39.131189450,-35.000000000,32.637153880),
                FVector(39.285606969,-35.000000000,32.647607032),
                FVector(39.438776111,-35.000000000,32.657975676),
                FVector(39.590728173,-35.000000000,32.668261931),
                FVector(39.741494128,-35.000000000,32.678467894),
                FVector(39.891104362,-35.000000000,32.688595621),
                FVector(40.039588686,-35.000000000,32.698647131),
                FVector(40.189686096,-35.000000000,32.708807837),
                FVector(40.355348557,-35.000000000,32.720022205),
                FVector(40.519724748,-35.000000000,32.731149500),
                FVector(40.682852353,-35.000000000,32.742192273),
                FVector(40.844768330,-35.000000000,32.753153026),
                FVector(41.005508944,-35.000000000,32.764034214),
                FVector(41.165109801,-35.000000000,32.774838247),
                FVector(41.323606080,-35.000000000,32.785567507),
                FVector(41.481032134,-35.000000000,32.796224319),
                FVector(41.652098032,-35.000000000,32.807804467),
                FVector(41.825499573,-35.000000000,32.819542725),
                FVector(41.997595769,-35.000000000,32.831038659),
            };
            static const FVector GasAnchors[21]={
                FVector(38.360143451,-24.000000000,32.727707302),
                FVector(38.554894754,-24.000000000,32.741010546),
                FVector(38.748075248,-24.000000000,32.754206489),
                FVector(38.939731384,-24.000000000,32.767298305),
                FVector(39.129908660,-24.000000000,32.780289102),
                FVector(39.318651667,-24.000000000,32.793181926),
                FVector(39.506004128,-24.000000000,32.805979763),
                FVector(39.692008942,-24.000000000,32.818685544),
                FVector(39.876708220,-24.000000000,32.831302145),
                FVector(40.060143324,-24.000000000,32.843832391),
                FVector(40.242354903,-24.000000000,32.856279060),
                FVector(40.423382933,-24.000000000,32.868644883),
                FVector(40.603266745,-24.000000000,32.880932545),
                FVector(40.782045066,-24.000000000,32.893144692),
                FVector(40.959756051,-24.000000000,32.905283930),
                FVector(41.141672727,-24.000000000,32.917710455),
                FVector(41.324499534,-24.000000000,32.930199149),
                FVector(41.506250224,-24.000000000,32.942614336),
                FVector(41.686964519,-24.000000000,32.954958727),
                FVector(41.866681592,-24.000000000,32.967234999),
                FVector(42.045440093,-24.000000000,32.979445792),
            };
            const auto PressureAnchor=[](const FVector* Anchors,double P){const double Cursor=20.*FMath::Clamp(P,0.,1.);const int32 I=FMath::Min(19,FMath::FloorToInt(Cursor));return FMath::Lerp(Anchors[I],Anchors[I+1],Cursor-I);};
            const auto Smooth=[](double T){T=FMath::Clamp(T,0.,1.);return T*T*(3.-2.*T);};
            const FVector G=PressureAnchor(GasAnchors,Gas),B=PressureAnchor(BrakeAnchors,Brake);
            const double T=FMath::Clamp(FootBlend,0.,1.);
            if(T<=0.)AnkleCar=G;else if(T>=1.)AnkleCar=B;else
            {
                constexpr double Safe=37.61014345116838;
                PedalLateral=Smooth((T-.25)/.5);
                const double X=T<.25?FMath::Lerp(G.X,Safe,Smooth(T/.25)):T>.75?FMath::Lerp(Safe,B.X,Smooth((T-.75)/.25)):Safe;
                const double Y=FMath::Lerp(G.Y,B.Y,PedalLateral);
                const auto Floor=[](double X0,double Y0){return 30.4800134+.0668555308*X0+.0130721399*Y0;};
                const double Z=Floor(X,Y)+FMath::Lerp(G.Z-Floor(G.X,G.Y),B.Z-Floor(B.X,B.Y),PedalLateral);
                AnkleCar=FVector(X,Y,Z);
            }
            BootQ=FQuat(FVector::RightVector,-FMath::DegreesToRadians(10.));
        }
        else if(&Fit==RoadFitV2::Find(RoadSportRoster::Gtr))
        {
            BootQ=FQuat::Identity;
            if(!Side) AnkleCar=FVector(46.201,-58.7,28.361445288312);
            else
            {
                // Exact actual RFIT tread faces and real sloped carpet,
                // 42 operating points and 63 independent causal transfers.
                const auto Smooth=[](double T){T=FMath::Clamp(T,0.,1.);return T*T*(3.-2.*T);};
                const double Transfer=FMath::Clamp(FootBlend,0.,1.);
                const double G=FMath::Lerp(51.121203514452,51.571015663019,Gas),B=FMath::Lerp(49.644155222809,53.077511252134,Brake),Safe=48.894155222809;
                PedalLateral=Smooth((Transfer-.25)/.5);
                const double X=Transfer<.25?FMath::Lerp(G,Safe,Smooth(Transfer/.25)):Transfer>.75?FMath::Lerp(Safe,B,Smooth((Transfer-.75)/.25)):Safe;
                AnkleCar=FVector(X,FMath::Lerp(-28.9,-40.82,PedalLateral),29.652634218281-.02*FMath::Sin(PI*Transfer));
            }
        }
        else if(bR8Active||(bEuroPedals&&Side==1))
        {
            // Verified actual R8/MC20 tread faces, 21 travel fractions per pedal
            // and 369 independently rotated-pedal transfer samples; use
            // measured heel-supported position rather than AABB front face.
            const auto Smooth=[](double T){T=FMath::Clamp(T,0.,1.);return T*T*(3.-2.*T);};
            const double Transfer=FMath::Clamp(FootBlend,0.,1.);
            const double G=bEuroPedals?FMath::Lerp(48.631900404,49.693836790,Gas):FMath::Lerp(51.1212035,51.5710157,Gas);
            const double B=bEuroPedals?FMath::Lerp(48.295103707,50.376579512,Brake):FMath::Lerp(49.5797239,53.1534253,Brake);
            const double Safe=bEuroPedals?47.545103707:48.82972389;
            PedalLateral=Smooth((Transfer-.25)/.5);
            const double X=Transfer<.25?FMath::Lerp(G,Safe,Smooth(Transfer/.25)):
                Transfer>.75?FMath::Lerp(Safe,B,Smooth((Transfer-.75)/.25)):Safe;
            AnkleCar=FVector(X,bEuroPedals?FMath::Lerp(-31.,-44.3,PedalLateral):FMath::Lerp(-27.10,-39.02,PedalLateral),bEuroPedals?32.352634218:29.6526342);
            BootQ=FQuat::Identity;
        }
        else if(!FootPose(Target,&Fit==RoadFitV2::Find(RoadSportRoster::Civic)?20.4:Fit.FloorTopCm,FMath::Max(Half,5.4),AnkleCar,BootQ))return Reject(Side?TEXT("foot_support_positive"):TEXT("foot_support_negative"));
        FVector Ankle=AnkleCar-H;
        const FVector HipAt=At(Hip);
        if(bOfficialAdult)
        {
            const double A=FVector::Dist(At(Hip),At(Knee)),B=FVector::Dist(At(Knee),At(Foot));
            const double Limit=FMath::Sqrt(A*A+B*B-2.*A*B*FMath::Cos(FMath::DegreesToRadians(159.9)));
            const double D=FVector::Dist(Ankle,HipAt);
            // Submillimetre sole-compression allowance; never change a pedal or
            // stretch the adult to avoid an actual unreachable station.
            if(D>Limit&&D-Limit<=.08)Ankle=HipAt+(Ankle-HipAt)*(Limit/D);
        }
        FVector KneePole=(bApproxZ||bApproxCivic||bApproxMid)?ApproxKneePole:bApproxCamaro?(Side?FVector(37.622,2.73,21.666):FVector(36.775,-2.899,23.053)):FVector(0.,Sign*.12,1.);
        if(&Fit==RoadFitV2::Find(RoadSportRoster::Supra))KneePole=Side?SupraKneePoleL:SupraKneePoleR;
        if(&Fit==RoadFitV2::Find(RoadSportRoster::Mustang))KneePole=Side?MustangKneePoleL:MustangKneePoleR;
        if(&Fit==RoadFitV2::Find(RoadSportRoster::Gr86))KneePole=Side?GR86UprightKneePoleL:GR86UprightKneePoleR;
        // R8 low-seat actual RFIT: left knee plane -15 degrees gives exact wheel clearance at -30/0/+30 roll, fixed foot and adult length.
        if(bR8Active)KneePole=FQuat((Ankle-HipAt).GetSafeNormal(),FMath::DegreesToRadians(FMath::Lerp(-15.,-20.,PedalLateral))).RotateVector(KneePole);
        if(bMC20)
        {
            const double LateralSmooth=PedalLateral*PedalLateral*(3.-2.*PedalLateral);
            const double AngleDeg=Side?-16.-9.*LateralSmooth-FMath::Sin(UE_DOUBLE_PI*PedalLateral):5.;
            KneePole=FQuat((Ankle-HipAt).GetSafeNormal(),FMath::DegreesToRadians(AngleDeg)).RotateVector(KneePole);
        }
        if(bDB11)
        {
            const double Transfer=FMath::Clamp(FootBlend,0.,1.);
            const double Arrive=FMath::Clamp((Transfer-.75)/.25,0.,1.);
            const double SmoothArrive=Arrive*Arrive*(3.-2.*Arrive);
            const double AngleDeg=Side?(Transfer<=.75?-5.-15.*PedalLateral-5.*FMath::Sin(UE_DOUBLE_PI*PedalLateral):-20.+(5.+5.*Brake)*SmoothArrive):5.;
            KneePole=FQuat((Ankle-HipAt).GetSafeNormal(),FMath::DegreesToRadians(AngleDeg)).RotateVector(KneePole);
        }
        if(&Fit==RoadFitV2::Find(RoadSportRoster::Zr1))KneePole=FQuat((Ankle-HipAt).GetSafeNormal(),FMath::DegreesToRadians(Side?FMath::Lerp(-20.,-25.,PedalLateral):ZR1CompactParkPole)).RotateVector(KneePole);
        if(&Fit==RoadFitV2::Find(RoadSportRoster::Charger))KneePole=FQuat((Ankle-HipAt).GetSafeNormal(),FMath::DegreesToRadians(Side?-15.:20.)).RotateVector(KneePole);
        if(bApproxCayman)KneePole=FQuat((Ankle-HipAt).GetSafeNormal(),FMath::DegreesToRadians(CaymanKneeDeg)).RotateVector(KneePole);
        const auto Lower=RaceAnatomy::Arm(HipAt,Ankle,KneePole,bOfficialAdult?FVector::Dist(At(Hip),At(Knee)):43.5,bOfficialAdult?FVector::Dist(At(Knee),At(Foot)):43.0);
        if(FVector::Dist(Lower.Root,HipAt)>1.)return Reject(Side?TEXT("leg_reach_positive"):TEXT("leg_reach_negative"));
        LastKnee[Side]=Angle(Lower.Root-Lower.Joint,Ankle-Lower.Joint);if(LastKnee[Side]<20.||LastKnee[Side]>160.)return Reject(TEXT("joint_limit_or_nan"));
        Set(Hip,Aim(Reference[Hip],At(Knee),Lower.Root,Lower.Joint));Set(Knee,Aim(Reference[Knee],At(Foot),Lower.Joint,Ankle));
        Set(Foot,FTransform(BootQ*Reference[Foot].GetRotation(),Ankle));
    }
    for(int32 I=0;I<Pose.Num();++I)
    {
        const int32 P=Parent[I];if(!Override[I])Pose[I]=P<0?Local[I]:Local[I]*Pose[P];
        Result[I]=P<0?Pose[I]:Pose[I].GetRelativeTransform(Pose[P]);if(Result[I].ContainsNaN())return Reject(TEXT("joint_limit_or_nan"));
    }
    C->BoneSpaceTransforms=Result;C->MarkRefreshTransformDirty();C->RefreshBoneTransforms();
    LastReach=Shift.Reach;LastClutch=Shift.Clutch;
    for(int32 Side=0;Side<2;++Side)LastGripError[Side]=FVector::Dist(C->GetBoneTransform(Arm[Side][2],FTransform::Identity).GetLocation(),JointGoal[Side]);
    return true;
}

#if !UE_BUILD_SHIPPING
void FRoadHumanV2::Report(const FString& Path,int32 Family,int32 Slot,int64 Frame,double Alpha,const FTransform& Wheel,const FVector& Knob,
    const RoadShiftV2::FPose& Shift,const TArray<UProceduralMeshComponent*>& Cabin) const
{
    auto* C=Figure.Get();
    if(Path==TEXT("driver-audit-reset")||Path==TEXT("driver-audit-sample")||Path==TEXT("driver-audit-final"))
    {
        if(Path==TEXT("driver-audit-reset")){RoadPoseAudit.Add(this,FRoadPoseAudit{});return;}
        auto* S=RoadPoseAudit.Find(this);if(!S)return;
        if(Path==TEXT("driver-audit-final"))
        {
            const bool Pass=S->Active>0&&S->Bound==S->Active&&S->Visible==S->Active&&S->NoSample==0&&S->NonFinite==0&&S->ROM==0&&S->GripOver==0;
            UE_LOG(LogTemp,Display,TEXT("RoadDriverAuditPose car=%d family=%d active=%lld bound=%lld unbound=%lld visible=%lld fallback=%lld transitions=%lld no_sample=%lld nonfinite=%lld rom=%lld grip_over=%lld first_bad=%lld reason=%s grip_target_max_cm=%.8f elbow_min=%.3f elbow_max=%.3f wrist_max=%.3f knee_min=%.3f knee_max=%.3f first_bad_roll_deg=%.6f first_bad_reach=%.6f max_rejected_elbow_deg=%.6f worst_rejected_elbow_frame=%lld active_pass=%d"),
                Slot+1,Family,S->Active,S->Bound,S->Unbound,S->Visible,S->Fallback,S->Transitions,S->NoSample,S->NonFinite,S->ROM,S->GripOver,S->FirstBad,*S->Reason,S->MaxGrip,S->Visible?S->MinElbow:-1.,S->MaxElbow,S->MaxWrist,S->Visible?S->MinKnee:-1.,S->MaxKnee,S->FirstRoll,S->FirstReach,S->MaxRejectedElbow,S->WorstRejectedElbowFrame,Pass?1:0);
            UE_LOG(LogTemp,Display,TEXT("RoadDriverAuditSettledBrake car=%d family=%d count=%lld max_brake=%.6f frame=%lld"),Slot+1,Family,S->SettledBrakeSamples,S->SettledBrakeMax,S->SettledBrakeFrame);
            RoadPoseAudit.Remove(this);return;
        }
        ++S->Active;
        const int32 State=!C?0:C->IsVisible()?2:1;
        if(S->Prior>=0&&S->Prior!=State)++S->Transitions;S->Prior=State;
        const auto First=[&](const TCHAR* Reason){if(S->FirstBad<0){S->FirstBad=Frame;S->Reason=Reason;S->FirstRoll=Wheel.GetRotation().Rotator().Roll;S->FirstReach=Shift.Reach;}};
        if(!C){++S->Unbound;First(TEXT("unbound"));return;}
        ++S->Bound;
        const auto* D=DebugPose.Find(this);
        if(!C->IsVisible())
        {
            ++S->Fallback;First(D&&!D->Failure.IsEmpty()?*D->Failure:TEXT("fallback_no_reason"));
            if(D&&(D->Failure==TEXT("elbow_positive")||D->Failure==TEXT("elbow_negative")))
            {
                const double Rejected=LastElbow[D->Failure==TEXT("elbow_positive")?1:0];
                if(FMath::IsFinite(Rejected)&&Rejected>S->MaxRejectedElbow){S->MaxRejectedElbow=Rejected;S->WorstRejectedElbowFrame=Frame;}
            }
            return;
        }
        ++S->Visible;
        if(!D||!D->Failure.IsEmpty()){++S->NoSample;First(TEXT("missing_success_sample"));return;}
        bool Finite=C->BoneSpaceTransforms.Num()==Reference.Num()&&Reference.Num()>0;
        for(const FTransform& T:C->BoneSpaceTransforms)Finite&=!T.ContainsNaN();
        Finite&=FMath::IsFinite(Shift.Reach)&&FMath::IsFinite(Shift.Clutch)&&!Wheel.ContainsNaN();
        bool Range=true,Grip=true;
        for(int32 Side=0;Side<2;++Side)
        {
            Finite&=FMath::IsFinite(LastElbow[Side])&&FMath::IsFinite(LastWrist[Side])&&FMath::IsFinite(LastKnee[Side])&&FMath::IsFinite(LastGripError[Side])&&FMath::IsFinite(D->ReachError[Side])&&FMath::IsFinite(D->Flex[Side])&&FMath::IsFinite(D->Deviation[Side])&&FMath::IsFinite(D->Twist[Side]);
            if(!Finite)continue;
            S->MinElbow=FMath::Min(S->MinElbow,LastElbow[Side]);S->MaxElbow=FMath::Max(S->MaxElbow,LastElbow[Side]);S->MaxWrist=FMath::Max(S->MaxWrist,LastWrist[Side]);
            S->MinKnee=FMath::Min(S->MinKnee,LastKnee[Side]);S->MaxKnee=FMath::Max(S->MaxKnee,LastKnee[Side]);S->MaxGrip=FMath::Max(S->MaxGrip,LastGripError[Side]);
            // Apply already enforces the exact stricter elbow envelope (155
            // only during GR86 calibrated operator hold); this is an extra
            // conservative outer-envelope sanity check, not a relaxed gate.
            Range&=LastElbow[Side]>=14.999&&LastElbow[Side]<=155.001&&LastWrist[Side]>=0.&&LastWrist[Side]<=60.001&&LastKnee[Side]>=19.999&&LastKnee[Side]<=160.001;
            Grip&=LastGripError[Side]>=0.&&LastGripError[Side]<=.30;
        }
        if(!Finite){++S->NonFinite;First(TEXT("nonfinite_success_pose"));}
        if(!Range){++S->ROM;First(TEXT("joint_rom"));}
        if(!Grip){++S->GripOver;First(TEXT("hand_target_error"));}
        // Select a genuinely settled right-foot brake sample from the existing
        // recorded input, not a guessed frame after a brief brake event.
        if(Finite&&Range&&Grip&&D->FootBlend>=.999999&&D->Brake>.05&&D->Gas<=.001)
        {++S->SettledBrakeSamples;if(D->Brake>S->SettledBrakeMax){S->SettledBrakeMax=D->Brake;S->SettledBrakeFrame=Frame;}}
        return;
    }
    if(!C)return;
    FString Line=FString::Printf(TEXT("family=%d car=%d frame=%lld alpha=%.5f pelvis=%s recline=%.2f wheel=%s knob=%s reach=%.5f clutch_est=%.5f failures=%u elbow=%.3f,%.3f wrist=%.3f,%.3f knee=%.3f,%.3f hand_target_err=%.6f,%.6f"),
        Family,Slot+1,Frame,Alpha,*H.ToString(),ReclineDeg,*Wheel.GetLocation().ToString(),*Knob.ToString(),Shift.Reach,Shift.Clutch,Failures,LastElbow[0],LastElbow[1],LastWrist[0],LastWrist[1],LastKnee[0],LastKnee[1],LastGripError[0],LastGripError[1]);
    const auto* D=DebugPose.Find(this);
    Line+=FString::Printf(TEXT(" fallback=%d reason=%s gate=%.3f,%.3f wheel_roll_deg=%.6f"),C->IsVisible()?0:1,D?*D->Failure:TEXT("no_sample"),Shift.Gate.X,Shift.Gate.Y,Wheel.GetRotation().Rotator().Roll);
    if(D)Line+=FString::Printf(TEXT(" load_x=%.6f load_y=%.6f load_z=%.6f inertial_pitch_deg=%.6f brake_input=%.6f gas_input=%.6f foot_blend=%.6f"),D->Load.X,D->Load.Y,D->Load.Z,D->LoadPitch,D->Brake,D->Gas,D->FootBlend);
    if(D)Line+=FString::Printf(TEXT(" reach_err=%.3f,%.3f flex=%.3f,%.3f deviation=%.3f,%.3f pronation=%.3f,%.3f legal_arm_candidates=%d,%d selected_pro=%.3f,%.3f selected_pole=%.3f,%.3f"),D->ReachError[0],D->ReachError[1],D->Flex[0],D->Flex[1],D->Deviation[0],D->Deviation[1],D->Twist[0],D->Twist[1],D->ValidArmCandidates[0],D->ValidArmCandidates[1],D->SelectedPro[0],D->SelectedPro[1],D->SelectedPole[0],D->SelectedPole[1]);
    const auto* Asset=Cast<USkeletalMesh>(C->GetSkinnedAsset());const auto* Data=Asset?Asset->GetResourceForRendering():nullptr;
    // Actual exported arm transforms to reproduce cuff/forearm collisions
    // independently without a second render or guessed loaded torso pose.
    if(C->IsVisible()&&Asset&&!Cabin.IsEmpty())
    {
        const FTransform FrameRef=Cabin[0]->GetComponentTransform(),Component=C->GetComponentTransform();
        Line+=FString::Printf(TEXT(" wheel_rotation=%s"),*Wheel.GetRotation().ToString());
        for(int32 Side=0;Side<2;++Side)
        {
            const int32 Bones[]={Clavicle[Side],Arm[Side][0],Arm[Side][1],Arm[Side][2],Leg[Side][0],Leg[Side][1],Leg[Side][2]};
            for(int32 Bone:Bones)
            {
                const auto Actual=(C->GetBoneTransform(Bone,FTransform::Identity)*Component).GetRelativeTransform(FrameRef);
                Line+=FString::Printf(TEXT(" pose_bone_%s_refP=%s refQ=%s actP=%s actQ=%s"),*Asset->GetRefSkeleton().GetBoneName(Bone).ToString(),*Reference[Bone].GetLocation().ToString(),*Reference[Bone].GetRotation().ToString(),*Actual.GetLocation().ToString(),*Actual.GetRotation().ToString());
            }
        }
    }
    if(C->IsVisible() && FApp::CanEverRender() && Data && !Data->LODRenderData.IsEmpty() && !Cabin.IsEmpty())
    {
        TArray<FFinalSkinVertex> V;C->GetCPUSkinnedVertices(V,0);TArray<uint32> I;Data->LODRenderData[0].MultiSizeIndexContainer.GetIndexBuffer(I);
        TArray<HumanRuntimeQA::FTri> Body,Other;TArray<int32> BodySource;const FTransform Ref=Cabin[0]->GetComponentTransform();const FTransform T=C->GetComponentTransform();
        for(int32 K=0;K+2<I.Num();K+=3)if(I[K]<uint32(V.Num())&&I[K+1]<uint32(V.Num())&&I[K+2]<uint32(V.Num()))
            {BodySource.Add(K);Body.Emplace(Ref.InverseTransformPosition(T.TransformPosition(FVector(V[I[K]].Position))),Ref.InverseTransformPosition(T.TransformPosition(FVector(V[I[K+1]].Position))),Ref.InverseTransformPosition(T.TransformPosition(FVector(V[I[K+2]].Position))));}
        // Explicit, project-local QA snapshot of the *current* rendered skin,
        // in the same car-local frame as RFIT. No solver or guessed gaze.
        // No per-frame allocation on normal gameplay, no Shipping code.
        if(Path.Contains(TEXT(".skin-export-")))
        {
            FString Directory;
            if(!DriverQaOptions::Out().Read(Directory)||Directory.IsEmpty()||Body.IsEmpty())return;
            Directory=FPaths::ConvertRelativePathToFull(Directory);FPaths::NormalizeDirectoryName(Directory);FPaths::CollapseRelativeDirectories(Directory);
            FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT(".."));FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);
            FString Out=FPaths::ConvertRelativePathToFull(Path+TEXT(".bin"));FPaths::NormalizeFilename(Out);FPaths::CollapseRelativeDirectories(Out);
            if(!Out.StartsWith(Directory+TEXT("/"),ESearchCase::IgnoreCase)||!Directory.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase)||FPaths::FileExists(Out))return;
            const auto& LOD=Data->LODRenderData[0];const auto* Skin=LOD.GetSkinWeightVertexBuffer();if(!Skin)return;
            TArray<uint8> VertexGroup;VertexGroup.Init(4,V.Num());
            for(const auto& Section:LOD.RenderSections)
            for(uint32 Vertex=Section.BaseVertexIndex;Vertex<Section.BaseVertexIndex+Section.NumVertices&&Vertex<uint32(V.Num());++Vertex)
            {
                uint32 Best=0;int32 Bone=INDEX_NONE;
                for(uint32 Inf=0;Inf<Skin->GetMaxBoneInfluences();++Inf)
                {
                    const uint32 W=Skin->GetBoneWeight(Vertex,Inf),LocalSkinBone=Skin->GetBoneIndex(Vertex,Inf);
                    if(W>Best&&Section.BoneMap.IsValidIndex(int32(LocalSkinBone))){Best=W;Bone=Section.BoneMap[LocalSkinBone];}
                }
                if(Bone<0)continue;
                const FString Name=Asset->GetRefSkeleton().GetBoneName(Bone).ToString().ToLower();
                VertexGroup[Vertex]=(Name.Contains(TEXT("spine"))||Name==TEXT("pelvis")||Name==TEXT("chest"))?0:
                    (Name==TEXT("head")||Name==TEXT("neck"))?1:
                    (Name.Contains(TEXT("thigh"))||Name.Contains(TEXT("shin"))||Name.Contains(TEXT("foot")))?2:3;
            }
            TArray<int32> Group[5];
            for(int32 J=0;J<Body.Num();++J)
            {
                const int32 K=BodySource[J];const uint8 A=VertexGroup[I[K]],B=VertexGroup[I[K+1]],D0=VertexGroup[I[K+2]];
                Group[A==B||A==D0?A:B==D0?B:4].Add(J);
            }
            // RFIT v1: part20 is ALL exact skin. Parts21..25 partition by
            // majority dominant region (torso/head/legs/arms/mixed), solely
            // for upholstery support analysis; never omit any collision skin.
            FBufferArchive Ar;uint32 Magic=0x54494652u,Version=1;int32 NumParts=6,Family0=Family;Ar<<Magic;Ar<<Version;Ar<<Family0;Ar<<NumParts;
            auto SaveTriangle=[&](const HumanRuntimeQA::FTri& Tri){for(const FVector& P:Tri.V){float X=float(P.X),Y=float(P.Y),Z=float(P.Z);Ar<<X;Ar<<Y;Ar<<Z;}};
            int32 Kind=20,Count=Body.Num();Ar<<Kind;Ar<<Count;for(const auto& Tri:Body)SaveTriangle(Tri);
            for(int32 G=0;G<5;++G){Kind=21+G;Count=Group[G].Num();Ar<<Kind;Ar<<Count;for(int32 J:Group[G])SaveTriangle(Body[J]);}
            const bool Ok=FFileHelper::SaveArrayToFile(Ar,*Out);
            Line+=FString::Printf(TEXT(" skin_export=%d body_tri=%d torso_tri=%d head_tri=%d legs_tri=%d arms_tri=%d mixed_tri=%d bytes=%lld\n"),Ok?1:0,Body.Num(),Group[0].Num(),Group[1].Num(),Group[2].Num(),Group[3].Num(),Group[4].Num(),int64(Ar.Num()));
            FFileHelper::SaveStringToFile(Line,*Path,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);return;
        }
        // Actual foot skin triangles (majority skin influence on foot bone).
        TArray<HumanRuntimeQA::FTri> Boots[2];TArray<int8> BootSide,HandSide;BootSide.Init(-1,V.Num());HandSide.Init(-1,V.Num());
        const auto& LOD0=Data->LODRenderData[0];const auto* Weights0=LOD0.GetSkinWeightVertexBuffer();
        if(Weights0)for(const auto& Section:LOD0.RenderSections)
        for(uint32 Vertex=Section.BaseVertexIndex;Vertex<Section.BaseVertexIndex+Section.NumVertices&&Vertex<uint32(V.Num());++Vertex)
        {
            uint32 Mass0[2]{},HandMass0[2]{},Total0=0;
            for(uint32 Inf=0;Inf<Weights0->GetMaxBoneInfluences();++Inf)
            {
                const uint32 W=Weights0->GetBoneWeight(Vertex,Inf);if(!W)continue;Total0+=W;
                const uint32 LocalBone=Weights0->GetBoneIndex(Vertex,Inf);
                if(!Section.BoneMap.IsValidIndex(int32(LocalBone)))continue;
                for(int32 Side=0;Side<2;++Side)
                {
                    const int32 Bone=Section.BoneMap[LocalBone];
                    if(Bone==Leg[Side][2])Mass0[Side]+=W;
                    bool bHand=Bone==Arm[Side][2];
                    for(int32 Digit=0;Digit<4;++Digit)for(int32 Joint=0;Joint<3;++Joint)bHand|=Bone==Fingers[Side][Digit][Joint];
                    for(int32 Joint=0;Joint<3;++Joint)bHand|=Bone==Thumb[Side][Joint];
                    if(bHand)HandMass0[Side]+=W;
                }
            }
            for(int32 Side=0;Side<2;++Side)if(Total0){if(Mass0[Side]*2>=Total0)BootSide[Vertex]=int8(Side);if(HandMass0[Side]*2>=Total0)HandSide[Vertex]=int8(Side);}
        }
        for(int32 J=0;J+2<I.Num();J+=3)if(I[J]<uint32(V.Num())&&I[J+1]<uint32(V.Num())&&I[J+2]<uint32(V.Num()))
        {
            const int32 Votes0=(BootSide[I[J]]==0)+(BootSide[I[J+1]]==0)+(BootSide[I[J+2]]==0);
            const int32 Votes1=(BootSide[I[J]]==1)+(BootSide[I[J+1]]==1)+(BootSide[I[J+2]]==1);
            if(Votes0>=2||Votes1>=2)Boots[Votes1>=2?1:0].Emplace(Ref.InverseTransformPosition(T.TransformPosition(FVector(V[I[J]].Position))),Ref.InverseTransformPosition(T.TransformPosition(FVector(V[I[J+1]].Position))),Ref.InverseTransformPosition(T.TransformPosition(FVector(V[I[J+2]].Position))));
        }
        int32 All=0,Pairs=0,Tris=0;
        for(int32 K=0;K<Cabin.Num();++K)
        {
            Other=HumanRuntimeQA::ReadProc(Cabin[K],Ref);
            const bool bWheel=Cabin[K]->ComponentHasTag(TEXT("RoadHumanWheel")),bSelector=Cabin[K]->ComponentHasTag(TEXT("RoadHumanSelector"));
            int32 Pedal0=INDEX_NONE;for(int32 J=0;J<3;++J)if(Cabin[K]->ComponentHasTag(FName(*FString::Printf(TEXT("RoadHumanPedal%d"),J))))Pedal0=J;
            if(Pedal0!=INDEX_NONE)
            {
                // Clutch left boot, brake/throttle right boot. Actual boot/pad
                // control contacts are not counted as hard-cabin collisions.
                const auto& Boot=Boots[Pedal0?1:0];const auto Hit=HumanRuntimeQA::Compare(Boot,Other);
                Line+=FString::Printf(TEXT(" pedal%d_boot_tri=%d control_tri=%d gap=%.3f crossings=%d"),Pedal0,Boot.Num(),Other.Num(),HumanRuntimeQA::NearestGap(Boot,Other,0,Other.Num()),Hit.Crossings);
                continue;
            }
            if(bWheel||bSelector)
            {
                // Whole-body contact is independent of the hand contact metric.
                // Keep this explicit Development-only requested-frame QA: a knee
                // or sleeve can intersect a physically correct palm grip.
                const auto Whole=HumanRuntimeQA::Compare(Body,Other);
                Line+=FString::Printf(TEXT(" %s_whole_skin_tri=%d control_tri=%d crossings=%d"),bWheel?TEXT("wheel"):TEXT("selector"),Body.Num(),Other.Num(),Whole.Crossings);
                const auto* Fit=RoadFitV2::Find(Family);if(!Fit)continue;
                const int32 Shifting=Fit->Wheel.Y>0.?0:1;
                for(int32 Side=0;Side<2;++Side)
                {
                    const double Reach=Fit->IsManual()&&Side==Shifting?Shift.Reach:0.;
                    const bool bExpectedContact=(bWheel&&Reach<=.001)||(bSelector&&Reach>=.999);
                    if(bSelector&&Side!=Shifting)continue;
                    const FVector Grip=bSelector?Knob:Wheel.TransformPosition(FQuat(FVector::ForwardVector,(Side?1.:-1.)*FMath::DegreesToRadians(GripStation(*Fit))).RotateVector(FVector(0.,(Side?1.:-1.)*Fit->WheelRadiusCm,0.)));
                    const FBox NearControl(Grip-FVector(8.),Grip+FVector(8.));
                    FBox HandBounds(ForceInit);
                    const auto IncludeBone=[&](int32 Id){HandBounds+=Ref.InverseTransformPosition(T.TransformPosition(C->GetBoneTransform(Id,FTransform::Identity).GetLocation()));};
                    IncludeBone(Arm[Side][2]);for(int32 F=0;F<4;++F)for(int32 J=0;J<3;++J)IncludeBone(Fingers[Side][F][J]);for(int32 J=0;J<3;++J)IncludeBone(Thumb[Side][J]);
                    HandBounds=HandBounds.ExpandBy(1.8);TArray<HumanRuntimeQA::FTri> Glove,Control;
                    for(const auto& Q:Body)if(Q.Box.Intersect(HandBounds)&&Q.Box.Intersect(NearControl))Glove.Add(Q);
                    for(const auto& Q:Other)if(Q.Box.Intersect(NearControl))Control.Add(Q);
                    TArray<FIntPoint> GripHits;const auto GripHit=HumanRuntimeQA::Compare(Glove,Control,&GripHits);
                    double GripSpan=0.;
                    for(const auto& Hit:GripHits)
                    {
                        const auto& SkinTri=Glove[Hit.X];const auto& ControlTri=Control[Hit.Y];
                        const FVector N=(ControlTri.V[1]-ControlTri.V[0]).Cross(ControlTri.V[2]-ControlTri.V[0]).GetSafeNormal();
                        double Lo=1.e9,Hi=-1.e9;for(const auto& P:SkinTri.V){const double SignedDistance=(P-ControlTri.V[0]).Dot(N);Lo=FMath::Min(Lo,SignedDistance);Hi=FMath::Max(Hi,SignedDistance);}
                        if(Lo<0.&&Hi>0.)GripSpan=FMath::Max(GripSpan,FMath::Min(-Lo,Hi));
                    }
                    // Exact majority-hand skin against the complete authored operator.
                    // AABB grip-region metric above remains unchanged for comparison;
                    // separately classify intersections outside the hand itself.
                    TArray<HumanRuntimeQA::FTri> WeightHand,NonHand;
                    TArray<int32> HandIds,NonHandIds;
                    for(int32 Q=0;Q<Body.Num();++Q)
                    {
                        const int32 B=BodySource[Q];
                        const int32 Votes=(HandSide[I[B]]==Side)+(HandSide[I[B+1]]==Side)+(HandSide[I[B+2]]==Side);
                        if(Votes>=2){WeightHand.Add(Body[Q]);HandIds.Add(B/3);}
                        else if(Body[Q].Box.Intersect(HandBounds)){NonHand.Add(Body[Q]);NonHandIds.Add(B/3);}
                    }
                    TArray<FIntPoint> SkinHits,NearbyHits;
                    const auto SkinResult=HumanRuntimeQA::Compare(WeightHand,Other,&SkinHits);
                    const auto NearbyResult=HumanRuntimeQA::Compare(NonHand,Other,&NearbyHits);
                    FString HitIds;
                    for(int32 Hit=0;Hit<FMath::Min(8,SkinHits.Num());++Hit)HitIds+=FString::Printf(TEXT("%d:%d,"),HandIds[SkinHits[Hit].X],SkinHits[Hit].Y);
                    FString NearbyIds;
                    for(int32 Hit=0;Hit<FMath::Min(8,NearbyHits.Num());++Hit)NearbyIds+=FString::Printf(TEXT("%d:%d,"),NonHandIds[NearbyHits[Hit].X],NearbyHits[Hit].Y);
                    Line+=FString::Printf(TEXT(" %s_h%d_exact_skin=%d,%d,%d ids=%s nearby_nonhand=%d,%d ids=%s"),bWheel?TEXT("wheel"):TEXT("knob"),Side,WeightHand.Num(),Other.Num(),SkinResult.Crossings,*HitIds,NonHand.Num(),NearbyResult.Crossings,*NearbyIds);
                    // Preserve the original live UE triangle/weight evidence;
                    // importer triangle ordering is not a GLB source ID.
                    for(int32 Hit=0;Hit<FMath::Min(6,NearbyHits.Num());++Hit)
                    {
                        const auto& Pair=NearbyHits[Hit];const int32 BodyId=NonHandIds[Pair.X],OperatorId=Pair.Y;
                        const auto& A0=NonHand[Pair.X];const auto& B0=Other[OperatorId];
                        Line+=FString::Printf(TEXT(" hit_nonhand_%d_%d=%d:%d"),Side,Hit,BodyId,OperatorId);
                        for(int32 Corner=0;Corner<3;++Corner)
                        {
                            const uint32 VI=I[BodyId*3+Corner];const auto Source=LOD0.StaticVertexBuffers.PositionVertexBuffer.VertexPosition(VI);
                            Line+=FString::Printf(TEXT(" [v=%u actual=%s ref=%s weights="),VI,*A0.V[Corner].ToString(),*FVector(Source).ToString());
                            if(Weights0)for(const auto& Sec:LOD0.RenderSections)if(VI>=Sec.BaseVertexIndex&&VI<Sec.BaseVertexIndex+Sec.NumVertices)
                            {
                                for(uint32 Inf=0;Inf<Weights0->GetMaxBoneInfluences();++Inf)
                                {
                                    const uint32 Wt=Weights0->GetBoneWeight(VI,Inf),LocalBone=Weights0->GetBoneIndex(VI,Inf);
                                    if(Wt&&Sec.BoneMap.IsValidIndex(int32(LocalBone)))Line+=FString::Printf(TEXT("%s:%u,"),*Asset->GetRefSkeleton().GetBoneName(Sec.BoneMap[LocalBone]).ToString(),Wt);
                                }
                                break;
                            }
                            Line+=FString::Printf(TEXT("] control=%s"),*B0.V[Corner].ToString());
                        }
                    }
                    if(!bExpectedContact)continue; // full-surface crossings above also cover reach/release
                    const double Gap=HumanRuntimeQA::NearestGap(Glove,Control,0,Control.Num());
                    Line+=FString::Printf(TEXT(" %s_hand%d_glove_tri=%d control_tri=%d gap=%.4f crossings=%d grip_plane_span=%.4f"),bWheel?TEXT("wheel"):TEXT("knob"),Side,Glove.Num(),Control.Num(),Gap,GripHit.Crossings,GripSpan);
                    // A single closest point can hide a floating palm or fingers buried in
                    // a control. Group actual LOD skin vertices by summed hand-bone
                    // weights. Contact is actual vertex-to-triangle distance, not a target
                    // or proxy radius. This is diagnostic coverage, not force/pressure.
                    int32 Count[6]{},Patch[6]{};double MinGap[6]={-1.,-1.,-1.,-1.,-1.,-1.};
                    const auto& LOD=Data->LODRenderData[0];const auto* Weights=LOD.GetSkinWeightVertexBuffer();
                    const auto GroupForBone=[&](int32 Bone)->int32
                    {
                        if(Bone==Arm[Side][2])return 0;
                        for(int32 Digit=0;Digit<4;++Digit)for(int32 Joint=0;Joint<3;++Joint)
                            if(Bone==Fingers[Side][Digit][Joint])return Digit+1;
                        for(int32 Joint=0;Joint<3;++Joint)if(Bone==Thumb[Side][Joint])return 5;
                        return INDEX_NONE;
                    };
                    if(Weights && !Other.IsEmpty())for(const auto& Section:LOD.RenderSections)
                    for(uint32 Vertex=Section.BaseVertexIndex;Vertex<Section.BaseVertexIndex+Section.NumVertices && Vertex<uint32(V.Num());++Vertex)
                    {
                        uint32 Mass[6]{},Total=0;
                        for(uint32 Inf=0;Inf<Weights->GetMaxBoneInfluences();++Inf)
                        {
                            const uint32 W=Weights->GetBoneWeight(Vertex,Inf);if(!W)continue;Total+=W;
                            const uint32 LocalBone=Weights->GetBoneIndex(Vertex,Inf);
                            if(!Section.BoneMap.IsValidIndex(int32(LocalBone)))continue;
                            const int32 G=GroupForBone(Section.BoneMap[LocalBone]);if(G>=0)Mass[G]+=W;
                        }
                        int32 Group=0;uint32 HandMass=0;
                        for(int32 G=0;G<6;++G){HandMass+=Mass[G];if(Mass[G]>Mass[Group])Group=G;}
                        if(!Total || HandMass*2<Total)continue;
                        const FVector P=Ref.InverseTransformPosition(T.TransformPosition(FVector(V[Vertex].Position)));
                        double BestSquared=1.e10;
                        const FBox PointBox(P,P);
                        for(const auto& Face:Other)
                        {
                            if(HumanRuntimeQA::BoxGapSquared(PointBox,Face.Box)>=BestSquared)continue;
                            BestSquared=FMath::Min(BestSquared,FVector::DistSquared(P,FMath::ClosestPointOnTriangleToPoint(P,Face.V[0],Face.V[1],Face.V[2])));
                        }
                        const double SurfaceGap=FMath::Sqrt(BestSquared);++Count[Group];
                        if(SurfaceGap<=.30)++Patch[Group];
                        if(MinGap[Group]<0.||SurfaceGap<MinGap[Group])MinGap[Group]=SurfaceGap;
                    }
                    const TCHAR* GroupName[]={TEXT("palm"),TEXT("little"),TEXT("ring"),TEXT("middle"),TEXT("index"),TEXT("thumb")};
                    const auto BonePos=[&](int32 Bone){return C->GetBoneTransform(Bone,FTransform::Identity).GetLocation();};
                    const FVector PalmDirection=BonePos(Fingers[Side][2][0])-BonePos(Arm[Side][2]);
                    for(int32 G=0;G<6;++G)
                    {
                        Line+=FString::Printf(TEXT(" %s_h%d_%s_contact=%d,%d,%.3f"),bWheel?TEXT("wheel"):TEXT("knob"),Side,GroupName[G],Count[G],Patch[G],MinGap[G]);
                        if(!G)continue;
                        const int32 J0=G==5?Thumb[Side][0]:Fingers[Side][G-1][0];
                        const int32 J1=G==5?Thumb[Side][1]:Fingers[Side][G-1][1];
                        const int32 J2=G==5?Thumb[Side][2]:Fingers[Side][G-1][2];
                        const FVector Prox=BonePos(J1)-BonePos(J0),MidDigit=BonePos(J2)-BonePos(J1);
                        Line+=FString::Printf(TEXT(" %s_h%d_%s_bend=%.2f,%.2f"),bWheel?TEXT("wheel"):TEXT("knob"),Side,GroupName[G],Angle(PalmDirection,Prox),Angle(Prox,MidDigit));
                    }

                }
                continue;
            }
            TArray<FIntPoint> Hits;
            const auto R=HumanRuntimeQA::Compare(Body,Other,&Hits);double PlaneSpan=0.;FBox BodyHits(ForceInit),CabinHits(ForceInit);
            for(const auto& Hit:Hits){const auto& A=Body[Hit.X];const auto& B=Other[Hit.Y];BodyHits+=A.Box;CabinHits+=B.Box;const FVector N=(B.V[1]-B.V[0]).Cross(B.V[2]-B.V[0]).GetSafeNormal();double Lo=1.e9,Hi=-1.e9;for(const auto& P:A.V){const double SignedDistance=(P-B.V[0]).Dot(N);Lo=FMath::Min(Lo,SignedDistance);Hi=FMath::Max(Hi,SignedDistance);}if(Lo<0.&&Hi>0.)PlaneSpan=FMath::Max(PlaneSpan,FMath::Min(-Lo,Hi));}
            const TCHAR* Name=K==0?TEXT("shell"):K==1?TEXT("trim"):K==2?TEXT("glass"):(Cabin[K]->ComponentHasTag(TEXT("RoadHumanTrim"))||Cabin[K]->ComponentHasTag(TEXT("RoadTrimOriginal")))?TEXT("trim_delta"):Cabin[K]->ComponentHasTag(TEXT("RoadHumanFootrest"))?TEXT("footrest"):Cabin[K]->ComponentHasTag(TEXT("RoadHumanReadout"))?TEXT("readout"):TEXT("seat");
            Line+=FString::Printf(TEXT(" %s_%d_tri=%d crossings_%d=%d local_plane_span_%d=%.4f"),Name,K,R.OtherTriangles,K,R.Crossings,K,PlaneSpan);
            if(!Hits.IsEmpty())Line+=FString::Printf(TEXT(" hit_body_min_%d=%s hit_body_max_%d=%s hit_cabin_min_%d=%s hit_cabin_max_%d=%s"),K,*BodyHits.Min.ToString(),K,*BodyHits.Max.ToString(),K,*CabinHits.Min.ToString(),K,*CabinHits.Max.ToString());
            // Development-only actual hit evidence for hard shell/trim/glass.
            // Six distinct cabin faces max per component, not blanket skin dumps.
            if((K<=2||Cabin[K]->ComponentHasTag(TEXT("RoadHumanTrim"))||Cabin[K]->ComponentHasTag(TEXT("RoadTrimOriginal"))||Cabin[K]->ComponentHasTag(TEXT("RoadHumanReadout"))) && !Hits.IsEmpty())
            {
                TSet<int32> ReportedFaces;int32 Sample=0;
                for(const auto& Pair:Hits)
                {
                    if(ReportedFaces.Contains(Pair.Y))continue;
                    ReportedFaces.Add(Pair.Y);const int32 BodyId=BodySource[Pair.X]/3,HardId=Pair.Y;
                    const auto& A0=Body[Pair.X];const auto& B0=Other[HardId];
                    Line+=FString::Printf(TEXT(" hit_hard_%d_%d=%d:%d"),K,Sample++,BodyId,HardId);
                    for(int32 Corner=0;Corner<3;++Corner)
                    {
                        const uint32 VI=I[BodyId*3+Corner];const auto Source=LOD0.StaticVertexBuffers.PositionVertexBuffer.VertexPosition(VI);
                        Line+=FString::Printf(TEXT(" [v=%u actual=%s ref=%s weights="),VI,*A0.V[Corner].ToString(),*FVector(Source).ToString());
                        if(Weights0)for(const auto& Sec:LOD0.RenderSections)if(VI>=Sec.BaseVertexIndex&&VI<Sec.BaseVertexIndex+Sec.NumVertices)
                        {
                            for(uint32 Inf=0;Inf<Weights0->GetMaxBoneInfluences();++Inf)
                            {
                                const uint32 Wt=Weights0->GetBoneWeight(VI,Inf),LocalBone=Weights0->GetBoneIndex(VI,Inf);
                                if(Wt&&Sec.BoneMap.IsValidIndex(int32(LocalBone)))Line+=FString::Printf(TEXT("%s:%u,"),*Asset->GetRefSkeleton().GetBoneName(Sec.BoneMap[LocalBone]).ToString(),Wt);
                            }
                            break;
                        }
                        Line+=FString::Printf(TEXT("] control=%s"),*B0.V[Corner].ToString());
                    }
                    if(Sample>=6)break;
                }
            }
            All+=R.Crossings;Pairs+=R.Pairs;Tris+=R.OtherTriangles;
        }
        if(Path.EndsWith(TEXT(".batch")))
        {
            // One actual neutral car sample, not all motion frames. Seat
            // assembly / hard cabin contacts are separate from body contacts.
            TArray<HumanRuntimeQA::FTri> Chair,Hard;
            for(auto* Part:Cabin)if(Part)
            {
                if(Part->ComponentHasTag(TEXT("RoadHumanSeat"))||Part->ComponentHasTag(TEXT("RoadSeatOriginal0"))||Part->ComponentHasTag(TEXT("RoadSeatOriginal1")))Chair.Append(HumanRuntimeQA::ReadProc(Part,Ref));
                else if(!Part->ComponentHasTag(TEXT("RoadHumanWheel"))&&!Part->ComponentHasTag(TEXT("RoadHumanSelector"))&&!Part->ComponentHasTag(TEXT("RoadHumanPedal0"))&&!Part->ComponentHasTag(TEXT("RoadHumanPedal1"))&&!Part->ComponentHasTag(TEXT("RoadHumanPedal2")))Hard.Append(HumanRuntimeQA::ReadProc(Part,Ref));
            }
            TArray<FIntPoint> Hits;const auto R=HumanRuntimeQA::Compare(Chair,Hard,&Hits);
            double Span=0.;FBox Aabb(ForceInit);
            for(const auto& Hit:Hits)
            {
                const auto& A=Chair[Hit.X];const auto& B=Hard[Hit.Y];Aabb+=A.Box;
                const FVector N=(B.V[1]-B.V[0]).Cross(B.V[2]-B.V[0]).GetSafeNormal();
                double Lo=1.e9,Hi=-1.e9;for(const auto& P:A.V){const double SignedDistance=(P-B.V[0]).Dot(N);Lo=FMath::Min(Lo,SignedDistance);Hi=FMath::Max(Hi,SignedDistance);}
                if(Lo<0.&&Hi>0.)Span=FMath::Max(Span,FMath::Min(-Lo,Hi));
            }
            Line+=FString::Printf(TEXT(" chair_hard_cover=%d,%d chair_hard_crossings=%d chair_hard_plane_span=%.3f"),Chair.Num(),Hard.Num(),R.Crossings,Span);
            if(!Hits.IsEmpty())Line+=FString::Printf(TEXT(" chair_hard_aabb_min=%s chair_hard_aabb_max=%s"),*Aabb.Min.ToString(),*Aabb.Max.ToString());
        }
        // Local signed plane span is not a closed-solid penetration distance;
        // keep the component classification and don't call upholstery contact safe.
        Line+=FString::Printf(TEXT(" body_tri=%d cabin_tri=%d pairs=%d crossings=%d geometry_coverage=%d"),Body.Num(),Tris,Pairs,All,Body.Num()>0&&Tris>0?1:0);
    }
    else if(C->IsVisible())Line+=TEXT(" geometry_coverage=0 skin_mesh_unavailable");
    Line+=TEXT("\n");FFileHelper::SaveStringToFile(Line,*Path,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
}
#endif
