#include "HumanDriverV2.h"
#include "AthleteKinematics.h"
#include "Components/PoseableMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "GameFramework/Actor.h"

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
    {TEXT("forearm_L"),TEXT("upperarm_L"),FVector(14.3374,-19.9028,30.3279)},
    {TEXT("hand_L"),TEXT("forearm_L"),FVector(30.0500,-13.2500,52.5282)},
    {TEXT("thigh_L"),TEXT("pelvis"),FVector(0.0000,-9.0000,0.0000)},
    {TEXT("shin_L"),TEXT("thigh_L"),FVector(38.2291,-13.5522,20.2500)},
    {TEXT("foot_L"),TEXT("shin_L"),FVector(61.0000,-9.5000,-16.0000)},
    {TEXT("finger_0_1_L"),TEXT("hand_L"),FVector(33.8757,-12.9298,52.5282)},
    {TEXT("finger_0_2_L"),TEXT("finger_0_1_L"),FVector(35.7670,-14.4931,52.5282)},
    {TEXT("finger_0_3_L"),TEXT("finger_0_2_L"),FVector(38.2766,-13.8079,52.5282)},
    {TEXT("finger_1_1_L"),TEXT("hand_L"),FVector(34.5724,-12.9294,54.6282)},
    {TEXT("finger_1_2_L"),TEXT("finger_1_1_L"),FVector(36.4461,-14.4779,54.6282)},
    {TEXT("finger_1_3_L"),TEXT("finger_1_2_L"),FVector(38.9297,-13.7988,54.6282)},
    {TEXT("finger_2_1_L"),TEXT("hand_L"),FVector(35.2288,-12.8188,56.7282)},
    {TEXT("finger_2_2_L"),TEXT("finger_2_1_L"),FVector(37.1137,-14.3767,56.7282)},
    {TEXT("finger_2_3_L"),TEXT("finger_2_2_L"),FVector(39.6136,-13.6937,56.7282)},
    {TEXT("finger_3_1_L"),TEXT("hand_L"),FVector(35.8988,-11.6819,58.8282)},
    {TEXT("finger_3_2_L"),TEXT("finger_3_1_L"),FVector(37.3689,-13.5164,58.8282)},
    {TEXT("finger_3_3_L"),TEXT("finger_3_2_L"),FVector(39.9288,-13.2292,58.8282)},
    {TEXT("thumb_1_L"),TEXT("hand_L"),FVector(34.3500,-9.1500,51.6282)},
    {TEXT("thumb_2_L"),TEXT("thumb_1_L"),FVector(33.3500,-9.5500,53.4282)},
    {TEXT("thumb_3_L"),TEXT("thumb_2_L"),FVector(33.9500,-10.4500,55.2282)},
    {TEXT("clavicle_R"),TEXT("chest"),FVector(-16.5880,0.0000,45.5751)},
    {TEXT("upperarm_R"),TEXT("clavicle_R"),FVector(-16.5880,21.0850,45.5751)},
    {TEXT("forearm_R"),TEXT("upperarm_R"),FVector(14.3374,19.9028,30.3279)},
    {TEXT("hand_R"),TEXT("forearm_R"),FVector(30.0500,13.2500,52.5282)},
    {TEXT("thigh_R"),TEXT("pelvis"),FVector(0.0000,9.0000,0.0000)},
    {TEXT("shin_R"),TEXT("thigh_R"),FVector(38.2291,13.5522,20.2500)},
    {TEXT("foot_R"),TEXT("shin_R"),FVector(61.0000,9.5000,-16.0000)},
    {TEXT("finger_0_1_R"),TEXT("hand_R"),FVector(33.8757,12.9298,52.5282)},
    {TEXT("finger_0_2_R"),TEXT("finger_0_1_R"),FVector(35.7670,14.4931,52.5282)},
    {TEXT("finger_0_3_R"),TEXT("finger_0_2_R"),FVector(38.2766,13.8079,52.5282)},
    {TEXT("finger_1_1_R"),TEXT("hand_R"),FVector(34.5724,12.9294,54.6282)},
    {TEXT("finger_1_2_R"),TEXT("finger_1_1_R"),FVector(36.4461,14.4779,54.6282)},
    {TEXT("finger_1_3_R"),TEXT("finger_1_2_R"),FVector(38.9297,13.7988,54.6282)},
    {TEXT("finger_2_1_R"),TEXT("hand_R"),FVector(35.2288,12.8188,56.7282)},
    {TEXT("finger_2_2_R"),TEXT("finger_2_1_R"),FVector(37.1137,14.3767,56.7282)},
    {TEXT("finger_2_3_R"),TEXT("finger_2_2_R"),FVector(39.6136,13.6937,56.7282)},
    {TEXT("finger_3_1_R"),TEXT("hand_R"),FVector(35.8988,11.6819,58.8282)},
    {TEXT("finger_3_2_R"),TEXT("finger_3_1_R"),FVector(37.3689,13.5164,58.8282)},
    {TEXT("finger_3_3_R"),TEXT("finger_3_2_R"),FVector(39.9288,13.2292,58.8282)},
    {TEXT("thumb_1_R"),TEXT("hand_R"),FVector(34.3500,9.1500,51.6282)},
    {TEXT("thumb_2_R"),TEXT("thumb_1_R"),FVector(33.3500,9.5500,53.4282)},
    {TEXT("thumb_3_R"),TEXT("thumb_2_R"),FVector(33.9500,10.4500,55.2282)},
    };
    constexpr double CrownRings[][4]={{-13.9,7.3,8.9,1.2},{-12.5,10.1,12.4,2.4},
        {-10.1,11.6,14.5,2.6},{-6.9,12.2,14.7,1.6},{-2.7,12.4,14.3,.4},
        {1.8,12.3,14.3,-.2},{5.9,11.4,13.7,-.2},{9.6,9.3,11.5,-.8},
        {12.5,6.1,8.1,-1.8},{14.4,.9,1.3,-3.0}};
    #include "HumanDriverSeatSamples.inl"
    #include "HumanDriverSeatWeights.inl"
    #include "HumanDriverFootCurve.inl"
    static_assert(UE_ARRAY_COUNT(SeatContactSamples)==UE_ARRAY_COUNT(SeatUpperWeights));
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

bool FHumanDriverV2::Bind(UStaticMeshComponent* Parent,USkeletalMesh* Asset,const FVector& InPelvis)
{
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
    for(const auto& E:ExpectedJoints)
    {
        const int32* Id=Bones.Find(FName(E.Name));
        if(!Id || FVector::Distance(RefComponent[*Id].GetLocation(),E.At*FVector(1.,-1.,1.))>.30)return false;
        if(E.Parent)
        {
            const int32* P=Bones.Find(FName(E.Parent));
            if(!P || Parents[*Id]!=*P)return false;
            const FExpectedJoint* Prior=nullptr;
            for(const auto& Candidate:ExpectedJoints)
                if(FCString::Strcmp(Candidate.Name,E.Parent)==0){Prior=&Candidate;break;}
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
    Mesh=C;Pelvis=InPelvis;return true;
}

bool FHumanDriverV2::Apply(const FVector& Wheel,const FQuat& Turn,const FVector& BodyShift,const FQuat& Lean,
                           const FQuat& Look,const FVector& HeadShift,const FVector* PedalPivot,const FQuat* Press,int32 ShiftSide,double ShiftPull,
                           bool bArticulated,const FQuat& NeckFlex)
{
    auto* C=Mesh.Get();if(!C) return false;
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
    const double ReachMax=FMath::Sqrt(34.5*34.5+28.*28.-2.*34.5*28.*FMath::Cos(FMath::DegreesToRadians(150.)));
    const int32 Head=HeadBone;
    const FVector Neck=RefComponent[Head].GetLocation(),HeadCentre=ReferenceHeadCentre;
    const FVector SpinePivot=At(SpineLowerBone),NeckBase=At(NeckBone);
    FRotator RequestedGaze=Look.Rotator();RequestedGaze.Yaw=FMath::Clamp(RequestedGaze.Yaw,-30.,30.);
    RequestedGaze.Pitch=FMath::Clamp(RequestedGaze.Pitch-HeadShift.X*.2,-5.,5.);
    RequestedGaze.Roll=FMath::Clamp(RequestedGaze.Roll,-6.,6.);
    FQuat SafeGaze=RequestedGaze.Quaternion();
    const auto ClearsUpperCage=[&](const FVector& Point,const FQuat& Rotation)
    {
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
    const auto UpperPoint=[&](const FVector& P){return bArticulated?SpinePivot+BodyLean.RotateVector(P-SpinePivot):Shift+BodyLean.RotateVector(P);};
    const auto HeadPointAt=[&](){return bArticulated?UpperPoint(NeckBase)+SafeNeckFlex.RotateVector(BodyLean.RotateVector(Neck-NeckBase)):UpperPoint(Neck);};
    FVector Wrists[2];for(int32 I=0;I<2;++I)Wrists[I]=W+Turn.RotateVector(At(HandBone[I])-W);
    int32 FitReason=INDEX_NONE;
    const FRotator RequestedLean=Lean.Rotator();
    const FQuat SeatPitch(FVector::RightVector,-FMath::DegreesToRadians(20.));
    const auto Fits=[&](double ForeScale,double LateralScale,bool bMayReduceGaze)
    {
        FitReason=INDEX_NONE;SafeGaze=RequestedGaze.Quaternion();SafeNeckFlex=NeckFlex;
        Shift=FVector(RequestedShift.X*ForeScale,RequestedShift.Y*LateralScale,RequestedShift.Z*FMath::Min(ForeScale,LateralScale));
        BodyLean=FMath::IsNearlyEqual(ForeScale,LateralScale)?FQuat::Slerp(FQuat::Identity,Lean,ForeScale).GetNormalized():
            FRotator(RequestedLean.Pitch*ForeScale,RequestedLean.Yaw*LateralScale,RequestedLean.Roll*LateralScale).Quaternion();
        for(int32 I=0;I<2;++I)
            if(FVector::Distance(UpperPoint(At(UpperBone[I])),Wrists[I])>ReachMax){FitReason=0;return false;}
        // Sample the actual rear cloth vertices, not the artificial panel grid.
        // 0.1 cm allowed at these measured points reserves 0.2 cm for skinning
        // interpolation; the actual CPU-skinned contact gate remains 0.3 cm.
        for(int32 Sample=0;Sample<UE_ARRAY_COUNT(SeatContactSamples);++Sample)
        {
            const FVector Rest=SeatContactSamples[Sample];
            const FVector Original=SeatPitch.RotateVector(Rest);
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
                if(ClearsUpperCage(HeadPointAt(),SafeGaze))return true;
            }
        if(bMayReduceGaze)
            for(double Tilt:{.75,.50,.25,0.})
            {
                SafeGaze=FRotator(RequestedGaze.Pitch*Tilt,RequestedGaze.Yaw,RequestedGaze.Roll*Tilt).Quaternion();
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
    // Exact rendered wheel/pedal transformations are the limb contact targets.
    // Keep the hand and boot transforms rigid; solve the intervening bones.
    for(int32 I=0;I<2;++I)
    {
        const double Sign=I?1.:-1.;
        const int32 Upper=UpperBone[I],Lower=ForearmBone[I],Hand=HandBone[I];
        const FVector Shoulder=UpperPoint(At(Upper));
        const FVector Wrist=Wrists[I];
        // Measured near-neutral arm skin crossed the existing side console and
        // door trim by its outward elbow bow. A tucked racing posture reduces
        // that bow ~3 cm at neutral while preserving wrist, reach and lengths.
        // Open elbows progressively at large wheel angles (the proven range).
        const double WheelAngle=FMath::RadiansToDegrees(Turn.AngularDistance(FQuat::Identity));
        const double ElbowOut=bArticulated?FMath::Lerp(.10,.26,FMath::Clamp((WheelAngle-15.)/30.,0.,1.)):.26;
        const auto Arm=RaceAnatomy::Arm(Shoulder,Wrist,FVector(-.42,Sign*ElbowOut,-1.),34.5,28.0);
        if(FVector::Distance(Arm.Root,Shoulder)>2.) return false; // no unbounded scapular travel
        const FVector Grip=W+Turn.RotateVector(FVector(.45,Sign*12.05,1.4));
        LastElbowDeg[I]=AngleDeg(Arm.Root-Arm.Joint,Wrist-Arm.Joint);
        LastWristDeg[I]=AngleDeg(Wrist-Arm.Joint,Grip-Wrist);
        if(LastElbowDeg[I]<15. || LastElbowDeg[I]>150. || LastWristDeg[I]>60.)return false;
        Set(Upper,Aim(RefComponent[Upper],At(Lower),Arm.Root,Arm.Joint));
        Set(Lower,Aim(RefComponent[Lower],At(Hand),Arm.Joint,Wrist));
        Set(Hand,FTransform(Turn*RefComponent[Hand].GetRotation(),Wrist,RefComponent[Hand].GetScale3D()));
        const int32 Thigh=ThighBone[I],Shin=ShinBone[I],Foot=FootBone[I];
        const FVector Hip=bArticulated?At(Thigh):Shift+BodyLean.RotateVector(At(Thigh));
        const FVector Pivot=PedalPivot[I]-Pelvis;
        FVector Ankle=Pivot+Press[I].RotateVector(At(Foot)-Pivot);
        FQuat FootRotation=Press[I];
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
        const auto Leg=RaceAnatomy::Arm(Hip,Ankle,FVector(0,Sign*.14,1.),43.5,43.0);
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
        if(ShiftSide>=0 && ShiftSide<2 && ShiftPull>0. && (I==PaddleDistal[ShiftSide][0] || I==PaddleDistal[ShiftSide][1]))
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
