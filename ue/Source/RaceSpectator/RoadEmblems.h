// Manufacturer emblems for the ROAD SPORT cars (nose and tail), user-directed
// exception to the earlier badge-free policy. The shapes come from reference
// images converted by tools/gen_emblems.py into run-length data
// (RoadEmblemData.h); each run is one quad. Emblems are placed on the actual
// body surface found by projecting along the car's X axis.
#include "RoadEmblemData.h"
namespace Emblems
{
    inline bool Surface(const FMesh& B,double Yq,double Zq,bool Front,FVector& Pos,FVector& Nrm)
    {
        bool Hit=false; double Best=Front?-1.e9:1.e9;
        for(int32 T=0;T+2<B.I.Num();T+=3)
        {
            const FVector& A=B.P[B.I[T]]; const FVector& Bb=B.P[B.I[T+1]]; const FVector& C=B.P[B.I[T+2]];
            const double D=(Bb.Y-A.Y)*(C.Z-A.Z)-(C.Y-A.Y)*(Bb.Z-A.Z);
            if(FMath::Abs(D)<1.e-9) continue;
            const double L1=((Yq-A.Y)*(C.Z-A.Z)-(C.Y-A.Y)*(Zq-A.Z))/D;
            const double L2=((Bb.Y-A.Y)*(Zq-A.Z)-(Yq-A.Y)*(Bb.Z-A.Z))/D;
            if(L1<-1.e-6 || L2<-1.e-6 || L1+L2>1.+1.e-6) continue;
            const double Xs=A.X+L1*(Bb.X-A.X)+L2*(C.X-A.X);
            if(Front ? Xs>Best : Xs<Best)
            {
                Best=Xs; Hit=true; Pos=FVector(Xs,Yq,Zq);
                FVector Nm=FVector::CrossProduct(Bb-A,C-A).GetSafeNormal();
                if(Front ? Nm.X<0. : Nm.X>0.) Nm=-Nm;
                Nrm=Nm;
            }
        }
        return Hit;
    }

    inline void Draw(FMesh& M,const EmblemData::FDef& Def,FVector Origin,FVector U,FVector V,FVector N,double WidthCm)
    {
        const double Px=WidthCm/Def.W;
        for(int32 R=0;R<Def.NumRuns;++R)
        {
            const EmblemData::FRun& Run=Def.Runs[R];
            const double U0=(Run.X0-.5*Def.W)*Px,U1=(Run.X0+Run.Len-.5*Def.W)*Px;
            const double V0=(.5*Def.H-Run.Row)*Px,V1=V0-Px;
            const FColor Col=Def.Cols[Run.Col];
            const int32 S=M.P.Num();
            M.Vertex(Origin+U*U0+V*V0,N,Col); M.Vertex(Origin+U*U1+V*V0,N,Col);
            M.Vertex(Origin+U*U0+V*V1,N,Col); M.Vertex(Origin+U*U1+V*V1,N,Col);
            M.Tri(S,S+1,S+2); M.Tri(S+2,S+1,S+3);
        }
    }

    struct FSpot { double FrontZ,RearZ,FrontW,RearW; };
    // Centreline height above the ground (cm) and full emblem width (cm).
    constexpr FSpot Spots[]={
        {58.,82.,8.5,8.5},   // 0 Supra
        {54.,78.,9.,9.},     // 1 Z
        {58.,76.,16.,15.},  // 2 Mustang
        {58.,90.,8.2,8.2},   // 3 M2
        {50.,68.,6.,6.},     // 4 Cayman
        {54.,66.,20.,17.},   // 5 R8
        {55.,80.,10.,10.},  // 6 GT-R
        {60.,86.,7.5,7.5},   // 7 Civic
        {52.,82.,8.,8.},     // 8 GR86
        {52.,72.,10.5,12.},   // 9 ZR1
        {64.,84.,15.,15.},  // 10 Camaro
        {56.,64.,22.,14.},   // 11 DB11
        {48.,66.,6.,6.}      // 12 MC20
    };

    inline void Add(FMesh& Trim,const FMesh& Body,int Family)
    {
        static const EmblemData::FDef* const Brand[]={&EmblemData::Toyota,&EmblemData::Nissan,&EmblemData::Mustang,
            &EmblemData::Bmw,&EmblemData::Porsche,&EmblemData::Audi,&EmblemData::Nissan,&EmblemData::Honda,
            &EmblemData::Toyota,&EmblemData::Corvette,&EmblemData::Chevy,&EmblemData::Aston,&EmblemData::Maserati};
        const FSpot& Sp=Spots[Family];
        if(FParse::Param(FCommandLine::Get(),TEXT("SimAppEmblemProfile")))
        {
            for(int Side=0;Side<2;++Side)
            {
                FString Line;
                for(int Zi=24;Zi<=140;Zi+=4)
                {
                    FVector P,Nm;
                    if(Surface(Body,0.,Zi,Side==0,P,Nm)) Line+=FString::Printf(TEXT(" %d:%.0f/%.2f"),Zi,P.X,Nm.X);
                }
                UE_LOG(LogTemp,Display,TEXT("EmblemProfile id=%d %s%s"),Family,Side==0?TEXT("front"):TEXT("rear"),*Line);
            }
        }
        for(int Side=0;Side<2;++Side)
        {
            const bool Front=Side==0;
            FVector Pos,Nrm;
            if(!Surface(Body,0.,Front?Sp.FrontZ:Sp.RearZ,Front,Pos,Nrm)) continue;
            {
                // Grilles and louvres are not one smooth sheet: sit the emblem
                // on the front-most (rear-most) surface under its whole footprint.
                const EmblemData::FDef& D=*Brand[Family];
                const double Wc=Front?Sp.FrontW:Sp.RearW,Hc=Wc*D.H/D.W;
                for(int Iy=-3;Iy<=3;++Iy) for(int Iz=-2;Iz<=2;++Iz)
                {
                    FVector P2,N2;
                    if(Surface(Body,Iy*Wc/7.,(Front?Sp.FrontZ:Sp.RearZ)+Iz*Hc/5.,Front,P2,N2) && (Front?P2.X>Pos.X:P2.X<Pos.X)) Pos.X=P2.X;
                }
            }
            // Viewer's right: -Y at the nose, +Y at the tail.
            FVector U=Front?-Y:Y; U=(U-Nrm*FVector::DotProduct(U,Nrm)).GetSafeNormal();
            FVector Vv=FVector::CrossProduct(U,Nrm); if(Vv.Z<0.) Vv=-Vv;
            Draw(Trim,*Brand[Family],Pos+Nrm*.12,U,Vv,Nrm,Front?Sp.FrontW:Sp.RearW);
        }
    }
}
