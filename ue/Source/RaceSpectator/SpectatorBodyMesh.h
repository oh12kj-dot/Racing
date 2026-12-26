#pragma once
#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInterface.h"
#include "ProceduralMeshComponent.h"

// Shared procedural surface builder. Vertex alpha selects a finish in M_GT3CabinStable.
namespace SpectatorBody
{
    const FColor Carbon(30,33,39,215), Inlet(8,10,14,235);
    const FVector X(1,0,0), Y(0,1,0), Z(0,0,1);
    struct FSection { double XPos, HalfWidth, Base, Top, Centre=0; };

    struct FMesh
    {
        TArray<FVector> P,N;
        TArray<int32> I;
        TArray<FLinearColor> C;
        TArray<FVector2D> UV;

        void Vertex(FVector Pos,FVector Normal,FColor Colour)
        {
            P.Add(Pos); N.Add(Normal);
            FLinearColor Paint=FLinearColor::FromSRGBColor(Colour);
            Paint.A=Colour.A/255.f;
            C.Add(Paint);
            if (FMath::Abs(Normal.Z)>.65) UV.Add(FVector2D(Pos.X,Pos.Y));
            else if (FMath::Abs(Normal.Y)>.65) UV.Add(FVector2D(Pos.X,Pos.Z));
            else UV.Add(FVector2D(Pos.Y,Pos.Z));
        }
        void Tri(int32 A,int32 B,int32 D)
        {
            const FVector Area=FVector::CrossProduct(P[B]-P[A],P[D]-P[A]);
            if (Area.SizeSquared()<1.e-13) return;
            if (FVector::DotProduct(Area,N[A]+N[B]+N[D])>0) Swap(B,D);
            I.Append({A,B,D});
        }

        // Radial section skins. Recompute normals across both neighbours to
        // avoid the flat-faceted highlights of individual cones or panels.
        template<typename F>
        void Skin(int32 Rows,int32 Sides,F At,FColor Paint,bool bSeal=true,bool bTyre=false)
        {
            const int32 First=P.Num();
            for(int32 J=0;J<Rows;++J)
                for(int32 K=0;K<Sides;++K)
                    Vertex(At(J,2.*PI*K/Sides),Z,Paint);
            for(int32 J=0;J<Rows;++J)
            {
                const int32 R=First+J*Sides;
                FVector Centre=FVector::ZeroVector;
                for(int32 K=0;K<Sides;++K) Centre+=P[R+K]/double(Sides);
                for(int32 K=0;K<Sides;++K)
                {
                    const int32 L=R+K, M=R+(K+1)%Sides;
                    const FVector Along=P[J+1<Rows ? L+Sides : L]-P[J>0 ? L-Sides : L];
                    const FVector Tangent=P[M]-P[R+(K+Sides-1)%Sides];
                    FVector Out=FVector::CrossProduct(Tangent,Along).GetSafeNormal();
                    // The tyre folds inwards around its bead. For this
                    // winding the inner return points *at* the axle; a
                    // radial test would alternate on the flat sidewall.
                    if (bTyre || FVector::DotProduct(Out,P[L]-Centre)<0.) Out=-Out;
                    N[L]=Out;
                }
                if (J) for(int32 K=0;K<Sides;++K)
                {
                    const int32 L=R+K, M=R+(K+1)%Sides;
                    Tri(L-Sides,M-Sides,L); Tri(L,M-Sides,M);
                }
                if (bSeal && (J==0 || J==Rows-1))
                {
                    const int32 A=P.Num();
                    FVector FaceNormal=FVector::CrossProduct(P[R]-Centre,P[R+1]-Centre).GetSafeNormal();
                    if (FVector::DotProduct(FaceNormal,P[J ? R-Sides : R+Sides]-P[R])>0) FaceNormal=-FaceNormal;
                    Vertex(Centre,FaceNormal,Paint);
                    for(int32 K=0;K<Sides;++K) { const FVector V=P[R+K]; Vertex(V,FaceNormal,Paint); }
                    for(int32 K=0;K<Sides;++K) Tri(A,A+1+K,A+1+(K+1)%Sides);
                }
            }
        }
        static double Round(double T,double Power)
        {
            return FMath::Sign(T)*FMath::Pow(FMath::Abs(T),Power);
        }
        void Loft(std::initializer_list<FSection> List,FColor Paint,double Power=.72,int32 Sides=24)
        {
            Skin(int32(List.size()),Sides,[&](int32 J,double A){
                const auto& S=List.begin()[J];
                return FVector(S.XPos,S.Centre+S.HalfWidth*Round(FMath::Cos(A),Power),
                    .5*(S.Top+S.Base+(S.Top-S.Base)*Round(FMath::Sin(A),Power)));
            },Paint);
        }
        void Rod(FVector A,FVector B,double R,FColor Paint,int32 Count=9,double Depth=1.)
        {
            const FVector Axis=(B-A).GetSafeNormal();
            const FVector Right=FVector::CrossProduct(Axis,FMath::Abs(Axis.Z)<.97 ? Z : Y).GetSafeNormal();
            const FVector Up=FVector::CrossProduct(Axis,Right);
            Skin(2,Count,[&](int32 J,double T) {
                return (J ? B : A)+R*(Right*FMath::Cos(T)+Up*(Depth*FMath::Sin(T)));
            },Paint);
        }
        // Upholstered block with rolled edges: head restraints and small backrests.
        void Pad(FVector Pos,FVector Half,FColor Paint,int32 Sides=28)
        {
            const auto At=[&](double Along,double K){return FSection{Pos.X+Along*Half.X,Half.Y*K,Pos.Z-Half.Z*(.2+.8*K),Pos.Z+Half.Z*(.2+.8*K),Pos.Y};};
            Loft({At(-1.,.80),At(-.86,.93),At(-.55,1.),At(.45,1.),At(.82,.94),At(1.,.82)},Paint,.5,Sides);
        }
        void Oval(FVector Pos,FVector Scale,FColor Paint,int32 Sides=16)
        {
            Skin(11,Sides,[&](int32 J,double A){
                const double T=(J-5)*.31;
                return Pos+Scale*FVector(FMath::Cos(T)*FMath::Cos(A),FMath::Cos(T)*FMath::Sin(A),FMath::Sin(T));
            },Paint);
        }
        void Ring(FVector Mid,double Radius,double Half,FColor Paint,int32 Sides=40)
        {
            Skin(2,Sides,[&](int32 J,double A){
                return Mid+FVector(Radius*FMath::Cos(A),J ? Half : -Half,Radius*FMath::Sin(A));
            },Paint);
        }
        // Open patches, including the returning inner wall of a duct. A
        // radial skin always points outward, so it cannot describe a bore.
        template <typename F>
        void Patch(int32 Rows,int32 Cols,F At,FColor Shade,bool Loop=false)
        {
            const int32 First=P.Num();
            for(int32 J=0;J<Rows;++J)
                for(int32 K=0;K<Cols;++K)
                {
                    const int32 W=Loop ? (K+Cols-1)%Cols : FMath::Max(0,K-1);
                    const int32 E=Loop ? (K+1)%Cols : FMath::Min(Cols-1,K+1);
                    const FVector U=At(J,E)-At(J,W);
                    const FVector V=At(FMath::Min(Rows-1,J+1),K)-At(FMath::Max(0,J-1),K);
                    Vertex(At(J,K),FVector::CrossProduct(U,V).GetSafeNormal(),Shade);
                }
            for(int32 J=1;J<Rows;++J) for(int32 K=0;K<Cols-(Loop?0:1);++K)
            {
                const int32 A=First+J*Cols+K, B=First+J*Cols+(K+1)%Cols;
                Tri(A-Cols,B-Cols,A); Tri(A,B-Cols,B);
            }
        }
        // Shared radial loops: inboard face, rolled rim, throat, dark bulkhead.
        // The face is deliberately open and there is no cap at the outer rim.
        void Mouth(FSection Outer,FSection Inner,FSection Throat,FColor Edge,double Power=.64)
        {
            constexpr int32 Sides=36;
            const auto At=[&](FSection F,int32 K)
            {
                const double A=(Inner.XPos>Throat.XPos ? 2. : -2.)*PI*K/Sides;
                return FVector(F.XPos,F.Centre+F.HalfWidth*Round(FMath::Cos(A),Power),
                    .5*(F.Top+F.Base+(F.Top-F.Base)*Round(FMath::Sin(A),Power)));
            };
            Patch(2,Sides,[&](int J,int K){ return At(J?Inner:Outer,K); },Edge,true);
            Patch(2,Sides,[&](int J,int K){ return At(J?Throat:Inner,K); },Carbon,true);
            const int32 Start=P.Num();
            const FVector Normal=Inner.XPos>Throat.XPos ? X : -X;
            Vertex({Throat.XPos,Throat.Centre,.5*(Throat.Top+Throat.Base)},Normal,Inlet);
            for(int32 K=0;K<Sides;++K) Vertex(At(Throat,K),Normal,Inlet);
            for(int32 K=0;K<Sides;++K) Tri(Start,Start+1+K,Start+1+(K+1)%Sides);
        }
        void Line(FVector A,FVector B,FVector Normal,double Width,FColor Colour)
        {
            const FVector Offset=.5*Width*FVector::CrossProduct(Normal,B-A).GetSafeNormal();
            const int32 Start=P.Num();
            for(const FVector P0:{A-Offset,A+Offset,B-Offset,B+Offset}) Vertex(P0,Normal,Colour);
            Tri(Start,Start+1,Start+2); Tri(Start+2,Start+1,Start+3);
        }
        UProceduralMeshComponent* Install(AActor* Owner,UMaterialInterface* Material) const
        {
            auto* Part=NewObject<UProceduralMeshComponent>(Owner);
            Owner->AddInstanceComponent(Part);
            if (!Owner->GetRootComponent()) Owner->SetRootComponent(Part);
            else Part->SetupAttachment(Owner->GetRootComponent());
            Part->SetMobility(EComponentMobility::Movable);
            Part->SetCanEverAffectNavigation(false);
            Part->SetCollisionEnabled(ECollisionEnabled::NoCollision);
            Part->SetGenerateOverlapEvents(false);
            Part->SetMaterial(0,Material);
            Part->RegisterComponent();
            Part->CreateMeshSection_LinearColor(0,P,I,N,UV,C,{},false,false);
            return Part;
        }
    };
}
