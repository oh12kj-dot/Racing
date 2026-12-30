#include "RoadZApproxArt.h"
namespace RoadArt
{
using namespace SpectatorBody;
#include "RoadZApproxSeat.inl"
#include "RoadZApproxControls.inl"

struct FZTrimFace{FVector Old[3],New[3];bool bRemove;};
#include "RoadZTrimMap.inl"
namespace
{
const FColor Fabric(52,55,60,240), Hide(41,45,50,193), Steel(120,129,138,122), Bracket(52,55,60,240), Rubber(35,36,38,228);
template <int NV,int NF>
void AppendClosed(FMesh& M,const FVector (&V)[NV],const int32 (&I)[NF][3],FColor Shade)
{
    TArray<FVector> Norm;Norm.Init(FVector::ZeroVector,NV);
    for(const auto& T:I)
    {
        const FVector N=(V[T[1]]-V[T[0]]).Cross(V[T[2]]-V[T[0]]);for(int K:T)Norm[K]+=N;
    }
    const int Start=M.P.Num();
    for(int K=0;K<NV;++K)M.Vertex(V[K],Norm[K].GetSafeNormal(),Shade);
    for(const auto& T:I)M.Tri(Start+T[0],Start+T[1],Start+T[2]);
}
void AddMesh(FMesh& M,const FVector* P,int32 Count,FColor C)
{
    for(int32 I=0;I<Count;++I)
    {
        const FVector A=P[I*3],B=P[I*3+1],D=P[I*3+2];const FVector N=(B-A).Cross(D-A).GetSafeNormal();
        if(N.IsNearlyZero())continue;const int32 V0=M.P.Num();M.Vertex(A,N,C);M.Vertex(B,N,C);M.Vertex(D,N,C);M.Tri(V0,V0+1,V0+2);
    }
}
}
bool SplitApproxZTrim(FMesh& Shared,FMesh& Original,FMesh& Candidate)
{
    // RFIT stores float vehicle-local geometry from the actual current
    // native mesh. Match unique triangle coordinates rather than using
    // cropped RFIT face indices. All-or-nothing before editing shared art.
    if(Shared.I.Num()!=ZTrimExpectedSourceFaceCount*3){UE_LOG(LogTemp,Warning,TEXT("Z approximate trim source count mismatch %d/%d"),Shared.I.Num()/3,ZTrimExpectedSourceFaceCount);return false;}
    constexpr double Cell=.1,MatchTolerance=.0005;
    const auto Key=[Cell](const FVector& P){return FIntVector(FMath::FloorToInt(P.X/Cell),FMath::FloorToInt(P.Y/Cell),FMath::FloorToInt(P.Z/Cell));};
    TSet<FIntVector> Relevant;
    for(const auto& M:ZTrimFaces)
    {
        const FIntVector Base=Key((M.Old[0]+M.Old[1]+M.Old[2])/3.);
        for(int DX=-1;DX<=1;++DX)for(int DY=-1;DY<=1;++DY)for(int DZ=-1;DZ<=1;++DZ)Relevant.Add(Base+FIntVector(DX,DY,DZ));
    }
    TMap<FIntVector,TArray<int32>> Buckets;
    for(int32 I=0;I+2<Shared.I.Num();I+=3)
    {
        const FVector Centre=(Shared.P[Shared.I[I]]+Shared.P[Shared.I[I+1]]+Shared.P[Shared.I[I+2]])/3.;
        const FIntVector CellKey=Key(Centre);if(Relevant.Contains(CellKey))Buckets.FindOrAdd(CellKey).Add(I);
    }
    struct FMatch{int32 Face=INDEX_NONE;int32 Order[3]{};};
    TArray<FMatch> Matches;Matches.Reserve(UE_ARRAY_COUNT(ZTrimFaces));TSet<int32> Claimed;
    for(const auto& M:ZTrimFaces)
    {
        const FIntVector Base=Key((M.Old[0]+M.Old[1]+M.Old[2])/3.);FMatch Match;int32 Found=0;
        for(int DX=-1;DX<=1;++DX)for(int DY=-1;DY<=1;++DY)for(int DZ=-1;DZ<=1;++DZ)
            if(const auto* Faces=Buckets.Find(Base+FIntVector(DX,DY,DZ)))for(int32 I:*Faces)
            {
                if(Claimed.Contains(I))continue;
                int32 Order[3]={INDEX_NONE,INDEX_NONE,INDEX_NONE};int32 Mask=0;
                for(int K=0;K<3;++K)for(int J=0;J<3;++J)
                    if(!(Mask&(1<<J))&&Shared.P[Shared.I[I+K]].Equals(M.Old[J],MatchTolerance)){Order[K]=J;Mask|=1<<J;break;}
                if(Mask==7){++Found;Match.Face=I;for(int K=0;K<3;++K)Match.Order[K]=Order[K];}
            }
        if(Found!=1)
        {
            UE_LOG(LogTemp,Warning,TEXT("Z approximate trim fingerprint mismatch at %d, matches=%d; preserve original cabin"),Matches.Num(),Found);return false;
        }
        Claimed.Add(Match.Face);Matches.Add(Match);
    }
    for(int32 J=0;J<Matches.Num();++J)
    {
        const auto& Info=ZTrimFaces[J];const auto& Match=Matches[J];const int32 Face=Match.Face;
        const FVector OldN=(Shared.P[Shared.I[Face+1]]-Shared.P[Shared.I[Face]]).Cross(Shared.P[Shared.I[Face+2]]-Shared.P[Shared.I[Face]]).GetSafeNormal();
        const FVector NewN=Info.bRemove?OldN:(Info.New[Match.Order[1]]-Info.New[Match.Order[0]]).Cross(Info.New[Match.Order[2]]-Info.New[Match.Order[0]]).GetSafeNormal();
        const FQuat Rotate=FQuat::FindBetweenNormals(OldN,NewN);
        const int32 O=Original.P.Num(),N=Candidate.P.Num();
        for(int K=0;K<3;++K)
        {
            const int32 V=Shared.I[Face+K];Original.P.Add(Shared.P[V]);Original.N.Add(Shared.N[V]);Original.C.Add(Shared.C[V]);Original.UV.Add(Shared.UV[V]);
            if(!Info.bRemove){Candidate.P.Add(Info.New[Match.Order[K]]);Candidate.N.Add(Rotate.RotateVector(Shared.N[V]));Candidate.C.Add(Shared.C[V]);Candidate.UV.Add(Shared.UV[V]);}
        }
        Original.I.Append({O,O+1,O+2});if(!Info.bRemove)Candidate.I.Append({N,N+1,N+2});
    }
    AddMesh(Candidate,ZColumnTriangles,ZColumnTriangleCount,FColor(31,32,35,211));
    AddMesh(Candidate,ZToeBoardTriangles,ZToeBoardTriangleCount,Fabric);
    TArray<int32> Keep;Keep.Reserve(Shared.I.Num()-Claimed.Num()*3);
    for(int32 I=0;I+2<Shared.I.Num();I+=3)if(!Claimed.Contains(I))Keep.Append({Shared.I[I],Shared.I[I+1],Shared.I[I+2]});
    Shared.I=MoveTemp(Keep);
    UE_LOG(LogTemp,Display,TEXT("Z approximate trim fingerprint %d/%d matched, legacy %d candidate %d"),Matches.Num(),int32(UE_ARRAY_COUNT(ZTrimFaces)),Original.I.Num()/3,Candidate.I.Num()/3);
    return true;
}
FMesh ApproxZPedal(int32 K)
{
    FMesh M;
    if(K==0)AddMesh(M,ZPedal0Triangles,ZPedal0TriangleCount,Steel);
    else if(K==1)AddMesh(M,ZPedal1Triangles,ZPedal1TriangleCount,Steel);
    else if(K==2)AddMesh(M,ZPedal2Triangles,ZPedal2TriangleCount,Steel);
    return M;
}
FMesh ApproxZFixedFootwell()
{
    FMesh M;AddMesh(M,ZMount0Triangles,ZMount0TriangleCount,Bracket);
    AddMesh(M,ZMount1Triangles,ZMount1TriangleCount,Bracket);
    AddMesh(M,ZMount2Triangles,ZMount2TriangleCount,Bracket);
    AddMesh(M,ZMount3Triangles,ZMount3TriangleCount,Bracket);
    AddMesh(M,ZDeadRestTriangles,ZDeadRestTriangleCount,Steel);
    return M;
}
FMesh ApproxZMountedSeat(bool bBack)
{
    FMesh M;
    if(bBack)
    {
        AppendClosed(M,ZSeatBackV,ZSeatBackI,Fabric);AppendClosed(M,ZSeatHeadV,ZSeatHeadI,Hide);
        AppendClosed(M,ZSeatHeadPostsV,ZSeatHeadPostsI,Steel);
    }
    else
    {
        AppendClosed(M,ZSeatCushionV,ZSeatCushionI,Fabric);AppendClosed(M,ZSeatRailsV,ZSeatRailsI,Steel);
    }
    return M;
}
FVector ApproxZPedalPivot(int32 K)
{
    switch(K){case 0:return ZPedal0Pivot;case 1:return ZPedal1Pivot;case 2:return ZPedal2Pivot;default:return FVector::ZeroVector;}
}
double ApproxZPedalTravel(int32 K)
{
    switch(K){case 0:return ZPedal0Travel;case 1:return ZPedal1Travel;case 2:return ZPedal2Travel;default:return 0.;}
}
FVector ApproxZPedalAnkle(int32 K,double Pressure)
{
    const FVector* P=K==0?ZPedal0Ankle:K==1?ZPedal1Ankle:K==2?ZPedal2Ankle:nullptr;
    if(!P)return FVector::ZeroVector;
    const double SampleAt=FMath::Clamp(Pressure,0.,1.)*20.;const int32 I=FMath::Min(19,FMath::FloorToInt(SampleAt));
    return FMath::Lerp(P[I],P[I+1],SampleAt-I);
}
FVector ApproxZTransferAnkle(bool bClutch,double T,double& PitchDeg)
{
    const FVector* P=bClutch?ZClutchTransferAnkle:ZBrakeTransferAnkle;
    const double* Q=bClutch?ZClutchTransferPitch:ZBrakeTransferPitch;
    const double SampleAt=FMath::Clamp(T,0.,1.)*16.;const int32 I=FMath::Min(15,FMath::FloorToInt(SampleAt));
    PitchDeg=FMath::Lerp(Q[I],Q[I+1],SampleAt-I);return FMath::Lerp(P[I],P[I+1],SampleAt-I);
}
double ZApproxClutchPressure(double Cue)
{
    const double T=FMath::Clamp((Cue-.2)/.8,0.,1.);return T*T*(3.-2.*T);
}
void ZApproxFootPose(int32 Side,double Cue,double Brake,double Gas,double Transfer,FVector& Ankle,FQuat& Boot,FVector& KneePole)
{
    const auto Ease=[](double T){T=FMath::Clamp(T,0.,1.);return T*T*(3.-2.*T);};
    double Pitch=0.;
    if(Side==0)
    {
        KneePole=FVector(39.53,-5.879,17.177);
        if(Cue<=.2)Ankle=ApproxZTransferAnkle(true,Cue/.2,Pitch);
        else Ankle=ApproxZPedalAnkle(0,ZApproxClutchPressure(Cue));
    }
    else
    {
        KneePole=FVector(39.834,5.652,16.54);
        const double T=FMath::Clamp(Transfer,0.,1.);
        Ankle=ApproxZTransferAnkle(false,T,Pitch);
        // Phase 1 is longitudinal withdrawal, phase 2 lateral motion,
        // phase 3 approach. Visible pressure offsets fade outside lateral travel.
        Ankle+=(ApproxZPedalAnkle(2,Gas)-ApproxZPedalAnkle(2,0.))*(1.-Ease(T/.3));
        Ankle+=(ApproxZPedalAnkle(1,Brake)-ApproxZPedalAnkle(1,0.))*Ease((T-.7)/.3);
    }
    Boot=FQuat(FVector::RightVector,-FMath::DegreesToRadians(Pitch));
}
}