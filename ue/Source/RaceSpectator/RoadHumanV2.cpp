#include "RoadHumanV2.h"
#include "RoadDriverFitV2.h"
#include "AthleteKinematics.h"
#include "Engine/SkeletalMesh.h"
#include "Components/PoseableMeshComponent.h"
#include "GameFramework/Actor.h"
#if !UE_BUILD_SHIPPING
#include "HumanDriverV2QA.h"
#include "Rendering/SkeletalMeshRenderData.h"
#include "SkeletalRenderPublic.h"
#include "Misc/FileHelper.h"
#endif

namespace
{
    const FVector RefWheel(37.,0.,54.2281923);
    const FQuat RefWheelQ(FVector::RightVector,FMath::Atan(.32));
    double Angle(const FVector& A,const FVector& B)
    {return FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(A.GetSafeNormal().Dot(B.GetSafeNormal()),-1.,1.)));}
    FTransform Aim(const FTransform& T,const FVector& RefEnd,const FVector& A,const FVector& B)
    {return FTransform(FQuat::FindBetweenVectors(RefEnd-T.GetLocation(),B-A)*T.GetRotation(),A,FVector::OneVector);}
#if !UE_BUILD_SHIPPING
    struct FDebugPose {FString Failure;double ReachError[2]{},Flex[2]{},Deviation[2]{},Twist[2]{};};
    TMap<const FRoadHumanV2*,FDebugPose> DebugPose;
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
        const TCHAR* Suffix=Side?TEXT("L"):TEXT("R");
        const auto Bone=[&](const TCHAR* Name){return Id(*FString::Printf(TEXT("%s_%s"),Name,Suffix));};
        Arm[Side][0]=Bone(TEXT("upperarm"));Arm[Side][1]=Bone(TEXT("forearm"));Arm[Side][2]=Bone(TEXT("hand"));
        Leg[Side][0]=Bone(TEXT("thigh"));Leg[Side][1]=Bone(TEXT("shin"));Leg[Side][2]=Bone(TEXT("foot"));Clavicle[Side]=Bone(TEXT("clavicle"));
        if(Clavicle[Side]<0||!NearLength(Reference,Arm[Side][0],Arm[Side][1],33.9)||!NearLength(Reference,Arm[Side][1],Arm[Side][2],27.2)||
           !NearLength(Reference,Leg[Side][0],Leg[Side][1],43.5)||!NearLength(Reference,Leg[Side][1],Leg[Side][2],43.0))return false;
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
        if(!NearLength(Reference,Arm[Side][2],Fingers[Side][2][0],11.7))return false;
    }
    return true;
}

bool FRoadHumanV2::ValidAsset(USkeletalMesh* Asset){FRoadHumanV2 Test;return Test.ReadRig(Asset);}

bool FRoadHumanV2::Bind(USceneComponent* Root,USkeletalMesh* Asset,const RoadFitV2::FCarFit& Fit)
{
    if(!Root||!ReadRig(Asset))return false;
    H=Fit.PelvisCandidate;
    // Supra prototype: the separately authored v2 chair is shifted 12 cm
    // forward and reclined about its backrest base. No global ride/body scale.
    const bool bSupra=&Fit==RoadFitV2::Find(RoadSportRoster::Supra);
    if(bSupra)H.X+=12.;
    // First bounded adult fit: upper roof envelope and neutral reach. Never
    // reduce scale. The Development per-car skin report remains the real gate.
    bool bFit=false;
    for(double Tilt:{0.,5.,10.,15.,20.,25.,30.,35.})
    {
        if(bSupra&&Tilt!=25.)continue;
        const FQuat Q(FVector::RightVector,-FMath::DegreesToRadians(Tilt));
        const FVector Crown=H+Q.RotateVector(Reference[Head].GetLocation())+FVector(-5.7244,0.,27.272);
        if(Crown.Z>Fit.RoofOuterMinCm-2.2)continue;
        bool Reach=true;
        for(int32 Side=0;Side<2;++Side)
        {
            const double Sign=Side?1.:-1.;
            const FVector Grip=Fit.Wheel+FVector(-10.5,Sign*Fit.WheelRadiusCm,0.);
            const FVector Shoulder=H+Q.RotateVector(Reference[Arm[Side][0]].GetLocation());
            if(FVector::Dist(Grip,Shoulder)>59.0)Reach=false;
        }
        if(Reach){ReclineDeg=Tilt;bFit=true;break;}
    }
    if(!bFit)return false;
    auto* Owner=Root->GetOwner();auto* C=NewObject<UPoseableMeshComponent>(Owner);Owner->AddInstanceComponent(C);
    C->SetupAttachment(Root);C->SetRelativeLocation(H);C->SetSkinnedAssetAndUpdate(Asset);C->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    C->SetGenerateOverlapEvents(false);C->SetCastShadow(false);C->RegisterComponent();
    if(C->BoneSpaceTransforms.Num()!=Reference.Num()){C->DestroyComponent();return false;}
    Figure=C;return true;
}

void FRoadHumanV2::SetVisible(bool Visible){if(auto* C=Figure.Get())C->SetVisibility(Visible,true);}

bool FRoadHumanV2::Apply(const RoadFitV2::FCarFit& Fit,const FTransform& Wheel,const FVector& Knob,
    const RoadShiftV2::FPose& Shift,const FRotator& Gaze,const FVector& Load,
    const FVector& BrakePad,const FVector& ThrottlePad,const FVector& ClutchPad,double Brake,double Gas)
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
    const double ManualLean=&Fit==RoadFitV2::Find(RoadSportRoster::Civic)?7.:3.;
    const FQuat Lean=FRotator(FMath::Clamp(-Load.X*.12,-1.8,1.8)-(Fit.IsManual()?ManualLean*Shift.Reach:0.),0.,FMath::Clamp(-Load.Y*.12,-1.8,1.8)).Quaternion();
    const FQuat Body=(Lean*Seat).GetNormalized();const FVector Pivot=Seat.RotateVector(At(Spine));
    const auto Upper=[&](const FVector& P){return Pivot+Body.RotateVector(P-At(Spine));};
    Set(Pelvis,Reference[Pelvis]);Set(Spine,FTransform(Body*Reference[Spine].GetRotation(),Pivot));
    const FQuat Look=FRotator(FMath::Clamp(Gaze.Pitch,-10.,10.),FMath::Clamp(Gaze.Yaw,-30.,30.),FMath::Clamp(Gaze.Roll,-8.,8.)).Quaternion();
    const FVector NeckAt=Upper(At(Neck));Set(Neck,FTransform(Look*Reference[Neck].GetRotation(),NeckAt));
    Set(Head,FTransform(Look*Reference[Head].GetRotation(),NeckAt+Look.RotateVector(At(Head)-At(Neck))));
    const bool bManual=Fit.Gearbox!=RoadFitV2::EGearbox::PaddleCapableAutomatic;
    const int32 ReachSide=Fit.Wheel.Y>0.?0:1;
    const FQuat WheelQ=Wheel.GetRotation();
    for(int32 Side=0;Side<2;++Side)
    {
        const double Sign=Side?1.:-1.;const int32 U=Arm[Side][0],L=Arm[Side][1],Hand=Arm[Side][2];
        const double Reach=bManual&&Side==ReachSide?Shift.Reach:0.;
        const FVector RefGrip=RefWheel+FVector(0.,Sign*12.18,0.);
        const FVector RefV=(At(Fingers[Side][3][0])-At(Fingers[Side][0][0])).GetSafeNormal();
        const FVector RefU=(At(Fingers[Side][2][0])-At(Hand)).GetSafeNormal();
        const FVector RefN=RefU.Cross(RefV)*(Side?-1.:1.);
        const FQuat Station(FVector::ForwardVector,Sign*FMath::DegreesToRadians(GripStation(Fit)));
        const FQuat StationDelta=(WheelQ*Station*RefWheelQ.Inverse()).GetNormalized();
        const FVector Rim=Wheel.TransformPosition(Station.RotateVector(FVector(0.,Sign*Fit.WheelRadiusCm,0.)))-H;
        const FVector ShoulderSeed=Upper(At(U));
        // At a Road wheel the palm can roll around the rim's local tangent;
        // align the wrist-to-contact vector toward the control without moving
        // the true rim centre. This removes the GT3 grip-plane mismatch while
        // the rigid hand keeps its grasp cross section and anatomical size.
        const FVector GripAxis=WheelQ.RotateVector(Station.RotateVector(FVector::UpVector)).GetSafeNormal();
        const FVector GripDirection=(RefGrip-At(Hand)).GetSafeNormal();
        const auto ProjectAxis=[&](const FVector& P){return (P-GripAxis*P.Dot(GripAxis)).GetSafeNormal();};
        const FVector OldDirection=ProjectAxis(StationDelta.RotateVector(GripDirection));
        const FVector DesiredDirection=ProjectAxis((Rim-ShoulderSeed).GetSafeNormal());
        const double GripRoll=FMath::Clamp(FMath::Atan2(GripAxis.Dot(OldDirection.Cross(DesiredDirection)),OldDirection.Dot(DesiredDirection)),-FMath::DegreesToRadians(35.),FMath::DegreesToRadians(35.));
        // Physically measured neutral support calibration: the named source
        // wheel/pelvis configurations are trial settings, not altered anatomy.
        // The on-rim palm pad remains constrained as the contact rotates.
        const double SupportRoll=&Fit==RoadFitV2::Find(RoadSportRoster::Supra)?30.:&Fit==RoadFitV2::Find(RoadSportRoster::Civic)?20.:0.;
        const FQuat WheelGrip=(FQuat(GripAxis,GripRoll+Sign*FMath::DegreesToRadians(SupportRoll))*StationDelta).GetNormalized();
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
        // Real steering grip remains a palm-supported grasp. For a manual
        // selector the palm cups the upper/near side and supports opposite
        // the observed H-gate movement in the subsequent batch; no forced closed-fist posture.
        // Test isolated palm-support geometry first; observed gate-direction
        // guidance is a separate tested header-layout change for the batch fit.
        const FVector Dorsal=BaseSupport;
        const FVector Approach=BaseAxis;
        const FQuat Orient=FQuat::FindBetweenVectors(RefU,Approach);
        const FVector N0=Orient.RotateVector(RefN);
        const FQuat KnobDelta=(FQuat(Approach,FMath::Atan2(Approach.Dot(N0.Cross(Dorsal)),N0.Dot(Dorsal)))*Orient).GetNormalized();
        const auto KnobRadius=[](const FVector& Dir){return 1./FMath::Sqrt(FMath::Square(Dir.X/3.01)+FMath::Square(Dir.Y/3.16)+FMath::Square(Dir.Z/3.36));};
        // Measured V15 central palmar surface, from actual hand-weighted
        // GLB vertices in the UE reference frame: at 5.265cm along the
        // wrist-middle ray, palmar half-depth 2.184cm. Anchor this surface
        // rather than the GT3 ring centre or knuckle row. No hand rescale.
        const FVector RefPad=At(Hand)+RefU*5.265-RefN*2.184;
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
            const FVector Radial=WheelQ.RotateVector(FVector(0.,LocalC.Y,LocalC.Z).GetSafeNormal()),Ax=WheelQ.RotateVector(FVector::ForwardVector);
            const FVector Axis=Radial.Cross(Ax);
            FVector N=(Direction-Direction.Dot(Axis)*Axis).GetSafeNormal();if(N.IsNearlyZero())N=Radial;
            const double Radius=1./FMath::Sqrt(FMath::Square(N.Dot(Ax)/A)+FMath::Square(N.Dot(Radial)/B));
            return Centreline+N*(Radius+Extra);
        };
        const auto WheelClear=[&](const FVector& P)
        {
            const FVector Centreline=WheelNearest(P),D=P-Centreline;return D.Size()-FVector::Dist(Centreline,WheelSurface(P,D,0.));
        };
        const bool bMeasuredRim=bCoachGrip||bGr86Grip;
        const FVector WheelPad=WheelSurface(Rim+GripAxis*WheelGrip.RotateVector(RefPad-RefGrip).Dot(GripAxis),WheelGrip.RotateVector(RefN),.08);
        const FVector KnobPad=KnobLocal+Dorsal*(KnobRadius(Dorsal)+.08);
        const FVector Arc=FVector(-6.5,Sign*4.,4.1)*(4.*Reach*(1.-Reach));
        const FQuat Delta=FQuat::Slerp(WheelGrip,KnobDelta,Reach).GetNormalized();
        const FVector Support=FMath::Lerp(bMeasuredRim?WheelPad:Rim+WheelGrip.RotateVector(RefPad-RefGrip),KnobPad,Reach)+Arc;
        const auto HandAt=[&](int32 Id){return Support+Delta.RotateVector(At(Id)-RefPad);};
        FVector Shoulder=Upper(At(U));
        const int32 Cl=Clavicle[Side];const FVector ClRoot=Upper(At(Cl));
        const FVector Across=Delta.RotateVector(RefV),U0=Delta.RotateVector(RefU);
        const auto Flex=[&](const FVector& F,const FVector& P){return FMath::RadiansToDegrees(FMath::Atan2(F.Dot(P.Cross(Across)),F.Dot(P)));};
        // Select a bounded anatomical elbow plane and shoulder protraction,
        // rather than pinning a single forearm angle across all cabin shapes.
        // The palm rolls about the measured contact pad; that surface stays supported.
        double Best=1.e9,BestPole=0.,BestPro=0.,BestPalm=0.;FVector BestWrist=HandAt(Hand);
        const FVector NeutralShoulder=Shoulder;
        for(double Pro:{0.,5.})for(double Pole:{-.45,-.20,.12})
        {
            const FQuat SQ(Body.RotateVector(FVector::UpVector),-Sign*FMath::DegreesToRadians(Pro));
            const FVector S=ClRoot+SQ.RotateVector(NeutralShoulder-ClRoot);
            auto Solve=[&](const FVector& J){return RaceAnatomy::Arm(S,J,FVector(-.42,Sign*Pole,-1.),33.9,27.2);};
            const FVector W0=HandAt(Hand);const auto A0=Solve(W0);
            const double Raw=Flex((W0-A0.Joint).GetSafeNormal(),U0);
            double Pal=FMath::Clamp(-.80*Raw,-20.,20.);
            const int32 T0=Thumb[Side][0],T1=Thumb[Side][1],T2=Thumb[Side][2];
            const double ThumbReach=FVector::Dist(At(T0),At(T1))+FVector::Dist(At(T1),At(T2))-.03;
            for(int32 Try=0;Try<5;++Try){const FVector TR=Support+FQuat(Across,FMath::DegreesToRadians(Pal)).RotateVector(HandAt(T0)-Support);if(FVector::Dist(TR,HandAt(T2))<=ThumbReach)break;Pal*=.5;}
            const FQuat PQ(Across,FMath::DegreesToRadians(Pal));
            const FVector W=Support+PQ.RotateVector(W0-Support);
            const auto A=Solve(W);const FVector D=(W-A.Joint).GetSafeNormal();
            const double Err=FVector::Dist(A.Root,S),Elbow=Angle(A.Root-A.Joint,W-A.Joint),WristAngle=Angle(D,PQ.RotateVector(U0));
            const double Score=WristAngle+100.*Err+FMath::Max(0.,Elbow-145.)*3.+FMath::Max(0.,20.-Elbow)*3.+FMath::Abs(Pole+.25)*4.+Pro*.6;
            if(Score<Best){Best=Score;BestPole=Pole;BestPro=Pro;BestPalm=Pal;BestWrist=W;Shoulder=S;}
        }
        const FQuat SQ(Body.RotateVector(FVector::UpVector),-Sign*FMath::DegreesToRadians(BestPro));
        Set(Cl,FTransform(SQ*Body*Reference[Cl].GetRotation(),ClRoot));
        const FQuat Palm(Across,FMath::DegreesToRadians(BestPalm));
        const FQuat HandDelta=(Palm*Delta).GetNormalized();
        const auto PalmAt=[&](int32 Id){return Support+HandDelta.RotateVector(At(Id)-RefPad);};
        const FVector Wrist=BestWrist;
        const auto Solve=RaceAnatomy::Arm(Shoulder,Wrist,FVector(-.42,Sign*BestPole,-1.),33.9,27.2);
        const FVector Along=(Wrist-Solve.Joint).GetSafeNormal(),PalmAxis=Palm.RotateVector(U0);
        const double RootError=FVector::Dist(Solve.Root,Shoulder);
        LastElbow[Side]=Angle(Solve.Root-Solve.Joint,Wrist-Solve.Joint);LastWrist[Side]=Angle(Along,PalmAxis);
#if !UE_BUILD_SHIPPING
        Debug.ReachError[Side]=RootError;Debug.Flex[Side]=Flex(Along,PalmAxis);
        Debug.Deviation[Side]=FMath::RadiansToDegrees(FMath::Atan2(Along.Dot(Across),Along.Dot(PalmAxis)));
#endif
        if(RootError>2.)return Reject(Side?TEXT("arm_reach_positive"):TEXT("arm_reach_negative"));
        if(LastElbow[Side]<15.||LastElbow[Side]>150.)return Reject(Side?TEXT("elbow_positive"):TEXT("elbow_negative"));
        if(LastWrist[Side]>60.)return Reject(Side?TEXT("wrist_positive"):TEXT("wrist_negative"));
        FTransform UP=Aim(Reference[U],At(L),Solve.Root,Solve.Joint),LP=Aim(Reference[L],At(Hand),Solve.Joint,Wrist);
        const FQuat LD=(LP.GetRotation()*Reference[L].GetRotation().Inverse()).GetNormalized();
        const auto Project=[&](const FVector& P){return (P-Along*P.Dot(Along)).GetSafeNormal();};
        const FVector V0=Project(LD.RotateVector(RefV)),V1=Project(Across);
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
        Set(Hand,FTransform(Palm*Delta*Reference[Hand].GetRotation(),Wrist));
        // Knob fingers are a separate grasp from the narrow steering rim.
        // Contact targets are outside the actual knob ellipsoid by the authored
        // V15 thin-glove digit radii; joints retain their real segment lengths.
        const double Wrap=FMath::Clamp((Reach-.85)/.15,0.,1.);
        const double GripBlend=Wrap*Wrap*(3.-2.*Wrap);
        const auto WrapDigit=[&](int32 A,int32 B,int32 E,const FVector& Root,const FVector& Direction,double Rad,bool IsThumb,bool Relaxed)
        {
            const double ALength=FVector::Dist(At(A),At(B)),BLength=FVector::Dist(At(B),At(E));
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
                for(double T:{0.,.25,.5,.75,1.}){Min=FMath::Min(Min,Clearance(FMath::Lerp(Root,Digit.Joint,T)));Min=FMath::Min(Min,Clearance(FMath::Lerp(Digit.Joint,End,T)));}
                const double Bend=Angle(Digit.Joint-Digit.Root,End-Digit.Joint);
                const double Cost=FMath::Max(0.,Rad+.04-Min)*100.+FMath::Abs(AngleStep-(IsThumb?.70:Relaxed?.50:1.0))*2.+FMath::Max(0.,Bend-(IsThumb?70.:105.))*.5;
                if(Cost<BestCost){BestCost=Cost;BestJoint=Digit.Joint;BestEnd=End;bFound=true;}
            }
            if(!bFound)return false;
            const FVector End=FMath::Lerp(PalmAt(E),BestEnd,GripBlend);
            // Solve the interpolated endpoint rather than interpolate segment
            // lengths. The free approach may have no physical contact.
            const auto Chain=RaceAnatomy::Arm(Root,End,FMath::Lerp(HandDelta.RotateVector(At(B)-At(A)),BestJoint-Root,GripBlend),ALength,BLength);
            if(FVector::Dist(Chain.Root,Root)>.3)return false;
            Set(A,Aim(Reference[A],At(B),Chain.Root,Chain.Joint));Set(B,Aim(Reference[B],At(E),Chain.Joint,End));
            const FVector ER=(End-KnobLocal).GetSafeNormal();const FVector Tangent=(Direction-ER*Direction.Dot(ER)).GetSafeNormal();
            const FQuat TipQ=FQuat::FindBetweenVectors(HandDelta.RotateVector((At(E)-At(B)).GetSafeNormal()),Tangent)*HandDelta*Reference[E].GetRotation();
            Set(E,FTransform(FQuat::Slerp(HandDelta*Reference[E].GetRotation(),TipQ,GripBlend).GetNormalized(),End));return true;
        };
        const double WheelWrap=FMath::Clamp(1.-Reach/.15,0.,1.);
        const auto WrapWheelDigit=[&](int32 J0,int32 J1,int32 J2,const FVector& Root,double Rad)
        {
            const double AL=FVector::Dist(At(J0),At(J1)),BL=FVector::Dist(At(J1),At(J2));
            const FVector EndRest=PalmAt(J2),CentreRest=WheelNearest(EndRest),Normal=(EndRest-CentreRest).GetSafeNormal();
            const FVector Out=(Root-WheelNearest(Root)).GetSafeNormal();
            double BestCost=1.e9;FVector BestJ=PalmAt(J1),BestE=EndRest;bool Found=false;
            for(double Roll:{-24.,-12.,0.,12.,24.})for(double Slide:{-.5,0.,.5})
            {
                const FVector E=WheelSurface(CentreRest+GripAxis*Slide,FQuat(GripAxis,FMath::DegreesToRadians(Roll)).RotateVector(Normal),Rad+.08);
                const auto D=RaceAnatomy::Arm(Root,E,Out,AL,BL);if(FVector::Dist(D.Root,Root)>.25)continue;
                double Clear=1.e9;for(double T:{0.,.25,.5,.75,1.}){const FVector P0=FMath::Lerp(Root,D.Joint,T),P1=FMath::Lerp(D.Joint,E,T);Clear=FMath::Min(Clear,WheelClear(P0));Clear=FMath::Min(Clear,WheelClear(P1));}
                const double Score=FMath::Max(0.,Rad-.05-Clear)*100.+FMath::Abs(Roll)*.015+FMath::Abs(Slide)*.5;
                if(Score<BestCost){BestCost=Score;BestJ=D.Joint;BestE=E;Found=true;}
            }
            if(!Found)return false;
            const FVector End=FMath::Lerp(EndRest,BestE,WheelWrap);
            const auto Chain=RaceAnatomy::Arm(Root,End,FMath::Lerp(HandDelta.RotateVector(At(J1)-At(J0)),BestJ-Root,WheelWrap),AL,BL);
            if(FVector::Dist(Chain.Root,Root)>.3)return false;
            Set(J0,Aim(Reference[J0],At(J1),Chain.Root,Chain.Joint));Set(J1,Aim(Reference[J1],At(J2),Chain.Joint,End));
            const FVector EndDir=(End-WheelNearest(End)).GetSafeNormal();FVector Tangent=EndDir.Cross(GripAxis);if(Tangent.Dot(HandDelta.RotateVector(At(J2)-At(J1)))<0.)Tangent=-Tangent;
            const FQuat Tip=FQuat::FindBetweenVectors(HandDelta.RotateVector((At(J2)-At(J1)).GetSafeNormal()),Tangent)*HandDelta*Reference[J2].GetRotation();
            Set(J2,FTransform(FQuat::Slerp(HandDelta*Reference[J2].GetRotation(),Tip,WheelWrap).GetNormalized(),End));return true;
        };
        for(int32 F=0;F<4;++F)
        {
            const int32 First=Fingers[Side][F][0];const FVector B=PalmAt(First);
            const FQuat Open(Across,FMath::DegreesToRadians(-Sign*Reach*(1.-GripBlend)*12.));
            if(GripBlend>.001)
            {
                const double Radii[]={.55,.68,.70,.68};
                if(!WrapDigit(First,Fingers[Side][F][1],Fingers[Side][F][2],B,Approach,Radii[F],false,F<2))
                {if(Reach>=.999 && F>=2)return Reject(TEXT("knob_finger_reach"));Set(First,FTransform(Open*HandDelta*Reference[First].GetRotation(),B));}
            }
            else if(WheelWrap>.001&&bMeasuredRim)
            {
                const double Radii[]={.55,.68,.70,.68};if(!WrapWheelDigit(First,Fingers[Side][F][1],Fingers[Side][F][2],B,Radii[F]))Set(First,FTransform(Open*HandDelta*Reference[First].GetRotation(),B));
            }
            else Set(First,FTransform(Open*HandDelta*Reference[First].GetRotation(),B));
        }
        const int32 T0=Thumb[Side][0],T1=Thumb[Side][1],T2=Thumb[Side][2];
        const FVector TRoot=PalmAt(T0),TEnd=PalmAt(T2);
        if(GripBlend>.001)
        {
            if(!WrapDigit(T0,T1,T2,TRoot,-Across,.76,true,false))
            {if(Reach>=.999)return Reject(TEXT("knob_thumb_reach"));Set(T0,FTransform(HandDelta*Reference[T0].GetRotation(),TRoot));}
        }
        else if(WheelWrap>.001&&bMeasuredRim&&WrapWheelDigit(T0,T1,T2,TRoot,.76)){}
        else
        {
            const auto T=RaceAnatomy::Arm(TRoot,TEnd,HandDelta.RotateVector(At(T1)-At(T0)),FVector::Dist(At(T0),At(T1)),FVector::Dist(At(T1),At(T2)));
            if(FVector::Dist(T.Root,TRoot)>.3)return Reject(Side?TEXT("thumb_positive"):TEXT("thumb_negative"));
            Set(T0,Aim(Reference[T0],At(T1),T.Root,T.Joint));Set(T1,Aim(Reference[T1],At(T2),T.Joint,TEnd));Set(T2,FTransform(HandDelta*Reference[T2].GetRotation(),TEnd));
        }
        JointGoal[Side]=Wrist;
        const int32 Hip=Leg[Side][0],Knee=Leg[Side][1],Foot=Leg[Side][2];
        // A conventional Road driver brakes with the right foot; automatic
        // left foot is parked. Toe target is the pad surface only if present.
        const double BrakeWeight=FMath::Clamp(Brake/(Brake+Gas+.08),0.,1.);
        FVector Target=Side?FMath::Lerp(ThrottlePad,BrakePad,BrakeWeight):ClutchPad;
        if(!Side && (!bManual || Shift.Clutch<.001))Target=ClutchPad-FVector(2.5,0.,3.);
        FQuat BootQ;FVector AnkleCar;
        const double Half=Side?FMath::Max(Fit.Pedals[1].HalfSize.Z,Fit.Pedals[2].HalfSize.Z):Fit.Pedals[0].HalfSize.Z;
        if(!FootPose(Target,Fit.FloorTopCm,FMath::Max(Half,5.4),AnkleCar,BootQ))return Reject(Side?TEXT("foot_support_positive"):TEXT("foot_support_negative"));
        const FVector Ankle=AnkleCar-H;
        const FVector HipAt=At(Hip);
        const auto Lower=RaceAnatomy::Arm(HipAt,Ankle,FVector(0.,Sign*.12,1.),43.5,43.0);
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
    auto* C=Figure.Get();if(!C)return;
    FString Line=FString::Printf(TEXT("family=%d car=%d frame=%lld alpha=%.5f pelvis=%s recline=%.2f wheel=%s knob=%s reach=%.5f clutch_est=%.5f failures=%u elbow=%.3f,%.3f wrist=%.3f,%.3f knee=%.3f,%.3f hand_target_err=%.6f,%.6f"),
        Family,Slot+1,Frame,Alpha,*H.ToString(),ReclineDeg,*Wheel.GetLocation().ToString(),*Knob.ToString(),Shift.Reach,Shift.Clutch,Failures,LastElbow[0],LastElbow[1],LastWrist[0],LastWrist[1],LastKnee[0],LastKnee[1],LastGripError[0],LastGripError[1]);
    const auto* D=DebugPose.Find(this);
    Line+=FString::Printf(TEXT(" fallback=%d reason=%s gate=%.3f,%.3f"),C->IsVisible()?0:1,D?*D->Failure:TEXT("no_sample"),Shift.Gate.X,Shift.Gate.Y);
    if(D)Line+=FString::Printf(TEXT(" reach_err=%.3f,%.3f flex=%.3f,%.3f deviation=%.3f,%.3f pronation=%.3f,%.3f"),D->ReachError[0],D->ReachError[1],D->Flex[0],D->Flex[1],D->Deviation[0],D->Deviation[1],D->Twist[0],D->Twist[1]);
    const auto* Asset=Cast<USkeletalMesh>(C->GetSkinnedAsset());const auto* Data=Asset?Asset->GetResourceForRendering():nullptr;
    if(C->IsVisible() && Data && !Data->LODRenderData.IsEmpty() && !Cabin.IsEmpty())
    {
        TArray<FFinalSkinVertex> V;C->GetCPUSkinnedVertices(V,0);TArray<uint32> I;Data->LODRenderData[0].MultiSizeIndexContainer.GetIndexBuffer(I);
        TArray<HumanRuntimeQA::FTri> Body,Other;const FTransform Ref=Cabin[0]->GetComponentTransform();const FTransform T=C->GetComponentTransform();
        for(int32 K=0;K+2<I.Num();K+=3)if(I[K]<uint32(V.Num())&&I[K+1]<uint32(V.Num())&&I[K+2]<uint32(V.Num()))
            Body.Emplace(Ref.InverseTransformPosition(T.TransformPosition(FVector(V[I[K]].Position))),Ref.InverseTransformPosition(T.TransformPosition(FVector(V[I[K+1]].Position))),Ref.InverseTransformPosition(T.TransformPosition(FVector(V[I[K+2]].Position))));
        int32 All=0,Pairs=0,Tris=0;
        for(int32 K=0;K<Cabin.Num();++K)
        {
            Other=HumanRuntimeQA::ReadProc(Cabin[K],Ref);
            const bool bWheel=Cabin[K]->ComponentHasTag(TEXT("RoadHumanWheel")),bSelector=Cabin[K]->ComponentHasTag(TEXT("RoadHumanSelector"));
            if(bWheel||bSelector)
            {
                const auto* Fit=RoadFitV2::Find(Family);if(!Fit)continue;
                const int32 Shifting=Fit->Wheel.Y>0.?0:1;
                for(int32 Side=0;Side<2;++Side)
                {
                    const double Reach=Fit->IsManual()&&Side==Shifting?Shift.Reach:0.;
                    if((bWheel&&Reach>.001)||(bSelector&&Reach<.999))continue;
                    const FVector Grip=bSelector?Knob:Wheel.TransformPosition(FQuat(FVector::ForwardVector,(Side?1.:-1.)*FMath::DegreesToRadians(GripStation(*Fit))).RotateVector(FVector(0.,(Side?1.:-1.)*Fit->WheelRadiusCm,0.)));
                    const FBox NearControl(Grip-FVector(8.),Grip+FVector(8.));
                    FBox HandBounds(ForceInit);
                    const auto IncludeBone=[&](int32 Id){HandBounds+=Ref.InverseTransformPosition(T.TransformPosition(C->GetBoneTransform(Id,FTransform::Identity).GetLocation()));};
                    IncludeBone(Arm[Side][2]);for(int32 F=0;F<4;++F)for(int32 J=0;J<3;++J)IncludeBone(Fingers[Side][F][J]);for(int32 J=0;J<3;++J)IncludeBone(Thumb[Side][J]);
                    HandBounds=HandBounds.ExpandBy(1.8);TArray<HumanRuntimeQA::FTri> Glove,Control;
                    for(const auto& Q:Body)if(Q.Box.Intersect(HandBounds)&&Q.Box.Intersect(NearControl))Glove.Add(Q);
                    for(const auto& Q:Other)if(Q.Box.Intersect(NearControl))Control.Add(Q);
                    const auto GripHit=HumanRuntimeQA::Compare(Glove,Control);
                    const double Gap=HumanRuntimeQA::NearestGap(Glove,Control,0,Control.Num());
                    Line+=FString::Printf(TEXT(" %s_hand%d_glove_tri=%d control_tri=%d gap=%.4f crossings=%d"),bWheel?TEXT("wheel"):TEXT("knob"),Side,Glove.Num(),Control.Num(),Gap,GripHit.Crossings);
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
                    if(Weights && !Control.IsEmpty())for(const auto& Section:LOD.RenderSections)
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
                        for(const auto& Face:Control)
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
            const TCHAR* Name=K==0?TEXT("shell"):K==1?TEXT("trim"):K==2?TEXT("glass"):TEXT("seat");
            Line+=FString::Printf(TEXT(" %s_%d_tri=%d crossings_%d=%d local_plane_span_%d=%.4f"),Name,K,R.OtherTriangles,K,R.Crossings,K,PlaneSpan);
            if(!Hits.IsEmpty())Line+=FString::Printf(TEXT(" hit_body_min_%d=%s hit_body_max_%d=%s hit_cabin_min_%d=%s hit_cabin_max_%d=%s"),K,*BodyHits.Min.ToString(),K,*BodyHits.Max.ToString(),K,*CabinHits.Min.ToString(),K,*CabinHits.Max.ToString());
            All+=R.Crossings;Pairs+=R.Pairs;Tris+=R.OtherTriangles;
        }
        // Local signed plane span is not a closed-solid penetration distance;
        // keep the component classification and don't call upholstery contact safe.
        Line+=FString::Printf(TEXT(" body_tri=%d cabin_tri=%d pairs=%d crossings=%d geometry_coverage=%d"),Body.Num(),Tris,Pairs,All,Body.Num()>0&&Tris>0?1:0);
    }
    Line+=TEXT("\n");FFileHelper::SaveStringToFile(Line,*Path,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
}
#endif
