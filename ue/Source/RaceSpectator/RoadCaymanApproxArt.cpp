#include "RoadCaymanApproxArt.h"

namespace RoadArt
{
using namespace SpectatorBody;
void AppendMoldedSeatGrid(FMesh& M,const FVector* Grid,int32 Rows,int32 Cols,const FVector& Inward,double Thickness,FColor CentreColour,FColor BolsterColour,FColor Stripe);
void AppendMoldedSeatMount(FMesh& M,const FVector* Triangles,int32 Count,FColor Colour);

namespace
{
#include "RoadCaymanApproxArt.inl"
const FColor Fabric(52,55,60,240), Hide(41,45,50,193), Metal(148,157,166,122), Rubber(36,36,38,228), Bracket(52,55,60,240);
void AddMesh(FMesh& M,const FVector* P,int32 Count,FColor C)
{
    for(int32 I=0;I<Count;++I)
    {
        const FVector A=P[I*3],B=P[I*3+1],D=P[I*3+2];const FVector N=(B-A).Cross(D-A).GetSafeNormal();
        if(N.IsNearlyZero())continue;
        const int32 V0=M.P.Num();M.Vertex(A,N,C);M.Vertex(B,N,C);M.Vertex(D,N,C);M.Tri(V0,V0+1,V0+2);
    }
}
constexpr int32 SelectorFaces=828, CapFaces=18, ShaftFaces=64, OldFaces=SelectorFaces+CapFaces+ShaftFaces;
constexpr int32 NativeTrimFaces=193294;
static_assert(CaymanApproxOldTrimTrianglesCount==OldFaces*3);
static_assert(CaymanApproxNewTrimTrianglesCount==948*3);
FVector PressureAt(const FVector* Samples,double Pressure)
{
    const double T=FMath::Clamp(Pressure,0.,1.)*20.;const int32 I=FMath::Min(19,FMath::FloorToInt(T));return FMath::Lerp(Samples[I],Samples[I+1],T-I);
}
FVector TransferAt(const FVector* Samples,const FVector* Timing,int32 Count,double T,double& PitchDeg,double& KneeDeltaDeg)
{
    T=FMath::Clamp(T,0.,1.);int32 I=0;while(I+2<Count&&Timing[I+1].X<T)++I;
    const double U=FMath::Clamp((T-Timing[I].X)/(Timing[I+1].X-Timing[I].X),0.,1.);
    PitchDeg=FMath::Lerp(Timing[I].Y,Timing[I+1].Y,U);KneeDeltaDeg=FMath::Lerp(Timing[I].Z,Timing[I+1].Z,U);
    return FMath::Lerp(Samples[I],Samples[I+1],U);
}
}

bool SplitApproxCaymanTrim(FMesh& Shared,FMesh& Original,FMesh& Candidate)
{
    // All 910 source faces individually verified against full native 04 trim
    // and the RFIT before geometry changes. The 828 selector pieces keep
    // original paint, normals, UV and winding; only their local mount moves.
    // New pocket returns and actual root-to-wheel column replace 18/64 old
    // exact source faces. Never mutate shared mesh on fingerprint failure.
    if(Shared.I.Num()!=NativeTrimFaces*3||!Original.I.IsEmpty()||!Candidate.I.IsEmpty())
    {UE_LOG(LogTemp,Warning,TEXT("Cayman approximate trim count mismatch %d/%d"),Shared.I.Num()/3,NativeTrimFaces);return false;}
    constexpr double Cell=.1,MatchTolerance=.0005;
    const auto Key=[Cell](const FVector& P){return FIntVector(FMath::FloorToInt(P.X/Cell),FMath::FloorToInt(P.Y/Cell),FMath::FloorToInt(P.Z/Cell));};
    TSet<FIntVector> Relevant;
    for(int32 K=0;K<OldFaces;++K)
    {
        const FVector* P=CaymanApproxOldTrimTriangles+K*3;const FIntVector B=Key((P[0]+P[1]+P[2])/3.);
        for(int DX=-1;DX<=1;++DX)for(int DY=-1;DY<=1;++DY)for(int DZ=-1;DZ<=1;++DZ)Relevant.Add(B+FIntVector(DX,DY,DZ));
    }
    TMap<FIntVector,TArray<int32>> Buckets;
    for(int32 I=0;I+2<Shared.I.Num();I+=3)
    {
        const FIntVector C=Key((Shared.P[Shared.I[I]]+Shared.P[Shared.I[I+1]]+Shared.P[Shared.I[I+2]])/3.);
        if(Relevant.Contains(C))Buckets.FindOrAdd(C).Add(I);
    }
    TArray<int32> Matches;Matches.Reserve(OldFaces);TSet<int32> Claimed;
    for(int32 K=0;K<OldFaces;++K)
    {
        const FVector* P=CaymanApproxOldTrimTriangles+K*3;const FIntVector B=Key((P[0]+P[1]+P[2])/3.);int32 Found=0,Face=INDEX_NONE;
        for(int DX=-1;DX<=1;++DX)for(int DY=-1;DY<=1;++DY)for(int DZ=-1;DZ<=1;++DZ)
            if(const auto* Faces=Buckets.Find(B+FIntVector(DX,DY,DZ)))for(int32 I:*Faces)
            {
                int32 Mask=0;
                for(int A=0;A<3;++A)for(int J=0;J<3;++J)if(!(Mask&(1<<J))&&Shared.P[Shared.I[I+A]].Equals(P[J],MatchTolerance)){Mask|=1<<J;break;}
                if(Mask==7){++Found;Face=I;}
            }
        if(Found!=1||Claimed.Contains(Face))
        {UE_LOG(LogTemp,Warning,TEXT("Cayman approximate trim fingerprint mismatch at %d (%d matches)"),K,Found);return false;}
        Claimed.Add(Face);Matches.Add(Face);
    }
    const FVector SelectorDelta(-1.3,-.65,0.);
    for(int32 K=0;K<Matches.Num();++K)
    {
        const int32 I=Matches[K],O=Original.P.Num(),N=Candidate.P.Num();
        for(int J=0;J<3;++J)
        {
            const int32 V=Shared.I[I+J];Original.P.Add(Shared.P[V]);Original.N.Add(Shared.N[V]);Original.C.Add(Shared.C[V]);Original.UV.Add(Shared.UV[V]);
            if(K<SelectorFaces){Candidate.P.Add(Shared.P[V]+SelectorDelta);Candidate.N.Add(Shared.N[V]);Candidate.C.Add(Shared.C[V]);Candidate.UV.Add(Shared.UV[V]);}
        }
        Original.I.Append({O,O+1,O+2});if(K<SelectorFaces)Candidate.I.Append({N,N+1,N+2});
    }
    constexpr int32 NewPocketFaces=CaymanApproxNewTrimTrianglesCount/3-SelectorFaces-ShaftFaces;
    AddMesh(Candidate,CaymanApproxNewTrimTriangles+SelectorFaces*3,NewPocketFaces,Fabric);
    AddMesh(Candidate,CaymanApproxNewTrimTriangles+(SelectorFaces+NewPocketFaces)*3,ShaftFaces,FColor(31,32,35,211));
    TArray<int32> Keep;Keep.Reserve(Shared.I.Num()-OldFaces*3);
    for(int32 I=0;I+2<Shared.I.Num();I+=3)if(!Claimed.Contains(I))Keep.Append({Shared.I[I],Shared.I[I+1],Shared.I[I+2]});
    Shared.I=MoveTemp(Keep);
    UE_LOG(LogTemp,Display,TEXT("Cayman approximate trim source %d/%d verified, legacy %d candidate %d"),Matches.Num(),OldFaces,Original.I.Num()/3,Candidate.I.Num()/3);
    return true;
}
FMesh ApproxCaymanPedal(int32 K)
{
    FMesh M;
    if(K==0)AddMesh(M,CaymanApproxPedal0Triangles,CaymanApproxPedal0TrianglesCount/3,Metal);
    if(K==1)AddMesh(M,CaymanApproxPedal1Triangles,CaymanApproxPedal1TrianglesCount/3,Metal);
    if(K==2)AddMesh(M,CaymanApproxPedal2Triangles,CaymanApproxPedal2TrianglesCount/3,Rubber);
    return M;
}
FMesh ApproxCaymanFixedFootwell()
{
    FMesh M;
    AddMesh(M,CaymanApproxMount0Triangles,CaymanApproxMount0TrianglesCount/3,Bracket);
    AddMesh(M,CaymanApproxMount1Triangles,CaymanApproxMount1TrianglesCount/3,Bracket);
    AddMesh(M,CaymanApproxMount2Triangles,CaymanApproxMount2TrianglesCount/3,Bracket);return M;
}
FMesh ApproxCaymanMountedSeat(bool bBack)
{
    FMesh M;const FColor None(0,0,0,0);
    if(bBack)
    {
        AppendMoldedSeatGrid(M,CaymanTrackMoldedBackSurface,CaymanTrackMoldedBackRows,CaymanTrackMoldedBackCols,CaymanTrackMoldedBackDirection,CaymanTrackMoldedBackThickness,Fabric,Hide,None);
        AppendMoldedSeatGrid(M,CaymanTrackMoldedHeadSurface,CaymanTrackMoldedHeadRows,CaymanTrackMoldedHeadCols,CaymanTrackMoldedHeadDirection,CaymanTrackMoldedHeadThickness,Hide,Hide,None);
        AppendMoldedSeatMount(M,CaymanTrackMoldedUpperBridgeTriangles,CaymanTrackMoldedUpperBridgeTriangleCount,Hide);
    }
    else
    {
        AppendMoldedSeatGrid(M,CaymanTrackMoldedCushionSurface,CaymanTrackMoldedCushionRows,CaymanTrackMoldedCushionCols,CaymanTrackMoldedCushionDirection,CaymanTrackMoldedCushionThickness,Fabric,Hide,None);
        AppendMoldedSeatGrid(M,CaymanTrackMoldedBaseSurface,CaymanTrackMoldedBaseRows,CaymanTrackMoldedBaseCols,CaymanTrackMoldedBaseDirection,CaymanTrackMoldedBaseThickness,Hide,Hide,None);
        AppendMoldedSeatMount(M,CaymanTrackMoldedBaseRailsTriangles,CaymanTrackMoldedBaseRailsTriangleCount,Metal);
        AppendMoldedSeatMount(M,CaymanTrackMoldedFloorTracksTriangles,CaymanTrackMoldedFloorTracksTriangleCount,Metal);
    }
    return M;
}
FVector ApproxCaymanPedalPivot(int32 K){return K==0?FVector(81.5,-48.,45.):K==1?FVector(81.5,-37.,45.):K==2?FVector(81.5,-26.,18.45):FVector::ZeroVector;}
FVector ApproxCaymanPedalCentre(int32 K){return K==0?FVector(74.5,-48.,31.):K==1?FVector(76.5,-37.,31.):K==2?FVector(77.5,-26.,25.):FVector::ZeroVector;}
FVector ApproxCaymanPedalHalf(int32 K){return K==0||K==1?FVector(.82,3.24,3.5):K==2?FVector(.65,3.,5.8):FVector::ZeroVector;}
double ApproxCaymanPedalTravel(int32 K){return K==0||K==1?-12.:K==2?8.:0.;}
FVector ApproxCaymanFootPose(int32 K,double Pressure)
{
    if(!FMath::IsFinite(Pressure))return FVector::ZeroVector;
    return K==0?PressureAt(CaymanApproxPedal0Ankles,Pressure):K==1?PressureAt(CaymanApproxPedal1Ankles,Pressure):K==2?PressureAt(CaymanApproxPedal2Ankles,Pressure):FVector::ZeroVector;
}
FVector ApproxCaymanTransferAnkle(bool bClutch,double T,double& PitchDeg,double& KneeDeltaDeg)
{
    if(!FMath::IsFinite(T)){PitchDeg=KneeDeltaDeg=0.;return FVector::ZeroVector;}
    return bClutch?TransferAt(CaymanApproxClutchApproachAnkles,CaymanApproxClutchApproachTimingPitchKnee,CaymanApproxClutchApproachAnklesCount,T,PitchDeg,KneeDeltaDeg):TransferAt(CaymanApproxGasToBrakeAnkles,CaymanApproxGasToBrakeTimingPitchKnee,CaymanApproxGasToBrakeAnklesCount,T,PitchDeg,KneeDeltaDeg);
}
void ApproxCaymanShiftArmPreference(int32 Side,double GateX,double GateY,double& LeanDeg,double& ProtractionDeg,double& Pole)
{
    // Exact sampled steering-side and shift-side preferences for the H gate
    // corners and two forward midpoints. Smooth interpolation is diagnostic
    // until actual approach, hold, release have passed the runtime proof.
    const double U=FMath::Clamp(GateX/2.7,0.,1.);LeanDeg=3.+4.*U*U*(3.-2.*U);
    ProtractionDeg=0.;Pole=-.45;if(Side!=1)return;
    if(GateY<=0.){ProtractionDeg=5.*FMath::Clamp((GateX-1.35)/1.35,0.,1.);Pole=FMath::Lerp(-.2,-.45,FMath::Clamp((GateX-1.35)/1.35,0.,1.));}
    else {ProtractionDeg=5.*FMath::Clamp(GateX/1.35,0.,1.);Pole=FMath::Lerp(-.45,-.2,FMath::Clamp((GateX+2.7)/2.7,0.,1.));}
}
}
