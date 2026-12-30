#include "RoadZR1MountedArt.h"
namespace RoadArt
{
using namespace SpectatorBody;
// Share existing exact molded grid topology, keep the large geometry tables
// in this dedicated TU rather than recompiling previously proved seats.
void AppendMoldedSeatGrid(FMesh& M,const FVector* Grid,int32 Rows,int32 Cols,const FVector& Inward,double Thickness,FColor CentreColour,FColor BolsterColour,FColor Stripe);
void AppendMoldedSeatMount(FMesh& M,const FVector* Triangles,int32 Count,FColor Colour);
#include "RoadZR1CompactMountedControls.inl"
#include "RoadZR1CompactMountedSeat.inl"
#include "RoadZR1CompactMountedSeatMount.inl"
namespace
{
const FColor Metal(148,157,166,122), Rubber(36,36,38,228), Bracket(52,55,60,240), Fabric(52,55,60,240), Hide(41,45,50,193), Steel(148,157,166,122);
void AddMesh(FMesh& M,const FVector* P,int32 Count,FColor C)
{
    for(int32 I=0;I<Count;++I)
    {
        const FVector A=P[I*3],B=P[I*3+1],D=P[I*3+2];const FVector N=(B-A).Cross(D-A).GetSafeNormal();
        if(N.IsNearlyZero())continue;const int32 V0=M.P.Num();M.Vertex(A,N,C);M.Vertex(B,N,C);M.Vertex(D,N,C);M.Tri(V0,V0+1,V0+2);
    }
}
}
FMesh MeasuredZR1Pedal(int32 K)
{
    FMesh M;if(K==1)AddMesh(M,ZR1CompactPedal1Triangles,ZR1CompactPedal1TriangleCount,Metal);
    if(K==2)AddMesh(M,ZR1CompactPedal2Triangles,ZR1CompactPedal2TriangleCount,Rubber);return M;
}
FMesh MeasuredZR1FixedFootwell()
{
    FMesh M;AddMesh(M,ZR1CompactMountsTriangles,ZR1CompactMountsTriangleCount,Bracket);
    AddMesh(M,ZR1CompactDeadRestTriangles,ZR1CompactDeadRestTriangleCount,Rubber);return M;
}
FMesh MeasuredZR1MountedSeat(bool bBack)
{
    FMesh M;const FColor None(0,0,0,0);
    static_assert(UE_ARRAY_COUNT(ZR1SeatMountTriangles)==576*3);
    if(bBack)
    {
        AppendMoldedSeatGrid(M,ZR1MoldedBackSurface,ZR1MoldedBackRows,ZR1MoldedBackCols,ZR1MoldedBackDirection,ZR1MoldedBackThickness,Fabric,Hide,None);
        AppendMoldedSeatGrid(M,ZR1MoldedHeadSurface,ZR1MoldedHeadRows,ZR1MoldedHeadCols,ZR1MoldedHeadDirection,ZR1MoldedHeadThickness,Hide,Hide,None);
        AppendMoldedSeatMount(M,ZR1SeatMountTriangles+384*3,192,Steel);
    }
    else
    {
        AppendMoldedSeatGrid(M,ZR1MoldedCushionSurface,ZR1MoldedCushionRows,ZR1MoldedCushionCols,ZR1MoldedCushionDirection,ZR1MoldedCushionThickness,Fabric,Hide,None);
        AppendMoldedSeatMount(M,ZR1SeatMountTriangles,384,Steel);
    }
    return M;
}
}
