// Dashboard vents, seats and trim of the two cars of RoadNewCoupeArt.h.
// Included inside RoadArt, right after RoadNewCoupeArt.h.
#pragma once

// The 982 has raked, flat-bottomed vents with the surround rolled
// back into the pad. Construct the casing, trim, throat and blades from
// one section so no second cylinder can poke through the upper surface.
void FNewCoach::ArchVent(double V,FColor Leather)
{
    constexpr int Sides=48;
    const bool Centre=FMath::Abs(V)<15.;
    const double H=Centre?78.05:75.37, Rake=Centre?.54:.39;
    const auto At=[&](double U,double B,double Depth){
        return FVector(25.16+Depth+Rake*B*5.16,V+5.1*(1.+.065*B)*U,H+B*5.16);
    };
    const auto Rim=[&](double T,double R,double Depth){
        const bool Top=FMath::Sin(T)>0.;
        return At(R*FMesh::Round(FMath::Cos(T),Top?.94:.61),
                  R*FMesh::Round(FMath::Sin(T),Top?.89:.53),Depth);
    };
    const auto Hood=[&](double T,double Angle){
        return Rim(Angle,1.057+.116*FMath::Sin(UE_DOUBLE_PI*T),.62+19.*T)-Z*(10.7*Sq(T));
    };
    M.Patch(13,Sides,[&](int J,int K){
        return Hood(1.-J/12.,-K*2.*UE_DOUBLE_PI/Sides);
    },Leather,true);
    M.Patch(5,Sides,[&](int J,int K){
        const double R[]={1.057,1.017,.973,.932,.903};
        const double D[]={.62,.16,-.011,.052,.26};
        return Rim(-K*2.*UE_DOUBLE_PI/Sides,R[J],D[J]);
    },Steel,true);
    M.Patch(3,Sides,[&](int J,int K){
        return Rim(-K*2.*UE_DOUBLE_PI/Sides,.903-.018*J,.26+.73*J);
    },Black,true);
    const int32 Floor=M.P.Num();
    M.Vertex(At(0.,0.,1.72),(-X+Rake*Z).GetSafeNormal(),Black);
    for(int K=0;K<Sides;++K) M.Tri(Floor,Floor-Sides+K,Floor-Sides+(K+1)%Sides);
    for(int I=0;I<6;++I)
    {
        const double B=-.672+.264*I;
        const double Span=.916*FMath::Pow(1.-FMath::Pow(FMath::Abs(B)/.916,
            2./(B>0.?.89:.53)),.5*(B>0.?.94:.61));
        M.Patch(3,7,[&](int J,int K){
            return At((1.-K/3.)*Span,B+(J-1)*.022,J==1?.395:.834);
        },FColor(69,70,73,154));
    }
    for(double A:{-.27,.27}) M.Rod(At(A,-.9,1.37),At(A,.9,1.37),.106,Hide,8);
    const FVector Grip=At(0.,.12,.27);
    M.Loft({{Grip.X-.34,1.28,Grip.Z-.129,Grip.Z+.153,V},
        {Grip.X-.11,1.68,Grip.Z-.277,Grip.Z+.349,V},
        {Grip.X+.38,1.63,Grip.Z-.237,Grip.Z+.386,V}},Steel,.52,14);
    if(Centre)
    {
        for(int I=0;I<8;++I)
            M.Patch(2,13,[&](int J,int K){
                return Hood(.115+.052*I+.018*J,1.57+(K-6)*.086)+Z*.046;
            },Inlet);
    }
}

inline void AppendNewCoachSeatInsert(FMesh& M,FMesh* DriverSeat,bool Mid,const FColor& Stitch)
{
    for(double S:{-1.,1.})
    {
        const double V=37.*S;
        // The final upholstered insert belongs to the driver cushion, not hard trim.
        FMesh& Insert=(S<0.&&DriverSeat)?DriverSeat[0]:M;
        Insert.Patch(7,21,[&](int J,int K){
            const double T=J/6.,U=K/10.-1.;
            return FVector(-47.+35.*T,V+15.2*U,39.31+.74*FMath::Sin(T*UE_DOUBLE_PI*.5)-1.36*Sq(U));
        },FColor(Mid?46:35,Mid?45:32,Mid?46:33,237));
        for(int I=0;I<13;++I)
        {
            const double P=I/13.,Q=(I+.56)/13.;
            const auto Seam=[&](double T){
                return FVector(-48.+37.*T,V+13.*S,39.74+.65*FMath::Sin(T*UE_DOUBLE_PI*.5));
            };
            Insert.Rod(Seam(P),Seam(Q),.145,Stitch,6);
        }
    }
}

void FNewCoach::Cabin(FMesh* LegacyLegs,FMesh* Pedals,FMesh* DriverSeat,FMesh* OriginalToeBoard)
{
    // Leave the seating volume hollow. Roof, rear bulkhead and sill
    // closures are distinct from the seats, pedals and centre tunnel.
    const FColor Stitch(179,40,45,195),Leather(35,36,40,170),Slate(81,85,91,155);
    M.Loft({{Mid?-84.:-99.,64.,13.,18.},{-48.,74.,13.,17.},{68.,69.,13.,18.}},Fabric,.2,20);
    if(Mid)
        M.Loft({{-176.,56.,22.,79.},{-117.,57.,18.,78.},{-88.,63.,18.,81.},
            {-81.,63.,18.,65.}},Fabric,.24,18);
    else
    {
        // Keep the trunk walls inside the wheel tubs; only the parcel
        // shelf spans over them.
        M.Loft({{-178.,61.,76.5,92.},{-145.,65.,76.5,94.},{-134.,65.,76.5,85.}},Leather,.24,20);
        M.Loft({{-178.,50.,19.,84.},{-145.,50.,18.,84.},{-134.,50.,18.,84.},
            {-126.,50.,16.,42.},{-100.,51.,17.,37.},{-83.,58.,18.,34.}},Leather,.24,20);
        for(double S:{-1.,1.})
            M.Pad({-141.,S*32.,96.},{5.,12.6,7.},Leather);
    }
    (OriginalToeBoard?*OriginalToeBoard:M).Loft({{58.,69.,14.,60.},{D.Cowl+1.,67.,14.,73.}},Fabric,.19,18);
    for(double S:{-1.,1.})
    {
        const double V=37.*S;
        M.Loft({{Mid?-82.:-93.,4.,17.,71.,S*63.},{-38.,4.,17.,76.,S*69.},
            {39.,4.,17.,76.,S*69.},{76.,5.,17.,73.,S*64.}},Leather,.29,16);
        // Close the upper door lining up to the window scraper. The
        // taller G87 previously exposed the inside of the painted shell.
        const auto WindowLedge=[&](double U,double V){
            const double Q=FMath::Lerp(Mid?-71.:-81.,D.Cowl,U);
            const FVector B=Skin(Q,S*Open(Q));
            const FVector A(Q,S*(65.23-4.12*Sq(2.*U-1.)),72.66);
            return FMath::Lerp(A,B,V)+Z*(2.13*4.*V*(1.-V));
        };
        M.Patch(8,38,[&](int J,int K){
            return WindowLedge(S>0.?K/37.:1.-K/37.,J/7.);
        },Leather);
        M.Patch(3,38,[&](int J,int K){
            return WindowLedge(K/37.,.38+.04*J)-S*.19*Y;
        },Mid?Slate:Hide);
        M.Rod({-49.,S*70.,55.},{14.,S*69.,59.},2.81,Hide,12);
        M.Rod({-12.,S*69.,58.},{7.,S*69.,71.},1.8,Slate);
        M.Rod({6.,S*69.,71.},{18.,S*69.,72.},.87,Bright);
        M.Ring({31.,S*65.,39.},8.1,.59,Black,24);
        M.Ring({31.,S*64.,39.},6.6,.65,Fabric,24);
        M.Rod({-56.,S*70.,67.},{22.,S*70.,71.},.23,Stitch,6);
        FMesh& Bottom=(S<0.&&DriverSeat)?DriverSeat[0]:M;
        FMesh& BackSeat=(S<0.&&DriverSeat)?DriverSeat[1]:M;
        Bottom.Loft({{-61.,18.,19.,36.,V},{-41.,23.,20.,39.,V},{-14.,23.,23.,39.,V},
            {-4.,18.,26.,36.,V}},Fabric,.46,18);
        BackSeat.Rod({-52.,V,36.},{-68.,V,94.},6.49,Leather,20,2.71);
        BackSeat.Pad({-67.,V,100.},{5.4,12.3,10.6},Leather);
        for(double B:{-1.,1.})
        {
            BackSeat.Rod({-49.,V+18.*B,37.},{-64.,V+18.*B,88.},5.,Mid?Hide:Stitch,14,1.12);
            BackSeat.Rod({-64.,V+B*18.,88.},{-69.,V+B*7.,103.},4.,Mid?Hide:Stitch,12);
            Bottom.Rod({-52.,V+B*19.,38.},{-9.,V+B*18.,39.},3.9,Leather,14);
            BackSeat.Rod({-46.,V+B*17.,40.},{-60.,V+B*17.,86.},.28,Mid?Stitch:Steel,6);
        }
        const auto Insert=[&](double T,double U) {
            const double H=37.5+T*51.35, C=FMath::Lerp(-44.93,-58.42,T);
            return FVector(C+3.11*Sq(U)+1.58*Bell((T-.28)/.21),
                V+(15.46+1.63*Bell((T-.74)/.18)-2.93*Sq(T))*U,H-1.64*Sq(U));
        };
        BackSeat.Patch(19,19,[&](int J,int K){
            return Insert(J/18.,1.-K/9.);
        },Mid?FColor(64,62,62,240):FColor(87,41,46,179));
        for(int Band=0;Band<4;++Band){
            BackSeat.Patch(3,19,[&](int J,int K){
                const double U=K/9.-1.;
                return Insert(.162+.208*Band+J*.007+.021*Sq(U),U)+.172*X;
            },Leather);
        }
    }
    M.Loft({{-73.,11.,16.,42.},{-32.,12.,17.,45.},{6.,12.,16.,43.},
        {23.,13.,16.,53.},{40.,15.,16.,65.}},Leather,.26,16);
    M.Loft({{-56.,9.,43.,46.},{-40.,11.,44.,48.},{-23.,9.6,42.,46.}},Hide,.43,16);
    for(double S:{-1.,1.})
    {
        M.Rod({-22.,S*10.4,45.},{5.,S*10.6,43.},.56,Steel);
        M.Rod({5.,S*10.6,43.},{21.,S*12.6,53.},.57,Steel);
        for(int K=0;K<5;++K)
            M.Oval({-13.+K*3.5,S*7.9,45.3-K*.28},{1.35,1.66,.64},K==1?Slate:Black,8);
    }
    M.Oval({3.,0.,44.},{6.9,6.1,3.85},Black);
    ConsoleArt::SelectorBoot(M,{3.,0.,45.},{2.37,0.,52.},5.18,Steel);
    if(!Mid) M.Oval({-14.,3.,45.6},{3.45,3.45,1.55},Steel);
    DashboardPad(M,Mid?4:3,Leather,[&](double U){return Skin(D.Cowl,U*Opening)-Z*.64;});
    M.Loft({{22.,12.5,47.,56.},{30.,14.,46.,67.},{39.,16.,46.,69.}},Carbon,.29,18);
    M.Rod({33.,-37.,72.},{6.,-37.,74.},4.59,Black,16);


    const auto Dial=[&](double X0,double V,double H,double R,double Depth){
        const FVector C(X0,V,H);
        M.Rod(C,C+Depth*X,R+.42,Black,32);
        M.Rod(C-X*.61,C,R,Steel,32);
        M.Rod(C-X*.82,C-X*.55,R-.44,Screen,32);
        InstrumentScale(M,C-X,R-.74,21,FColor(159,166,167,19));
        M.Line(C-X,C-X+Z*R*.42-Y*R*.52,-X,.29,FColor(166,33,26,19));
    };
    // Navigation cartography follows the actual curvature of each screen.
    // Keep it in the centre stack, away from the live driver's readout.
    const auto Map=[&](double Cy,double Cz,double Scale)
    {
        const ConsoleArt::FPanel Pane{M,{Mid?21.57:25.11,Cy,Cz},Scale,Mid?0.:3.};
        if(Mid)
        {
            // Day PCM page on the lower, separate flat unit.
            Pane.Line(-7.05,0.,7.09,0.,8.51,FColor(131,144,143,19));
            Pane.Line(-7.04,3.73,7.04,3.73,.934,FColor(58,65,74,19),.044);
            Pane.Mark("NAV",-5.51,3.69,.584,ConsoleArt::Porcelain);
            Pane.Mark("AOYAMA",4.42,3.69,.563,ConsoleArt::Porcelain);
            ConsoleArt::Circuit({M,Pane.At(0.,-.45),5.27*Scale},FColor(162,57,47,19),true);
        }
        else
        {
            // Night navigation wraps around the driver's continuous
            // screen. Short longitudinal strokes follow the glass radius.
            for(int K=0;K<8;++K)
            {
                const double U=-6.51+1.67*K;
                Pane.Line(U,0.,U+1.69,0.,7.69,FColor(42,55,70,19));
            }
            for(int I=0;I<4;++I)
                Pane.Line(-7.31,2.81-1.87*I,-6.86,2.81-1.87*I,.37,I==1?Gold:ConsoleArt::Fog);
            Pane.Mark("NAV",-4.98,3.10,.489,ConsoleArt::Porcelain);
            ConsoleArt::Circuit({M,Pane.At(.14,0.,.044)+X*(Pane.Curve*Sq((Cy+.14*Scale+18.)/35.)),
                Scale*5.41,Pane.Curve},Pixel,false);
        }
    };

    if(Mid)
    {
        M.Rod({28.,-51.,80.},{28.,-23.,80.},8.6,Black,20);
        // Three independent wells: the large centre dial carries the
        // actual moving rev indication and recorded gear, not a tablet.
        M.Rod({20.37,-37.,80.},{29.,-37.,80.},6.75,Black,36);
        M.Rod({20.13,-37.,80.},{20.43,-37.,80.},6.42,Steel,36);
        M.Rod({20.,-37.,80.},{20.18,-37.,80.},6.08,Screen,36);
        for(double U:{-49.5,-24.5}) Dial(20.4,U,79.,4.83,11.);
        for(double U:{-59.,-8.,8.,60.}) ArchVent(U,Leather);
        const FColor MetalSatin(109,113,119,119);
        M.Loft({{39.,4.7,77.65,85.27},{42.,5.5,77.66,86.42},{51.,5.34,77.8,84.4},
                {57.,3.48,78.9,81.46}},Leather,.89,20);
        Dial(38.83,0.,82.,3.81,2.76);
        const auto Box=[&](double U,double V){
            return FVector(23.16+3.53*Sq(U)+5.66*Sq(1.-V)+.51*Sq(V),
                14.61+49.86*U+2.2*Sq(1.-V),49.3+19.56*V-1.82*Sq(U));
        };
        M.Patch(14,29,[&](int J,int K){return Box(1.-K/28.,J/13.);},FColor(61,59,57,216));
        for(double Edge:{0.,1.}){
            M.Patch(3,29,[&](int J,int K){return Box(K/28.,Edge)+X*(6.*J);},Leather);
            M.Patch(3,14,[&](int J,int K){return Box(Edge,K/13.)+X*(6.*J);},Leather);
        }
        M.Patch(6,29,[&](int J,int K){
            const double D[]={-.26,.11,.29,.28,.16,-.65};
            return Box(1.-K/28.,.792+.042*J)-X*D[J];
        },FColor(58,56,56,133));
        M.Patch(2,29,[&](int J,int K){
            return Box(1.-K/28.,.802+.006*J)-X*.32;
        },MetalSatin);
        const FVector Latch=Box(.54,.474);
        M.Loft({{Latch.X-.66,4.19,Latch.Z-1.2,Latch.Z+.93,Latch.Y},
                {Latch.X+.82,4.52,Latch.Z-1.51,Latch.Z+1.1,Latch.Y}},Black,.47,24);
        M.Rod(Latch-X*.74-Y*3.4,Latch-X*.74+Y*3.4,.51,MetalSatin,14,.59);
        M.Patch(4,22,[&](int J,int K){
            const double U=(K/21.)*2.-1.;
            return FVector(21.8+4.8*J,-8.5*U,54.3-.71*J-.6*Sq(U));
        },Hide);
        for(int I=0;I<6;++I)
            M.Oval({24.,-7.2+I*2.88,54.55},{1.07,1.03,.7},I==2?MetalSatin:Black,8);
        M.Loft({{22.,11.,55.,68.},{31.,13.,54.,71.}},Black,.22,24);
        M.Loft({{21.7,9.,57.,67.},{23.,9.,57.,67.}},Screen,.20,22);
        Map(.51,62.,.96);
        for(double V:{-10.1,10.1}) for(int I=0;I<5;++I)
            M.Line({21.91,V-.51,58.+I*2.},{21.91,V+.51,58.+I*2.},-X,.23,Slate);
    }
    else
    {
        // Gently curved, driver-oriented coherent dash; the dynamic
        // gear/RPM display occupies the recess behind the wheel.
        for(int K=0;K<2;++K)
            M.Patch(13,51,[&](int J,int I){
                const double U=I/25.-1.;
                return FVector(22.55+3.*(1.-U*U)-K*.28,-18.+U*(36.-K),73.+J*(1.38-K*.14)+K*.86);
            },K?Screen:Black);
        M.Loft({{26.,35.,74.,88.,-18.},{32.,35.,71.,86.,-18.}},Carbon,.24,24);
        Map(3.7,81.43,1.57);
        const ConsoleArt::FPanel Rail{M,{25.11,-16.,81.43},1.,3.};
        static constexpr const char* Menu[]={"MEDIA","ROUTE","CAR"};
        for(int I=0;I<3;++I)
        {
            const double H=3.58-I*3.58;
            Rail.Mark(Menu[I],0.,H,.808,I==1?Gold:Ice);
            Rail.Line(-2.92,H-1.23,2.92,H-1.23,.082,I==1?Gold:Slate);
        }
        Rail.Line(-4.61,-6.07,-4.61,5.57,.13,Slate);
        PassengerPanel(M,3);
        for(double S:{-1.,1.}){
            AirRegister(M,{23.7,S*58.,68.3},6.15,3.03,.49*S,Steel,.199);
            AirRegister(M,{23.7,S*6.19,68.},5.72,2.79,0.,Hide);
        }
        for(double Side:{-1.,1.}) M.Line({23.5,Side*.79,67.64},{23.5,0.,69.21},-X,.217,
            FColor(163,36,29,19));
    }
    for(double V:{-8.,8.}){
        const FVector P(20.8,V,Mid?54.:59.);
        M.Rod(P,P+X*2.4,2.44,Steel,18);
        M.Rod(P-X*.48,P+X*.06,2.22,Black,18);
        ConsoleArt::Rotary(M,P-X*.534,2.20,V<0.?-1:1);
    }
    int32 PedalIndex=0;
    for(double V:{-48.,-37.,-26.})
    {
        // Separated pedal pads, shafts and grip ribs behind the driver's feet.
        FMesh& Pedal=Pedals?Pedals[PedalIndex]:M;
        const double H=V==-26.?27.:32.;
        Pedal.Rod({55.,V,H-9.},{52.4,V,H+2.1},1.08,Black,8);
        Pedal.Oval({51.7,V,H},{1.2,3.24,V==-26.?5.8:3.5},Steel,16);
        for(int K=-1;K<=1;++K)
            Pedal.Rod({50.52,V-2.6,H+K*1.58},{50.52,V+2.6,H+K*1.58},.26,Black,6);
        ++PedalIndex;
    }
    AppendNewCoachSeatInsert(M,DriverSeat,Mid,Stitch);
    FMesh& Legs=LegacyLegs?*LegacyLegs:M;
    for(double S:{-1.,1.}){
        Legs.Rod({-39.,-37.+S*8.,44.},{5.,-37.+S*10.,53.},8.,Fabric,12);
        Legs.Rod({5.,-37.+S*10.,53.},{45.,-37.+S*9.,24.},6.3,Fabric,10);
        Legs.Oval({47.,-37.+S*9.,24.},{10.,5.,5.},Black,10);
    }
}
