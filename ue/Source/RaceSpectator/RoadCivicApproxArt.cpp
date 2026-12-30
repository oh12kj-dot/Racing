#include "RoadCivicApproxArt.h"
namespace RoadArt
{
using namespace SpectatorBody;
#include "RoadCivicApproxSeat.inl"
#include "RoadCivicApproxControls.inl"
struct FCivicApproxTrimFace {int32 Face; FVector Old[3],New[3];bool bRemove;};
#include "RoadCivicApproxTrimMap.inl"
namespace
{
const FColor Fabric(52,55,60,240), Hide(41,45,50,193), Steel(120,129,138,122), Bracket(52,55,60,240), Rubber(35,36,38,228);
void AddMesh(FMesh& M,const FVector* P,int32 Count,FColor C)
{
    for(int32 I=0;I<Count;++I)
    {
        const FVector A=P[I*3],B=P[I*3+1],D=P[I*3+2];
        const FVector N=(B-A).Cross(D-A).GetSafeNormal();
        if(N.IsNearlyZero())continue;
        const int32 S=M.P.Num();M.Vertex(A,N,C);M.Vertex(B,N,C);M.Vertex(D,N,C);M.Tri(S,S+1,S+2);
    }
}
template<int NV,int NF>
void AppendClosed(FMesh& M,const FVector (&V)[NV],const int32 (&I)[NF][3],FColor Shade)
{
    TArray<FVector> Norm;Norm.Init(FVector::ZeroVector,NV);
    for(const auto& T:I)
    {
        const FVector N=(V[T[1]]-V[T[0]]).Cross(V[T[2]]-V[T[0]]);
        for(int K:T)Norm[K]+=N;
    }
    const int Start=M.P.Num();
    for(int K=0;K<NV;++K)M.Vertex(V[K],Norm[K].GetSafeNormal(),Shade);
    for(const auto& T:I)M.Tri(Start+T[0],Start+T[1],Start+T[2]);
}
void AppendGrid(FMesh& M,const FVector* P,int32 Rows,int32 Cols,FColor Shade,FColor EdgeShade)
{
    // Exact closed_grid fixture topology, including original second skin layer.
    const int32 Count=Rows*Cols,Start=M.P.Num();
    TArray<FIntVector> Faces;
    for(int32 R=0;R<Rows-1;++R)for(int32 K=0;K<Cols-1;++K)
    {
        const int32 A=R*Cols+K,C=A+Cols;
        Faces.Add(FIntVector(A,C,A+1));Faces.Add(FIntVector(A+1,C,C+1));Faces.Add(FIntVector(A+Count,A+1+Count,C+Count));Faces.Add(FIntVector(A+1+Count,C+1+Count,C+Count));
    }
    TArray<int32> Edge;for(int32 K=0;K<Cols;++K)Edge.Add(K);
    for(int32 R=1;R<Rows;++R)Edge.Add(R*Cols+Cols-1);
    for(int32 K=Cols-2;K>=0;--K)Edge.Add((Rows-1)*Cols+K);
    for(int32 R=Rows-2;R>0;--R)Edge.Add(R*Cols);
    for(int32 I=0;I<Edge.Num();++I)
    {
        const int32 A=Edge[I],C=Edge[(I+1)%Edge.Num()];
        Faces.Add(FIntVector(A,A+Count,C));Faces.Add(FIntVector(C,A+Count,C+Count));
    }
    TArray<FVector> Norm;Norm.Init(FVector::ZeroVector,Count*2);
    for(const auto& T:Faces)
    {
        const FVector N=(P[T.Y]-P[T.X]).Cross(P[T.Z]-P[T.X]);Norm[T.X]+=N;Norm[T.Y]+=N;Norm[T.Z]+=N;
    }
    for(int32 I=0;I<Count*2;++I)
    {
        const int32 Col=I%Cols;const bool Bolster=FMath::Abs(2.*double(Col)/double(Cols-1)-1.)>.72;
        M.Vertex(P[I],Norm[I].GetSafeNormal(),I>=Count||Bolster?EdgeShade:Shade);
    }
    for(const auto& T:Faces)M.Tri(Start+T.X,Start+T.Y,Start+T.Z);
}
}
bool SplitApproxCivicTrim(FMesh& Shared,FMesh& Original,FMesh& Candidate)
{
    // Full-native face identity; all-or-nothing before editing the shared
    // mesh. Authoring/face order changes must regenerate measured fixture.
    if(Shared.I.Num()!=CivicApproxTrimExpectedSourceFaceCount*3)return false;
    for(const auto& Info:CivicApproxTrimFaces)
    {
        const int32 Face=Info.Face*3;
        for(int32 K=0;K<3;++K)
            if(!Shared.P[Shared.I[Face+K]].Equals(Info.Old[K],.0005))
            {
                UE_LOG(LogTemp,Warning,TEXT("Civic approximate trim fingerprint mismatch at face %d; preserve original cabin"),Info.Face);return false;
            }
    }
    TArray<bool> Claimed;Claimed.Init(false,CivicApproxTrimExpectedSourceFaceCount);
    for(const auto& Info:CivicApproxTrimFaces)
    {
        const int32 Face=Info.Face*3;Claimed[Info.Face]=true;
        const FVector OldN=(Info.Old[1]-Info.Old[0]).Cross(Info.Old[2]-Info.Old[0]).GetSafeNormal();
        const FVector NewN=Info.bRemove?OldN:(Info.New[1]-Info.New[0]).Cross(Info.New[2]-Info.New[0]).GetSafeNormal();
        const FQuat Rotate=OldN.IsNearlyZero()||NewN.IsNearlyZero()?FQuat::Identity:FQuat::FindBetweenNormals(OldN,NewN);
        const int32 O=Original.P.Num(),N=Candidate.P.Num();
        for(int32 K=0;K<3;++K)
        {
            const int32 V=Shared.I[Face+K];Original.P.Add(Shared.P[V]);Original.N.Add(Shared.N[V]);Original.C.Add(Shared.C[V]);Original.UV.Add(Shared.UV[V]);
            if(!Info.bRemove){Candidate.P.Add(Info.New[K]);Candidate.N.Add(Rotate.RotateVector(Shared.N[V]));Candidate.C.Add(Shared.C[V]);Candidate.UV.Add(Shared.UV[V]);}
        }
        Original.I.Append({O,O+1,O+2});
        if(!Info.bRemove)Candidate.I.Append({N,N+1,N+2});
    }
    AddMesh(Candidate,CivicApproxToeTriangles,CivicApproxToeTriangleCount,Fabric);
    AddMesh(Candidate,CivicApproxColumnTriangles,CivicApproxColumnTriangleCount,FColor(31,32,35,211));
    AddMesh(Candidate,CivicApproxFloorTriangles,CivicApproxFloorTriangleCount,Fabric);
    AddMesh(Candidate,CivicApproxFlankTriangles,CivicApproxFlankTriangleCount,Hide);
    TArray<int32> Keep;Keep.Reserve(Shared.I.Num()-UE_ARRAY_COUNT(CivicApproxTrimFaces)*3);
    for(int32 I=0;I<Shared.I.Num();I+=3)if(!Claimed[I/3])Keep.Append({Shared.I[I],Shared.I[I+1],Shared.I[I+2]});
    Shared.I=MoveTemp(Keep);
    UE_LOG(LogTemp,Display,TEXT("Civic approximate trim fingerprint %d/%d matched, legacy %d candidate %d"),int32(UE_ARRAY_COUNT(CivicApproxTrimFaces)),int32(UE_ARRAY_COUNT(CivicApproxTrimFaces)),Original.I.Num()/3,Candidate.I.Num()/3);
    return true;
}
FMesh ApproxCivicPedal(int32 K)
{
    FMesh M;
    if(K==0)AddMesh(M,CivicApproxPedal0Triangles,CivicApproxPedal0TriangleCount,Steel);
    if(K==1)AddMesh(M,CivicApproxPedal1Triangles,CivicApproxPedal1TriangleCount,Steel);
    if(K==2)AddMesh(M,CivicApproxPedal2Triangles,CivicApproxPedal2TriangleCount,Rubber);
    return M;
}
FMesh ApproxCivicFixedFootwell()
{
    FMesh M;AddMesh(M,CivicApproxMount0Triangles,CivicApproxMount0TriangleCount,Bracket);
    AddMesh(M,CivicApproxMount1Triangles,CivicApproxMount1TriangleCount,Bracket);
    AddMesh(M,CivicApproxMount2Triangles,CivicApproxMount2TriangleCount,Bracket);
    return M;
}
FMesh ApproxCivicMountedSeat(bool bBack)
{
    FMesh M;
    if(bBack)
    {
        AppendGrid(M,CivicApproxOemBackVertices,CivicApproxOemBackRows,CivicApproxOemBackCols,Fabric,Hide);
        AppendGrid(M,CivicApproxOemHeadVertices,CivicApproxOemHeadRows,CivicApproxOemHeadCols,Hide,Hide);
    }
    else
    {
        AppendGrid(M,CivicApproxOemCushionVertices,CivicApproxOemCushionRows,CivicApproxOemCushionCols,Fabric,Hide);
        AppendClosed(M,CivicApproxOemRailVertices,CivicApproxOemRailTriangles,Steel);
    }
    return M;
}
FVector ApproxCivicPedalPivot(int32 K)
{
    switch(K){case 0:return CivicApproxPedal0Pivot;case 1:return CivicApproxPedal1Pivot;case 2:return CivicApproxPedal2Pivot;default:return FVector::ZeroVector;}
}
double ApproxCivicPedalTravel(int32 K)
{
    switch(K){case 0:return CivicApproxPedal0Travel;case 1:return CivicApproxPedal1Travel;case 2:return CivicApproxPedal2Travel;default:return 0.;}
}
FVector ApproxCivicPedalCentre(int32 K)
{
    switch(K){case 0:return FVector(89.3,25.7,41.);case 1:return FVector(89.4,36.8,40.4);case 2:return FVector(94.5,47.7,39.);default:return FVector::ZeroVector;}
}
FVector ApproxCivicPedalHalf(int32 K)
{
    return K==2?FVector(2.5,5.1,.6):FVector(3.1,3.2,.6);
}
double CivicApproxPadTiltDegrees(){return -30.;}
#include "RoadCivicApproxMotion.inl"
}

