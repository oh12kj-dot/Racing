#include "RoadSupraControlArt.h"
namespace RoadArt
{
using namespace SpectatorBody;
#include "RoadSupraToePocket.inl"
#include "RoadSupraMountedPedal.inl"
namespace
{
const FColor Metal(148,157,166,122), Rubber(36,36,38,228), Bracket(52,55,60,240);
void AddMesh(FMesh& M,const FVector* P,int32 Count,FColor C)
{
    for(int32 I=0;I<Count;++I)
    {
        const FVector& A=P[I*3];const FVector& B=P[I*3+1];const FVector& D=P[I*3+2];
        const FVector N=(B-A).Cross(D-A).GetSafeNormal();
        if(N.IsNearlyZero())continue;
        const int32 First=M.P.Num();M.Vertex(A,N,C);M.Vertex(B,N,C);M.Vertex(D,N,C);M.Tri(First,First+1,First+2);
    }
}
}
FMesh MeasuredSupraToeBoard(FColor Upholstery){FMesh M;SupraToePocket(M,Upholstery);return M;}
FMesh MeasuredSupraPedal(int32 K)
{
    FMesh M;
    if(K==1)AddMesh(M,SupraPedal1Triangles,SupraPedal1TriangleCount,Metal);
    if(K==2)AddMesh(M,SupraPedal2Triangles,SupraPedal2TriangleCount,Rubber);
    return M;
}
FMesh MeasuredSupraFixedFootwell()
{
    FMesh M;
    AddMesh(M,SupraMount1Triangles,SupraMount1TriangleCount,Bracket);
    AddMesh(M,SupraMount2Triangles,SupraMount2TriangleCount,Bracket);
    AddMesh(M,SupraDeadRestTriangles,SupraDeadRestTriangleCount,Rubber);
    return M;
}
}
