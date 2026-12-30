#include "HumanDriverV2.h"
#include "AthleteKinematics.h"
#include "Components/PoseableMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "GameFramework/Actor.h"

#if !UE_BUILD_SHIPPING
namespace
{
    struct FWristReadback { double Values[8]={}; };
    // Development only; actual pose output per bound driver, not production state.
    TMap<const FHumanDriverV2*,FWristReadback> WristReadback;
}
void ReadHumanDriverWristQA(const FHumanDriverV2& Driver,double (&Out)[8])
{
    FMemory::Memzero(Out,sizeof(Out));
    if(const auto* Sample=WristReadback.Find(&Driver))FMemory::Memcpy(Out,Sample->Values,sizeof(Out));
}
#endif

namespace
{
    // All 50 authored joints, taken from deterministic v9 export summary.
    struct FExpectedJoint {const TCHAR* Name;const TCHAR* Parent;FVector At;};
    const FExpectedJoint ExpectedJoints[]={
    {TEXT("pelvis"),nullptr,FVector(0.0000,0.0000,0.0000)},
    {TEXT("spine_lower"),TEXT("pelvis"),FVector(-4.3129,0.0000,11.8495)},
    {TEXT("spine_upper"),TEXT("spine_lower"),FVector(-9.2893,0.0000,25.5221)},
    {TEXT("chest"),TEXT("spine_upper"),FVector(-14.2657,0.0000,39.1946)},
    {TEXT("neck"),TEXT("chest"),FVector(-16.5880,0.0000,45.5751)},
    {TEXT("head"),TEXT("neck"),FVector(-18.3880,0.0000,53.3751)},
    {TEXT("clavicle_L"),TEXT("chest"),FVector(-16.5880,0.0000,45.5751)},
    {TEXT("upperarm_L"),TEXT("clavicle_L"),FVector(-16.5880,-21.0850,45.5751)},
    {TEXT("forearm_L"),TEXT("upperarm_L"),FVector(10.6893,-17.2008,25.8248)},
    {TEXT("hand_L"),TEXT("forearm_L"),FVector(25.7583,-15.8211,48.4271)},
    {TEXT("thigh_L"),TEXT("pelvis"),FVector(0.0000,-9.0000,0.0000)},
    {TEXT("shin_L"),TEXT("thigh_L"),FVector(38.2291,-13.5522,20.2500)},
    {TEXT("foot_L"),TEXT("shin_L"),FVector(61.0000,-9.5000,-16.0000)},
    {TEXT("finger_0_1_L"),TEXT("hand_L"),FVector(36.7685,-16.2221,54.0401)},
    {TEXT("finger_0_2_L"),TEXT("finger_0_1_L"),FVector(37.5096,-14.1391,52.5282)},
    {TEXT("finger_0_3_L"),TEXT("finger_0_2_L"),FVector(38.6715,-12.8214,52.5282)},
    {TEXT("finger_1_1_L"),TEXT("hand_L"),FVector(35.3842,-15.6611,55.3701)},
    {TEXT("finger_1_2_L"),TEXT("finger_1_1_L"),FVector(38.2993,-14.2351,54.8782)},
    {TEXT("finger_1_3_L"),TEXT("finger_1_2_L"),FVector(39.6322,-12.4074,54.8782)},
    {TEXT("finger_2_1_L"),TEXT("hand_L"),FVector(34.0000,-15.1000,56.7002)},
    {TEXT("finger_2_2_L"),TEXT("finger_2_1_L"),FVector(37.7293,-14.3884,56.7282)},
    {TEXT("finger_2_3_L"),TEXT("finger_2_2_L"),FVector(39.8005,-13.3772,56.7282)},
    {TEXT("finger_3_1_L"),TEXT("hand_L"),FVector(32.6158,-14.5389,58.0303)},
    {TEXT("finger_3_2_L"),TEXT("finger_3_1_L"),FVector(36.1031,-12.6717,58.3282)},
    {TEXT("finger_3_3_L"),TEXT("finger_3_2_L"),FVector(38.0206,-13.8011,58.3282)},
    {TEXT("thumb_1_L"),TEXT("hand_L"),FVector(29.0998,-14.6760,55.1808)},
    {TEXT("thumb_2_L"),TEXT("thumb_1_L"),FVector(32.8000,-13.2000,55.8282)},
    {TEXT("thumb_3_L"),TEXT("thumb_2_L"),FVector(34.8000,-11.2000,56.4282)},
    {TEXT("clavicle_R"),TEXT("chest"),FVector(-16.5880,0.0000,45.5751)},
    {TEXT("upperarm_R"),TEXT("clavicle_R"),FVector(-16.5880,21.0850,45.5751)},
    {TEXT("forearm_R"),TEXT("upperarm_R"),FVector(10.6893,17.2008,25.8248)},
    {TEXT("hand_R"),TEXT("forearm_R"),FVector(25.7583,15.8211,48.4271)},
    {TEXT("thigh_R"),TEXT("pelvis"),FVector(0.0000,9.0000,0.0000)},
    {TEXT("shin_R"),TEXT("thigh_R"),FVector(38.2291,13.5522,20.2500)},
    {TEXT("foot_R"),TEXT("shin_R"),FVector(61.0000,9.5000,-16.0000)},
    {TEXT("finger_0_1_R"),TEXT("hand_R"),FVector(36.7685,16.2221,54.0401)},
    {TEXT("finger_0_2_R"),TEXT("finger_0_1_R"),FVector(37.5096,14.1391,52.5282)},
    {TEXT("finger_0_3_R"),TEXT("finger_0_2_R"),FVector(38.6715,12.8214,52.5282)},
    {TEXT("finger_1_1_R"),TEXT("hand_R"),FVector(35.3842,15.6611,55.3701)},
    {TEXT("finger_1_2_R"),TEXT("finger_1_1_R"),FVector(38.2993,14.2351,54.8782)},
    {TEXT("finger_1_3_R"),TEXT("finger_1_2_R"),FVector(39.6322,12.4074,54.8782)},
    {TEXT("finger_2_1_R"),TEXT("hand_R"),FVector(34.0000,15.1000,56.7002)},
    {TEXT("finger_2_2_R"),TEXT("finger_2_1_R"),FVector(37.7293,14.3884,56.7282)},
    {TEXT("finger_2_3_R"),TEXT("finger_2_2_R"),FVector(39.8005,13.3772,56.7282)},
    {TEXT("finger_3_1_R"),TEXT("hand_R"),FVector(32.6158,14.5389,58.0303)},
    {TEXT("finger_3_2_R"),TEXT("finger_3_1_R"),FVector(36.1031,12.6717,58.3282)},
    {TEXT("finger_3_3_R"),TEXT("finger_3_2_R"),FVector(38.0206,13.8011,58.3282)},
    {TEXT("thumb_1_R"),TEXT("hand_R"),FVector(29.0998,14.6760,55.1808)},
    {TEXT("thumb_2_R"),TEXT("thumb_1_R"),FVector(32.8000,13.2000,55.8282)},
    {TEXT("thumb_3_R"),TEXT("thumb_2_R"),FVector(34.8000,11.2000,56.4282)},
    };
    constexpr double CrownRings[][4]={{-13.9,7.3,8.9,1.2},{-12.5,10.1,12.4,2.4},
        {-10.1,11.6,14.5,2.6},{-6.9,12.2,14.7,1.6},{-2.7,12.4,14.3,.4},
        {1.8,12.3,14.3,-.2},{5.9,11.4,13.7,-.2},{9.6,9.3,11.5,-.8},
        {12.5,6.1,8.1,-1.8},{14.4,.9,1.3,-3.0}};
    #include "HumanDriverSeatSamples.inl"
    #include "HumanDriverSeatWeights.inl"
    #include "HumanDriverFootCurve.inl"
    static_assert(UE_ARRAY_COUNT(SeatContactSamples)==UE_ARRAY_COUNT(SeatUpperWeights));
    #include "GT3RidgeMesaV17Helpers.inl"
#if !UE_BUILD_SHIPPING
    #include "GT3RidgeMesaAdjustedPaddleCandidate.inl"
    #include "GT3FlareAdjustedPaddleCandidate.inl"
    #include "GT3RidgeMesaAdjustedPaddleFK.inl"
    #include "GT3FlareV17Helpers.inl"
#endif
    const FVector ReferenceHeadCentre(-24.11242,0.,66.24833);
    bool Finite(const FVector& P) {return !P.ContainsNaN();}
    double AngleDeg(const FVector& A,const FVector& B)
    {
        if(A.IsNearlyZero() || B.IsNearlyZero())return 1000.;
        return FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(FVector::DotProduct(A.GetSafeNormal(),B.GetSafeNormal()),-1.,1.)));
    }
    FTransform Aim(const FTransform& Rest,const FVector& RestEnd,const FVector& Start,const FVector& End)
    {
        const auto Rotation=FQuat::FindBetweenVectors(RestEnd-Rest.GetLocation(),End-Start);
        return FTransform(Rotation*Rest.GetRotation(),Start,Rest.GetScale3D());
    }
}

bool FHumanDriverV2::Bind(UStaticMeshComponent* Parent,USkeletalMesh* Asset,const FVector& InPelvis,int32 InCalibratedStyle)
{
#if UE_BUILD_SHIPPING
    if(InCalibratedStyle!=INDEX_NONE)return false;
#else
    if(InCalibratedStyle!=INDEX_NONE&&InCalibratedStyle!=1&&InCalibratedStyle!=2&&InCalibratedStyle!=3)return false;
    const bool bCalibrated=InCalibratedStyle!=INDEX_NONE;
#endif
    if(!Parent || !Asset || !Finite(InPelvis)) return false;
    const auto& S=Asset->GetRefSkeleton();
    const int32 N=S.GetNum();
    constexpr int32 Authored=UE_ARRAY_COUNT(ExpectedJoints);
    if(N!=Authored && N!=Authored+1) return false; // optional import root only
    RefLocal=S.GetRefBonePose();if(RefLocal.Num()!=N)return false;
    RefComponent.SetNum(N);Parents.SetNum(N);Bones.Reset();
    for(int32 I=0;I<N;++I)
    {
        Parents[I]=S.GetParentIndex(I);
        if(Parents[I]>=I || (I>0 && Parents[I]<0) || RefLocal[I].ContainsNaN() || !RefLocal[I].GetRotation().IsNormalized())return false;
        const FName Name=S.GetBoneName(I);
        if(Bones.Contains(Name))return false;
        Bones.Add(Name,I);
        RefComponent[I]=Parents[I]==INDEX_NONE?RefLocal[I]:RefLocal[I]*RefComponent[Parents[I]];
        if(RefComponent[I].ContainsNaN() || !RefComponent[I].GetScale3D().Equals(FVector::OneVector,.01))return false;
    }
    // Every reference joint and real parent chain must agree with the authored
    // measured export; checking just shoulders/feet can accept a broken rig.
#if !UE_BUILD_SHIPPING
    auto V17Reference=[&](const FExpectedJoint& E)->const FGT3GripReference*
    {
        if(bCalibrated)for(const auto& J:GT3GripRefV17)if(FCString::Strcmp(J.Name,E.Name)==0)return &J;
        return nullptr;
    };
    auto ExpectedPhysical=[&](const FExpectedJoint& E)
    {if(const auto* J=V17Reference(E))return J->Position;return E.At*FVector(1.,-1.,1.);};
#endif
    for(const auto& E:ExpectedJoints)
    {
        const int32* Id=Bones.Find(FName(E.Name));
#if !UE_BUILD_SHIPPING
        const auto* V17=V17Reference(E);
        if(V17&&(!E.Parent||FCString::Strcmp(V17->Parent,E.Parent)!=0))return false;
        if(!Id||FVector::Distance(RefComponent[*Id].GetLocation(),ExpectedPhysical(E))>(V17?.03:.30))return false;
#else
        if(!Id || FVector::Distance(RefComponent[*Id].GetLocation(),E.At*FVector(1.,-1.,1.))>.30)return false;
#endif
        if(E.Parent)
        {
            const int32* P=Bones.Find(FName(E.Parent));
            if(!P || Parents[*Id]!=*P)return false;
            const FExpectedJoint* Prior=nullptr;
            for(const auto& Candidate:ExpectedJoints)
                if(FCString::Strcmp(Candidate.Name,E.Parent)==0){Prior=&Candidate;break;}
#if !UE_BUILD_SHIPPING
            if(bCalibrated)
            {
                if(!Prior||FMath::Abs(FVector::Distance(RefComponent[*Id].GetLocation(),RefComponent[*P].GetLocation())
                    -FVector::Distance(ExpectedPhysical(E),ExpectedPhysical(*Prior)))>(V17?.03:.30))return false;
            }
            else
#endif
            if(!Prior || FMath::Abs(FVector::Distance(RefComponent[*Id].GetLocation(),RefComponent[*P].GetLocation())
                -FVector::Distance(E.At,Prior->At))>.30)return false;
        }
        else if((N==Authored && Parents[*Id]!=INDEX_NONE) || (N==Authored+1 && (Parents[*Id]!=0 || *Id==0)))return false;
    }
    PelvisBone=Bones.FindChecked(FName(TEXT("pelvis")));HeadBone=Bones.FindChecked(FName(TEXT("head")));
    SpineLowerBone=Bones.FindChecked(FName(TEXT("spine_lower")));NeckBone=Bones.FindChecked(FName(TEXT("neck")));
    // Physical side0 is UE -Y, corresponding to mirrored authored R.
    for(int32 Side=0;Side<2;++Side)
    {
        const auto Get=[&](const TCHAR* S){return Bones.FindChecked(FName(*FString::Printf(TEXT("%s_%s"),S,Side?TEXT("L"):TEXT("R"))));};
        UpperBone[Side]=Get(TEXT("upperarm"));ForearmBone[Side]=Get(TEXT("forearm"));HandBone[Side]=Get(TEXT("hand"));
        ThighBone[Side]=Get(TEXT("thigh"));ShinBone[Side]=Get(TEXT("shin"));FootBone[Side]=Get(TEXT("foot"));
        for(int32 Finger=0;Finger<2;++Finger)
            PaddleDistal[Side][Finger]=Bones.FindChecked(FName(*FString::Printf(TEXT("finger_%d_3_%s"),Finger+2,Side?TEXT("L"):TEXT("R"))));
    }
#if !UE_BUILD_SHIPPING
    if(bCalibrated)
    {
        static_assert(UE_ARRAY_COUNT(GT3GripRefV17)==32);
        for(int32 Side=0;Side<2;++Side)
        {
            if(!GT3Grip(InCalibratedStyle,Side))return false;
            for(int32 J=0;J<16;++J)
            {
                const auto* Id=Bones.Find(FName(GT3GripRefV17[16*Side+J].Name));
                if(!Id)return false;
                CalibratedGripBoneIds[Side][J]=*Id;
            }
            if(CalibratedGripBoneIds[Side][0]!=HandBone[Side])return false;
        }
    }
#endif
    PoseScratch.SetNum(N);LocalScratch.SetNum(N);OverrideScratch.SetNum(N);
    CrownOffsets.Reset(UE_ARRAY_COUNT(CrownRings)*48);
    const FVector Neck=RefComponent[HeadBone].GetLocation();
    for(const auto& R:CrownRings)
        for(int32 K=0;K<48;++K)
        {
            const double A=K*PI/24.,Cos=FMath::Cos(A);
            CrownOffsets.Add(ReferenceHeadCentre-Neck+FVector(R[3]+R[2]*Cos*(Cos>0.?1.04:.93),R[1]*FMath::Sin(A),R[0]));
        }
    auto* Owner=Parent->GetOwner();
    auto* C=NewObject<UPoseableMeshComponent>(Owner);Owner->AddInstanceComponent(C);
    C->SetupAttachment(Parent);C->SetRelativeLocation(InPelvis);C->SetSkinnedAssetAndUpdate(Asset);
    C->SetCollisionEnabled(ECollisionEnabled::NoCollision);C->SetGenerateOverlapEvents(false);
    C->SetCastShadow(false);C->RegisterComponent();
    if(C->BoneSpaceTransforms.Num()!=N){C->DestroyComponent();return false;}
    Mesh=C;Pelvis=InPelvis;CalibratedStyle=InCalibratedStyle;return true;
}

bool FHumanDriverV2::Apply(const FVector& Wheel,const FQuat& Turn,const FVector& BodyShift,const FQuat& Lean,
                           const FQuat& Look,const FVector& HeadShift,const FVector* PedalPivot,const FQuat* Press,int32 ShiftSide,double ShiftPull,
                           bool bArticulated,const FQuat& NeckFlex,double AdjustedPaddleApproach)
{
    auto* C=Mesh.Get();if(!C) return false;
#if !UE_BUILD_SHIPPING
    const bool bCalibrated=CalibratedStyle!=INDEX_NONE;
    const FGT3GripPose* CalibratedGrip[2]={nullptr,nullptr};
    FGT3GripPose AdjustedGrip[2];
    const FVector TurnRight=Turn.RotateVector(FVector::RightVector);
    const double SignedWheel=FMath::RadiansToDegrees(FMath::Atan2(TurnRight.Z,TurnRight.Y));
    FQuat HeadBias=FQuat::Identity;
    bCalibratedPaddleUnsupported=false;
    if(bCalibrated)
    {
        if(!bArticulated)return false;
        // Flare is still an explicit diagnostic in the measured signed domain;
        // unsupported steering must not be silently clamped or presented as valid.
        if(CalibratedStyle==1)
        {
            const FVector Axis=FVector(1.,0.,-.32).GetSafeNormal();
            const FVector VectorPart(Turn.X,Turn.Y,Turn.Z);
            const double Along=VectorPart.Dot(Axis);
            if((VectorPart-Axis*Along).SizeSquared()>1.e-12)return false;
            const double TrueWheel=FMath::UnwindDegrees(FMath::RadiansToDegrees(2.*FMath::Atan2(Along,Turn.W)));
            if(TrueWheel< -51.220902714302234-.05||TrueWheel>53.+.05)return false;
            // The negative endpoint preserves the known V17 garment bridge
            // counterexample for Development QA; this is not a product-fit gate.
        }
        for(int32 Side=0;Side<2;++Side){CalibratedGrip[Side]=GT3Grip(CalibratedStyle,Side);if(!CalibratedGrip[Side])return false;}
        // Explicit observed-age cue, never legacy Curl and never an anticipated gear change.
        if(ShiftSide>=0&&ShiftSide<2)
        {
            if(!GT3AdjustedPaddleGrip(*CalibratedGrip[ShiftSide],AdjustedGrip[ShiftSide],
                                     ShiftPull,AdjustedPaddleApproach))
            {bCalibratedPaddleUnsupported=true;return false;}
            CalibratedGrip[ShiftSide]=&AdjustedGrip[ShiftSide];
        }
        if(CalibratedStyle==3&&SignedWheel<0.)
        {
            const double T=FMath::Clamp(-SignedWheel/50.802454742778,0.,1.);
            HeadBias=FQuat(FVector::ForwardVector,-FMath::DegreesToRadians(T*T*(3.-2.*T)));
        }
    }
#endif
    auto& Pose=PoseScratch;Pose=RefComponent;
    auto& Override=OverrideScratch;FMemory::Memzero(Override.GetData(),Override.Num());
    const auto At=[&](int32 I){return RefComponent[I].GetLocation();};
    const auto Set=[&](int32 I,const FTransform& Value){Pose[I]=Value;Override[I]=true;};
    const FVector W=Wheel-Pelvis;
    // The existing motion curves drive the root/chest and gaze. All positions
    // are recomputed from absolute reference transforms, not the prior pose.
    const FVector RequestedShift=BodyShift.GetClampedToMaxSize(1.6);
    // A belted adult cannot retain the old miniature's full torso lean at
    // extreme steering: reduce the requested motion only as the joint reach
    // demands, never relocate the wheel, stretch limbs or move contact targets.
    const double ReachMax=FMath::Sqrt(33.9*33.9+27.2*27.2-2.*33.9*27.2*FMath::Cos(FMath::DegreesToRadians(150.)));
    const int32 Head=HeadBone;
    const FVector Neck=RefComponent[Head].GetLocation(),HeadCentre=ReferenceHeadCentre;
    const FVector SpinePivot=At(SpineLowerBone),NeckBase=At(NeckBone);
    FRotator RequestedGaze=Look.Rotator();RequestedGaze.Yaw=FMath::Clamp(RequestedGaze.Yaw,-30.,30.);
    RequestedGaze.Pitch=FMath::Clamp(RequestedGaze.Pitch-HeadShift.X*.2,-5.,5.);
    RequestedGaze.Roll=FMath::Clamp(RequestedGaze.Roll,-6.,6.);
    FQuat SafeGaze=RequestedGaze.Quaternion();
#if !UE_BUILD_SHIPPING
    if(bCalibrated)SafeGaze=(HeadBias*SafeGaze).GetNormalized();
#endif
    const auto ClearsUpperCage=[&](const FVector& Point,const FQuat& Rotation)
    {
#if !UE_BUILD_SHIPPING
        if(bCalibrated)return CalibratedStyle==1?GT3FlareHeadClear(Pelvis+Point,Rotation):GT3V17CageClear(CalibratedStyle,Pelvis+Point,Rotation);
#endif
        // Source cage cross-section: longitudinal rail across the occupied
        // helmet X envelope has a measured underside at 115.861 cm. A bound
        // from the exact authored helmet rings keeps every crown point below
        // 115.30cm, with room for skin/import numerical error. Not a collision
        // response, no cage relocation and no arbitrary fore/side branch.
        const FVector Up=Rotation.UnrotateVector(FVector::UpVector);
        bool bBelow=true;
        for(const auto& R:CrownRings)
        {
            const FVector Mid=HeadCentre-Neck+FVector(R[3],0,R[0]);
            const double Top=Pelvis.Z+Point.Z+FVector::DotProduct(Up,Mid)
                +FMath::Sqrt(FMath::Square(Up.X*R[2]*1.04)+FMath::Square(Up.Y*R[1]));
            if(Top>115.30)bBelow=false;
        }
        if(bBelow)return true;
        // Do not freeze a restrained adult just because the crown is high:
        // only the measured occupied right-upper rail envelope matters. For
        // close cases, bound each real 48-sided shell quad against this cage
        // box. The expanded box includes the source tube plus >.3cm margin.
        const FBox Rail(FVector(-95.,-39.70,115.30),FVector(-25.,-35.15,119.80));
        FVector Previous[48];FBox PreviousBounds(ForceInit);bool bPrevious=false;
        for(int32 R=0;R<UE_ARRAY_COUNT(CrownRings);++R)
        {
            FVector Current[48];FBox CurrentBounds(ForceInit);
            for(int32 K=0;K<48;++K)
            {
                Current[K]=Pelvis+Point+Rotation.RotateVector(CrownOffsets[R*48+K]);CurrentBounds+=Current[K];
            }
            if(bPrevious)
            {
                const FBox Strip=PreviousBounds+CurrentBounds;
                if(Strip.Intersect(Rail))
                    for(int32 K=0;K<48;++K)
                    {
                        const int32 J=(K+1)%48;
                        FBox Quad(ForceInit);Quad+=Previous[K];Quad+=Previous[J];Quad+=Current[K];Quad+=Current[J];
                        if(Quad.Intersect(Rail))return false;
                    }
            }
            for(int32 K=0;K<48;++K)Previous[K]=Current[K];PreviousBounds=CurrentBounds;bPrevious=true;
        }
        return true;
    };
    FVector Shift=RequestedShift;FQuat BodyLean=Lean;FQuat SafeNeckFlex=NeckFlex;
#if !UE_BUILD_SHIPPING
    if(bCalibrated)SafeNeckFlex=(HeadBias*SafeNeckFlex).GetNormalized();
#endif
    const auto UpperPoint=[&](const FVector& P){return bArticulated?SpinePivot+BodyLean.RotateVector(P-SpinePivot):Shift+BodyLean.RotateVector(P);};
    const auto HeadPointAt=[&](){return bArticulated?UpperPoint(NeckBase)+SafeNeckFlex.RotateVector(BodyLean.RotateVector(Neck-NeckBase)):UpperPoint(Neck);};
    FVector Wrists[2];for(int32 I=0;I<2;++I)
    {
#if !UE_BUILD_SHIPPING
        if(bCalibrated){Wrists[I]=W+Turn.RotateVector(CalibratedGrip[I]->Joint[0].Position);continue;}
#endif
        Wrists[I]=W+Turn.RotateVector(At(HandBone[I])-W);
    }
    int32 FitReason=INDEX_NONE;
    const FRotator RequestedLean=Lean.Rotator();
    const FQuat SeatPitch(FVector::RightVector,-FMath::DegreesToRadians(20.));
    const auto Fits=[&](double ForeScale,double LateralScale,bool bMayReduceGaze)
    {
        FitReason=INDEX_NONE;SafeGaze=RequestedGaze.Quaternion();SafeNeckFlex=NeckFlex;
#if !UE_BUILD_SHIPPING
        if(bCalibrated){SafeGaze=(HeadBias*SafeGaze).GetNormalized();SafeNeckFlex=(HeadBias*SafeNeckFlex).GetNormalized();}
#endif
        Shift=FVector(RequestedShift.X*ForeScale,RequestedShift.Y*LateralScale,RequestedShift.Z*FMath::Min(ForeScale,LateralScale));
        BodyLean=FMath::IsNearlyEqual(ForeScale,LateralScale)?FQuat::Slerp(FQuat::Identity,Lean,ForeScale).GetNormalized():
            FRotator(RequestedLean.Pitch*ForeScale,RequestedLean.Yaw*LateralScale,RequestedLean.Roll*LateralScale).Quaternion();
        for(int32 I=0;I<2;++I)
        {
            const FVector Shoulder=UpperPoint(At(UpperBone[I]));
            if(FVector::Distance(Shoulder,Wrists[I])>ReachMax){FitReason=0;return false;}
#if !UE_BUILD_SHIPPING
            if(bCalibrated)
            {
                const double Sign=I?1.:-1.;
                const auto A=RaceAnatomy::Arm(Shoulder,Wrists[I],FVector(-.42,Sign*(CalibratedStyle==1?.1:GT3V17Pole(CalibratedStyle,I,SignedWheel)),-1.),33.9,27.2);
                const int32 MCP=CalibratedGripBoneIds[I][7]; // finger_2_1
                const FVector U=Turn.RotateVector(CalibratedGrip[I]->Joint[0].Delta.RotateVector((At(MCP)-At(HandBone[I])).GetSafeNormal()));
                const FVector F=Wrists[I]-A.Joint;
                const double Elbow=AngleDeg(A.Root-A.Joint,F),Wrist=AngleDeg(F,U);
                if(FVector::Distance(A.Root,Shoulder)>.30||Elbow<15.||Elbow>150.||Wrist>60.){FitReason=0;return false;}
            }
#endif
        }
        // Sample the actual rear cloth vertices, not the artificial panel grid.
        // 0.1 cm allowed at these measured points reserves 0.2 cm for skinning
        // interpolation; the actual CPU-skinned contact gate remains 0.3 cm.
#if !UE_BUILD_SHIPPING
        if(CalibratedStyle==1)
        {
            // Exact V17 pure pelvis/spine weighted rest vertices close to
            // this Flare support. No inherited 20deg seat rotation.
            for(const auto& Sample:GT3FlareBackSamples)
            {
                const FVector P0=Sample.Rest.Decode();
                if(GT3FlareBackCross(Pelvis+FMath::Lerp(P0,UpperPoint(P0),Sample.UpperWeight))){FitReason=1;return false;}
            }
        }
        else
#endif
        for(int32 Sample=0;Sample<UE_ARRAY_COUNT(SeatContactSamples);++Sample)
        {
            const FVector Rest=SeatContactSamples[Sample];
            const FVector Original=SeatPitch.RotateVector(Rest);
#if !UE_BUILD_SHIPPING
            if(bCalibrated)
            {
                const FVector SamplePoint=Pelvis+FMath::Lerp(Original,UpperPoint(Original),SeatUpperWeights[Sample]);
                if(GT3V17BackCross(CalibratedStyle,SamplePoint)){FitReason=1;return false;}
                continue;
            }
#endif
            const FVector P=SeatPitch.UnrotateVector(bArticulated?FMath::Lerp(Original,UpperPoint(Original),SeatUpperWeights[Sample]):UpperPoint(Original));
            if(P.Z>=HumanSeatFit::Rows[0] && P.Z<=HumanSeatFit::Rows[9] && FMath::Abs(P.Y)<=16.
                && P.X<HumanSeatFit::Surface(P.Y,P.Z)-.10){FitReason=1;return false;}
        }
        const FVector HeadPoint=HeadPointAt();
        if(ClearsUpperCage(HeadPoint,SafeGaze))return true;
        // First preserve chest motion by reducing only the independent neck
        // response if its physical head travel would touch the measured cage.
        if(bArticulated)
            for(double Scale:{.75,.50,.25,0.})
            {
                SafeNeckFlex=FQuat::Slerp(FQuat::Identity,NeckFlex,Scale).GetNormalized();
#if !UE_BUILD_SHIPPING
                if(bCalibrated)SafeNeckFlex=(HeadBias*SafeNeckFlex).GetNormalized();
#endif
                if(ClearsUpperCage(HeadPointAt(),SafeGaze))return true;
            }
        if(bMayReduceGaze)
            for(double Tilt:{.75,.50,.25,0.})
            {
                SafeGaze=FRotator(RequestedGaze.Pitch*Tilt,RequestedGaze.Yaw,RequestedGaze.Roll*Tilt).Quaternion();
#if !UE_BUILD_SHIPPING
                if(bCalibrated)SafeGaze=(HeadBias*SafeGaze).GetNormalized();
#endif
                if(ClearsUpperCage(HeadPointAt(),SafeGaze))return true;
            }
        FitReason=2;return false;
    };
    double ChosenFore=1.,ChosenLateral=1.;bool bFound=Fits(1.,1.,false);
    if(!bFound)
    {
        const int32 InitialReason=FitReason;
#if !UE_BUILD_SHIPPING
        if(InitialReason>=0 && InitialReason<3)++InitialLimitCounts[InitialReason];
#endif
        // Seat contact is directional. Preserve the unaffected G response;
        // choose the least motion lost at a measured 45 cm shoulder lever.
        // Never widen a joint limit or displace wheel/pedal contacts.
        if(InitialReason==1)
        {
            struct FCandidate {double Fore=0.,Lat=0.,Loss=0.;bool Valid=false;};
            const double ForeWeight=FMath::Square(RequestedShift.X)+FMath::Square(45.*FMath::DegreesToRadians(RequestedLean.Pitch));
            const double LatWeight=FMath::Square(RequestedShift.Y)+FMath::Square(45.*FMath::DegreesToRadians(RequestedLean.Roll));
            const auto TryAxis=[&](bool bFore)
            {
                FCandidate C;const auto Test=[&](double Scale){return Fits(bFore?Scale:1.,bFore?1.:Scale,false);};
                if(!Test(0.))return C;
                double Low=0.,High=1.;for(int32 I=0;I<3;++I){const double Mid=(Low+High)*.5;if(Test(Mid))Low=Mid;else High=Mid;}
                C.Fore=bFore?Low:1.;C.Lat=bFore?1.:Low;
                C.Loss=ForeWeight*FMath::Square(1.-C.Fore)+LatWeight*FMath::Square(1.-C.Lat);C.Valid=true;return C;
            };
            const auto F=TryAxis(true),L=TryAxis(false);
            if(F.Valid || L.Valid)
            {
                const auto& Best=F.Valid && (!L.Valid || F.Loss<=L.Loss)?F:L;
                ChosenFore=Best.Fore;ChosenLateral=Best.Lat;bFound=Fits(ChosenFore,ChosenLateral,false);
            }
        }
        if(!bFound)
        {
            // Mixed/reach/cage constraint: retain the proven safe bracket.
            double ChosenScale=0.,FailedScale=1.;
            for(double Scale:{.75,.50,.25,0.})
            {
                if(Fits(Scale,Scale,Scale==0.)){ChosenScale=Scale;bFound=true;break;}
                FailedScale=Scale;
            }
            if(!bFound)return false;
            for(int32 I=0;I<3;++I)
            {
                const double Mid=(ChosenScale+FailedScale)*.5;
                if(Fits(Mid,Mid,false))ChosenScale=Mid;else FailedScale=Mid;
            }
            ChosenFore=ChosenLateral=ChosenScale;
            if(!Fits(ChosenScale,ChosenScale,ChosenScale==0.))return false;
        }
    }
    const double ChosenScale=(ChosenFore+ChosenLateral)*.5;
    const int32 Root=PelvisBone;
    if(bArticulated)
    {
        // Hips and foot support stay on the seat. The existing lumbar joint
        // rotates without changing any arm, spine, or leg bone length.
        Set(Root,RefComponent[Root]);
        Set(SpineLowerBone,FTransform(BodyLean*RefComponent[SpineLowerBone].GetRotation(),SpinePivot,RefComponent[SpineLowerBone].GetScale3D()));
        Set(NeckBone,FTransform(SafeNeckFlex*BodyLean*RefComponent[NeckBone].GetRotation(),UpperPoint(NeckBase),RefComponent[NeckBone].GetScale3D()));
    }
    else Set(Root,FTransform(BodyLean*RefComponent[Root].GetRotation(),Shift,RefComponent[Root].GetScale3D()));
    // Rotate about the actual neck joint so helmet and torso cannot separate.
    const FVector HeadPoint=HeadPointAt();
    Set(Head,FTransform(SafeGaze*RefComponent[Head].GetRotation(),HeadPoint,RefComponent[Head].GetScale3D()));
    // Static names avoid any string formatting or allocations at render cadence;
    // the authored rig's complete parent/position contract was validated in Bind.
    static const FName FingerNames[2][4]={{FName(TEXT("finger_0_1_R")),FName(TEXT("finger_1_1_R")),FName(TEXT("finger_2_1_R")),FName(TEXT("finger_3_1_R"))},{FName(TEXT("finger_0_1_L")),FName(TEXT("finger_1_1_L")),FName(TEXT("finger_2_1_L")),FName(TEXT("finger_3_1_L"))}};
    static const FName ClavicleNames[2]={FName(TEXT("clavicle_R")),FName(TEXT("clavicle_L"))};
    static const FName ThumbNames[2][3]={{FName(TEXT("thumb_1_R")),FName(TEXT("thumb_2_R")),FName(TEXT("thumb_3_R"))},{FName(TEXT("thumb_1_L")),FName(TEXT("thumb_2_L")),FName(TEXT("thumb_3_L"))}};
    #if !UE_BUILD_SHIPPING
    FWristReadback WristSample;
    #endif
    // Exact rendered wheel/pedal transformations are the limb contact targets.
    // Keep the hand and boot transforms rigid; solve the intervening bones.
    for(int32 I=0;I<2;++I)
    {
        const double Sign=I?1.:-1.;
        const int32 Upper=UpperBone[I],Lower=ForearmBone[I],Hand=HandBone[I];
        FVector Shoulder=UpperPoint(At(Upper));
#if !UE_BUILD_SHIPPING
        if(bCalibrated)
        {
            const auto& Grip=*CalibratedGrip[I];
            const FQuat HandDelta=(Turn*Grip.Joint[0].Delta).GetNormalized();
            const FVector RefU=(At(CalibratedGripBoneIds[I][7])-At(Hand)).GetSafeNormal();
            const FVector RefV=(At(CalibratedGripBoneIds[I][10])-At(CalibratedGripBoneIds[I][1])).GetSafeNormal();
            const FVector Across=HandDelta.RotateVector(RefV),PalmAxis=HandDelta.RotateVector(RefU);
            const FVector Wrist=Wrists[I];
            const auto Arm=RaceAnatomy::Arm(Shoulder,Wrist,FVector(-.42,Sign*(CalibratedStyle==1?.1:GT3V17Pole(CalibratedStyle,I,SignedWheel)),-1.),33.9,27.2);
            const FVector F=(Wrist-Arm.Joint).GetSafeNormal();
            LastElbowDeg[I]=AngleDeg(Arm.Root-Arm.Joint,Wrist-Arm.Joint);
            LastWristDeg[I]=AngleDeg(F,PalmAxis);
            if(FVector::Distance(Arm.Root,Shoulder)>.30||LastElbowDeg[I]<15.||LastElbowDeg[I]>150.||LastWristDeg[I]>60.)return false;
            const int32 Clavicle=Bones.FindChecked(ClavicleNames[I]);
            Set(Clavicle,FTransform(BodyLean*RefComponent[Clavicle].GetRotation(),UpperPoint(At(Clavicle)),RefComponent[Clavicle].GetScale3D()));
            FTransform UpperPose=Aim(RefComponent[Upper],At(Lower),Arm.Root,Arm.Joint);
            FTransform LowerPose=Aim(RefComponent[Lower],At(Hand),Arm.Joint,Wrist);
            const FQuat Delta=(LowerPose.GetRotation()*RefComponent[Lower].GetRotation().Inverse()).GetNormalized();
            const auto Project=[&](const FVector& V){return (V-F*V.Dot(F)).GetSafeNormal();};
            const FVector V0=Project(Delta.RotateVector(RefV)),V1=Project(Across);
            const double Twist=FMath::Clamp(FMath::Atan2(F.Dot(V0.Cross(V1)),V0.Dot(V1)),-FMath::DegreesToRadians(70.),FMath::DegreesToRadians(70.));
            const FVector HumerusAxis=(Arm.Joint-Arm.Root).GetSafeNormal();
            const FQuat UpperDelta=(UpperPose.GetRotation()*RefComponent[Upper].GetRotation().Inverse()).GetNormalized();
            const FVector RefElbowNormal=FVector::CrossProduct(At(Lower)-At(Upper),At(Hand)-At(Lower)).GetSafeNormal();
            const FVector ElbowNormal=FVector::CrossProduct(Arm.Joint-Arm.Root,Wrist-Arm.Joint).GetSafeNormal();
            const FVector RefAligned=UpperDelta.RotateVector(RefElbowNormal);
            const double PlaneRoll=FMath::Atan2(HumerusAxis.Dot(RefAligned.Cross(ElbowNormal)),RefAligned.Dot(ElbowNormal));
            const double ShoulderRoll=FMath::Clamp(PlaneRoll-.45*Twist,-FMath::DegreesToRadians(45.),FMath::DegreesToRadians(45.));
            UpperPose.SetRotation((FQuat(HumerusAxis,ShoulderRoll)*UpperPose.GetRotation()).GetNormalized());Set(Upper,UpperPose);
            LowerPose.SetRotation((FQuat(F,Twist)*LowerPose.GetRotation()).GetNormalized());Set(Lower,LowerPose);
            for(int32 J=0;J<16;++J)
            {
                const int32 Id=CalibratedGripBoneIds[I][J];const auto& Cal=Grip.Joint[J];
                Set(Id,FTransform((Turn*Cal.Delta*RefComponent[Id].GetRotation()).GetNormalized(),W+Turn.RotateVector(Cal.Position),RefComponent[Id].GetScale3D()));
            }
            WristSample.Values[I]=FMath::RadiansToDegrees(FMath::Atan2(F.Dot(PalmAxis.Cross(Across)),F.Dot(PalmAxis)));
            WristSample.Values[2+I]=FMath::RadiansToDegrees(FMath::Atan2(F.Dot(Across),F.Dot(PalmAxis)));
            WristSample.Values[4+I]=0.;
            WristSample.Values[6+I]=FMath::RadiansToDegrees(Twist);
        }
        else
#endif
        {
        // On large steering angles the lower hand draws the outside shoulder
        // forward naturally off its seat wing. Rotate the real clavicle about
        // its chest attachment, never slide or scale the arm. 5 degrees moves
        // the 21.085 cm shoulder radius at most 1.84 cm. The other side and
        // mild steering remain unchanged; the smooth factor is pose-derived.
        const double WheelAngle=FMath::RadiansToDegrees(Turn.AngularDistance(FQuat::Identity));
        const double LowerHand=FMath::Clamp((At(Hand).Z-Wrists[I].Z-3.)/8.,0.,1.);
        const double Demand=FMath::Clamp((WheelAngle-35.)/18.,0.,1.)*LowerHand;
        const double Protraction=Demand*Demand*(3.-2.*Demand);
        if(bArticulated && Protraction>0.)
        {
            const int32 Clavicle=Bones.FindChecked(ClavicleNames[I]);
            const FVector ClavicleRoot=UpperPoint(At(Clavicle));
            const FQuat Scapula(BodyLean.RotateVector(FVector::UpVector),-Sign*FMath::DegreesToRadians(5.*Protraction));
            Shoulder=ClavicleRoot+Scapula.RotateVector(Shoulder-ClavicleRoot);
            Set(Clavicle,FTransform(Scapula*BodyLean*RefComponent[Clavicle].GetRotation(),ClavicleRoot,RefComponent[Clavicle].GetScale3D()));
        }
        int32 FingerRoots[4],ThumbBones[3];
        for(int32 K=0;K<4;++K)FingerRoots[K]=Bones.FindChecked(FingerNames[I][K]);
        for(int32 K=0;K<3;++K)ThumbBones[K]=Bones.FindChecked(ThumbNames[I][K]);
        const FVector RefMcp=At(FingerRoots[2]);
        const FVector RefU=(RefMcp-At(Hand)).GetSafeNormal();
        const FVector RefV=(At(FingerRoots[3])-At(FingerRoots[0])).GetSafeNormal();
        const FVector Mid=W+Turn.RotateVector(RefMcp-W);
        const FVector Across=Turn.RotateVector(RefV);
        const FVector U0=Turn.RotateVector(RefU);

        // A seated race driver tucks the upper arms beside the torso at low steer,
        // then opens them modestly as the wheel turns. Keep fixed bone lengths.
        const double ElbowOut=FMath::Lerp(-.35,.10,FMath::Clamp((WheelAngle-15.)/30.,0.,1.));
        const FVector Pole(-.42,Sign*ElbowOut,-1.);
        const auto SolveArm=[&](const FVector& P){return RaceAnatomy::Arm(Shoulder,P,Pole,33.9,27.2);};
        const auto Flex=[&](const FVector& F,const FVector& U){return FMath::RadiansToDegrees(FMath::Atan2(FVector::DotProduct(F,U.Cross(Across)),FVector::DotProduct(F,U)));};
        FVector Wrist=Wrists[I];const auto RestArm=SolveArm(Wrist);
        const double RawFlex=Flex((Wrist-RestArm.Joint).GetSafeNormal(),U0);
        double PalmAngle=bArticulated?FMath::Clamp(-.80*RawFlex,-20.,20.):0.;
        // MCP row is a real articulation line: fingers stay wrapped and their
        // roots remain on this axis. The thumb base moves with the palm;
        // the remaining thumb chain reaches the retained distal contact.
        const int32 T0=ThumbBones[0],T1=ThumbBones[1],T2=ThumbBones[2];
        const double ThumbA=FVector::Distance(At(T0),At(T1)),ThumbB=FVector::Distance(At(T1),At(T2));
        const FVector ThumbEndRest=W+Turn.RotateVector(At(T2)-W);
        // A real thumb can slide along the grip circumference as the wrist
        // rolls over. Preserve the measured cross-section centre and allow
        // at most 20 degrees (about 1.06 cm at this rim). Do not scale bones.
        const double ThumbZ=At(T2).Z-W.Z;
        const double GripY=Sign*(12.18-1.55*FMath::Pow(FMath::Abs(ThumbZ+.25)/5.87,4.));
        const FVector ThumbPivot=W+Turn.RotateVector(FVector(.32*ThumbZ,GripY,ThumbZ));
        const FVector ThumbAxis=Turn.RotateVector(FVector::UpVector);
        const auto Slide=[&](double Deg){return ThumbPivot+FQuat(ThumbAxis,FMath::DegreesToRadians(-Sign*Deg)).RotateVector(ThumbEndRest-ThumbPivot);};
        FQuat Palm=FQuat::Identity,ThumbRoll=FQuat::Identity;FVector ThumbRoot=FVector::ZeroVector,ThumbEnd=ThumbEndRest;
        const double ThumbReach=ThumbA+ThumbB-.05;
        for(int32 Trial=0;Trial<5;++Trial)
        {
            Palm=FQuat(Across,FMath::DegreesToRadians(PalmAngle));
            ThumbRoot=Mid+Palm.RotateVector(W+Turn.RotateVector(At(T0)-W)-Mid);
            double SlideAngle=0.;
            if(FVector::Distance(ThumbRoot,ThumbEndRest)>ThumbReach)
            {
                if(FVector::Distance(ThumbRoot,Slide(20.))>ThumbReach){PalmAngle*=.50;continue;}
                double Lo=0.,Hi=20.;for(int32 K=0;K<6;++K){const double A=(Lo+Hi)*.5;if(FVector::Distance(ThumbRoot,Slide(A))<=ThumbReach)Hi=A;else Lo=A;}SlideAngle=Hi;
            }
            ThumbEnd=Slide(SlideAngle);ThumbRoll=FQuat(ThumbAxis,FMath::DegreesToRadians(-Sign*SlideAngle));break;
        }
        Wrist=Mid+Palm.RotateVector(Wrists[I]-Mid);Wrists[I]=Wrist;
        const FVector U=Palm.RotateVector(U0),N=U.Cross(Across);
        const auto Arm=SolveArm(Wrist);
        if(FVector::Distance(Arm.Root,Shoulder)>2.)return false;
        const FVector F=(Wrist-Arm.Joint).GetSafeNormal();
        LastElbowDeg[I]=AngleDeg(Arm.Root-Arm.Joint,Wrist-Arm.Joint);
        LastWristDeg[I]=AngleDeg(F,U);
        #if !UE_BUILD_SHIPPING
        WristSample.Values[I]=Flex(F,U);WristSample.Values[2+I]=FMath::RadiansToDegrees(FMath::Atan2(FVector::DotProduct(F,Across),FVector::DotProduct(F,U)));
        WristSample.Values[4+I]=PalmAngle;
        #endif
        if(LastElbowDeg[I]<15. || LastElbowDeg[I]>150. || LastWristDeg[I]>60.)return false;
        FTransform UpperPose=Aim(RefComponent[Upper],At(Lower),Arm.Root,Arm.Joint);
        FTransform LowerPose=Aim(RefComponent[Lower],At(Hand),Arm.Joint,Wrist);
        // Forearm axial rotation follows the true hand transversal, with a
        // bounded human pronation/supination rather than a shortest-arc snap.
        const FQuat Delta=(LowerPose.GetRotation()*RefComponent[Lower].GetRotation().Inverse()).GetNormalized();
        const auto Project=[&](const FVector& V){return (V-F*V.Dot(F)).GetSafeNormal();};
        const FVector V0=Project(Delta.RotateVector(RefV)),V1=Project(Across);
        const double Twist=FMath::Clamp(FMath::Atan2(F.Dot(V0.Cross(V1)),V0.Dot(V1)),-FMath::DegreesToRadians(70.),FMath::DegreesToRadians(70.));
        #if !UE_BUILD_SHIPPING
        WristSample.Values[6+I]=FMath::RadiansToDegrees(Twist);
        #endif
        // Align the elbow bending plane through the real humeral axis, rather
        // than treating upper-arm axial rotation as a fixed shortest arc.
        // The shoulder contributes to the hand/forearm axial movement, reducing
        // excessive isolated forearm twist. The joint positions stay unchanged.
        const FVector HumerusAxis=(Arm.Joint-Arm.Root).GetSafeNormal();
        const FQuat UpperDelta=(UpperPose.GetRotation()*RefComponent[Upper].GetRotation().Inverse()).GetNormalized();
        const FVector RefElbowNormal=FVector::CrossProduct(At(Lower)-At(Upper),At(Hand)-At(Lower)).GetSafeNormal();
        const FVector ElbowNormal=FVector::CrossProduct(Arm.Joint-Arm.Root,Wrist-Arm.Joint).GetSafeNormal();
        const FVector RefAligned=UpperDelta.RotateVector(RefElbowNormal);
        const double PlaneRoll=FMath::Atan2(HumerusAxis.Dot(RefAligned.Cross(ElbowNormal)),RefAligned.Dot(ElbowNormal));
        const double ShoulderRoll=FMath::Clamp(PlaneRoll-.45*Twist,-FMath::DegreesToRadians(45.),FMath::DegreesToRadians(45.));
        UpperPose.SetRotation((FQuat(HumerusAxis,ShoulderRoll)*UpperPose.GetRotation()).GetNormalized());Set(Upper,UpperPose);
        LowerPose.SetRotation((FQuat(F,Twist)*LowerPose.GetRotation()).GetNormalized());Set(Lower,LowerPose);
        Set(Hand,FTransform(Palm*Turn*RefComponent[Hand].GetRotation(),Wrist,RefComponent[Hand].GetScale3D()));
        for(int32 K=0;K<4;++K)
        {
            const int32 Id=FingerRoots[K];
            Set(Id,FTransform(Turn*RefComponent[Id].GetRotation(),W+Turn.RotateVector(At(Id)-W),RefComponent[Id].GetScale3D()));
        }
        const auto Thumb=RaceAnatomy::Arm(ThumbRoot,ThumbEnd,Turn.RotateVector(At(T1)-At(T0)),ThumbA,ThumbB);
        if(FVector::Distance(Thumb.Root,ThumbRoot)>.3)return false;
        Set(T0,Aim(RefComponent[T0],At(T1),Thumb.Root,Thumb.Joint));
        Set(T1,Aim(RefComponent[T1],At(T2),Thumb.Joint,ThumbEnd));
        Set(T2,FTransform(ThumbRoll*Turn*RefComponent[T2].GetRotation(),ThumbEnd,RefComponent[T2].GetScale3D()));
        }
        const int32 Thigh=ThighBone[I],Shin=ShinBone[I],Foot=FootBone[I];
        const FVector Hip=bArticulated?At(Thigh):Shift+BodyLean.RotateVector(At(Thigh));
        const FVector Pivot=PedalPivot[I]-Pelvis;
        FVector Ankle=Pivot+Press[I].RotateVector(At(Foot)-Pivot);
        FQuat FootRotation=Press[I];
        FVector LegPole(0.,Sign*.14,1.);
#if !UE_BUILD_SHIPPING
        if(CalibratedStyle==1)
        {
            const double Input=FMath::Clamp(FMath::RadiansToDegrees(Press[I].AngularDistance(FQuat::Identity))/(I==0?15.:23.),0.,1.);
            GT3FlareFoot(I,Input,Pelvis,Ankle,FootRotation);
            LegPole=FVector(.8,Sign*.12,1.);
        }
        else
#endif
        if(bArticulated)
        {
            // V14 exact boot-surface fit over the same recorded pedal angle:
            // retain heel support and move the ankle a small continuous amount.
            const double Input=FMath::Clamp(FMath::RadiansToDegrees(Press[I].AngularDistance(FQuat::Identity))/(I==0?15.:23.),0.,1.);
            const double Sample=24.*Input;const int32 K=FMath::Min(23,FMath::FloorToInt(Sample));
            const double T=Sample-K;const auto Curve=[&](int32 C){return FMath::Lerp(FootCurve[I][K][C],FootCurve[I][K+1][C],T);};
            FootRotation=FQuat(FVector::RightVector,FMath::DegreesToRadians(Curve(0)));
            Ankle=At(Foot)+FVector(Curve(1),0.,Curve(2));
        }
        const auto Leg=RaceAnatomy::Arm(Hip,Ankle,LegPole,43.5,43.0);
        if(FVector::Distance(Leg.Root,Hip)>1.) return false;
        LastKneeDeg[I]=AngleDeg(Leg.Root-Leg.Joint,Ankle-Leg.Joint);
        if(LastKneeDeg[I]<20. || LastKneeDeg[I]>160.)return false;
        Set(Thigh,Aim(RefComponent[Thigh],At(Shin),Leg.Root,Leg.Joint));
        Set(Shin,Aim(RefComponent[Shin],At(Foot),Leg.Joint,Ankle));
        Set(Foot,FTransform(FootRotation*RefComponent[Foot].GetRotation(),Ankle,RefComponent[Foot].GetScale3D()));
    }
    // Children of the positioned limbs (fingers etc.) inherit original local
    // curves. Compose once, validate all, then publish the pose in one pass.
    auto& Local=LocalScratch;
    for(int32 I=0;I<Pose.Num();++I)
    {
        const int32 P=Parents[I];
        if(!Override[I]) Pose[I]=P==INDEX_NONE?RefLocal[I]:RefLocal[I]*Pose[P];
        if(CalibratedStyle==INDEX_NONE && ShiftSide>=0 && ShiftSide<2 && ShiftPull>0. && (I==PaddleDistal[ShiftSide][0] || I==PaddleDistal[ShiftSide][1]))
        {
            // Measured stock blade pull: distal finger joints only. Thumb and
            // other fingers remain on the grip. The existing recorded Paddle
            // cue supplies pull phase; no additional timeline or history.
            const double Sign=ShiftSide?1.:-1.;
            const FQuat Curl(Turn.RotateVector(FVector::UpVector),-Sign*FMath::DegreesToRadians(20.*FMath::Clamp(ShiftPull,0.,1.)));
            Pose[I].SetRotation((Curl*Pose[I].GetRotation()).GetNormalized());
        }
        Local[I]=P==INDEX_NONE?Pose[I]:Pose[I].GetRelativeTransform(Pose[P]);
        if(Local[I].ContainsNaN())return false;
    }
    C->BoneSpaceTransforms=Local;C->MarkRefreshTransformDirty();C->RefreshBoneTransforms();
    #if !UE_BUILD_SHIPPING
    WristReadback.FindOrAdd(this)=WristSample;
    LastHandTargetError=0.;
    for(int32 I=0;I<2;++I)LastHandTargetError=FMath::Max(LastHandTargetError,FVector::Distance(C->GetBoneTransform(HandBone[I],FTransform::Identity).GetLocation(),Wrists[I]));
    LastBodyLean=BodyLean.Rotator();LastNeckPoint=HeadPoint;
    ++MotionSamples;BodyScaleSum+=ChosenScale;ForeScaleSum+=ChosenFore;LateralScaleSum+=ChosenLateral;
    const int32 Bucket=ChosenScale>=.999?0:ChosenScale>=.75?1:ChosenScale>=.50?2:ChosenScale>0.?3:4;
    ++BodyScaleCounts[Bucket];
    const double RequestedLeanDeg=FMath::RadiansToDegrees(Lean.AngularDistance(FQuat::Identity));
    const double ActualLean=FMath::RadiansToDegrees(BodyLean.AngularDistance(FQuat::Identity));
    if(RequestedShift.Size()>.01 || RequestedLeanDeg>.10)++NonzeroRequested;
    MaxRequestedShift=FMath::Max(MaxRequestedShift,bArticulated?FVector::Distance(SpinePivot+Lean.RotateVector(NeckBase-SpinePivot),NeckBase):RequestedShift.Size());MaxActualShift=FMath::Max(MaxActualShift,bArticulated?FVector::Distance(UpperPoint(NeckBase),NeckBase):Shift.Size());
    MaxRequestedLeanDeg=FMath::Max(MaxRequestedLeanDeg,RequestedLeanDeg);MaxActualLeanDeg=FMath::Max(MaxActualLeanDeg,ActualLean);
    #endif
    return true;
}

void FHumanDriverV2::SetPoseVisible(bool bVisible)
{
    if(auto* C=Mesh.Get()) C->SetVisibility(bVisible,false);
}

#if !UE_BUILD_SHIPPING
void FHumanDriverV2::ResetMotionQA()
{
    WristReadback.Remove(this);
    SeekSamples.Reset();SeekRepeated=0;SeekMaxCm=SeekMaxDeg=0.;
    MotionSamples=NonzeroRequested=0;FMemory::Memzero(BodyScaleCounts,sizeof(BodyScaleCounts));FMemory::Memzero(InitialLimitCounts,sizeof(InitialLimitCounts));
    MaxRequestedShift=MaxActualShift=MaxRequestedLeanDeg=MaxActualLeanDeg=BodyScaleSum=ForeScaleSum=LateralScaleSum=0.;
}
void FHumanDriverV2::CheckSeekSample(int64 Frame,double Alpha)
{
    auto* C=Mesh.Get();if(!C || Frame%60!=0 || FMath::Abs(Alpha)>1.e-6)return;
    const auto& Now=C->GetBoneSpaceTransforms();
    if(const auto* Before=SeekSamples.Find(Frame))
    {
        if(Before->Num()!=Now.Num()){SeekMaxCm=SeekMaxDeg=1000.;return;}
        ++SeekRepeated;
        for(int32 I=0;I<Now.Num();++I)
        {
            SeekMaxCm=FMath::Max(SeekMaxCm,FVector::Distance((*Before)[I].GetLocation(),Now[I].GetLocation()));
            SeekMaxDeg=FMath::Max(SeekMaxDeg,FMath::RadiansToDegrees((*Before)[I].GetRotation().AngularDistance(Now[I].GetRotation())));
        }
    }
    else if(SeekSamples.Num()<128)SeekSamples.Add(Frame,Now);
}
#endif
