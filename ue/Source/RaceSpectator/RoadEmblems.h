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

    // ColX (optional, 9 entries): body-surface X offsets sampled evenly across
    // the emblem width, so wide lettering follows a curved tail instead of
    // floating off its ends.
    inline void Draw(FMesh& M,const EmblemData::FDef& Def,FVector Origin,FVector U,FVector V,FVector N,double WidthCm,const double* ColX=nullptr)
    {
        const double Px=WidthCm/Def.W;
        auto Bend=[&](double Uc)->FVector
        {
            if(!ColX) return FVector::ZeroVector;
            const double F=FMath::Clamp((Uc/WidthCm+.5)*8.,0.,8.); const int32 I=FMath::Min(7,(int32)F);
            return FVector(FMath::Lerp(ColX[I],ColX[I+1],F-I),0.,0.);
        };
        for(int32 R=0;R<Def.NumRuns;++R)
        {
            const EmblemData::FRun& Run=Def.Runs[R];
            const double U0=(Run.X0-.5*Def.W)*Px,U1=(Run.X0+Run.Len-.5*Def.W)*Px;
            const double V0=(.5*Def.H-Run.Row)*Px,V1=V0-Px;
            const FColor Col=Def.Cols[Run.Col];
            const int32 S=M.P.Num();
            const FVector B0=Bend(U0),B1=Bend(U1);
            M.Vertex(Origin+U*U0+V*V0+B0,N,Col); M.Vertex(Origin+U*U1+V*V0+B1,N,Col);
            M.Vertex(Origin+U*U0+V*V1+B0,N,Col); M.Vertex(Origin+U*U1+V*V1+B1,N,Col);
            M.Tri(S,S+1,S+2); M.Tri(S+2,S+1,S+3);
        }
    }

    // Raised, individual metal glyphs. Sample each letter pad independently
    // so the word follows the crossbar without a carrier sheet.
    inline void MetalWord(FMesh& Trim,const FMesh& Body,const TCHAR* Text,double CentreY,
                          double Height,bool Front,double Advance,double Scale,FColor Tone,bool DarkEdge=false)
    {
        const FVector N=Front?X:-X;
        const double View=Front?-1.:1.;
        const int32 Count=FCString::Strlen(Text);
        for(int32 K=0;K<Count;++K)
        {
            const double Yc=CentreY+View*Advance*(K-.5*(Count-1));
            FVector Seat,Normal;
            if(!Surface(Body,Yc,Height,Front,Seat,Normal)) continue;
            const auto Point=[&](const FVector2D& P){
                return Seat+N*(.32*Scale+.15)+View*P.X*Scale*Y+P.Y*Scale*Z;
            };
            const auto Stroke=[&](std::initializer_list<FVector2D> Path){
                auto I=Path.begin();
                FVector Start=Point(*I++);
                for(;I!=Path.end();++I)
                {
                    const FVector End=Point(*I);
                    if(DarkEdge)
                        Trim.Rod(Start-N*.11*Scale,End-N*.11*Scale,.255*Scale,Black,8);
                    Trim.Rod(Start,End,.17*Scale,Tone,8);
                    Start=End;
                }
            };
            switch(Text[K])
            {
                case TEXT('P'): Stroke({{-.9,-1.},{-.9,1.},{.7,1.},{.95,.76},{.95,.34},{.7,.12},{-.9,.12}}); break;
                case TEXT('O'): Stroke({{-.65,-1.},{-.95,-.71},{-.95,.71},{-.65,1.},{.65,1.},{.95,.71},{.95,-.71},{.65,-1.},{-.65,-1.}}); break;
                case TEXT('R'): Stroke({{-.9,-1.},{-.9,1.},{.7,1.},{.95,.76},{.95,.34},{.7,.12},{-.9,.12}}); Stroke({{.1,.12},{.99,-1.}}); break;
                case TEXT('S'): Stroke({{.96,1.},{-.65,1.},{-.92,.74},{-.92,.28},{-.65,.03},{.65,.03},{.92,-.26},{.92,-.74},{.65,-1.},{-.95,-1.}}); break;
                case TEXT('C'): Stroke({{.91,.98},{-.59,.98},{-.93,.68},{-.93,-.67},{-.59,-.98},{.91,-.98}}); break;
                case TEXT('H'): Stroke({{-.9,-1.},{-.9,1.}}); Stroke({{.9,-1.},{.9,1.}}); Stroke({{-.9,.03},{.9,.03}}); break;
                case TEXT('E'): Stroke({{.91,-1.},{-.88,-1.},{-.88,1.},{.91,1.}}); Stroke({{-.88,.02},{.62,.02}}); break;
                case TEXT('G'): Stroke({{.92,.95},{-.57,.95},{-.95,.64},{-.95,-.68},{-.61,-.95},{.92,-.95},{.92,-.05},{.17,-.05}}); break;
                case TEXT('T'): Stroke({{-1.,.94},{1.,.94}}); Stroke({{0.,.94},{0.,-.98}}); break;
                case TEXT('N'): Stroke({{-.95,-1.},{-.95,1.},{.95,-1.},{.95,1.}}); break;
                case TEXT('I'): Stroke({{0.,-1.},{0.,1.}}); break;
                case TEXT('M'): Stroke({{-.95,-1.},{-.95,1.},{0.,-.14},{.95,1.},{.95,-1.}}); break;
            }
        }
    }

    struct FSpot { double FrontZ,RearZ,FrontW,RearW; };
    // Centreline height above the ground (cm) and full emblem width (cm); a
    // width of 0 means the real car carries no badge on that end. Measured
    // from reference photos against studio captures of the model (badge
    // height relative to the grille, lamps and plate; width from the body
    // width), see docs/art/road_car_photoreal_progress.md.
    constexpr FSpot Spots[]={
        {58.,82.,12.5,12.},  // 0 Supra
        {62.5,75.5,12.,15.},  // 1 Z: body panel above the grille, not in it
        {62.,76.,19.5,19.},  // 2 Mustang
        {73.,89.3,8.2,8.7},  // 3 M2: bonnet leading edge above the kidneys
        {63.,69.,6.,38.},    // 4 Cayman: crest on the lid, PORSCHE across the tail strip
        {60.,68.,20.,17.},   // 5 R8
        {60.,96.,11.,10.4}, // 6 GT-R: centre Nissan emblem above the trunk shut line
        {63.,86.,12.,10.},   // 7 Civic: red Type R badges
        {52.,76.,12.5,10.7}, // 8 GR86
        {52.,84.,10.5,13.},  // 9 ZR1 (rear re-measured after the tail raise: flat tail face Z 76-90)
        {75.,81.5,19.,18.},  // 10 Camaro: bar between the headlamps; lid below the lamp centres
        {63.,64.,22.,14.},   // 11 DB11: bonnet nose above the grille
        {48.,0.,6.,0.}       // 12 MC20: tail carries script lettering, no trident
    };

    inline void Add(FMesh& Trim,const FMesh& Body,int Family)
    {
        static const EmblemData::FDef* const Brand[]={&EmblemData::Toyota,&EmblemData::Nissan,&EmblemData::Mustang,
            &EmblemData::Bmw,&EmblemData::Porsche,&EmblemData::Audi,&EmblemData::Nissan,&EmblemData::HondaR,
            &EmblemData::Toyota,&EmblemData::Corvette,&EmblemData::Chevy,&EmblemData::Aston,&EmblemData::Maserati};
        auto DefFor=[&](bool Front)->const EmblemData::FDef&
        {
            return *Brand[Family];
        };
        const FSpot& Sp=Spots[Family];
        if(FParse::Param(FCommandLine::Get(),TEXT("SimAppEmblemProfile")))
        {
            for(int Side=0;Side<2;++Side)
            {
                FString Line;
                for(int Zi=24;Zi<=140;Zi+=2)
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
            if((Front?Sp.FrontW:Sp.RearW)<=0.) continue;
            if(Family==RoadSportRoster::Cayman && !Front)
            {
                MetalWord(Trim,Body,TEXT("PORSCHE"),0.,67.3,false,4.80,.84,FColor(151,157,166,122));
                continue;
            }
            if(Family==RoadSportRoster::Gtr)
            {
                const double BadgeY=Front?0.:33.9;
                const double BadgeZ=Front?61.:83.4;
                MetalWord(Trim,Body,TEXT("GT"),BadgeY,BadgeZ+2.04,Front,2.81,1.18,Bright,true);
                MetalWord(Trim,Body,TEXT("R"),BadgeY,BadgeZ-1.02,Front,0.,1.88,FColor(193,23,33,105),true);
                MetalWord(Trim,Body,TEXT("NISM"),Front?-28.:-1.7,Front?60.1:65.85,Front,2.05,.62,Bright);
                MetalWord(Trim,Body,TEXT("O"),Front?-33.:3.45,Front?60.1:65.85,Front,0.,.62,FColor(195,21,32,108));
                if(Front) continue;
            }
            // Model lettering follows the pressed deck face. The G87 lid is
            // still curving above its crease, so chords need more clearance.
            const double Seat=Family==RoadSportRoster::M2?.55:.24;
            const auto Letter=[&](FVector2D At,FVector2D A,FVector2D B,double Width,FColor Tint,double Raise=0.) {
                FVector P,Q,N;
                if(Surface(Body,At.X+A.X,At.Y+A.Y,false,P,N) &&
                   Surface(Body,At.X+B.X,At.Y+B.Y,false,Q,N))
                    Trim.Line(P-(Seat+Raise)*X,Q-(Seat+Raise)*X,-X,Width,Tint);
            };
            if(Family==RoadSportRoster::Z && !Front)
            {
                const FVector2D At(36.,Sp.RearZ);
                Letter(At,{-2.5,1.45},{3.4,1.45},.75,Bright);
                Letter(At,{2.7,1.3},{-2.7,-1.3},1.05,Bright);
                Letter(At,{-3.4,-1.45},{2.6,-1.45},.75,Bright);
            }
            if(Family==RoadSportRoster::M2 && !Front)
            {
                const FVector2D At(40.6,Sp.RearZ-2.7);
                const FColor Stripe[]={{58,140,201,116},{29,52,110,116},{196,33,41,116}};
                for(int K=0;K<3;++K)
                    Letter(At,{-4.4+.85*K,-1.1},{-3.7+.85*K,1.1},.62,Stripe[K]);
                const FVector2D Word[]={{-1.7,-1.1},{-1.2,1.1},{-.2,-.6},{1.2,1.1},{1.4,-1.1}};
                // Dark edge first: chrome alone vanishes on light paint.
                for(int K=0;K<4;++K) Letter(At,Word[K],Word[K+1],.86,Black);
                const FVector2D Two[]={{2.4,.95},{4.2,.95},{4.1,.1},{2.4,-.1},{2.3,-.95},{4.2,-.95}};
                for(int K=0;K<5;++K) Letter(At,Two[K],Two[K+1],.82,Black);
                for(int K=0;K<4;++K) Letter(At,Word[K],Word[K+1],.4,Bright,.06);
                for(int K=0;K<5;++K) Letter(At,Two[K],Two[K+1],.36,Bright,.06);
            }
            if(Family==RoadSportRoster::Mustang && !Front)
            {
                const auto Stroke=[&](FVector2D A,FVector2D B) {
                    Letter({0.,Sp.RearZ},A,B,.89,Black);
                };
                Stroke({-8.2,1.5},{-.7,1.5});
                Stroke({-8.2,1.5},{-8.2,-1.5});
                Stroke({-8.2,-1.5},{-.4,-1.5});
                Stroke({-.4,-1.5},{-.4,.0});
                Stroke({-.4,.0},{-4.3,.0});
                Stroke({1.4,1.5},{8.6,1.5});
                Stroke({4.98,1.5},{4.98,-1.66});
                continue;
            }
            const EmblemData::FDef& D=DefFor(Front);
            FVector Pos,Nrm;
            if(!Surface(Body,0.,Front?Sp.FrontZ:Sp.RearZ,Front,Pos,Nrm)) continue;
            {
                // Grilles and louvres are not one smooth sheet: sit the emblem
                // on the front-most (rear-most) surface under its whole footprint.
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
            const double Wd=Front?Sp.FrontW:Sp.RearW;
            double ColX[9]; bool Conform=Wd>=30.;
            for(int Ci=0;Conform && Ci<9;++Ci)
            {
                // Sample along U (viewer's left to right) at the badge centreline.
                const double Uc=(Ci/8.-.5)*Wd; FVector P2,N2;
                ColX[Ci]=Surface(Body,Pos.Y+U.Y*Uc,Pos.Z+U.Z*Uc,Front,P2,N2) ? P2.X-Pos.X : 0.;
            }
            if(Family==RoadSportRoster::Gtr && !Front)
            {
                Trim.Oval(Pos+Nrm*.12,{.41,4.13,4.12},FColor(49,54,62,112),24);
                Pos+=Nrm*.48;
            }
            Draw(Trim,D,Pos+Nrm*.12,U,Vv,Nrm,Wd,Conform?ColX:nullptr);
        }
    }
}
