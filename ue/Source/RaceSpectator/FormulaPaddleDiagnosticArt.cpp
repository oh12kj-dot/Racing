#include "FormulaPaddleDiagnosticArt.h"
#if !UE_BUILD_SHIPPING
namespace FormulaPaddleDiagnosticArt
{
using namespace SpectatorBody;
#include "FormulaPaddleArtData.inl"
FVector Pivot(int32 Side){return FVector(3.6,Side?6.4:-6.4,2.09);}
FMesh Part(int32 Side,int32 Kind)
{
    FMesh M;const FVector* P=nullptr;int32 Count=0;FColor Colour(30,33,39,215);
    if(Kind==0){P=Side?LBracket:RBracket;Count=Side?LBracketCount:RBracketCount;}
    else if(Kind==1){P=Side?LPlate:RPlate;Count=Side?LPlateCount:RPlateCount;Colour=FColor(52,56,64,225);}
    else if(Kind==2){P=Side?LLink:RLink;Count=Side?LLinkCount:RLinkCount;}
    if(!P)return M;
    for(int32 J=0;J<Count;++J)
    {
        const FVector A=P[3*J],B=P[3*J+1],D=P[3*J+2];const FVector N=(B-A).Cross(D-A).GetSafeNormal();
        if(N.IsNearlyZero())continue;
        const int32 I=M.P.Num();M.Vertex(A,N,Colour);M.Vertex(B,N,Colour);M.Vertex(D,N,Colour);M.Tri(I,I+1,I+2);
    }
    return M;
}
}
#endif
