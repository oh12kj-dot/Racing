#pragma once
// Cabin, controls and running gear of the road cars added after the MC20 (Ferrari, McLaren, Lamborghini, Charger).
// Included in RoadArt after RoadDb11Mc20Art.h, whose cabin primitives it uses.
// Cm in axle-centred UE coordinates. The cabins follow the published
// layouts and photographs; they were not measured from them.
namespace Add4Road
{
    using namespace EuroRoad;
    inline const FColor Thread(176,30,36,160), Yellow(247,205,24,96), Machined(196,202,208,122), SpokeDark(44,47,52,126);
    inline FVector DashAt(double T,double U) { return DashTop(true,T,U); }
    inline FVector FerrariGauge() { return {45.,-37.,80.}; }

    // Seat with an unbroken back; the MC20's shell has harness holes.
    inline void Seat(FMesh& M,double Y0,FColor Stitched,FMesh* DriverSeat=nullptr)
    {
        constexpr double Base=34.,Head=94.;
        FMesh& Bottom=DriverSeat?DriverSeat[0]:M;
        FMesh& Back=DriverSeat?DriverSeat[1]:M;
        HeroRoad::Cushion(Bottom,Y0,-19.,Base,21.5,29.,false);
        const auto Spread=[](double T){return 13.6+9.4*Bell((T-.46)/.34)-6.2*Ease((T-.77)/.23);};
        const auto BackAt=[&](double T,double A){
            const double Side=FMesh::Round(FMath::Cos(A),.60), Depth=FMesh::Round(FMath::Sin(A),.72);
            return FVector(-36.-24.*T+(4.4+3.5*Bell((T-.45)/.32)*Sq(Side))*Depth+4.4*Sq(Side),
                Y0+Side*Spread(T),FMath::Lerp(Base-2.,Head,T));
        };
        Back.Skin(35,34,[&](int J,double A){return BackAt(J/34.,A);},Hide);
        // Ribbed centre panel between two stitched bolster seams.
        for(int K=0;K<6;++K)
            Back.Line(BackAt(.14+.085*K,PI*.5+.52)+X*.2,BackAt(.14+.085*K,PI*.5-.52)+X*.2,X,.3,Under);
        for(double S:{-1.,1.}) for(int J=0;J<15;++J)
            Back.Line(BackAt(.09+.045*J,PI*.5+S*.66)+X*.2,BackAt(.09+.045*(J+.7),PI*.5+S*.66)+X*.2,X,.24,Stitched);
    }

    // Floor, footwells and scuttle shared by the three mid-engined cars.
    inline void Tub(FMesh& M,const FSkin& S,double GlassFoot)
    {
        FrontTub(M,S);
        // The windscreen foot lies further forward than on the MC20.
        Strip(M,94.,GlassFoot,8,31,true,[&](double Q,double T){
            const double U=2.*T-1.;
            return FVector(Q-9.*Sq(U),U*71.,81.4-.075*(Q-94.)-2.6*Sq(U));
        },FColor(24,27,32,200));
        M.Loft({{-92.,57.,23.,26.},{-66.,68.,23.,26.},{-12.,70.,22.,25.},
            {29.,69.,21.,24.},{68.,58.,21.,26.}},Fabric,.87,24);
        M.Patch(21,39,[&](int J,int K){return DashAt((20-J)/20.,2.*K/38.-1.);},FColor(37,39,42,202));
    }
    inline FVector Face(double T,double U)
    {
        const double Rise=3.65*Bell((U+.53)/.28)-6.03*Sq(U);
        return FVector(36.+6.25*Sq(U)+Ease(T)*9.8,U*66.,72.23+Rise-16.*T);
    }
    inline void Door(FMesh& M,const FSkin& S,double Side,FColor Skin,FColor Stitched)
    {
        M.Patch(14,39,[&](int J,int K){
            const double T=J/13., U=(Side>0.?38-K:K)/38.;
            const double Q=FMath::Lerp(-74.,56.,U);
            const double Top=FMath::Min(S.Station(Q).Belt-2.82,77.)+1.3*Bell((Q-18.)/27.);
            return FVector(Q,Side*(69.5-3.52*Bell((T-.53)/.17)+4.49*Sq(T)),FMath::Lerp(23.,Top,T));
        },Skin);
        for(int K=0;K<30;++K)
            M.Line({-60.+3.4*K,Side*66.6,58.3+.045*K},{-57.8+3.4*K,Side*66.6,58.33+.045*K},-Y*Side,.24,Stitched);
        M.Rod({-25.,Side*67.,62.},{19.,Side*68.2,67.5},1.22,Satin,14,1.36);
        M.Oval({32.,Side*70.,43.},{7.65,1.4,6.6},Under,20);
        for(int J=0;J<6;++J)
            M.Line({30.-.57*J,Side*68.72,40.5+.8*J},{35.+.39*J,Side*68.72,40.5+.8*J},-Y*Side,.33,Matrix);
    }
    inline void Column(FMesh& M,const FVector& Grip,FMesh* Pedals=nullptr)
    {
        M.Rod(Grip+X*2.,Grip+FVector(16.5,0.,-1.2),3.97,Black,18);
        for(int K=0;K<2;++K) RoundedPanel(Pedals?Pedals[2-K]:M,{70.,-31.-K*13.3,27.+K*2.1},1.38,3.2,5.3,.85,Satin,Soft);
    }

    inline void FerrariCabin(FMesh& M,FMesh* Pedals=nullptr,FMesh* DriverSeat=nullptr)
    {
        const FSkin S(true);
        Tub(M,S,127.);
        M.Patch(14,39,[&](int J,int K){return Face(J/13.,2.*K/38.-1.);},Hide);
        for(int K=0;K<44;++K) // stitched seam along the dash roll
            M.Line(Face(.06,-.96+K*.0436)-X*.12,Face(.06,-.96+(K+.65)*.0436)-X*.12,-X,.24,Thread);
        // Bright spear under the passenger display.
        for(int K=0;K<12;++K) M.Rod(Face(.24,.17+.062*K)-X*.35,Face(.24,.17+.062*(K+1))-X*.35,.42,Satin,8);
        RoundedPanel(M,{37.6,38.,72.9},1.6,13.2,2.55,.42,Under,Screen);
        for(double Y0:{-60.5,-14.5,16.,59.}) Vent(M,Face(.40,Y0/66.)-X*1.35,5.1,1.75);
        for(double Side:{-1.,1.})
        {
            Door(M,S,Side,Hide,Thread);
            Seat(M,Side*37.,Thread,Side<0.?DriverSeat:nullptr);
        }
        M.Loft({{-97.,58.,24.,88.8},{-91.,61.,24.,90.1},{-85.,59.,24.,86.}},Hide,.95,24);
        // Low tunnel, with the gate-style selector plate.
        M.Loft({{-65.,8.1,24.,54.2},{-27.,9.7,23.,52.6},{11.,10.2,23.,53.},
            {34.,11.6,23.,56.},{50.,14.,25.,59.}},Hide,.56,24);
        const auto Plate=[&](double A,double R,double H){
            return FVector(3.+7.*R*FMesh::Round(FMath::Sin(A),.34),4.3*R*FMesh::Round(FMath::Cos(A),.34),H);};
        M.Patch(4,40,[&](int J,int K){
            const double H[]={52.4,54.1,54.35,54.35},R[]={1.03,1.03,.98,.001};
            return Plate(2.*PI*K/40.,R[J],H[J]);
        },Machined,true);
        for(double Slot:{-2.2,0.,2.2})
        {
            M.Line({-.6,Slot,54.5},{6.6,Slot,54.5},Z,.85,Black);
            M.Rod({3.+Slot*.6,Slot,54.3},{3.+Slot*.6,Slot,56.6},.42,Steel,10);
            M.Oval({3.+Slot*.6,Slot,56.8},{.9,.72,.5},Steel,12);
        }
        M.Oval({-14.,0.,53.4},{4.6,4.4,.7},Under,24);
        // Wide digital instrument panel under a deep hood.
        const FVector G=FerrariGauge();
        RoundedPanel(M,G,6.2,15.4,5.9,.55,Under,Screen);
        M.Patch(7,27,[&](int J,int K){
            const double U=1.-2.*K/26.,T=J/6.;
            return G+FVector(-3.6+15.*T,U*(15.5-1.2*T),6.55-1.1*FMath::Pow(FMath::Abs(U),6.)-1.2*T);
        },Soft);
        Column(M,{22.,-37.,72.5},Pedals);
    }

    inline FMesh FerrariSteering()
    {
        FMesh M;
        constexpr double R=15.65;
        const auto At=[&](double K,double Rad){
            const double A=2.*PI*K/60.,C=FMath::Cos(A);
            return FVector(.41*FMath::Sin(A),Rad*FMath::Sin(A),Rad*(C<-.64?-.64+(C+.64)*.36:C));
        };
        for(int I=0;I<60;++I) M.Rod(At(I,R),At(I+1,R),1.46,I<7||I>=53?Carbon:Soft,10,1.18);
        for(int I=0;I<9;++I) // shift lamps in the top of the rim
            M.Line(At(-5.2+1.2*I,R)-X*1.62,At(-4.4+1.2*I,R)-X*1.62,-X,.5,Ruby); // unlit
        for(double Side:{-1.,1.})
        {
            M.Rod({.32,Side*4.8,1.},{.22,Side*(R-1.),2.1},2.1,Hide,14,1.68);
            M.Rod({.30,Side*5.,1.9},{.16,Side*(R-1.6),3.1},.36,Machined,10);
            M.Rod({.36,Side*2.6,-3.2},{.24,Side*3.7,-11.2},1.35,Machined,14,1.57);
            M.Patch(13,7,[&](int J,int K){ // tall fixed paddles behind the rim
                const double T=(12-J)/12.,V=K/6.;
                return FVector(1.4+T*.3,Side*(8.9+V*2.9+.9*FMath::Sin(PI*T)),FMath::Lerp(-6.8,9.8,T));
            },Carbon);
            M.Patch(13,7,[&](int J,int K){
                const double T=J/12.,V=K/6.;
                return FVector(1.8+T*.3,Side*(8.9+V*2.9+.9*FMath::Sin(PI*T)),FMath::Lerp(-6.8,9.8,T));
            },Carbon);
            for(int K=0;K<2;++K) M.Oval({-1.5,Side*(8.2+2.2*K),2.4-.3*K},{.5,.8,.62},Under,12);
        }
        M.Oval({-.87,0.,.4},{2.12,6.05,5.6},Hide,26);
        M.Rod({-1.7,7.2,-3.6},{-2.5,7.2,-3.6},1.25,Under,20);
        M.Oval({-2.7,7.2,-3.6},{.55,.95,.95},Thread,16);
        M.Rod({-1.7,-6.6,-3.4},{-2.3,-6.6,-3.4},1.0,Thread,18);
        M.Rod({-2.5,0.,.4},{-3.02,0.,.4},2.5,Under,30);
        Emblems::Draw(M,EmblemData::FerrariCap,{-3.1,0.,.4},Y,Z,-X,4.7,Emblems::FSeat{});
        return M;
    }

    // Rev counter ring round the gear, for a digital panel centred on Middle.
    inline FMesh FerrariReadout(int32 Gear,int32 RPMBand,FVector Middle=FerrariGauge(),FColor Ring=Yellow,FColor Page=EuroRoad::Blue)
    {
        FMesh M;
        const int32 Bits[]={84,6,91,79,102,109,125,7,127,111};
        const int32 On=Bits[FMath::Clamp(Gear,0,9)];
        const auto At=[&](double Y0,double Z0){return Middle+FVector(-.55,Y0,Z0);};
        const auto Glyph=[&](int Mask,double A,double B,double C,double D){
            M.Line(At(A,B),At(C,D),-X,.34,On&Mask?Bright:Screen);
        };
        Glyph(1,-.97,1.87,.97,1.87);Glyph(2,.97,1.87,.97,0.);Glyph(4,.97,0.,.97,-1.87);
        Glyph(8,.97,-1.87,-.97,-1.87);Glyph(16,-.97,-1.87,-.97,0.);
        Glyph(32,-.97,0.,-.97,1.87);Glyph(64,-.97,0.,.97,0.);
        const auto Dial=[&](double Deg,double R,double Y0=0.){
            return At(Y0+R*FMath::Sin(FMath::DegreesToRadians(Deg)),R*FMath::Cos(FMath::DegreesToRadians(Deg)));};
        for(int K=0;K<18;++K)
        {
            const double A=-128.+256.*K/17.;
            M.Line(Dial(A,3.35),Dial(A,4.35),-X,.62,RPMBand>K?(K>15?Hot:K>13?Gold:Pixel):EuroRoad::Matrix);
            M.Line(Dial(A-7.,4.75),Dial(A+7.,4.75),-X,.16,K>15?Hot:Ring);
        }
        // Side pages: route map left, hybrid state right. They do not change.
        for(double Side:{-1.,1.}) for(int K=0;K<4;++K)
            M.Line(At(Side*7.6,2.5-1.6*K),At(Side*(12.6-K%2*1.7),2.5-1.6*K),-X,.26,K?Page:Pixel);
        return M;
    }

    inline const FColor Suede(47,49,53,240), LamboOrange(214,84,24,186), Wood(92,63,42,150), WoodDark(60,39,26,150), Vinyl(34,36,39,186), Chrome(214,219,224,120);
    inline void RoundVent(FMesh& M,const FVector& C,double R)
    {
        M.Rod(C+X*4.,C+X*.2,R,Satin,28);
        M.Rod(C+X*1.,C-X*.08,R*.85,Under,26);
        for(int I=-2;I<=2;++I)
        {
            const double V=I*R*.29,H=R*.8*FMath::Sqrt(FMath::Max(0.,1.-Sq(V/(R*.85))));
            M.Line(C+FVector(-.2,-H,V),C+FVector(-.2,H,V),-X,.34,Soft);
        }
        M.Line(C+FVector(-.3,0.,-R*.8),C+FVector(-.3,0.,R*.8),-X,.5,Satin);
    }
    // Panel with a flat top and bottom and pointed ends, facing the cabin.
    inline void HexPanel(FMesh& M,const FVector& C,double D,double W,double H,double Lean,double Point,FColor Edge,FColor Fill)
    {
        const auto At=[&](int K,double T,double Depth){
            const double A=-2.*PI*K/72.,Cs=FMath::Cos(A),Sn=FMath::Sin(A);
            const double R=T/FMath::Max(FMath::Abs(Sn),FMath::Abs(Cs)+Point*FMath::Abs(Sn));
            return C+FVector(Depth+Lean*R*Sn,W*R*Cs,H*R*Sn);
        };
        M.Patch(4,72,[&](int J,int K){return At(K,1.-.035*J,D*(1.-J/3.));},Edge,true);
        M.Patch(4,72,[&](int J,int K){return At(K,.895*(1.-J/3.),.09);},Fill,true);
    }
    inline void CarbonShell(FMesh& M,double Y0)
    {
        // Thin one-piece shell behind the trim, standing proud at the wings.
        M.Skin(27,34,[&](int J,double A){
            const double T=J/26.,Side=FMesh::Round(FMath::Cos(A),.6),Depth=FMesh::Round(FMath::Sin(A),.72);
            const double Spread=14.8+10.*Bell((T-.44)/.36)-5.6*Ease((T-.77)/.23);
            return FVector(-38.6-24.*T+3.2*Depth+4.6*Sq(Side),Y0+Side*Spread,FMath::Lerp(30.,95.6,T));
        },Carbon);
    }
    inline void Tunnel(FMesh& M,FColor Tone)
    {
        M.Loft({{-97.,58.,24.,88.8},{-91.,61.,24.,90.1},{-85.,59.,24.,86.}},Hide,.95,24);
        M.Loft({{-65.,8.1,24.,54.2},{-27.,9.7,23.,52.6},{11.,10.2,23.,53.},{34.,11.6,23.,56.},{50.,14.,25.,59.}},Tone,.56,24);
    }

    inline FVector McLarenGauge() { return {42.,-37.,78.6}; }
    inline void McLarenCabin(FMesh& M,FMesh* Pedals=nullptr,FMesh* DriverSeat=nullptr)
    {
        const FSkin S(true);
        const FColor Sewn(120,124,130,160);
        Tub(M,S,128.);
        M.Patch(14,39,[&](int J,int K){return Face(J/13.,2.*K/38.-1.);},Suede);
        for(int K=0;K<44;++K)
            M.Line(Face(.06,-.96+K*.0436)-X*.12,Face(.06,-.96+(K+.65)*.0436)-X*.12,-X,.2,Sewn);
        for(double Y0:{-60.5,-14.8,14.8,60.5}) RoundVent(M,Face(.30,Y0/66.)-X*1.8,4.7);
        for(double Side:{-1.,1.})
        {
            Door(M,S,Side,Suede,Sewn);
            CarbonShell((Side<0.&&DriverSeat)?DriverSeat[1]:M,Side*37.);
            Seat(M,Side*37.,Sewn,Side<0.?DriverSeat:nullptr);
        }
        Tunnel(M,Suede);
        // Upright screen floating on the carbon console.
        const FVector Page(30.,0.,67.);
        CentreBinnacle(M,true,{30.,0.,62.});
        RoundedPanel(M,Page,2.4,7.1,9.9,2.3,Under,Screen);
        for(int K=0;K<5;++K)
            M.Line(Page+FVector(-.35+(5.6-2.5*K)*.232,-5.2,5.6-2.5*K),Page+FVector(-.35+(5.6-2.5*K)*.232,1.5+K%2*2.6,5.6-2.5*K),-X,.24,K?EuroRoad::Blue:Pixel);
        M.Rod({17.2,0.,54.},{15.6,0.,56.6},2.1,Machined,24);
        M.Rod({16.4,0.,55.3},{15.45,0.,56.85},1.65,FColor(178,22,30,105),24);
        for(int K=0;K<3;++K) M.Loft({{5.-5.*K,2.3,53.,54.6},{8.6-5.*K,2.3,53.,54.9}},K==1?Machined:Under,.4,16);
        M.Loft({{-30.,6.6,50.,56.4},{-18.,7.,50.,56.8},{-14.,6.4,50.,54.5}},Hide,.5,20);
        // The slim driver display sits in a winged pod.
        const FVector G=McLarenGauge();
        M.Loft({{G.X+.3,13.6,G.Z-3.6,G.Z+3.4,G.Y},{G.X+6.,14.6,G.Z-4.6,G.Z+3.6,G.Y},{G.X+13.,11.5,G.Z-6.,G.Z+1.6,G.Y}},Carbon,.78,30);
        HexPanel(M,G,1.6,12.6,2.75,.4,.16,Under,Screen);
        Column(M,{22.,-37.,72.},Pedals);
    }
    inline FMesh McLarenSteering()
    {
        FMesh M;
        constexpr double R=16.;
        const auto At=[&](double K){const double A=2.*PI*K/60.;return FVector(.4*FMath::Sin(A),R*FMath::Sin(A),R*FMath::Cos(A));};
        for(int I=0;I<60;++I) M.Rod(At(I),At(I+1),1.42,I==0||I==59?FColor(150,152,154,240):Suede,10,1.16);
        for(double Side:{-1.,1.})
        {
            M.Rod({.3,Side*4.2,.6},{.2,Side*(R-1.),2.4},2.5,Suede,14,1.5);
            M.Rod({.36,Side*2.4,-3.},{.24,Side*5.6,-R+1.6},1.6,Carbon,14,1.3);
            M.Patch(12,6,[&](int J,int K){
                const double T=(11-J)/11.,V=K/5.;
                return FVector(2.+T*.3,Side*(9.4+V*2.8),FMath::Lerp(-5.6,7.6,T));
            },Carbon,false);
            M.Patch(12,6,[&](int J,int K){
                const double T=J/11.,V=K/5.;
                return FVector(2.4+T*.3,Side*(9.4+V*2.8),FMath::Lerp(-5.6,7.6,T));
            },Carbon,false);
        }
        M.Oval({-.7,0.,.2},{2.1,6.2,6.},Suede,28);
        M.Rod({-1.9,0.,.3},{-2.75,0.,.3},4.1,Machined,36);
        M.Rod({-2.3,0.,.3},{-2.95,0.,.3},3.5,Under,34);
        Emblems::Draw(M,EmblemData::McLarenCap,{-3.05,0.,.3},Y,Z,-X,5.6,Emblems::FSeat{});
        return M;
    }
    inline FMesh McLarenReadout(int32 Gear,int32 RPMBand)
    {
        FMesh M;
        const int32 Bits[]={84,6,91,79,102,109,125,7,127,111};
        const int32 On=Bits[FMath::Clamp(Gear,0,9)];
        const auto At=[&](double Y0,double Z0){return McLarenGauge()+FVector(-.5,Y0,Z0);};
        const auto Glyph=[&](int Mask,double A,double B,double C,double D){M.Line(At(A,B-.5),At(C,D-.5),-X,.26,On&Mask?Bright:Screen);};
        Glyph(1,-.6,1.1,.6,1.1);Glyph(2,.6,1.1,.6,0.);Glyph(4,.6,0.,.6,-1.1);Glyph(8,.6,-1.1,-.6,-1.1);
        Glyph(16,-.6,-1.1,-.6,0.);Glyph(32,-.6,0.,-.6,1.1);Glyph(64,-.6,0.,.6,0.);
        // One bar of lamps grows from the left across the whole strip.
        for(int K=0;K<18;++K)
            M.Line(At(-9.2+1.04*K,1.55),At(-8.4+1.04*K,1.55),-X,.5,RPMBand>K?(K>15?Hot:K>12?Gold:Pixel):EuroRoad::Matrix);
        for(double Side:{-1.,1.}) for(int K=0;K<2;++K)
            M.Line(At(Side*4.,-.1-.9*K),At(Side*(8.4-K*1.6),-.1-.9*K),-X,.22,K?EuroRoad::Blue:Pixel);
        return M;
    }

    inline FVector LamboGauge() { return {44.,-37.,80.4}; }
    inline void LamboCabin(FMesh& M,FMesh* Pedals=nullptr,FMesh* DriverSeat=nullptr)
    {
        const FSkin S(true);
        const FColor RedFlap(186,18,28,96);
        Tub(M,S,156.);
        M.Patch(14,39,[&](int J,int K){return Face(J/13.,2.*K/38.-1.);},Hide);
        for(int K=0;K<44;++K)
            M.Line(Face(.06,-.96+K*.0436)-X*.12,Face(.06,-.96+(K+.65)*.0436)-X*.12,-X,.24,LamboOrange);
        // Orange blades sweep from the console along both halves of the dash.
        for(double Side:{-1.,1.}) M.Patch(5,25,[&](int J,int K){
            const double U=Side>0.?K/24.:1.-K/24.,T=J/4.;
            const double High=FMath::Lerp(.30,.16,Ease(U*1.4)),Low=FMath::Lerp(1.15,.30,Ease(U*1.7));
            return Face(FMath::Min(1.,FMath::Lerp(High,Low,T)),Side*(.15+.72*U))-X*.4-Z*FMath::Max(0.,FMath::Lerp(High,Low,T)-1.)*16.;
        },LamboOrange);
        for(double Y0:{-60.5,60.5}) HexPanel(M,Face(.34,Y0/66.)-X*1.5,1.4,5.2,2.5,.5,.3,Satin,Under);
        for(double Side:{-1.,1.})
        {
            Door(M,S,Side,Hide,LamboOrange);
            Seat(M,Side*37.,LamboOrange,Side<0.?DriverSeat:nullptr);
            for(double E:{-1.,1.}) // coloured bolster piping
                ((Side<0.&&DriverSeat)?DriverSeat[0]:M).Rod({-28.,Side*37.+E*20.4,40.},{-4.,Side*37.+E*20.,38.4},.5,LamboOrange,8);
        }
        Tunnel(M,Hide);
        for(double Side:{-1.,1.}) for(int K=0;K<9;++K)
            M.Rod({-12.+4.6*K,Side*(9.2+.12*K),53.4+.14*K*K*.12},{-7.4+4.6*K,Side*(9.32+.12*K),53.4+.14*(K+1)*(K+1)*.12},1.25,LamboOrange,10);
        // Centre stack: Y-shaped outlet over the portrait screen.
        const FVector Page(31.,0.,64.6);
        CentreBinnacle(M,true,{31.,0.,60.});
        HexPanel(M,Page,2.6,7.,9.,2.4,.10,Carbon,Screen);
        for(int K=0;K<4;++K) for(double Side:{-1.,1.})
        {
            const double V=5.-3.*K;
            M.Line(Page+FVector(-.35+V*.267,Side*1.2,V),Page+FVector(-.35+V*.267,Side*(4.8-.7*(K%2)),V),-X,.26,K==1?Bright:EuroRoad::Blue);
        }
        HexPanel(M,{35.2,0.,75.4},2.6,7.2,2.,.6,.42,Satin,Under);
        for(double Side:{-1.,1.}) // the arms of the Y lie on the dash
            for(int K=0;K<6;++K) M.Rod(DashAt(.03+.10*K,Side*(.05+.033*K))+Z*.2,DashAt(.03+.10*(K+1),Side*(.05+.033*(K+1)))+Z*.2,1.1-.08*K,Satin,10,.6);
        for(int K=0;K<3;++K) M.Line({34.8,-4.6+K*.4,74.5+.9*K},{34.8,4.6-K*.4,74.5+.9*K},-X,.3,Soft);
        // Red start guard between two levers.
        M.Loft({{-1.,3.6,53.,56.2},{4.,3.9,53.,57.4},{10.,3.2,53.,58.4}},Under,.5,20);
        M.Loft({{.4,2.5,56.,57.5},{4.2,2.7,56.,58.7},{8.6,2.1,57.,59.5}},RedFlap,.46,20);
        for(double Side:{-1.,1.}) M.Rod({5.,Side*6.2,54.},{5.6,Side*6.2,57.4},.9,Side<0.?RedFlap:Satin,14);
        const FVector G=LamboGauge();
        HexPanel(M,G,6.4,17.2,6.9,.6,.20,Carbon,Under);
        RoundedPanel(M,G-X*.25,.5,14.4,5.2,.5,Under,Screen);
        M.Patch(7,27,[&](int J,int K){
            const double U=1.-2.*K/26.,T=J/6.;
            return G+FVector(-2.4+14.*T,U*(14.4-1.*T),7.3-1.*FMath::Pow(FMath::Abs(U),4.)-1.4*T);
        },Soft);
        Column(M,{22.,-37.,72.},Pedals);
    }
    inline FMesh LamboSteering()
    {
        FMesh M;
        constexpr double R=15.9;
        const auto At=[&](double K,double Rad){
            const double A=2.*PI*K/60.,C=FMath::Cos(A);
            return FVector(.41*FMath::Sin(A),Rad*FMath::Sin(A),Rad*(C<-.70?-.70+(C+.70)*.30:C));
        };
        for(int I=0;I<60;++I)
        {
            M.Rod(At(I,R),At(I+1,R),1.46,Hide,10,1.18);
            if(FMath::Abs(I-30)>9) M.Line(At(I+.15,R-1.1)-X*1.05,At(I+.75,R-1.1)-X*1.05,-X,.22,LamboOrange);
        }
        for(int I=0;I<3;++I) // tricolour at the foot of the rim
            M.Line(At(28.8+.8*I,R)-X*1.62,At(29.5+.8*I,R)-X*1.62,-X,.7,I==0?FColor(178,22,30,105):I==1?Bright:FColor(0,112,62,105));
        for(double Side:{-1.,1.})
        {
            M.Rod({.32,Side*4.6,.9},{.22,Side*(R-1.),1.6},2.3,Under,14,1.6);
            M.Loft({{-1.5,3.2,-.9,2.9,Side*9.1},{.9,3.5,-1.2,3.2,Side*9.1}},Under,.5,20);
            for(int K=0;K<3;++K) M.Line({-1.6,Side*(7.+1.5*K),.2},{-1.6,Side*(7.9+1.5*K),.2},-X,1.1,Matrix);
            M.Rod({.3,Side*3.,-3.2},{.24,Side*4.8,-10.6},1.3,Carbon,14,1.5);
            M.Rod({-1.2,Side*7.4,4.},{-2.4,Side*7.4,4.},1.15,Side<0.?FColor(186,18,28,96):Satin,18);
            M.Rod({-1.2,Side*7.6,-2.6},{-2.2,Side*7.6,-2.6},.9,Satin,16);
            for(int Back=0;Back<2;++Back) M.Patch(13,7,[&](int J,int K){
                const double T=(Back?J:12-J)/12.,V=K/6.;
                return FVector(1.4+.4*Back+T*.3,Side*(9.2+V*2.9+.9*FMath::Sin(PI*T)),FMath::Lerp(-6.4,10.2,T));
            },Satin);
        }
        HexPanel(M,{-1.9,0.,-.2},3.,5.,4.9,0.,.32,Hide,Hide);
        M.Oval({.4,0.,-.2},{1.9,5.,4.9},Hide,26);
        Emblems::Draw(M,EmblemData::LamboShield,{-2.05,0.,.4},Y,Z,-X,3.6,Emblems::FSeat{});
        return M;
    }

    // Charger: bench-high dash, wood panels, round dials. Heights follow its tall cabin.
    inline FVector ChargerDial(int K) { return K==0?FVector(39.4,-46.2,81.8):FVector(39.4,-29.4,81.8); }
    inline void ChargerSeat(FMesh& M,double Y0,FMesh* DriverSeat=nullptr)
    {
        FMesh& Bottom=DriverSeat?DriverSeat[0]:M;
        FMesh& Back=DriverSeat?DriverSeat[1]:M;
        Bottom.Loft({{-46.,20.,32.,45.,Y0},{-38.,23.4,31.,46.5,Y0},{-14.,24.,31.,48.5,Y0},{-2.,22.6,32.,47.6,Y0},{3.,19.,34.,44.,Y0}},Vinyl,.55,26);
        const auto BackAt=[&](double T,double A){
            const double W=22.6-1.4*T-5.6*Ease((T-.72)/.28);
            return FVector(-41.-19.*T+(5.2-1.7*T)*FMesh::Round(FMath::Sin(A),.5),Y0+W*FMesh::Round(FMath::Cos(A),.55),42.+67.*T-1.5*Sq(FMath::Cos(A)));
        };
        Back.Skin(27,30,[&](int J,double A){return BackAt(J/26.,A);},Vinyl);
        for(int K=0;K<11;++K) // horizontal pleats of back and cushion
            Back.Line(BackAt(.10+.055*K,PI*.5+.62)+X*.12,BackAt(.10+.055*K,PI*.5-.62)+X*.12,X,.5,Under);
        for(int K=0;K<7;++K)
            Bottom.Line({-32.+4.2*K,Y0-15.5,47.05+.29*K},{-32.+4.2*K,Y0+15.5,47.05+.29*K},Z,.5,Under);
        for(double S:{-1.,1.}) M.Rod({-47.,Y0+S*21.4,35.},{-34.,Y0+S*23.,36.},.8,Chrome,10);
    }
    inline void ChargerCabin(FMesh& M,FMesh* Pedals=nullptr,FMesh* DriverSeat=nullptr)
    {
        // Carpet, toe board, sills.
        M.Loft({{-150.,60.,24.,30.},{-96.,66.,22.,28.},{-60.,72.,22.,26.5},{30.,72.,22.,26.5},{66.,64.,24.,29.},{80.,60.,30.,44.}},Fabric,.9,26);
        M.Patch(9,25,[&](int J,int K){const double T=J/8.;return FVector(74.+4.*FMath::Sin(PI*T),(2.*K/24.-1.)*72.,FMath::Lerp(93.,27.,T));},Hide);
        // Padded roll above a flat fascia.
        const auto Top=[&](double T,double U){return FVector(FMath::Lerp(35.,77.,T),U*71.,FMath::Lerp(91.4,94.4,FMath::Min(1.,2.6*T))-1.8*Sq(U));};
        M.Patch(17,31,[&](int J,int K){return Top((16-J)/16.,2.*K/30.-1.);},Vinyl);
        M.Rod({35.8,-70.,90.4},{35.8,70.,90.4},1.7,Vinyl,14);
        const auto Fascia=[&](double T,double U,double Out=0.){return FVector(38.6+3.4*T-Out,U*71.,FMath::Lerp(91.,64.,T)-1.2*Sq(U));};
        M.Patch(11,31,[&](int J,int K){return Fascia(J/10.,2.*K/30.-1.);},Hide);
        M.Patch(5,31,[&](int J,int K){const double T=J/4.;return FVector(42.+18.*T,(2.*K/30.-1.)*70.,63.-2.*T);},Hide);
        const auto Plank=[&](double Y0,double Y1,double T0,double T1){
            M.Patch(5,19,[&](int J,int K){return Fascia(FMath::Lerp(T0,T1,J/4.),FMath::Lerp(Y0,Y1,K/18.)/71.,.35);},Wood);
            for(int K=0;K<6;++K)
            {
                const double T=FMath::Lerp(T0,T1,(K+.6)/6.4);
                M.Line(Fascia(T,(Y0+.8)/71.,.42),Fascia(T+.006*(K%3-1),(Y1-.8)/71.,.42),-X,.13,WoodDark);
            }
            for(double T:{T0,T1}) M.Rod(Fascia(T,Y0/71.,.4),Fascia(T,Y1/71.,.4),.34,Chrome,8);
        };
        Plank(-64.,24.,.06,.62);
        Plank(27.,66.,.05,.17);
        const auto Dial=[&](FVector C,double R,int Marks){
            M.Rod(C+X*3.,C-X*.9,R,Chrome,36);
            M.Rod(C,C-X*.98,R*.88,Under,34);
            for(int K=0;K<Marks;++K)
            {
                const double A=FMath::DegreesToRadians(-132.+264.*K/(Marks-1.));
                const FVector D(0.,FMath::Sin(A),FMath::Cos(A));
                M.Line(C-X*1.05+D*(R*(K&1?.76:.70)),C-X*1.05+D*(R*.83),-X,.2,Bright);
            }
        };
        Dial(ChargerDial(0),6.7,13);Dial(ChargerDial(1),6.7,16);
        for(int K=0;K<4;++K)
        {
            const FVector C(39.6,-15.4+6.4*K,84.4);
            Dial(C,2.7,5);
            M.Line(C-X*1.1+FVector(0.,.3,-.6),C-X*1.1+FVector(0.,-1.1+.4*K,1.5),-X,.24,Bright);
        }
        for(int K=0;K<4;++K) M.Rod({40.4,-14.2+3.4*K,78.2},{38.,-14.2+3.4*K,77.9},.85,Chrome,14);
        // Radio and heater slides.
        RoundedPanel(M,{39.4,16.6,84.2},.9,6.4,2.5,.2,Chrome,Under);
        for(double S:{-1.,1.}) M.Rod({39.1,16.6+S*4.7,84.2},{37.5,16.6+S*4.7,84.2},1.1,Chrome,16);
        M.Line({39.1,14.,84.7},{39.1,19.2,84.7},-X,.9,FColor(196,190,160,116));
        RoundedPanel(M,{41.2,10.,70.6},.8,11.,2.4,.2,Chrome,Under);
        for(int K=0;K<3;++K) M.Line({40.9,2.+K*6.6,71.2-K%2*1.3},{40.9,3.4+K*6.6,71.2-K%2*1.3},-X,.9,Chrome);
        for(double Y0:{-60.,60.}) RoundedPanel(M,{41.4,Y0,69.},.8,4.6,2.2,.2,Chrome,Under);
        M.Line(Fascia(.62,29./71.,.1),Fascia(.62,65./71.,.1),-X,.35,Under); // glove box lid
        M.Rod(Fascia(.72,47./71.,-.4),Fascia(.72,47./71.,1.),1.,Chrome,14);
        M.Line(Fascia(.27,56./71.,.5),Fascia(.27,65./71.,.5),-X,.5,Chrome);
        for(double Side:{-1.,1.})
        {
            // One inner side from the toe board to the rear bench, facing the cabin.
            const auto Card=[&](double Q,double T,double In=0.){
                return FVector(Q,Side*(73.5+5.*Sq(T)-1.6*Bell((T-.52)/.2)-In),FMath::Lerp(25.,96.5,T));};
            M.Patch(15,41,[&](int J,int K){return Card(FMath::Lerp(-148.,72.,(Side>0.?K:40-K)/40.),J/14.);},Vinyl);
            for(double T:{.46,.70})
                for(int K=0;K<12;++K) M.Rod(Card(-50.+8.6*K,T,.3),Card(-41.4+8.6*K,T,.3),.4,Chrome,8);
            for(double Q:{-50.,53.2}) M.Rod(Card(Q,.46,.3),Card(Q,.70,.3),.4,Chrome,8);
            M.Loft({{-26.,2.4,60.,65.5,Side*70.},{-22.,3.6,59.,66.,Side*69.6},{8.,3.6,60.,67.,Side*69.6},{12.,2.2,61.,66.,Side*70.}},Hide,.6,20);
            M.Rod(Card(14.,.50,3.5),Card(26.,.53,3.2),.8,Chrome,12); // door pull
            M.Rod(Card(34.,.52,.2),Card(34.,.52,4.),1.3,Chrome,14);  // window winder
            M.Rod(Card(34.,.52,3.6),Card(41.,.44,3.8),.6,Chrome,10);
            M.Oval(Card(41.,.44,5.),{1.2,1.5,1.2},Hide,14);
            M.Rod(Card(44.,.86,.1),Card(44.,.86,1.1),1.7,Chrome,18);
            ChargerSeat(M,Side*37.,Side<0.?DriverSeat:nullptr);
        }
        // Rear bench and parcel shelf.
        M.Loft({{-134.,54.,32.,46.},{-126.,57.,30.,47.},{-106.,58.,30.,48.},{-98.,54.,33.,44.}},Vinyl,.5,28);
        M.Skin(15,30,[&](int J,double A){const double T=J/14.;
            return FVector(-129.-13.*T+5.*FMesh::Round(FMath::Sin(A),.5),(57.-3.*T)*FMesh::Round(FMath::Cos(A),.4),44.+46.*T);},Vinyl);
        for(double S:{-1.,1.}) for(int K=0;K<8;++K)
            M.Line({-124.6-13.*(.1+.095*K),S*8.,44.+46.*(.1+.095*K)},{-124.6-13.*(.1+.095*K),S*46.,44.+46.*(.1+.095*K)},X,.5,Under);
        M.Patch(5,21,[&](int J,int K){return FVector(FMath::Lerp(-139.,-190.,J/4.),(2.*K/20.-1.)*60.,92.-1.2*J);},Vinyl);
        // Console: wood lid between chrome rails, courtesy lamp on its flank.
        M.Loft({{-50.,9.,26.,58.},{-32.,9.4,26.,58.5},{-29.,9.4,26.,52.},{-6.,9.2,26.,52.4},{18.,8.6,26.,54.},{36.,8.,26.,57.},{42.,7.6,27.,56.}},Vinyl,.36,26);
        const auto Rail=[&](double Q){return FMath::Lerp(52.2,57.3,Ease((Q+28.)/64.));};
        for(int K=0;K<8;++K)
        {
            const double A=-27.+7.6*K,B=A+7.6;
            M.Patch(2,3,[&](int J,int I){return FVector(J?A:B,(I-1)*5.2,Rail(J?A:B)+.35);},Wood);
            M.Line({A,-2.,Rail(A)+.42},{B,-1.6,Rail(B)+.42},Z,.16,WoodDark);
            M.Line({A,2.6,Rail(A)+.42},{B,2.2,Rail(B)+.42},Z,.16,WoodDark);
            for(double S:{-1.,1.}) M.Rod({A,S*6.2,Rail(A)+.1},{B,S*6.2,Rail(B)+.1},.75,Chrome,10);
        }
        M.Loft({{-3.,3.2,52.,54.3},{8.,3.2,52.,55.3}},Chrome,.4,18);
        M.Oval({3.,0.,54.6},{3.6,2.5,2.2},Hide,20);
        for(double S:{-1.,1.}) {M.Rod({-20.,S*8.6,42.},{-20.,S*10.2,42.},3.1,Chrome,26);M.Rod({-20.,S*9.,42.},{-20.,S*10.4,42.},2.3,FColor(232,170,92,60),24);}
        const FVector Grip(8.,-37.,86.);
        M.Rod(Grip+X*2.,{39.5,-37.,79.},2.6,Black,18);
        M.Rod({22.,-37.,83.},{39.,-37.,79.},3.7,Black,18);
        M.Rod({26.,-39.,82.},{23.,-54.,83.},.42,Chrome,10);
        for(int K=0;K<3;++K)
        {
            const double Y0=-24.-11.*K;
            FMesh& Pedal=Pedals?Pedals[2-K]:M;
            Pedal.Rod({72.,Y0,52.},{63.,Y0,K==0?31.:36.},.8,Steel,8);
            Pedal.Oval({62.,Y0,K==0?33.:37.},{1.6,K==0?2.6:4.,K==0?8.:3.},Under,16);
        }
    }
    inline FMesh ChargerSteering()
    {
        FMesh M;
        constexpr double R=18.6;
        const auto At=[&](double A,double Rad,double Out){return FVector(Out,Rad*FMath::Sin(A),Rad*FMath::Cos(A));};
        for(int I=0;I<72;++I) M.Rod(At(2.*PI*I/72.,R,0.),At(2.*PI*(I+1)/72.,R,0.),1.05,Black,10);
        // Three padded arms: two just above level, one straight down.
        for(double Deg:{-78.,78.,180.})
        {
            const double A=FMath::DegreesToRadians(Deg);
            const FVector D=At(A,1.,0.),E=FVector::CrossProduct(D,-X);
            M.Patch(12,9,[&](int J,int K){
                const double T=J/11.,V=K/4.-1.,Half=FMath::Lerp(4.6,1.5,FMath::Pow(T,.6));
                return D*(1.+(R-1.6)*T)+E*(V*Half)+X*(-1.7+1.5*T+1.3*Sq(V));
            },Vinyl);
            M.Rod(D*3.+X*.6,D*(R-.6)+X*.5,1.,Black,10,1.);
        }
        for(int I=0;I<40;++I) // horn ring over the lower half
        {
            const double A=FMath::DegreesToRadians(88.+184.*I/40.),B=FMath::DegreesToRadians(88.+184.*(I+1)/40.);
            M.Rod(At(A,12.6,-1.2),At(B,12.6,-1.2),.42,Chrome,8);
        }
        M.Rod({1.,0.,0.},{-2.3,0.,0.},4.,Black,32);
        M.Rod({-2.,0.,0.},{-2.75,0.,0.},2.9,Chrome,32);
        Emblems::Draw(M,EmblemData::ChargerHub,{-2.86,0.,0.},Y,Z,-X,5.2,Emblems::FSeat{});
        return M;
    }
    inline FMesh ChargerReadout(int32 Gear,int32 RPMBand)
    {
        // Road speed follows from the engaged gear, as it does behind a clutch that is closed.
        constexpr double Ratio[]={2.66,1.91,1.39,1.};
        const double Rpm=RPMBand*7000./18.;
        const double Mph=Gear<1?0.:Rpm/(Ratio[FMath::Min(Gear,4)-1]*3.54)*2.*PI*.337*60./1609.3;
        FMesh M;
        const double Turn[]={FMath::Min(1.,Rpm/8000.),FMath::Min(1.,Mph/150.)};
        for(int K=0;K<2;++K)
        {
            const FVector C=ChargerDial(K)-X*1.3;
            const double A=FMath::DegreesToRadians(-132.+264.*Turn[K]);
            const FVector D(0.,FMath::Sin(A),FMath::Cos(A));
            M.Line(C+D*.4,C+D*5.,-X,.42,Bright);
            M.Rod(C+X*.2,C-X*.3,.8,Under,16);
        }
        return M;
    }
}

inline bool IsAdd4(int32 Family) { return Family>=RoadSportRoster::Ferrari; }
inline FHeroDriverPose Add4DriverRig(int32 Family)
{
    switch(Family)
    {
        case RoadSportRoster::McLaren: return {{22.,-37.,72.},{-33.,-37.,97.},{-13.,-37.,56.},18.5};
        case RoadSportRoster::Lamborghini: return {{22.,-37.,72.},{-35.,-37.,98.},{-13.,-37.,56.},18.5};
        case RoadSportRoster::Charger: return {{8.,-37.,86.},{-42.,-37.,108.},{-18.,-37.,66.},19.5};
        default: return {{22.,-37.,72.5},{-36.,-37.,99.},{-14.,-37.,57.},18.5};
    }
}
inline double Add4Rim(int32 Family)
{
    return Family==RoadSportRoster::Charger?18.6:Family==RoadSportRoster::McLaren?16.:Family==RoadSportRoster::Lamborghini?15.9:15.65;
}
inline void Add4Cabin(FMesh& M,int32 Family,FMesh* Pedals=nullptr,FMesh* DriverSeat=nullptr)
{
    switch(Family)
    {
        case RoadSportRoster::McLaren: Add4Road::McLarenCabin(M,Pedals,DriverSeat); break;
        case RoadSportRoster::Lamborghini: Add4Road::LamboCabin(M,Pedals,DriverSeat); break;
        case RoadSportRoster::Charger: Add4Road::ChargerCabin(M,Pedals,DriverSeat); break;
        default: Add4Road::FerrariCabin(M,Pedals,DriverSeat);
    }
}
inline FMesh Add4Steering(int32 Family)
{
    switch(Family)
    {
        case RoadSportRoster::McLaren: return Add4Road::McLarenSteering();
        case RoadSportRoster::Lamborghini: return Add4Road::LamboSteering();
        case RoadSportRoster::Charger: return Add4Road::ChargerSteering();
        default: return Add4Road::FerrariSteering();
    }
}
inline FMesh Add4Readout(int32 Gear,int32 RPMBand,int32 Family)
{
    switch(Family)
    {
        case RoadSportRoster::McLaren: return Add4Road::McLarenReadout(Gear,RPMBand);
        case RoadSportRoster::Lamborghini: return Add4Road::FerrariReadout(Gear,RPMBand,Add4Road::LamboGauge()-X*.3,Bright,Hot);
        case RoadSportRoster::Charger: return Add4Road::ChargerReadout(Gear,RPMBand);
        default: return Add4Road::FerrariReadout(Gear,RPMBand);
    }
}
inline void Add4View(int32 Family,bool bPassenger,FVector& Eye,FVector& Target)
{
    Eye=Add4DriverRig(Family).Helmet+FVector(5.2,bPassenger?74.:0.,.36);
    Target={320.,bPassenger?27.:Eye.Y,Family==RoadSportRoster::Charger?74.:60.};
}

struct FAdd4Axle
{
    int32 Family;
    bool Front;
    double Side,R,W;
    FAdd4Axle(int32 Id,bool IsFront,double S):Family(Id),Front(IsFront),Side(S),R(Front?33.975:36.075),W(Front?12.25:15.25)
    {
        // Unloaded radius and half of the published section width.
        if(Family==RoadSportRoster::McLaren) R=Front?32.705:34.55;
        else if(Family==RoadSportRoster::Lamborghini) {R=Front?34.68:37.02;W=Front?13.25:17.25;}
        else if(Family==RoadSportRoster::Charger) {R=33.8;W=Front?12.25:14.75;} // 245/60R15 and 295/50R15
    }
    static FVector Rad(double T) { return {FMath::Sin(T),0.,FMath::Cos(T)}; }
    FMesh RollingMesh() const
    {
        if(Family!=RoadSportRoster::Ferrari) return OtherWheel();
        using namespace Add4Road;
        FMesh M;
        constexpr double L=25.26;
        const FVector2D Tyre[]={{-W+.66,L},{-W,R-3.58},{-W+.44,R-1.53},{-W+1.9,R-.17},
            {-W+3.31,R},{-7.63,R},{-7.44,R-.57},{-6.73,R-.57},{-6.54,R},{-.61,R},
            {-.40,R-.59},{.40,R-.59},{.61,R},{6.54,R},{6.73,R-.57},{7.44,R-.57},
            {7.63,R},{W-2.9,R},{W-1.34,R-.71},{W,R-2.66},{W+.05,L+1.41},{W-.33,L}};
        M.Skin(UE_ARRAY_COUNT(Tyre),68,[&](int J,double K){return Rad(K)*Tyre[J].Y+Y*Tyre[J].X;},Rubber,false,true);
        const auto Circle=[&](std::initializer_list<FVector2D> Profile,FColor Colour){
            M.Skin(int32(Profile.size()),68,[&](int J,double K){
                const auto V=Profile.begin()[J];
                return Rad(K)*V.Y+Y*Side*V.X;
            },Colour,false);
        };
        Circle({{-W+.68,L-.23},{-W+.92,L-1.59},{W-4.9,L-2.41},{W-1.6,L-1.75}},SpokeDark);
        // The lip faces outboard, where Skin cannot tell in from out; Patch takes its normals from the surface.
        const FVector2D Lip[]={{W-1.6,L-1.75},{W-.35,L-1.3},{W+.12,L-.6},{W+.16,L+.35},{W-.2,L+.55}};
        M.Patch(UE_ARRAY_COUNT(Lip),72,[&](int J,int K){
            return Rad(-Side*2.*PI*K/72.)*Lip[J].Y+Y*Side*Lip[J].X;
        },Machined,true);
        const double Disc=Front?19.9:18.;
        Circle({{W-5.51,7.5},{W-5.51,Disc},{W-5.09,Disc},{W-5.09,7.5}},FColor(66,69,73,170));
        // Five star spokes: machined edges beside a dark trough that opens towards the rim.
        for(int J=0;J<5;++J)
        {
            const double A=2.*PI*(J+.25)/5.;
            const auto Point=[&](double T,double V){
                const double H=FMath::Lerp(4.2,L-1.25,T);
                const double Half=FMath::Lerp(2.75,1.95,Ease(T/.35))+1.75*Ease((T-.35)/.65);
                const double Out=W-1.35-1.75*Bell((T-.12)/.45)+.25*T;
                const double Trough=Ease((.86-FMath::Abs(V))/.34)*Ease((T-.16)/.2)*(1.+1.2*T);
                return Rad(A)*H+Rad(A+PI*.5)*(V*Half)+Y*Side*(Out-Trough-2.6*Ease((FMath::Abs(V)-.93)/.07));
            };
            const double Rows[]={-1.,-.97,-.93,-.86,-.60,-.52,-.2,.2,.52,.60,.86,.93,.97,1.};
            const auto Band=[&](int From,int To,FColor Tone){
                M.Patch(18,To-From+1,[&](int K,int Q){
                    return Point(K/17.,Rows[Side>0.?To-Q:From+Q]);
                },Tone);
            };
            Band(0,2,SpokeDark);Band(2,4,Machined);Band(4,9,SpokeDark);Band(9,11,Machined);Band(11,13,SpokeDark);
            const auto C=Rad(A+PI/5.)*5.1+Y*(Side*(W-3.0));
            M.Rod(C,C+Y*Side*.9,.78,Steel,12);
        }
        M.Rod(Y*(Side*(W-6.1)),Y*(Side*(W-2.9)),7.1,SpokeDark,36);
        M.Rod(Y*(Side*(W-3.2)),Y*(Side*(W-1.75)),3.45,Yellow,40);
        Emblems::Draw(M,EmblemData::FerrariCap,Y*(Side*(W-1.66)),X*Side,Z,Y*Side,6.5,Emblems::FSeat{});
        for(int K=0;K<40;++K)
        {
            const auto C=Rad(2.*PI*K/40.)*(Disc-(K&1?1.6:4.1))+Y*(Side*(W-5.035));
            M.Oval(C,{.24,.09,.24},Under,8);
        }
        return M;
    }
    double Bead() const
    {
        if(Family==RoadSportRoster::McLaren) return Front?24.:25.26;
        return Family==RoadSportRoster::Lamborghini?(Front?25.26:26.53):18.9;
    }
    double Disc() const
    {
        if(Family==RoadSportRoster::McLaren) return Front?19.5:19.;
        return Family==RoadSportRoster::Lamborghini?(Front?20.5:19.5):14.;
    }
    FColor CaliperTone() const
    {
        switch(Family)
        {
            case RoadSportRoster::McLaren: return FColor(196,34,30,96);
            case RoadSportRoster::Lamborghini: return FColor(30,32,36,96);
            case RoadSportRoster::Charger: return FColor(96,98,100,170);
            default: return Add4Road::Yellow;
        }
    }
    // Bevelled bar in the wheel plane, from A to B, with its face Out centimetres outboard.
    void Bar(FMesh& M,FVector A,FVector B,double HalfA,double HalfB,double OutA,double OutB,FColor Tone,double Drop=2.6) const
    {
        const FVector Out=Y*Side,Run=(B-A).GetSafeNormal(),Across=FVector::CrossProduct(Run,Out);
        constexpr double Rows[]={-1.,-.96,-.86,-.55,0.,.55,.86,.96,1.};
        M.Patch(12,9,[&](int J,int K){
            const double T=J/11.,V=Rows[K];
            return FMath::Lerp(A,B,T)+Across*(V*FMath::Lerp(HalfA,HalfB,T))
                +Out*(FMath::Lerp(OutA,OutB,T)-.35*Ease((FMath::Abs(V)-.5)/.36)-Drop*Ease((FMath::Abs(V)-.86)/.14));
        },Tone);
    }
    FMesh OtherWheel() const
    {
        using namespace Add4Road;
        const bool Mc=Family==RoadSportRoster::McLaren,Bull=Family==RoadSportRoster::Lamborghini,Old=!Mc&&!Bull;
        const FColor Dark=Mc?FColor(40,42,46,122):FColor(30,32,35,112);
        FMesh M;
        const double L=Bead(),H=R-L; // side wall height
        const FVector2D Tyre[]={{-W+(Old?2.2:.66),L},{-W+(Old?.35:.12),L+.28*H},{-W,L+.52*H},{-W+(Old?.7:.44),R-.18*H},{-W+1.9,R-(Old?.6:.17)},
            {-W+3.1,R},{-7.63,R},{-7.44,R-.57},{-6.73,R-.57},{-6.54,R},{-.61,R},
            {-.40,R-.59},{.40,R-.59},{.61,R},{6.54,R},{6.73,R-.57},{7.44,R-.57},
            {7.63,R},{W-2.9,R},{W-1.6,R-(Old?.7:.6)},{W-(Old?.7:.3),R-.18*H},{W,L+.52*H},{W-(Old?.35:.05),L+.24*H},{W-(Old?2.2:.33),L}};
        M.Skin(UE_ARRAY_COUNT(Tyre),68,[&](int J,double K){return Rad(K)*Tyre[J].Y+Y*Tyre[J].X;},Rubber,false,true);
        const auto Loop=[&](std::initializer_list<FVector2D> Line,FColor Tone){ // open towards the outside
            M.Patch(int32(Line.size()),72,[&](int J,int K){
                const auto& V=Line.begin()[J];return Rad(-Side*2.*PI*K/72.)*V.Y+Y*Side*V.X;},Tone,true);
        };
        const double Face=W-(Old?2.6:1.6);
        Loop({{-W+1.,L-.6},{-W+2.,L-2.2},{W-6.,L-2.5},{Face,L-1.75}},Old?FColor(70,73,77,150):Dark);
        Loop({{Face,L-1.75},{Face+1.2,L-1.3},{Face+1.7,L-.6},{Face+1.75,L+.35},{Face+1.4,L+.55}},Old?Chrome:Dark);
        const FColor Iron=Old?FColor(84,86,88,170):FColor(66,69,73,170);
        {
            Loop({{W-5.09,Disc()},{W-5.09,7.5}},Iron);
            Loop({{W-5.6,Disc()+.02},{W-5.09,Disc()}},Iron);
        }
        const double Rim=L-1.4;
        if(Mc) for(int J=0;J<10;++J) // ten slender spokes in five pairs
        {
            const double A=2.*PI*(J+.5+(J&1?-.09:.09))/10.,B=2.*PI*(J+.5+(J&1?.05:-.05))/10.;
            Bar(M,Rad(A)*4.6,Rad(B)*Rim,1.15,.92,W-3.1,W-1.25,Dark);
        }
        else if(Bull) for(int J=0;J<5;++J)
        {
            // Every arm forks at mid radius; the forks of neighbours meet at the rim.
            const double A=2.*PI*J/5.;
            Bar(M,Rad(A)*4.4,Rad(A)*(.56*Rim),1.9,1.55,W-3.3,W-2.,Dark);
            for(double S:{-1.,1.})
            {
                Bar(M,Rad(A)*(.54*Rim),Rad(A+S*PI*.128)*(.86*Rim),1.35,1.05,W-2.05,W-1.55,Dark);
                Bar(M,Rad(A+S*PI*.122)*(.84*Rim),Rad(A+S*PI*.105)*Rim,1.1,1.25,W-1.6,W-1.25,Dark);
                Bar(M,Rad(A+S*PI*.120)*(.85*Rim),Rad(A+S*PI*.2)*(.94*Rim),.85,.8,W-1.65,W-1.35,Dark);
            }
        }
        else for(int J=0;J<5;++J)
        {
            // Pressed steel road wheel: chrome arms over a dark dish.
            const double A=2.*PI*J/5.;
            Bar(M,Rad(A)*3.6,Rad(A)*(Rim-.3),2.1,1.6,W-4.6,W-3.2,Chrome,1.4);
            for(double S:{-1.,1.}) Bar(M,Rad(A+S*.30)*8.2,Rad(A+S*.20)*(Rim-.4),.7,1.,W-5.6,W-3.9,FColor(62,65,69,130),1.);
        }
        if(Old) M.Rod(Y*(Side*(W-8.)),Y*(Side*(W-5.9)),9.6,FColor(52,55,59,130),40);
        for(int J=0;J<5;++J)
        {
            const auto C=Rad(2.*PI*(J+.5)/5.)*(Old?5.7:5.2)+Y*(Side*(W-(Old?5.9:3.9)));
            M.Rod(C,C+Y*Side*1.,Old?1.:.8,Old?Chrome:Steel,12);
        }
        M.Rod(Y*(Side*(W-7.)),Y*(Side*(W-3.6)),Old?4.4:6.9,Old?Chrome:Dark,36);
        const EmblemData::FDef& Cap=Mc?EmblemData::McLarenCap:Bull?EmblemData::LamboCap:EmblemData::ChargerHub;
        M.Rod(Y*(Side*(W-3.8)),Y*(Side*(W-1.9)),3.3,Old?Chrome:Dark,36);
        Emblems::Draw(M,Cap,Y*(Side*(W-1.8)),X*Side,Z,Y*Side,Old?5.2:6.2,Emblems::FSeat{});
        return M;
    }
    FMesh BrakeCaliper() const
    {
        FMesh M;
        const double Rot=Family==RoadSportRoster::Ferrari?(Front?19.3:17.6):Disc()-.6,A=Front?-1.42:1.62,Half=Front?.52:.46;
        M.Skin(18,18,[&](int J,double P){
            const double T=J/17., L=FMath::Lerp(-Half,Half,T), Top=.62+.38*FMath::Sin(PI*T);
            return Rad(A+L)*(Rot-1.1+Top*3.0*FMesh::Round(FMath::Cos(P),.55))+
                Y*Side*(W-7.74+Top*3.6*FMesh::Round(FMath::Sin(P),.63));
        },CaliperTone());
        return M;
    }
};
