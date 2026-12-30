#include "RoadCamaroApproxArt.h"

namespace RoadArt
{
using namespace SpectatorBody;
void AppendMoldedSeatGrid(FMesh& M,const FVector* Grid,int32 Rows,int32 Cols,const FVector& Inward,double Thickness,FColor CentreColour,FColor BolsterColour,FColor Stripe);
void AppendMoldedSeatMount(FMesh& M,const FVector* Triangles,int32 Count,FColor Colour);

namespace
{
#include "RoadCamaroApproxArt.inl"
const FColor Fabric(52,55,60,240), Hide(41,45,50,193), Metal(148,157,166,122), Rubber(36,36,38,228), Bracket(52,55,60,240);
void AddMesh(FMesh& M,const FVector* P,int32 Count,FColor C)
{
    for(int32 I=0;I<Count;++I)
    {
        const FVector A=P[I*3],B=P[I*3+1],D=P[I*3+2];
        const FVector N=(B-A).Cross(D-A).GetSafeNormal();
        if(N.IsNearlyZero())continue;
        const int32 V0=M.P.Num();
        M.Vertex(A,N,C);M.Vertex(B,N,C);M.Vertex(D,N,C);
        M.Tri(V0,V0+1,V0+2);
    }
}
bool SameTriangle(const FMesh& Mesh,int32 I,const FVector (&Old)[3])
{
    constexpr double MatchTolerance=.0005;
    int32 Mask=0;
    for(int K=0;K<3;++K)for(int J=0;J<3;++J)
        if(!(Mask&(1<<J))&&Mesh.P[Mesh.I[I+K]].Equals(Old[J],MatchTolerance))
        {
            Mask|=1<<J;
            break;
        }
    return Mask==7;
}
}

bool SplitApproxCamaroTrim(FMesh& Shared,FMesh& Original,FMesh& Candidate)
{
    // Full native trim contains zero of the 954 exact authored pedal faces:
    // all three are detached DriverPedals, so no static face should be removed.
    // Guard the source count and exact unique native floor/toe-wall triangles
    // around the support rails and new suspended pedal mounts before binding.
    if(Shared.I.Num()!=CamaroApproxSourceTrimFaces*3||!Original.I.IsEmpty()||!Candidate.I.IsEmpty())
    {
        UE_LOG(LogTemp,Warning,TEXT("Camaro approximate trim count mismatch %d/%d; keep legacy interior"),Shared.I.Num()/3,CamaroApproxSourceTrimFaces);
        return false;
    }
    constexpr double Cell=.1;
    const auto Key=[Cell](const FVector& P){return FIntVector(FMath::FloorToInt(P.X/Cell),FMath::FloorToInt(P.Y/Cell),FMath::FloorToInt(P.Z/Cell));};
    TSet<FIntVector> Relevant;
    for(const auto& F:CamaroApproxTrimFingerprint)
    {
        const auto Base=Key((F[0]+F[1]+F[2])/3.);
        for(int DX=-1;DX<=1;++DX)for(int DY=-1;DY<=1;++DY)for(int DZ=-1;DZ<=1;++DZ)
            Relevant.Add(Base+FIntVector(DX,DY,DZ));
    }
    TMap<FIntVector,TArray<int32>> Buckets;
    for(int32 I=0;I+2<Shared.I.Num();I+=3)
    {
        const auto CellKey=Key((Shared.P[Shared.I[I]]+Shared.P[Shared.I[I+1]]+Shared.P[Shared.I[I+2]])/3.);
        if(Relevant.Contains(CellKey))Buckets.FindOrAdd(CellKey).Add(I);
    }
    int32 Matched=0;
    TSet<int32> Claimed;
    for(const auto& F:CamaroApproxTrimFingerprint)
    {
        const auto Base=Key((F[0]+F[1]+F[2])/3.);int32 Found=0,Face=INDEX_NONE;
        for(int DX=-1;DX<=1;++DX)for(int DY=-1;DY<=1;++DY)for(int DZ=-1;DZ<=1;++DZ)
            if(const auto* Faces=Buckets.Find(Base+FIntVector(DX,DY,DZ)))for(int32 I:*Faces)
                if(!Claimed.Contains(I)&&SameTriangle(Shared,I,F)){++Found;Face=I;}
        if(Found!=1)
        {
            UE_LOG(LogTemp,Warning,TEXT("Camaro approximate trim fingerprint failed at %d (%d matches); keep legacy interior"),Matched,Found);
            return false;
        }
        Claimed.Add(Face);++Matched;
    }
    UE_LOG(LogTemp,Display,TEXT("Camaro approximate trim source %d/%d verified, no trim removed"),Matched,int32(UE_ARRAY_COUNT(CamaroApproxTrimFingerprint)));
    return true;
}
FMesh ApproxCamaroPedal(int32 K)
{
    FMesh M;
    if(K==0)AddMesh(M,CamaroMountedPedal0Triangles,CamaroMountedPedal0TriangleCount,Metal);
    if(K==1)AddMesh(M,CamaroMountedPedal1Triangles,CamaroMountedPedal1TriangleCount,Metal);
    if(K==2)AddMesh(M,CamaroMountedPedal2Triangles,CamaroMountedPedal2TriangleCount,Rubber);
    return M;
}
FMesh ApproxCamaroFixedFootwell()
{
    FMesh M;
    AddMesh(M,CamaroMountedMount0Triangles,CamaroMountedMount0TriangleCount,Bracket);
    AddMesh(M,CamaroMountedMount1Triangles,CamaroMountedMount1TriangleCount,Bracket);
    AddMesh(M,CamaroMountedMount2Triangles,CamaroMountedMount2TriangleCount,Bracket);
    return M;
}
FMesh ApproxCamaroMountedSeat(bool bBack)
{
    FMesh M;const FColor None(0,0,0,0);
    if(bBack)
        AppendMoldedSeatGrid(M,CamaroMountedBackSurface,CamaroMountedBackRows,CamaroMountedBackCols,FVector(-1.,0.,0.),CamaroMountedBackThickness,Fabric,Hide,None);
    else
    {
        AppendMoldedSeatGrid(M,CamaroMountedCushionSurface,CamaroMountedCushionRows,CamaroMountedCushionCols,FVector(0.,0.,-1.),CamaroMountedCushionThickness,Fabric,Hide,None);
        AppendMoldedSeatMount(M,CamaroMountedRailsTriangles,CamaroMountedRailsTriangleCount,Metal);
    }
    return M;
}
FVector ApproxCamaroPedalPivot(int32 K)
{
    return K==0?CamaroMountedPedal0Pivot:K==1?CamaroMountedPedal1Pivot:K==2?CamaroMountedPedal2Pivot:FVector::ZeroVector;
}
FVector ApproxCamaroPedalCentre(int32 K)
{
    return K==0?CamaroMountedCentre0:K==1?CamaroMountedCentre1:K==2?CamaroMountedCentre2:FVector::ZeroVector;
}
FVector ApproxCamaroPedalHalf(int32 K)
{
    return K==0?CamaroMountedHalf0:K==1?CamaroMountedHalf1:K==2?CamaroMountedHalf2:FVector::ZeroVector;
}
double ApproxCamaroPedalTravel(int32 K)
{
    return K==0?CamaroMountedPedal0Travel:K==1?CamaroMountedPedal1Travel:K==2?CamaroMountedPedal2Travel:0.;
}
FVector ApproxCamaroFootPose(int32 K,double Pressure)
{
    if(!FMath::IsFinite(Pressure))return FVector::ZeroVector;
    if(K==0)return CamaroTransferSample(CamaroMountedAnkle0,Pressure);
    if(K==1)return CamaroTransferSample(CamaroMountedAnkle1,Pressure);
    if(K==2)return CamaroTransferSample(CamaroMountedAnkle2,Pressure);
    return FVector::ZeroVector;
}
FVector ApproxCamaroClutchReadyToReleased(double T)
{
    return FMath::IsFinite(T)?CamaroClutchReadyToReleased(T):FVector::ZeroVector;
}
FVector ApproxCamaroReleasedGasToBrake(double T)
{
    return FMath::IsFinite(T)?CamaroReleasedGasToBrake(T):FVector::ZeroVector;
}
}
