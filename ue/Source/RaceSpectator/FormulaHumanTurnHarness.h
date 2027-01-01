#pragma once
#include "FormulaAdultGeometry.h"
#if !UE_BUILD_SHIPPING
namespace FormulaHumanTurnHarness
{
#include "FormulaHumanTurnHarnessData.inl"
#include "FormulaHumanTurnAntiSubData.inl"
        // Keep the measured web indexed, preserving the actual source finish.
    inline void AntiSubWeb(SpectatorBody::FMesh& M,FColor Color)
    {
        TArray<FVector> P,N;P.Reserve(UE_ARRAY_COUNT(AntiSubWebP));N.Init(FVector::ZeroVector,UE_ARRAY_COUNT(AntiSubWebP));
        for(const auto& Q:AntiSubWebP)P.Add(.001*FVector(Q[0],Q[1],Q[2]));
        for(int32 I=0;I+2<UE_ARRAY_COUNT(AntiSubWebI);I+=3)
        {
            const int32 A=AntiSubWebI[I],B=AntiSubWebI[I+1],C=AntiSubWebI[I+2];
            const FVector D=FVector::CrossProduct(P[B]-P[A],P[C]-P[A]);
            N[A]+=D;N[B]+=D;N[C]+=D;
        }
        const int32 Base=M.P.Num();
        for(int32 I=0;I<P.Num();++I)M.Vertex(P[I],N[I].GetSafeNormal(),Color);
        for(int32 I=0;I+2<UE_ARRAY_COUNT(AntiSubWebI);I+=3)
            M.Tri(Base+AntiSubWebI[I],Base+AntiSubWebI[I+1],Base+AntiSubWebI[I+2]);
    }
    inline void Fixed(SpectatorBody::FMesh& M,FColor Webbing,FColor Metal,bool bSix=false)
    {
        FormulaAdultGeometry::Support(M,TurnLapP,TurnLapI,Webbing);
        FormulaAdultGeometry::Support(M,TurnMetalP,TurnMetalI,Metal);
        if(bSix){AntiSubWeb(M,Webbing);FormulaAdultGeometry::Support(M,AntiSubMetalP,AntiSubMetalI,Metal);}
    }
    inline SpectatorBody::FMesh Shoulder(double Degrees,FColor Color)
    {
        SpectatorBody::FMesh M;
        if(!FMath::IsFinite(Degrees)||FMath::Abs(Degrees)>33.)return M;
        int32 A=0;while(A<3&&Degrees>ShoulderAngles[A+1])++A;
        const double T=(Degrees-ShoulderAngles[A])/(ShoulderAngles[A+1]-ShoulderAngles[A]);
        auto At=[&](int32 S,int32 I,int32 J)
        {
            const auto& P=ShoulderP[A][S][I][J];const auto& Q=ShoulderP[A+1][S][I][J];
            return .001*FMath::Lerp(FVector(P[0],P[1],P[2]),FVector(Q[0],Q[1],Q[2]),T);
        };
        for(int32 S=0;S<2;++S)
        {
            const int32 Base=M.P.Num();
            for(int32 I=0;I<ShoulderRows;++I)for(int32 J=0;J<9;++J)
            {
                const FVector U=At(S,FMath::Min(I+1,ShoulderRows-1),J)-At(S,FMath::Max(I-1,0),J);
                const FVector V=At(S,I,FMath::Min(J+1,8))-At(S,I,FMath::Max(J-1,0));
                const FVector N=FVector::CrossProduct(V,U).GetSafeNormal();
                M.Vertex(At(S,I,J),N,Color);
            }
            // Stable, indexed topology: use the exact tested strip triangles.
            for(int32 I=0;I+1<ShoulderRows;++I)for(int32 J=0;J<8;++J)
            {
                const int32 X=Base+I*9+J,Y=X+9;
                M.I.Append({X,X+1,Y,Y,X+1,Y+1});
            }
        }
        return M;
    }
}
#endif
