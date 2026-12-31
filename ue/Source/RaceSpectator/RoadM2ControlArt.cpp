#include "RoadM2ControlArt.h"
namespace RoadArt
{
using namespace SpectatorBody;
#include "RoadM2ToePocket.inl"
#include "RoadM2MountedPedal.inl"
namespace
{
const FColor Metal(148,157,166,122), Rubber(36,36,38,228), Bracket(52,55,60,240);
void AddMesh(FMesh& M,const FVector* P,int32 Count,FColor C)
{
    for(int32 I=0;I<Count;++I)
    {
        const FVector A=P[I*3],B=P[I*3+1],D=P[I*3+2];const FVector N=(B-A).Cross(D-A).GetSafeNormal();
        if(N.IsNearlyZero())continue;
        const int32 V0=M.P.Num();M.Vertex(A,N,C);M.Vertex(B,N,C);M.Vertex(D,N,C);M.Tri(V0,V0+1,V0+2);
    }
}
}
FMesh MeasuredM2ToeBoard(FColor Upholstery){FMesh M;M2ToePocket(M,Upholstery);return M;}
FMesh MeasuredM2Pedal(int32 K)
{
    FMesh M;if(K==0)AddMesh(M,M2Pedal0Triangles,M2Pedal0TriangleCount,Metal);
    if(K==1)AddMesh(M,M2Pedal1Triangles,M2Pedal1TriangleCount,Metal);
    if(K==2)AddMesh(M,M2Pedal2Triangles,M2Pedal2TriangleCount,Rubber);
    return M;
}
FMesh MeasuredM2FixedFootwell()
{
    FMesh M;AddMesh(M,M2Mount0Triangles,M2Mount0TriangleCount,Bracket);
    AddMesh(M,M2Mount1Triangles,M2Mount1TriangleCount,Bracket);AddMesh(M,M2Mount2Triangles,M2Mount2TriangleCount,Bracket);return M;
}
}
