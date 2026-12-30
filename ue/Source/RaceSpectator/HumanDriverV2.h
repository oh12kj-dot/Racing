#pragma once
#include "CoreMinimal.h"

// Adult garment-rear surface measured in the 20-degree seat frame.
// Contact panel is offset 0.30 cm behind the observed cloth envelope.
namespace HumanSeatFit
{
    // 3.5 mm padding relief: actual skinned upper-back exceeded the allowed 3mm contact by at most 2.16mm.
    constexpr double BackReliefCm=.35;
    constexpr double Rows[10]={3.,8.,13.,18.,23.,28.,33.,38.,43.,48.};
    constexpr double Cols[5]={-16.,-8.,0.,8.,16.};
    constexpr double Back[10][5]={
        {-9.12,-13.41,-14.05,-13.27,-9.05},
        {-8.56,-12.46,-13.09,-12.43,-8.53},
        {-5.53,-10.93,-11.79,-10.99,-6.05},
        {-6.69,-11.33,-12.26,-11.62,-6.66},
        {-7.40,-12.31,-13.33,-12.08,-7.61},
        {-8.78,-12.84,-13.57,-12.74,-8.34},
        {-9.40,-13.13,-13.73,-13.07,-9.22},
        {-9.10,-12.08,-13.16,-12.03,-8.64},
        {-8.31,-10.98,-10.81,-10.91,-8.63},
        {-7.02,-9.06,-9.63,-9.24,-6.88}
    };
    // glTF authored lateral axis is reflected by UE Interchange. Preserve the
    // asymmetric measured garment contour in actual vehicle space.
    inline double PhysicalColumn(int32 Col){return -Cols[Col];}
    // Signed distance from actual Crest's 16-edge stock rim cross-section.
    // Used only for the explicit QA CPU-skin readback at runtime.
    inline TOptional<double> GripGap(const FVector& P)
    {
        const double Zs[]={-6.1,-5.6,-4.8,-3.6,-2.,0.,1.7,3.4,4.65,5.22,5.57};
        if(P.Z<Zs[0] || P.Z>Zs[10])return {};
        int32 I=0;while(I<9 && Zs[I+1]<P.Z)++I;
        const double U=(P.Z-Zs[I])/(Zs[I+1]-Zs[I]),Sign=P.Y>=0.?1.:-1.;
        const auto Row=[&](double Z,int32 K)
        {
            const double End=FMath::Pow(FMath::Abs(Z+.25)/5.87,4.),Radius=1.35+.31*FMath::Square(Z/5.9)-.57*End;
            const double A=K*PI/8.;return FVector2D(.32*Z+Radius*1.17*FMath::Cos(A),Sign*(12.18-1.55*End)+Radius*FMath::Sin(A));
        };
        const auto At=[&](int32 K){return FMath::Lerp(Row(Zs[I],K),Row(Zs[I+1],K),U);};
        bool bInside=true;double Distance=1000.;const FVector2D V(P.X,P.Y);
        for(int32 K=0;K<16;++K)
        {
            const FVector2D A=At(K),B=At((K+1)%16),E=B-A,D=V-A;
            if(E.X*D.Y-E.Y*D.X<0.)bInside=false;
            const double T=FMath::Clamp(FVector2D::DotProduct(D,E)/E.SizeSquared(),0.,1.);
            Distance=FMath::Min(Distance,(D-E*T).Size());
        }
        return bInside?-Distance:Distance;
    }
    // Signed blade separation in paddle-component coordinates. Rounded
    // octagonal bevel matches FShape::Enclosure for the original Crest blade.
    inline double PaddleGap(const FVector& P,int32 Side)
    {
        const double Sign=Side?1.:-1.;
        const FVector BladeCenter(-.01,Sign*3.60,-.04);
        const FVector Q=FQuat(FVector::ForwardVector,Sign*.23).RotateVector(P-BladeCenter);
        const double Inset=.23*.72*FMath::Clamp((FMath::Abs(Q.Z)-(3.25-.23))/.23,0.,1.);
        const double HX=.49-Inset,HY=2.45-Inset,K=FMath::Min(.56,FMath::Min(HX,HY)*.75);
        return FMath::Max(FMath::Max(FMath::Abs(Q.X)-HX,FMath::Abs(Q.Y)-HY),
            FMath::Max(FMath::Abs(Q.Z)-3.25,(FMath::Abs(Q.X)+FMath::Abs(Q.Y)-(HX+HY-K))/FMath::Sqrt(2.)));
    }
    inline double Surface(double Y,double Z)
    {
        const double R=FMath::Clamp((Z-Rows[0])/5.,0.,9.);
        const double C=FMath::Clamp((-Y-Cols[0])/8.,0.,4.);
        const int32 I=FMath::Min(FMath::FloorToInt(R),8),J=FMath::Min(FMath::FloorToInt(C),3);
        // Same two triangles as FShape::Skin (diagonal top-left to bottom-right).
        const double U=R-I,V=C-J,A=Back[I][J],B=Back[I][J+1],D=Back[I+1][J+1],E=Back[I+1][J];
        return (U>=V ? A+(E-A)*U+(D-E)*V : A+(B-A)*V+(D-B)*U)-BackReliefCm;
    }
}

class UPoseableMeshComponent;
class UStaticMeshComponent;
class USkeletalMesh;

/** Experimental Crest-only adult driver. All calculations are in vehicle-local cm.
 * Reference asset frame is verified before enabling any changed cabin geometry. */
struct FHumanDriverV2
{
    TWeakObjectPtr<UPoseableMeshComponent> Mesh;
    TArray<FTransform> RefLocal, RefComponent;
    // Reused storage; all elements are overwritten from the absolute reference
    // each frame (not stateful animation). Avoid per-car/per-frame allocations.
    TArray<FTransform> PoseScratch,LocalScratch;
    TArray<uint8> OverrideScratch;
    TArray<FVector> CrownOffsets;
    TArray<int32> Parents;
    TMap<FName,int32> Bones;
    FVector Pelvis=FVector::ZeroVector;
    int32 PelvisBone=INDEX_NONE,HeadBone=INDEX_NONE,SpineLowerBone=INDEX_NONE,NeckBone=INDEX_NONE;
    int32 UpperBone[2]={},ForearmBone[2]={},HandBone[2]={},ThighBone[2]={},ShinBone[2]={},FootBone[2]={};
    int32 PaddleDistal[2][2]={{INDEX_NONE,INDEX_NONE},{INDEX_NONE,INDEX_NONE}};
    double LastWristDeg[2]={},LastElbowDeg[2]={},LastKneeDeg[2]={};
    #if !UE_BUILD_SHIPPING
    // Bounded, explicit QA only. Record exact whole-second frames, including
    // re-entered seek locations; no product allocations or per-frame logs.
    TMap<int64,TArray<FTransform>> SeekSamples;
    int32 SeekRepeated=0;double SeekMaxCm=0.,SeekMaxDeg=0.;
    int32 MotionSamples=0,BodyScaleCounts[5]={},NonzeroRequested=0,InitialLimitCounts[3]={};
    double LastHandTargetError=0.; FRotator LastBodyLean=FRotator::ZeroRotator; FVector LastNeckPoint=FVector::ZeroVector;
    double MaxRequestedShift=0.,MaxActualShift=0.,MaxRequestedLeanDeg=0.,MaxActualLeanDeg=0.,BodyScaleSum=0.,ForeScaleSum=0.,LateralScaleSum=0.;
    void ResetMotionQA();
    void CheckSeekSample(int64 Frame,double Alpha);
    #endif
    // Development-only diagnostic V17 calibrated style. INDEX_NONE preserves the V15 path.
    int32 CalibratedStyle=INDEX_NONE;
#if !UE_BUILD_SHIPPING
    int32 CalibratedGripBoneIds[2][16]={};
    bool bCalibratedPaddleUnsupported=false;
#endif
    bool Bind(UStaticMeshComponent* Parent,USkeletalMesh* Asset,const FVector& InPelvis,int32 InCalibratedStyle=INDEX_NONE);
    bool IsBound() const {return Mesh.IsValid();}
    void SetPoseVisible(bool bVisible);
    bool Apply(const FVector& Wheel,const FQuat& Turn,const FVector& BodyShift,const FQuat& Lean,
               const FQuat& Look,const FVector& HeadShift,const FVector* PedalPivot,const FQuat* Press,int32 ShiftSide,double ShiftPull,
               bool bArticulated=false,const FQuat& NeckFlex=FQuat::Identity,double AdjustedPaddleApproach=-1.);
};
