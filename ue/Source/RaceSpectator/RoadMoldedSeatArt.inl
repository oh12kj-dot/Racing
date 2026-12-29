// Independent visual seating, only selected by the new driver. Geometry data
// is measured against exact live neutral/hold/return skin and actual RFIT.
#include "RoadM2MoldedSeat.inl"
#include "RoadCaymanMoldedSeat.inl"
#include "RoadM2MoldedSeatMounts.inl"
#include "RoadCaymanMoldedSeatMounts.inl"
#include "RoadChargerLumbarCandidate.inl"

void AppendMoldedSeatGrid(FMesh& M,const FVector* Grid,int32 Rows,int32 Cols,
    const FVector& Inward,double Thickness,FColor CentreColour,FColor BolsterColour)
{
    const int32 Count=Rows*Cols,Start=M.P.Num();
    const FVector Front=-Inward,Depth=Inward*Thickness;
    for(int32 Layer=0;Layer<2;++Layer)for(int32 R=0;R<Rows;++R)for(int32 K=0;K<Cols;++K)
    {
        const FVector U=Grid[R*Cols+FMath::Min(Cols-1,K+1)]-Grid[R*Cols+FMath::Max(0,K-1)];
        const FVector V=Grid[FMath::Min(Rows-1,R+1)*Cols+K]-Grid[FMath::Max(0,R-1)*Cols+K];
        FVector N=U.Cross(V).GetSafeNormal();if(N.Dot(Front)<0.)N=-N;
        const bool Bolster=FMath::Abs(2.*double(K)/double(Cols-1)-1.)>.72;
        M.Vertex(Grid[R*Cols+K]+Layer*Depth,Layer?-N:N,Layer||Bolster?BolsterColour:CentreColour);
    }
    for(int32 R=0;R<Rows-1;++R)for(int32 K=0;K<Cols-1;++K)
    {
        const int32 A=Start+R*Cols+K,B=A+1,C=A+Cols,D=C+1;
        M.Tri(A,C,B);M.Tri(B,C,D);M.Tri(A+Count,B+Count,C+Count);M.Tri(B+Count,D+Count,C+Count);
    }
    TArray<int32> Edge;for(int32 K=0;K<Cols;++K)Edge.Add(K);
    for(int32 R=1;R<Rows;++R)Edge.Add(R*Cols+Cols-1);
    for(int32 K=Cols-2;K>=0;--K)Edge.Add((Rows-1)*Cols+K);
    for(int32 R=Rows-2;R>0;--R)Edge.Add(R*Cols);
    const FVector Centre=Grid[(Rows/2)*Cols+Cols/2];
    for(int32 J=0;J<Edge.Num();++J)
    {
        const FVector A=Grid[Edge[J]],B=Grid[Edge[(J+1)%Edge.Num()]];
        FVector N=(B-A).Cross(Depth).GetSafeNormal();if(N.Dot((A+B)*.5-Centre)<0.)N=-N;
        const int32 S=M.P.Num();M.Vertex(A,N,BolsterColour);M.Vertex(A+Depth,N,BolsterColour);M.Vertex(B,N,BolsterColour);M.Vertex(B+Depth,N,BolsterColour);
        M.Tri(S,S+1,S+2);M.Tri(S+2,S+1,S+3);
    }
}
void AppendMoldedSeatMount(FMesh& M,const FVector* Triangles,int32 Count,FColor Colour)
{
    for(int32 I=0;I<Count;++I)
    {
        const FVector A=Triangles[I*3],B=Triangles[I*3+1],C=Triangles[I*3+2];
        const FVector N=(B-A).Cross(C-A).GetSafeNormal();const int32 S=M.P.Num();
        M.Vertex(A,N,Colour);M.Vertex(B,N,Colour);M.Vertex(C,N,Colour);M.Tri(S,S+1,S+2);
    }
}
FMesh MeasuredMoldedSeat(bool bBack,bool bCayman)
{
    FMesh M;const FVector Down(0.,0.,-1.),Rear(-1.,0.,0.);
    const FColor Centre=bCayman?FColor(64,62,62,240):FColor(87,41,46,179);
    if(!bCayman)
    {
        if(bBack)
        {
            AppendMoldedSeatGrid(M,M2MoldedBackSurface,M2MoldedBackRows,M2MoldedBackCols,Rear,M2MoldedBackThickness,Centre,Hide);
            AppendMoldedSeatGrid(M,M2MoldedHeadSurface,M2MoldedHeadRows,M2MoldedHeadCols,Rear,M2MoldedHeadThickness,Hide,Hide);
            AppendMoldedSeatMount(M,M2MoldedUpperBridgeTriangles,M2MoldedUpperBridgeTriangleCount,Hide);
            AppendMoldedSeatMount(M,M2MoldedHeadPostsTriangles,M2MoldedHeadPostsTriangleCount,Steel);
        }
        else
        {
            AppendMoldedSeatGrid(M,M2MoldedBaseSurface,M2MoldedBaseRows,M2MoldedBaseCols,Down,M2MoldedBaseThickness,Black,Black);
            AppendMoldedSeatGrid(M,M2MoldedCushionSurface,M2MoldedCushionRows,M2MoldedCushionCols,Down,M2MoldedCushionThickness,Fabric,Hide);
            AppendMoldedSeatMount(M,M2MoldedBaseRailsTriangles,M2MoldedBaseRailsTriangleCount,Steel);
        }
    }
    else if(bBack)
    {
        AppendMoldedSeatGrid(M,CaymanMoldedBackSurface,CaymanMoldedBackRows,CaymanMoldedBackCols,CaymanMoldedBackDirection,CaymanMoldedBackThickness,Centre,Hide);
        AppendMoldedSeatGrid(M,CaymanMoldedHeadSurface,CaymanMoldedHeadRows,CaymanMoldedHeadCols,CaymanMoldedHeadDirection,CaymanMoldedHeadThickness,Hide,Hide);
        AppendMoldedSeatMount(M,CaymanMoldedUpperBridgeTriangles,CaymanMoldedUpperBridgeTriangleCount,Hide);
    }
    else
    {
        AppendMoldedSeatGrid(M,CaymanMoldedBaseSurface,CaymanMoldedBaseRows,CaymanMoldedBaseCols,CaymanMoldedBaseDirection,CaymanMoldedBaseThickness,Black,Black);
        AppendMoldedSeatGrid(M,CaymanMoldedCushionSurface,CaymanMoldedCushionRows,CaymanMoldedCushionCols,CaymanMoldedCushionDirection,CaymanMoldedCushionThickness,Fabric,Hide);
        AppendMoldedSeatMount(M,CaymanMoldedBaseRailsTriangles,CaymanMoldedBaseRailsTriangleCount,Steel);
    }
    return M;
}