// Manufacturer emblems for the ROAD SPORT cars (nose and tail), user-directed
// exception to the earlier badge-free policy. The shapes come from reference
// images converted by tools/gen_emblems.py into run-length data
// (RoadEmblemData.h); each run is one quad. Emblems are placed on the actual
// body surface found by projecting along the car's X axis.
#include "RoadEmblemData.h"
#include "SimAppOptions.h"
#include "RoadEmblemDataAdd4.h"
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

    // Only the triangles that can be hit through a window in front elevation.
    // Badge seating probes the skin many times per car.
    inline FMesh Window(const FMesh& B,double Y0,double Y1,double Z0,double Z1)
    {
        FMesh Out;
        for(int32 T=0;T+2<B.I.Num();T+=3)
        {
            const FVector& A=B.P[B.I[T]]; const FVector& Bb=B.P[B.I[T+1]]; const FVector& C=B.P[B.I[T+2]];
            if(FMath::Max3(A.Y,Bb.Y,C.Y)<Y0||FMath::Min3(A.Y,Bb.Y,C.Y)>Y1||
               FMath::Max3(A.Z,Bb.Z,C.Z)<Z0||FMath::Min3(A.Z,Bb.Z,C.Z)>Z1) continue;
            const int32 S=Out.P.Num();
            Out.P.Append({A,Bb,C}); Out.I.Append({S,S+1,S+2});
        }
        return Out;
    }

    // Height of the skin over the badge plane, sampled on a grid. On one
    // continuous sheet the badge follows it; over grille bars it stays flat.
    struct FSeat
    {
        static constexpr int NU=9,NV=7;
        double H[NU][NV]; double W=1.,Ht=1.; bool Follow=false;
        double At(double U,double V) const
        {
            if(!Follow) return 0.;
            const double A=FMath::Clamp((U/W+.5)*(NU-1),0.,NU-1.),B=FMath::Clamp((V/Ht+.5)*(NV-1),0.,NV-1.);
            const int I=FMath::Min(NU-2,int(A)),J=FMath::Min(NV-2,int(B));
            return FMath::Lerp(FMath::Lerp(H[I][J],H[I+1][J],A-I),FMath::Lerp(H[I][J+1],H[I+1][J+1],A-I),B-J);
        }
    };
    inline FSeat Rest(const FMesh& Whole,bool Front,double W,double Ht,FVector& Pos,FVector& N,FVector& U,FVector& V)
    {
        const double Reach=.75*(W+Ht)+1.;
        const FMesh Body=Window(Whole,Pos.Y-Reach,Pos.Y+Reach,Pos.Z-Reach,Pos.Z+Reach);
        const auto Axes=[&]{
            U=Front?-Y:Y; U=(U-N*FVector::DotProduct(U,N)).GetSafeNormal();
            V=FVector::CrossProduct(U,N); if(V.Z<0.) V=-V;
        };
        FSeat S; S.W=W; S.Ht=Ht;
        const FVector Upright=N;
        // Level the badge on the skin under its whole footprint, not on the
        // one triangle at its centre.
        for(int Pass=0;Pass<3;++Pass)
        {
            Axes();
            FVector P[4],Nm; bool Ok=true;
            const FVector At[4]={Pos-U*W*.4,Pos+U*W*.4,Pos-V*Ht*.4,Pos+V*Ht*.4};
            for(int K=0;K<4;++K) Ok&=Surface(Body,At[K].Y,At[K].Z,Front,P[K],Nm);
            if(!Ok) break;
            FVector Mean=FVector::CrossProduct(P[1]-P[0],P[3]-P[2]).GetSafeNormal();
            if(FVector::DotProduct(Mean,N)<0.) Mean=-Mean;
            if(FVector::DotProduct(Mean,N)<.9) break;
            N=Mean;
        }
        Axes();
        double Lo=1.e9,Hi=-1.e9;
        for(int I=0;I<FSeat::NU;++I) for(int J=0;J<FSeat::NV;++J)
        {
            const FVector At=Pos+U*(W*(I/(FSeat::NU-1.)-.5))+V*(Ht*(J/(FSeat::NV-1.)-.5));
            FVector P,Nm; double H=0.;
            if(Surface(Body,At.Y,At.Z,Front,P,Nm)) H=(P.X-At.X)*N.X; // along X, resolved on the plane normal
            S.H[I][J]=H; Lo=FMath::Min(Lo,H); Hi=FMath::Max(Hi,H);
        }
        S.Follow=Hi-Lo<1.1;
        if(!S.Follow)
        {
            // Over a grille the badge stands upright on the foremost bar.
            N=Upright;Axes();
            const FVector Middle=Pos;
            for(int I=-3;I<=3;++I) for(int J=-2;J<=2;++J)
            {
                FVector P,Nm;
                if(Surface(Body,Middle.Y+I*W/7.,Middle.Z+J*Ht/5.,Front,P,Nm)) Pos.X=Front?FMath::Max(Pos.X,P.X):FMath::Min(Pos.X,P.X);
            }
            // A leaning badge can still dip into a rolled edge: lift it clear.
            double Dip=0.;
            for(int I=0;I<=24;++I) for(int J=0;J<=8;++J)
            {
                const FVector At=Pos+U*(W*(I/24.-.5))+V*(Ht*(J/8.-.5));
                FVector P,Nm;
                if(Surface(Body,At.Y,At.Z,Front,P,Nm)) Dip=FMath::Max(Dip,(P.X-At.X)*N.X);
            }
            Pos+=N*FMath::Min(Dip,1.6);
        }
        return S;
    }

    inline void Draw(FMesh& M,const EmblemData::FDef& Def,FVector Origin,FVector U,FVector V,FVector N,double WidthCm,const FSeat& Seat)
    {
        const double Px=WidthCm/Def.W;
        const auto Bend=[&](double Uc,double Vc){return N*Seat.At(Uc,Vc);};
        for(int32 R=0;R<Def.NumRuns;++R)
        {
            const EmblemData::FRun& Run=Def.Runs[R];
            const double U0=(Run.X0-.5*Def.W)*Px,U1=(Run.X0+Run.Len-.5*Def.W)*Px;
            const double V0=(.5*Def.H-Run.Row)*Px,V1=V0-Px;
            const FColor Col=Def.Cols[Run.Col];
            const int32 S=M.P.Num();
            for(double Vq:{V0,V1}) for(double Uq:{U0,U1}) M.Vertex(Origin+U*Uq+V*Vq+Bend(Uq,Vq),N,Col);
            M.Tri(S,S+1,S+2); M.Tri(S+2,S+1,S+3);
        }
    }

    // Raised, individual metal glyphs. Sample each letter pad independently
    // so the word follows the crossbar without a carrier sheet.
    inline void MetalWord(FMesh& Trim,const FMesh& Body,const TCHAR* Text,double CentreY,
                          double Height,bool Front,double Advance,double Scale,FColor Tone,bool DarkEdge=false,const double* Plane=nullptr)
    {
        const FVector N=Front?X:-X;
        const double View=Front?-1.:1.;
        const int32 Count=FCString::Strlen(Text);
        for(int32 K=0;K<Count;++K)
        {
            const double Yc=CentreY+View*Advance*(K-.5*(Count-1));
            FVector Seat,Normal;
            if(!Surface(Body,Yc,Height,Front,Seat,Normal)) continue;
            if(Plane) Seat.X=*Plane;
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
        {48.,0.,6.,0.},      // 12 MC20: tail carries script lettering, no trident
        {53.,73.8,3.6,5.},   // 13 296 GTB
        // The bodies below carry their own badge seats; see Seated.
        {60.,60.,13.3,22.5},  // 14 765LT
        {44.2,62.4,6.9,21.8}, // 15 Revuelto
        {0.,78.4,0.,30.}      // 16 Charger
    };

    static const EmblemData::FDef* const Brand[]={&EmblemData::Toyota,&EmblemData::Nissan,&EmblemData::Mustang,
        &EmblemData::Bmw,&EmblemData::Porsche,&EmblemData::Audi,&EmblemData::Nissan,&EmblemData::HondaR,
        &EmblemData::Toyota,&EmblemData::Corvette,&EmblemData::Chevy,&EmblemData::Aston,&EmblemData::Maserati,&EmblemData::FerrariHorse,
        &EmblemData::McLarenWord,&EmblemData::LamboShield,&EmblemData::ChargerTail};
    static_assert(UE_ARRAY_COUNT(Spots)==RoadSportRoster::FamilyCount && UE_ARRAY_COUNT(Brand)==RoadSportRoster::FamilyCount);

    inline void Add(FMesh& Trim,const FMesh& Body,int Family)
    {
        auto DefFor=[&](bool Front)->const EmblemData::FDef&
        {
            return *Brand[Family];
        };
        const FSpot& Sp=Spots[Family];
        if(FSimAppOptions::Get().bEmblemProfile)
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
                // In the nose the letters span the upper lip, the opening and
                // the crossbar. Put each badge on one plane and carry it on a
                // solid dark block that runs back into the bar.
                const auto Block=[&](std::initializer_list<FVector2D> Shape){
                    double Xp=-1.e9; FVector P,Nm;
                    FBox2D Area(ForceInit); for(const auto& C:Shape) Area+=C;
                    const FMesh Local=Window(Body,Area.Min.X,Area.Max.X,Area.Min.Y,Area.Max.Y);
                    for(int32 I=0;I<=6;++I) for(int32 J=0;J<=12;++J)
                    {
                        const FVector2D C(FMath::Lerp(Area.Min.X,Area.Max.X,I/6.),FMath::Lerp(Area.Min.Y,Area.Max.Y,J/12.));
                        if(Surface(Local,C.X,C.Y,true,P,Nm)) Xp=FMath::Max(Xp,P.X);
                    }
                    if(Xp<0.) return Xp;
                    Xp+=.12;
                    const FColor Dark(24,26,30,120);
                    FVector2D Mid(0.,0.); for(const auto& C:Shape) Mid+=C/double(Shape.size());
                    const int32 Num=int32(Shape.size());
                    for(int32 K=0;K<Num;++K)
                    {
                        const FVector2D A=Shape.begin()[K],B=Shape.begin()[(K+1)%Num];
                        const auto At=[&](const FVector2D& Q,double Xq){return FVector(Xq,Q.X,Q.Y);};
                        const auto Face=[&](FVector Aa,FVector Bb,FVector Cc,FVector Out){
                            const FVector Geo=-FVector::CrossProduct(Bb-Aa,Cc-Aa);
                            if(FVector::DotProduct(Geo,Out)<0.) Swap(Bb,Cc);
                            const int32 S=Trim.P.Num();
                            for(const FVector& V:{Aa,Bb,Cc}) Trim.Vertex(V,Out,Dark);
                            Trim.Tri(S,S+1,S+2);
                        };
                        const FVector2D Side=((A+B)*.5-Mid).GetSafeNormal();
                        const FVector Out(0.,Side.X,Side.Y);
                        Face(At(Mid,Xp),At(A,Xp),At(B,Xp),X);
                        Face(At(A,Xp),At(B,Xp),At(A,Xp-.9),Out);
                        Face(At(B,Xp),At(B,Xp-.9),At(A,Xp-.9),Out);
                    }
                    return Xp;
                };
                double Main=0.,Small=0.; const double *MainAt=nullptr,*SmallAt=nullptr;
                if(Front)
                {
                    Main=Block({{-2.9,64.55},{2.9,64.55},{2.9,61.9},{2.2,61.7},{2.2,57.75},{-2.2,57.75},{-2.2,61.7},{-2.9,61.9}});
                    Small=Block({{-34.,61.},{-24.2,61.},{-24.2,59.2},{-34.,59.2}});
                    if(Main>0.) MainAt=&Main;
                    if(Small>0.) SmallAt=&Small;
                }
                MetalWord(Trim,Body,TEXT("GT"),BadgeY,BadgeZ+2.04,Front,2.81,1.18,Bright,true,MainAt);
                MetalWord(Trim,Body,TEXT("R"),BadgeY,BadgeZ-1.02,Front,0.,1.88,FColor(193,23,33,105),true,MainAt);
                MetalWord(Trim,Body,TEXT("NISM"),Front?-28.:-1.7,Front?60.1:65.85,Front,2.05,.62,Bright,false,SmallAt);
                MetalWord(Trim,Body,TEXT("O"),Front?-33.:3.45,Front?60.1:65.85,Front,0.,.62,FColor(195,21,32,108),false,SmallAt);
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
            const double Wd=Front?Sp.FrontW:Sp.RearW;
            FVector U,Vv;
            FSeat Seating=Rest(Body,Front,Wd,Wd*D.H/D.W,Pos,Nrm,U,Vv);
            if(Family==RoadSportRoster::Gtr && !Front)
            {
                // Dark round carrier, wide enough for the full wordmark.
                constexpr int32 N=48;
                const double R=.5*Wd+.35;
                const auto Rim=[&](int32 K,double Rad,double Up){
                    const double A=2.*PI*K/N,Uc=Rad*FMath::Cos(A),Vc=Rad*FMath::Sin(A);
                    return Pos+U*Uc+Vv*Vc+Nrm*(Seating.At(Uc,Vc)+Up);
                };
                const double Rows[][2]={{1.,-.3},{1.,.22},{.965,.38},{.5,.38},{.001,.38}};
                const int32 First=Trim.P.Num();
                for(const auto& Row:Rows) for(int32 K=0;K<N;++K)
                    Trim.Vertex(Rim(K,R*Row[0],Row[1]),Nrm,FColor(38,42,49,112));
                for(int32 J=1;J<5;++J) for(int32 K=0;K<N;++K)
                {
                    const int32 A=First+J*N+K,C=First+J*N+(K+1)%N;
                    Trim.Tri(A-N,C-N,A); Trim.Tri(A,C-N,C);
                }
                Pos+=Nrm*.40;
            }
            Draw(Trim,D,Pos+Nrm*.12,U,Vv,Nrm,Wd,Seating);
        }
    }
}
