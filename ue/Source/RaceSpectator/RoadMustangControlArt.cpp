#include "RoadMustangControlArt.h"
namespace RoadArt
{
using namespace SpectatorBody;
#include "RoadMustangMountedPedal.inl"
namespace
{
const FColor Metal(148,157,166,122), Rubber(36,36,38,228), Bracket(52,55,60,240);
void AddMesh(FMesh& M,const FVector* P,int32 Count,FColor C)
{
    for(int32 I=0;I<Count;++I)
    {
        const FVector A=P[I*3],B=P[I*3+1],D=P[I*3+2];const FVector N=(B-A).Cross(D-A).GetSafeNormal();
        if(N.IsNearlyZero())continue;const int32 V0=M.P.Num();M.Vertex(A,N,C);M.Vertex(B,N,C);M.Vertex(D,N,C);M.Tri(V0,V0+1,V0+2);
    }
}
}
FMesh MeasuredMustangPedal(int32 K)
{
    FMesh M;if(K==0)AddMesh(M,MustangPedal0Triangles,MustangPedal0TriangleCount,Metal);
    if(K==1)AddMesh(M,MustangPedal1Triangles,MustangPedal1TriangleCount,Metal);
    if(K==2)AddMesh(M,MustangPedal2Triangles,MustangPedal2TriangleCount,Rubber);return M;
}
FMesh MeasuredMustangFixedFootwell()
{
    FMesh M;AddMesh(M,MustangMount0Triangles,MustangMount0TriangleCount,Bracket);
    AddMesh(M,MustangMount1Triangles,MustangMount1TriangleCount,Bracket);AddMesh(M,MustangMount2Triangles,MustangMount2TriangleCount,Bracket);return M;
}
}
