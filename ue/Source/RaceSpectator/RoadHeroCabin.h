#pragma once
namespace HeroRoad
{
    inline FVector GaugeCentre(HeroRoadModel Model)
    {
        return Model==HeroRoadModel::R8?FVector(45.2,-36.2,83.2):FVector(52.5,-38.,92.2);
    }
    inline void GaugeBezel(FMesh& M,FVector C,double R,bool Analogue)
    {
        M.Rod(C+X*.97,C-X*.24,R+.64,Black,36);
        M.Rod(C+X*.13,C-X*.30,R+.30,Satin,36);
        M.Rod(C-X*.03,C-X*.36,R-.19,RoadScreen,36);
        if(!Analogue) return;
        for(int I=0;I<27;++I)
        {
            const double A=(-.748+I*1.496/26.)*PI;
            const FVector D=Y*FMath::Sin(A)+Z*FMath::Cos(A);
            const FVector P=C-X*.398+D*(R-.65);
            M.Line(P,P-D*(I%4==0?.93:.53),-X,I%4==0?.166:.113,I>=23?BrightRed:LampWhite);
            if(I%4==0&&I<25)
                M.Line(P-D*1.72-Z*.23,P-D*1.72+Z*.19,-X,.095,Ice);
        }
    }
    inline void Vent(FMesh& M,FVector C,double Half,double Height,double Skew,bool Round)
    {
        if(Round)
        {
            M.Rod(C+X*4.92,C-X*.073,Half+.70,Lower,36,.97);
            M.Rod(C+X*.55,C-X*.31,Half+.39,Satin,36,.96);
            M.Rod(C+X*.75,C-X*.37,Half-.92,Inlet,36,.96);
            for(int I=-2;I<=2;++I)
            {
                const double V=Height*I*.21,W=.874*FMath::Sqrt(Half*Half-V*V);
                const FVector A=C+FVector(-.48,-W,V),B=C+FVector(-.34,W,V+.19);
                M.Rod(A,B,.238,Seal,8,.64);
            }
            M.Rod(C+FVector(-.73,-1.4,.19),C+FVector(-.86,.98,.22),.51,Chrome,10,.53);
            return;
        }
        M.Loft({{C.X-1.23,Half+.81,C.Z-Height-1.,C.Z+Height+.78,C.Y},
            {C.X-.48,Half+1.,C.Z-Height-1.15,C.Z+Height+1.04,C.Y},
            {C.X+3.93,Half+.16,C.Z-Height-.26,C.Z+Height+.23,C.Y}},Satin,.48,30);
        M.Loft({{C.X-1.33,Half-.39,C.Z-Height-.16,C.Z+Height-.13,C.Y},
            {C.X+.8,Half-.11,C.Z-Height-.08,C.Z+Height-.02,C.Y}},Inlet,.45,26);
        for(int I=0;I<11;++I)
        {
            const double P=.84*(-1.+2.*I/10.);
            const FVector A=C+FVector(-1.48+FMath::Abs(P)*.42,Half*P-Skew,-Height*.78);
            const FVector B=C+FVector(-1.22+FMath::Abs(P)*.42,Half*P+Skew, Height*.78);
            M.Rod(A,B,.258,Lower,9,.58);
        }
        for(double S:{-1.,1.}) M.Rod(C+FVector(-1.52,S*(Half*.31)-.79,.19),
            C+FVector(-1.54,S*(Half*.31)+.78,.19),.42,Seal,10,.69);
    }

    static FVector SeatBack(double Y0,double Tall,double T,double U)
    {
        const double W=FMath::Lerp(23.8,18.55,Ease(T));
        return {-39.1-19.2*T+2.8*Sq(U)*(1.-.25*T)+1.5*Bell((T-.48)/.36),
            Y0+W*U,Tall*T+39.};
    }
    inline void Cushion(FMesh& M,double Y0,double X0,double Z0,double Span,double Depth,bool SoftRoad)
    {
        const auto Top=[&](double L,double U){
            const double D=FMath::Lerp(Span*.94,Span,L)*(1.-.14*Sq((L-.5)*2.));
            const double Bolster=Ease((FMath::Abs(U)-.55)/.45);
            return FVector(X0+Depth*(L-.52)-Sq(U)*2.,Y0+D*U,
                Z0-2.81*L+3.89*Bell((L-.68)/.54)+Bolster*(SoftRoad?4.5:6.15));
        };
        const FColor Foil=SoftRoad?FColor(61,70,79,198):Alcantara;
        M.Patch(29,29,[&](int J,int K) {return Top(J/28.,1.-2.*K/28.);},Foil);
        M.Patch(6,56,[&](int J,int K){
            const double A=2.*PI*K/56.;
            const double L=.5+.5*FMesh::Round(FMath::Cos(A),.47);
            const double U=FMesh::Round(FMath::Sin(A),.47);
            const FVector P=Top(L,U);
            return P+FVector((L-.5)*J*.37,U*J*.2,-J*.91);
        },SoftRoad?Lower:Hide,true);
        for(double S:{-1.,1.}) for(int J=0;J<18;++J)
        {
            const double L=.04+J*.0516;
            M.Line(Top(L,S*.615)+Z*.072,Top(L+.032,S*.615)+Z*.072,Z,.144,Stitch);
        }
        for(int J=0;J<4;++J) for(int K=0;K<14;++K)
        {
            const double U=-.62+K*.087;
            const double L=.15+.208*J+.04*U*U;
            M.Line(Top(L,U)+Z*.064,Top(L,U+.087)+Z*.064,Z,.108,SoftRoad?Hide:Stitch);
        }
    }
    inline void FrontChair(FMesh& M,double Centre,bool Gtr)
    {
        // Occupied volume in front of the actual backrest, not a solid loft
        // between upholstery and the windscreen. Feet remain in a footwell.
        const double Tall=Gtr?64.5:59.1;
        Cushion(M,Centre,-26.8,31.7,23.6,47.9,Gtr);
        const auto Point=[&](double T,double U) {
            FVector V=SeatBack(Centre,Tall,T,U);
            V.X+=Gtr?-.39:.64*Bell((T-.63)/.29);
            return V;
        };
        M.Skin(26,48,[&](int J,double A){
            const double T=J/25.;
            const double U=FMesh::Round(FMath::Sin(A),Gtr?.71:.52);
            const FVector V=Point(T,U);
            return V+X*(FMath::Cos(A)>0.?2.15*FMath::Cos(A):5.32*FMath::Cos(A));
        },Gtr?FColor(67,76,83,190):Alcantara);
        const double FixedZ=Gtr?106.8:101.8;
        M.Loft({{-64.7,8.2,FixedZ-9.8,FixedZ+5.24,Centre},{-61.9,11.0,FixedZ-12.4,FixedZ+6.5,Centre},
            {-57.5,10.0,FixedZ-10.1,FixedZ+6.1,Centre},{-54.1,7.35,FixedZ-6.21,FixedZ+3.15,Centre}},
            Gtr?Hide:Alcantara,.69,28);
        for(double S:{-1.,1.}) {
            const auto Seam=[&](double T) {
                const FVector Q=Point(T,S*.63);
                return Q+X*1.82;
            };
            for(int J=0;J<22;++J) {
                const double T=.03+J*.0428;
                M.Line(Seam(T),Seam(T+.026),X,.132,Stitch);
            }
            M.Rod({-44.,Centre+S*18.95,24.},{-9.5,Centre+S*18.95,24.02},1.38,Seal,12);
        }
        M.Rod({-30.2,Centre+FMath::Sign(-Centre)*18.,30.},
            {-27.2,Centre+FMath::Sign(-Centre)*16.5,42.},1.86,Black,12);
        M.Oval({-27.,Centre+FMath::Sign(-Centre)*16.45,41.4},{1.94,2.1,1.35},DarkRed,14);
    }
    inline void RearRoom(FMesh& M,bool R8)
    {
        if(R8) {
            M.Loft({{-67.5,65.,29.2,37.1},{-77.7,65.,26.4,36.6},{-88.,64.4,26.3,35.3}},Alcantara,.62,30);
            M.Patch(22,36,[&](int J,int K){
                const double V=J/21.,U=1.-2.*K/35.;
                return FVector(-86.-7.41*V+2.64*Sq(U),69.6*U,36.+V*(38.3-2.37*U*U));
            },Lower);
            M.Rod({-94.9,-68.1,71.45},{-94.9,68.1,71.45},1.64,Seal,15);
            return;
        }
        M.Loft({{-141.,57.6,26.,29.},{-120.,65.5,22.,27.},{-79.,65.,17.,24.}},Lower,.70,20);
        for(double S:{-1.,1.}) {
            Cushion(M,S*32.,-99.5,32.6,20.4,31.9,true);
            M.Loft({{-127.,16.55,32.,78.8,32.*S},{-121.,19.2,34.,78.4,32.*S},{-114.,18.,34.5,67.6,32.*S}},
                FColor(66,72,79,193),.47,24);
            M.Oval({-129.,S*31.5,77.5},{4.18,9.13,7.5},Hide,20);
            for(int I=0;I<5;++I)
                M.Line({-114.4-I*.81,S*32.-12.3,39.+I*5.9},{-114.4-I*.81,S*32.+12.3,39.4+I*5.9},X,.15,Stitch);
        }
        M.Loft({{-135.,10.,30.,71.0},{-105.,11.5,28.,59.},{-82.,9.9,21.,44.5}},Lower,.44,24);
        M.Rod({-115.7,0.,56.},{-115.6,0.,72.6},3.83,Seal,20,.65);
    }
    inline void Doors(FMesh& M,const FCoachSkin& C)
    {
        const bool R8=C.R8();
        for(double S:{-1.,1.})
        {
            const auto Card=[&](double T,double V) {
                const double Q=FMath::Lerp(R8?-82.:-125.,R8?90.:94.,T);
                const FStation K=C.Station(Q);
                return FVector(Q,S*(K.W-12.4-(R8?4.4:6.0)*Bell((V-.46)/.12)-
                    3.20*Bell((T-.70)/.31)*(1.-V)),
                    FMath::Lerp(23.0+2.81*Sq(T-.5),K.Belt-1.15,V)+2.82*Bell((T-.67)/.21)*V*(1.-V));
            };
            M.Patch(42,34,[&](int J,int K){
                const double U=(S>0.?33-K:K)/33.;
                return Card(J/41.,U);
            },Lower);
            // Rolled inner sill bridges the floor pan to the door card.
            // It is a narrow returned edge, not a giant interior block.
            M.Patch(38,9,[&](int J,int K){
                const double T=J/37.,W=(S>0.?K:8-K)/8.;
                const FVector A=Card(T,0.);
                return FMath::Lerp(A-Y*S*.09,FVector(A.X,S*65.64,20.07),W);
            },Lower);
            M.Patch(26,45,[&](int J,int K){
                const double U=(S>0.?J:25-J)/25.;
                const double T=.07+.87*K/44.;
                return Card(T,.398+.41*(1.-Sq(T-.57))*U+.065*Bell((T-.77)/.18))
                    -Y*(S*(.09+.89*FMath::Sin(PI*U)));
            },R8?Alcantara:FColor(79,87,96,185));
            for(int I=0;I<40;++I) {
                const double A=.10+.81*I/40.,B=A+.02025;
                M.Line(Card(A,.594)-Y*(S*.91),Card(B,.594)-Y*(S*.91),-S*Y,.14,Stitch);
            }
            const FVector Pocket=Card(.575,.287)-Y*S*.64;
            M.Ring(Pocket,9.18,1.12,Seal,48);
            M.Ring(Pocket-Y*(S*1.21),7.38,.38,Lower,44);
            for(int J=-5;J<=5;++J) {
                const double V=J*1.06;
                const double W=.83*FMath::Sqrt(7.04*7.04-V*V);
                M.Line(Pocket+FVector(-W,-S*1.63,V),Pocket+FVector(W,-S*1.63,V),-S*Y,.115,Net);
            }
            const FVector Pull=Card(.76,.75)-Y*(S*2.06);
            const FVector Rest=Card(.59,.52)-Y*(S*4.35);
            M.Rod(Rest-X*4.3,Pull+X*5.20,2.71,Seal,17,.69);
            M.Rod(Pull-X*5.2,Pull+X*2.3,1.05,Satin,12,.67);
            M.Rod(Rest-X*20.2,Rest+X*8.,2.89,Hide,18,.82);
            for(int J=0;J<3;++J)
                M.Oval(Rest+FVector(-2.83+J*3.63,-S*.71,2.19),{1.25,1.15,.42},Black,14);
        }
    }
    inline void Dash(FMesh& M,const FCoachSkin& S)
    {
        const bool R8=S.R8();
        const double Top=R8?83.8:93.4, Reach=R8?46.8:54.1, Half=R8?73.6:74.4;
        // Cross section of a rolled instrument panel, with soft facings and
        // end returns that close against the A-pillars. No slab joins the seat.
        constexpr double R[]={0.,.09,.25,.63,.88,1.,1.,.84,.47,.14,0.};
        constexpr double H[]={-.77,-.90,-.97,-1.,-.79,-.13,0.,.087,.071,-.01,-.22};
        M.Patch(UE_ARRAY_COUNT(R),72,[&](int J,int K){
            const double U=-1.+2.*K/71.;
            const double X0=Reach+4.28*(1.-U*U), Z0=Top-4.1*FMath::Pow(FMath::Abs(U),5.);
            const double Drop=R8?26.:28.;
            return FVector(X0+(S.BayFront-X0+.8)*R[J],U*Half*(.972+.028*H[J]),Z0+Drop*H[J]);
        },R8?Hide:Lower);
        // The fine upholstery seam changes height as it follows the bezel.
        for(int I=0;I<56;++I)
        {
            const double A=-1.+2.*I/56.,B=-1.+2.*(I+1)/56.;
            const auto Q=[&](double U){return FVector(Reach+4.28*(1.-Sq(U))-.115,Half*U*.969,
                Top-9.35-(R8?3.7:4.11)*FMath::Pow(FMath::Abs(U),4.));};
            M.Line(Q(A),Q(B),-X,.20,Stitch);
        }
        // Headlight and windscreen seals continue into the dashboard.
        for(double Sg:{-1.,1.}) {
            const FVector A=S.Deck(S.BayFront,Sg*.826)-Z*.42;
            const auto B=S.Canopy(S.P.RailCount-2.,Sg*.71);
            M.Rod(A+X*.4,B-Z*1.61,1.36,Seal,16,.77);
        }
        const FVector C=GaugeCentre(S.Model);
        const double Z0=C.Z;
        M.Loft({{C.X-1.84,R8?15.44:17.1,Z0-7.03,Z0+7.64,C.Y},
            {C.X+.51,R8?16.35:18.4,Z0-8.68,Z0+8.56,C.Y},
            {C.X+9.44,R8?16.25:18.87,Z0-9.59,Z0+9.21,C.Y}},Alcantara,.64,35);
        M.Loft({{C.X-2.2,R8?14.66:16.91,Z0-6.36,Z0+6.33,C.Y},
            {C.X-.95,R8?15.44:17.23,Z0-6.89,Z0+6.96,C.Y}},Seal,.46,32);
        if(R8)
        {
            M.Loft({{C.X-2.38,13.8,Z0-5.5,Z0+5.44,C.Y},
                {C.X-1.02,14.3,Z0-6.04,Z0+6.06,C.Y}},RoadScreen,.42,34);
            for(double Sg:{-1.,1.})
            {
                const double U=C.Y+9.7*Sg;
                for(int I=0;I<5;++I) {
                    M.Line({C.X-2.45,U-1.8,Z0+2.42-.81*I},{C.X-2.45,U+1.64,Z0+2.42-.81*I},
                        -X,.139,I<2?Display:Seal);
                }
            }
            Vent(M,{47.1,5.28,74.5},12.05,2.9,.62,false);
            Vent(M,{48.6,-61.2,74.6},6.35,3.7,.84,false);
            Vent(M,{53.,60.82,76.2},5.4,2.96,-.72,false);
            for(int I=0;I<3;++I) {
                const FVector D(48.7,-4.+I*7.3,63.7);
                M.Rod(D+X*1.5,D-X*.59,2.36,Seal,24);
                M.Rod(D-X*.51,D-X*.68,2.17,Satin,24);
                M.Rod(D-X*.60,D-X*.75,1.88,Lower,24);
                M.Line(D+Z*.68-X*.84,D+Z*1.52-X*.84,-X,.177,Ice);
            }
        }
        else
        {
            GaugeBezel(M,{C.X-2.26,C.Y,Z0},5.21,true);
            GaugeBezel(M,{C.X-2.38,C.Y-10.2,Z0-.46},4.37,true);
            GaugeBezel(M,{C.X-2.37,C.Y+10.27,Z0-.28},3.6,true);
            Vent(M,{56.1,-64.5,83.5},5.1,4.8,.0,true);
            Vent(M,{58.1,63.4,85.6},5.62,5.16,.0,true);
            // The real 8-inch center display sits high, ahead of the central
            // vents, with thin side control stacks and a separate silver frame.
            M.Loft({{52.2,15.65,77.61,94.37,6.86},{54.6,17.9,75.2,96.9,6.86},
                {64.3,15.9,75.4,95.7,6.8}},Satin,.49,36);
            M.Loft({{52.06,12.31,79.98,92.29,6.86},{54.25,12.94,79.01,93.08,6.86}},
                RoadScreen,.32,32);
            for(double SG:{-1.,1.}) {
                for(int J=0;J<5;++J)
                    M.Line({51.98,6.86+SG*14.4-.95,90.67-1.38*J},{51.98,6.86+SG*14.4+.95,90.67-1.38*J},-X,.34,Black);
                M.Rod({52.0,6.86+SG*14.1,81.35},{51.65,6.86+SG*14.1,81.35},1.06,Satin,16);
            }
            for(int J=0;J<12;++J)
            {
                const double A=PI*(-.62+J*.102),B=A+PI*.070;
                M.Line({51.982,6.86+4.61*FMath::Sin(A),85.5+4.04*FMath::Cos(A)},
                    {51.982,6.86+4.61*FMath::Sin(B),85.5+4.04*FMath::Cos(B)},-X,.17,Ice);
                for(double Sg:{-1.,1.}) if(J<5)
                    M.Line({51.980,6.86+Sg*6.21,88.74-1.36*J},
                        {51.98,6.86+Sg*(8.12+.7*Bell((J-2.)/1.2)),88.74-1.36*J},-X,.18,Display);
            }
            Vent(M,{52.9,6.86,72.5},12.54,2.61,.0,false);
            M.Rod({51.25,6.86,70.18},{51.23,6.86,74.94},.31,Seal,8);
            for(double Sg:{-1.,1.})
                M.Rod({54.,6.86+Sg*9.51,63.96},{51.25,6.86+Sg*9.51,63.96},2.19,Satin,24);
            for(int K=0;K<10;++K)
            {
                const double U=K%5-2.,Z1=63.0+(K/5)*2.2;
                M.Loft({{51.2,1.07,Z1-.56,Z1+.56,6.86+U*2.86},{52.6,1.26,Z1-.71,Z1+.74,6.86+U*2.86}},
                    Black,.28,10);
            }
        }
        const FVector Wheel=HeroDriverRig(S.Model).Grip;
        M.Rod(Wheel+X*25.3+Z*2.1,Wheel+X*.11+Z*.16,4.76,Lower,24,.83);
        M.Rod(Wheel+X*11.,Wheel+X*3.94,3.73,Seal,19,.83);
    }

    inline void Tunnel(FMesh& M,bool R8)
    {
        const double C=R8?0.:4.7,Start=R8?-74.:-89.;
        M.Loft({{Start,11.8,21.3,41.5,C},{-47.2,14.7,20.1,48.8,C},{-18.7,14.1,18.1,48.9,C},
            {6.35,12.8,17.8,50.4,C},{30.7,13.9,19.4,55.8,C},{55.3,R8?12.16:17.5,19.5,60.3,C}},
            Lower,.55,38);
        M.Loft({{-60.,10.45,40.3,49.35,C},{-36.,10.82,44.8,51.1,C},{-19.,10.2,45.0,50.9,C}},
            R8?Alcantara:Hide,.45,30);
        M.Loft({{-14.2,10.43,45.2,49.67,C},{-.35,10.17,47.2,51.42,C},{17.6,11.05,49.5,55.08,C},
            {28.4,10.3,51.8,56.71,C}},R8?Carbon:Satin,.49,30);
        const double X0=R8?15.7:18.1;
        M.Loft({{X0-4.7,4.27,49.3,54.73,C},{X0-.31,4.48,49.2,56.16,C},{X0+4.1,3.96,49.7,55.66,C}},
            Seal,.72,24);
        M.Rod({X0,C,53.9},{X0-2.,C,R8?61.43:62.75},1.65,Satin,16,.85);
        M.Oval({X0-2.04,C,R8?61.91:63.12},R8?FVector(3.61,2.91,2.26):FVector(2.84,2.56,3.17),Hide,22);
        M.Rod({-.85,C,51.39},{-.85,C,52.83},2.81,Satin,30,.98);
        M.Rod({-.85,C,52.83},{-.85,C,53.10},2.47,Seal,30,.98);
        if(!R8) {
            M.Rod({-36.,C+7.71,47.5},{-14.56,C+8.32,53.9},1.91,Seal,18,.80);
            M.Rod({-24.73,C+8.01,50.82},{-13.16,C+8.36,54.0},2.08,Hide,18,.76);
        }
        for(double S:{-1.,1.}) for(int J=0;J<3;++J)
        {
            const double Y0=C+S*(J<2?7.31:6.71);
            const double X1=R8?-4.22+J*4.45:1.11+J*4.08;
            M.Oval({X1,Y0,51.31+J*.54},{1.43,1.2,.57},Seal,14);
        }
    }

    inline void Cabin(FMesh& M,const FCoachSkin& Skin)
    {
        const bool R8=Skin.R8();
        const double Y0=R8?36.2:38.;
        M.Loft({{R8?-93.:-141.,67.,15.6,20.4},{-51.,70.,14.3,21.3},{-20.,70.4,14.3,21.6},
            {47.,70.4,14.3,21.7},{75.,64.5,15.25,22.3},{96.,62.5,17.1,27.2}},Lower,.79,30);
        for(double S:{-1.,1.}) {
            M.Loft({{-43.,18.3,20.91,22.35,S*Y0},{0.,19.1,21.1,22.43,S*Y0},{61.7,19.1,21.0,23.3,S*Y0}},
                Alcantara,.68,24);
            FrontChair(M,S*Y0,!R8);
        }
        RearRoom(M,R8);
        Doors(M,Skin);
        Dash(M,Skin);
        Tunnel(M,R8);
        // Pedals and a resting foot ledge beneath the supported column.
        for(int I=0;I<3;++I) {
            const double U=-Y0-12.61+I*10.03;
            M.Rod({70.,U,24.0},{65.3,U,39.35},I==0?2.06:1.52,Satin,10,.58);
            for(int J=0;J<5;++J)
                M.Line({67.9-J*.77,U-1.25,27.29+J*2.02},{67.9-J*.77,U+1.25,27.29+J*2.02},-X,.22,Seal);
        }
        const FVector Head=HeroDriverRig(Skin.Model).Helmet;
        M.Oval(Head+FVector(-8.55,0.,-32.7),{9.2,14.7,18.1},Fabric,26);
        M.Rod(Head-Z*19.3-X*1.02,Head-Z*2.74,5.62,Seal,18);
        M.Line(Head+FVector(-.97,-16.35,-21.7),Head+FVector(2.67,13.52,-49.2),X+Z*.14,4.25,Hide);
        M.Rod(Head+FVector(-.98,-15.3,-26.5),Head+FVector(12.74,-17.35,-39.65),5.2,Fabric,18);
        M.Rod(Head+FVector(-.95,15.3,-26.5),Head+FVector(12.58,17.35,-39.65),5.2,Fabric,18);
    }

    inline void EngineGlassBay(FMesh& M)
    {
        M.Loft({{-167.,52.,35.,56.9},{-143.,61.,34.5,59.2},{-105.,58.9,33.8,61.3},
            {-88.,59.7,36.8,64.4}},Lower,.49,32);
        for(double S:{-1.,1.})
        {
            M.Loft({{-144.,10.7,58.25,68.55,S*22.3},{-118.6,12.41,60.6,72.54,S*22.3},
                {-98.8,11.4,62.9,73.72,S*22.3}},Carbon,.56,28);
            for(int J=0;J<5;++J) {
                const double A=-137.4+J*7.72,H=70.35+J*.81;
                M.Rod({A,S*16.6,H-.41},{A-1.63,S*28.35,H-.69},1.85,Satin,15,.77);
            }
            M.Rod({-150.,S*49.1,66.87},{-103.,-S*38.6,76.03},2.40,Chrome,16,.87);
            M.Oval({-154.2,S*36.8,66.2},{7.64,8.76,3.1},Seal,26);
        }
        M.Loft({{-140.,9.55,58.7,69.4},{-110.,11.7,63.0,74.52},{-96.,8.7,63.5,75.4}},Satin,.51,28);
    }
}

inline FMesh HeroSteering(HeroRoadModel Model)
{
    using namespace HeroRoad;
    const bool R8=Model==HeroRoadModel::R8;
    FMesh M;
    M.Skin(76,17,[&](int J,double Coil){
        const double A=2.*PI*J/75.,U=FMath::Cos(A),V=FMath::Sin(A);
        const double Z0=R8?FMath::Max(-14.8,17.3*V):17.18*V;
        const double R=1.52+.194*Bell(V/.44);
        const double B=R*FMath::Cos(Coil);
        return FVector(-.75+R*FMath::Sin(Coil),U*(16.25+B),Z0+V*B);
    },R8?Alcantara:Hide,false);
    M.Rod({4.6,0.,0.},{-1.9,0.,0.},6.48,Seal,32,.90);
    if(R8) {
        M.Oval({-3.20,0.,.79},{2.74,6.73,6.69},Lower,32);
        M.Rod({-5.67,0.,.79},{-5.81,0.,.79},2.0,Seal,24,.90);
        for(double S:{-1.,1.}) {
            M.Rod({-1.60,S*3.96,-2.96},{-.36,S*4.71,-13.98},1.31,Satin,10,.54);
            M.Rod({-1.76,S*5.46,0.},{-.69,S*14.93,.70},2.01,Lower,15,.63);
            M.Rod({-.12,S*8.11,2.0},{3.54,S*11.44,5.57},1.16,Satin,11,.63);
            M.Rod({-.50,S*8.41,-5.3},{-2.57,S*8.41,-5.3},1.9,S>0.?RedOff:Chrome,20);
            for(int K=0;K<3;++K)
                M.Line({-3.56, S*(6.6+K*1.67),1.25},{-3.37,S*(7.18+K*1.67),1.23},-X,.33,Seal);
        }
        M.Rod({-.7,-4.6,-13.04},{-.70,4.6,-13.04},1.24,Satin,12,.60);
    } else {
        M.Oval({-3.1,0.,.69},{2.84,6.43,5.85},Lower,30);
        for(double S:{-1.,1.}) {
            M.Rod({-1.44,S*4.64,-.78},{-.63,S*14.95,.81},2.40,Seal,18,.71);
            M.Rod({-1.03,S*4.66,-3.03},{-.14,S*2.75,-14.92},1.93,Satin,14,.56);
            M.Rod({.54,S*7.81,1.69},{3.90,S*10.65,6.33},.95,Chrome,12,.64);
            for(int I=0;I<2;++I) for(int K=0;K<3;++K)
                M.Oval({-3.49,S*(7.2+K*1.61),.15+1.49*I},{.36,.68,.42},Lower,12);
        }
    }
    // The wrist cuff at (-5.83,+/-16.28,0) is exactly where the app's
    // steering-linked forearm ends. Wrap the fingers onto the rim, not the air.
    for(double S:{-1.,1.})
    {
        M.Loft({{-7.05,2.76,-2.88,2.62,16.28*S},{-5.57,3.19,-3.38,3.37,16.42*S},
            {-3.13,2.60,-3.64,3.38,16.48*S},{-.7,1.88,-2.86,2.88,17.53*S}},
            Fabric,.69,20);
        for(int I=0;I<4;++I)
            M.Skin(11,9,[&](int J,double A){
                const double T=-1.12+.273*J;
                const double R=2.50+.67*FMath::Cos(A);
                return FVector(-.36+R*FMath::Sin(T),S*(16.48+R*FMath::Cos(T)),2.86-I*1.79+.73*FMath::Sin(A));
            },Fabric);
        M.Rod({-4.0,15.41*S,-1.16},{-2.69,13.1*S,2.57},1.27,Fabric,15);
    }
    return M;
}
inline FMesh HeroReadout(int32 Gear,int32 RPMBand,HeroRoadModel Model)
{
    using namespace HeroRoad;
    FMesh M;
    const FVector C=GaugeCentre(Model);
    const bool R8=Model==HeroRoadModel::R8;
    const int32 Bits[]={63,6,91,79,102,109,125,7,127,111};
    const int BitsOn=Bits[FMath::Clamp(Gear,0,9)];
    const auto At=[&](double Y0,double Z0) {return C+FVector(R8?-2.47:-2.92,Y0,Z0);};
    const auto Segment=[&](int Bit,double A,double B,double D,double E){
        M.Line(At(A,B),At(D,E),-X,.27,BitsOn&Bit?LampWhite:RoadScreen);
    };
    Segment(1,-.95,1.89,.97,1.89);Segment(2,.97,1.89,.97,0.);Segment(4,.97,0.,.97,-1.89);
    Segment(8,.97,-1.89,-.95,-1.89);Segment(16,-.95,-1.89,-.95,0.);
    Segment(32,-.95,0.,-.95,1.89);Segment(64,-.95,0.,.97,0.);
    const double L=-.724,R=.724;
    if(R8)
    {
        for(int J=0;J<23;++J)
        {
            const double T=PI*FMath::Lerp(L,R,J/22.);
            M.Line(At(6.35*FMath::Sin(T),4.63*FMath::Cos(T)),At(5.4*FMath::Sin(T),3.83*FMath::Cos(T)),
                -X,J%4==0?.29:.21, J>=19?RedOff:J*18<23*RPMBand?Display:Chrome);
        }
    }
    else
    {
        const double T=PI*FMath::Lerp(L,R,FMath::Clamp(RPMBand,0,18)/18.);
        const FVector D(0.,FMath::Sin(T),FMath::Cos(T));
        M.Line(At(0.,0.)+D*1.91,At(0.,0.)+D*4.66,-X,.18,BrightRed);
    }
    return M;
}
