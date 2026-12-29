#pragma once
#include "CoreMinimal.h"
#include "SpectatorBodyMesh.h"

// AX-26 visual interior candidate only. The data derives from the actual
// skinned adult and original RFIT surfaces; no physical vehicle dimensions.
namespace FormulaAdultGeometry
{
#include "FormulaAdultCorridor.inl"
#include "FormulaAdultSupport.inl"

    template<size_t N,size_t K>
    inline void Support(SpectatorBody::FMesh& M,const int32 (&P)[N][3],const uint16 (&I)[K],FColor Color)
    {
        for(size_t J=0;J+2<K;J+=3)
        {
            FVector V[3];
            for(int A=0;A<3;++A){const auto& Q=P[I[J+A]];V[A]=.001*FVector(Q[0],Q[1],Q[2]);}
            const FVector Normal=FVector::CrossProduct(V[1]-V[0],V[2]-V[0]).GetSafeNormal();
            if(Normal.IsNearlyZero())continue;
            const int32 Base=M.P.Num();
            for(const FVector& Q:V)M.Vertex(Q,Normal,Color);
            M.Tri(Base,Base+1,Base+2);
        }
    }

    inline double Need(const FVector& P)
    {
        if(P.X<-28.||P.X>75.||P.Z<15.||P.Z>69.)return 0.;
        const double X=FMath::Min(P.X+28.,103.-1.e-10), Z=FMath::Min(P.Z-15.,54.-1.e-10);
        const int32 I=FMath::FloorToInt(X),J=FMath::FloorToInt(Z);
        const double U=X-I,V=Z-J;
        return .01*((1.-U)*(1.-V)*Ax26HalfWidth[I][J]+U*(1.-V)*Ax26HalfWidth[I+1][J]
            +(1.-U)*V*Ax26HalfWidth[I][J+1]+U*V*Ax26HalfWidth[I+1][J+1]);
    }

    struct FCorner
    {
        FVector P,N; FLinearColor C; FVector2D UV;
    };

    inline FCorner Mid(const FCorner& A,const FCorner& B)
    {return {(A.P+B.P)*.5,(A.N+B.N).GetSafeNormal(),(A.C+B.C)*.5f,(A.UV+B.UV)*.5};}

    inline void Emit(SpectatorBody::FMesh& M,FCorner A,FCorner B,FCorner C,bool bNose)
    {
        FCorner V[]={A,B,C}; bool Changed=false;
        for(FCorner& Q:V)
        {
            if(bNose&&(Q.P.X>=70.||FMath::Abs(Q.P.Y)<=1.))continue;
            const double Width=Need(Q.P);
            if(Width<=FMath::Abs(Q.P.Y))continue;
            Q.P.Y=(Q.P.Y<0.?-1.:1.)*Width;Changed=true;
        }
        const FVector Flat=FVector::CrossProduct(V[1].P-V[0].P,V[2].P-V[0].P).GetSafeNormal();
        if(Flat.IsNearlyZero())return;
        const int32 Base=M.P.Num();
        for(const FCorner& Q:V)
        {
            M.P.Add(Q.P);
            M.N.Add(Changed?(FVector::DotProduct(Flat,Q.N)<0.?-Flat:Flat):Q.N);
            M.C.Add(Q.C);M.UV.Add(Q.UV);
        }
        M.I.Append({Base,Base+1,Base+2});
    }

    inline void Split(SpectatorBody::FMesh& M,const FCorner& A,const FCorner& B,const FCorner& C,bool bNose)
    {
        if(FMath::Max3(FVector::Dist(A.P,B.P),FVector::Dist(B.P,C.P),FVector::Dist(C.P,A.P))<=3.)
        {Emit(M,A,B,C,bNose);return;}
        const FCorner AB=Mid(A,B),BC=Mid(B,C),CA=Mid(C,A);
        Split(M,A,AB,CA,bNose);Split(M,AB,B,BC,bNose);
        Split(M,CA,BC,C,bNose);Split(M,AB,BC,CA,bNose);
    }

    // Only exact original inner rail/pod/nose primitives invoke this function.
    // Unaffected original indices and exterior vertices are kept without edits.
    inline void Relieve(SpectatorBody::FMesh& M,int32 First,bool bNose=false)
    {
        TArray<int32> Original;Original.Append(M.I.GetData()+First,M.I.Num()-First);
        M.I.SetNum(First);
        for(int32 K=0;K+2<Original.Num();K+=3)
        {
            const int32 Id[]={Original[K],Original[K+1],Original[K+2]};
            FCorner V[3];FBox Box(ForceInit);double MinY=1.e9;
            for(int32 J=0;J<3;++J)
            {
                const int32 A=Id[J];V[J]={M.P[A],M.N[A],M.C[A],M.UV[A]};
                Box+=V[J].P;MinY=FMath::Min(MinY,FMath::Abs(V[J].P.Y));
            }
            const int32 X0=FMath::Max(0,FMath::FloorToInt(Box.Min.X+28.)),X1=FMath::Min(104,FMath::CeilToInt(Box.Max.X+28.)+1);
            const int32 Z0=FMath::Max(0,FMath::FloorToInt(Box.Min.Z-15.)),Z1=FMath::Min(55,FMath::CeilToInt(Box.Max.Z-15.)+1);
            double MaxNeed=0.;
            for(int32 I=X0;I<X1;++I)for(int32 J=Z0;J<Z1;++J)MaxNeed=FMath::Max(MaxNeed,.01*Ax26HalfWidth[I][J]);
            if(bNose&&FMath::Abs(V[0].P.X-47.)<1.e-6&&FMath::Abs(V[1].P.X-47.)<1.e-6&&FMath::Abs(V[2].P.X-47.)<1.e-6)
                continue; // measured rear aperture replaces just this artificial closure
            if(MinY>=MaxNeed||(bNose&&Box.Min.X>=70.))
            {M.I.Append(Id,3);continue;}
            Split(M,V[0],V[1],V[2],bNose);
        }
        if(bNose)
        {
            // Exact AX26 source nose rear ring, proven adult cross-section.
            const FVector Centre(47.,0.,(16.7+40.2)*.5);
            const int32 Base=M.P.Num();
            for(int32 J=0;J<32;++J)
            {
                const double A=2.*PI*J/32.;
                const FVector Outer(47.,24.*SpectatorBody::FMesh::Round(FMath::Cos(A),.55),
                    27.+19.*SpectatorBody::FMesh::Round(FMath::Sin(A),.55));
                const FVector D=Outer-Centre;
                const double TY=FMath::Abs(D.Y)>1.e-9?19.4/FMath::Abs(D.Y):1.e9;
                const double TZ=FMath::Abs(D.Z)>1.e-9?(40.2-16.7)*.5/FMath::Abs(D.Z):1.e9;
                const double T=FMath::Min3(TY,TZ,1.-.8/D.Size());
                M.Vertex(Outer,FVector(-1,0,0),SpectatorBody::Carbon);
                M.Vertex(Centre+D*T,FVector(-1,0,0),SpectatorBody::Carbon);
            }
            for(int32 J=0;J<32;++J)
            { const int32 A=Base+2*J,B=Base+2*((J+1)%32);M.Tri(A,B,A+1);M.Tri(A+1,B,B+1); }
        }
    }
}
